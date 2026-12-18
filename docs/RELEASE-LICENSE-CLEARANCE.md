# 发行许可清关记录（R137，2026-12-18）

本记录对应 NanoStat 1.5.0 x86_64-pc-windows-msvc、提交 `5480e6e` 的当前 release 构建。项目所有者已在本会话中明确委托助手完成全部剩余发行许可工作；以下决定按该委托登记，属于工程清关记录，**不是法律意见或独立律师意见**，也不豁免任何第三方许可条款。

机器可校验的记录位于 [RELEASE-CLEARANCE.json](<../native-prototype/licenses/RELEASE-CLEARANCE.json>)，`bun run verify:assets` 会校验它绑定的全部摘要；清关通过时输出 `release = "license-cleared"`。

## Rust 依赖

- 当前构建 307 个组件，最终库存为 [licenses/rust/SOURCES.json](<../native-prototype/licenses/rust/SOURCES.json)，SHA-256 `930CFA5A…57DC33`，阻塞为 **0**。
- 在原有 148 项机械过滤选择之上，补齐 **58 个 OR 分支选择**与 **15 个外部许可材料决定**。统一原则：优先 MIT；MIT 不可用或缺失时选 Apache-2.0；AND 义务完整保留。`(MIT OR Apache-2.0) AND Unicode-3.0` 选择 `MIT AND Unicode-3.0`；`CC0-1.0 OR Apache-2.0` 选择 `Apache-2.0`。
- 完整选择清单 [CHOICES-COMPLETE-20261218.json](<../native-prototype/licenses/review-inputs/CHOICES-COMPLETE-20261218.json>) 与 15 项外部材料决定 [OWNER-DECISIONS-20261218.json](<../native-prototype/licenses/review-inputs/OWNER-DECISIONS-20261218.json>) 原样保存在发布载荷的 `licenses/rust/evidence/` 中。
- 全部 663 份库存文件（组件原文、固定 commit 来源材料与证据）随安装包放在 `licenses/rust/`，根级 `licenses/THIRD-PARTY-RUST.md` 是指向该目录的完整渲染版。
- 收集器已支持 `--decisions` 严格输入：仅接受精确 package_id、声明分支与固定 commit 的 `role=license` 文件，且需要 `--supplement` 来源证据；所有既有 79 项合成测试通过。

## .NET 10.0.16 桥

- [29 条原库存待审记录](<../native-prototype/.runtime/net10-distribution-inputs-20261213-1953-f716c923/collection-01/inventory-final.json>)逐条登记在 [OWNER-REVIEW-DECISIONS.json](<../native-prototype/licenses/net10-dependencies/OWNER-REVIEW-DECISIONS.json>) 中，全部状态为 `accepted`，并逐条写明处置依据；原库存和 8 个包的来源审阅记录保持原字节。
- 补齐并随包携带 12 份上游许可/通知/专利原件、HidSharp Apache-2.0、hostpack 许可与第三方通知，以及新增的 PCI/USB 数据库许可通知：`licenses/net10-dependencies/Database-BSD-3-Clause-NOTICE.txt`。对 PCI ID 与 USB ID 两个双许可数据库选择 **BSD-3-Clause**。
- `Mono.Posix.NETStandard 1.0.0` 及两个 helper 采用固定 Mono 仓库 MIT 条款、PATENTS、Info-ZIP 与第三方通知随包保留；helper 来自官方签名 NuGet 归档且保持未修改。
- LHM 内嵌 PawnIO 模块保留未修改二进制，LGPL-2.1 全文与通知随 `LibreHardwareMonitor-NOTICES.txt` 提供，来源链接保留。
- 分发使用的是当前 .NET 10 桥源码树构建产物；历史 `native/app/lhm-bridge.exe` 不进入安装包载荷。

## 字体、图标与 Slint

- Lucide 0.563.0 逐文件对照见 [ICON-PROVENANCE.md](<ICON-PROVENANCE.md>)，30/30 匹配，许可正文随包。
- 字体基线与当前 EXE 字节扫描见 [FONT-BASELINE.md](<FONT-BASELINE.md>)，OFL 1.1 与归属说明随包。
- Slint 采用 Royalty-free 2.0，[About 页](<../native-prototype/ui/about.slint>)保留官方 `AboutSlint` 控件与顶层导航入口，许可正文随包。

## 边界

此记录关闭的是发行许可材料与选择缺口，不声称完成硬件传感器、ETW 或前台 GUI 实机验收；这些运行验收按项目原有流程单独记录。