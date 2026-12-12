//! The video ladder: the HLS master's variants (the progressive MP4s tools/encode-video.sh wrote) and which one a
//! player fetches.

/// The HLS master tools/encode-video.sh wrote: the ladder every player picks from, so the app and the files never
/// disagree.
const MASTER: &str = include_str!("../../assets/video/master.m3u8");

/// Codec families by their CODECS prefix, newest first: the order they are preferred in. To add a codec: a row here, its
/// rungs in tools/encode-video.sh and an arm in `Rung::plays`.
const CODECS: [(&str, Codec); 3] = [
    ("av01", Codec::Av1),
    ("hvc1", Codec::Hevc),
    ("avc1", Codec::H264),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Codec {
    Av1,
    Hevc,
    H264,
}

/// One variant of the master: its file is `video/<name>.mp4`, its media playlist `video/<name>.m3u8`.
#[derive(Clone, Debug)]
pub struct Rung {
    name: &'static str,
    codec: Codec,
    /// The CODECS attribute, video and audio.
    #[cfg_attr(
        not(target_family = "wasm"),
        expect(dead_code, reason = "only a browser is asked by it")
    )]
    codecs: &'static str,
    width: u32,
}

impl Rung {
    pub fn file(&self) -> String {
        format!("video/{}.mp4", self.name)
    }

    /// Whether this target decodes it, in hardware where the OS is ours to know.
    fn plays(&self) -> bool {
        cfg_select! {
            target_family = "wasm" => {
                use web_sys::wasm_bindgen::JsCast as _;
                web_sys::window()
                    .and_then(|window| window.document()?.create_element("video").ok())
                    .and_then(|video| video.dyn_into::<web_sys::HtmlMediaElement>().ok())
                    .is_some_and(|video| {
                        let kind = format!("video/mp4; codecs=\"{}\"", self.codecs);
                        !video.can_play_type(&kind).is_empty()
                    })
            }
            // AV1 is in hardware on recent phones and Macs only, and the player takes no second source to fall back to.
            any(target_os = "macos", target_os = "ios", target_os = "android") => {
                self.codec != Codec::Av1
            }
            // Media Foundation's HEVC and AV1 are Store extensions.
            _ => self.codec == Codec::H264,
        }
    }
}

/// The master's variants, in its order.
fn ladder() -> Vec<Rung> {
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
            let (_, codec) = *CODECS
                .iter()
                .find(|(prefix, _)| codecs.starts_with(prefix))?;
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
    /// The rung for this want, of the newest codec that plays here: the narrowest at least ~90 % of the width (a CDN's
    /// rule: never upscale much), else the widest; with `lowest`, the narrowest.
    pub fn rung(&self) -> Option<Rung> {
        let mut rungs = ladder();
        let of = |codec| rungs.iter().any(|r| r.codec == codec && r.plays());
        let (_, codec) = *CODECS.iter().find(|(_, codec)| of(*codec))?;
        rungs.retain(|r| r.codec == codec);
        rungs.sort_by_key(|r| r.width);
        let fits = rungs.iter().find(|r| r.width as f32 >= self.width * 0.9);
        match self.lowest {
            true => rungs.first(),
            false => fits.or(rungs.last()),
        }
        .cloned()
    }
}
