"""encode-video.sh's second half: the HLS master playlist over the variants it encoded, and the poster's BlurHash.

    python3 -I video-playlist.py <assets/video> <poster.png> <fps> <variant>...

Each variant's media playlist (<name>.m3u8, byte ranges into <name>.mp4) gives its segment sizes, so BANDWIDTH is the
peak segment's bit rate and AVERAGE-BANDWIDTH the file's, as Apple's HLS authoring spec asks; CODECS comes from the
sample entries' configuration boxes in the file's init (avcC, hvcC, av1C), RESOLUTION from its track header. Writes
master.m3u8 (best variant first within each codec, AV1 then HEVC then H.264, which is the order the list is given in)
and poster.blurhash.

The BlurHash encoder is ported from woltapp/blurhash C/encode.c and C/common.h @
712a47f946b98c30097eb1ada086ea00b18681ec. Copyright (c) 2018 Wolt Enterprises. MIT, see third_party/blurhash/LICENSE.
"""

import math
import re
import struct
import sys
from pathlib import Path

from PIL import Image

# BlurHash components for a 4:5 poster: more rows than columns, as Wolt's guide suggests for portrait pictures.
X_COMPONENTS, Y_COMPONENTS = 4, 5
AAC = "mp4a.40.2"


def segments(playlist):
    """(duration, bytes) per segment of a media playlist."""
    durations = [float(d) for d in re.findall(r"#EXTINF:([\d.]+),", playlist)]
    sizes = [int(n) for n in re.findall(r"#EXT-X-BYTERANGE:(\d+)@", playlist)]
    return list(zip(durations, sizes))


def box(data, kind):
    """The payload of the first box of `kind` (a fourcc) anywhere in `data`."""
    at = data.index(kind)
    size = struct.unpack(">I", data[at - 4 : at])[0]
    return data[at + 4 : at - 4 + size]


def codec(init):
    """The RFC 6381 codecs string of the init's video sample entry."""
    if b"avcC" in init:
        c = box(init, b"avcC")
        return f"avc1.{c[1]:02x}{c[2]:02x}{c[3]:02x}"
    if b"hvcC" in init:
        c = box(init, b"hvcC")
        space = "" if c[1] >> 6 == 0 else "ABC"[(c[1] >> 6) - 1]
        tier = "H" if c[1] & 0x20 else "L"
        compat = int(f"{struct.unpack('>I', c[2:6])[0]:032b}"[::-1], 2)
        flags = list(c[6:12])
        while flags and flags[-1] == 0:
            flags.pop()
        tail = "".join(f".{b:02X}" for b in flags)
        return f"hvc1.{space}{c[1] & 0x1F}.{compat:X}.{tier}{c[12]}{tail}"
    c = box(init, b"av1C")
    depth = 12 if c[2] & 0x20 else 10 if c[2] & 0x40 else 8
    tier = "H" if c[2] & 0x80 else "M"
    return f"av01.{c[1] >> 5}.{c[1] & 0x1F:02d}{tier}.{depth:02d}"


def resolution(init):
    """tkhd's width and height (16.16 fixed point) of the video track: the first tkhd with a size."""
    for match in re.finditer(b"tkhd", init):
        payload = init[match.start() + 4 :]
        version = payload[0]
        at = 4 + (32 if version == 1 else 20) + 52
        width, height = struct.unpack(">II", payload[at : at + 8])
        if width:
            return width >> 16, height >> 16
    raise ValueError("no video track")


def master(folder, fps, names):
    lines = ["#EXTM3U", "#EXT-X-VERSION:7", "#EXT-X-INDEPENDENT-SEGMENTS"]
    for name in names:
        playlist = (folder / f"{name}.m3u8").read_text()
        parts = segments(playlist)
        init_size = int(re.search(r'BYTERANGE="(\d+)@0"', playlist).group(1))
        init = (folder / f"{name}.mp4").read_bytes()[:init_size]
        peak = max(8 * size / duration for duration, size in parts)
        average = 8 * sum(s for _, s in parts) / sum(d for d, _ in parts)
        width, height = resolution(init)
        lines.append(
            f"#EXT-X-STREAM-INF:BANDWIDTH={math.ceil(peak)},AVERAGE-BANDWIDTH={math.ceil(average)},"
            f'CODECS="{codec(init)},{AAC}",RESOLUTION={width}x{height},FRAME-RATE={fps:.3f}'
        )
        lines.append(f"{name}.m3u8")
    (folder / "master.m3u8").write_text("\n".join(lines) + "\n")


# encode.c and common.h, in their order.


def linear_to_srgb(value):
    v = max(0.0, min(1.0, value))
    if v <= 0.0031308:
        return int(v * 12.92 * 255 + 0.5)
    return int((1.055 * math.pow(v, 1 / 2.4) - 0.055) * 255 + 0.5)


def srgb_to_linear(value):
    v = value / 255
    if v <= 0.04045:
        return v / 12.92
    return math.pow((v + 0.055) / 1.055, 2.4)


def sign_pow(value, exp):
    return math.copysign(math.pow(abs(value), exp), value)


CHARACTERS = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz#$%*+,-.:;=?@[]^_{|}~"


def encode_int(value, length):
    out = ""
    for i in range(1, length + 1):
        digit = (value // 83 ** (length - i)) % 83
        out += CHARACTERS[digit]
    return out


def multiply_basis_function(x_component, y_component, width, height, pixels):
    r = g = b = 0.0
    normalisation = 1 if x_component == 0 and y_component == 0 else 2
    for y in range(height):
        for x in range(width):
            basis = math.cos(math.pi * x_component * x / width) * math.cos(math.pi * y_component * y / height)
            pr, pg, pb = pixels[y * width + x]
            r += basis * srgb_to_linear(pr)
            g += basis * srgb_to_linear(pg)
            b += basis * srgb_to_linear(pb)
    scale = normalisation / (width * height)
    return r * scale, g * scale, b * scale


def encode_dc(value):
    r, g, b = (linear_to_srgb(c) for c in value)
    return (r << 16) + (g << 8) + b


def encode_ac(value, maximum_value):
    quant = [int(max(0, min(18, math.floor(sign_pow(c / maximum_value, 0.5) * 9 + 9.5)))) for c in value]
    return quant[0] * 19 * 19 + quant[1] * 19 + quant[2]


def blur_hash_for_pixels(x_components, y_components, width, height, pixels):
    factors = [
        multiply_basis_function(x, y, width, height, pixels) for y in range(y_components) for x in range(x_components)
    ]
    dc, ac = factors[0], factors[1:]
    out = encode_int((x_components - 1) + (y_components - 1) * 9, 1)
    if ac:
        actual_maximum_value = max(abs(c) for f in ac for c in f)
        quantised_maximum_value = int(max(0, min(82, math.floor(actual_maximum_value * 166 - 0.5))))
        maximum_value = (quantised_maximum_value + 1) / 166
        out += encode_int(quantised_maximum_value, 1)
    else:
        maximum_value = 1
        out += encode_int(0, 1)
    out += encode_int(encode_dc(dc), 4)
    for factor in ac:
        out += encode_int(encode_ac(factor, maximum_value), 2)
    return out


def main():
    folder, poster, fps, names = Path(sys.argv[1]), sys.argv[2], float(sys.argv[3]), sys.argv[4:]
    master(folder, fps, names)
    # A small copy is enough: the hash keeps only the lowest frequencies (Wolt hashes thumbnails too).
    image = Image.open(poster).convert("RGB").resize((64, 80), Image.Resampling.BOX)
    hash_ = blur_hash_for_pixels(X_COMPONENTS, Y_COMPONENTS, image.width, image.height, list(image.get_flattened_data()))
    (folder / "poster.blurhash").write_text(hash_ + "\n")
    print(f"blurhash: {hash_}")


main()
