#!/usr/bin/env python3
"""Builds Sergi's emoji and sticker packs from their sources (see docs/stickers.md).

Each pack becomes one file `<id>.stickers`: the magic `PLYGSTK1`, a little-endian u32 length, that many bytes of
JSON (the pack's kind, name, author, licence and its items: file, name, group, offset and length in the data), then
the data: each item a WebP with its transparency (256 px for emoji, 512 px for stickers). Beside them:
`<id>-cover.webp` and `packs.json` (every pack: id, kind, name, author, licence, how many, its size), uploaded as a
release of the gallery-stickers repository.

    python3 -I scripts/build-sticker-packs.py SOURCES OUT [pack…]

SOURCES holds, for the emoji: noto/ (googlefonts/noto-emoji, 2D/png/512), twemoji/ (jdecked/twemoji, assets/svg),
fluent/ (microsoft/fluentui-emoji, assets/*), openmoji/ (openmoji-618x618-color.zip and openmoji.json); for the
stickers: clovlets/ (Ken-pan/clovlets: manifest.json, webp/), sticker-library/ (SabrinaBedjera/sticker-library:
sprites.json, sprites/), kenney-animals/ and kenney-emotes/ (PNGs cut from Kenney's vector sheets by
scripts/cut-sprite-sheet.py).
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

SIDE = {"emoji": 256, "sticker": 512}
QUALITY = 80

PACKS = {
    "fluent": ("emoji", "Fluent Emoji 3D", "Microsoft", "MIT", "https://github.com/microsoft/fluentui-emoji"),
    "twemoji": ("emoji", "Twemoji", "Twitter, jdecked", "CC BY 4.0", "https://github.com/jdecked/twemoji"),
    "openmoji": ("emoji", "OpenMoji", "HfG Schwäbisch Gmünd", "CC BY-SA 4.0", "https://openmoji.org"),
    "noto": ("emoji", "Noto Emoji", "Google", "Apache 2.0 / OFL 1.1", "https://github.com/googlefonts/noto-emoji"),
    "clovlets": ("sticker", "Clovlets", "Ken Pan", "CC0 1.0", "https://github.com/Ken-pan/clovlets"),
    "sticker-library": ("sticker", "Sticker Library", "Sabrina Bedjera", "CC0 1.0", "https://github.com/SabrinaBedjera/sticker-library"),
    "kenney-animals": ("sticker", "Animals", "Kenney", "CC0 1.0", "https://kenney.nl/assets/animal-pack-redux"),
    "kenney-emotes": ("sticker", "Emotes", "Kenney", "CC0 1.0", "https://kenney.nl/assets/emotes-pack"),
}


def key(hexes):
    """A code point sequence's key: lowercase, joined by '-', without variation selectors."""
    return "-".join(h.lower() for h in hexes if h.lower() not in ("fe0f", "fe0e"))


def names(openmoji_json):
    out = {}
    for e in json.loads(Path(openmoji_json).read_text()):
        out[key(e["hexcode"].split("-"))] = (e.get("annotation", ""), e.get("group", ""))
    return out


def webp(img, side):
    img = img.convert("RGBA")
    box = img.getchannel("A").point(lambda a: 255 if a > 8 else 0).getbbox()
    if box:
        img = img.crop(box)  # (its see-through margins off: every item fills its square alike)
    img.thumbnail((side, side), Image.LANCZOS)
    canvas = Image.new("RGBA", (side, side), (0, 0, 0, 0))
    canvas.paste(img, ((side - img.width) // 2, (side - img.height) // 2))
    buf = io.BytesIO()
    canvas.save(buf, "WEBP", quality=QUALITY, method=6)
    return buf.getvalue()


def svg(path, side):
    png = subprocess.run(["rsvg-convert", "-w", str(side), "-h", str(side), str(path)], capture_output=True, check=True).stdout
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


def convert(job):
    """A source picture (a file, an SVG, PNG bytes) as an item's WebP `side` px square; none if it can't be read."""
    (how, what), side = job
    try:
        if how == "svg":
            return webp(svg(what, side), side)
        if how == "bytes":
            return webp(Image.open(io.BytesIO(what)), side)
        return webp(Image.open(what), side)
    except Exception as e:  # (a broken source picture: skipped)
        print(f"{what if how != 'bytes' else '?'}: {e}", file=sys.stderr)
        return None


def build(pid, items, out):
    kind, name, author, licence, home = PACKS[pid]
    entries, blob = [], bytearray()
    cover = None
    items = list(items)
    with ProcessPoolExecutor() as pool:
        made = list(pool.map(convert, [(src, SIDE[kind]) for _, _, src in items], chunksize=16))
    for (k, (label, group), _), data in zip(items, made):
        if data is None:
            continue
        cover = cover or data
        entries.append({"f": f"{k}.webp", "n": label, "g": group, "o": len(blob), "l": len(data)})
        blob += data
    head = json.dumps({"id": pid, "kind": kind, "name": name, "author": author, "license": licence, "home": home, "items": entries}, ensure_ascii=False).encode()
    path = out / f"{pid}.stickers"
    path.write_bytes(b"PLYGSTK1" + struct.pack("<I", len(head)) + head + blob)
    if cover:
        (out / f"{pid}-cover.webp").write_bytes(cover)
    print(f"{pid}: {len(entries)} stickers, {path.stat().st_size / 1e6:.1f} MB")
    return {"id": pid, "kind": kind, "name": name, "author": author, "license": licence, "home": home, "count": len(entries), "bytes": path.stat().st_size}


def clovlets(src, meta):
    for a in json.loads((src / "clovlets/manifest.json").read_text())["assets"]:
        yield a["id"], (a.get("title", a["id"]), a.get("groupLabel", "")), ("file", str(src / "clovlets" / a["preview"]))


def sticker_library(src, meta):
    lib = json.loads((src / "sticker-library/sprites.json").read_text())
    themes = {t["id"]: t["title"] for t in lib["themes"]}
    for s in lib["sprites"]:
        yield s["id"].replace("/", "-"), (s["name"], themes.get(s["theme"], s["theme"])), ("file", str(src / "sticker-library" / s["file"]))


def cut(folder, prefix=""):
    """Pictures cut from a sheet (scripts/cut-sprite-sheet.py), named by their files."""
    def items(src, meta):
        for p in sorted((src / folder).glob("*.png")):
            name = p.stem[len(prefix):] if p.stem.startswith(prefix) else p.stem
            if name.strip("_"):
                yield name, (name.replace("face", "").replace("_", " ").strip().lower(), ""), ("file", str(p))
    return items


def main():
    src, out = Path(sys.argv[1]), Path(sys.argv[2])
    out.mkdir(parents=True, exist_ok=True)
    meta = names(src / "openmoji/openmoji.json") if (src / "openmoji/openmoji.json").exists() else {}
    only = sys.argv[3:] or list(PACKS)
    sources = {
        "fluent": fluent, "twemoji": twemoji, "openmoji": openmoji, "noto": noto,
        "clovlets": clovlets, "sticker-library": sticker_library,
        "kenney-animals": cut("kenney-animals"), "kenney-emotes": cut("kenney-emotes", "emote_"),
    }
    manifest_path = out / "packs.json"
    manifest = {p["id"]: p for p in json.loads(manifest_path.read_text())} if manifest_path.exists() else {}
    for pid in only:
        manifest[pid] = build(pid, sources[pid](src, meta), out)
    manifest_path.write_text(json.dumps([manifest[p] for p in PACKS if p in manifest], ensure_ascii=False, indent=1))


if __name__ == "__main__":
    main()
