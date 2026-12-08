# Sticker packs

I offer other people's emoji sets in the photo editor's Layers tab (Sticker → Packs); they are downloaded only when
the user asks. They live in the [gallery-stickers](https://github.com/kasimtmc/gallery-stickers) repository's latest
release: `packs.json` (the list), `<id>.stickers` (a pack) and `<id>-cover.webp`.

| Pack | Source | Licence |
|------|--------|---------|
| Fluent Emoji 3D | microsoft/fluentui-emoji (the 3D pictures) | MIT |
| Twemoji | jdecked/twemoji (SVG, drawn at 256 px) | CC BY 4.0 (graphics) |
| OpenMoji | hfg-gmuend/openmoji (618 px colour PNGs) | CC BY-SA 4.0 |
| Noto Emoji | googlefonts/noto-emoji (2D, 512 px PNGs) | Apache 2.0 / OFL 1.1 |

The names and groups of every pack come from OpenMoji's Unicode data (Fluent's own where OpenMoji has none). The app
shows each pack's author and licence under its stickers.

## Building and publishing

```
python3 -I scripts/build-sticker-packs.py SOURCES OUT [pack…]
gh release create v1 -R kasimtmc/gallery-stickers OUT/*.stickers OUT/*-cover.webp OUT/packs.json
```

SOURCES holds `noto/` (sparse clone: `2D/png/512`), `twemoji/` (`assets/svg`), `fluent/` (`assets`) and `openmoji/`
(`openmoji-618x618-color.zip` from its release, `openmoji.json` from `data/`).

A pack's file: the magic `PLYGSTK1`, a little-endian u32 length, that much JSON (name, author, licence, home, items:
file, name, group, offset, length), then the items' data (each a 256 px WebP with its transparency). The app unpacks
it into its data folder; a sticker put on a photo is copied out, so removing a pack leaves edits as they are.
