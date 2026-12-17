# Local HDR check

Build in an x64 Visual Studio developer shell with a current Windows SDK using `Build.cmd`, or use clang-cl and lld-link with the same flags. Put CheckHDR.exe next to the custom vodka.exe and vodka-launcher.exe. The sample CheckHDR.cmd is for the parent game directory and expects VODKA\DualSense-v077-HDR. Running the executable directly also works.

The read-only utility checks the DXGI outputs, this profile’s settings.ini, the most recent Play block in logs/launcher.log, the MFG status file and the separate ViceHook and LeonidaSub logs. Successful engine samples are grouped by presentation count. A DLAA confirmation requires an evaluated frame with matching input and output sizes and a performance-quality index of 5. Subtitle logs belong to the plugin’s most recent session and may predate a failed launch.

A setup with multiple active screens needs a manual check that the application is on the intended display. For a useful result run in the foreground, reach gameplay and turn the camera. Normal focus loss and menus can produce a 1x sample even when a higher multiplier is working in gameplay.

The HDR build logs the game window state and active swap-chain state next to each DLSS-G sample. The combined count requires a frontmost game window, active HDR10, a successful DLSS-G status and the reported number of actual presentations in the same observation. A missing foreground handle counts as unknown. Older logs can establish initial window focus only.

Build CheckHDRTests.cpp with the same flags and run it to exercise the parser with synthetic observations without opening a game or reading a live device. Keep assertions enabled. The tool separates the plugin’s static preview from actual police-radio caption draws. Other channels do not emit the same acknowledgement.

## Native HUD and DLSS 3×

The checker reads new `hud_layout`, `ui_alpha`, and `ui_recomposition` fields from a single foreground DLSS-G report at a time. It requires a successful status and three presentations. The additional input and options checks use a separate MFG status record matched to the process start. A generic HUD-less tag alone cannot establish that the title supplied an independent layer. These checks establish the data path. They do not grade generated pixels.

See [the native split HUD experiment](../../docs/dlss-split-hud.md) for the four modes and hardware test.

## Standalone XeMFG and police subtitles

In the earlier XeMFG preset, DLSS-G 2× supplies inputs to standalone XeMFG. The provider handles the final output. The parser checks that processBirth matches the launch, standalone generation is active, game frame generation is running, and measured and requested factors agree. A short FPS observation requires a sample age below three seconds at the time of writing. Status files may refresh about every 30 seconds. A paused report can retain numeric fields from the preceding sample.

The local launcher passes LEONIDASUB_POLICE_CAPTIONS only to mod-enabled gameplay. The plugin reports its policy in [M3_POLICY] and records calls filtered before a pursuit as [M3_FILTER]. The control affects captions only. No subtitles, audio, or game assets need to be added to the repository to test this behavior.
