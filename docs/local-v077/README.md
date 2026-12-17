# VODKA 0.7.7 · life2015 Windows profile

[Community download](https://github.com/life2015/vodka/releases/tag/v0.7.7-life2015.1) · [Upstream v0.7.7](https://github.com/skuza-oss/vodka/releases/tag/v0.7.7) · [Previous community build](https://github.com/life2015/vodka/releases/tag/v0.7.6-life2015.1)

## Use the profile

In a fresh portable directory, run `Start-4K.cmd` before opening the
launcher for the first time. Existing launcher users can instead import
[quality-4k.json](quality-4k.json) with the 0.7.7 profile controls.
Save the current profile first. The [INI](quality-30.ini) lists the same
picture settings for manual use. The whole-game Quality preset changes
several other settings.

- 3840×2160 output, DLSS Quality, 30 FPS gameplay cap, DLSS 3× requested,
  Reflex on and Frame Warp off. Use a supported multiplier on your system.
- Draw distance, crowd and traffic at 100%. Ray Reconstruction on, High
  local and directional shadows in both the raster and RT settings,
  High global illumination and Ultra BVH.
- RenoDX HDR tuned for an LG C1 with a 750 nit peak, 203 nit scene white
  and 250 nit UI white. Adjust for your display. With dark edges disabled,
  the native HDR scene and its exposure grid now use the same correction.
- [USB DualSense and Edge](../dualsense.md) with original grip strength,
  strong speaker and adaptive triggers. Keep the controller audio device
  enabled and unmuted. Choose the TV, speakers or headphones as the
  Windows default output. The launcher has a five-step feedback test.
- [HUD recomposition](../dlss-split-hud.md) and temporary
  [interactive map pacing](../local-v076/map-pacing.md) are carried forward.

Use a separate directory and keep your previous installation and saves.
A fresh cache needs preparation. The 0.7.7 shader keys changed and the
seven replacement shaders also differ from upstream. Allow the first
launch to finish. Do not mix executables and shader folders across builds.

## High shadows

The [shadow changes and attribution](../local-v076/high-shadows.md)
carry forward the Wave32 tile and atlas work based on
[@hodenbaer's #2460](https://github.com/skuza-oss/vodka/pull/2460).
This build also handles missing BLAS refit sources, samples local and
directional shadows four times and filters the local result with a
depth check. The [compatibility test](../../crates/larp-gpu/tests/v072_cache_compat.rs)
checks 183 files against the 0.7.7 list with seven explicit DXIL changes.

A separate 4K wall test sampled 32 source frames per pack. Across valid
frames, the median of the 90th-percentile local edge deviation fell from
3.30 px (27 valid, upstream shaders) to 0.49 px (32 valid, modified).
The wrist can still show a light gap. This test covers one indoor wall.
Vehicle shadow edges in generated frames and long drives need further review.

## Apartment routes

Windows 11, i7-13700K, 32 GB, RTX 4090, 4K HDR. One run per row with
the same local 0.7.7 build, a 30 FPS cap and DLSS 3×. Each run covers
16 timed sections across the Tyrone and chapter three apartment exteriors
by day and night, standing, panning in both directions and walking.
Warm revisits and visual captures are excluded. FPS is the total number
of source frames divided by elapsed time, before frame generation.

| DLSS input | Shadow pack | Frames | Avg FPS | p99 frame time | Frames ≥50 ms |
|---|---|---:|---:|---:|---:|
| Quality, 2560×1440 | Modified | 6,466 | 28.89 | 42.4 ms | 14 |
| Ultra Quality, 2960×1664 | Modified | 6,311 | 26.68 | 51.0 ms | 74 |
| Ultra Quality, 2960×1664 | Upstream | 6,344 | 26.96 | 48.9 ms | 57 |

Quality gave the more consistent result. Even there the slowest
30-frame window averaged 25.67 FPS. The Ultra Quality comparison isolates
the shader pack within this fork. A single pair cannot establish a
repeatable performance cost. The table describes the local play build.
The portable release is rebuilt from the same runtime sources.
