//! A camera on a thread of its own: the portal lets the app at it, PipeWire has it, and GStreamer turns what it gives
//! into pixels. Each picture goes from GStreamer's thread to the preview and the code scanner; the last one is the photo.

use std::os::fd::{AsFd, AsRawFd, OwnedFd};
use std::sync::mpsc::{Receiver, Sender, SyncSender, sync_channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{SystemTime, UNIX_EPOCH};

use image::codecs::jpeg::JpegEncoder;
use parallax::gpui::{BackgroundExecutor, Size};
use parallax_inlay::InlayEventSender;
use parallax_inlay::linux::gst::{self, Element, Message, Sample, State};
use parallax_inlay::linux::{Alpha, Frames};

use crate::scan::{self, Frame};
use crate::{BarcodeFormat, CameraFacing, CameraSessionEvent, CameraSessionProps};

/// The camera's best picture that is still smooth, and no more than a preview can show; then whatever it has. Best
/// first: PipeWire takes the first the camera can do. To add one: its row.
const SIZES: [[u32; 2]; 3] = [[1920, 1080], [1280, 720], [640, 480]];
/// The fewest pictures a second that are smooth.
const SMOOTH: u32 = 24;
const JPEG_QUALITY: u8 = 92;

/// What the camera's thread hears.
pub enum Order {
    Props(Box<CameraSessionProps>),
    Photo,
    /// The portal's answer.
    Allowed(Result<Remotes, ashpd::Error>),
    /// From the camera that runs.
    Heard(Message),
}

/// Two connections to PipeWire that see the cameras: one to list them, one to play from.
pub struct Remotes {
    list: OwnedFd,
    play: OwnedFd,
}

/// A preview, to the camera.
#[derive(Clone)]
pub struct Screen {
    pub frames: Frames,
    /// The pictures have another size or zoom: the preview wants its part of them again.
    pub wake: async_channel::Sender<()>,
}

/// Where the pictures go: from GStreamer's thread to the preview, if one shows them, and to the scanner.
#[derive(Default)]
pub struct Stage {
    /// Held while a picture is copied.
    scene: Mutex<Scene>,
    /// The last picture's. Apart, so a frame of the app's never waits for a copy. Set only with `scene` held.
    size: Mutex<Option<Size<i32>>>,
}

/// The code scanner's inbox, and what it looks for.
type Scanner = (SyncSender<(Frame, Vec<BarcodeFormat>)>, Vec<BarcodeFormat>);

#[derive(Default)]
struct Scene {
    /// The last one, for a preview that comes later and for photos.
    picture: Option<Sample>,
    /// A camera that faces the person shows them as a mirror does.
    mirrored: bool,
    /// The previews. The last one has the picture; the one before gets it back.
    screens: Vec<Screen>,
    zoom: f64,
    /// Nothing while no codes are wanted.
    scanner: Option<Scanner>,
}

impl Stage {
    fn scene(&self) -> MutexGuard<'_, Scene> {
        // Plain values: what a panic left is still whole.
        self.scene.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn size(&self) -> Option<Size<i32>> {
        *self.size.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether it is another.
    fn resize(&self, size: Option<Size<i32>>) -> bool {
        let mut known = self.size.lock().unwrap_or_else(PoisonError::into_inner);
        std::mem::replace(&mut *known, size) != size
    }

    /// Nothing new for a preview that is there.
    pub fn join(&self, screen: &Screen) {
        let mut scene = self.scene();
        if !scene
            .screens
            .iter()
            .any(|there| there.frames == screen.frames)
        {
            scene.screens.push(screen.clone());
            scene.hand_over();
        }
    }

    pub fn leave(&self, screen: &Screen) {
        let mut scene = self.scene();
        let had = scene
            .screens
            .pop_if(|last| last.frames == screen.frames)
            .is_some();
        match had {
            true => scene.hand_over(),
            false => scene.screens.retain(|there| there.frames != screen.frames),
        }
    }

    /// The next picture, on GStreamer's thread.
    fn hear(&self, picture: Sample) {
        let mut scene = self.scene();
        if self.resize(picture.size()) {
            scene.wake();
        }
        scene.picture = Some(picture);
        scene.show();
        if let (Some(picture), Some((scanner, formats))) = (&scene.picture, &scene.scanner) {
            let frame = cropped(picture, scene.zoom, |pixels, stride, size| {
                Frame::new(pixels, stride, size)
            });
            if let Some(frame) = frame {
                // Its inbox holds one picture: the ones that come while it looks are not scanned.
                scanner.try_send((frame, formats.clone())).ok();
            }
        }
    }
}

impl Scene {
    fn wake(&self) {
        if let Some(screen) = self.screens.last() {
            screen.wake.try_send(()).ok();
        }
    }

    /// The last preview has the pictures from here on.
    fn hand_over(&self) {
        self.wake();
        self.show();
    }

    fn show(&self) {
        let (Some(picture), Some(screen)) = (&self.picture, self.screens.last()) else {
            return;
        };
        if !self.mirrored {
            return picture.show(&screen.frames);
        }
        let Some(size) = picture.size() else {
            return;
        };
        let row = size.width as usize * 4;
        picture.pixels(4, |pixels, stride| {
            let drawn = screen.frames.draw(size, Alpha::Opaque, |into| {
                for (into, from) in into.chunks_exact_mut(row).zip(pixels.chunks(stride)) {
                    let pixels = from[..row].as_chunks::<4>().0.iter().rev();
                    for (into, from) in into.as_chunks_mut().0.iter_mut().zip(pixels) {
                        *into = *from;
                    }
                }
            });
            if let Err(error) = drawn {
                log::error!("inlay-camera: cannot show the camera: {error}");
            }
        });
    }
}

/// Reads the middle of a picture, `zoom` times closer: its rows, their distance and its size.
fn cropped<R>(
    picture: &Sample,
    zoom: f64,
    read: impl FnOnce(&[u8], usize, [u32; 2]) -> R,
) -> Option<R> {
    let whole = picture.size()?;
    let whole = [whole.width, whole.height].map(|length| length as u32);
    let size = whole.map(|length| ((f64::from(length) / zoom) as u32).max(1));
    let [x, y] = [0, 1].map(|axis| (whole[axis] - size[axis]) as usize / 2);
    picture.pixels(4, |pixels, stride| {
        let from = pixels.get(y * stride + x * 4..).unwrap_or_default();
        read(from, stride, size)
    })
}

/// No zoom is one every camera on Linux follows, so it is of the picture: the middle of it, closer.
pub fn zoom(props: &CameraSessionProps) -> f64 {
    // NaN is 1 too.
    props.zoom_factor.max(1.)
}

/// Where the camera is.
enum Phase {
    Off,
    /// The portal asks the person.
    Asking,
    /// Switched off while the portal asks: switched on again, that answer is the one to wait for.
    Unwanted,
    On {
        _open: Open,
    },
}

/// A camera that runs. Dropped, it stops.
struct Open {
    pipeline: Element,
    /// PipeWire's connection, which the pipeline uses.
    _remote: OwnedFd,
}

impl Drop for Open {
    fn drop(&mut self) {
        // Waits for its threads, so no picture comes after.
        self.pipeline.state(State::Null);
    }
}

struct Thread {
    event_sender: InlayEventSender,
    stage: Arc<Stage>,
    background: BackgroundExecutor,
    inbox: Weak<Sender<Order>>,
    props: CameraSessionProps,
    phase: Phase,
}

pub fn run(
    event_sender: InlayEventSender,
    stage: Arc<Stage>,
    background: BackgroundExecutor,
    inbox: Weak<Sender<Order>>,
    orders: &Receiver<Order>,
) {
    let mut thread = Thread {
        event_sender,
        stage,
        background,
        inbox,
        props: CameraSessionProps::default(),
        phase: Phase::Off,
    };
    while let Ok(order) = orders.recv() {
        match order {
            Order::Props(props) => thread.set(*props),
            Order::Photo => match thread.photo() {
                Ok(path) => {
                    CameraSessionEvent::PhotoCaptured(path.into()).send_to_app(&thread.event_sender)
                }
                Err(why) => thread.fail(why),
            },
            Order::Allowed(remotes) => thread.allowed(remotes),
            Order::Heard(Message::Failed(why)) => thread.stop(why),
            Order::Heard(Message::Ended) => thread.stop("it was disconnected".into()),
            Order::Heard(_) => {}
        }
    }
}

impl Thread {
    fn fail(&self, why: String) {
        CameraSessionEvent::CameraFailed(why.into()).send_to_app(&self.event_sender);
    }

    fn stop(&mut self, why: String) {
        // A message may come after its camera was closed.
        if let Phase::On { .. } = self.phase {
            self.phase = Phase::Off;
            self.fail(format!("the camera stopped: {why}"));
        }
    }

    fn set(&mut self, props: CameraSessionProps) {
        if props.torch_on && !self.props.torch_on {
            log::warn!("inlay-camera: PipeWire has no torch");
        }
        let turned = props.facing != self.props.facing;
        self.props = props;
        self.aim();
        match (&self.phase, self.props.running) {
            (Phase::Asking, false) => self.phase = Phase::Unwanted,
            (Phase::Unwanted, true) => self.phase = Phase::Asking,
            (Phase::On { .. }, active) if !active || turned => self.phase = Phase::Off,
            (Phase::Off | Phase::Asking | Phase::Unwanted | Phase::On { .. }, _) => {}
        }
        if self.props.running && matches!(self.phase, Phase::Off) {
            self.phase = Phase::Asking;
            let inbox = self.inbox.clone();
            // The person may take long to answer, which must not hold this thread.
            let asked = async move {
                let remotes = ask().await;
                if let Some(inbox) = inbox.upgrade() {
                    inbox.send(Order::Allowed(remotes)).ok();
                }
            };
            self.background.spawn(asked).detach();
        }
    }

    /// Tells the pictures' side how close, and which codes.
    fn aim(&self) {
        let mut scene = self.stage.scene();
        scene.zoom = zoom(&self.props);
        // The part the preview shows.
        scene.wake();
        let formats = self.props.scanned_barcode_formats.clone();
        scene.scanner = match (formats.is_empty(), scene.scanner.take()) {
            (true, _) => None,
            (false, Some((scanner, _))) => Some((scanner, formats)),
            (false, None) => {
                let (scanner, frames) = sync_channel(1);
                let event_sender = self.event_sender.clone();
                let started = std::thread::Builder::new()
                    .name("parallax-scan".into())
                    .spawn(move || {
                        scan::run(&frames, |code| {
                            CameraSessionEvent::BarcodeScanned(code).send_to_app(&event_sender)
                        })
                    });
                match started {
                    Ok(_) => Some((scanner, formats)),
                    Err(error) => {
                        log::error!("inlay-camera: no thread to scan on: {error}");
                        None
                    }
                }
            }
        };
    }

    fn allowed(&mut self, remotes: Result<Remotes, ashpd::Error>) {
        if matches!(self.phase, Phase::Unwanted) {
            self.phase = Phase::Off;
            return;
        }
        let opened = remotes
            .map_err(|error| format!("the desktop does not let the app use the camera: {error}"))
            .and_then(|remotes| self.open(remotes));
        self.phase = match opened {
            Ok(_open) => Phase::On { _open },
            Err(why) => {
                self.fail(why);
                Phase::Off
            }
        };
    }

    /// The camera on `facing`'s side, or the first one: a desktop's has no side.
    fn open(&self, remotes: Remotes) -> Result<Open, String> {
        let mut cameras = gst::cameras(remotes.list.as_fd())?;
        if cameras.is_empty() {
            return Err("no camera is connected".into());
        }
        let wanted = match self.props.facing {
            CameraFacing::Back => "back",
            CameraFacing::Front => "front",
        };
        let index = cameras
            .iter()
            .position(|camera| camera.location.as_deref() == Some(wanted))
            .unwrap_or(0);
        let camera = cameras.swap_remove(index);

        let rate = format!("framerate=[{SMOOTH}/1,1000/1]");
        let smooth = SIZES.iter().flat_map(|[width, height]| {
            ["video/x-raw", "image/jpeg"]
                .map(|kind| format!("{kind},width={width},height={height},{rate}"))
        });
        let wanted: Vec<String> = smooth
            .chain(["video/x-raw".into(), "image/jpeg".into()])
            .collect();
        let pipeline = Element::launch(&format!(
            "pipewiresrc fd={} target-object={} ! capsfilter caps=\"{}\" ! decodebin ! videoconvert \
             ! appsink name=pictures sync=false max-buffers=1 drop=true caps=video/x-raw,format=BGRx",
            remotes.play.as_raw_fd(),
            camera.serial,
            wanted.join(";"),
        ))?;
        let pictures = pipeline.child(c"pictures").ok_or("no appsink")?;
        {
            let mut scene = self.stage.scene();
            // Not the last camera's.
            scene.picture = None;
            self.stage.resize(None);
            scene.mirrored = camera.location.as_deref() != Some("back");
        }
        let stage = self.stage.clone();
        pictures.pictures(move |picture| stage.hear(picture));
        let inbox = self.inbox.clone();
        pipeline.listen(move |message| {
            if let Some(inbox) = inbox.upgrade() {
                inbox.send(Order::Heard(message)).ok();
            }
        });
        // One that cannot start says why in a message.
        pipeline.state(State::Playing);
        Ok(Open {
            pipeline,
            _remote: remotes.play,
        })
    }

    /// Writes the last picture to a new file in the temporary directory.
    fn photo(&self) -> Result<String, String> {
        let Phase::On { .. } = self.phase else {
            return Err("the camera is off".into());
        };
        let picture = self.stage.scene().picture.clone();
        let picture = picture.ok_or("the camera has no picture yet")?;
        let rgb = cropped(&picture, zoom(&self.props), |pixels, stride, size| {
            let [width, height] = size.map(|length| length as usize);
            let rows = pixels.chunks(stride).take(height);
            let pixels = rows.flat_map(|row| row.as_chunks::<4>().0.iter().take(width));
            let rgb = pixels.flat_map(|[blue, green, red, _]| [*red, *green, *blue]);
            (rgb.collect::<Vec<u8>>(), size)
        });
        let (rgb, [width, height]) = rgb.ok_or("the picture cannot be read")?;
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |now| now.as_nanos());
        let path = std::env::temp_dir().join(format!("photo-{}-{now}.jpg", std::process::id()));
        let mut jpeg = Vec::new();
        JpegEncoder::new_with_quality(&mut jpeg, JPEG_QUALITY)
            .encode(&rgb, width, height, image::ExtendedColorType::Rgb8)
            .map_err(|error| format!("cannot make the photo: {error}"))?;
        std::fs::write(&path, jpeg).map_err(|error| format!("cannot write the photo: {error}"))?;
        Ok(path.to_string_lossy().into_owned())
    }
}

/// Asks the person, who answers once, through the desktop's camera portal.
async fn ask() -> Result<Remotes, ashpd::Error> {
    let portal = ashpd::desktop::camera::Camera::new().await?;
    portal
        .request_access(Default::default())
        .await?
        .response()?;
    Ok(Remotes {
        list: portal.open_pipe_wire_remote(Default::default()).await?,
        play: portal.open_pipe_wire_remote(Default::default()).await?,
    })
}
