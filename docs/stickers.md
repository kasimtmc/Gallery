# Emoji and sticker packs

I offer other people's emoji sets and stickers in the photo editor's Layers tab (Emoji → Packs, Sticker → Packs);
they are downloaded only when the user asks. They live in the
[gallery-stickers](https://github.com/kasimtmc/gallery-stickers) repository's latest release: `packs.json` (the
list, each pack with its `kind`: `emoji` or `sticker`; one without is emoji), `<id>.stickers` (a pack) and
`<id>-cover.webp`.

Emoji (256 px):

| Pack | Source | Licence |
|------|--------|---------|
| Fluent Emoji 3D | microsoft/fluentui-emoji (the 3D pictures) | MIT |
| Twemoji | jdecked/twemoji (SVG, drawn at 256 px) | CC BY 4.0 (graphics) |
| OpenMoji | hfg-gmuend/openmoji (618 px colour PNGs) | CC BY-SA 4.0 |
| Noto Emoji | googlefonts/noto-emoji (2D, 512 px PNGs) | Apache 2.0 / OFL 1.1 |

Stickers (512 px):

| Pack | Source | Licence |
|------|--------|---------|
| Clovlets | Ken-pan/clovlets (its 512 px WebPs; AI-made, as its README says) | CC0 1.0 |
| Sticker Library | SabrinaBedjera/sticker-library (`sprites/`; AI-made, as its README says) | CC0 1.0 |
| Animals | Kenney's Animal Pack Redux (round, outlined), cut from its vector sheet | CC0 1.0 |
| Emotes | Kenney's Emotes Pack (the vector speech bubbles), cut from its vector sheet | CC0 1.0 |

The names and groups of every pack come from OpenMoji's Unicode data (Fluent's own where OpenMoji has none). The app
shows each pack's author and licence under its stickers.

## Building and publishing

```
python3 -I scripts/build-sticker-packs.py SOURCES OUT [pack…]
gh release create v1 -R kasimtmc/gallery-stickers OUT/*.stickers OUT/*-cover.webp OUT/packs.json
```

SOURCES holds `noto/` (sparse clone: `2D/png/512`), `twemoji/` (`assets/svg`), `fluent/` (`assets`) and `openmoji/`
(`openmoji-618x618-color.zip` from its release, `openmoji.json` from `data/`) for the emoji; `clovlets/`
(`manifest.json`, `webp/`), `sticker-library/` (`sprites.json`, `sprites/`), `kenney-animals/` and `kenney-emotes/`
for the stickers. Kenney's packs (from kenney.nl or OpenGameArt) ship small PNGs and one SVG sheet with every picture
on it; `scripts/cut-sprite-sheet.py` draws the sheet large, cuts it apart and names each piece by the closest PNG
(its docstring has the two commands). Building some packs only keeps the others in `packs.json`.

A pack's file: the magic `PLYGSTK1`, a little-endian u32 length, that much JSON (kind, name, author, licence, home, items:
file, name, group, offset, length), then the items' data (each a WebP with its transparency, 256 px for emoji and 512 px for stickers). The app unpacks
it into its data folder; a sticker put on a photo is copied out, so removing a pack leaves edits as they are.
