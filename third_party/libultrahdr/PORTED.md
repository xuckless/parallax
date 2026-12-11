# Code ported from libultrahdr

libultrahdr ([google/libultrahdr](https://github.com/google/libultrahdr)), the Ultra HDR (JPEG gain map) reference
library, is `Apache-2.0 OR MIT` (`LICENSE` here, its root licence file). Parallax uses it under Apache-2.0, the
licence of the `parallax-gpui` fork crate that carries the port, so that crate's licence expression is unchanged; the
credit is in `NOTICE`. The Paraphrase demo's image tool (`examples/demo/tools`, `Apache-2.0 AND MIT`) ports the
encoder side under the same Apache-2.0 choice. Every file that ports it gets one row (AGENTS.md porting rules 3, 4, 10 and 11). Pinned
commit: `979c53728dd1bb8f6ca5d604aaa31d8880baaf12` (`main`, 2026-12-03). The gain map format itself follows
ISO 21496-1 (the spec, as reference) and Android's Ultra HDR Image Format v1.

Sync rule: when libultrahdr's `main` changes a source path below, diff it from the pinned commit and port the fixes.

| libultrahdr path | Commit | Parallax path | Kind (port / oracle) | Dropped parts |
|---|---|---|---|---|
| `lib/src/gainmapmath.cpp` (`srgbInvOetf`, `srgbOetf`, `bt2100Luminance`, `hlgInvOetf`, `hlgOotf`, `pqOetf`, `pqInvOetf`, `kP3ToBt709`, `kBt2100ToBt709`, `ConvertGamut`, `applyGain` with a weight, `sampleMap`, `mapUintToFloat`, `pythDistance`) and `lib/include/ultrahdr/gainmapmath.h` (`kSdrWhiteNits`, `kHlgMaxNits`, `kPqMaxNits`) | `979c537` | `parallax-gpui` `src/hdr_image/gainmap_math.rs` (patch 0162) | port | the look-up-table variants (`*LUT`, `GainLUT`), YUV ↔ RGB conversions, the other gamut matrices, `hlgOetf` and the inverse OOTF, the encoder side (`computeGain`, `affineMapGain`, gain map generation), `ShepardsIDW` tables and the integer-scale `sampleMap` (the fractional one serves every scale). Changed: `applyGain`'s one- and three-channel forms are one function over three channels (a one-channel map is given in all three); `sampleMap` reads an RGB map and takes its scale per axis (x, y) |
| `lib/src/jpegr.cpp` (`applyGainMap`: the gain map weight from the display boost) | `979c537` | `parallax-gpui` `src/hdr_image/gainmap_math.rs` (`gainmap_weight`) | port | everything but the weight: decoding, the job queue, output formats and gamut conversions of the HDR rendition |
| `lib/src/jpegrutils.cpp` (`getMetadataFromXMP`) | `979c537` | `parallax-gpui` `src/hdr_image/decode.rs` (`gain_map_metadata`) | port (rules only) | the XML parser (a small attribute or element lookup instead), Apple's `HDRGainMapHeadroom` and Exif headroom forms, the ISO 21496-1 binary metadata (APP2): files are read by their XMP. Kept: required Version, GainMapMax and HDRCapacityMax, the defaults of the rest, log2 values made linear, an HDR base rejected |
| `lib/src/gainmapmath.cpp` (`computeGain`, `affineMapGain`, `pqOetf`), `lib/src/jpegrutils.cpp` (`generateXmpForPrimaryImage`, `generateXmpForSecondaryImage`), `lib/src/multipictureformat.cpp` and `lib/include/ultrahdr/multipictureformat.h` (`generateMpf`), `lib/src/jpegr.cpp` (`appendGainMap`: the primary's APP0 / XMP / MPF layout and the gain map after its EOI) | `979c537` | `examples/demo/tools/src/hdr.rs` | port | the ISO 21496-1 binary metadata (APP2), EXIF and ICC segments, multichannel gain maps, `XmlWriter` (the XMP is written as one string), the encoder's YUV paths and JPEG encoding (ffmpeg and ImageMagick encode the base and the gain map) |
