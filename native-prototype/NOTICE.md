# 原生迁移中的组件与许可记录

> 2026-12-12：当前尚未放行发行包。本页不是完整合规证明；历史清单不能为新二进制背书。

已补齐的直接许可正文与来源哈希见 [SOURCES.json](<licenses/SOURCES.json>)。新桥源码和新字体已有独立可追溯基线，但保全旧桥不被冒称为新源产物，完整第三方声明与真实验收仍未闭合；资源存在、哈希一致或编译成功都不能代替许可审计。

## 自有代码、界面与图标

- **原工程与复用源码**：保留 Copyright (c) 2026 Evan Lau 的 [MIT 正文](<licenses/NanoStat-MIT.txt>)；本项目维护者 Hui 不替换原作者署名。
- **Slint 1.19.1**：选择 **Royalty-free 2.0**，已保存与版本化官方文本逐字节一致的 [许可正文](<licenses/Slint-Royalty-free-2.0.md>)。保留 [About 页面](<ui/about.slint>)里的官方 AboutSlint 与顶层可达入口；实际入口可达性仍需当前候选 UI 验收。
- **图标**：原工程使用 Lucide；已按历史锁定的 lucide-react 0.563.0 恢复 ISC + Feather MIT 两段 [许可正文](<licenses/Lucide-LICENSE.txt>)。SVG 逐文件来源和改写关系仍须核验，正文存在不自动证明每个图标的来源。

## 字体：运行选择与构建输入分开记录

当前 UI 读取系统消息字体；正式 OSD 在 [字体构建代码](<src/osd.rs#L1561-L1576>)中以系统消息字体描述为基础，显式请求已安装的 `Microsoft YaHei` 粗体。它既不使用保留子集字体，也不承诺跟随所有系统字体更改或与旧 WebView 字形完全相同；实际绘制族仍须按候选诊断核对。

[字体文件](<ui/fonts/nanostat-sans-bold.ttf>)仍由 `include_bytes!` 引用，并用于保留的注册/字体契约测试，不能写成“已不参与构建”。即使最终 ZIP 没有独立字体文件，也不能据此推断 EXE 中没有字体字节。最终嵌入内容和派生链须按实际候选核验。

**当前字体是新的可复现派生基线**，不是旧 TTF 的等价复原。固定来源 Noto CJK `Sans2.004` / commit `523d033d6cb47f4a80c58a35753646f5c3608a78`，归属为 `© 2014-2021 Adobe`、Reserved Font Name `Source` 及 Source 商标；新派生主族名为 `NanoStat Sans Native`。交付必须同时带 [原样 OFL 1.1 正文](<licenses/OFL-1.1.txt>)与 [完整归属及修改说明](<licenses/FONT-ATTRIBUTION.txt>)。固定工具、911 字符/1327 字形、两次逐字节复现、完整 name 归属保持与内存 GDI 测试见 [新字体基线](<../docs/FONT-BASELINE.md>)。不宣称覆盖全部 Unicode或已完成视觉验收。

旧 TTF 的 Adobe 2014–2020 / Noto 商标记录留在 [历史 name 表](<ui/fonts/legacy-name-table.json>)；[原 Google 署名 OFL](<licenses/Noto-Sans-SC-OFL.txt>)也原样保留。它们是历史材料，不冒充新源的全部归属。

## .NET / NativeAOT 桥

[保全 EXE](<../native/app/lhm-bridge.exe>)的来源仍未证明，保持原字节且未被新产物替换。[当前源码](<../native/app/lhm-bridge/Program.cs>)已建立独立新桥候选：v1 协议、保守 iGPU 功率、15 秒重试、EOF 协作取消和单一 Close 所有权；不声称复现旧 EXE。历史与新源分界见 [来源记录](<../native/app/lhm-bridge/SOURCE-PROVENANCE.md>)。

新桥保留 net8.0 / LHM 0.9.6 与 [依赖锁](<../native/app/lhm-bridge/packages.lock.json>)，38 项无硬件纯测通过，locked restore 和独立 NativeAOT publish 成功。展开后仍有 **28 个 trimming/AOT 诊断及 9 个 `will always throw` 点**，含 NVIDIA/WMI/反射兼容风险，未抑制或冒称无害；未运行产品，不代表硬件、完整协议链或 AOT 运行通过。细节及最终新 EXE 哈希见 [新桥验证](<../native/app/lhm-bridge/BASELINE-VALIDATION.md>)。

| 组件 | 本次诊断解析版本 | 已核验的许可线索 |
| --- | --- | --- |
| LibreHardwareMonitorLib | 0.9.6 | MPL-2.0，精确源码 commit 见来源记录 |
| DiskInfoToolkit | 1.1.2 | MPL-2.0，精确源码 commit 见来源记录 |
| RAMSPDToolkit-NDD | 1.4.2 | MPL-2.0，精确源码 commit 见来源记录 |
| BlackSharp.Core | 1.0.7 | MPL-2.0，精确源码 commit 见来源记录 |
| HidSharp | 2.6.4 | 包内 Apache-2.0 正文已读取 |
| Mono.Posix.NETStandard | 1.0.0 | 托管包及两个 helper DLL 的完整声明待核验 |
| Microsoft.DotNet.ILCompiler / ILLink | 8.0.34 | 当前 SDK 首次捕获的诊断基线；不是历史 8.0.33 的复现 |

已保留 [MPL-2.0](<licenses/MPL-2.0.txt>)、[Apache-2.0](<licenses/Apache-2.0.txt>)。对应源、内嵌 PawnIO/其他组件、Microsoft runtime 第三方声明及 helper DLL 仍需完整检查。诊断 publish 实际产生两个 MonoPosix helper DLL，不能凭注释假定单文件，也不能为省许可而擅自省略依赖。

## Rust 依赖

[旧 Rust 清单](<licenses/THIRD-PARTY-RUST.md>)已明确标为历史，不再用于放行。[新收集器](<scripts/build-third-party-licenses.py>)按当次 Cargo JSON 的完整 package ID 对齐 metadata/锁与 EXE，逐字节收集 exact crate 原文；不扫描旧 fingerprint、不空集退回全锁、不把 OR 首项自动当选择。

[当前真实库存及缺口](<../docs/RUST-LICENSE-BASELINE.md>)记录 322 个构建组件上界；修正 UNLICENSE 文件名识别后为 579 份原文副本。接入六个组件的固定上游审阅材料后，另有 25 份按包归档的外部副本（17 份去重原文）；原生正文与许可选择未改变。当前 88 条阻塞涉及 73 个组件：9 项缺正文、6 项外部正文待审、6 项外部适用/归属待审、67 项 OR 未决；157 个机械预选也不等于人工法律认证。完整分发闭包、归属、MPL 对应源码可获取性和 AboutSlint 条件仍需审阅；当前状态明确 blocked，不把构建上界冒充实际链接全集。

## PresentMon 与发布边界

固定使用 2.6.0；保留 [PresentMon 许可](<../native/app/tools/PresentMon-LICENSE.txt>)与 [第三方声明](<../native/app/tools/PresentMon-THIRD-PARTY.txt>)，不下载其他版本代替。

- 主程序清单为 `requireAdministrator`，启动可能触发 UAC；不再宣称普通权限运行或不触发 UAC。
- 不自动安装驱动、不覆盖日常安装、不公开发布；Bun/Node/WebView2 不作为产品运行依赖。
- 便携包须先满足 [同候选证据门禁](<../tools/evidence.ts>)，源码回归不是发布验收。
- 所有原始许可证条款优先于本说明；本说明不是法律意见。
