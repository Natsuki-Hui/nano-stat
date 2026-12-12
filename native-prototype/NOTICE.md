# 原生迁移中的组件与许可记录

> 2026-12-12：当前尚未放行发行包。本页不是完整合规证明；历史清单不能为新二进制背书。

已补齐的直接许可正文与来源哈希见 [SOURCES.json](<licenses/SOURCES.json>)。桥源码对应关系、字体派生链和完整第三方声明尚未全部闭合；资源存在、哈希一致或编译成功都不能代替许可审计。

## 自有代码、界面与图标

- **原工程与复用源码**：保留 Copyright (c) 2026 Evan Lau 的 [MIT 正文](<licenses/NanoStat-MIT.txt>)；本项目维护者 Hui 不替换原作者署名。
- **Slint 1.19.1**：选择 **Royalty-free 2.0**，已保存与版本化官方文本逐字节一致的 [许可正文](<licenses/Slint-Royalty-free-2.0.md>)。保留 [About 页面](<ui/about.slint>)里的官方 AboutSlint 与顶层可达入口；实际入口可达性仍需当前候选 UI 验收。
- **图标**：原工程使用 Lucide；已按历史锁定的 lucide-react 0.563.0 恢复 ISC + Feather MIT 两段 [许可正文](<licenses/Lucide-LICENSE.txt>)。SVG 逐文件来源和改写关系仍须核验，正文存在不自动证明每个图标的来源。

## 字体：运行选择与构建输入分开记录

当前 UI 读取系统消息字体；正式 OSD 在 [字体构建代码](<src/osd.rs#L1561-L1576>)中以系统消息字体描述为基础，显式请求已安装的 `Microsoft YaHei` 粗体。它既不使用保留子集字体，也不承诺跟随所有系统字体更改或与旧 WebView 字形完全相同；实际绘制族仍须按候选诊断核对。

[字体文件](<ui/fonts/nanostat-sans-bold.ttf>)仍由 `include_bytes!` 引用，并用于保留的注册/字体契约测试，不能写成“已不参与构建”。即使最终 ZIP 没有独立字体文件，也不能据此推断 EXE 中没有字体字节。最终嵌入内容和派生链须按实际候选核验。

已从保全的 [原字体许可](<../fonts/src/LICENSE>)逐字节复制 [OFL 1.1 正文](<licenses/Noto-Sans-SC-OFL.txt>)，保留 Google Inc. 署名。当前 TTF 的 name 表另有 Adobe 2014–2020 版权、Noto 商标及 OFL 1.1 声明；仅复制 Google 署名的正文尚不能证明归属交付完整。原字体、子集、重命名脚本及实际产物之间的对应关系仍未闭合；不擅自删除字体、覆盖原署名或宣称来源认证，详见 [许可缺口](<../docs/NATIVE-LICENSE-GAPS.md#L69-L77>)。

## .NET / NativeAOT 桥

[保全 EXE](<../native/app/lhm-bridge.exe>)的来源尚未证明。恢复的 [Program.cs](<../native/app/lhm-bridge/Program.cs>)与当前消费协议有已知缺口，详见 [来源和诊断记录](<../native/app/lhm-bridge/SOURCE-PROVENANCE.md>)。

新诊断基线保留 net8.0 与 LHM 0.9.6，并新增 [依赖锁](<../native/app/lhm-bridge/packages.lock.json>)。locked restore 和隔离 NativeAOT publish 成功，但有 7 条 trimming/AOT 警告及部分方法 `will always throw` 的诊断；未运行桥，不代表硬件或协议兼容性通过。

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

[Rust 第三方清单](<licenses/THIRD-PARTY-RUST.md>)和 [生成脚本](<scripts/build-third-party-licenses.py>)保留作审计输入。旧文档的 327 个编译 crate、611 个锁项目及许可分布属于历史构建，未在本轮重新确认；不能写成当前发行结论，也不能仅凭许可证标识推断版权正文已全部随包保留。

须针对当前锁文件、目标平台、实际编译依赖及最终 payload 重新生成并审核完整声明，区分构建工具与分发组件。Slint 选用的许可分支不代表其他依赖也自动完成许可审计。

## PresentMon 与发布边界

固定使用 2.6.0；保留 [PresentMon 许可](<../native/app/tools/PresentMon-LICENSE.txt>)与 [第三方声明](<../native/app/tools/PresentMon-THIRD-PARTY.txt>)，不下载其他版本代替。

- 主程序清单为 `requireAdministrator`，启动可能触发 UAC；不再宣称普通权限运行或不触发 UAC。
- 不自动安装驱动、不覆盖日常安装、不公开发布；Bun/Node/WebView2 不作为产品运行依赖。
- 便携包须先满足 [同候选证据门禁](<../tools/evidence.ts>)，源码回归不是发布验收。
- 所有原始许可证条款优先于本说明；本说明不是法律意见。
