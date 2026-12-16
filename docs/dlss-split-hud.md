# Native split HUD for 4K output

This experiment uses the game's existing second display plane on the local VODKA 0.7.5 HDR build. It is independent of the upscaler's internal render resolution. Keep a known working binary available until the new configuration has been tested in gameplay.

## Activation

The process reads one ASCII or UTF-8 token from `dlss-hud.txt` beside `vodka.exe` at startup. Restart after changing it. The local HDR launcher's one-time installer selects `recompose`.

| Token | Behavior |
| --- | --- |
| Missing, invalid or `off` | Original title layout and DLSS-G inputs |
| `split` | Separate 4K HUD, apply camera warp to the scene, draw the original UI in screen space |
| `alpha` | Also tag full-resolution UI coverage with Streamline |
| `recompose` | Also request separate interpolation and composition from DLSS-G |

The output must be 3840 × 2160, with the normal non-ultrawide budget path. Both budget locations must accept the allocation before the title's UI plane is enabled. The paired layout requires two 4K scene buffers and two 4K UI buffers. At the game's tile granularity this changes the allocation from 64 to 128 MiB. The R8 target adds about 7.9 MiB. SDK resource costs are additional.

## Rendering order

1. The graphics queue picks the PQ plane as the scene for HDR10, even when the UI plane is submitted first. SDR uses the first plane. The host validates the second plane against the scene extent and identity for this present.
2. The normal Reflex 2 path produces the scene and bidirectional distortion field. DLSS-G and the actual present share the very same selected scene resource. The warp output lives in one present call. A missing, aliased or mismatched layer pauses rotation in the split mode, discards prediction and resets history at the layout transition. Camera motion resumes with a valid pair.
3. A full-screen draw samples the same UI texture, sampler and coordinates as the visible blend into a single-channel R8 UNORM mask. The opaque VODKA panels use the exact rectangles of their pending uploads. They share a snapshot, so a concurrent F9 visibility change cannot mark different pixels in the two passes. The mask is regenerated each eligible frame. Separate compositor windows remain outside the game's swap chain.
4. Streamline receives depth, motion vectors, scene color, an optional bidirectional distortion field and the optional `kBufferTypeUIAlpha` tag in one call. Immediate-copy tags use resources kept alive by the direct queue fence. Size, format, availability and the option mode participate in validation and caching. A rejected UI option first retries the same frame count with the original options. An augmented tag failure drops that generation attempt and disables the optional mask until resize. The existing fallback handles a further rejection of the original tag set.
5. The original premultiplied UI is composed over the final scene, preserving the existing SDR-to-PQ conversion at the chosen paper white. No mask is inferred from a difference of two scene images.

## Verification

Look for `DLSS HUD: native plane reservation` with `active=true`, a `layout=Paired` observation, and a successful foreground `presented_each=3` sample with `ui_alpha=true ui_recomposition=true`. Check that Frame Warp telemetry advances on camera pans. `ui_recomposition` records accepted game options. A driver or external tool can still override them.

The tests in `planes/tests.rs` use a real D3D12 device and synthetic 3840 × 2160 surfaces. The test verifies single-pixel strokes, translucent edges and an opaque host panel over a moving high-contrast background, then clears the interface and checks the same reused mask. It also verifies PQ output at 150 nits. The rotation test checks both field directions and the subsequent identity frame. Neither test starts the game or invokes DLSS generation.

```powershell
cargo test --offline --locked -p larp-gpu --lib --features native-hdr -- --ignored --nocapture --test-threads=1 planes::tests::gpu_ framewarp::field::tests::gpu_rotation_and_identity_match_reference
```

For the in-game check, hold the same interaction prompt on screen and pan left, stop, then reverse the camera. Compare the prompt, text edges, minimap, menu transitions and the map. Use the same profile, scene, time of day and camera movement for comparisons. Check HDR luminance and foreground frame rate. World-space markers rendered directly into the 3D scene can still need separate treatment.

## Credits

The late UI composition approach was inspired by CuddlyBlanket and the contributors to [LARP Frontier RC12.8](https://git.gtahub.st/cuddlyblanket/larp-frontier), especially its `hudless.rs` and `LARP_UI_PLANE` implementation. This version uses VODKA's native two-plane output and allocation path. Thanks to the VODKA, LARP, Frame Warp and HDR contributors. See [Frame Warp credits](frame-warp.md), [NVIDIA Streamline 2.14.16 DLSS-G integration guidance](https://github.com/NVIDIA-RTX/Streamline/blob/v2.14.16/docs/ProgrammingGuideDLSS_G.md#66-enabling-user-interface-recomposition) and the [buffer type definitions](https://github.com/NVIDIA-RTX/Streamline/blob/v2.14.16/include/sl_core_types.h).
