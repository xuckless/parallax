//! High dynamic range on Android (patch 0161, docs/hdr.md): a window with `DynamicRange::High` draws to wgpu's float
//! Vulkan surface where the device offers one, and its headroom is the display's `Display.getHdrSdrRatio` (API 34+),
//! read live, since wgpu reports none on Vulkan outside Windows.

use gpui::DynamicRange;

/// The first API level whose `Display` reports an HDR/SDR ratio.
const HDR_SDR_RATIO_API: u32 = 34;

/// The window's headroom: 1 unless it draws to a float surface on an API level that reports the ratio, then the
/// ratio `read` gives (1 when the display has none right now).
pub(crate) fn headroom(
    float_surface: bool,
    api_level: u32,
    read: impl FnOnce() -> Option<f32>,
) -> f32 {
    match (float_surface, api_level >= HDR_SDR_RATIO_API) {
        (true, true) => DynamicRange::High.headroom(read().unwrap_or(1.0)),
        (true, false) | (false, _) => 1.0,
    }
}

/// `activity.getDisplay().getHdrSdrRatio()` while `isHdrSdrRatioAvailable()`, for the Activity the Java
/// `PlatformPlugin` holds. Call only on API 34 and up.
#[cfg(target_os = "android")]
pub(crate) fn hdr_sdr_ratio(
    env: &mut jni::JNIEnv,
    platform_plugin: &jni::objects::JObject,
) -> jni::errors::Result<Option<f32>> {
    let activity = env
        .get_field(platform_plugin, "activity", "Landroid/app/Activity;")?
        .l()?;
    let display = env
        .call_method(&activity, "getDisplay", "()Landroid/view/Display;", &[])?
        .l()?;
    if display.is_null()
        || !env
            .call_method(&display, "isHdrSdrRatioAvailable", "()Z", &[])?
            .z()?
    {
        return Ok(None);
    }
    Ok(Some(
        env.call_method(&display, "getHdrSdrRatio", "()F", &[])?
            .f()?,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headroom_rows() {
        // (name, float surface, API level, ratio the display reports, headroom)
        let rows = [
            ("an SDR surface", false, 35, Some(3.0), 1.0),
            ("before API 34", true, 33, Some(3.0), 1.0),
            ("the display's ratio", true, 34, Some(3.0), 3.0),
            ("no ratio right now", true, 35, None, 1.0),
            ("a ratio below SDR", true, 35, Some(0.8), 1.0),
        ];
        for (name, float_surface, api_level, ratio, expected) in rows {
            assert_eq!(
                headroom(float_surface, api_level, || ratio),
                expected,
                "{name}"
            );
        }
    }
}
