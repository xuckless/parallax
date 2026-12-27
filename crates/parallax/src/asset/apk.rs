//! Android: the pictures are files in the APK's `assets/` (docs/cli-assets.md), which no file path reaches, so GPUI's own
//! loader can't read them. This one reads a file through the app's `AssetManager` on GPUI's background threads and decodes
//! it as GPUI decodes an `Image` (AVIF and HDR found by their bytes).

use std::sync::Arc;

use gpui::{
    App, Asset, Global, Image, ImageCacheError, ImageFormat, RenderImage, SharedString, Window,
};
use parallax_android::{
    self as android,
    jni::{
        self, JavaVM,
        objects::{GlobalRef, JByteArray, JValue},
    },
    jni_helpers::framed,
};

/// The read buffer: about the size of a feed photo's file, so most take one call.
const CHUNK: i32 = 64 * 1024;

/// The app's `AssetManager` and its VM. A GPUI global because JNI forces it: the loader runs on background threads
/// with no window to reach the Activity through, so the first picture drawn (which has one) stores them here. The
/// `AssetManager` is the app's, shared by its Activities, and the global reference keeps it alive.
struct ApkAssets {
    vm: Arc<JavaVM>,
    manager: GlobalRef,
}

impl Global for ApkAssets {}

/// Decodes `assets/<path>` from the APK, or `None` while it loads (GPUI redraws the view asking when it is done).
pub(super) fn load(
    path: &SharedString,
    window: &mut Window,
    cx: &mut App,
) -> Option<Result<Arc<RenderImage>, ImageCacheError>> {
    if !cx.has_global::<ApkAssets>() {
        let found = android::with_activity(window, |env, activity| {
            framed(env, |env| {
                let manager = env
                    .call_method(
                        activity,
                        "getAssets",
                        "()Landroid/content/res/AssetManager;",
                        &[],
                    )?
                    .l()?;
                Ok(ApkAssets {
                    vm: Arc::new(env.get_java_vm()?),
                    manager: env.new_global_ref(manager)?,
                })
            })
        });
        match found {
            Ok(Ok(assets)) => cx.set_global(assets),
            Ok(Err(error)) => return Some(Err(asset_error(&error))),
            Err(error) => return Some(Err(asset_error(&error))),
        }
    }
    window.use_asset::<ApkImage>(path, cx)
}

fn asset_error(error: &dyn std::fmt::Display) -> ImageCacheError {
    ImageCacheError::Asset(format!("APK asset: {error}").into())
}

/// GPUI's asset cache entry for one APK picture: loaded once, shared by every view drawing it.
enum ApkImage {}

impl Asset for ApkImage {
    type Source = SharedString;
    type Output = Result<Arc<RenderImage>, ImageCacheError>;

    fn load(
        path: Self::Source,
        cx: &mut App,
    ) -> impl Future<Output = Self::Output> + Send + 'static {
        let assets = cx
            .try_global::<ApkAssets>()
            .map(|assets| (assets.vm.clone(), assets.manager.clone()));
        let renderer = cx.svg_renderer();
        async move {
            let (vm, manager) = assets.ok_or_else(|| asset_error(&"no AssetManager yet"))?;
            let bytes = read(&vm, &manager, &path).map_err(|error| asset_error(&error))?;
            // GPUI finds AVIF and HDR files by their bytes; the tag only matters for WebP and JPEG.
            let format = match path.ends_with(".webp") {
                true => ImageFormat::WEBP,
                false => ImageFormat::JPEG,
            };
            Image::from_bytes(format, bytes)
                .to_image_data(renderer)
                .map_err(ImageCacheError::from)
        }
    }
}

/// The bytes of `assets/<path>`, read through `AssetManager.open` (which also reads files AAPT compressed) on this
/// background thread, attached to the VM for good: GPUI's pool threads live as long as the app.
fn read(vm: &JavaVM, manager: &GlobalRef, path: &str) -> jni::errors::Result<Vec<u8>> {
    let mut env = vm.attach_current_thread_permanently()?;
    framed(&mut env, |env| {
        let name = env.new_string(path)?;
        let stream = env
            .call_method(
                manager.as_obj(),
                "open",
                "(Ljava/lang/String;)Ljava/io/InputStream;",
                &[JValue::Object(&name)],
            )?
            .l()?;
        let buffer: JByteArray = env.new_byte_array(CHUNK)?;
        let mut chunk = vec![0i8; CHUNK as usize];
        let mut bytes = Vec::new();
        loop {
            let read = env
                .call_method(&stream, "read", "([B)I", &[JValue::Object(&buffer)])?
                .i()?;
            if read < 0 {
                break;
            }
            let read = &mut chunk[..read as usize];
            env.get_byte_array_region(&buffer, 0, read)?;
            bytes.extend(read.iter().map(|b| *b as u8));
        }
        env.call_method(&stream, "close", "()V", &[])?;
        Ok(bytes)
    })
}
