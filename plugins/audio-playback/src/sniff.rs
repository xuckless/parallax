//! What kind of sound file bytes are, from their first ones: AVFoundation goes by a file's extension, Safari by a type.

/// The extension and MIME type of a sound file that starts like this. To know another kind: a row.
pub(crate) fn kind(bytes: &[u8]) -> Option<(&'static str, &'static str)> {
    // Any four bytes, a RIFF or IFF chunk's size, are `????`.
    const KINDS: [(&[u8], &str, &str); 8] = [
        (b"RIFF????WAVE", "wav", "audio/wav"),
        (b"FORM????AIF", "aiff", "audio/aiff"),
        (b"caff", "caf", "audio/x-caf"),
        (b"fLaC", "flac", "audio/flac"),
        (b"OggS", "ogg", "audio/ogg"),
        (b"????ftyp", "m4a", "audio/mp4"),
        (b"#!AMR", "amr", "audio/amr"),
        (b"ID3", "mp3", "audio/mpeg"),
    ];
    let starts = |start: &[u8]| {
        bytes.len() >= start.len() && start.iter().zip(bytes).all(|(s, b)| *s == b'?' || s == b)
    };
    KINDS
        .iter()
        .find(|(start, ..)| starts(start))
        .map(|(_, extension, mime)| (*extension, *mime))
        .or(match bytes {
            [0xff, 0xf1 | 0xf9, ..] => Some(("aac", "audio/aac")),
            [0xff, 0xe0..=0xff, ..] => Some(("mp3", "audio/mpeg")),
            _ => None,
        })
}
