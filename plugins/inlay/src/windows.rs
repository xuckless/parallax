//! What the Windows kinds share (docs/inlay-windows.md): a visual in GPUI's DirectComposition tree that holds a view's
//! picture, and a swap chain for pictures made on the CPU. For kinds' own crates; apps have no use for it.

use std::ffi::c_void;
use std::marker::PhantomData;
use std::ptr::NonNull;
use std::rc::Rc;

use parallax::gpui::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::Foundation::{E_FAIL, HANDLE, HMODULE, HWND};
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE, D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP,
};
use windows::Win32::Graphics::Direct3D10::ID3D10Multithread;
use windows::Win32::Graphics::Direct3D11::{
    D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_CREATE_DEVICE_FLAG, D3D11_CREATE_DEVICE_VIDEO_SUPPORT,
    D3D11_SDK_VERSION, D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D,
};
use windows::Win32::Graphics::DirectComposition::{IDCompositionDevice, IDCompositionVisual};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE_IGNORE, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_UNKNOWN, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory2, DXGI_CREATE_FACTORY_FLAGS, DXGI_ERROR_DEVICE_REMOVED,
    DXGI_ERROR_DEVICE_RESET, DXGI_PRESENT, DXGI_SCALING_STRETCH, DXGI_SWAP_CHAIN_DESC1,
    DXGI_SWAP_CHAIN_FLAG, DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, DXGI_USAGE_RENDER_TARGET_OUTPUT,
    IDXGIFactory2, IDXGISwapChain1,
};
use windows::Win32::Media::MediaFoundation::{MF_VERSION, MFSTARTUP_FULL, MFShutdown, MFStartup};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use windows::core::{Error as ComError, IUnknown, Interface as _, Result};
use windows_numerics::Matrix3x2;

use crate::{Error, InlayEventSender};

/// GPUI's window behind `window`.
///
/// # Errors
/// [`Error::CreationFailed`] for `kind` when it is no Win32 window.
pub fn hwnd(kind: &'static str, window: &Window) -> std::result::Result<HWND, Error> {
    match HasWindowHandle::window_handle(window).map(|handle| handle.as_raw()) {
        Ok(RawWindowHandle::Win32(handle)) => Ok(HWND(handle.hwnd.get() as _)),
        _ => Err(Error::CreationFailed(kind, "not a Win32 window".into())),
    }
}

/// A view in GPUI's DirectComposition tree. Main thread only, as GPUI's device is.
pub struct View {
    pub device: IDCompositionDevice,
    /// What GPUI places and clips, and what a kind that renders into a visual itself is given.
    pub visual: IDCompositionVisual,
    /// Holds the content [`show`](Self::show) is given, placed in `visual` by [`place`](Self::place).
    picture: IDCompositionVisual,
    /// While it lives, GPUI's composition-device callback (never removed) tells the view's inlay.
    _watched: Rc<()>,
}

impl View {
    /// # Errors
    /// [`Error::CreationFailed`] for `kind` when the window has no DirectComposition device.
    pub fn new(
        kind: &'static str,
        event_sender: &InlayEventSender,
        window: &Window,
    ) -> std::result::Result<Self, Error> {
        let refused = |why: String| Error::CreationFailed(kind, why);
        // Visuals join only a tree of their own device: the window's.
        let device = parallax::windows::composition_device(window)
            .ok_or_else(|| refused("the window has no DirectComposition device".into()))?;
        // SAFETY: plain creation on a live device, on its own (the main) thread; `picture` is added to `visual` once.
        let (visual, picture) = unsafe {
            (|| {
                let (visual, picture) = (device.CreateVisual()?, device.CreateVisual()?);
                visual.AddVisual(&picture, true, None)?;
                Ok((visual, picture))
            })()
        }
        .map_err(|error: ComError| refused(error.to_string()))?;
        // A lost GPU device gives GPUI a new DirectComposition device, which these visuals can't join: the inlay gets
        // another view. GPUI calls this inside its recovery, so it only sends an event.
        let watched = Rc::new(());
        let alive = Rc::downgrade(&watched);
        let event_sender = event_sender.clone();
        let watching = parallax::windows::on_composition_device_changed(window, move || {
            if alive.strong_count() > 0 {
                event_sender.graphics_device_lost();
            }
        });
        if !watching {
            log::warn!("inlay: cannot watch the composition device; a lost GPU blanks `{kind}`");
        }
        Ok(Self {
            device,
            visual,
            picture,
            _watched: watched,
        })
    }

    /// For [`InlayImplementedInRust::view`](crate::InlayImplementedInRust::view).
    pub fn pointer(&self) -> Option<NonNull<c_void>> {
        NonNull::new(self.visual.as_raw())
    }

    /// Shows `content` (a composition swap chain, a surface), or nothing.
    ///
    /// # Errors
    /// DirectComposition's refusal: content it does not take.
    pub fn show(&self, content: Option<&IUnknown>) -> Result<()> {
        // SAFETY: plain call on a live visual, which keeps a reference of its own.
        unsafe { self.picture.SetContent(content) }
    }

    /// Shows the swap chain or surface behind a DirectComposition handle.
    ///
    /// # Errors
    /// DirectComposition's refusal: a handle of something else.
    pub fn show_handle(&self, handle: HANDLE) -> Result<()> {
        // SAFETY: the system checks the handle; the surface it makes keeps what is behind it.
        let surface = unsafe { self.device.CreateSurfaceFromHandle(handle) }?;
        self.show(Some(&surface))
    }

    /// The content's top left in the view, device px, and its scale (negative mirrors it).
    ///
    /// # Errors
    /// DirectComposition's refusal of either.
    pub fn place(&self, offset: [f32; 2], scale: [f32; 2]) -> Result<()> {
        // SAFETY: plain calls on a live visual; the matrix outlives its call.
        unsafe {
            self.picture.SetOffsetX2(offset[0])?;
            self.picture.SetOffsetY2(offset[1])?;
            self.picture
                .SetTransform2(&Matrix3x2::scale(scale[0], scale[1]))
        }
    }

    /// Makes the changes since the last commit visible: GPUI commits only for its own frames. Inside
    /// [`resize`](crate::InlayImplementedInRust::resize) leave it to GPUI, whose frame then changes with them.
    ///
    /// # Errors
    /// The device is lost; another view is on its way.
    pub fn commit(&self) -> Result<()> {
        // SAFETY: plain call on GPUI's live device, on the main thread GPUI commits it from.
        unsafe { self.device.Commit() }
    }
}

/// A device that decodes video, or a software one where the hardware has none (a virtual machine), safe to use from
/// several threads.
///
/// # Errors
/// Direct3D's refusal of both.
pub fn direct3d_device() -> Result<ID3D11Device> {
    const KINDS: [(D3D_DRIVER_TYPE, D3D11_CREATE_DEVICE_FLAG); 2] = [
        (D3D_DRIVER_TYPE_HARDWARE, D3D11_CREATE_DEVICE_VIDEO_SUPPORT),
        (D3D_DRIVER_TYPE_WARP, D3D11_CREATE_DEVICE_FLAG(0)),
    ];
    let mut refused = ComError::from(E_FAIL);
    for (driver, flag) in KINDS {
        let mut device = None;
        // SAFETY: plain creation; the out pointer outlives the call.
        let made = unsafe {
            D3D11CreateDevice(
                None,
                driver,
                HMODULE::default(),
                flag | D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                None,
            )
        }
        .and_then(|()| device.ok_or_else(|| ComError::from(E_FAIL)));
        match made {
            Ok(device) => {
                // SAFETY: plain call on a live device. Its answer is whether it was protected before.
                let _ = unsafe {
                    device
                        .cast::<ID3D10Multithread>()?
                        .SetMultithreadProtected(true)
                };
                return Ok(device);
            }
            Err(error) => refused = error,
        }
    }
    Err(refused)
}

/// Media Foundation, started for this thread in a multithreaded apartment of its own, until dropped.
pub struct MediaFoundation(PhantomData<*const ()>);

impl MediaFoundation {
    /// # Errors
    /// COM's or Media Foundation's refusal (Windows N without its media pack).
    pub fn start() -> Result<Self> {
        // SAFETY: plain starts, undone by `Drop` on this same thread, which `PhantomData` keeps it on.
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            MFStartup(MF_VERSION, MFSTARTUP_FULL).inspect_err(|_| CoUninitialize())?;
        }
        Ok(Self(PhantomData))
    }
}

impl Drop for MediaFoundation {
    fn drop(&mut self) {
        // SAFETY: undoes the two starts, in reverse.
        unsafe {
            MFShutdown().ok();
            CoUninitialize();
        }
    }
}

/// A picture made on the CPU: 32-bit BGRA rows, top first, `stride` bytes apart.
#[derive(Clone, Copy)]
pub struct Pixels<'a> {
    pub bytes: &'a [u8],
    pub stride: usize,
    pub size: [u32; 2],
}

/// A swap chain for a [`View::show`], opaque 32-bit BGRA. Any one thread; `device` may be used by others.
pub struct SwapChain {
    pub chain: IDXGISwapChain1,
    pub context: ID3D11DeviceContext,
    size: [u32; 2],
}

impl SwapChain {
    /// As examples/native-view/src/windows/content.rs makes its own.
    ///
    /// # Errors
    /// DXGI's refusal: a size with no area, a lost device.
    pub fn new(device: &ID3D11Device, size: [u32; 2]) -> Result<Self> {
        let desc = DXGI_SWAP_CHAIN_DESC1 {
            Width: size[0],
            Height: size[1],
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2,
            Scaling: DXGI_SCALING_STRETCH,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
            AlphaMode: DXGI_ALPHA_MODE_IGNORE,
            ..Default::default()
        };
        // SAFETY: plain creation; `device` and `desc` are live for the call.
        unsafe {
            let factory: IDXGIFactory2 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0))?;
            Ok(Self {
                chain: factory.CreateSwapChainForComposition(device, &desc, None)?,
                context: device.GetImmediateContext()?,
                size,
            })
        }
    }

    /// The next picture, of this size, to write all of. Drop it before the next call.
    ///
    /// # Errors
    /// DXGI's refusal: a lost device.
    pub fn buffer(&mut self, size: [u32; 2]) -> Result<ID3D11Texture2D> {
        // SAFETY: plain calls on a live swap chain; with a buffer still held the resize fails, and that is all.
        unsafe {
            if self.size != size {
                let [width, height] = size;
                let flags = DXGI_SWAP_CHAIN_FLAG(0);
                self.chain
                    .ResizeBuffers(0, width, height, DXGI_FORMAT_UNKNOWN, flags)?;
                self.size = size;
            }
            self.chain.GetBuffer(0)
        }
    }

    /// Shows the picture at the next vertical sync.
    ///
    /// # Errors
    /// DXGI's refusal: a lost device.
    pub fn present(&self) -> Result<()> {
        // SAFETY: plain call on a live swap chain.
        unsafe { self.chain.Present(1, DXGI_PRESENT(0)) }.ok()
    }
}

/// A [`SwapChain`] that shows [`Pixels`], on a device of its own. Any one thread.
#[derive(Default)]
pub struct Canvas(Option<SwapChain>);

impl Canvas {
    /// Presents `pixels`. Returns the swap chain when it is a new one, for a [`View::show`] on the main thread: at the
    /// first picture, and after a lost GPU.
    ///
    /// # Errors
    /// Direct3D's refusal, or pixels that don't fill their size.
    pub fn draw(&mut self, pixels: Pixels) -> Result<Option<IDXGISwapChain1>> {
        let [width, height] = pixels.size;
        let row = width as usize * 4;
        let filled = height.checked_sub(1).is_some_and(|last| {
            let needed = last as usize * pixels.stride + row;
            row > 0 && row <= pixels.stride && pixels.bytes.len() >= needed
        });
        if !filled {
            return Err(ComError::new(E_FAIL, "pixels that don't fill their size"));
        }
        if let Some(screen) = &mut self.0 {
            match upload(screen, pixels) {
                Err(error)
                    if [DXGI_ERROR_DEVICE_REMOVED, DXGI_ERROR_DEVICE_RESET]
                        .contains(&error.code()) => {}
                drawn => return drawn.map(|()| None),
            }
        }
        let screen = SwapChain::new(&direct3d_device()?, pixels.size)?;
        let screen = self.0.insert(screen);
        upload(screen, pixels)?;
        Ok(Some(screen.chain.clone()))
    }
}

/// `pixels` fill their size: [`Canvas::draw`] checked.
fn upload(screen: &mut SwapChain, pixels: Pixels) -> Result<()> {
    let buffer = screen.buffer(pixels.size)?;
    let (bytes, stride) = (pixels.bytes.as_ptr().cast(), pixels.stride as u32);
    // SAFETY: the bytes hold every row the call reads, and outlive it.
    unsafe {
        screen
            .context
            .UpdateSubresource(&buffer, 0, None, bytes, stride, 0);
    }
    drop(buffer);
    screen.present()
}
