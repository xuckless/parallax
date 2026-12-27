use parallax::gpui::SharedString;

/// The address of a file the app ships (`app.assets` in parallax.toml): what a `VideoPlayer`'s `media_address`, a
/// `PdfView`'s `document_address` and a `WebSession`'s `url` take on every target. `path` is inside that folder:
/// `bundled_asset_address("video/intro.mp4")`.
///
/// It is the file's path on the desktop and iOS, a URL on the web, and `asset:///…` in an APK, which only these three
/// kinds and Media3 read: [`parallax::asset_address`].
pub fn bundled_asset_address(path: &str) -> SharedString {
    parallax::asset_address(path)
}
