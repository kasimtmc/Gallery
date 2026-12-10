#!/usr/bin/env python3
"""Cuts a vector sprite sheet (Kenney's packs ship one SVG with every picture on it) into its pictures, each named
by the closest of the pack's own small PNGs, for scripts/build-sticker-packs.py.

    python3 -I scripts/cut-sprite-sheet.py SHEET.svg PNG_DIR OUT_DIR [ZOOM] [GAP]

ZOOM: how much larger than the sheet's own size to draw it (4 by default). GAP: parts closer than this many of the
sheet's pixels are one picture (6 by default). Used for the stickers:

    cut-sprite-sheet.py kenney_animalPackRedux/Vector/roundOutline.svg "kenney_animalPackRedux/PNG/Round (outline)" SOURCES/kenney-animals 4
    cut-sprite-sheet.py kenney_emotesPack/Vector/emotes_vector.svg "kenney_emotesPack/PNG/Vector/Style 3" SOURCES/kenney-emotes 14 1
"""
import io
import subprocess
import sys
from collections import deque
from pathlib import Path

import numpy as np
from PIL import Image


def render(svg, zoom):
    png = subprocess.run(["rsvg-convert", "-z", str(zoom), str(svg)], capture_output=True, check=True).stdout
    return Image.open(io.BytesIO(png)).convert("RGBA")


def blobs(alpha, gap):
    """Bounding boxes of the opaque parts, parts closer than `gap` px joined (on a coarse grid)."""
    h, w = alpha.shape
    g = max(1, gap)
    gh, gw = (h + g - 1) // g, (w + g - 1) // g
    grid = np.zeros((gh, gw), bool)
    ys, xs = np.nonzero(alpha > 20)
    grid[ys // g, xs // g] = True
    seen = np.zeros_like(grid)
    boxes = []
    for y0 in range(gh):
        for x0 in range(gw):
            if not grid[y0, x0] or seen[y0, x0]:
                continue
            q = deque([(y0, x0)])
            seen[y0, x0] = True
            y1, x1, y2, x2 = y0, x0, y0, x0
            while q:
                y, x = q.popleft()
                y1, x1, y2, x2 = min(y1, y), min(x1, x), max(y2, y), max(x2, x)
                for dy in (-1, 0, 1):
                    for dx in (-1, 0, 1):
                        ny, nx = y + dy, x + dx
                        if 0 <= ny < gh and 0 <= nx < gw and grid[ny, nx] and not seen[ny, nx]:
                            seen[ny, nx] = True
                            q.append((ny, nx))
            boxes.append((x1 * g, y1 * g, min(w, (x2 + 1) * g), min(h, (y2 + 1) * g)))
    return boxes


def signature(img, size=48):
    """An image's look for matching: its trimmed RGBA, scaled to a square."""
    img = img.convert("RGBA")
    box = img.getchannel("A").point(lambda a: 255 if a > 20 else 0).getbbox()
    if box:
        img = img.crop(box)
    return np.asarray(img.resize((size, size), Image.LANCZOS), dtype=np.float32)


def main():
    sheet, pngs, out = Path(sys.argv[1]), Path(sys.argv[2]), Path(sys.argv[3])
    zoom = float(sys.argv[4]) if len(sys.argv) > 4 else 4.0
    out.mkdir(parents=True, exist_ok=True)
    small = {p.stem: signature(Image.open(p)) for p in sorted(pngs.glob("*.png"))}
    big = render(sheet, zoom)
    alpha = np.asarray(big.getchannel("A"))
    gap = float(sys.argv[5]) if len(sys.argv) > 5 else 6.0
    boxes = [b for b in blobs(alpha, int(gap * zoom)) if (b[2] - b[0]) > 20 * zoom and (b[3] - b[1]) > 20 * zoom]
    used = {}
    for b in boxes:
        piece = big.crop(b)
        sig = signature(piece)
        name, err = min(((n, float(np.mean((s - sig) ** 2))) for n, s in small.items()), key=lambda t: t[1])
        if name in used and used[name][1] <= err:
            continue
        used[name] = (piece, err)
    for name, (piece, err) in sorted(used.items()):
        piece.save(out / f"{name}.png")
        print(f"{name}\t{piece.size[0]}x{piece.size[1]}\t{err:.0f}")
    print(f"{len(boxes)} pieces, {len(used)} named, of {len(small)}", file=sys.stderr)


if __name__ == "__main__":
    main()
