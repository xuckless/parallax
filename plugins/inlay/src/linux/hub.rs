//! GPUI's Wayland connection as every inlay shares it: the globals they use, what the compositor takes as dmabufs, and
//! one thread that reads their events. Nothing but GPUI closes the connection, so at quit the thread is joined and
//! every later request is dropped before it is sent ([`Line::Closed`]).

use std::fs::File;
use std::io::Write;
use std::os::fd::{AsRawFd, OwnedFd, RawFd};
use std::os::unix::fs::FileExt;
use std::path::PathBuf;
use std::sync::{Arc, PoisonError, RwLock, RwLockReadGuard};
use std::thread::JoinHandle;

use parallax::gpui::{App, Global, Subscription, Window};
use raw_window_handle::{HasDisplayHandle, RawDisplayHandle};
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::{wl_compositor, wl_registry, wl_shm, wl_shm_pool, wl_surface};
use wayland_client::{
    Connection, Dispatch, EventQueue, QueueHandle, backend::WaylandError, delegate_noop,
};
use wayland_protocols::wp::linux_dmabuf::zv1::client::{
    zwp_linux_dmabuf_feedback_v1 as feedback, zwp_linux_dmabuf_v1 as dmabuf,
};

/// A pixel format and layout the compositor shows without a copy: a DRM fourcc and modifier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DmabufFormat {
    pub fourcc: u32,
    pub modifier: u64,
}

/// Whether requests still go out. Every request of every thread holds the read lock while it is made.
pub enum Line {
    Open(Connection),
    Closed,
}

/// The part every thread may use.
pub struct Wire {
    line: RwLock<Line>,
    pub queue: QueueHandle<Events>,
    pub compositor: wl_compositor::WlCompositor,
    pub shm: wl_shm::WlShm,
    /// `None` where the compositor says nothing of its formats: pictures are copied into shared memory.
    pub dmabuf: Option<Direct>,
}

/// What the compositor takes as dmabufs.
pub struct Direct {
    pub global: dmabuf::ZwpLinuxDmabufV1,
    pub gpu: Gpu,
}

/// The GPU the compositor draws with, for a producer to draw with the same.
#[derive(Clone)]
pub struct Gpu {
    /// Its render node.
    pub device: PathBuf,
    /// What the compositor takes from it as dmabufs, best first; never empty.
    pub formats: Vec<DmabufFormat>,
}

impl Wire {
    /// The connection, held open until the guard goes; `Line::Closed` once the app quits.
    pub fn line(&self) -> RwLockReadGuard<'_, Line> {
        self.line.read().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A GPUI global, like the engine (engine.rs), for the same reason: the connection is the app's, not a window's. Made
/// by the first view.
pub struct Hub {
    pub wire: Arc<Wire>,
    _quit: Subscription,
}

impl Global for Hub {}

impl Hub {
    pub fn of(window: &Window, cx: &mut App) -> Result<Arc<Wire>, String> {
        if let Some(hub) = cx.try_global::<Self>() {
            return Ok(hub.wire.clone());
        }
        let handle = window.display_handle().map_err(|error| error.to_string())?;
        let RawDisplayHandle::Wayland(display) = handle.as_raw() else {
            return Err("the window is not on Wayland (X11 has no native views)".into());
        };
        // SAFETY: the display is GPUI's own connection, alive as long as the app; `Line::Closed` and the joined thread
        // keep everything here off it once the app quits.
        let backend = unsafe {
            wayland_backend::client::Backend::from_foreign_display(display.display.as_ptr().cast())
        };
        let connection = Connection::from_backend(backend);
        let (globals, queue) = registry_queue_init::<Events>(&connection)
            .map_err(|error| format!("registry: {error}"))?;
        let handle = queue.handle();
        let compositor = globals
            .bind(&handle, 1..=4, ())
            .map_err(|error| format!("wl_compositor: {error}"))?;
        let shm = globals
            .bind(&handle, 1..=1, ())
            .map_err(|error| format!("wl_shm: {error}"))?;
        // Version 4 says what the compositor takes and the device it draws with; every current compositor has it.
        let dmabuf = globals
            .bind::<dmabuf::ZwpLinuxDmabufV1, _, _>(&handle, 4..=4, ())
            .ok()
            .and_then(|global| Direct::ask(&connection, global));
        let wire = Arc::new(Wire {
            line: RwLock::new(Line::Open(connection.clone())),
            queue: handle,
            compositor,
            shm,
            dmabuf,
        });
        let (ours, theirs) = std::io::pipe().map_err(|error| format!("pipe: {error}"))?;
        let reader = std::thread::Builder::new()
            .name("inlay-wayland".into())
            .spawn(move || read(queue, ours.into()))
            .map_err(|error| format!("its thread: {error}"))?;
        let mut thread = Some((reader, theirs));
        let closing = wire.clone();
        let quit = cx.on_app_quit(move |_| {
            if let Some((reader, stop)) = thread.take() {
                close(&closing, reader, stop);
            }
            async {}
        });
        cx.set_global(Self {
            wire: wire.clone(),
            _quit: quit,
        });
        Ok(wire)
    }
}

/// The app quits: no request after this one's lock, and no thread on the connection.
fn close(wire: &Wire, reader: JoinHandle<()>, mut stop: impl Write) {
    let mut line = wire.line.write().unwrap_or_else(PoisonError::into_inner);
    if let Line::Open(connection) = std::mem::replace(&mut *line, Line::Closed) {
        // Never freed: GPUI still holds the views' surfaces, which go with it, and the process is ending.
        std::mem::forget(connection);
    }
    drop(line);
    stop.write_all(&[0]).ok();
    if reader.join().is_err() {
        log::error!("inlay: the Wayland thread panicked");
    }
}

/// Reads the inlays' events until `stop` is written, beside GPUI's own reading of the same connection (libwayland's
/// prepare, poll, read).
fn read(mut queue: EventQueue<Events>, stop: OwnedFd) {
    loop {
        if let Err(error) = queue.dispatch_pending(&mut Events) {
            return log::error!("inlay: the Wayland connection broke: {error}");
        }
        queue.flush().ok();
        let Some(guard) = queue.prepare_read() else {
            continue;
        };
        let watch = |fd: RawFd| libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        };
        let mut fds = [
            watch(guard.connection_fd().as_raw_fd()),
            watch(stop.as_raw_fd()),
        ];
        // SAFETY: two valid pollfds, whose descriptors outlive the call.
        unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as libc::nfds_t, -1) };
        if fds[1].revents != 0 {
            return;
        }
        if fds[0].revents != 0
            && let Err(error) = guard.read()
            && !matches!(&error, WaylandError::Io(io) if io.kind() == std::io::ErrorKind::WouldBlock)
        {
            return log::error!("inlay: the Wayland connection broke: {error}");
        }
    }
}

/// The queue's state: the views keep their own (view.rs), reached through each object's data.
pub struct Events;

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Events {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(Events: ignore wl_compositor::WlCompositor);
delegate_noop!(Events: ignore wl_shm::WlShm);
delegate_noop!(Events: ignore wl_shm_pool::WlShmPool);
delegate_noop!(Events: ignore wl_surface::WlSurface);
delegate_noop!(Events: ignore dmabuf::ZwpLinuxDmabufV1);

/// The compositor's answer as it arrives: a table of formats, then which of them each tranche takes.
#[derive(Default)]
struct Answer {
    table: Vec<DmabufFormat>,
    formats: Vec<DmabufFormat>,
    device: Option<libc::dev_t>,
}

impl Direct {
    fn ask(connection: &Connection, global: dmabuf::ZwpLinuxDmabufV1) -> Option<Self> {
        let mut queue = connection.new_event_queue::<Answer>();
        let asked = global.get_default_feedback(&queue.handle(), ());
        let mut answer = Answer::default();
        let heard = queue.roundtrip(&mut answer);
        asked.destroy();
        heard.ok()?;
        let Answer {
            formats, device, ..
        } = answer;
        let device = node(device?)?;
        (!formats.is_empty()).then_some(Self {
            global,
            gpu: Gpu { device, formats },
        })
    }
}

/// The node to open for a DRM device number, which may name the card: the render node beside it, which needs no rights.
fn node(device: libc::dev_t) -> Option<PathBuf> {
    let (major, minor) = (libc::major(device), libc::minor(device));
    std::fs::read_dir(format!("/sys/dev/char/{major}:{minor}/device/drm"))
        .ok()?
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .find(|name| name.starts_with("renderD"))
        .map(|name| PathBuf::from("/dev/dri").join(name))
}

impl Dispatch<feedback::ZwpLinuxDmabufFeedbackV1, ()> for Answer {
    fn event(
        answer: &mut Self,
        _: &feedback::ZwpLinuxDmabufFeedbackV1,
        event: feedback::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            feedback::Event::FormatTable { fd, size } => {
                let mut bytes = vec![0; size as usize];
                if File::from(fd).read_exact_at(&mut bytes, 0).is_ok() {
                    // Rows of 16 bytes: the fourcc, 4 unused, the modifier.
                    answer.table = bytes
                        .as_chunks::<16>()
                        .0
                        .iter()
                        .filter_map(|row| {
                            Some(DmabufFormat {
                                fourcc: u32::from_ne_bytes(row[..4].try_into().ok()?),
                                modifier: u64::from_ne_bytes(row[8..].try_into().ok()?),
                            })
                        })
                        .collect();
                }
            }
            feedback::Event::MainDevice { device } => {
                answer.device = device.try_into().ok().map(libc::dev_t::from_ne_bytes);
            }
            feedback::Event::TrancheFormats { indices } => {
                for index in indices.as_chunks::<2>().0 {
                    let format = answer.table.get(usize::from(u16::from_ne_bytes(*index)));
                    if let Some(format) = format
                        && !answer.formats.contains(format)
                    {
                        answer.formats.push(*format);
                    }
                }
            }
            _ => {}
        }
    }
}

/// Whether `window` can show views, for a kind's object that is nothing without one.
///
/// # Errors
/// Why not: it is not on Wayland.
pub fn shows(window: &Window, cx: &mut App) -> Result<(), String> {
    Hub::of(window, cx).map(drop)
}

/// The compositor's GPU, where it takes dmabufs; `None` off Wayland too.
pub fn gpu(window: &Window, cx: &mut App) -> Option<Gpu> {
    let wire = Hub::of(window, cx).ok()?;
    wire.dmabuf.as_ref().map(|direct| direct.gpu.clone())
}
