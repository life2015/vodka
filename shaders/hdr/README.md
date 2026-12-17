# Native HDR for the local 0.7.7 build

This is a local integration. No game, save, translation database, driver package or frame-generation DLL is part of this source change.

## Sources and credits

- The settings, startup refresh and HUD white control build on [somacoder #1287](https://github.com/skuza-oss/vodka/pull/1287), revision a15bc16. The paper white cache exclusion and HDR10 palette optimization come from [hodenbaer #1538](https://github.com/skuza-oss/vodka/pull/1538) and [#1715](https://github.com/skuza-oss/vodka/pull/1715), revisions 0f3a403 and 3d7b9fc.
- [CuddlyBlanket, LARP Frontier RC12.8](https://git.gtahub.st/cuddlyblanket/larp-frontier/src/commit/97bc033335206a698e74b3e8f0802a0168228841/shaders/replace) supplies the twelve composite and two PQ pixel shader sources and the reference native b13 space50 layout. Thanks to [sov87/hdr-larp](https://github.com/sov87/hdr-larp) for the HDR composite and highlight shoulder work. Retain the upstream GPL terms and shader headers.
- [clshortfuse/RenoDX](https://github.com/clshortfuse/renodx) provides the RenoDRT and PsychoV-22 implementation, colour spaces and upgrade logic. The library under renodx is the RC12.8 vendor snapshot. See [SOURCE.txt](renodx/SOURCE.txt) and [the MIT license](renodx/LICENSE).

## How it works

The Windows application enables the native-hdr GPU feature. The GPU build script compiles the 14 pixels at shader model 6.6 and embeds the resulting DXIL in the core. Set DXC to the Windows SDK dxc.exe when it is outside the usual Kits directory. The stock shader-replace files stay separate. No external ReShade hook is involved.

The prepare and play paths read the HDR preference before replacement selection. An SDR display keeps the regular set. With HDR10 available the runtime validates the entire embedded set before selecting it. Only those pixel replacements get a 32-DWORD root parameter, under the usual 64-DWORD budget. The replacement identity includes the selected DXIL. Quality controls update constants on the next draw without changing that identity. The native path requires both the scene and PQ passes and leaves the game's shoulder in place if grading is disabled.

The display peak slider feeds the game's own setting and the shader target. Scene white applies before the HUD. The HUD uses the original VODKA plane and overlay controls. LeonidaSub has its own fixed white setting and does not track subsequent HUD slider changes. For a baseline choose Off in the tone mapper menu while leaving HDR10 enabled. Restart after changing HDR10 or the Windows output.

See the capture logs for separate HDR display, scene, PQ, DLSS-G, Frame Warp and subtitle diagnostics. Source parity and numerical checks cannot establish panel calibration.

For an offline build of the HDR pipeline cache on an SDR monitor use the configured HDR profile and set LARP_PRELOAD_HDR=1 only for the prepare-shaders --pipelines process. The runtime never reads this flag when starting the game. The two variant sets use separate manifests under the same cache.

Set LARP_PRELOAD_HISTORY=1 for a full hardware preparation when a previous gameplay cache is available. After validating shader containers this also queues the recorded graphics, compute and quad combinations and waits for them to finish. The history stage never starts the game or mounts a save.

## Screen edges and local exposure

The twelve embedded scene shaders handle the vignette and screen gradients independently. With dark screen edges off, the scene uses unit RGB factors before the local exposure lookup. The exposure grid still goes through the original translator correction. Both sides must agree. The gradient switch uses word 25 of b13 space50 and stays active even if tone mapping is disabled. The two PQ output shaders are unchanged.

For a live HDR check, inspect the scene and PQ passes during gameplay. Both should report enabled=true when grading is active. With dark edges off, the scene should also report remove_gradient=true. The title screen can use the PQ pass alone.
