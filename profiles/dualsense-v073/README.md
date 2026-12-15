# VODKA v0.7.3 · DualSense USB 个人游玩配置

[实机版源码与配置](https://github.com/life2015/vodka/tree/a126bdcd1cf1d9e071a7f7d857c47811b10d59d6)保留了 2026-12-15 的本地安装状态。当前分支还包含 [扬声器初始化修复](https://github.com/life2015/vodka/commit/ce9c6d29f61f5f9732088a4eae21355ca70d4397) 和启动器环境变量回归测试。

[installed.sha256](installed.sha256) 记录实机版的两个 EXE 文件，供核对已有安装。重新构建的文件哈希可能不同。

| 项目 | 保存的设置 |
| --- | --- |
| 输入 | DualSense / DualSense Edge，USB 有线，原生输入，强扳机 |
| 反馈 | 握把常规，扬声器强劲。详见[测试与音频设置](../../docs/dualsense.md) |
| 画面 | 3840 × 2160，硬件光追，DLSS 超高质量，光线重建开启 |
| 帧率 | 渲染上限 30 FPS，DLSS 2× 插帧，Reflex 开启 |
| 启动器 | 简体中文，完整着色器预编译 |

## 恢复到单独的便携目录

1. 依照[主说明](../../README.md)准备 Windows 运行时和启动器。便携目录名为 `VODKA\DualSense-v073`，其中放置 `vodka-portable.txt`、`vodka.exe` 和 `vodka-launcher.exe`。首次打开启动器时选择本机路径，再退出。
2. 保留本机 `launcher-config.json` 内的 `paths` 字段，将 [launcher-profile.json](launcher-profile.json) 中的 `launch`、`theme`、`language` 和 `rememberWindowState` 合并进去。该文件刻意省略了路径，请勿整份覆盖。
3. 备份现有配置，再按需将 [settings.ini](settings.ini) 放到便携目录下的 `data\7952987A`，将 [bindings.ini](bindings.ini) 放到便携目录。已有存档保持原样。
4. 将 [Start-DualSense-v073.cmd](Start-DualSense-v073.cmd) 放到与 `VODKA` 文件夹同级的目录。加 `--check` 可检查启动文件是否齐全。正常启动后，在“设置 → 手柄”运行手柄反馈测试。

Windows 默认播放设备应保持为平时的音箱或耳机，手柄播放设备也要启用。此备份仅含源码、配置和文件校验值，不含游戏、存档、运行库或缓存。
