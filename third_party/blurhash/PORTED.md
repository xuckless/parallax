# Code ported from BlurHash

BlurHash ([woltapp/blurhash](https://github.com/woltapp/blurhash)) is MIT (`LICENSE` here, its root licence file).
The Paraphrase demo (`examples/demo`, licence `Apache-2.0 AND MIT`) and its image tool (`examples/demo/tools`) carry
the ports; the credit is in `NOTICE`. Every file that ports it gets one row (AGENTS.md porting rules 3, 4, 10 and 11).
Pinned commit: `712a47f946b98c30097eb1ada086ea00b18681ec`.

Sync rule: when BlurHash's `master` changes a source path below, diff it from the pinned commit and port the fixes.

| BlurHash path | Commit | Parallax path | Kind (port / oracle) | Dropped parts |
|---|---|---|---|---|
| `C/decode.c` (`decodeToArray`, `decodeDC`, `decodeAC`, `decodeToInt`, `isValidBlurhash`), `C/common.h` (`sRGBToLinear`, `linearTosRGB`, `signPow`) | `712a47f` | `examples/demo/src/art/blurhash.rs` | port | `decode` (the malloc wrapper), `freePixelArray`, `nChannels` other than 3. Changed: errors are `None` instead of a null pointer, the pixels a `Vec<u8>` (RGB) |
| `C/encode.c` (`blurHashForPixels`, `multiplyBasisFunction`, `encodeDC`, `encodeAC`, `encode_int`), `C/common.h` | `712a47f` | `examples/demo/tools/src/blurhash.rs` | port | the static result buffer (a `String` is returned). Changed: errors are `None` |
