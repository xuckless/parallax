//! HDR encodings: the PQ signal of a 10-bit PQ AVIF, and an Ultra HDR JPEG (an SDR JPEG, a gain map JPEG after it,
//! XMP `hdrgm` metadata and an MPF index), as Android's Ultra HDR Image Format v1 lays it out.
//!
//! Gain map maths (`compute_gain`, `affine_map_gain`), the XMP packets (`xmp_for_primary_image`,
//! `xmp_for_secondary_image`), the MPF segment (`generate_mpf`) and the file's layout (`append_gain_map`) are
//! ported from google/libultrahdr lib/src/gainmapmath.cpp, lib/src/jpegrutils.cpp, lib/src/multipictureformat.cpp
//! and lib/src/jpegr.cpp (`JpegR::appendGainMap`) @ 979c53728dd1bb8f6ca5d604aaa31d8880baaf12.
//! Copyright 2022 The Android Open Source Project. Apache-2.0 OR MIT, used under Apache-2.0, see
//! third_party/libultrahdr/LICENSE. Dropped: the ISO 21496-1 binary metadata (APP2; GPUI and Android read the
//! XMP), EXIF and ICC passthrough, multi-channel maps, the XmlWriter (the same packets as strings).

use crate::paint::Rgb;

/// SDR white in nits (BT.2408); light is in units of it.
pub const SDR_WHITE_NITS: f32 = 203.;

/// BT.2100 PQ inverse EOTF: linear light (1.0 = SDR white) to a 0..1 signal.
pub fn pq(light: f32) -> f32 {
    let (m1, m2) = (2610. / 16384., 2523. / 4096. * 128.);
    let (c1, c2, c3) = (3424. / 4096., 2413. / 4096. * 32., 2392. / 4096. * 32.);
    let y = (light.max(0.) * SDR_WHITE_NITS / 10000.).powf(m1);
    ((c1 + c2 * y) / (1. + c3 * y)).powf(m2)
}

/// BT.709 to BT.2020 primaries (ITU-R BT.2087), linear light.
pub fn bt709_to_bt2020(c: Rgb) -> Rgb {
    [
        0.6274 * c[0] + 0.3293 * c[1] + 0.0433 * c[2],
        0.0691 * c[0] + 0.9195 * c[1] + 0.0114 * c[2],
        0.0164 * c[0] + 0.0880 * c[1] + 0.8956 * c[2],
    ]
}

/// BT.709 luminance of linear light.
pub fn luminance(c: Rgb) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

/// The SDR rendition of HDR light: its luminance rolled off (extended Reinhard to `peak`), hue kept, clipped to 1.
pub fn tone_map(c: Rgb, peak: f32) -> Rgb {
    let l = luminance(c);
    if l <= 0. {
        return [0.; 3];
    }
    let mapped = l * (1. + l / (peak * peak)) / (1. + l);
    c.map(|v| (v * mapped / l).min(1.))
}

const K_HDR_OFFSET: f32 = 1. / 64.;
const K_SDR_OFFSET: f32 = 1. / 64.;

/// gainmapmath.cpp `computeGain(sdr, hdr)`.
pub fn compute_gain(sdr: f32, hdr: f32) -> f32 {
    let mut gain = ((hdr + K_HDR_OFFSET) / (sdr + K_SDR_OFFSET)).log2();
    if sdr < 2. / 255. {
        // If sdr is zero and hdr is non zero, it can result in very large gain values. In compression -
        // decompression process, if the same sdr pixel increases to 1, the hdr recovered pixel will
        // blow out. Dont allow dark pixels to signal large gains.
        gain = gain.min(2.3);
    }
    gain
}

/// gainmapmath.cpp `affineMapGain`.
// Negated comparisons below, so a NaN gain maps to 0 too.
#[allow(clippy::neg_cmp_op_on_partial_ord)]
pub fn affine_map_gain(gainlog2: f32, mingainlog2: f32, maxgainlog2: f32, gamma: f32) -> u8 {
    if !(maxgainlog2 > mingainlog2) || !(gainlog2 > mingainlog2) {
        return 0;
    }
    if gainlog2 >= maxgainlog2 {
        return 255;
    }
    let mut mapped_val = ((gainlog2 - mingainlog2) / (maxgainlog2 - mingainlog2)).clamp(0., 1.);
    if gamma != 1. {
        mapped_val = mapped_val.powf(gamma);
    }
    mapped_val *= 255.;
    (mapped_val + 0.5).clamp(0., 255.) as u8
}

/// A gain map's metadata, in log2 where the XMP is.
pub struct GainMapMetadata {
    pub min_log2: f32,
    pub max_log2: f32,
    pub gamma: f32,
    pub hdr_capacity_max_log2: f32,
}

/// jpegrutils.cpp `generateXmpForPrimaryImage`.
fn xmp_for_primary_image(secondary_image_length: usize) -> String {
    format!(
        concat!(
            r#"<x:xmpmeta xmlns:x="adobe:ns:meta/" x:xmptk="Adobe XMP Core 5.1.2">"#,
            r#"<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">"#,
            r#"<rdf:Description xmlns:Container="http://ns.google.com/photos/1.0/container/" "#,
            r#"xmlns:Item="http://ns.google.com/photos/1.0/container/item/" "#,
            r#"xmlns:hdrgm="http://ns.adobe.com/hdr-gain-map/1.0/" hdrgm:Version="1.0">"#,
            r#"<Container:Directory><rdf:Seq>"#,
            r#"<rdf:li rdf:parseType="Resource"><Container:Item Item:Semantic="Primary" Item:Mime="image/jpeg"/></rdf:li>"#,
            r#"<rdf:li rdf:parseType="Resource"><Container:Item Item:Semantic="GainMap" Item:Mime="image/jpeg" Item:Length="{}"/></rdf:li>"#,
            r#"</rdf:Seq></Container:Directory></rdf:Description></rdf:RDF></x:xmpmeta>"#
        ),
        secondary_image_length
    )
}

/// jpegrutils.cpp `generateXmpForSecondaryImage`.
fn xmp_for_secondary_image(m: &GainMapMetadata) -> String {
    format!(
        concat!(
            r#"<x:xmpmeta xmlns:x="adobe:ns:meta/" x:xmptk="Adobe XMP Core 5.1.2">"#,
            r#"<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">"#,
            r#"<rdf:Description rdf:about="" xmlns:hdrgm="http://ns.adobe.com/hdr-gain-map/1.0/" "#,
            r#"hdrgm:Version="1.0" hdrgm:GainMapMin="{}" hdrgm:GainMapMax="{}" hdrgm:Gamma="{}" "#,
            r#"hdrgm:OffsetSDR="{}" hdrgm:OffsetHDR="{}" hdrgm:HDRCapacityMin="0" hdrgm:HDRCapacityMax="{}" "#,
            r#"hdrgm:BaseRenditionIsHDR="False"/></rdf:RDF></x:xmpmeta>"#
        ),
        m.min_log2, m.max_log2, m.gamma, K_SDR_OFFSET, K_HDR_OFFSET, m.hdr_capacity_max_log2
    )
}

/// The XMP APP1 segment's namespace, NUL included (kXmpNameSpace).
const XMP_NAMESPACE: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";

fn app_segment(marker: u8, payload: &[&[u8]]) -> Vec<u8> {
    let len: usize = 2 + payload.iter().map(|p| p.len()).sum::<usize>();
    let mut out = vec![0xFF, marker, (len >> 8) as u8, len as u8];
    for p in payload {
        out.extend_from_slice(p);
    }
    out
}

// multipictureformat.h
const K_NUM_PICTURES: u32 = 2;
const K_MP_ENTRY_SIZE: u32 = 16;
const K_MP_ENTRY_ATTRIBUTE_FORMAT_JPEG: u32 = 0x0000000;
const K_MP_ENTRY_ATTRIBUTE_TYPE_PRIMARY: u32 = 0x030000;

/// multipictureformat.cpp `calculateMpfSize`.
fn calculate_mpf_size() -> usize {
    4 + 4 + 4 + 2 + 3 * 12 + 4 + (K_NUM_PICTURES * K_MP_ENTRY_SIZE) as usize
}

/// multipictureformat.cpp `generateMpf`, big endian (USE_BIG_ENDIAN_IN_MPF).
fn generate_mpf(
    primary_image_size: u32,
    primary_image_offset: u32,
    secondary_image_size: u32,
    secondary_image_offset: u32,
) -> Vec<u8> {
    let mut d = Vec::with_capacity(calculate_mpf_size());
    d.extend_from_slice(b"MPF\0");
    d.extend_from_slice(&[0x4D, 0x4D, 0x00, 0x2A]);
    // Set the Index IFD offset be the position after the endianness value and this offset.
    d.extend_from_slice(&8u32.to_be_bytes());
    // We will write 3 tags (version, number of images, MP entries).
    d.extend_from_slice(&3u16.to_be_bytes());
    // Write the version tag.
    d.extend_from_slice(&0xB000u16.to_be_bytes());
    d.extend_from_slice(&7u16.to_be_bytes());
    d.extend_from_slice(&4u32.to_be_bytes());
    d.extend_from_slice(b"0100");
    // Write the number of images.
    d.extend_from_slice(&0xB001u16.to_be_bytes());
    d.extend_from_slice(&4u16.to_be_bytes());
    d.extend_from_slice(&1u32.to_be_bytes());
    d.extend_from_slice(&K_NUM_PICTURES.to_be_bytes());
    // Write the MP entries.
    d.extend_from_slice(&0xB002u16.to_be_bytes());
    d.extend_from_slice(&7u16.to_be_bytes());
    d.extend_from_slice(&(K_MP_ENTRY_SIZE * K_NUM_PICTURES).to_be_bytes());
    let mp_entry_offset = (d.len() - 4 + 4 + 4) as u32;
    d.extend_from_slice(&mp_entry_offset.to_be_bytes());
    // Write the attribute IFD offset (zero because we don't write it).
    d.extend_from_slice(&0u32.to_be_bytes());
    // Write the MP entries for primary image
    d.extend_from_slice(
        &(K_MP_ENTRY_ATTRIBUTE_FORMAT_JPEG | K_MP_ENTRY_ATTRIBUTE_TYPE_PRIMARY).to_be_bytes(),
    );
    d.extend_from_slice(&primary_image_size.to_be_bytes());
    d.extend_from_slice(&primary_image_offset.to_be_bytes());
    d.extend_from_slice(&[0; 4]);
    // Write the MP entries for secondary image
    d.extend_from_slice(&K_MP_ENTRY_ATTRIBUTE_FORMAT_JPEG.to_be_bytes());
    d.extend_from_slice(&secondary_image_size.to_be_bytes());
    d.extend_from_slice(&secondary_image_offset.to_be_bytes());
    d.extend_from_slice(&[0; 4]);
    d
}

/// The length of the marker segment at `at` (0xFF, marker, 2-byte length), or `None` past the end.
fn segment_len(jpeg: &[u8], at: usize) -> Option<usize> {
    let hi = *jpeg.get(at + 2)? as usize;
    let lo = *jpeg.get(at + 3)? as usize;
    Some(2 + (hi << 8 | lo))
}

/// jpegr.cpp `JpegR::appendGainMap`: the Ultra HDR file from an SDR `base` JPEG and a `gain_map` JPEG (both as an
/// encoder wrote them) and the map's metadata.
pub fn append_gain_map(
    base: &[u8],
    gain_map: &[u8],
    m: &GainMapMetadata,
) -> Result<Vec<u8>, String> {
    // Begin secondary image (gain map): SOI, its XMP, then the encoder's segments after its SOI.
    let mut secondary = vec![0xFF, 0xD8];
    secondary.extend(app_segment(
        0xE1,
        &[XMP_NAMESPACE, xmp_for_secondary_image(m).as_bytes()],
    ));
    secondary.extend_from_slice(&gain_map[2..]);

    // Begin primary image
    let mut dest = vec![0xFF, 0xD8];
    let mut base_pos = 2;
    // -- Extract APP0(JFIF) from base JPEG and write it first (per JFIF spec, APP0 must be first) --
    if base.get(3) == Some(&0xE0) {
        let len = segment_len(base, 2).ok_or("truncated JFIF")?;
        dest.extend_from_slice(&base[2..2 + len]);
        base_pos += len;
    }
    // Prepare and write XMP
    dest.extend(app_segment(
        0xE1,
        &[
            XMP_NAMESPACE,
            xmp_for_primary_image(secondary.len()).as_bytes(),
        ],
    ));
    // -- Write marker segments (DQT, SOF, DHT) up to SOS; other APPn segments are regenerated, so dropped --
    let sos_offset = loop {
        if base.get(base_pos) != Some(&0xFF) {
            return Err("SOS marker not found while reordering base jpeg segments".into());
        }
        let marker = base[base_pos + 1];
        if marker == 0xDA {
            break base_pos;
        }
        let len = segment_len(base, base_pos).ok_or("truncated segment")?;
        if !(0xE0..=0xEF).contains(&marker) {
            dest.extend_from_slice(&base[base_pos..base_pos + len]);
        }
        base_pos += len;
    };
    // -- Write MPF (right before SOS, per CIPA DC-007) --
    let length = 2 + calculate_mpf_size();
    let primary_image_size = dest.len() + 2 + length + (base.len() - sos_offset);
    // between APP2 + package size + signature: ff e2 00 58 4d 50 46 00, 2 + 2 + 4 = 8 (bytes)
    let secondary_image_offset = primary_image_size - dest.len() - 8;
    let mpf = generate_mpf(
        primary_image_size as u32,
        0,
        secondary.len() as u32,
        secondary_image_offset as u32,
    );
    dest.extend(app_segment(0xE2, &[&mpf]));
    // -- Write SOS + compressed data + EOI --
    dest.extend_from_slice(&base[sos_offset..]);
    dest.extend(secondary);
    Ok(dest)
}
