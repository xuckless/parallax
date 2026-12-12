//! Codes in a camera's pictures, read by rxing (a Rust port of ZXing), for targets whose OS has no scanner of its own.
//! Knows no OS: pictures in, codes out.

use std::collections::HashSet;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use rxing::helpers::detect_in_luma_with_hints;
use rxing::{BarcodeFormat, DecodeHints};

use crate::{Code, CodeFormat};

/// Our formats in rxing's names. To add one: its row, and its line in inlays/camera.toml.
const FORMATS: [(CodeFormat, BarcodeFormat); 8] = [
    (CodeFormat::Qr, BarcodeFormat::QR_CODE),
    (CodeFormat::Ean13, BarcodeFormat::EAN_13),
    (CodeFormat::Ean8, BarcodeFormat::EAN_8),
    (CodeFormat::Code128, BarcodeFormat::CODE_128),
    (CodeFormat::Code39, BarcodeFormat::CODE_39),
    (CodeFormat::Pdf417, BarcodeFormat::PDF_417),
    (CodeFormat::Aztec, BarcodeFormat::AZTEC),
    (CodeFormat::DataMatrix, BarcodeFormat::DATA_MATRIX),
];

/// A code the camera stops seeing for this long is told again when it comes back.
const GONE: Duration = Duration::from_secs(1);

/// A grey picture.
pub struct Frame {
    luma: Vec<u8>,
    size: [u32; 2],
}

impl Frame {
    /// From 32-bit BGRA rows, `stride` bytes apart.
    pub fn new(bgra: &[u8], stride: usize, size: [u32; 2]) -> Self {
        let [width, height] = size.map(|length| length as usize);
        let luma = bgra
            .chunks(stride.max(1))
            .take(height)
            .flat_map(|row| row.as_chunks::<4>().0.iter().take(width))
            .map(|pixel| {
                // Rec. 601's weights, of 256.
                let [blue, green, red, _] = pixel.map(u32::from);
                ((red * 77 + green * 150 + blue * 29) >> 8) as u8
            })
            .collect();
        Self { luma, size }
    }
}

/// Reads pictures until no more come, and tells each code once while it stays in view.
pub fn run(frames: &Receiver<(Frame, Vec<CodeFormat>)>, tell: impl Fn(Code)) {
    let mut seen: Option<(Code, Instant)> = None;
    while let Ok((frame, formats)) = frames.recv() {
        let Some(code) = read(frame, &formats) else {
            continue;
        };
        let now = Instant::now();
        let known = seen
            .as_ref()
            .is_some_and(|(last, at)| *last == code && now - *at < GONE);
        if !known {
            tell(code.clone());
        }
        seen = Some((code, now));
    }
}

fn read(frame: Frame, formats: &[CodeFormat]) -> Option<Code> {
    let wanted: HashSet<BarcodeFormat> = FORMATS
        .iter()
        .filter(|(ours, _)| formats.contains(ours))
        .map(|(_, theirs)| *theirs)
        .collect();
    let mut hints = DecodeHints {
        PossibleFormats: Some(wanted),
        ..Default::default()
    };
    let [width, height] = frame.size;
    // No code in the picture is an error to rxing.
    let found = detect_in_luma_with_hints(frame.luma, width, height, None, &mut hints).ok()?;
    let (format, _) = FORMATS
        .iter()
        .find(|(_, theirs)| theirs == found.getBarcodeFormat())?;
    Some(Code {
        format: *format,
        text: found.getText().to_owned().into(),
    })
}
