#!/usr/bin/env python3
"""Generate placeholder icons for tauri-build.

Creates icons/icon.ico (for Windows resource) and icons/icon.png (for the
window icon). Solid brand blue (#2b6cb0). Run once:

    cd apps/studio/src-tauri
    python make-icons.py
"""

import struct
import zlib
from pathlib import Path

OUT_DIR = Path(__file__).resolve().parent / "icons"
OUT_DIR.mkdir(exist_ok=True)

# Brand blue (#2b6cb0) in BGRA for ICO and RGB for PNG.
R, G, B = 0x2B, 0x6C, 0xB0
BGRA = bytes([B, G, R, 0xFF])
RGB = bytes([R, G, B])


def write_ico(path: Path, size: int = 32) -> None:
    # 32-bit BGRA ICO with the AND mask (opaque).
    header = struct.pack("<HHH", 0, 1, 1)

    bi_size = 40
    bi_width = size
    bi_height = size * 2  # doubled: includes AND mask
    bi_planes = 1
    bi_bit_count = 32
    bi_compression = 0
    bi_size_image = 0
    bi_xpels = 0
    bi_ypels = 0
    bi_clr_used = 0
    bi_clr_important = 0
    bmp_header = struct.pack(
        "<IiiHHIIiiII",
        bi_size,
        bi_width,
        bi_height,
        bi_planes,
        bi_bit_count,
        bi_compression,
        bi_size_image,
        bi_xpels,
        bi_ypels,
        bi_clr_used,
        bi_clr_important,
    )

    pixels = BGRA * (size * size)
    and_mask = b"\x00" * (size * ((size + 7) // 8))

    image_data = bmp_header + pixels + and_mask
    image_size = len(image_data)

    # Directory entry: width, height, colors, reserved, planes, bpp, size, offset
    entry = struct.pack("<BBBBHHII", size, size, 0, 0, 1, 32, image_size, 6 + 16)
    (path).write_bytes(header + entry + image_data)


def write_png(path: Path, size: int = 32) -> None:
    def chunk(typ: bytes, data: bytes) -> bytes:
        body = typ + data
        return struct.pack(">I", len(data)) + body + struct.pack(
            ">I", zlib.crc32(body) & 0xFFFFFFFF
        )

    sig = b"\x89PNG\r\n\x1a\n"
    ihdr = struct.pack(">IIBBBBB", size, size, 8, 2, 0, 0, 0)  # 8-bit RGB
    raw = b"".join(b"\x00" + RGB * size for _ in range(size))
    idat = zlib.compress(raw, 9)
    path.write_bytes(sig + chunk(b"IHDR", ihdr) + chunk(b"IDAT", idat) + chunk(b"IEND", b""))


if __name__ == "__main__":
    write_ico(OUT_DIR / "icon.ico", 32)
    write_png(OUT_DIR / "icon.png", 32)
    print(f"wrote {OUT_DIR / 'icon.ico'}")
    print(f"wrote {OUT_DIR / 'icon.png'}")