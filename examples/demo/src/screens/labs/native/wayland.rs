//! Wayland (docs/native-view-wayland.md): a "page" owns a `wl_surface` on GPUI's own connection and commits a new shm
//! buffer to it about 60 times a second from its own thread, through the view's `NativeViewBuffers`, never waking
//! GPUI. Ported from examples/native-view (wayland.rs, wayland/page.rs) without its `--resize` option; the frame is
//! Paraphrase's: a slow diagonal sweep of the Tube accent over near-black, with a bright bar crossing it.

use std::{
    ffi::c_void,
    os::fd::{AsFd, FromRawFd, OwnedFd},
    ptr::NonNull,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use parallax::gpui::{App, NativeView, Window, rgb, size};
use parallax::linux::{Committed, NativeViewBuffers};
use raw_window_handle::{HasDisplayHandle, RawDisplayHandle};
use wayland_client::{
    Connection, Dispatch, EventQueue, Proxy, QueueHandle,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{wl_buffer, wl_compositor, wl_registry, wl_shm, wl_shm_pool, wl_surface},
};

use super::{GROUND, Native};

/// The buffer the page draws, in pixels; the compositor scales it to the view's size (wp_viewport).
const SIZE: (i32, i32) = (480, 300);
/// Enough buffers that one is free while the compositor holds the others.
const BUFFER_COUNT: usize = 4;
/// Bytes of one buffer.
const SLOT: usize = SIZE.0 as usize * 4 * SIZE.1 as usize;
/// The page's own frame rate.
const FPS: f64 = 60.;
/// The sweep's colours: Paraphrase's Tube accent and the bar's warm white.
const ACCENT: u32 = 0xff4a1c;
const BAR: u32 = 0xffd8c8;

pub fn make(window: &mut Window, cx: &mut App) -> Result<Native, String> {
    let display = window.display_handle().map_err(|error| error.to_string())?;
    let RawDisplayHandle::Wayland(display) = display.as_raw() else {
        return Err("X11 has no native views".into());
    };
    // SAFETY: the display is GPUI's own connection, alive as long as the app.
    let mut page = unsafe { Page::new(display.display) }?;
    let proxy = NonNull::new(page.surface.id().as_ptr().cast::<c_void>())
        .ok_or("the page surface has no proxy")?;
    // SAFETY: a live, role-less wl_surface made on the window's own display, kept alive by `page`, which `Native`
    // drops after the view.
    let view = unsafe { NativeView::new(proxy, window, cx) }.map_err(|error| error.to_string())?;
    view.set_background(rgb(GROUND), cx);
    view.set_accessibility_label("A Wayland surface drawing its own frames");
    let buffers = NativeViewBuffers::of(&view).ok_or("the view is not a Wayland one")?;
    page.start(buffers)?;
    let frames = page.frames.clone();
    Ok(Native {
        view,
        frames: Some(Box::new(move || frames.load(Ordering::Relaxed))),
        extra: None,
        _keep: Box::new(page),
    })
}

struct Page {
    surface: wl_surface::WlSurface,
    /// Buffers committed so far: the card's view frame count.
    frames: Arc<AtomicU64>,
    /// The thread uses GPUI's connection, so it must stop before GPUI disconnects: dropping the page stops it.
    running: Arc<AtomicBool>,
    thread: Thread,
}

/// The page's thread, which starts once the view's buffers exist.
enum Thread {
    Ready(Box<Setup>),
    Running(JoinHandle<()>),
    /// Stopped, or it never started.
    Stopped,
}

/// What the thread takes: the page's queue and its shm buffers.
struct Setup {
    connection: Connection,
    queue: EventQueue<PageState>,
    /// One wl_buffer per slot of the pool.
    buffers: Vec<wl_buffer::WlBuffer>,
    /// The pool's mapping, as an address (the thread owns it).
    memory: usize,
    fd: OwnedFd,
}

impl Drop for Page {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Relaxed);
        if let Thread::Running(thread) = std::mem::replace(&mut self.thread, Thread::Stopped) {
            let _ = thread.join();
        }
    }
}

/// Which slots the compositor still holds.
struct PageState {
    busy: [bool; BUFFER_COUNT],
}

impl Page {
    /// # Safety
    ///
    /// `display` must be the live `wl_display` of GPUI's connection (the window's display handle).
    unsafe fn new(display: NonNull<c_void>) -> Result<Self, String> {
        // SAFETY: the caller passes GPUI's live wl_display, which outlives the app.
        let backend = unsafe {
            wayland_backend::client::Backend::from_foreign_display(display.as_ptr().cast())
        };
        let connection = Connection::from_backend(backend);
        let (globals, queue): (_, EventQueue<PageState>) =
            registry_queue_init(&connection).map_err(|error| format!("registry: {error}"))?;
        let qh = queue.handle();
        let compositor: wl_compositor::WlCompositor = globals
            .bind(&qh, 1..=4, ())
            .map_err(|error| format!("wl_compositor: {error}"))?;
        let shm: wl_shm::WlShm = globals
            .bind(&qh, 1..=1, ())
            .map_err(|error| format!("wl_shm: {error}"))?;
        let surface = compositor.create_surface(&qh, ());

        let pool_size = SLOT * BUFFER_COUNT;
        // SAFETY: memfd_create with a valid C string; a negative result is checked.
        let raw =
            unsafe { libc::memfd_create(c"paraphrase-labs-page".as_ptr(), libc::MFD_CLOEXEC) };
        if raw < 0 {
            return Err("memfd_create failed".into());
        }
        // SAFETY: raw is a fresh fd this function owns.
        let fd = unsafe { OwnedFd::from_raw_fd(raw) };
        // SAFETY: fd is a valid memfd; the size is positive.
        if unsafe { libc::ftruncate(raw, pool_size as libc::off_t) } != 0 {
            return Err("ftruncate failed".into());
        }
        // SAFETY: maps the whole memfd shared; MAP_FAILED is checked. The mapping lives as long as the thread.
        let memory = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                pool_size,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_SHARED,
                raw,
                0,
            )
        };
        if memory == libc::MAP_FAILED {
            return Err("mmap failed".into());
        }
        let pool = shm.create_pool(fd.as_fd(), pool_size as i32, &qh, ());
        let buffers = (0..BUFFER_COUNT)
            .map(|slot| {
                pool.create_buffer(
                    (slot * SLOT) as i32,
                    SIZE.0,
                    SIZE.1,
                    SIZE.0 * 4,
                    wl_shm::Format::Xrgb8888,
                    &qh,
                    slot,
                )
            })
            .collect();
        Ok(Self {
            surface,
            frames: Arc::new(AtomicU64::new(0)),
            running: Arc::new(AtomicBool::new(true)),
            thread: Thread::Ready(Box::new(Setup {
                connection,
                queue,
                buffers,
                memory: memory as usize,
                fd,
            })),
        })
    }

    /// Starts committing frames to the view through its buffers.
    fn start(&mut self, view: NativeViewBuffers) -> Result<(), String> {
        let Thread::Ready(setup) = std::mem::replace(&mut self.thread, Thread::Stopped) else {
            return Err("the page has started already".into());
        };
        let (surface, frames, running) = (
            self.surface.clone(),
            self.frames.clone(),
            self.running.clone(),
        );
        let thread = thread::Builder::new()
            .name("labs-page".into())
            .spawn(move || run(*setup, surface, view, frames, running))
            .map_err(|error| format!("page thread: {error}"))?;
        self.thread = Thread::Running(thread);
        Ok(())
    }
}

/// The page thread: a frame every 1/`FPS` s, drawn into a free slot and committed through the view's buffers.
fn run(
    setup: Setup,
    surface: wl_surface::WlSurface,
    view: NativeViewBuffers,
    frames: Arc<AtomicU64>,
    running: Arc<AtomicBool>,
) {
    let Setup {
        connection,
        mut queue,
        buffers,
        memory,
        fd,
    } = setup;
    let mut state = PageState {
        busy: [false; BUFFER_COUNT],
    };
    let period = Duration::from_secs_f64(1. / FPS);
    let mut next = Instant::now();
    for frame in 0u64.. {
        if !running.load(Ordering::Relaxed) {
            break;
        }
        // Reads buffer releases; a round trip also keeps the page from outrunning the compositor.
        if queue.roundtrip(&mut state).is_err() {
            log::error!("paraphrase: labs page: the Wayland connection is gone");
            return;
        }
        if let Some(slot) = state.busy.iter().position(|busy| !busy) {
            // SAFETY: each slot of the mapping is only written while the compositor has released it.
            let pixels = unsafe {
                std::slice::from_raw_parts_mut(
                    (memory + slot * SLOT) as *mut u32,
                    (SIZE.0 * SIZE.1) as usize,
                )
            };
            draw(pixels, frame);
            match view.commit_buffer(&surface, &buffers[slot], size(SIZE.0, SIZE.1)) {
                Committed::Attached => {
                    state.busy[slot] = true;
                    frames.fetch_add(1, Ordering::Relaxed);
                }
                Committed::NotShown => {}
                Committed::OtherSurface => {
                    log::error!(
                        "paraphrase: labs page: the view's buffers belong to another surface"
                    );
                    return;
                }
            }
        }
        let _ = connection.flush();
        next += period;
        thread::sleep(next.saturating_duration_since(Instant::now()));
    }
    drop(fd);
}

/// One channel of `from` moved `t`/255 of the way to `to`.
fn mix(from: u32, to: u32, t: u32) -> u32 {
    [16, 8, 0].iter().fold(0, |out, shift| {
        let (a, b) = ((from >> shift) & 0xff, (to >> shift) & 0xff);
        out | (((a * (255 - t) + b * t) / 255) << shift)
    })
}

/// A frame: diagonal bands of the accent over the ground, drifting a few pixels a frame, and a bright bar crossing
/// them twice as fast (integer maths: the thread draws 144,000 pixels 60 times a second).
fn draw(pixels: &mut [u32], frame: u64) {
    let (width, height) = SIZE;
    let drift = (frame * 2) as i32;
    let span = width + height + 120;
    let bar = (frame * 5) as i32 % span - 60;
    for y in 0..height {
        for x in 0..width {
            let band = (x + y + drift) & 511;
            // A triangle 0..255..0 across each band, kept to 60 % of the way to the accent.
            let wave = (if band < 256 { band } else { 511 - band }) as u32 * 6 / 10;
            let mut colour = mix(GROUND, ACCENT, wave);
            let off = (x + y - bar).abs();
            if off < 24 {
                colour = mix(colour, BAR, (24 - off) as u32 * 255 / 24);
            }
            pixels[(y * width + x) as usize] = colour;
        }
    }
}

impl Dispatch<wl_buffer::WlBuffer, usize> for PageState {
    fn event(
        state: &mut Self,
        _: &wl_buffer::WlBuffer,
        event: wl_buffer::Event,
        slot: &usize,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_buffer::Event::Release = event {
            state.busy[*slot] = false;
        }
    }
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for PageState {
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

wayland_client::delegate_noop!(PageState: ignore wl_compositor::WlCompositor);
wayland_client::delegate_noop!(PageState: ignore wl_shm::WlShm);
wayland_client::delegate_noop!(PageState: ignore wl_shm_pool::WlShmPool);
wayland_client::delegate_noop!(PageState: ignore wl_surface::WlSurface);
