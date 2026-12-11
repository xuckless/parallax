//! The video ladder: the HLS master's variants (the progressive MP4s tools/encode-video.sh wrote) and which one a
//! player fetches.

/// The HLS master tools/encode-video.sh wrote: the ladder every player picks from, so the app and the files never
/// disagree.
const MASTER: &str = include_str!("../../assets/video/master.m3u8");

/// Codec families by their CODECS prefix, newest first: the order players prefer them in. (prefix, which is also the
/// MP4 sample entry and VideoToolbox's `CMVideoCodecType` four-character code, codec, Android MediaCodec MIME). To add a codec: a row here and its rungs in tools/encode-video.sh.
pub const CODECS: [(&str, Codec, &str); 3] = [
    ("av01", Codec::Av1, "video/av01"),
    ("hvc1", Codec::Hevc, "video/hevc"),
    ("avc1", Codec::H264, "video/avc"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Codec {
    Av1,
    Hevc,
    H264,
}

/// One variant of the master: its file is `video/<name>.mp4`, its media playlist `video/<name>.m3u8`.
#[derive(Clone, Debug)]
pub struct Rung {
    pub name: &'static str,
    pub codec: Codec,
    /// The CODECS attribute, video and audio: a `<source type>`'s `codecs=`.
    #[cfg_attr(
        not(target_family = "wasm"),
        allow(dead_code, reason = "only the web's <source type> reads it")
    )]
    pub codecs: &'static str,
    pub width: u32,
}

impl Rung {
    pub fn file(&self) -> String {
        format!("video/{}.mp4", self.name)
    }
}

/// The master's variants, in its order.
pub fn ladder() -> Vec<Rung> {
    let attribute = |line: &'static str, key: &str| {
        let start = line.find(&format!("{key}="))? + key.len() + 1;
        let rest = &line[start..];
        Some(match rest.strip_prefix('"') {
            Some(quoted) => &quoted[..quoted.find('"')?],
            None => &rest[..rest.find(',').unwrap_or(rest.len())],
        })
    };
    let mut lines = MASTER.lines();
    let mut rungs = Vec::new();
    while let Some(line) = lines.next() {
        let Some(info) = line.strip_prefix("#EXT-X-STREAM-INF:") else {
            continue;
        };
        let rung = (|| {
            let codecs = attribute(info, "CODECS")?;
            let codec = CODECS
                .iter()
                .find(|(prefix, ..)| codecs.starts_with(prefix))?
                .1;
            let width = attribute(info, "RESOLUTION")?
                .split('x')
                .next()?
                .parse()
                .ok()?;
            let name = lines.next()?.strip_suffix(".m3u8")?;
            Some(Rung {
                name,
                codec,
                codecs,
                width,
            })
        })();
        rungs.extend(rung);
    }
    rungs
}

/// What a player should fetch: the rung for this many pixels across, or the lowest (data saver).
#[derive(Clone, Copy, Debug)]
pub struct Want {
    pub width: f32,
    pub lowest: bool,
}

impl Want {
    /// `codec`'s rung for this want: the narrowest at least ~90 % of the width (a CDN's rule: never upscale much),
    /// else the widest; with `lowest`, the narrowest.
    pub fn rung(&self, codec: Codec) -> Option<Rung> {
        let mut rungs: Vec<Rung> = ladder().into_iter().filter(|r| r.codec == codec).collect();
        rungs.sort_by_key(|r| r.width);
        let fits = rungs.iter().find(|r| r.width as f32 >= self.width * 0.9);
        match self.lowest {
            true => rungs.first(),
            false => fits.or(rungs.last()),
        }
        .cloned()
    }
}
