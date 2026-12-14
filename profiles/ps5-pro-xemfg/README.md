# VODKA 个人游玩版

**life2015 · Windows x64 · RTX 4090 · USB DualSense / Edge**

This branch preserves my VODKA v0.7.0 play build with USB DualSense tuning, custom ray-traced shadows, DLSS Ultra Quality and standalone XeMFG 3×. It includes the source and portable profile. Supply your own game, build tools and runtime dependencies.

## 这套配置

| 项目 | 当前设置 |
|---|---|
| 核心 | [VODKA v0.7.0](https://github.com/skuza-oss/vodka/tree/ad61e45734ef790fe2de3f16e425eb566e48fc2d) 上的[个人整合版](../../README.md)，运行时代码提交 `ba550ccb1a294fbd5a0c19297dbf3aae810cb54c` |
| 画面 | 3840 × 2160，DLSS Ultra Quality，渲染上限 30 FPS。光追使用硬件模式，BVH 为 Ultra，太阳和局部光追阴影为 High |
| 插帧 | [RTXMFG 配置](RTXMFG-Universal.json)选用独立 XeMFG 3×，目标 30→90 FPS，实际输出随场景变化 |
| 手柄 | 原生 USB 输入、菜单短触感、驾驶触觉、自适应扳机和手柄扬声器。游玩时使用 +10 dB 触觉增益 |

**请保留 F10 中的 DLSS 2×。** 这个选项向桥接程序提供输入，最终 3× 由 XeMFG 配置控制。实景中可查看本机生成的 `RTXMFG-Universal.status.json`，核对 `xemfgGenerating`、`xemfgFrames` 和 `actualFramesPresented`。加载过程和菜单可能暂时不插帧。

测试使用 USB 数据线。Windows 默认播放设备选择耳机或音箱，同时保留手柄播放设备启用、未静音且音量大于零。有线触觉使用手柄的多声道播放设备。蓝牙未做同等实机验证。本分支不含另行开发的启动器音频提示或手柄测试界面。

## 从源码还原

使用[仓库的 Windows 构建环境](../../README.md#build-from-source)，从本分支根目录打开 PowerShell。下面的示例假定自己的游戏位于 `D:\Games\Title\game\game_scarlett_master.exe`。请将 `$root` 换成自己的目录。使用全新目录，已有的日常版本无需重装。

1. 编译核心。原游玩版使用 Rust 1.98.1 和 DXC 1.10.2611。此入口直接运行核心，跳过图形启动器。

```powershell
$env:RUSTFLAGS = '-C target-cpu=x86-64-v3'
$env:CARGO_PROFILE_RELEASE_CODEGEN_UNITS = '1'
$env:VODKA_BUILD_ID = 'ad61e45734ef-local-ds5-pro-rt1'
cargo build --locked --release -p larp
```

2. 使用仓库的[运行库脚本](../../scripts/get-runtimes.ps1)从各自来源安装并校验依赖。保留脚本随附的许可文件。

```powershell
$root = 'D:\Games\Title'
$profileDir = Join-Path $root 'VODKA\PS5-Pro-XeMFG'
if (Test-Path -LiteralPath $profileDir) { throw 'Choose a new profile directory' }
.\scripts\get-runtimes.ps1 -Destination $profileDir -Components D3D12,DLSS,DLSSRR,Streamline,MFG,FSR,XeSS,SDL3
```

3. 从[原版 v0.7.0 压缩包](https://github.com/skuza-oss/vodka/releases/tag/v0.7.0)解出 `shader-replace`，作为下方的 `-BaseShaders`。这样会保留原版的其余着色器，只覆盖[清单](shadow-overrides.sha256)中的 28 个光追程序。省略此参数会使用本次构建生成的全部着色器，编译器差异可能改变字节和性能。

```powershell
.\profiles\ps5-pro-xemfg\Prepare.ps1 -ProfileDir $profileDir -BaseShaders 'D:\Tools\vodka-v0.7.0\shader-replace'
& "$root\VODKA\PS5-Pro-XeMFG.cmd" --check
```

4. 双击 `VODKA\PS5-Pro-XeMFG.cmd` 开始游戏。准备脚本创建新的数据和缓存目录，不导入既有存档。原版、测试版和本分支的用户数据应分开放置。

### 复现参考

原游玩版 `vodka.exe` 的 SHA-256 为 `74868831e2028dce4d013c6765a0b6b053445edb6fcd3fa6593d6b4eb9b68747`。本机安装时会记录实际构建的哈希。参考版包含 164 个着色器及配套文件。仓库不含游戏文件、已编译程序、驱动运行库、缓存、存档或手柄产品照片。

## 来源和致谢

- 上游运行时与许可见 [VODKA](../../README.md#license-and-credits)。本分支保留各来源的提交说明和原始署名。
- 手柄部分基于 Larp 的 [#1909](https://github.com/larpcity/larp/pull/1909)、[#3116](https://github.com/larpcity/larp/pull/3116)、[#3351](https://github.com/larpcity/larp/pull/3351)、[#3102](https://github.com/larpcity/larp/pull/3102) 和本地菜单调校。
- 光追部分参考 [GCSC666/VODKA-PRO](https://github.com/GCSC666/VODKA-PRO/tree/0ea416afbce7277ae40d5c7f75b3cb8d21b3f078) 以及 VODKA [#996](https://github.com/skuza-oss/vodka/pull/996)、[#574](https://github.com/skuza-oss/vodka/pull/574)、[#1241](https://github.com/skuza-oss/vodka/pull/1241)、[#1614](https://github.com/skuza-oss/vodka/pull/1614)、[#1197](https://github.com/skuza-oss/vodka/pull/1197)、[#1246](https://github.com/skuza-oss/vodka/pull/1246) 和 [#1225](https://github.com/skuza-oss/vodka/pull/1225)。
- XeMFG 采用 [Allan 的独立模式配置思路](https://github.com/LadrilloEnBici/Allan/blob/177665b139036c45444e6f50c32e8a0718b1701c/MANU.md)，使用 [MFG-Unlocker 1.7.3](https://github.com/dashdogy/MFG-Unlocker/releases/tag/v1.7.3) 和 Intel XeSS SDK 3.0.2。
