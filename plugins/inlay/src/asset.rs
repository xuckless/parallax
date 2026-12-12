use parallax::gpui::SharedString;

/// The address of a file the app ships (`app.assets` in parallax.toml): what a `VideoPlayer`'s `media_address`, a
/// `PdfView`'s `document_address` and a `WebSession`'s `url` take on every target. `path` is inside that folder:
/// `bundled_asset_address("video/intro.mp4")`.
///
/// It is the file's path on the desktop and iOS, a URL on the web, and `asset:///…` in an APK, which only these three
/// kinds and Media3 read.
pub fn bundled_asset_address(path: &str) -> SharedString {
    folder()
        .map_or_else(|| path.to_owned(), |folder| folder + path)
        .into()
}

/// Where `cargo parallax` puts the folder, or a plain `cargo run` finds it (docs/cli-assets.md).
fn folder() -> Option<String> {
    cfg_select! {
        target_os = "android" => Some("asset:///".to_owned()),
        // Beside `index.html`. The whole URL: GPUI's image loader fetches no other kind.
        target_family = "wasm" => {
            let page = web_sys::window()?.location();
            let (origin, path) = (page.origin().ok()?, page.pathname().ok()?);
            let (folder, _) = path.rsplit_once('/')?;
            Some(format!("{origin}{folder}/assets/"))
        }
        // To add a place a package keeps them in: its path from the executable's folder.
        _ => {
            let program = std::env::current_exe().ok();
            let packaged = program.as_deref().and_then(std::path::Path::parent);
            let source = std::env::var_os("CARGO_MANIFEST_DIR").map(std::path::PathBuf::from);
            ["assets", "../Resources/assets"]
                .into_iter()
                .filter_map(|assets| Some(packaged?.join(assets)))
                .chain(source.map(|source| source.join("assets")))
                .find(|assets| assets.is_dir())
                // With its separator at the end.
                .map(|assets| assets.join("").display().to_string())
        }
    }
}
