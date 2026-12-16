# Interactive map frame pacing

This profile targets 30 rendered FPS with DLSS 3× in the world. Entering
the interactive map temporarily raises the game's own cap to 120 FPS for
the 120 Hz LG C1. Returning to the pause screen, switching to Overview or
closing the map restores the current gameplay choice. The F10 selection
and the on-disk settings stay unchanged.

## Why the map used to run at 30 FPS

The settings manager applied the same cap to world and UI frames. On
the map, the Streamline present path in `larp-gpu/src/dlssfg.rs` logged
`no_inputs`. It had no usable input from the current scene dispatch, so
it paused frame generation. The previous host spent a median 31.5 ms
waiting in each 33.3 ms map frame. The new cap lets the map draw fresh
frames while leaving the frame generator's input checks in place.

## Scope and fallback

- The map camera callback publishes a frame number after the existing
  visibility and input checks succeed. The settings job reads only this
  number. Unbinding the map clears it. A missed unbind expires after two
  frame tokens.
- The next idle settings update changes the game's frame interval and
  its minimum time step together. A queued F10 change takes priority.
  Only an explicit 30 FPS selection qualifies. Title defaults, other
  rates and a valid `LARP_FRAME_RATE` override retain their own behavior.
- This build uses the existing menu integration in `bindings.ini`.
  Keep keyboard/mouse support, `NativeAim` and `MenuMouse` enabled even
  when using a gamepad. Without the hooks, the configured cap stays in
  effect. No new input mappings or game data are required.
- For direct diagnostic launches, `LARP_MAP_FPS` accepts `60`, `90`
  or `120`. An unset variable selects 120 and `0` disables the override.
  The normal play shortcut clears diagnostic variables.

## Checks on the local RTX 4090

The release build used the [Quality profile](quality-30.ini), a private
save copy and scripted gamepad input. Windows exposed no active display
to the test process. Rendering used SDR. These numbers measure host
frame intervals and the DLSS status reported by the application. The
panel's HDR output, actual scanout and physical input latency remain
unverified.

1. From the world, open the pause screen, select Map, pan horizontally,
   back out to the pause screen, then return to the world. Repeat with
   vertical movement. Keep captures off during these timed runs.
2. Separately switch from Map to Overview and back using the shoulder
   buttons, return to pause and re-enter Map. The sequence of temporary
   targets was 120, 30, 120, 30, 120, 30 FPS. Overview averaged 30 FPS.
   During panning, all seven adjacent pairs of eight consecutive
   readbacks showed 4–7 pixels of horizontal motion at 1920×1080.
3. A preliminary build received a 0.43 stick deflection for a nominal
   0.8 seconds at each rate. In the settled screenshots, displacement
   was about 191 pixels at 30 FPS and 209 at 120. A reverse pan returned
   within 9 and 2 pixels of the start. Both zoom directions worked.
   These are single samples with capture overhead. No stick scaling
   was added.
4. Run the Rust workspace tests. The local run passed 2,430 tests with
   56 ignored. New tests cover expiration, supported map rates, user
   and environment choices, and simultaneous edits or resets in F10.

## Matched runs without captures

Both builds used the same resolution, game settings, plug-ins and save.
Each ran one horizontal and one vertical pass. Pad holds were scaled by
the requested map rate, with the same pauses at 30 FPS. Each map visit
lasted about 17 seconds. The timings below exclude 1.2 seconds at both
ends of the visit, bounded by the surrounding pause screens. FPS uses
elapsed host timestamps. P99 uses the nearest rank of frame intervals.

| Build and movement | Frames | Base FPS | Median ms | P99 ms | Median pacing wait ms |
|---|---:|---:|---:|---:|---:|
| Original, horizontal | 457 | 30.00 | 33.3 | 33.8 | 31.6 |
| Original, vertical | 458 | 30.00 | 33.3 | 33.7 | 31.6 |
| Map override, horizontal | 1,845 | 119.17 | 8.3 | 11.6 | 6.5 |
| Map override, vertical | 1,865 | 120.01 | 8.3 | 9.3 | 6.6 |

Including the live cap changes, the two override windows averaged
118.9 and 118.8 FPS. One frame at the second transition took 51.2 ms.
When leaving the pause screen for the world, the longest intervals in
the first 15 frames were 123.4 and 75.5 ms originally, then 76.0 and
84.4 ms with the patch. Both builds showed GPU waits during resumption.
Two visits per build are insufficient to infer a change in this hitch.
Both builds averaged 30.0 base FPS over the next 105 frames on each
return and logged `presented_each=3` with status zero.
