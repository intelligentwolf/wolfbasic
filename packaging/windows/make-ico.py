#!/usr/bin/env python3
"""Generate a multi-resolution Windows .ico file from a square PNG."""

import struct
import sys
from pathlib import Path


def write_png_ico(png_path: Path, ico_path: Path) -> None:
    """Fallback writer: embed the 256x256 PNG directly inside an ICO container (Vista+)."""
    png_data = png_path.read_bytes()
    header = struct.pack("<HHH", 0, 1, 1)
    # Width=0, Height=0 encodes 256px in ICO directory entries
    entry = struct.pack("<BBBBHHII", 0, 0, 0, 0, 1, 32, len(png_data), 6 + 16)
    ico_path.write_bytes(header + entry + png_data)


def main() -> int:
    if len(sys.argv) != 3:
        print(f"Usage: {sys.argv[0]} <input.png> <output.ico>", file=sys.stderr)
        return 1

    src = Path(sys.argv[1])
    dst = Path(sys.argv[2])
    dst.parent.mkdir(parents=True, exist_ok=True)

    try:
        from PIL import Image  # type: ignore

        sizes = [(16, 16), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)]
        with Image.open(src) as img:
            img = img.convert("RGBA")
            img.save(dst, format="ICO", sizes=sizes)
        print(f"Generated multi-size ICO via Pillow: {dst}")
    except ImportError:
        write_png_ico(src, dst)
        print(f"Generated PNG-backed ICO fallback: {dst}")

    return 0


if __name__ == "__main__":
    raise SystemExit(main())
