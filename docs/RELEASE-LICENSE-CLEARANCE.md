# 发行许可清关记录（R171，2026-12-26）

本记录对应 **NanoStat 1.5.23 r171**、`x86_64-pc-windows-msvc`，源码基线提交 `7724c0d`（沿用 1.5.0 的 MITNC-1.0 许可与依赖清关），以及本次 release 可执行文件（16,861,696 字节，SHA-256 `F0EB5015FB7CA5815BDCEA75B597062C11F7A05717CD3C3173A11B91D139FAB6`）。R170（1.5.22）、R169（1.5.21）、R168（1.5.20）、R167（1.5.19）、R166（1.5.18）、R165（1.5.17）、R164（1.5.16）、R163（1.5.15）、R162（1.5.14）、R161（1.5.13）、R160（1.5.12）、R159（1.5.11）、R158（1.5.10）、R157（1.5.9）、R156（1.5.8）、R155（1.5.7）、R154（1.5.6）、R153（1.5.5）、R152（1.5.4）、R151（1.5.3）、R150（1.5.2）、R149（1.5.1）、R148（1.5.0）与 R146 的历史记录和哈希保留在仓库及下方说明中用于审计追溯；当前发行包为 r171。

项目所有者已在本会话中委托助手完成全部剩余发行许可工作，并于 2026-12-20 批准按建议完成发行收尾；以下决定按该委托登记，属于工程清关记录，**不是法律意见或独立律师意见**，也不豁免任何第三方许可条款。

机器可校验的记录位于 [RELEASE-CLEARANCE.json](<../native-prototype/licenses/RELEASE-CLEARANCE.json>)，`bun run verify:assets` 会校验它绑定的全部摘要；清关通过时输出 `release = "license-cleared"`。

## Rust 依赖（2026-12-20 刷新）

- 当前 release 构建的第三方组件上界为 **299** 个（R137 为 307 个）。切换 Slint 软件渲染后，依赖图移除了 `femtovg`、`glow`、`glutin`、`glutin-winit`、`glutin_egl_sys`、`glutin_wgl_sys`、`xml-rs`、`gl_generator`、`khronos_api` 和 `i-slint-renderer-femtovg`，新增 `i-slint-renderer-software 1.19.1`（按既有的 Slint Royalty-free 2.0 决定处理）和 `softbuffer 0.4.8`（新增 MIT 选择）。
- 新库存为 [licenses/rust/SOURCES.json](<../native-prototype/licenses/rust/SOURCES.json>)，1,409,520 字节，SHA-256 `343BFCC7B633047F1E2F79E66FB6201A8A7ECBEEC7F0355A36F2240BEB50B4BC`，阻塞为 **0**。1.5.23 r171 未改动依赖或 Cargo 特性，第三方组件集合与 299 项清单一致；`Cargo.lock` 仅包版本号由 1.5.22 升为 1.5.23（当前 SHA-256 `FD9B1590E92F51C8559A0B03241D44CB6046A1D3BCB3DF65157E3A5D091F8248`），本轮不刷新第三方许可库存，`--check` 沿用 299 components / 0 blockers 结论。
- 统一原则不变：优先 MIT；MIT 不可用或缺失时选 Apache-2.0；AND 义务完整保留；保留全部上游通知与固定提交来源链接。
- 本次过滤后的选择与决定输入保存在 [native-prototype/licenses/review-inputs](<../native-prototype/licenses/review-inputs>)：
  - [CHOICES-COMPLETE-20261220.json](<../native-prototype/licenses/review-inputs/CHOICES-COMPLETE-20261220.json>)：205 项 OR 选择（从 206 项中移除 2 项失效选择，并新增 `softbuffer` 的 MIT 选择）；
  - [OWNER-DECISIONS-20261220.json](<../native-prototype/licenses/review-inputs/OWNER-DECISIONS-20261220.json>)：13 项外部材料决定（移除 `gl_generator`、`khronos_api`）；
  - [RUST-REVIEW-NVML-RSPOLIB-20261220.json](<../native-prototype/licenses/review-inputs/RUST-REVIEW-NVML-RSPOLIB-20261220.json>)：对应的 13 包固定提交外部材料清单。
- 随包 `licenses/rust/` 包含 641 个文件（组件原文、固定 commit 来源材料、证据与清单），根级 `licenses/THIRD-PARTY-RUST.md` 是指向该目录的完整渲染版。收集器 `--check` 返回 299 components / 0 blockers / exit 0。

## .NET 10.0.16 桥

- [29 条原库存待审记录](<../native-prototype/.runtime/net10-distribution-inputs-20261213-1953-f716c923/collection-01/inventory-final.json>)逐条登记在 [OWNER-REVIEW-DECISIONS.json](<../native-prototype/licenses/net10-dependencies/OWNER-REVIEW-DECISIONS.json>) 中，全部状态为 `accepted`，并逐条写明处置依据；原库存和 8 个包的来源审阅记录保持原字节。
- 补齐并随包携带 12 份上游许可/通知/专利原件、HidSharp Apache-2.0、hostpack 许可与第三方通知，以及新增的 PCI/USB 数据库许可通知：`licenses/net10-dependencies/Database-BSD-3-Clause-NOTICE.txt`。对 PCI ID 与 USB ID 两个双许可数据库选择 **BSD-3-Clause**。
- `Mono.Posix.NETStandard 1.0.0` 及两个 helper 采用固定 Mono 仓库 MIT 条款、PATENTS、Info-ZIP 与第三方通知随包保留；helper 来自官方签名 NuGet 归档且保持未修改。
- LHM 内嵌 PawnIO 模块保留未修改二进制，LGPL-2.1 全文与通知随 `LibreHardwareMonitor-NOTICES.txt` 提供，来源链接保留。
- 分发使用的是当前 .NET 10 桥源码树构建产物；历史 `native/app/lhm-bridge.exe` 不进入安装包载荷。

## Microsoft VC++ 运行库

安装包附带一份未修改的 `vcruntime140.dll`（x64，版本 `14.52.37029.0`，176,488 字节，SHA-256 `EB1EE979BF02324712346E5BDBFC59C785388BC50D18CC2688AAE4B0734915A0`），来源于构建机上已安装的 Microsoft Visual C++ 2022 Redistributable (x64)。该文件按 Microsoft Visual C++ Redistributable 许可条款分发，不属于 NanoStat 自有代码的 MITNC-1.0 范围；随包通知为 [licenses/MSVC-RUNTIME-NOTICE.txt](<../native-prototype/licenses/MSVC-RUNTIME-NOTICE.txt>)，并在机器记录中登记于 `msvc_runtime` 字段。

## 字体、图标与 Slint

- Lucide 0.563.0 逐文件对照见 [ICON-PROVENANCE.md](<ICON-PROVENANCE.md>)，30/30 匹配，许可正文随包。
- 字体基线与 EXE 字节扫描见 [FONT-BASELINE.md](<FONT-BASELINE.md>)；R146 release EXE 中同样未找到完整 TTF 或首/尾 4 KiB 连续片段。OFL 1.1 与归属说明随包。
- Slint 采用 Royalty-free 2.0，[About 页](<../native-prototype/ui/about.slint>)保留官方 `AboutSlint` 控件与顶层导航入口，许可正文随包；当前软件渲染所需 Slint 组件沿用同一许可决定。

## 边界与发布状态

- 此记录关闭的是发行许可材料与选择缺口，不声称完成所有硬件传感器、ETW 或前台 GUI 实机验收；这些运行验收按项目原有流程单独记录。
- 当前主程序与 Inno Setup 安装包均**未进行代码签名**；Windows SmartScreen 可能提示未知发布者。这不影响许可清关，但属于已知发布边界，应在下载页说明。
- 历史 R137 记录及 2026-12-18 的原始选择/决定文件保留在仓库中用于审计追溯；当前放行以本记录和 `RELEASE-CLEARANCE.json` 为准。
- **后续许可变更**：2026-12-20 项目所有者要求将 NanoStat 新增与重构的自有代码切换为 MIT + NO CLAUDE（MITNC-1.0）；2026-12-21 又要求修复 winget 无人值守安装并重建 v1.5.0 安装包为 r148；2026-12-22 发布 1.5.1 r149（默认 OSD 设置、性能优化与 README 更新）、1.5.2 r150（桌面软件/应用窗口不再触发 OSD 贴靠）、1.5.3 r151（排除 GPUI/Argus 等桌面窗口类并隐藏普通软件前台 OSD）、1.5.4 r152（桌面与游戏显示 OSD 硬件监控，普通软件与应用前台完全隐藏）、1.5.5 r153（外观与位置新增显示范围按钮：仅游戏 / 游戏+桌面 / 全部窗口；普通软件、应用与桌面内的 OSD 按 16px 逻辑边距悬浮不贴边）及 1.5.6 r154（修正非游戏最大化窗口与 Tauri 等桌面窗口被误判为游戏导致 OSD 仍贴边的问题；只有真正覆盖整屏的全屏游戏才贴靠顶部）及 1.5.7 r155（非游戏程序含 NanoStat 自身窗口显示 OSD 时锚定当前前台窗口客户区顶部居中并留 16px 边距，不再悬浮在窗口外的屏幕顶端；桌面无窗口时仍按屏幕顶部居中留 16px 边距）及 1.5.8 r156（托盘溢出、开始菜单、任务视图等系统壳层浮窗不再作为 OSD 锚点，避免 OSD 被缩进托盘弹窗）及 1.5.9 r157（壳层浮窗前台时 OSD 继续锚定其后方可见的应用窗口并保持窗口内顶部居中留 16px）及 1.5.10 r158（只有游戏紧贴游戏程序窗口，普通软件与桌面不再锚定窗口）及 1.5.11 r159（最终口径：只有检测到游戏窗口才贴边；普通软件、应用与桌面不再锚定窗口，固定在屏幕顶部居中并保留 16px 内缩边距不贴边）及 1.5.12 r160（按所有者最终澄清恢复为：只有检测到游戏窗口时才紧贴游戏程序窗口客户区顶部；普通软件、应用与桌面一律不锚定任何软件窗口，直接紧贴屏幕顶部居中且无顶边距）、1.5.13 r161（修复 Arke 等保留标准标题栏与可调整边框的 DirectComposition 桌面应用被 D3D 渲染活动/窗口覆盖误判为游戏并贴到软件窗口顶边的问题；标准桌面框架窗口不再参与游戏识别，同时移除未使用的 fullscreen_game 字段）及 1.5.14 r162（隐藏或关闭 OSD 时跳过帧文本格式化，网络采样移除每 tick 的 HashMap 与临时小写字符串分配并复用接口缓冲，关于页且 OSD 关闭时暂停采集，清理生产 Clippy 警告并补充 4 个回归测试）及 1.5.15 r163（实时 FPS 只使用最近 2 秒新鲜窗口内的呈现事件，消除暂停/加载恢复后旧帧把帧率稀释成个位数的问题并补充回归测试；依赖与第三方许可清关结论不变）及 1.5.16 r164（PresentMon 连续 3 次 15 秒无输出后停止无限重启并回退到 PID Present，切换目标时重置计数，健康运行 30 秒后重置退避并恢复可重试状态；修复健康运行重置后退避计数仍被误增的回归测试发现的问题；清理全部测试代码 Clippy 警告）及 1.5.17 r165（清理无效代码与文件：删除未使用的 FPS 诊断 API 与 state、仅诊断用途的安装目录候选分类和 FG 信号包装、3 个未引用 Slint 组件、7 个零引用 Lucide 图标、以及已禁用旧脚本中不可达的历史流程；保留的 23 个图标上游来源核验不变；内嵌测试字体仅在 cfg(test) 下编译，正式 EXE 减少 8,192 字节）及 1.5.18 r166（梳理依赖并分层解耦：拆出 osd_model、window_probe、osd_policy、editor、sampler、trace、window_layout，展示/设置/UI 桥接层不再依赖 Win32 osd 渲染器，采样线程通过 SamplerUi 端口与 Slint 解耦，新增架构守卫；不引入新第三方依赖，许可清关结论不变）及 1.5.19 r167（修复 Mister Download Manager 等下载管理器被 D3D12 渲染探针误判为窗口化游戏并贴到软件窗口顶部的问题；将 MDM/NeatDM/IDM/FDM/Motrix/qBittorrent 等下载管理器加入非游戏进程名单，补充回归断言；不引入新第三方依赖，许可清关结论不变）及 1.5.20 r168（游戏识别改为白名单模式：只有登记的游戏进程、游戏引擎窗口类或已知游戏库目录中的进程才允许进入渲染探针并贴靠游戏窗口，原先的非游戏进程/窗口类黑名单整体移除，未知 D3D/Vulkan/wgpu 应用一律按普通应用固定屏幕顶部居中且不显示游戏字段，不引入新第三方依赖，许可清关结论不变）及 1.5.21 r169（按 Discord / Overwolf / RTSS 混合方案将游戏识别收紧为 exe 级严格白名单：总闸只认内置游戏名单与用户确认启用的 exe，引擎窗口类/全屏/`-Win64-Shipping`/D3D/Vulkan 渲染活动仅作“疑似游戏（未贴靠）”提示，Unity/Unreal 等游戏引擎编辑器永久排除；设置页新增游戏白名单卡片，可管理已启用项、加入最近前台应用，并自动发现 Steam/Epic/GOG/Xbox/WeGame/HoYoPlay 游戏库中的未启用候选（需手动启用，自动过滤 Blender/3DMark/Wallpaper Engine 等非游戏工具，发现扫描移入后台线程避免阻塞 UI）；普通软件、应用与桌面 OSD 始终屏幕顶部居中、不锚定窗口、不显示游戏字段；不引入新第三方依赖，许可清关结论不变）及 1.5.22 r170（修复 1.5.21 设置页“重新扫描”仍显示 0 个候选的问题：后台发现新增固定磁盘根目录已知独立安装布局扫描，覆盖 D 盘顶层米哈游游戏目录、Neverness To Everness、H 盘 ForzaHorizon6、GTA6 与 LONGSHOT 版本目录，只读盘符顶层且不递归整盘；游戏库发现列表区分“内置已生效”与“待启用候选”，内置游戏不再被误标为不会贴靠；内置名单补充 ForzaHorizon6 与 GTA6 的 game_scarlett_master 实际 exe；仅启用既有 windows crate 的 `Win32_Storage_FileSystem` 特性，不引入新第三方依赖，许可清关结论不变）及 1.5.23 r171（为设置页“重新扫描”增加即时可见的扫描状态与动效：共享 scanning 状态在点击后立刻生效，扫描按钮显示旋转刷新图标与“扫描中…”，状态行与空列表提示显示“正在扫描本机游戏库…”，扫描完成后显示已发现/待启用数量或未扫描到游戏，并禁用重复点击；不改变白名单判定、OSD 定位或第三方依赖，许可清关结论不变）。当前 r171 安装包与 EXE 适用 MITNC-1.0，原上游 Evan Lau 的 MIT 正文继续保留在 `Licenses/NanoStat-MIT.txt` 与 `licenses/NanoStat-MIT.txt`。这些变更不改变本记录中的第三方依赖清关结论。