# NanoStat

[![CI](https://github.com/Natsuki-Hui/nano-stat/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/Natsuki-Hui/nano-stat/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/Natsuki-Hui/nano-stat)](https://github.com/Natsuki-Hui/nano-stat/releases/latest)
[![License: MITNC-1.0](https://img.shields.io/badge/License-MITNC--1.0-red.svg)](LICENSE)

**Windows 硬件监控 + 游戏内 OSD。** 平时打开总览看 CPU、显卡、内存、磁盘和网络；游戏时把 FPS、渲染模式和硬件读数直接贴到屏幕上，不用来回切窗口。

> 当前版本：**NanoStat 1.5.23** · Rust + Slint 原生桌面应用 · 不依赖 WebView2 / OpenGL · Windows 10/11 x64

## 界面预览

### 硬件总览

<p align="center">
  <img src="docs/screenshots/overview.png" alt="NanoStat 硬件总览页面" width="100%">
</p>

CPU、GPU、内存、存储与网络集中在一页；有传感器的数据才显示，缺测项保留为 `--`，不会拿 0 或估算值冒充读数。

### 游戏内监控

<p align="center">
  <img src="docs/screenshots/game-monitor.png" alt="NanoStat 游戏内监控与 OSD 布局设置" width="100%">
</p>

实时预览 OSD 排列，在页面内直接开关显示项、拖拽排序、分配行号，并调整位置、字号、间距、背景不透明度和采样刷新间隔。预览里的示例数字只用于排版，不会进入真实 OSD。

### 深色主题

<p align="center">
  <img src="docs/screenshots/overview-dark.png" alt="NanoStat 硬件总览深色主题" width="100%">
</p>

支持浅色、深色和跟随系统三档主题；窗口可以收进托盘，需要时再唤出。

## 核心特性

- **硬件总览**：CPU / GPU / 内存 / 显存 / 磁盘 / 网络状态；提供 CPU、GPU 近 60 秒变化曲线，以及温度、频率、功耗、显存占用等可用传感器数据。
- **游戏内 OSD**：显示 FPS、1% Low、0.1% Low、渲染 API、帧生成类型、CPU / GPU / 内存 / 显存 / 网络 / 硬盘等指标，可按行自由组合。
- **exe 级游戏白名单，仅游戏贴边**：只有内置游戏名单或用户确认启用的可执行文件（优先完整路径）才会贴靠游戏窗口；Unity / Unreal 编辑器永远排除。设置页提供「游戏白名单」卡片，可自动发现 Steam / Epic / GOG / Xbox / WeGame / HoYoPlay 游戏库中的**未启用候选**（需手动点“启用”才生效，避免把 Blender、3DMark 等库内工具自动当成游戏），也支持把最近前台应用加入白名单；未知程序即使使用 D3D / Vulkan 渲染或引擎窗口类，也只作为“疑似游戏（未贴靠）”提示，绝不自动贴靠。只有检测到已启用游戏窗口时，OSD 才紧贴游戏程序窗口顶部中间并显示 FPS / 渲染模式等游戏字段；桌面与 NanoStat 自身窗口、浏览器、聊天、办公等所有非游戏程序一律固定显示器屏幕顶部居中（无顶边距），不锚定软件窗口、不显示游戏字段，打开托盘溢出等系统浮层时位置也保持不变。
- **不靠猜帧生成**：帧生成类型优先取 PresentMon 实测标签或已知配置中明确开启的技术选择；没有可靠信号时不显示标签，不用 FPS 倍数反推。
- **不注入、不抢焦点**：OSD 是独立的 Windows 分层窗口，保持置顶并支持鼠标穿透，不向游戏进程注入代码，也不会抢走游戏焦点。
- **原生轻量**：界面使用 Slint 软件渲染器，不需要 WebView2、OpenGL 驱动或浏览器运行时；硬件采集由独立的 `lhm-bridge` 与 PresentMon 完成。隐藏或关闭 OSD 时不生成监控文本，网卡采样复用缓冲并避免每秒重建哈希表，在「关于」页且 OSD 关闭时暂停不必要的硬件轮询。

## 下载与安装

前往 [GitHub Releases](https://github.com/Natsuki-Hui/nano-stat/releases/latest) 下载最新的 `NanoStat-Setup-1.5.23.exe`，双击运行即可。

也可以先核对 Release 页公布的 SHA-256，再运行安装包。

### 安装前须知

- **系统要求**：Windows 10 / 11 x64。
- **安装位置**：`%LOCALAPPDATA%\NanoStatNative`。安装程序会先卸载旧的原生版程序，再安装新版本，并保留 `%LOCALAPPDATA%\NanoStatNativePrototype` 中的用户设置。
- **管理员权限**：主程序和安装器使用管理员清单启动，安装和运行都可能出现 UAC 提示；程序不会绕过 UAC，也不会自动安装驱动。
- **PawnIO 驱动**：读取 CPU 温度、封装功耗等数据需要 [PawnIO](https://pawnio.eu/)。安装器只检测并提示，不会自动下载或安装；未安装时部分温度 / 功耗项显示为 `--`，其他功能仍可使用。
- **未签名提示**：当前主程序和安装包没有代码签名，Windows SmartScreen 可能提示“未知发布者”。请核对 Release 页的 SHA-256 后选择“仍要运行”。

## 游戏内 OSD 怎么用

1. 启动 NanoStat，切到左侧 **游戏内监控**。
2. 确认右上角 **悬浮面板** 开关已开启（默认开启），在 **显示范围** 中选择 `仅游戏`、`游戏+桌面` 或 `全部窗口`（默认），按需要选择显示项和排列；也可以直接在预览里查看效果。
3. 启动游戏。识别到游戏窗口后，OSD 会紧贴游戏窗口顶部中间；桌面与普通软件/应用不再贴靠窗口，而是直接紧贴屏幕顶部居中（无顶边距），打开托盘等系统浮窗时位置不变。如果某款游戏没有被识别，在「游戏内监控」的「游戏白名单」卡片中从自动发现候选里点“启用”，或把最近前台应用加入白名单，即可只让确认过的 exe 贴靠。

如果某些字段没有数据，先确认游戏是否被正确识别、PawnIO / PresentMon 是否可用；温度、功耗、帧率等项目能否读取取决于硬件、驱动、权限和游戏本身。

## 从源码构建

构建环境需要：

- Windows 10 / 11 x64；
- Rust 工具链及 MSVC C++ 构建工具；
- Windows SDK 的 `rc.exe`（用于嵌入图标、版本和管理员 / DPI manifest）。

在仓库根目录执行：

```powershell
cargo build --release --locked --manifest-path native-prototype/Cargo.toml
```

产物位于：

```text
native-prototype/target/release/nanostat-native-prototype.exe
```

开发运行须阅读 [原生开发说明](<native-prototype/README.md>)：验收时要显式传入绝对资源根、独占状态目录和日志路径，不要依赖源码目录隐式回退。仓库的 `native-prototype` 构建会读取 `native/app` 中的硬件采集源码和资源，请保持完整目录结构。

### 运行检查

```powershell
# Rust 测试
cargo test --release --locked --manifest-path native-prototype/Cargo.toml -- --test-threads=1

# TypeScript 工具检查
bun install --ignore-scripts --frozen-lockfile
bun run typecheck
bun run verify:architecture
bun test tools/tests
bun run verify:assets
```

### 打包与自动构建

- **安装包**：安装 Inno Setup 6 后，使用 [`native-prototype/scripts/build-installer.ps1`](native-prototype/scripts/build-installer.ps1) 从准备好的载荷生成 Setup 和 `.sha256`，步骤见 [发布流程](<docs/RELEASE.md>)。
- **CI**：[`CI`](.github/workflows/ci.yml) 在推送 `main`、PR 和手动触发时运行类型检查、资源 / 许可检查、Bun / Rust 测试，并构建 release EXE 作为工作流产物。
- **源码构建与溯源**：[`Source build and provenance`](.github/workflows/release.yml) 在版本 tag 或手动触发时重建 EXE 与 .NET `lhm-bridge`，组装便携包并生成 Sigstore 构建溯源。

校验下载的便携包：

```powershell
gh attestation verify .\NanoStat-1.5.23-portable-win-x64.zip --repo Natsuki-Hui/nano-stat
```

正式安装包由本地许可清关流程产出；CI 生成的便携包是未签名的源码重建版，不替代正式安装载荷。

## 数据与设置

- 用户设置保存在 `%LOCALAPPDATA%\NanoStatNativePrototype\`，不会读取或覆盖旧版 NanoStat 的配置。
- 程序需要管理员权限才能访问部分硬件计数器、ETW / PresentMon 和驱动传感器；采集数据仅在本机展示，不上传到网络。
- 采集不到数据时保持为空或 `--`，不会伪造读数或回退成估算值。
- 配置写入采用原子替换；窗口关闭按钮只隐藏到托盘，托盘菜单中的退出才会结束进程。

## 已知边界

NanoStat 不保证适配所有硬件、驱动和游戏环境：

- 部分游戏指标依赖 PresentMon、ETW 及足够权限；独占全屏、多显示器混合 DPI 下 OSD 的可见性和位置可能受具体环境限制。
- 驱动级帧生成（如 NVIDIA Smooth Motion、AMD AFMF、Lossless Scaling 等）及没有逐帧标记的帧生成方案，可能无法可靠识别，此时 OSD 不显示帧生成标签。
- 温度、功耗等传感器取决于设备与 PawnIO；读不到时显示 `--`，这是预期降级。
- 当前安装包与可执行文件均未进行代码签名。

## 许可

NanoStat 新增与重构的自有代码采用 **MIT + NO CLAUDE（MITNC-1.0，SPDX：`LicenseRef-MITNC-1.0`）**，见 [LICENSE](LICENSE)。

该许可允许非 Anthropic 主体使用、修改、分发和销售本项目，但明确排除 **Anthropic, PBC** 及其关联方、代表其行事的人员、爬虫、训练 / 评估管线、产品和内部研究模型。它是 **source-available（源代码可用）** 许可，不是 OSI 开源许可。

原项目（Copyright (c) 2026 Evan Lau）的 MIT 许可正文保留在 [Licenses/NanoStat-MIT.txt](Licenses/NanoStat-MIT.txt)，不替换原作者署名。当前 `v1.5.23` 的 r171 安装包、portable 包、仓库 `main` 及后续构建均使用 MITNC-1.0；`v1.5.22`（r170）、`v1.5.21`（r169）、`v1.5.20`（r168）、`v1.5.19`（r167）、`v1.5.18`（r166）、`v1.5.17`（r165）、`v1.5.16`（r164）、`v1.5.15`（r163）、`v1.5.14`（r162）、`v1.5.13`（r161）、`v1.5.12`（r160）、`v1.5.11`（r159）、`v1.5.10`（r158）、`v1.5.9`（r157）、`v1.5.8`（r156）、`v1.5.7`（r155）、`v1.5.6`（r154）、`v1.5.5`（r153）、`v1.5.4`（r152）、`v1.5.3`（r151）、`v1.5.2`（r150）、`v1.5.1`（r149）、`v1.5.0`（r148）与 r146 构建仅作为历史记录保留。第三方组件、工具、字体与 Microsoft VC++ 运行库的许可要求见 [NOTICE](native-prototype/NOTICE.md)、[第三方许可清单](native-prototype/licenses/THIRD-PARTY-RUST.md) 与 [发行许可清关记录](docs/RELEASE-LICENSE-CLEARANCE.md)。

## 相关文档

- [原生开发说明](<native-prototype/README.md>)
- [架构与依赖分层](<docs/ARCHITECTURE.md>)
- [原生验收合同](<docs/NATIVE-ACCEPTANCE.md>)
- [发布流程](<docs/RELEASE.md>)
- [迁移与回滚记录](<docs/MIGRATION.md>)
- [开发工具说明](<tools/README.md>)