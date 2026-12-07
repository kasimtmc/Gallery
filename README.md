# Gallery

plyGround's gallery for photos and videos: Android first, then Linux and Windows. It plays almost any video and
has AI photo tools that run on your own devices, and it works together with [AirLink](https://github.com/kasimtmc/AirLink).
Package id `com.plyg.airgallery`.

Status: first Android milestone in progress (browsing). The design is in
[docs/design/2026-12-06-gallery-design.md](docs/design/2026-12-06-gallery-design.md), the plans in
[docs/plans/](docs/plans/).

## Layout

```text
app/                  the app (KompozR UI, Rust): screens, the platform's bridge, thumbnails
  kompozResources/    its strings (English, Turkish)
crates/gallery-index/ the media index, free of any platform: items, day/month groups, albums, selection, EXIF,
                      the thumbnails' cache
android/              the Gradle project; Kotlin glue (GalleryBridge.kt: MediaStore, permissions, thumbnails,
                      the system's confirmations, opening from other apps)
```

## Building

Needs Rust (stable), [KompozR](https://github.com/kasimtmc/KompozR) checked out at `/mnt/Data/Projects/KompozR` (the
path is in `Cargo.toml`), and for Android the SDK, NDK 29.0.14206865, `cargo-ndk` and the `aarch64-linux-android` target.

```bash
cargo test --workspace
cargo run -p gallery                      # desktop, for development: shows ~/Pictures (or $GALLERY_DIR)
cargo run -p gallery -- photo.jpg         # one photo, as "open with" does
cd android && ./gradlew installDebug      # on the phone
```

## License

GPL-3.0-or-later (see [LICENSE](LICENSE)).

## Data

- Places (where a photo was taken, named on the device): `crates/gallery-index/data/places.bin`, built by
  `scripts/build-places.py` from [GeoNames](https://www.geonames.org)' `cities5000` and `admin1CodesASCII`, licensed
  under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
- The AI models are downloaded when a tool is first used, from
  [kasimtmc/plyg-models](https://huggingface.co/kasimtmc/plyg-models); their sources and licences are in its model
  card (`docs/models-README.md`).
