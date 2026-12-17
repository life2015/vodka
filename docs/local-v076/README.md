# VODKA 0.7.6 local play profile

The [settings snapshot](quality-30.ini) uses DLSS Quality (2560×1440 to
3840×2160), a 30 FPS gameplay cap, DLSS 3× generation and standard Reflex.
Draw distance, traffic and crowd density stay at 100%. Hardware ray tracing,
Ray Reconstruction, the high local and directional shadow settings and the
Ultra BVH setting stay enabled. Select Quality in the upscaling mode control.
The launcher's whole-game Quality preset also changes other options.

The [interactive map](map-pacing.md) temporarily targets 120 rendered FPS
on this profile. The stored gameplay setting remains 30 FPS.

The [High shadow changes](high-shadows.md) have separate checks for the
apartment wall, the elevator and night driving. These checks postdate the
apartment route comparison below.

## Apartment routes

Two starts per configuration on Windows 11, i7-13700K, 32 GB and RTX 4090.
All runs used the same packaged game host and subtitle plug-in with
separate copies of the starting save. On each start, both apartment
exteriors were measured at night and in daylight while standing, turning
right, turning left and walking. The 30 FPS comparison alternated 4× and
3× twice. The 40 FPS runs were an earlier series.

| Cap and FG | Base frames | Base FPS | Frames ≥50 ms |
|---|---:|---:|---:|
| 30 and 3× | 13,028 | 29.97 | 2 |
| 30 and 4× | 12,972 | 29.78 | 10 |
| 40 and 3× | 13,416 | 33.24 | 6 |

In [the measurements](apartment-routes.csv), include only `stock-` (night)
and `day-` segments for these totals. Divide the sum of frames by the sum
of seconds. `t` and `b` identify the Tyrone and chapter three apartment
exteriors. `warm-` revisits and `repeat-` walks are separate. The slowest
one- and five-second windows start on frame boundaries and use complete
intervals within one action. All slow frames within an action count.
Loading and repositioning between actions are excluded.

At 30 FPS, 3 of 422 complete groups of 30 frames fell below 29 FPS with
3×, versus 32 of 417 with 4×. Each action starts its own groups. Both
4× runs reported the requested multiplier throughout sampled gameplay.
The results support keeping the 3× profile for steadier base intervals.
Weather and scene population varied. The OS had no active display output,
so the runs used SDR. HDR values in the snapshot are for the LG C1.
These tests do not measure panel refresh, visual artifacts or input latency.
