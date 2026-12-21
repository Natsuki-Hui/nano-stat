# NanoStat

[![CI](https://github.com/Natsuki-Hui/nano-stat/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/Natsuki-Hui/nano-stat/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/Natsuki-Hui/nano-stat)](https://github.com/Natsuki-Hui/nano-stat/releases/latest)
[![License: MITNC-1.0](https://img.shields.io/badge/License-MITNC--1.0-red.svg)](LICENSE)

**Windows 硬件监控工具。** 看电脑状态时打开总览；玩游戏时把 FPS、显卡温度等信息放在屏幕上，不必切出去查。

> 当前正式版本：**NanoStat 1.5.0**（Rust + Slint 原生版，不需要 WebView2）。源码在 GitHub 仓库，Windows 安装包在 [GitHub Releases](https://github.com/Natsuki-Hui/nano-stat/releases/latest) 提供。

## 下载与安装

前往 [GitHub Releases](https://github.com/Natsuki-Hui/nano-stat/releases/latest) 下载最新安装包，例如 `NanoStat-Setup-1.5.0.exe`。

- **系统要求：** Windows 10/11 x64。
- **安装位置：** `%LOCALAPPDATA%\NanoStatNative`；安装程序会先卸载旧的原生版，再安装新版本，并保留 `%LOCALAPPDATA%\NanoStatNativePrototype` 中的用户设置。
- **需要管理员权限：** 程序使用管理员清单启动，安装和运行都可能出现 UAC 提示。
- **CPU 温度需要 PawnIO：** 安装程序会检测 PawnIO，未安装时提示前往 [https://pawnio.eu/](https://pawnio.eu/) 安装；安装器不会自动下载或安装驱动。
- **未签名提示：** 当前主程序和安装包没有代码签名，Windows SmartScreen 可能显示“未知发布者”；请核对 Release 页公布的 SHA-256 后选择“仍要运行”。
- **winget：** 清单已提交到 [microsoft/winget-pkgs#512075](https://github.com/microsoft/winget-pkgs/pull/512075) 审核；合并后可使用 `winget install --id NanoStat.NanoStat -e` 安装。清单源文件见 [`packaging/winget/`](packaging/winget/README.md)。

## 界面预览

下面的截图用来展示页面布局。硬件读数会随电脑和运行状态变化；游戏监控页中的预览数字是示例，不代表真实游戏测量结果。

### 硬件总览

<p align="center">
  <img src="docs/screenshots/overview.png" alt="NanoStat 硬件总览页面" width="90%">
</p>

在一个页面里查看处理器、显卡、内存、磁盘和网络状态。硬件是否提供温度、频率或功耗数据，取决于设备、驱动和 PawnIO。

### 游戏内监控

<p align="center">
  <img src="docs/screenshots/game-monitor.png" alt="游戏监控页面及 OSD 布局预览" width="90%">
</p>

这里可以预览 OSD 排列、调整显示项和外观。页面上的示例数字只是排版预览；实际游戏数据由采集器提供，无法确认的帧生成类型不会靠 FPS 倍数推算。

### 详细设置

<p align="center">
  <img src="docs/screenshots/settings.png" alt="游戏监控详细设置" width="90%">
</p>

可以开关监控项、调整顺序和所在行，也可以设置 OSD 位置、字号、字段间距、背景透明度和刷新频率。

## 能做什么

- **查看硬件状态：** CPU、GPU、内存、显存、磁盘和网络。可用时显示占用率、温度、频率、功耗等信息；总览也提供一段近期变化曲线。
- **游戏时看关键指标：** 把 FPS、渲染 API、帧生成类型，以及 CPU / GPU 和内存数据显示在游戏画面上。只有 PresentMon 或已知配置/状态明确给出帧生成类型时才显示对应标签，不用 FPS 倍数猜测。
- **检测到渲染模式后贴顶居中：** 识别到 D3D9 / D3D11 / D3D12 / Vulkan / DXGI / OpenGL 渲染模式时，OSD 会紧贴游戏窗口客户区顶部居中；窗口化游戏也可触发。
- **按自己的习惯排版：** 选择显示项、调整顺序、分到不同的行，并设置位置、字号、间距和背景透明度。同一行文字按可见字形的中线对齐。
- **不抢鼠标和焦点：** OSD 是独立的 Windows 分层窗口，保持置顶并支持鼠标穿透，不需要向游戏注入代码。
- **照顾日常使用：** 支持深色、浅色和跟随系统；窗口可收进托盘，需要时再叫出来。

## 获取和构建

除了下载安装包，也可以从源码自行构建。构建环境需要：

- Windows 10/11 x64；
- Rust 工具链及 MSVC C++ 构建工具；
- Windows SDK 的 `rc.exe`（用于嵌入图标、版本与管理员/DPI manifest）。

界面使用 Slint 的软件渲染器（`renderer-software`），**不需要 OpenGL 驱动或 WebView2**。

在仓库根目录打开 PowerShell：

```powershell
cargo build --release --locked --manifest-path native-prototype/Cargo.toml
```

构建完成后，程序位于：

```text
native-prototype/target/release/nanostat-native-prototype.exe
```

运行前请阅读 [原生开发说明](<native-prototype/README.md>)：开发验收必须显式指定绝对资源根、独占状态目录和日志路径，不再隐式回退到源码目录。真实 UI/游戏测试会启动管理员进程并可能操作前台，不能当普通单元测试运行。

> 请保留仓库的目录结构。`native-prototype` 构建时会从 `native/app` 读取硬件采集源码和运行资源；单独复制 `native-prototype` 子目录并不能构建出完整程序。

### 打包安装程序

在已准备好的安装载荷目录、并安装 Inno Setup 6 后，可运行仓库内的打包脚本：

```powershell
pwsh native-prototype/scripts/build-installer.ps1 `
  -PayloadDir <已装配的载荷目录> `
  -OutputDir native-prototype/dist `
  -Revision r148
```

脚本会调用 `ISCC.exe` 编译 `native-prototype/installer/NanoStat.iss`，并输出安装包和 `.sha256` 校验文件；详细步骤见 [发布流程](<docs/RELEASE.md>)。

### 自动构建与构建溯源

仓库通过两条 GitHub Actions 工作流自动验证和构建：

- [`CI`](.github/workflows/ci.yml)：在推送 `main`、Pull Request 和手动触发时运行类型检查、资源与许可清关检查、Bun 测试、Rust 测试，并构建 release EXE 作为工作流产物。
- [`Source build and provenance`](.github/workflows/release.yml)：在 `v*` tag 或手动触发时从源码重建 EXE 与 .NET 10 `lhm-bridge`，组装 `NanoStat-<版本>-portable-win-x64.zip`（含许可清单与 x64 VC++ 运行库），并生成 Sigstore 构建溯源证明；带 tag 触发时会将该便携包附加到对应 GitHub Release。

可用 GitHub CLI 校验下载的产物确实来自本仓库的 Actions 工作流：

```powershell
gh attestation verify .\NanoStat-1.5.0-portable-win-x64.zip --repo Natsuki-Hui/nano-stat
```

正式安装包仍由本地许可清关流程产出（`build-installer.ps1` 会校验 EXE 的 SHA-256 与清关记录一致）；CI 生成的便携包是从源码重建的未签名版本，不作为正式安装载荷的替代品。`v1.5.0` tag 早于工作流上线，因此该版本的便携包可在 Actions 运行记录中下载，后续 tag 会自动附加到 Release。

## 运行时数据与设置

- NanoStat 使用独立配置目录：`%LOCALAPPDATA%\NanoStatNativePrototype\`。它不会读取或覆盖旧版 NanoStat 的设置。
- 游戏采集使用仓库附带的工具和桥接组件。需要哪些数据、能否读取，取决于硬件型号、驱动和 Windows 权限。
- 程序始终要求管理员启动，可能出现 UAC；不会绕过 UAC 或自动安装驱动。温度、功耗与 ETW 是否可用仍取决于设备、驱动与权限，管理员启动不等于传感器数据齐全。
- 数据拿不到时会保留为空或标记不可用，不会把估算值冒充实测值。

## 项目结构

```text
.github/workflows/      CI 与源码构建/构建溯源工作流
native-prototype/       原生桌面应用的 Rust crate
  src/                  窗口逻辑、硬件接线、设置和 Win32 OSD
  ui/                   Slint 界面与图标
  assets/               程序图标和 Windows 资源
  scripts/              构建、打包和验证脚本
  installer/            Inno Setup 安装脚本
  licenses/             发行载荷的第三方许可清单与清关记录
  notes/                开发笔记
  Cargo.toml            Rust 依赖与构建配置
native/app/             复用的硬件采集源码及运行工具
packaging/winget/       winget 清单与维护说明
fonts/src/              字体源文件和对应许可
Licenses/               项目许可文本
docs/screenshots/       本 README 使用的界面截图
docs/                  开发记录
```

## 开发与测试

运行 Rust 单元测试：

```powershell
cargo test --release --locked --manifest-path native-prototype/Cargo.toml -- --test-threads=1
```

Bun 只负责开发检查，不作为产品运行依赖：

```powershell
bun install --ignore-scripts --frozen-lockfile
bun run typecheck
bun test tools/tests
bun run verify:assets
```

当前验收以 [原生验收合同](<docs/NATIVE-ACCEPTANCE.md>)为准。历史 UI 弹窗测试与覆盖安装器已加拒绝执行保护；其余脚本也须先审查，不得批量运行。构建与资源完整性通过，不等于所有真实 UI、游戏、DPI 或硬件环境都通过。最新进度见 [迁移记录](<docs/MIGRATION.md>)，工具用法见 [开发工具说明](<tools/README.md>)。

## 已知边界

这不是对所有硬件、驱动和游戏环境都作保证的监控器。部分游戏数据需要 PresentMon、ETW 或相应权限；独占全屏、多显示器混合 DPI、部分驱动级帧生成（如 NVIDIA Smooth Motion、AMD AFMF、Lossless Scaling）仍受具体设备或探测信号限制。当前安装包未签名。

## 许可

NanoStat 新增与重构的自有代码采用 **MIT + NO CLAUDE（MITNC-1.0，SPDX：`LicenseRef-MITNC-1.0`）**，见 [LICENSE](LICENSE)。该许可向所有非 Anthropic 主体授予 MIT 风格的使用、修改、分发与销售权利，但明确排除 **Anthropic, PBC** 及其关联方、代表其行事的人员、爬虫、训练/评估管线、产品和内部研究模型；它是 source-available（源代码可用）许可，不是 OSI 开源许可。

原项目（Copyright (c) 2026 Evan Lau）的 MIT 许可正文保留在 [Licenses/NanoStat-MIT.txt](Licenses/NanoStat-MIT.txt)，不替换原作者署名。当前 `v1.5.0` 的 r148 安装包与 portable 包、仓库 `main` 及后续构建均使用 MITNC-1.0；早期 r146 构建的 MIT 许可版本仅作为历史记录保留。随安装包和仓库提供的第三方组件、工具、字体与 Microsoft VC++ 运行库有各自许可要求，详见 [NOTICE](native-prototype/NOTICE.md)、[第三方许可清单](native-prototype/licenses/THIRD-PARTY-RUST.md)、[发行许可清关记录](docs/RELEASE-LICENSE-CLEARANCE.md) 和 `native-prototype/licenses/`。