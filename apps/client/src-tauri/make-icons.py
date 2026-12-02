#!/usr/bin/env python3
"""Generate placeholder icons for tauri-build.

Creates icons/icon.ico and icons/icon.png. Run once:

    cd apps/client/src-tauri
    python make-icons.py
"""

import struct
import zlib
from pathlib import Path

OUT_DIR = Path(__file__).resolve().parent / "icons"
OUT_DIR.mkdir(exist_ok=True)

R, G, B = 0x2B, 0x6C, 0xB0
BGRA = bytes([B, G, R, 0xFF])
RGB = bytes([R, G, B])


def write_ico(path: Path, size: int = 32) -> None:
    header = struct.pack("<HHH", 0, 1, 1)
    bmp_header = struct.pack(
        "<IiiHHIIiiII",
        40, size, size * 2, 1, 32, 0, 0, 0, 0, 0, 0,
    )
    pixels = BGRA * (size * size)
    and_mask = b"\x00" * (size * ((size + 7) // 8))
    image_data = bmp_header + pixels + and_mask
    entry = struct.pack(
        "<BBBBHHII", size, size, 0, 0, 1, 32, len(image_data), 6 + 16
    )
    path.write_bytes(header + entry + image_data)


def write_png(path: Path, size: int = 32) -> None:
    def chunk(typ: bytes, data: bytes) -> bytes:
        body = typ + data
        return struct.pack(">I", len(data)) + body + struct.pack(
            ">I", zlib.crc32(body) & 0xFFFFFFFF
        )

    sig = b"\x89PNG\r\n\x1a\n"
    ihdr = struct.pack(">IIBBBBB", size, size, 8, 2, 0, 0, 0)
    raw = b"".join(b"\x00" + RGB * size for _ in range(size))
    idat = zlib.compress(raw, 9)
    path.write_bytes(sig + chunk(b"IHDR", ihdr) + chunk(b"IDAT", idat) + chunk(b"IEND", b""))


if __name__ == "__main__":
    write_ico(OUT_DIR / "icon.ico", 32)
    write_png(OUT_DIR / "icon.png", 32)
    print(f"wrote {OUT_DIR / 'icon.ico'}")
    print(f"wrote {OUT_DIR / 'icon.png'}")