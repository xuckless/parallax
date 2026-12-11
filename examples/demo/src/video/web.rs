//! The web: a `<video>` element as the native view (docs/native-view-web.md), muted, inline and looping like a
//! social feed's. Its `<source>`s in the order the browser should try them: the AV1, HEVC and H.264 progressive MP4s,
//! each typed with its CODECS so the browser skips what it cannot decode without fetching it (Safari takes HEVC or
//! AV1, Chrome and Firefox AV1). No HLS: Chromium's own HLS player (Chrome 14x) switches between the master's
//! variants through MSE, which refuses a codec change ("Video codec changes not allowed unless using experimental
//! changeType()"), so the mixed-codec master fails there; AVPlayer (iOS, macOS) is the HLS client.

use std::path::PathBuf;
use std::ptr::NonNull;

use parallax::gpui::{App, NativeView, Window, rgb};
use wasm_bindgen::JsCast as _;
use web_sys::{HtmlElement, HtmlVideoElement};

use super::ladder::CODECS;
use super::{Error, Progress, Want, asset};

/// The element's attributes: a feed video plays inline (no iOS full screen), loops and fills its slot like X's
/// (cropped, never letterboxed). To add one: a row.
const ATTRIBUTES: [(&str, &str); 5] = [
    ("playsinline", ""),
    ("loop", ""),
    ("preload", "auto"),
    ("disableremoteplayback", ""),
    (
        "style",
        "width:100%;height:100%;object-fit:cover;background:#000;display:block",
    ),
];
/// `readyState` HAVE_CURRENT_DATA: the frame at the current time is decoded.
const HAVE_CURRENT_DATA: u16 = 2;

pub struct Native {
    view: NativeView,
    video: HtmlVideoElement,
}

impl Native {
    pub fn new(
        want: Want,
        muted: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> Result<Native, Error> {
        let js = |error: wasm_bindgen::JsValue| Error::Platform(format!("{error:?}"));
        let document = web_sys::window()
            .and_then(|page| page.document())
            .ok_or(Error::Unsupported("no document"))?;
        let video: HtmlVideoElement = document
            .create_element("video")
            .map_err(js)?
            .dyn_into()
            .map_err(|_| Error::Platform("<video> is not an HTMLVideoElement".into()))?;
        for (name, value) in ATTRIBUTES {
            video.set_attribute(name, value).map_err(js)?;
        }
        // Muted before any play(): browsers autoplay only muted media.
        video.set_muted(muted);
        video.set_poster(&url("video/poster.avif"));
        let mp4s = CODECS.iter().filter_map(|(_, codec, _)| {
            let rung = want.rung(*codec)?;
            Some((
                url(&rung.file()),
                format!("video/mp4; codecs=\"{}\"", rung.codecs),
            ))
        });
        for (src, kind) in mp4s {
            let source = document.create_element("source").map_err(js)?;
            source.set_attribute("src", &src).map_err(js)?;
            source.set_attribute("type", &kind).map_err(js)?;
            video.append_child(&source).map_err(js)?;
        }
        let element: &HtmlElement = &video;
        // SAFETY: a live HtmlElement, borrowed for the call; GPUI keeps its own reference.
        let view = unsafe { NativeView::new(NonNull::from(element).cast(), window, cx) }
            .map_err(|error| Error::Platform(format!("{error:#}")))?;
        view.set_background(rgb(0x000000), cx);
        Ok(Native { view, video })
    }

    pub fn view(&self) -> &NativeView {
        &self.view
    }

    pub fn play(&self, playing: bool) {
        match playing {
            // The promise rejects only if the browser blocks playback; the poster stays then.
            true => drop(self.video.play()),
            false => drop(self.video.pause()),
        }
    }

    pub fn set_muted(&self, muted: bool) {
        self.video.set_muted(muted);
    }

    pub fn progress(&self) -> Progress {
        Progress {
            ready: self.video.ready_state() >= HAVE_CURRENT_DATA && self.video.current_time() > 0.,
            at: self.video.current_time() as f32,
        }
    }
}

fn url(path: &str) -> String {
    asset(path).to_string_lossy().into_owned()
}

/// `assets/` next to `index.html` (`cargo parallax build web` copies it there), as an absolute URL: GPUI's image
/// loader fetches only absolute ones.
pub fn asset_root() -> Option<PathBuf> {
    let location = web_sys::window()?.location();
    let (origin, page) = (location.origin().ok()?, location.pathname().ok()?);
    let dir = &page[..page.rfind('/').map_or(0, |slash| slash + 1)];
    Some(PathBuf::from(format!("{origin}{dir}assets")))
}
