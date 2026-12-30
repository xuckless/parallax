//! GPUI's [`ClipboardItem`] to and from Java's `ClipboardFiles`: text, images and files (docs/android-clipboard.md).

use std::{fs, io, path::Path};

use gpui::{ClipboardEntry, ClipboardItem, ClipboardString, ExternalPaths, Image, ImageFormat};
use jni::{
    objects::{JObject, JObjectArray, JString, JValue},
    sys::jint,
};

use crate::{
    Error,
    jni_helpers::{read_string_array, string_array},
    platform::AndroidPlatform,
};

/// One item of a write, as Java takes it.
enum Value<'a> {
    Text(&'a str),
    Bytes(&'a [u8]),
}

impl AndroidPlatform {
    /// The primary clip. Kept until the clip changes, since GPUI's text fields ask on every frame their toolbar
    /// shows, and a read copies images and files.
    pub(crate) fn read_primary_clip(&self) -> Result<Option<ClipboardItem>, Error> {
        let Some(stamp) = self.platform_plugin(|env, plugin| {
            env.call_method(plugin, "getClipboardStamp", "()J", &[])?
                .j()
        })?
        else {
            return Ok(None);
        };
        // 0: no readable clip, or a system that does not stamp it.
        if let Some((_, item)) = self
            .clipboard
            .borrow()
            .as_ref()
            .filter(|(read, _)| stamp != 0 && *read == stamp)
        {
            return Ok(item.clone());
        }
        let pairs = self.platform_plugin(|env, plugin| {
            let array = env
                .call_method(plugin, "getClipboardEntries", "()[Ljava/lang/String;", &[])?
                .l()?;
            if array.is_null() {
                return Ok(Vec::new());
            }
            read_string_array(env, &JObjectArray::from(array))
        })?;
        let entries = entries(&pairs.unwrap_or_default());
        let item = (!entries.is_empty()).then_some(ClipboardItem { entries });
        self.clipboard.replace(Some((stamp, item.clone())));
        Ok(item)
    }

    /// Text alone goes as Flutter writes it; with images or files, every entry becomes an item of the clip.
    pub(crate) fn write_primary_clip(&self, item: &ClipboardItem) -> Result<(), Error> {
        self.clipboard.replace(None);
        if item
            .entries
            .iter()
            .all(|entry| matches!(entry, ClipboardEntry::String(_)))
        {
            let Some(text) = item.text() else {
                log::warn!("parallax: an empty item leaves the clipboard as it is");
                return Ok(());
            };
            self.platform_plugin(|env, plugin| {
                let text = env.new_string(text)?;
                env.call_method(
                    plugin,
                    "setClipboardData",
                    "(Ljava/lang/String;)V",
                    &[JValue::Object(&text)],
                )?;
                Ok(())
            })?;
            return Ok(());
        }

        let mut parts = Vec::new();
        for entry in &item.entries {
            match entry {
                ClipboardEntry::String(string) => {
                    parts.push(("text", Value::Text(&string.text)));
                }
                ClipboardEntry::Image(image) => {
                    parts.push((image.format.mime_type(), Value::Bytes(&image.bytes)));
                }
                ClipboardEntry::ExternalPaths(paths) => {
                    for path in paths.paths() {
                        let Some(path) = path.to_str() else {
                            return Err(Error::ClipboardRefused(format!(
                                "{} is not UTF-8",
                                path.display()
                            )));
                        };
                        parts.push(("file", Value::Text(path)));
                    }
                }
            }
        }
        let refused = self.platform_plugin(|env, plugin| {
            let kinds = string_array(env, parts.iter().map(|(kind, _)| *kind))?;
            let length = jint::try_from(parts.len()).unwrap_or(jint::MAX);
            let values = env.new_object_array(length, "java/lang/Object", JObject::null())?;
            for (index, (_, value)) in (0..).zip(&parts) {
                let value: JObject = match value {
                    Value::Text(text) => env.new_string(text)?.into(),
                    Value::Bytes(bytes) => env.byte_array_from_slice(bytes)?.into(),
                };
                env.set_object_array_element(&values, index, &value)?;
                env.delete_local_ref(value)?;
            }
            let refused = env
                .call_method(
                    plugin,
                    "setClipboardEntries",
                    "([Ljava/lang/String;[Ljava/lang/Object;)Ljava/lang/String;",
                    &[JValue::Object(&kinds), JValue::Object(&values)],
                )?
                .l()?;
            if refused.is_null() {
                return Ok(None);
            }
            Ok(Some(String::from(env.get_string(&JString::from(refused))?)))
        })?;
        match refused.flatten() {
            Some(reason) => Err(Error::ClipboardRefused(reason)),
            None => Ok(()),
        }
    }
}

/// GPUI's entries for Java's kind and value pairs, in order; files next to each other are one `ExternalPaths`.
fn entries(pairs: &[String]) -> Vec<ClipboardEntry> {
    let mut entries = Vec::new();
    for pair in pairs.chunks_exact(2) {
        let (kind, value) = (pair[0].as_str(), pair[1].as_str());
        match kind {
            "text" => entries.push(ClipboardEntry::String(ClipboardString::new(value.into()))),
            "file" => match entries.last_mut() {
                Some(ClipboardEntry::ExternalPaths(paths)) => paths.0.push(value.into()),
                _ => {
                    let mut paths = ExternalPaths::default();
                    paths.0.push(value.into());
                    entries.push(ClipboardEntry::ExternalPaths(paths));
                }
            },
            "refused" => log::error!("parallax: {}", Error::ClipboardRefused(value.into())),
            mime_type => match ImageFormat::from_mime_type(mime_type) {
                Some(format) => match take(Path::new(value)) {
                    Ok(bytes) => {
                        entries.push(ClipboardEntry::Image(Image::from_bytes(format, bytes)));
                    }
                    Err(error) => log::error!("parallax: cannot read a pasted image: {error}"),
                },
                None => log::error!("parallax: unknown clipboard entry {mime_type}"),
            },
        }
    }
    entries
}

/// Reads an image's copy and deletes it, with the directory of its own: the entry holds the bytes now.
fn take(copy: &Path) -> io::Result<Vec<u8>> {
    let bytes = fs::read(copy)?;
    if let Some(directory) = copy.parent()
        && let Err(error) = fs::remove_dir_all(directory)
    {
        log::warn!("parallax: cannot delete a pasted image's copy: {error}");
    }
    Ok(bytes)
}
