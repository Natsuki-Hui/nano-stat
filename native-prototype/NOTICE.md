# 组件与本地验证分发说明

本制品随包提供完整许可正文，见 `licenses/`。下表是组件与义务的对照；清单由 `scripts/build-third-party-licenses.py` 从 `Cargo.lock`、本地 registry 与实际编译指纹生成，不手工维护。

## 自有代码与界面

- **NanoStat 原工程、硬件复用及桥接源码**：MIT，Copyright (c) 2026 Evan Lau。正文 `licenses/NanoStat-MIT.txt`。
- **Slint 1.19.1**：本制品在 Slint 的三选一许可中选择 **Royalty-free 2.0**，正文 `licenses/Slint-Royalty-free-2.0.md`（与官方文本逐字节一致）。按该许可的归属要求，程序通过 **F1** 或 **托盘「界面引擎」** 打开含官方 `AboutSlint` 的窗口，展示 Slint 版本与官网链接。
- **图标**：源于原工程 Lucide，ISC + Feather MIT 两段正文见 `licenses/Lucide-LICENSE.txt`。图标以 SVG 路径内嵌，不随包分发字体图标。

## 字体：不随包分发

界面与 OSD 都读取**操作系统当前的消息字体**（`SystemParametersInfoW(SPI_GETNONCLIENTMETRICS)` 的 `lfMessageFont`），族名不硬编码，仅在查询失败时退回 `Segoe UI`。系统字体的许可由随 Windows 分发的字体本身覆盖。

包内 `.ttf/.otf/.ttc/.woff` 数量为 **0**。`ui/fonts/nanostat-sans-bold.ttf` 与 `scripts/build-osd-font.py` 是早期版本的历史产物，已不参与构建，保留仅供对照。`licenses/Noto-Sans-SC-OFL.txt` 说明原 WebView 版所用字体的来源与 OFL 1.1 条款。

## 随包的 .NET / NativeAOT 组件

桥接程序以 NativeAOT 静态链接为单个 `lhm-bridge.exe`，其许可义务随之进入二进制。

| 组件 | 版本 | 许可 | 对应源码 |
|---|---|---|---|
| LibreHardwareMonitorLib | 0.9.6 | MPL-2.0 | [v0.9.6](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/tree/3d331e3370efb858411f19511373eff65a218701) |
| DiskInfoToolkit | 1.1.2 | MPL-2.0 | [25319ea](https://github.com/Blacktempel/DiskInfoToolkit/tree/25319ea) |
| RAMSPDToolkit-NDD | 1.4.2 | MPL-2.0 | [3b47b96](https://github.com/Blacktempel/RAMSPDToolkit/tree/3b47b96) |
| BlackSharp.Core | 1.0.7 | MPL-2.0 | [c70b735](https://github.com/Blacktempel/BlackSharp/tree/c70b735) |
| HidSharp | 2.6.4 | Apache-2.0 | [HidSharp](https://github.com/IntergatedCircuits/HidSharp) |
| Microsoft.DotNet.ILCompiler | 8.0.33 | MIT（.NET Library License） | [dotnet/runtime](https://github.com/dotnet/runtime) |

MPL-2.0 正文见 `licenses/MPL-2.0.txt`，Apache-2.0 正文见 `licenses/Apache-2.0.txt`。

**MPL-2.0 说明**：上述 MPL 组件以二进制形式随包分发，本制品未修改其源码。按 MPL-2.0 §3.2，上表给出各组件的对应源码位置；如需其他形式获取，可按上表仓库地址自行取得。

`lhm-bridge.exe` 由原工程既有的 NativeAOT 配置生成（`PublishAot=true`），未修改 LibreHardwareMonitorLib 等库的源码。

## Rust 依赖

`licenses/THIRD-PARTY-RUST.md` 列出本机 win-x64 **实际编译的 327 个 crate** 及其声明许可。`Cargo.lock` 共 611 项，其余为非 Windows 平台依赖（如 Linux 托盘后端），不进入本二进制。

分布：MIT 227、Apache-2.0 40、Unicode-3.0 25、Slint Royalty-free 10、BSD-3-Clause 8、Zlib 5、Unlicense 3、BSL-1.0 2、BSD-2/0BSD/CC0/ISC/MPL-2.0 各 1。**无 GPL/LGPL 需履行源码义务**：Slint 的 13 个 crate 为三选一，本制品选择 Royalty-free 分支。

MIT/BSD/ISC/Zlib/Unicode-3.0 类要求版权与许可声明随副本分发，对应组件与版本见该文件。

## 外部工具

- **PresentMon 固定 2.6.0**：随包保留工具的 `PresentMon-LICENSE.txt` 与 `PresentMon-THIRD-PARTY.txt`；不下载其他版本代替。

## 边界

便携包是独立本地测试制品：不安装驱动、不触发 UAC、不覆盖原安装、不自动下载 WebView 版本、不公开发布、不收费。所有原始许可证条款优先于本说明。

本说明不是法律意见。公开发布前仍建议就以下事项做专项确认：Slint Royalty-free 2.0 对托盘菜单入口是否满足其归属条款的措辞要求；NativeAOT 产物是否需额外随附 `ThirdPartyNotices.txt`；构建期依赖是否计入署名范围。
