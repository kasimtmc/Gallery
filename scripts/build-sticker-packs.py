#!/usr/bin/env python3
"""Builds Gallery's sticker packs from their sources (see docs/stickers.md).

Each pack becomes one file `<id>.stickers`: the magic `PLYGSTK1`, a little-endian u32 length, that many bytes of
JSON (the pack's name, author, licence and its items: file, name, group, offset and length in the data), then the
data: each sticker a 256 px WebP with its transparency. Beside them: `<id>-cover.webp` and `packs.json` (every pack:
id, name, author, licence, how many, its size), uploaded as a release of the gallery-stickers repository.

    python3 -I scripts/build-sticker-packs.py SOURCES OUT

SOURCES holds noto/ (googlefonts/noto-emoji, 2D/png/512), twemoji/ (jdecked/twemoji, assets/svg), fluent/
(microsoft/fluentui-emoji, assets/*), openmoji/ (openmoji-618x618-color.zip and openmoji.json).
"""

import io
import json
import struct
import subprocess
import sys
import zipfile
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

from PIL import Image

SIDE = 256
QUALITY = 80

PACKS = {
    "fluent": ("Fluent Emoji 3D", "Microsoft", "MIT", "https://github.com/microsoft/fluentui-emoji"),
    "twemoji": ("Twemoji", "Twitter, jdecked", "CC BY 4.0", "https://github.com/jdecked/twemoji"),
    "openmoji": ("OpenMoji", "HfG Schwäbisch Gmünd", "CC BY-SA 4.0", "https://openmoji.org"),
    "noto": ("Noto Emoji", "Google", "Apache 2.0 / OFL 1.1", "https://github.com/googlefonts/noto-emoji"),
}


def key(hexes):
    """A code point sequence's key: lowercase, joined by '-', without variation selectors."""
    return "-".join(h.lower() for h in hexes if h.lower() not in ("fe0f", "fe0e"))


def names(openmoji_json):
    out = {}
    for e in json.loads(Path(openmoji_json).read_text()):
        out[key(e["hexcode"].split("-"))] = (e.get("annotation", ""), e.get("group", ""))
    return out


def webp(img):
    img = img.convert("RGBA")
    img.thumbnail((SIDE, SIDE), Image.LANCZOS)
    canvas = Image.new("RGBA", (SIDE, SIDE), (0, 0, 0, 0))
    canvas.paste(img, ((SIDE - img.width) // 2, (SIDE - img.height) // 2))
    buf = io.BytesIO()
    canvas.save(buf, "WEBP", quality=QUALITY, method=6)
    return buf.getvalue()


def svg(path):
    png = subprocess.run(["rsvg-convert", "-w", str(SIDE), "-h", str(SIDE), str(path)], capture_output=True, check=True).stdout
    return Image.open(io.BytesIO(png))


def noto(src, meta):
    for p in sorted((src / "noto/2D/png/512").glob("emoji_u*.png")):
        k = key(p.stem[len("emoji_u"):].split("_"))
        yield k, meta.get(k, (k, "")), ("file", str(p))


def twemoji(src, meta):
    for p in sorted((src / "twemoji/assets/svg").glob("*.svg")):
        k = key(p.stem.split("-"))
        yield k, meta.get(k, (k, "")), ("svg", str(p))


def openmoji(src, meta):
    with zipfile.ZipFile(src / "openmoji/color.zip") as z:
        for n in sorted(z.namelist()):
            if not n.lower().endswith(".png"):
                continue
            k = key(Path(n).stem.split("-"))
            yield k, meta.get(k, (k, "")), ("bytes", z.read(n))


def fluent(src, meta):
    for d in sorted((src / "fluent/assets").iterdir()):
        m = d / "metadata.json"
        if not m.exists():
            continue
        info = json.loads(m.read_text())
        pics = sorted((d / "3D").glob("*.png")) or sorted((d / "Default/3D").glob("*.png"))
        if not pics:
            continue
        k = key(info.get("unicode", d.name).split(" "))
        name, group = meta.get(k, (info.get("cldr", d.name), info.get("group", "")))
        yield k, (name, group or info.get("group", "")), ("file", str(pics[0]))


def convert(source):
    """A source picture (a file, an SVG, PNG bytes) as a sticker's WebP; none if it can't be read."""
    how, what = source
    try:
        if how == "svg":
            return webp(svg(what))
        if how == "bytes":
            return webp(Image.open(io.BytesIO(what)))
        return webp(Image.open(what))
    except Exception as e:  # (a broken source picture: skipped)
        print(f"{what if how != 'bytes' else '?'}: {e}", file=sys.stderr)
        return None


def build(pid, items, out):
    name, author, licence, home = PACKS[pid]
    entries, blob = [], bytearray()
    cover = None
    items = list(items)
    with ProcessPoolExecutor() as pool:
        made = list(pool.map(convert, [src for _, _, src in items], chunksize=16))
    for (k, (label, group), _), data in zip(items, made):
        if data is None:
            continue
        cover = cover or data
        entries.append({"f": f"{k}.webp", "n": label, "g": group, "o": len(blob), "l": len(data)})
        blob += data
    head = json.dumps({"id": pid, "name": name, "author": author, "license": licence, "home": home, "items": entries}, ensure_ascii=False).encode()
    path = out / f"{pid}.stickers"
    path.write_bytes(b"PLYGSTK1" + struct.pack("<I", len(head)) + head + blob)
    if cover:
        (out / f"{pid}-cover.webp").write_bytes(cover)
    print(f"{pid}: {len(entries)} stickers, {path.stat().st_size / 1e6:.1f} MB")
    return {"id": pid, "name": name, "author": author, "license": licence, "home": home, "count": len(entries), "bytes": path.stat().st_size}


def main():
    src, out = Path(sys.argv[1]), Path(sys.argv[2])
    out.mkdir(parents=True, exist_ok=True)
    meta = names(src / "openmoji/openmoji.json")
    only = sys.argv[3:] or list(PACKS)
    sources = {"fluent": fluent, "twemoji": twemoji, "openmoji": openmoji, "noto": noto}
    manifest_path = out / "packs.json"
    manifest = {p["id"]: p for p in json.loads(manifest_path.read_text())} if manifest_path.exists() else {}
    for pid in only:
        manifest[pid] = build(pid, sources[pid](src, meta), out)
    manifest_path.write_text(json.dumps([manifest[p] for p in PACKS if p in manifest], ensure_ascii=False, indent=1))


if __name__ == "__main__":
    main()
