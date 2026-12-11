//! paraphrase-images: Paraphrase's pictures, rendered and encoded as a social app's CDN serves them. See
//! Cargo.toml for how to run it. Writes `../assets/images/*` and `../src/art/catalog.rs` (the app's table of every
//! file, its size, alt text and BlurHash). `--preview <dir>` writes one PNG per picture there instead (fast, for
//! looking at the art); `--only <text>` limits either to pictures whose name contains it.
//!
//! To add a picture: a row in `PHOTOS` (or `HDR`), then rerun. Its enum variant appears in the catalog.

mod blurhash;
mod hdr;
mod paint;
mod portrait;

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use paint::{CatPlace, Rgb, Scene, Shader, UiKind};
use portrait::{Avatar, Extra, Hair, Logo};

/// How a file is encoded. The app's `Encoding` has the same variants.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Encoding {
    /// 8-bit 4:2:0 AVIF, BT.709, sRGB transfer: what CDNs serve by default.
    Avif,
    /// Lossy WebP: the fallback for clients without AVIF.
    Webp,
    /// 10-bit 4:2:0 AVIF, BT.2020 primaries, PQ transfer (colr nclx 9/16/9).
    AvifPq,
    /// An SDR JPEG with a gain map (Ultra HDR v1).
    UltraHdr,
}

/// Each encoding's file suffix and its encoder quality (libaom CRF; WebP and JPEG quality), as CDNs tune them:
/// smaller renditions a little higher quality. To add an encoding: a variant and a row.
const ENCODINGS: [(Encoding, &str, u32); 4] = [
    (Encoding::Avif, ".avif", 24),
    (Encoding::Webp, ".webp", 80),
    (Encoding::AvifPq, "-pq.avif", 20),
    (Encoding::UltraHdr, "-uhdr.jpg", 84),
];

/// What a picture is, and the renditions (encoding, width) a CDN keeps of it. To add a kind: a variant and a row.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Photo,
    Hdr,
    Avatar,
    Banner,
}

const LADDERS: [(Kind, &[(Encoding, u32)]); 4] = [
    (
        Kind::Photo,
        &[
            (Encoding::Avif, 360),
            (Encoding::Avif, 680),
            (Encoding::Avif, 1440),
            (Encoding::Webp, 680),
        ],
    ),
    (
        Kind::Hdr,
        &[
            (Encoding::AvifPq, 680),
            (Encoding::AvifPq, 1440),
            (Encoding::UltraHdr, 680),
            (Encoding::UltraHdr, 1440),
        ],
    ),
    (Kind::Avatar, &[(Encoding::Avif, 96), (Encoding::Avif, 200)]),
    (
        Kind::Banner,
        &[(Encoding::Avif, 600), (Encoding::Avif, 1500)],
    ),
];

/// What draws a picture.
#[derive(Clone, Copy)]
enum Source {
    Scene(Scene, u64),
    Avatar(Avatar),
}

struct Spec {
    kind: Kind,
    /// The file stem (`harbour-dawn`) and the catalog's enum variant (`HarbourDawn`; empty for avatars, banners).
    name: String,
    variant: &'static str,
    source: Source,
    /// Width : height.
    aspect: (u32, u32),
    alt: String,
}

const DAWN: [u32; 4] = [0x1D2B53, 0x7E5A9B, 0xF5A97F, 0xFFD9A0];
const PINK_DAWN: [u32; 4] = [0x24345E, 0xC46A7E, 0xFFB38A, 0xFFE0B0];
const DAY: [u32; 4] = [0x2F6FB0, 0x7FB7E0, 0xD8ECF5, 0xFFF4D6];
const DUSK: [u32; 4] = [0x10102A, 0x5A2A6E, 0xFF7A45, 0xFFC27A];
const BLUE_HOUR: [u32; 4] = [0x0E1A3A, 0x34507E, 0xA88BB3, 0xFFD3A8];
const COLD: [u32; 4] = [0x0B2545, 0x3E7CB1, 0xBFD7EA, 0xFFFFFF];
const WARM: [u32; 5] = [0x2A0F0A, 0xFF4A1C, 0xFF9A3C, 0xFFD56B, 0xF2E3C9];
const VIOLET: [u32; 5] = [0x10002B, 0x5A189A, 0x9D4EDD, 0xFF7AB6, 0xFFC4A8];
const SEA: [u32; 5] = [0x001219, 0x005F73, 0x0A9396, 0x94D2BD, 0xE9D8A6];
const SPACE: [u32; 5] = [0x05060F, 0x1C2541, 0x5BC0BE, 0xFF9A3C, 0xE0FBFC];
const LEAF: [u32; 5] = [0x0B1A12, 0x1F5A32, 0x4E9A48, 0xC3E88D, 0xF2F7E8];

fn land(sky: [u32; 4], water: bool, cranes: bool, pines: bool, sun: f32) -> Scene {
    Scene::Landscape {
        sky,
        water,
        cranes,
        pines,
        sun,
        horizon: if water { 0.6 } else { 0.72 },
    }
}

/// The feed's photos: (variant, stem, scene, seed, aspect, alt). Posts name them by variant (src/data.rs).
fn photos() -> Vec<(
    &'static str,
    &'static str,
    Scene,
    u64,
    (u32, u32),
    &'static str,
)> {
    vec![
        (
            "AppScreens",
            "app-screens",
            Scene::Ui {
                kind: UiKind::Phones,
            },
            1,
            (4, 3),
            "Three phone screens of a short onboarding flow on a peach background",
        ),
        (
            "TrailDawn",
            "trail-dawn",
            land(PINK_DAWN, false, false, false, 0.12),
            2,
            (3, 4),
            "Mountain ridges in layers under a pink dawn sky",
        ),
        (
            "AlpineLake",
            "alpine-lake",
            land(DAY, true, false, true, 0.3),
            3,
            (4, 3),
            "A still alpine lake below pine trees and blue mountains",
        ),
        (
            "RidgeLine",
            "ridge-line",
            land(COLD, false, false, false, 0.25),
            4,
            (1, 1),
            "Snowy blue ridges fading into a pale sky",
        ),
        (
            "SummitDusk",
            "summit-dusk",
            land(DUSK, false, false, false, 0.06),
            5,
            (16, 9),
            "A low orange sun behind dark mountain ridges at dusk",
        ),
        (
            "CatKeys",
            "cat-keys",
            Scene::Cat {
                place: CatPlace::Keyboard,
            },
            6,
            (1, 1),
            "An illustrated cat sitting on a keyboard",
        ),
        (
            "CatWindow",
            "cat-window",
            Scene::Cat {
                place: CatPlace::Window,
            },
            7,
            (3, 4),
            "A cat silhouette in a window under the moon",
        ),
        (
            "SkeletonRows",
            "skeleton-rows",
            Scene::Ui {
                kind: UiKind::Skeleton,
            },
            8,
            (16, 9),
            "Grey skeleton rows of a loading feed on a dark screen",
        ),
        (
            "Monstera",
            "monstera",
            Scene::Plants { shelf: false },
            9,
            (3, 4),
            "A monstera plant with big split leaves in a terracotta pot",
        ),
        (
            "PlantShelf",
            "plant-shelf",
            Scene::Plants { shelf: true },
            10,
            (1, 1),
            "Two shelves of small potted plants",
        ),
        (
            "HarbourDawn",
            "harbour-dawn",
            land(DAWN, true, true, false, 0.08),
            11,
            (16, 9),
            "Harbour cranes silhouetted against a dawn sky over calm water",
        ),
        (
            "VelocityChart",
            "velocity-chart",
            Scene::Chart,
            12,
            (16, 9),
            "A bar chart shaped like a snowy mountain range at sunset",
        ),
        (
            "MoodGrain",
            "mood-grain",
            Scene::Mesh { palette: WARM },
            13,
            (1, 1),
            "Warm grainy colour fields in orange and cream",
        ),
        (
            "MoodShapes",
            "mood-shapes",
            Scene::Bauhaus { palette: WARM },
            14,
            (1, 1),
            "Flat orange and cream circles and bars on paper",
        ),
        (
            "MoodMesh",
            "mood-mesh",
            Scene::Mesh { palette: VIOLET },
            15,
            (3, 4),
            "Soft violet and pink gradient blobs",
        ),
        (
            "MoodMark",
            "mood-mark",
            Scene::Mark {
                bright: 1.,
                tint: 0xFF4A1C,
            },
            16,
            (1, 1),
            "The Parallax mark lit orange on a dark floor",
        ),
        (
            "DebugOverlay",
            "debug-overlay",
            Scene::Ui {
                kind: UiKind::Padding,
            },
            17,
            (4, 3),
            "UI cards with a debug overlay painting their padding",
        ),
        (
            "CoffeeTop",
            "coffee-top",
            Scene::Coffee,
            18,
            (1, 1),
            "A cup of coffee from above with latte art, beans on a wooden table",
        ),
        (
            "CoffeeBeans",
            "coffee-beans",
            Scene::Beans { bag: false },
            19,
            (4, 3),
            "Roasted coffee beans scattered on wood",
        ),
        (
            "NeonStreet",
            "neon-street",
            Scene::NeonCity { hdr: false },
            20,
            (3, 4),
            "A city street at night with lit windows and neon signs reflected on wet asphalt",
        ),
        (
            "CiGreen",
            "ci-green",
            Scene::Ui {
                kind: UiKind::Checks,
            },
            21,
            (16, 9),
            "A wall of green check marks and one red cross",
        ),
        (
            "RainGlass",
            "rain-glass",
            Scene::Rain { palette: SEA },
            22,
            (3, 4),
            "Raindrops on a window over soft teal colour",
        ),
        (
            "GradientDusk",
            "gradient-dusk",
            Scene::Mesh { palette: VIOLET },
            23,
            (1, 1),
            "A dusky violet gradient",
        ),
        (
            "GradientSea",
            "gradient-sea",
            Scene::Mesh { palette: SEA },
            24,
            (1, 1),
            "A teal and sand gradient",
        ),
        (
            "BeanBag",
            "bean-bag",
            Scene::Beans { bag: true },
            25,
            (4, 5),
            "A black bag of coffee with an orange label among beans",
        ),
        (
            "DeskCat",
            "desk-cat",
            Scene::Cat {
                place: CatPlace::Desk,
            },
            26,
            (16, 9),
            "A desk with a monitor of code, a plant and a cat",
        ),
        (
            "OrbSea",
            "orb-sea",
            Scene::Orbs { palette: VIOLET },
            27,
            (16, 9),
            "A sea of soft glossy orbs, near ones sharp and far ones blurred",
        ),
        (
            "Confetti",
            "confetti",
            Scene::Confetti,
            28,
            (1, 1),
            "A big mug of coffee under falling confetti",
        ),
        (
            "PaperSketch",
            "paper-sketch",
            Scene::Sketch,
            29,
            (4, 3),
            "Pencil wireframes of two phone screens on paper, two pens beside them",
        ),
        (
            "HarbourCranes",
            "harbour-cranes",
            land(PINK_DAWN, true, true, false, 0.18),
            30,
            (3, 4),
            "Old harbour cranes in soft morning light",
        ),
        (
            "AbstractTuesday",
            "abstract-tuesday",
            Scene::Bauhaus {
                palette: [0x1D3557, 0xE63946, 0x457B9D, 0xF1C453, 0xF1FAEE],
            },
            31,
            (1, 1),
            "Flat red, blue and yellow shapes on paper",
        ),
        (
            "LakeMirror",
            "lake-mirror",
            land(BLUE_HOUR, true, false, true, 0.1),
            32,
            (16, 9),
            "A lake mirroring pines and a blue-hour sky",
        ),
        (
            "LakeDusk",
            "lake-dusk",
            land(DUSK, true, false, false, 0.05),
            33,
            (3, 4),
            "A lake at dusk with an orange sun on the water",
        ),
        (
            "OrbitStudy",
            "orbit-study",
            Scene::Orbits { palette: SPACE },
            34,
            (4, 3),
            "A banded planet with moons on tilted orbits",
        ),
        (
            "LeafMesh",
            "leaf-mesh",
            Scene::Mesh { palette: LEAF },
            35,
            (4, 3),
            "Soft green colour fields",
        ),
    ]
}

/// The HDR photos, as `photos`.
fn hdr_photos() -> Vec<(
    &'static str,
    &'static str,
    Scene,
    u64,
    (u32, u32),
    &'static str,
)> {
    vec![
        (
            "HdrSunset",
            "hdr-sunset",
            Scene::HdrSunset,
            41,
            (16, 10),
            "A sun on the horizon over water, its streak far brighter than white",
        ),
        (
            "HdrNeon",
            "hdr-neon",
            Scene::HdrNeon,
            42,
            (16, 10),
            "Neon tubes in pink, cyan and amber glowing on a brick wall",
        ),
        (
            "HdrMark",
            "hdr-mark",
            Scene::Mark {
                bright: 5.,
                tint: 0xFFFFFF,
            },
            43,
            (16, 10),
            "The Parallax mark glowing in white light on a dark floor",
        ),
    ]
}

/// Skin tones, hair colours and grounds for the portraits.
const SKIN: [u32; 6] = [0xF6D7C3, 0xEDC1A0, 0xD9A07A, 0xB97A55, 0x8D5A3B, 0x5E3B28];
const HAIR: [u32; 8] = [
    0x1B1B1F, 0x3B2A20, 0x7A4A2A, 0xC98A3A, 0xB5462E, 0xC8C8CC, 0xFF4A1C, 0x6B5BD6,
];
const GROUND: [u32; 8] = [
    0xFFB38A, 0x9AD1D4, 0xC3B1E1, 0xF2D388, 0xA7D7A9, 0xF4A6A6, 0x8FB8ED, 0xE8E2D6,
];

/// One avatar per person in the app's `USERS` (src/data.rs), same order: a face (skin, hair, hair colour, shirt,
/// ground, extra), an organisation's logo, or the cat.
fn avatars() -> Vec<Avatar> {
    use Extra as E;
    use Hair as H;
    let f = |skin: usize, hair: Hair, hc: usize, shirt: u32, ground: usize, extra: Extra| {
        Avatar::Face {
            skin: SKIN[skin],
            hair,
            hair_colour: HAIR[hc],
            shirt,
            ground: GROUND[ground],
            extra,
        }
    };
    let logo = |kind, fg, ground| Avatar::Logo { kind, fg, ground };
    vec![
        f(1, H::Short, 1, 0xFF4A1C, 0, E::None),        // Robin Vale
        f(0, H::Long, 3, 0x2B4C7E, 1, E::None),         // Mara Lindqvist
        f(1, H::Short, 0, 0x26262B, 3, E::Headphones),  // Theo Nakamura
        f(3, H::Long, 0, 0xE63946, 2, E::Earrings),     // Priya Raman
        f(0, H::Buzz, 2, 0x3E7CB1, 4, E::Glasses),      // Oskar Brandt
        f(5, H::Curly, 0, 0xF2C14E, 5, E::Earrings),    // Lena Okoye
        f(0, H::Short, 4, 0x4E9A48, 6, E::Beard),       // Sam Whitfield
        f(2, H::Bob, 1, 0xC46A7E, 7, E::None),          // Ines Carvalho
        logo(Logo::Kettle, 0xF5F0E8, 0x2CB67D),         // Kettle
        logo(Logo::Weekly, 0xFFFFFF, 0x1D3557),         // Dev Weekly
        f(1, H::Short, 2, 0x5A189A, 3, E::Glasses),     // Jonah Feld
        f(1, H::Bun, 0, 0xF4A6A6, 1, E::None),          // Aiko Mori
        f(3, H::Short, 0, 0x2A9D8F, 0, E::Beard),       // Rafael Duarte
        f(5, H::Buzz, 0, 0xFF9A3C, 2, E::Glasses),      // Grace Mbeki
        logo(Logo::Owl, 0xFFD56B, 0x1A1530),            // Night Owl Coffee
        f(0, H::Short, 3, 0x26262B, 5, E::None),        // Felix Hartmann
        f(0, H::Bob, 0, 0xE8E2D6, 4, E::Earrings),      // Zoe Laurent
        logo(Logo::Pixels, 0x1D1D24, 0xE8E2D6),         // Open Pixel Society
        f(0, H::Bald, 1, 0x3B4A5C, 6, E::Beard),        // Marcus Reid
        f(0, H::Ponytail, 3, 0x7F5AF0, 3, E::None),     // Hana Kowalski
        f(2, H::Curly, 1, 0xF1C453, 1, E::Headphones),  // Benji Cole
        f(2, H::Long, 0, 0x0A9396, 0, E::None),         // Yara Haddad
        logo(Logo::Bakery, 0xF2C14E, 0x7A3E1E),         // The Byte Bakery
        f(0, H::Short, 5, 0xB5462E, 2, E::None),        // Nils Eriksen
        f(1, H::Long, 0, 0xFF8FB1, 6, E::Glasses),      // Chloe Tan
        logo(Logo::Pebble, 0xF4EFE6, 0x6C8EAD),         // Pebble Labs
        f(3, H::Short, 0, 0x1D3557, 7, E::Beard),       // Omar Siddiqui
        f(1, H::Curly, 1, 0x2CB67D, 5, E::None),        // Luca Moretti
        f(0, H::Bun, 4, 0x3E7CB1, 3, E::Glasses),       // Ada Fernsby
        f(5, H::Buzz, 0, 0xFFB38A, 4, E::None),         // Kofi Mensah
        f(0, H::Long, 4, 0x2A9D8F, 6, E::None),         // Saoirse Byrne
        f(4, H::Short, 0, 0xF4A261, 1, E::Glasses),     // Ravi Menon
        f(0, H::Ponytail, 7, 0x1B1B1F, 2, E::Earrings), // Elena Petrova
        logo(Logo::Tide, 0xFFFFFF, 0x2F6FB0),           // Tide Weather
        f(3, H::Curly, 0, 0xE63946, 0, E::None),        // Mateo Rojas
        f(0, H::Bob, 3, 0x6B5BD6, 7, E::Glasses),       // Nora Fischer
        Avatar::Cat,                                    // Pixel the Cat
        f(1, H::Bob, 0, 0xFF4A1C, 5, E::None),          // Wen Li
        f(0, H::Short, 6, 0x26262B, 4, E::None),        // Hugo Laine
        f(5, H::Bun, 0, 0x4E9A48, 3, E::Earrings),      // Amara Diallo
    ]
}

/// A profile banner per person, by index: the scene for person `i` is row `i % len`.
fn banner(i: usize) -> Scene {
    let rows = [
        land(DUSK, true, false, false, 0.08),
        Scene::Mesh { palette: WARM },
        Scene::Orbits { palette: SPACE },
        land(COLD, false, false, false, 0.2),
        Scene::Mesh { palette: SEA },
        Scene::NeonCity { hdr: false },
        Scene::Bauhaus {
            palette: [0x1D3557, 0xE63946, 0x457B9D, 0xF1C453, 0xF1FAEE],
        },
        land(BLUE_HOUR, true, false, true, 0.1),
        Scene::Mesh { palette: VIOLET },
        Scene::Orbs { palette: SEA },
        land(PINK_DAWN, false, false, false, 0.12),
        Scene::Mesh { palette: LEAF },
    ];
    rows[i % rows.len()]
}

fn specs() -> Vec<Spec> {
    let mut out = Vec::new();
    for (kind, list) in [(Kind::Photo, photos()), (Kind::Hdr, hdr_photos())] {
        for (variant, name, scene, seed, aspect, alt) in list {
            out.push(Spec {
                kind,
                name: name.into(),
                variant,
                source: Source::Scene(scene, seed),
                aspect,
                alt: alt.into(),
            });
        }
    }
    for (i, avatar) in avatars().into_iter().enumerate() {
        let alt = match avatar {
            Avatar::Face { .. } => "An illustrated portrait",
            Avatar::Logo { .. } => "A logo",
            Avatar::Cat => "An illustrated black cat",
        };
        out.push(Spec {
            kind: Kind::Avatar,
            name: format!("avatar-{i:02}"),
            variant: "",
            source: Source::Avatar(avatar),
            aspect: (1, 1),
            alt: alt.into(),
        });
        out.push(Spec {
            kind: Kind::Banner,
            name: format!("banner-{i:02}"),
            variant: "",
            source: Source::Scene(banner(i), 1000 + i as u64 * 7),
            aspect: (3, 1),
            alt: "A profile banner".into(),
        });
    }
    out
}

/// Renders `shader` at `w` × `h`, supersampled (3 × 3 below 400 px wide, else 2 × 2), on every core.
fn render(shader: &Shader, w: usize, h: usize) -> Vec<Rgb> {
    let ss = if w < 400 { 3 } else { 2 };
    let px = 1. / h as f32;
    let mut out = vec![[0.; 3]; w * h];
    let threads = std::thread::available_parallelism()
        .map_or(4, |n| n.get())
        .min(8);
    let rows_per = h.div_ceil(threads);
    std::thread::scope(|scope| {
        for (chunk_index, chunk) in out.chunks_mut(rows_per * w).enumerate() {
            scope.spawn(move || {
                for (i, pixel) in chunk.iter_mut().enumerate() {
                    let (x, y) = (i % w, chunk_index * rows_per + i / w);
                    let mut sum = [0.; 3];
                    for sy in 0..ss {
                        for sx in 0..ss {
                            let u = (x as f32 + (sx as f32 + 0.5) / ss as f32) * px;
                            let v = (y as f32 + (sy as f32 + 0.5) / ss as f32) * px;
                            sum = paint::add(sum, shader(u, v, px));
                        }
                    }
                    *pixel = paint::scale(sum, 1. / (ss * ss) as f32);
                }
            });
        }
    });
    out
}

fn srgb(v: f32) -> f32 {
    let v = v.clamp(0., 1.);
    if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1. / 2.4) - 0.055
    }
}

/// A binary PPM (P6), 16-bit when `deep`, from 0..1 signal values.
fn ppm(
    path: &Path,
    w: usize,
    h: usize,
    pixels: impl Iterator<Item = Rgb>,
    deep: bool,
) -> std::io::Result<()> {
    let max = if deep { 65535. } else { 255. };
    let mut bytes = format!("P6\n{w} {h}\n{}\n", max as u32).into_bytes();
    for p in pixels {
        for v in p {
            let q = (v.clamp(0., 1.) * max).round() as u16;
            match deep {
                true => bytes.extend_from_slice(&q.to_be_bytes()),
                false => bytes.push(q as u8),
            }
        }
    }
    std::fs::write(path, bytes)
}

/// A binary PGM (P5) from 8-bit values.
fn pgm(path: &Path, w: usize, h: usize, values: &[u8]) -> std::io::Result<()> {
    let mut bytes = format!("P5\n{w} {h}\n255\n").into_bytes();
    bytes.extend_from_slice(values);
    std::fs::write(path, bytes)
}

fn run(command: &mut Command) -> Result<(), String> {
    let output = command.output().map_err(|e| format!("{command:?}: {e}"))?;
    match output.status.success() {
        true => Ok(()),
        false => Err(format!(
            "{command:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        )),
    }
}

fn ffmpeg(input: &Path, output: &Path, args: &[&str]) -> Result<(), String> {
    run(Command::new("ffmpeg")
        .args(["-loglevel", "error", "-y", "-i"])
        .arg(input)
        .args(args)
        .arg(output))
}

/// ffmpeg's arguments per encoding (8-bit SDR and PQ HDR through its scaler's colour matrix, so the YUV is what
/// the colr box says).
fn encode(encoding: Encoding, quality: u32, input: &Path, output: &Path) -> Result<(), String> {
    let q = quality.to_string();
    match encoding {
        Encoding::Avif => ffmpeg(
            input,
            output,
            &[
                "-vf",
                "scale=out_color_matrix=bt709:out_range=tv,setparams=color_primaries=bt709:color_trc=iec61966-2-1:colorspace=bt709:range=tv",
                "-pix_fmt",
                "yuv420p",
                "-c:v",
                "libaom-av1",
                "-still-picture",
                "1",
                "-crf",
                &q,
                "-cpu-used",
                "3",
                "-color_primaries",
                "bt709",
                "-color_trc",
                "iec61966-2-1",
                "-colorspace",
                "bt709",
                "-color_range",
                "tv",
            ],
        ),
        Encoding::AvifPq => ffmpeg(
            input,
            output,
            &[
                "-vf",
                "scale=out_color_matrix=bt2020:out_range=tv,setparams=color_primaries=bt2020:color_trc=smpte2084:colorspace=bt2020nc:range=tv",
                "-pix_fmt",
                "yuv420p10le",
                "-c:v",
                "libaom-av1",
                "-still-picture",
                "1",
                "-crf",
                &q,
                "-cpu-used",
                "3",
                "-color_primaries",
                "bt2020",
                "-color_trc",
                "smpte2084",
                "-colorspace",
                "bt2020nc",
                "-color_range",
                "tv",
            ],
        ),
        Encoding::Webp => ffmpeg(
            input,
            output,
            &["-c:v", "libwebp", "-quality", &q, "-compression_level", "6"],
        ),
        Encoding::UltraHdr => Err("Ultra HDR is assembled, not encoded".into()),
    }
}

fn jpeg(input: &Path, output: &Path, quality: u32) -> Result<Vec<u8>, String> {
    run(Command::new("magick")
        .arg(input)
        .args([
            "-sampling-factor",
            "4:2:0",
            "-quality",
            &quality.to_string(),
            "-strip",
        ])
        .arg(output))?;
    std::fs::read(output).map_err(|e| e.to_string())
}

/// The Ultra HDR JPEG of HDR `light`: the tone mapped SDR base, a quarter-size gain map of luminance boosts.
fn ultra_hdr(
    light: &[Rgb],
    w: usize,
    h: usize,
    quality: u32,
    tmp: &Path,
    out: &Path,
) -> Result<(), String> {
    let peak = light
        .iter()
        .map(|c| hdr::luminance(*c))
        .fold(1f32, f32::max);
    let sdr: Vec<Rgb> = light.iter().map(|c| hdr::tone_map(*c, peak)).collect();
    let base_ppm = tmp.join("base.ppm");
    ppm(&base_ppm, w, h, sdr.iter().map(|c| c.map(srgb)), false).map_err(|e| e.to_string())?;
    let base = jpeg(&base_ppm, &tmp.join("base.jpg"), quality)?;
    // Gains per 4 × 4 block (the mean of log2 boosts), then their range.
    let (mw, mh) = (w.div_ceil(4), h.div_ceil(4));
    let mut gains = vec![0f32; mw * mh];
    for (i, g) in gains.iter_mut().enumerate() {
        let (bx, by) = (i % mw * 4, i / mw * 4);
        let mut sum = 0.;
        let mut n = 0.;
        for y in by..(by + 4).min(h) {
            for x in bx..(bx + 4).min(w) {
                sum += hdr::compute_gain(
                    hdr::luminance(sdr[y * w + x]),
                    hdr::luminance(light[y * w + x]),
                );
                n += 1.;
            }
        }
        *g = sum / n;
    }
    let min = gains.iter().copied().fold(0f32, f32::min);
    let max = gains.iter().copied().fold(0.01f32, f32::max);
    let map: Vec<u8> = gains
        .iter()
        .map(|g| hdr::affine_map_gain(*g, min, max, 1.))
        .collect();
    let map_pgm = tmp.join("map.pgm");
    pgm(&map_pgm, mw, mh, &map).map_err(|e| e.to_string())?;
    let map_jpeg = jpeg(&map_pgm, &tmp.join("map.jpg"), 90)?;
    let metadata = hdr::GainMapMetadata {
        min_log2: min,
        max_log2: max,
        gamma: 1.,
        hdr_capacity_max_log2: max,
    };
    let file = hdr::append_gain_map(&base, &map_jpeg, &metadata)?;
    std::fs::write(out, file).map_err(|e| e.to_string())
}

/// One rendered rendition's facts for the catalog: (encoding, width, file name).
type Made = (Encoding, u32, String);

/// Renders and encodes every rendition of `spec` into `dir`; returns them, the largest size and the BlurHash.
fn make(spec: &Spec, dir: &Path, tmp: &Path) -> Result<(Vec<Made>, (u32, u32), String), String> {
    let ladder = LADDERS
        .iter()
        .find(|(k, _)| *k == spec.kind)
        .map(|(_, l)| *l)
        .unwrap_or(&[]);
    let aspect = spec.aspect.0 as f32 / spec.aspect.1 as f32;
    let shader = shader(spec, aspect);
    let mut made = Vec::new();
    let mut size = (0, 0);
    let mut hash = String::new();
    for (encoding, width) in ladder {
        let (w, h) = (*width as usize, (*width as f32 / aspect).round() as usize);
        size = size.max((w as u32, h as u32));
        let light = render(&shader, w, h);
        let (_, suffix, quality) = ENCODINGS
            .iter()
            .find(|(e, _, _)| e == encoding)
            .copied()
            .ok_or("no encoding row")?;
        let file = format!("{}-{width}{suffix}", spec.name);
        let out = dir.join(&file);
        if hash.is_empty() {
            // The BlurHash of the smallest rendition's SDR pixels: 4 × 3 terms across a landscape, 3 × 4 a portrait.
            let peak = light
                .iter()
                .map(|c| hdr::luminance(*c))
                .fold(1f32, f32::max);
            let rgb: Vec<u8> = light
                .iter()
                .flat_map(|c| hdr::tone_map(*c, peak).map(|v| (srgb(v) * 255.).round() as u8))
                .collect();
            let (cx, cy) = match spec.kind {
                Kind::Avatar => (3, 3),
                Kind::Photo | Kind::Hdr | Kind::Banner if aspect >= 1.2 => (4, 3),
                Kind::Photo | Kind::Hdr | Kind::Banner if aspect <= 0.85 => (3, 4),
                Kind::Photo | Kind::Hdr | Kind::Banner => (4, 4),
            };
            hash = blurhash::blur_hash_for_pixels(cx, cy, w, h, &rgb, w * 3)
                .ok_or("blurhash components")?;
        }
        match encoding {
            Encoding::UltraHdr => ultra_hdr(&light, w, h, quality, tmp, &out)?,
            Encoding::AvifPq => {
                let input = tmp.join("pq.ppm");
                ppm(
                    &input,
                    w,
                    h,
                    light.iter().map(|c| hdr::bt709_to_bt2020(*c).map(hdr::pq)),
                    true,
                )
                .map_err(|e| e.to_string())?;
                encode(*encoding, quality, &input, &out)?;
            }
            Encoding::Avif | Encoding::Webp => {
                let input = tmp.join("sdr.ppm");
                ppm(&input, w, h, light.iter().map(|c| c.map(srgb)), true)
                    .map_err(|e| e.to_string())?;
                encode(*encoding, quality, &input, &out)?;
            }
        }
        made.push((*encoding, *width, file));
    }
    Ok((made, size, hash))
}

fn shader(spec: &Spec, aspect: f32) -> Shader {
    match spec.source {
        Source::Scene(scene, seed) => paint::scene(scene, seed, aspect),
        Source::Avatar(avatar) => portrait::shader(avatar),
    }
}

/// The catalog row of one picture.
fn row(spec: &Spec, made: &[Made], size: (u32, u32), hash: &str) -> String {
    let mut s = format!(
        "    Row {{\n        width: {},\n        height: {},\n        alt: {:?},\n        blurhash: {:?},\n        files: &[\n",
        size.0, size.1, spec.alt, hash
    );
    for (encoding, width, file) in made {
        let _ = writeln!(
            s,
            "            ({encoding:?}, {width}, \"images/{file}\"),"
        );
    }
    s.push_str("        ],\n    },\n");
    s
}

fn catalog(specs: &[Spec], rows: &[String]) -> String {
    let mut s = String::from(
        "// Generated by examples/demo/tools (paraphrase-images); do not edit. Rerun:\n\
         // `cargo run --release --manifest-path examples/demo/tools/Cargo.toml`.\n\
         //\n\
         // Every picture's files (encoding, width, path in the app's assets/), its largest size, alt text and BlurHash.\n\n\
         use super::Encoding::{Avif, AvifPq, UltraHdr, Webp};\n\
         use super::Row;\n\n\
         /// The feed's photos and HDR photos, by name; `PICS[pic as usize]` is its row.\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n\
         pub enum Pic {\n",
    );
    let named: Vec<usize> = (0..specs.len())
        .filter(|i| !specs[*i].variant.is_empty())
        .collect();
    for i in &named {
        let _ = writeln!(s, "    {},", specs[*i].variant);
    }
    s.push_str("}\n\n");
    for (label, kind, doc) in [
        ("PICS", None, "The rows of `Pic`, in its order."),
        (
            "AVATARS",
            Some(Kind::Avatar),
            "One avatar per person, in `USERS` order (src/data.rs).",
        ),
        (
            "BANNERS",
            Some(Kind::Banner),
            "One profile banner per person, in `USERS` order.",
        ),
    ] {
        let picked: Vec<usize> = match kind {
            None => named.clone(),
            Some(k) => (0..specs.len()).filter(|i| specs[*i].kind == k).collect(),
        };
        let _ = writeln!(
            s,
            "/// {doc}\npub const {label}: [Row; {}] = [",
            picked.len()
        );
        for i in picked {
            s.push_str(&rows[i]);
        }
        s.push_str("];\n\n");
    }
    s.trim_end().to_string() + "\n"
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    let flag = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let (preview, only) = (flag("--preview").map(PathBuf::from), flag("--only"));
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let dir = root.join("assets/images");
    let specs: Vec<Spec> = specs()
        .into_iter()
        .filter(|s| only.as_ref().is_none_or(|o| s.name.contains(o.as_str())))
        .collect();
    if let Some(preview) = preview {
        std::fs::create_dir_all(&preview).map_err(|e| e.to_string())?;
        for spec in &specs {
            let aspect = spec.aspect.0 as f32 / spec.aspect.1 as f32;
            let w = if spec.kind == Kind::Avatar { 200 } else { 680 };
            let h = (w as f32 / aspect).round() as usize;
            let light = render(&shader(spec, aspect), w, h);
            let peak = light
                .iter()
                .map(|c| hdr::luminance(*c))
                .fold(1f32, f32::max);
            let file = preview.join(format!("{}.ppm", spec.name));
            ppm(
                &file,
                w,
                h,
                light.iter().map(|c| hdr::tone_map(*c, peak).map(srgb)),
                false,
            )
            .map_err(|e| e.to_string())?;
            run(Command::new("magick")
                .arg(&file)
                .arg(file.with_extension("png")))?;
            std::fs::remove_file(&file).map_err(|e| e.to_string())?;
        }
        return Ok(());
    }
    if only.is_some() {
        return Err("--only needs --preview: the catalog is written whole".into());
    }
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let rows: Vec<std::sync::Mutex<String>> = specs
        .iter()
        .map(|_| std::sync::Mutex::new(String::new()))
        .collect();
    let next = AtomicUsize::new(0);
    let failed: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
    // Pictures in parallel, each rendering on every core in turn: encoders are single-threaded.
    std::thread::scope(|scope| {
        for worker in 0..6 {
            let (specs, rows, next, failed, dir) = (&specs, &rows, &next, &failed, &dir);
            scope.spawn(move || {
                let tmp = std::env::temp_dir()
                    .join(format!("paraphrase-images-{}-{worker}", std::process::id()));
                let _ = std::fs::create_dir_all(&tmp);
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(spec) = specs.get(i) else { break };
                    match make(spec, dir, &tmp) {
                        Ok((made, size, hash)) => {
                            eprintln!("{}: {hash}", spec.name);
                            if let Ok(mut r) = rows[i].lock() {
                                *r = row(spec, &made, size, &hash);
                            }
                        }
                        Err(e) => {
                            if let Ok(mut f) = failed.lock() {
                                f.push(format!("{}: {e}", spec.name));
                            }
                        }
                    }
                }
                let _ = std::fs::remove_dir_all(&tmp);
            });
        }
    });
    let failed = failed.into_inner().map_err(|e| e.to_string())?;
    if !failed.is_empty() {
        return Err(failed.join("\n"));
    }
    let rows: Vec<String> = rows
        .into_iter()
        .map(|r| r.into_inner().unwrap_or_default())
        .collect();
    std::fs::create_dir_all(root.join("src/art")).map_err(|e| e.to_string())?;
    std::fs::write(root.join("src/art/catalog.rs"), catalog(&specs, &rows))
        .map_err(|e| e.to_string())
}
