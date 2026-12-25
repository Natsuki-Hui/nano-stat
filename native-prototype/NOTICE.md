# 原生迁移中的组件与许可记录

> 2026-12-26：发行许可材料已按当前 1.5.23 r171 构建复核（MITNC-1.0 自有代码许可；OSD 支持在设置中选择显示范围，只有检测到游戏窗口才紧贴游戏程序窗口顶部，普通软件、应用与桌面不再锚定任何软件窗口，紧贴屏幕顶部居中（无顶边距），带标准标题栏与可调整边框的桌面软件窗口不参与游戏识别，不会被误判成游戏并贴到软件窗口顶边，托盘溢出等系统壳层浮窗打开时位置不变；1.5.14 进一步消除了隐藏 OSD 与网络采样的无效分配、清理了生产 Clippy 警告并增加回归测试；1.5.15 修正实时 FPS 在长时间暂停/加载恢复后被旧帧稀释成个位数的问题；1.5.16 在 PresentMon 连续 3 次 15 秒无输出后停止无限重启并回退到 PID Present，健康运行后重置计数，同时清理全部测试代码 Clippy 警告；1.5.17 清理未使用诊断代码、未引用 UI 组件与 7 个零引用 Lucide SVG，保留 23 个图标的既有上游来源核验；1.5.18 完成依赖梳理与分层解耦，模块边界变化不引入新第三方依赖；1.5.19 将 Mister Download Manager 等下载管理器加入非游戏进程名单，修复其 D3D12 渲染界面被误判为窗口化游戏并贴到窗口顶部的问题；1.5.20 r168 将游戏识别改为白名单模式，仅登记的游戏进程、游戏引擎窗口类与已知游戏库目录才允许进入游戏渲染探针并贴靠游戏窗口，移除原先的非游戏进程/窗口类黑名单，未知 D3D/Vulkan/wgpu 软件一律固定屏幕顶部居中且不显示游戏字段；1.5.21 r169 将游戏识别进一步收紧为 exe 级严格白名单（内置名单 + 用户确认启用，编辑器永久排除，未知程序只提示不贴靠），设置页新增游戏白名单管理与游戏库未启用候选发现（Steam/Epic/GOG/Xbox/WeGame/HoYoPlay，需手动启用），普通软件/桌面 OSD 始终固定屏幕顶部居中且不显示游戏字段，许可清关结论不变；1.5.22 r170 修复游戏库“重新扫描”在独立安装游戏目录下返回 0 的问题（固定盘根目录已知安装布局扫描、游戏库发现区分内置已生效与待启用候选、补充 ForzaHorizon6 与 GTA6 实际 exe 内置名），不引入新第三方依赖，普通软件/桌面 OSD 行为与许可清关结论不变；1.5.23 r171 为“重新扫描”增加即时扫描状态与旋转动效（按钮显示“扫描中…”，状态行与空列表提示显示正在扫描，完成后显示发现数量），不改变白名单判定、OSD 定位与许可清关结论），记录见 [RELEASE-CLEARANCE.json](<licenses/RELEASE-CLEARANCE.json>) 与 [清关说明](<../docs/RELEASE-LICENSE-CLEARANCE.md>)。本页不是法律意见；所有第三方许可正文与通知条款继续优先适用。

已补齐的直接许可正文与来源哈希见 [licenses/SOURCES.json](<licenses/SOURCES.json>) 与 [Rust SOURCES.json](<licenses/rust/SOURCES.json>)。新桥源码、新字体、Rust 依赖、.NET 10 桥材料、Microsoft VC++ 运行库与图标来源均有可追溯基线和随包正文；运行验收与法律意见不由这些文件代替。

## 自有代码、界面与图标

- **原工程与复用源码（MIT）**：保留 Copyright (c) 2026 Evan Lau 的 [MIT 正文](<licenses/NanoStat-MIT.txt>)；本项目维护者 Hui 不替换原作者署名。
- **本项目新增与重构代码（MITNC-1.0）**：Copyright (c) 2026 Hui，采用 [MIT + NO CLAUDE（MITNC-1.0）](<licenses/NanoStat-MITNC-1.0.txt>)。该许可向所有非 Anthropic 主体授予 MIT 风格权利，但排除 Anthropic, PBC 及其关联方、代理、爬虫、训练/评估管线、产品和内部研究模型；属于 source-available 许可，不是 OSI 开源许可。不得将本项目代码提供给被排除方。
- **Slint 1.19.1**：选择 **Royalty-free 2.0**，已保存与版本化官方文本逐字节一致的 [许可正文](<licenses/Slint-Royalty-free-2.0.md>)。保留 [About 页面](<ui/about.slint>)里的官方 AboutSlint 与顶层可达入口，当前候选源码保持一致。
- **图标**：原工程使用 Lucide；已按历史锁定的 lucide-react 0.563.0 恢复 ISC + Feather MIT 两段 [许可正文](<licenses/Lucide-LICENSE.txt>)。2026-12-18 已用同版本 npm 原始 tarball 逐节点比对，30/30 个 SVG 的子元素、顺序和几何属性一致，仅改根节点展示属性；逐文件映射、哈希与比对边界见 [图标来源核验](<../docs/ICON-PROVENANCE.md>)。

## 字体：运行选择与构建输入分开记录

当前 UI 读取系统消息字体；正式 OSD 在 [字体构建代码](<src/osd.rs#L1561-L1576>)中以系统消息字体描述为基础，显式请求已安装的 `Microsoft YaHei` 粗体。它既不使用保留子集字体，也不承诺跟随所有系统字体更改或与旧 WebView 字形完全相同；实际绘制族仍须按候选诊断核对。

[字体文件](<ui/fonts/nanostat-sans-bold.ttf>)仍由 `include_bytes!` 引用，并用于保留的注册/字体契约测试，不能写成“已不参与构建”。2026-12-18 对 R136 候选主程序（SHA-256 `E1844FEB…6518`）和 R137 release 主程序（`AEAB7D28…965C`）、2026-12-20 对 R146 release 主程序（`C358B0F5…FE7BA8`）做只读精确字节扫描，均未找到完整 TTF 或首/尾 4 KiB 连续片段；详见 [字体基线第 8 节](<../docs/FONT-BASELINE.md#8-候选二进制的字体字节扫描2026-12-18>)。这证明的是这些二进制当前未保留该常量，不改变测试引用，也不为未来改代码后的构建背书。

**当前字体是新的可复现派生基线**，不是旧 TTF 的等价复原。固定来源 Noto CJK `Sans2.004` / commit `523d033d6cb47f4a80c58a35753646f5c3608a78`，归属为 `© 2014-2021 Adobe`、Reserved Font Name `Source` 及 Source 商标；新派生主族名为 `NanoStat Sans Native`。交付必须同时带 [原样 OFL 1.1 正文](<licenses/OFL-1.1.txt>)与 [完整归属及修改说明](<licenses/FONT-ATTRIBUTION.txt>)。固定工具、911 字符/1327 字形、两次逐字节复现、完整 name 归属保持与内存 GDI 测试见 [新字体基线](<../docs/FONT-BASELINE.md>)。不宣称覆盖全部 Unicode或已完成视觉验收。

旧 TTF 的 Adobe 2014–2020 / Noto 商标记录留在 [历史 name 表](<ui/fonts/legacy-name-table.json>)；[原 Google 署名 OFL](<licenses/Noto-Sans-SC-OFL.txt>)也原样保留。它们是历史材料，不冒充新源的全部归属。

## .NET 桥（当前分发使用 .NET 10 隔离桥）

[保全 EXE](<../native/app/lhm-bridge.exe>)的来源仍未证明，保持原字节且未被新产物替换；它仅作为历史存档保留在仓库中，不进入安装载荷。[当前源码](<../native/app/lhm-bridge/Program.cs>)已建立独立新桥候选：v1 协议、保守 iGPU 功率、15 秒重试、EOF 协作取消和单一 Close 所有权；不声称复现旧 EXE。历史与新源分界见 [来源记录](<../native/app/lhm-bridge/SOURCE-PROVENANCE.md>)。

**实际分发的桥是 .NET 10.0.16 自包含 JIT 闭包（203 个文件，含 PDB）**，通过隔离 CLI 覆盖 `TargetFramework=net10.0` 构建；产品项目本身仍保留 net8.0/AOT 配置。文件级来源、精确包版本、嵌入的 PawnIO 模块和 PCI/USB 数据库均在 [.NET 10 分发来源与许可记录](<../docs/BRIDGE-NET10-DISTRIBUTION.md>) 与 [.NET 10 桥候选](<../docs/BRIDGE-NET10-CANDIDATE.md>) 留档。原 29 条待审记录已逐条登记接受与处置依据，见 [OWNER-REVIEW-DECISIONS.json](<licenses/net10-dependencies/OWNER-REVIEW-DECISIONS.json>) 和 [发行许可清关记录](<../docs/RELEASE-LICENSE-CLEARANCE.md>)；8 个包的许可正文由固定上游原件补齐并随包携带。诊断用的 net8.0 NativeAOT 历史结果另见 [新桥验证](<../native/app/lhm-bridge/BASELINE-VALIDATION.md>)，不冒称当前分发方式。

| 组件 | 当前诊断解析版本 | 已核验的许可线索 |
| --- | --- | --- |
| LibreHardwareMonitorLib | 0.9.6 | MPL-2.0，精确源码 commit 与嵌入模块见 [来源审阅](<licenses/net10-dependencies/REVIEW.json>) |
| DiskInfoToolkit | 1.1.2 | MPL-2.0；CrystalDiskInfo 通知保留；内嵌 PCI/USB 数据库按 [BSD-3-Clause 通知](<licenses/net10-dependencies/Database-BSD-3-Clause-NOTICE.txt>) 选择 |
| RAMSPDToolkit-NDD | 1.4.2 | MPL-2.0，精确源码 commit 见来源审阅 |
| BlackSharp.Core | 1.0.7 | MPL-2.0，精确源码 commit 见来源审阅 |
| HidSharp | 2.6.4 | 包内 Apache-2.0 正文已保留（`licenses/bridge-materials/...`） |
| Mono.Posix.NETStandard | 1.0.0 | 采用固定 Mono 仓库 MIT 条款，PATENTS、Info-ZIP 与第三方通知随包保留；映射见 [Mono 专项记录](<licenses/net10-dependencies/MONO-REVIEW.json>) |
| Microsoft.NETCore.App / Host | 10.0.16 | 运行时/宿主模板的 MIT 正文与第三方通知已保留在 `licenses/net10-hostpack/` 和 `licenses/net10-dependencies/originals/` |

已保留 [MPL-2.0](<licenses/MPL-2.0.txt>)、[Apache-2.0](<licenses/Apache-2.0.txt>)，以及 `licenses/net10-dependencies/originals/` 下全部 12 份上游许可/通知/专利原件。R146 安装载荷随包携带全部通知，包括 HidSharp、hostpack、12 份上游原件、数据库 BSD-3-Clause 通知与 29 条审阅决定；[证据门禁](<../tools/evidence.ts>)与 [NET 10 桥校验](<../tools/lib/net10-bridge.ts>)强制校验这些文件的哈希。

## Rust 依赖

[当前 Rust 清单](<licenses/THIRD-PARTY-RUST.md>)对应 1.5.0 r146 的软件渲染依赖图（源码基线 `7c905fa`）。[收集器](<scripts/build-third-party-licenses.py>)按当次 Cargo JSON 的完整 package ID 对齐 metadata/锁与 EXE，逐字节收集 exact crate 原文；不扫描旧 fingerprint、不空集退回全锁、不把 OR 首项自动当选择。

[真实库存与决定](<../docs/RUST-LICENSE-BASELINE.md>) 第 17 节记录当前构建 **299 个组件上界**、最终 **0 条阻塞**，以及当前外部固定提交材料。2026-12-20 刷新时，随 Femtovg/GL 退出移除了 2 项旧 OR 选择与 2 项外部决定（`gl_generator`、`khronos_api`），并为软件渲染新增的 `softbuffer 0.4.8` 选择 MIT；当前共有 **205 项 OR 选择**与 **13 项外部材料决定**。完整文本、选择、决定和来源证据已随包放在 `licenses/rust/`，根级 [THIRD-PARTY-RUST.md](<licenses/THIRD-PARTY-RUST.md>) 为带路径前缀的完整渲染版。统一选择原则为 MIT 优先、MIT 不可用时 Apache-2.0，AND 义务完整保留；调用记录见 [候选构建与最终库存](<../docs/RELEASE-LICENSE-CLEARANCE.md>)。

## Microsoft VC++ 运行库

安装包附带一份未修改的 `vcruntime140.dll`（版本 `14.52.37029.0`，x64）；它属于 Microsoft Visual C++ Redistributable，按 Microsoft 的 Visual C++ Redistributable 许可条款分发，不属于 NanoStat 自有代码的 MITNC-1.0 许可范围。随包通知见 [MSVC-RUNTIME-NOTICE.txt](<licenses/MSVC-RUNTIME-NOTICE.txt>)，记录见 [RELEASE-CLEARANCE.json](<licenses/RELEASE-CLEARANCE.json>) 的 `msvc_runtime` 字段。

## PresentMon 与发布边界

固定使用 2.6.0；保留 [PresentMon 许可](<../native/app/tools/PresentMon-LICENSE.txt>)与 [第三方声明](<../native/app/tools/PresentMon-THIRD-PARTY.txt>)，不下载其他版本代替。

- 主程序清单为 `requireAdministrator`，启动可能触发 UAC；不宣称普通权限运行或不触发 UAC。
- 安装程序不自动安装驱动；它会先卸载旧原生版并保留 `%LOCALAPPDATA%\NanoStatNativePrototype` 中的用户设置，再安装到 `%LOCALAPPDATA%\NanoStatNative`。PawnIO 需要用户自行安装，安装器仅在结束时提示。
- 正式安装包通过 GitHub Releases 发布；Bun/Node/WebView2 不作为产品运行依赖。
- 当前安装包与主程序未签名，Windows SmartScreen 可能提示未知发布者。
- 所有原始许可证条款优先于本说明；本说明不是法律意见。