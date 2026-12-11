//! Labs's native view card: this target's own OS view under GPUI's frame, as examples/native-view shows it
//! (docs/native-views-guide.md). GPUI cuts a hole and the OS compositor shows the view through it, so the view
//! animates at its own rate while GPUI draws nothing. One file per target, picked below:
//!
//! | Target | The view |
//! |---|---|
//! | Wayland | a `wl_surface` on GPUI's connection, a new shm buffer ~60 times a second from its own thread |
//! | macOS, iOS | an `NSView` / `UIView` recoloured by a 60 Hz `NSTimer`; iOS adds a `UITextField` |
//! | Android | a `WebView` showing [`PAGE`], taking taps through forwarded touches |
//! | Web | an `<iframe srcdoc>` showing [`PAGE`] |
//! | X11, Windows, others | none: the card says why |

#[cfg_attr(target_os = "linux", path = "native/wayland.rs")]
#[cfg_attr(any(target_os = "macos", target_os = "ios"), path = "native/apple.rs")]
#[cfg_attr(target_os = "android", path = "native/android.rs")]
#[cfg_attr(target_family = "wasm", path = "native/web.rs")]
#[cfg_attr(
    not(any(
        target_os = "linux",
        target_os = "macos",
        target_os = "ios",
        target_os = "android",
        target_family = "wasm"
    )),
    path = "native/none.rs"
)]
mod platform;

use std::any::Any;

use parallax::gpui::{AnyElement, App, NativeView, Window};

/// The ground every view starts on and GPUI's underlay shows until the view's first frame: Paraphrase's near-black.
const GROUND: u32 = 0x0b0b0c;

/// The page the web targets show (Android's WebView, the web's iframe): a turning ring in the brand's accent and
/// violet, the page's own frame count (also handed to the iframe's element as `data-frames`) and a field of its own.
#[cfg_attr(
    not(any(target_os = "android", target_family = "wasm")),
    expect(dead_code, reason = "only the web targets show a page")
)]
const PAGE: &str = r#"<!doctype html><meta name="viewport" content="width=device-width,initial-scale=1"><style>
html,body{margin:0;height:100%;background:#0b0b0c;color:#f5f5f5;font:14px system-ui,sans-serif;overflow:hidden}
body{display:flex;flex-direction:column;align-items:center;justify-content:center;gap:10px}
.ring{width:64px;height:64px;border-radius:50%;background:conic-gradient(#ff4a1c,#8b5cf6,#ff4a1c);
-webkit-mask:radial-gradient(farthest-side,transparent 68%,#000 70%);mask:radial-gradient(farthest-side,transparent 68%,#000 70%);
animation:spin 2.4s linear infinite}
@keyframes spin{to{transform:rotate(1turn)}}
#n{font-variant-numeric:tabular-nums;color:#8a8a8a;font-size:12px}
input{width:70%;max-width:260px;box-sizing:border-box;padding:8px 14px;border-radius:999px;border:1px solid #2f3336;
background:#16181c;color:#f5f5f5;font:inherit;outline:none}
input:focus{border-color:#ff4a1c}
</style><div class="ring" role="img" aria-label="A turning ring"></div><div id="n">page frames 0</div>
<input placeholder="The page's own field" aria-label="The page's own field">
<script>let n=0;const t=document.getElementById('n');(function f(){n++;t.textContent='page frames '+n;
if(window.frameElement)frameElement.dataset.frames=n;requestAnimationFrame(f)})()</script>"#;

/// Draws a second native control under the view.
type Extra = Box<dyn Fn(&mut Window, &mut App) -> AnyElement>;

/// This target's native view, made on the card's first render; dropping it removes the view.
pub struct Native {
    /// First, so it drops (detaching the view) before what keeps the view alive.
    view: NativeView,
    /// The view's own frames so far, where it counts them.
    frames: Option<Box<dyn Fn() -> u64>>,
    /// A second native control under the view (iOS's `UITextField`).
    extra: Option<Extra>,
    /// What the view needs alive: Wayland's page thread, the Java object, the Objective-C view.
    _keep: Box<dyn Any>,
}

/// Makes this target's view; `Err` says why there is none (the card shows it).
pub fn make(window: &mut Window, cx: &mut App) -> Result<Native, String> {
    platform::make(window, cx)
}

impl Native {
    /// The view's element handle: paint `view().clone()` where it goes.
    pub fn view(&self) -> &NativeView {
        &self.view
    }

    /// Frames the view drew by itself so far, where it counts them.
    pub fn frames(&self) -> Option<u64> {
        self.frames.as_ref().map(|frames| frames())
    }

    /// A second native control under the view (iOS: a `UITextField`), with its tap handling.
    pub fn extra(&self, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
        self.extra.as_ref().map(|extra| extra(window, cx))
    }
}
