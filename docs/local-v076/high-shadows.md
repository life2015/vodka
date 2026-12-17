# High ray-traced shadows on the 0.7.6 play branch

This checkpoint starts at `5de30af`. It changes the renderer and seven compute
shaders. Keep the launcher, runtime and replacement pack together. The
launcher checks the full pack, including the guarded NVIDIA variant.

## Changes

1. Thanks to [@hodenbaer](https://github.com/hodenbaer) for
   [#1614](https://github.com/skuza-oss/vodka/pull/1614) and
   [#2460](https://github.com/skuza-oss/vodka/pull/2460). The shader subset
   of `231928f0d0` shares the atlas entry from the allocating lane and
   combines both Wave32 halves before classifying a full 8×8 local tile.
2. If a bottom-level acceleration structure loses its refit source, a full
   rebuild can need more scratch space. Eligible rebuilds use disjoint
   scratch ranges, limited to 16 MiB per job and 64 MiB per batch.
3. Directional shadows sample four rotations of the same disc position.
   For local lights, five tracing shaders use four directions and retain the
   original sample on incomplete measurements. The projected major radius
   targets at most 12 units, with a floor of 12% of its original size.
   Valid measurements favor the current frame. A depth-aware filter uses a
   radius of 3.5–8 internal pixels and attenuates visibility below 0.055
   before square-root encoding. Dark contact shadows may deepen.

## Checks

Build the replacement pack with the release DXC. The seven changed shaders
use `-T cs_6_6 -E main -HV 2021 -O3 -Qstrip_reflect`. The local cache test
retains the public baseline for all 182 files, including view declarations,
and lists the seven expected DXIL differences separately.
The LF checkout rule keeps the 86 declarations identical in the launcher's
recovery data and in the on-disk pack, even with Windows auto-conversion.

Run from the repository root with the packaged files in `target/shader-replace`
and the launcher frontend built.

```powershell
cargo test --release --locked -p larp-gpu --lib
cargo test --locked -p larp-gpu -p larp-shader --test v072_cache_compat --test shadow_atlas
cargo test --release --locked --manifest-path launcher/src-tauri/Cargo.toml -- --ignored bundled_shader_fingerprint legacy_updater_repairs_the_release_pack
```

## Visual check

On Windows 11 and RTX 4090, the instrumented test build used 4K HDR10,
DLSS Quality, Ray Reconstruction, both RT shadow settings on High, 100%
draw distance and a 30 FPS cap. Frame generation was off. Four starts in
the chapter three apartment kept the wall shadow visible across 488
sampled frames. None of the 480 adjacent measured pairs had a change
greater than four 1080p pixels in the 20–80% transition width. Check the
wall below the switch while turning, and watch for light leaking by the wrist.

Short wall, elevator and night driving runs averaged about 30 rendered FPS.
Long drives and generated frames during DLSS 3× playback still need separate
visual checks. The apartment benchmarks in the [profile](README.md) predate
this change.
