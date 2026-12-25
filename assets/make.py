# /// script
# dependencies = ["resvg-py", "pillow"]
# ///
"""Makes the icons of Mochi Files and Mochi Tiles: `uv run assets/make.py`. The same file in both projects.

Mochi's character, its colours and its line widths are those of Mochi Shell's assets/make.py (reference/assets/make.py).
Each program puts the same face on a thing of its own: a folder, or a tile among tiles. `NAME` picks by folder.
"""

import io
import struct
import tomllib
from pathlib import Path

import resvg_py
from PIL import Image

HERE = Path(__file__).parent
INK, FACE, GLOW = "#12131c", "#ffffff", "#82a5ff"
EYES = ["M 101 161.5 C 108 144.5 130 144.5 137 158.5", "M 216 158.5 C 224 144.5 246 144.5 252 160"]
MOUTH = "M 163 167 C 165 179.5 188 179.5 190 167"
# For 24 pixels and less: eyes only, thicker.
SMALL_EYES = ["M 92 172 C 98 142 130 142 136 172", "M 206 172 C 212 142 244 142 250 172"]


def face(dx, dy, scale, small):
    lines = SMALL_EYES if small else [*EYES, MOUTH]
    width = 27 if small else 14
    paths = "".join(f'<path d="{d}"/>' for d in lines)
    return (
        f'<g transform="translate({dx} {dy}) scale({scale})" fill="none" stroke="{INK}" stroke-width="{width}" '
        f'stroke-linecap="round">{paths}</g>'
    )


def box(x, y, w, h, r, fill, line):
    return (
        f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{r}" fill="{fill}" stroke="{INK}" stroke-width="{line}"/>'
    )


def files(small):
    line = 32 if small else 27
    back = (
        f'<path d="M 32 92 C 32 66 46 52 72 52 L 132 52 C 150 52 158 60 168 74 L 176 84 L 288 84 '
        f'C 314 84 328 98 328 124 L 328 250 L 32 250 Z" fill="{GLOW}" stroke="{INK}" stroke-width="{line}" '
        f'stroke-linejoin="round"/>'
    )
    return back + box(32, 128, 296, 182, 52, FACE, line) + face(4, 55, 1, small)


def tiles(small):
    line = 30 if small else 25
    return (
        box(28, 40, 188, 280, 50, FACE, line)
        + box(240, 40, 92, 128, 36, GLOW, line)
        + box(240, 192, 92, 128, 36, GLOW, line)
        + face(122 - 171 * 0.68, 72, 0.68, small)
    )


def png(draw, size):
    svg = f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 360 360">{draw(size <= 24)}</svg>'
    # Drawn large and scaled down: smoother than drawing at the small size.
    data = bytes(resvg_py.svg_to_bytes(svg_string=svg, width=size * 4, height=size * 4))
    out = io.BytesIO()
    Image.open(io.BytesIO(data)).convert("RGBA").resize((size, size), Image.LANCZOS).save(out, "PNG", optimize=True)
    return out.getvalue()


def ico(draw):
    sizes = [16, 20, 24, 32, 40, 48, 64, 256]
    pictures = [png(draw, size) for size in sizes]
    head, at, entries = struct.pack("<HHH", 0, 1, len(sizes)), 6 + 16 * len(sizes), b""
    for size, data in zip(sizes, pictures):
        entries += struct.pack("<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32, len(data), at)
        at += len(data)
    return head + entries + b"".join(pictures)


def main():
    members = tomllib.loads((HERE.parent / "Cargo.toml").read_text("utf-8"))["workspace"]["dependencies"]
    draw = files if "files-core" in members else tiles
    svg = f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 360 360" role="img" aria-label="Mochi">{draw(False)}</svg>\n'
    (HERE / "icon.svg").write_text(svg, "utf-8", newline="\n")
    (HERE / "icon.ico").write_bytes(ico(draw))


main()
