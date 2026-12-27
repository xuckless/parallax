//! A picture file's format, for a decoder that is given bytes and not a path.

use gpui::ImageFormat;

/// The format of the picture file `path`, by its name's ending; PNG for one without. GPUI's decoder finds AVIF and HDR by
/// their bytes, whatever this says.
pub fn image_format_of(path: &str) -> ImageFormat {
    let ending = path.rsplit_once('.').map_or("", |(_, ending)| ending);
    let kind = match ending.to_ascii_lowercase().as_str() {
        "svg" => "svg+xml".to_owned(),
        "jpg" => "jpeg".to_owned(),
        other => other.to_owned(),
    };
    ImageFormat::from_mime_type(&format!("image/{kind}")).unwrap_or(ImageFormat::PNG)
}
