#!/usr/bin/env python3
"""Validate real reference screenshots without fabricated mockups.

Checks that every file is a decodable non-trivial PNG of a desktop viewport,
that the captures differ from each other, and reports their dimensions.
"""
import hashlib
import struct
import sys
import zlib
from pathlib import Path


def validate(path: Path) -> tuple[int, int, str]:
    data = path.read_bytes()
    if not data.startswith(b"\x89PNG\r\n\x1a\n"):
        raise SystemExit(f"{path}: not a PNG capture")
    if len(data) < 8192:
        raise SystemExit(f"{path}: suspiciously small capture ({len(data)} bytes)")
    offset = 8
    width = height = bit_depth = color_type = None
    idat = []
    while offset + 8 <= len(data):
        length = struct.unpack(">I", data[offset : offset + 4])[0]
        kind = data[offset + 4 : offset + 8]
        payload = data[offset + 8 : offset + 8 + length]
        offset += 12 + length
        if kind == b"IHDR":
            width, height, bit_depth, color_type, _, _, interlace = struct.unpack(">IIBBBBB", payload)
            if interlace != 0:
                raise SystemExit(f"{path}: interlaced PNG is not accepted")
        elif kind == b"IDAT":
            idat.append(payload)
        elif kind == b"IEND":
            break
    if not width or not height or bit_depth != 8:
        raise SystemExit(f"{path}: expected an 8-bit PNG")
    if width < 640 or height < 480:
        raise SystemExit(f"{path}: capture is smaller than a desktop viewport ({width}x{height})")
    channels = {0: 1, 2: 3, 4: 2, 6: 4}.get(color_type)
    if channels is None:
        raise SystemExit(f"{path}: unsupported PNG color type {color_type}")
    try:
        raw = zlib.decompress(b"".join(idat))
    except zlib.error as error:
        raise SystemExit(f"{path}: invalid image data: {error}") from error
    if len(raw) != height * (1 + width * channels):
        raise SystemExit(f"{path}: truncated or malformed image data")
    # Real captures contain a rich palette of UI colors; flat/fake images do not.
    if len(set(raw[:: max(1, len(raw) // 20000)])) < 24:
        raise SystemExit(f"{path}: capture looks flat or fabricated")
    return width, height, hashlib.sha256(data).hexdigest()


def main() -> None:
    args = [Path(arg) for arg in sys.argv[1:]]
    if not args:
        root = Path(__file__).resolve().parent.parent
        args = sorted((root / "docs" / "reference-screenshots").glob("*.png"))
    if not args:
        raise SystemExit("No reference screenshots found")
    seen = {}
    for path in args:
        width, height, digest = validate(path)
        if digest in seen:
            raise SystemExit(f"{path}: duplicate of {seen[digest]}")
        seen[digest] = path
        print(f"ok {path} {width}x{height} {digest[:12]}")
    print(f"validated {len(args)} real screenshots")


if __name__ == "__main__":
    main()
