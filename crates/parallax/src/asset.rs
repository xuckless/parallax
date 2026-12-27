//! The files an app ships (`app.assets` in parallax.toml, docs/cli-assets.md): where they are at run time, and pictures
//! among them as an image source.

#[cfg(target_os = "android")]
mod apk;

use std::sync::Arc;

use gpui::{App, ImageCacheError, ImageSource, RenderImage, SharedString, Window};

/// The picture `path` of the app's assets, for `img`: `img(asset_image("photos/hill.webp"))`. `path` is inside the
/// folder `app.assets` names in parallax.toml. The same on every target: a file on the desktop and iOS, a URL on the
/// web, a file inside the APK on Android; read and decoded off the main thread when first drawn.
///
/// Under `cargo parallax dev` the picture changes in the running app when its file is saved (docs/cli-dev.md).
pub fn asset_image(path: impl Into<SharedString>) -> ImageSource {
    let path = path.into();
    ImageSource::Custom(Arc::new(move |window, cx| {
        #[cfg(debug_assertions)]
        if let Some(saved) = parallax_widgets::dev::picture(&path, cx) {
            return Some(Ok(saved));
        }
        load(&path, window, cx)
    }))
}

/// The packed picture, `None` while it loads (GPUI draws the view again when it is done).
fn load(
    path: &SharedString,
    window: &mut Window,
    cx: &mut App,
) -> Option<Result<Arc<RenderImage>, ImageCacheError>> {
    #[cfg(target_os = "android")]
    return apk::load(path, window, cx);
    #[cfg(not(target_os = "android"))]
    {
        let address = asset_address(path);
        let resource = cfg_select! {
            target_family = "wasm" => gpui::Resource::Uri(address.into()),
            _ => gpui::Resource::from(std::path::PathBuf::from(address.as_ref())),
        };
        window.use_asset::<gpui::ImgResourceLoader>(&resource, cx)
    }
}

/// The address of the file `path` among the app's assets: its path on the desktop and iOS, its URL on the web, and
/// `asset:///…` in an APK, which inlays and Media3 read. For a picture GPUI draws take [`asset_image`].
pub fn asset_address(path: &str) -> SharedString {
    cfg_select! {
        target_os = "android" => format!("asset:///{path}").into(),
        // Beside `index.html`. The whole URL: GPUI's image loader fetches no other kind.
        target_family = "wasm" => page_folder()
            .map_or_else(|| path.to_owned(), |folder| format!("{folder}/assets/{path}"))
            .into(),
        _ => file_of(path)
            .map_or_else(|| path.to_owned(), |file| file.display().to_string())
            .into(),
    }
}

/// The page's URL up to its last `/`.
#[cfg(target_family = "wasm")]
fn page_folder() -> Option<String> {
    let page = web_sys::window()?.location();
    let (origin, path) = (page.origin().ok()?, page.pathname().ok()?);
    let (folder, _) = path.rsplit_once('/')?;
    Some(format!("{origin}{folder}"))
}

/// The file, where `cargo parallax` puts the folder, or in the crate's own `assets` for a plain `cargo run`.
#[cfg(not(any(target_os = "android", target_family = "wasm")))]
fn file_of(path: &str) -> Option<std::path::PathBuf> {
    let program = std::env::current_exe().ok();
    let packaged = program.as_deref().and_then(std::path::Path::parent);
    let source = std::env::var_os("CARGO_MANIFEST_DIR").map(std::path::PathBuf::from);
    // To add a place a package keeps them in: its path from the executable's folder.
    ["assets", "../Resources/assets"]
        .into_iter()
        .filter_map(|assets| Some(packaged?.join(assets)))
        .chain(source.map(|source| source.join("assets")))
        .map(|assets| assets.join(path))
        .find(|file| file.exists())
}
