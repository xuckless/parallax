#!/usr/bin/env python3
"""Makes the HDR image decode fixtures of patch 0162 (docs/hdr.md, "Checks"). Each image's left half is SDR white
(203 nits) and its right half four times as bright (812 nits), the light the decode rows expect.

Needs Python 3 (standard library only), ImageMagick (`magick`) for the JPEGs and ffmpeg with libaom for the AVIF.
Run it from anywhere; it writes beside itself. Rerun only to change a fixture, and commit the files it writes.
"""

import struct
import subprocess
import tempfile
import zlib
from pathlib import Path

HERE = Path(__file__).resolve().parent
WIDTH, HEIGHT = 64, 32
SDR_WHITE_NITS, PQ_MAX_NITS = 203.0, 10000.0


def pq_oetf(nits):
    """ITU-R BT.2100 PQ inverse EOTF: absolute luminance to a 0..1 signal."""
    m1, m2 = 2610 / 16384, 2523 / 4096 * 128
    c1, c2, c3 = 3424 / 4096, 2413 / 4096 * 32, 2392 / 4096 * 32
    y = (nits / PQ_MAX_NITS) ** m1
    return ((c1 + c2 * y) / (1 + c3 * y)) ** m2


def png(path, bit_depth, rows, cicp=None):
    """Writes an RGB PNG; `rows` hold one sample per channel. `cicp` = (primaries, transfer) adds a cICP chunk."""

    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    sample = ">H" if bit_depth == 16 else ">B"
    raw = b"".join(b"\0" + b"".join(struct.pack(sample, v) for v in row) for row in rows)
    data = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", WIDTH, HEIGHT, bit_depth, 2, 0, 0, 0))
    if cicp:
        data += chunk(b"cICP", bytes([cicp[0], cicp[1], 0, 1]))
    data += chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b"")
    path.write_bytes(data)


def halves(left, right):
    return [[left if x < WIDTH // 2 else right for x in range(WIDTH) for _ in range(3)] for _ in range(HEIGHT)]


def with_xmp(jpeg, xmp):
    """Inserts an XMP APP1 segment right after the JPEG's SOI."""
    payload = b"http://ns.adobe.com/xap/1.0/\0" + xmp.encode()
    return jpeg[:2] + b"\xff\xe1" + struct.pack(">H", len(payload) + 2) + payload + jpeg[2:]


def xmp(attributes):
    return (
        '<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">'
        f'<rdf:Description xmlns:hdrgm="http://ns.adobe.com/hdr-gain-map/1.0/" {attributes}/>'
        "</rdf:RDF></x:xmpmeta>"
    )


def main():
    code = lambda nits: round(pq_oetf(nits) * 65535)
    # BT.2020 primaries (9), PQ (16): grey is the same in every gamut.
    png(HERE / "pq-16bit.png", 16, halves(code(SDR_WHITE_NITS), code(4 * SDR_WHITE_NITS)), cicp=(9, 16))
    png(HERE / "sdr.png", 8, halves(255, 128))
    subprocess.run(
        ["ffmpeg", "-loglevel", "error", "-y", "-i", HERE / "pq-16bit.png", "-c:v", "libaom-av1",
         "-aom-params", "lossless=1", "-still-picture", "1", "-pix_fmt", "yuv444p10le",
         "-color_primaries", "bt2020", "-color_trc", "smpte2084", "-colorspace", "bt2020nc", "-color_range", "pc",
         HERE / "pq.avif"],
        check=True,
    )
    # A quarter-size map: no boost on the left, the full GainMapMax (2 stops) on the right.
    gain_map_jpeg(HERE / "gain-map.jpg", f"{WIDTH}x{HEIGHT}", ["8x8", "xc:black", "8x8", "xc:white", "+append"])
    # The same light stored as a portrait with EXIF orientation 6 (turn 90° clockwise to show), as phones store
    # photos: boost on top, which turns to the right. The map is 8 × 32, so after turning, its x and y scales
    # differ (2 and 4).
    gain_map_jpeg(
        HERE / "gain-map-rotated.jpg", f"{HEIGHT}x{WIDTH}", ["8x16", "xc:white", "8x16", "xc:black", "-append"], 6
    )


def gain_map_jpeg(path, base_size, map_halves, orientation=None):
    """Writes an Ultra HDR JPEG: a white base of `base_size` (with an EXIF `orientation`, if given) and a gain map
    of two halves (magick's `-size` and colour for each, then how they join)."""
    with tempfile.TemporaryDirectory() as tmp:
        base, gain_map = Path(tmp) / "base.jpg", Path(tmp) / "map.jpg"
        subprocess.run(["magick", "-size", base_size, "xc:white", "-quality", "95", base], check=True)
        size_a, colour_a, size_b, colour_b, join = map_halves
        subprocess.run(
            ["magick", "-size", size_a, colour_a, "-size", size_b, colour_b, join, "-colorspace", "Gray",
             "-quality", "95", gain_map],
            check=True,
        )
        primary = base.read_bytes()
        if orientation is not None:
            primary = with_exif_orientation(primary, orientation)
        primary = with_xmp(primary, xmp('hdrgm:Version="1.0"'))
        metadata = (
            'hdrgm:Version="1.0" hdrgm:GainMapMin="0" hdrgm:GainMapMax="2" hdrgm:Gamma="1" hdrgm:OffsetSDR="0" '
            'hdrgm:OffsetHDR="0" hdrgm:HDRCapacityMin="0" hdrgm:HDRCapacityMax="2" hdrgm:BaseRenditionIsHDR="False"'
        )
        path.write_bytes(primary + with_xmp(gain_map.read_bytes(), xmp(metadata)))


def with_exif_orientation(jpeg, orientation):
    """Inserts an EXIF APP1 segment holding only an Orientation tag (0x0112, one SHORT) right after the SOI."""
    tiff = b"MM\0\x2a" + struct.pack(">I", 8) + struct.pack(">HHHIHHI", 1, 0x0112, 3, 1, orientation, 0, 0)
    payload = b"Exif\0\0" + tiff
    return jpeg[:2] + b"\xff\xe1" + struct.pack(">H", len(payload) + 2) + payload + jpeg[2:]


if __name__ == "__main__":
    main()
