# Measurements

| What | Target | Measured | Where |
|---|---|---|---|
| Debug APK | — | 51.8 MB (libgallery.so 22.6 MB, dex 12.8 MB) | 2026-12-06, arm64 only |
| Debug APK, with mpv and ONNX Runtime | — | 111 MB of files, stored (libonnxruntime.so 36.3 MB, libgallery.so 28.6 MB, libavcodec.so 12.5 MB, dex 11.0 MB, libmpv.so 8.8 MB); the file 163 MB (Gradle's incremental packaging leaves gaps) | 2026-12-07, arm64 only, models not in it |
| First grid with 20 000 items | ≤ 1 s | not yet measured | Xiaomi 14 Ultra (install via USB blocked) |
| Frames over 8.3 ms while scrolling | < 1 % | not yet measured | Xiaomi 14 Ultra |

## AI tools (desktop, 16 cores, ONNX Runtime CPU; 1600×1200 photo)

| Tool | First run (loads the model) | Next runs |
|---|---|---|
| Background removal (BiRefNet lite fp16) | 13.4 s | 10.4 s |
| Tap to select: encode once | 0.70 s | 0.71 s |
| Tap to select: each tap | 0.19 s | 0.06 s |
| Object removal (LaMa fp32, 512²) | 9.3 s | 2.5 s |

Background removal after the switch to BiRefNet lite 512 (fp32): 2.6 s next runs, peak 1.96 GB (the 1024 export:
10.4 s, peak 7.3 GB — MIUI killed Gallery past 6 GB). Peaks (4000×3000): tap to select 0.38 GB, object removal 1.0 GB.
ONNX Runtime's CPU arena and memory pattern are off: memory goes back after each run.

Object removal on big-lama (any size): the region scaled so the hole is ~200 px long in the model (its longer side
384–1024), the lost fine detail put back from around the hole. A toy car covering 40 % of a 1080×1922 picture:
1.0 s on the desktop (at 1024 it was 3.5 s and a grey haze); a small object 1.7 s; never run bigger than the region
(a small hole scaled up came out blotchy). On a plain ground the fill's tone is evened out with the ground's (a few
blurs at the model's size: no measurable cost). Worst case (a region at 1024):
7.6 s, peak 2.3 GB.

Plan 5b's tools on the desktop (16 cores): enhance 1080×1922 5.2 s, 3000×2000 15.4 s (half size, 256 px tiles);
colorize 2.0 s (512²); a style 0.9 s (longer side 1024); pencil 1.6 s. On the phone all four worked (2026-12-07).
Face restoration (desktop): 2 faces found in 30 ms, restored in 2.4 s (GFPGAN at 512 per face).
