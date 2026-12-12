//! A photo as a JPEG file, with Windows' own encoder.

use std::time::{SystemTime, UNIX_EPOCH};

use parallax_inlay::windows::Pixels;
use windows::Win32::Foundation::GENERIC_WRITE;
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_ContainerFormatJpeg, GUID_WICPixelFormat24bppBGR,
    GUID_WICPixelFormat32bppBGR, IWICImagingFactory, WICBitmapEncoderNoCache,
    WICConvertBitmapSource,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::core::{Error, HSTRING, Result};

/// Writes `pixels` to a new file in the temporary directory.
pub fn write(pixels: Pixels) -> Result<String> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |now| now.as_nanos());
    let path = std::env::temp_dir().join(format!("photo-{}-{now}.jpg", std::process::id()));
    let [width, height] = pixels.size;
    // SAFETY: plain calls on live objects, on a thread in COM's multithreaded apartment; the bitmap copies the bytes,
    // whose length it checks, and the out pointers outlive their call.
    unsafe {
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let bitmap = factory.CreateBitmapFromMemory(
            width,
            height,
            &GUID_WICPixelFormat32bppBGR,
            pixels.stride as u32,
            pixels.bytes,
        )?;
        // What a JPEG holds.
        let picture = WICConvertBitmapSource(&GUID_WICPixelFormat24bppBGR, &bitmap)?;
        let stream = factory.CreateStream()?;
        stream.InitializeFromFilename(&HSTRING::from(path.as_path()), GENERIC_WRITE.0)?;
        let encoder = factory.CreateEncoder(&GUID_ContainerFormatJpeg, std::ptr::null())?;
        encoder.Initialize(&stream, WICBitmapEncoderNoCache)?;
        let mut frame = None;
        encoder.CreateNewFrame(&mut frame, std::ptr::null_mut())?;
        let frame = frame.ok_or_else(Error::empty)?;
        frame.Initialize(None)?;
        frame.WriteSource(&picture, std::ptr::null())?;
        frame.Commit()?;
        encoder.Commit()?;
    }
    Ok(path.to_string_lossy().into_owned())
}
