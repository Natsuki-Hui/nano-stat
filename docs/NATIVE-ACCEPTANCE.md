# 当前原生客户端验收合同

> 基线日期：2026-12-12（Asia/Shanghai）。本文件是**待执行的验收合同，不是通过报告**。编写时只读检查当前源码和脚本；未启动 GUI、产品、桥、采集、ETW 或驱动，未构建，未制作真实通过 JSON 或截图。本文新增前已确认目标文件不存在。
>
> 已批准的架构：Rust + Slint 原生产品，Bun 仅作开发工具；不恢复旧 WebView/设置弹窗来迎合历史测例。所有必需项只有在同一冻结候选、真实授权环境中取得可核对证据后才能记 `passed`。

## 1. 当前源码是操作依据，旧脚本不是现成验收入口

### 1.1 已检查的实现

| 来源 | 当前合同依据 |
| --- | --- |
| [monitor.slint](<../native-prototype/ui/monitor.slint>) | 内联展开的五个设置单元、唯一 OSD 开关、20 个可切换芯片、真实指针拖拽、八方向与预览警示。 |
| [main.slint](<../native-prototype/ui/main.slint>)、[about.slint](<../native-prototype/ui/about.slint>) | 三态主题、主窗口动作、侧栏/F1/托盘进入同一关于页、官方 AboutSlint；托盘菜单实际为「显示主窗口／关于／退出」。 |
| [app.rs](<../native-prototype/src/app.rs>) | 设置草稿/落盘/发布顺序、250 ms 合并提交、松手提交、刷新回读、保存失败阻止隐藏或退出、采集/OSD 生命周期、trace。 |
| [native_ui.rs](<../native-prototype/src/native_ui.rs>) | 主题三态及原子保存、系统主题查询、系统消息字体和屏幕工作区。 |
| [settings.rs](<../native-prototype/src/settings.rs>) | 设置只读打开、未来版本保护、原子提交、范围归一化、八方向索引。 |
| [osd.rs](<../native-prototype/src/osd.rs>) | 独立 Win32 HWND、no-input、客户区/显示器锚定、DPI、背景 alpha、异步渲染与关闭。 |
| [main.rs](<../native-prototype/src/main.rs>)、[collector.rs](<../native-prototype/src/collector.rs>) | 实际 CLI、绝对资源/状态路径、诊断副作用、固定工具布局、硬件模式与正常模式区别。 |
| [ui_bridge.rs](<../native-prototype/src/ui_bridge.rs>)、[presentation.rs](<../native-prototype/src/presentation.rs>) | 芯片可见索引与完整顺序转换、预览合成数据、真实帧选择/缺测/新鲜度。 |
| [types.rs](<../native/app/src/hardware/types.rs>)、[mod.rs](<../native/app/src/hardware/mod.rs>)、[frame_stats.rs](<../native/app/src/hardware/frame_stats.rs>)、[presentmon_data.rs](<../native/app/src/hardware/presentmon_data.rs>) | `style_version = 4`、PID Present/显示帧字段、目标切换、帧率过期和 FG 标签语义。 |
| [etw_reap.rs](<../native-prototype/src/etw_reap.rs>) | Alive/Dead/Unknown、严格会话语法、不完整查询/停止错误必须保留并报告。 |
| [Program.cs](<../native/app/lhm-bridge/Program.cs>)、[桥项目](<../native/app/lhm-bridge/lhm-bridge.csproj>)、[lhm.rs](<../native/app/src/hardware/lhm.rs>) | 恢复桥源的 JSONL/EOF/缺驱动路径、NativeAOT/锁依赖，以及 Rust 消费端协议。 |
| [evidence.ts](<../tools/evidence.ts>)、[evidence.test.ts](<../tools/tests/evidence.test.ts>)、[paths.ts](<../tools/lib/paths.ts>) | 本文 17 个 ID、当前报告字段、输入/制品/运行绑定和失败关闭规则。 |
| [verify-assets.ts](<../tools/verify-assets.ts>)、[windows_resources.rs](<../native-prototype/windows_resources.rs>)、[app.manifest](<../native-prototype/assets/app.manifest>)、[build-support.rs](<../native-prototype/build-support.rs>)、[package.json](<../package.json>) | 保全二进制哈希、许可范围、管理员/DPI/版本资源、只读硬件适配输入及 locked 开发命令。 |

### 1.2 当前可操作控件

进入侧栏 **「游戏内监控 OSD 控制台」**，操作 **「外观与显示项」** 卡片；不查找「设置」「保存设置」或旧对话框。

| 当前入口/可访问名称 | 输入与边界 | 回读方式 |
| --- | --- | --- |
| `switch:悬浮面板` | 单击切换 enabled；文案「悬浮面板已启用／已关闭」 | accessible checked、可见文案、独占状态的 enabled、真实 OSD；不能只看预览。 |
| `显示位置，当前 …` | 展开紧凑九宫格，中心不可选；八方向选后折叠 | 当前值与选中格、落盘枚举、真实 OSD 边界。 |
| `字号，当前 …` | 展开 `−`/`+`，10–20 px，步长 1 | 同一展开单元内的数值、设置 font_size；不是 slider。 |
| `字段间距，当前 …` | 0–20 px，步长 1 | 可见数值、设置 item_gap；不是 slider。 |
| `背景不透明度，当前 …` | 20–100%，步长 5 | 可见数值、设置 opacity；只影响黑色背景，不应一起淡化文字。 |
| `采样刷新，当前 …` | `采样刷新 500 ms` / `1000` / `2000` / `5000` 按钮 | 当前值、设置 refresh_interval、实际样本时间；不要求操作系统调度达到毫秒级精确。 |
| `显示<label>` / `隐藏<label>` 芯片 | 点击切换；按住超过 4 px 才开始排序；6 px 间隙、尾部空格不属于芯片 | 20 项的集合/可见顺序、启用数量、display_items、item_order、预览与真实 OSD。 |
| 页面「刷新」 | 先 flush 未保存改动，再从磁盘读取；失败则不覆盖当前状态 | 新快照、磁盘内容及错误文案。不同于硬件总览刷新。 |
| 标题栏 `切换主题，当前深色／浅色／跟随系统` | 0 dark → 1 light → 2 system → 0 dark | 名称、实际配色、独占状态下主题偏好、重启。 |

芯片对应键为 `api, fps, fps_1pct, cpu_temp, cpu_freq, cpu, cpu_power, memory, memory_cap, gpu_temp, gpu_freq, gpu, gpu_power, igpu_power, current_time, run_time, network, vram, vram_cap, disk`。实际顺序由完整 item_order 决定，不以此列举顺序作截图断言。`fg_type` 是自动子项，在完整顺序中占位但**没有独立芯片**；不要求旧行选择器、上下移按钮或手动 `fps_raw` 开关出现。已有 item_rows 仍应保留，但本页没有「第 N 行监控项」编辑器。

八方向索引/枚举固定对应如下，九宫格视觉顺序是 `2,0,3 / 6,中心禁用,7 / 4,1,5`，不是从左到右顺次 0..7：

| UI 索引 | 可访问名称 | 落盘 position |
| --- | --- | --- |
| 0 | 顶部中间 | TopCenter |
| 1 | 底部中间 | BottomCenter |
| 2 | 左上角 | TopLeft |
| 3 | 右上角 | TopRight |
| 4 | 左下角 | BottomLeft |
| 5 | 右下角 | BottomRight |
| 6 | 左侧中间 | LeftCenter |
| 7 | 右侧中间 | RightCenter |

### 1.3 历史脚本处置

- [verify-parity-ui.ps1](<../native-prototype/scripts/verify-parity-ui.ps1>)等待 `button:设置`，使用旧弹窗滑杆、「保存设置」、行分配及 Escape 关闭弹窗；这些不是当前控件。**不可直接执行**，其旧 result 不能转换成当前通过记录。
- [verify-drag.ps1](<../native-prototype/scripts/verify-drag.ps1>)测的是弹窗纵向 grip 拖行；[verify-failure-ui.ps1](<../native-prototype/scripts/verify-failure-ui.ps1>)仍找旧弹窗和旧主题按钮，均不可直接执行。
- [verify-drag-right.ps1](<../native-prototype/scripts/verify-drag-right.ps1>)和[verify-drag-multi.ps1](<../native-prototype/scripts/verify-drag-multi.ps1>)更接近当前芯片，可参考其「重新快照、真实拖动、独立回读」思路；但仍有旧运行目录、默认 EXE、未显式 resource-dir、参数引用和报告 schema 差异，**未经改写审查与本人授权也不能直接执行**。
- [verify-tray.ps1](<../native-prototype/scripts/verify-tray.ps1>)会发窗口消息并执行物理点击，且仍断言菜单「界面引擎」；当前菜单是「关于」。不能把它当无副作用的只读检查。
- 当前旧 parity 入口已加无条件拒绝执行保护；其余脚本没有保护也不代表可以直接使用。后续新执行器应以本合同和真实控件快照为准；禁止恢复旧界面、猜坐标、宽泛匹配同名进程、忽略找不到的控件后记通过。

## 2. 授权、冻结候选与启动纪律

### 2.1 必须先取得本人明确授权的操作

真实 GUI 启动、硬件/驱动访问、正常模式的 ETW/PresentMon、前台焦点/真实指针拖拽、托盘展开与点击、游戏启动/切换/FG 设置，以及系统 DPI/显示器或系统主题改动，都不能由「已批准原生迁移」自动推导授权。需说明要运行的 EXE、资源根、隔离状态、日志、拟操作对象和预计影响；不得绕过 UAC 或完整性级别限制。

`--hardware-only` **不是无采集模式**：仍读取硬件、启动桥并可能访问预先存在的 PawnIO；它只禁用游戏 FPS ETW/PresentMon，并且不枚举/回收历史 ETW。正常模式启动还可能回收严格自有语法且确认已死亡的历史会话，授权说明必须包含这一点。不自动安装、卸载、更新或停用驱动。

无混合 DPI 多屏设备：`mixed-dpi-cross-screen = blocked`，不是 skipped，更不是 passed。无可验证的 FG 正例/游戏或没有桌面操作授权同理；记录缺少什么，不伪造环境。

### 2.2 冻结与独占运行

1. 由负责基线的人员在获得相应授权后准备干净 revision、locked 构建和完整 assembled payload；本文件作者不执行 Git 写入或构建。冻结后任何源码、锁文件、证据工具、EXE、桥、PresentMon、资源或许可改变都要求重新冻结，不能复用旧验收。
2. 明确启动的是候选清单 role=`app` 的那个 EXE，**不是**默认 target 目录或日常安装副本。resource-dir 必须是该 EXE 所在 assembled 目录的绝对路径。
3. 为本轮创建唯一 run-id；不得复用既有目录，不得指向旧轮次的 junction/symlink/hard link。每一并行实例拥有不同 state-dir；同一项的重启允许在前一 PID 已确认退出后顺序复用其独占 state-dir。
4. 所有证据、状态、trace 和操作日志在 `native-prototype/.runtime/<runId>/` 内；报告中的路径用仓库相对、正斜杠，CLI 路径用实际绝对路径。launch.stateDir 必须以本轮根开头且以 `/state` 结束，例如 `native-prototype/.runtime/<runId>/primary/state`。
5. 每次启动保存时间、命令行、PID、进程启动时间、实际映像绝对路径及 SHA-256、管理员 token 证据、主窗口/OSD HWND、资源路径、state-dir、日志位置、子进程 PID/映像。重启/辅助诊断不能只记第一次 PID。
6. 若存在无法归属的同类产品或采集进程，不替用户杀进程；先 blocked，避免误操作和串数据。不得按名称批量结束、清理陌生 ETW 或删除用户状态。

### 2.3 当前 CLI 与带空格路径的启动示例（仅文档，未运行）

依据 [main.rs](<../native-prototype/src/main.rs>) 的真实解析器：

| 参数 | 约束/语义 |
| --- | --- |
| `--state-dir ABSOLUTE_PATH` | 必须绝对路径。省略时用 `%LOCALAPPDATA%\NanoStatNativePrototype`；验收不得省略，也不读写旧版日常配置。 |
| `--resource-dir ABSOLUTE_PATH` | 必须绝对路径。省略仅以 EXE 同级为根，不以 cwd/编译机源码兜底；验收仍明确传入。 |
| `--trace NEW_ABSOLUTE_PATH` | **GUI 分支**以 create_new 创建 JSONL，已存在即失败，不覆盖；含 collector-start/sample/collector-stop。 |
| `--diagnose` | 不建 Slint 主窗口，但会实际启动采集并读状态，输出诊断 JSON；不是静态检查。 |
| `--osd-smoke` | 本身也会进入诊断分支，创建真实 OSD、做 no-input 检查及设置提交；可能改变指定状态。 |
| `--osd-hold-ms MS` | 1..60000，仅诊断 OSD 显示后停留，非正常 GUI 保持时间。 |
| `--show-osd` | GUI 的临时强制开启，不落盘；用户操作 enabled 后清除强制状态。不可用来证明普通 enabled 持久化。 |
| `--osd-anchor-pid PID` | 诊断用强制客户区锚点；正常游戏验收不得冒用它证明自动目标归因。 |
| `--hardware-only` | 禁用游戏采集，不禁用硬件与桥；不能覆盖游戏/FG/真实 ETW 清理用例。 |
| `--auto-close SECONDS` | 1..3600，GUI 定时退出并走收尾；不是托盘「退出」验证。 |
| `--help` / `-h` | 显示帮助；未知参数拒绝。本文从源码核对，未执行帮助命令。 |

以下模板须在**本人授权后，由本人确认已提升的 PowerShell**中执行，并将示例候选位置替换成真实冻结清单中的位置。目录名刻意含空格；不声称示例候选已经存在。执行前审查每个路径；不要把参数值末尾加反斜杠。

```powershell
# 仅模板：会启动 GUI、硬件桥和正常游戏采集/ETW；当前文档任务没有执行。
$ErrorActionPreference = 'Stop'
$repo = 'C:\Users\16781\Documents\GitHub\nano-stat'
$payload = Join-Path $repo 'native-prototype\.runtime\candidate-20261212-r1\assembled candidate'
$exe = Join-Path $payload 'nanostat-native-prototype.exe'
$runId = 'native-acceptance-20261212-r1' # 必须换成一个未使用的 ID
$runRoot = Join-Path $repo ('native-prototype\.runtime\' + $runId)
$state = Join-Path $runRoot 'primary\state'
$logs = Join-Path $runRoot 'primary\launch-01'
$trace = Join-Path $logs 'samples.jsonl'

$identity = [Security.Principal.WindowsIdentity]::GetCurrent()
$principal = [Security.Principal.WindowsPrincipal]::new($identity)
if (-not $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    throw '需本人确认的已提升 PowerShell；不自动绕过 UAC。'
}
foreach ($file in @($exe, (Join-Path $payload 'lhm-bridge.exe'),
        (Join-Path $payload 'tools\PresentMon-2.6.0-x64.exe'))) {
    if (-not (Test-Path -LiteralPath $file -PathType Leaf)) { throw "候选缺失：$file" }
}
if (Test-Path -LiteralPath $runRoot) { throw 'run-id 已存在，拒绝覆盖或复用。' }
# 还须人工/执行器检查没有归属不明的同类产品或采集进程。
New-Item -ItemType Directory -Path $state | Out-Null
New-Item -ItemType Directory -Path $logs | Out-Null

# Start-Process 会把数组重新拼成字符串；用一个带显式引号的字符串。
$arguments = '--resource-dir "{0}" --state-dir "{1}" --trace "{2}"' -f $payload, $state, $trace
$p = Start-Process -FilePath $exe -ArgumentList $arguments -WorkingDirectory $payload `
    -PassThru -RedirectStandardOutput (Join-Path $logs 'stdout.log') `
    -RedirectStandardError (Join-Path $logs 'stderr.log')
$processId = $p.Id # 不使用 PowerShell 只读自动变量 $PID 作目标变量
$observed = Get-CimInstance Win32_Process -Filter "ProcessId = $processId"
if ($null -eq $observed -or $observed.ExecutablePath -ne $exe) {
    throw '未确认目标进程映像；保存故障现场，不记启动成功。'
}
$observed | Select-Object ProcessId, ParentProcessId, ExecutablePath, CommandLine, CreationDate |
    ConvertTo-Json -Depth 4 | Set-Content -LiteralPath (Join-Path $logs 'process-observed.json') -Encoding utf8
Get-FileHash -LiteralPath $exe -Algorithm SHA256
# 继续独立核对：实际进程 token elevated、trace 的 collector-start.pid/elevated、窗口归属、
# 子进程映像/资源哈希与候选一致。仅 Start-Process 成功或父 shell 是管理员不构成最终证明。
# 完成操作后从真实托盘“退出”，确认本轮进程树与 ETW 清理；不在此处按名称强杀。
```

- Windows GUI 子系统的 stderr 可能在无控制台时不可见，所以显式重定向 stdout/stderr，并保留 GUI trace。**诊断分支不调用 trace_file**：诊断需保存重定向的 stdout JSON/stderr，不能因为传了 `--trace` 就宣称产生了采样日志。
- 经另行授权的诊断参数字符串可用：`'--diagnose --osd-smoke --osd-hold-ms 2000 --resource-dir "{0}" --state-dir "{1}"' -f $payload, $diagnosticState`。`$diagnosticState` 必须为本轮独立的新 `/state` 目录，日志亦全新；沿用上面的 Start-Process 重定向方式，不假造不存在的 `--output`/`--log` 参数。
- A→B→A 中间重启时，先确认旧 PID 及子进程退出；只顺序复用 primary/state，新建 launch-02、launch-03 日志目录，重新生成 trace 路径、参数字符串和 PID 记录。不要再次执行整段“runRoot 必须不存在”的首次启动模板。
- 不把 `-Verb RunAs` 与 `-RedirectStandardOutput/-RedirectStandardError` 混在同一次 Start-Process：它们属于不同参数集。采用已授权的提升 shell，不能用参数组合错误掩盖日志缺失。引用规则见 [PowerShell Start-Process 官方文档](https://learn.microsoft.com/powershell/module/microsoft.powershell.management/start-process)。

## 3. 证据采集与判定共则

- 每次动作都有动作前/后独立读数。自动化返回“已发送”、回调单测、文件已修改、截图看起来正确，任何单项都不等于 UI→状态→落盘→重启→真实 OSD 全链通过。
- **A→B→A**：先记录实际 A；用当前控件改 B，重新取控件快照，等提交完成并独立读盘，退出后以同一独占 state 重启确认 B；再改回 A，重复回读/落盘/重启确认 A。比较相关字段及不应变化的字段，不要求原子保存后 JSON 空白完全不变；未来版本保护则必须逐字节不变。
- `enabled` 与芯片开关即时提交，位置/步进/刷新选择及排序可能 250 ms 合并提交，拖拽松手立即提交；以落盘和错误状态确认完成，不把“等了 250 ms”本身当成功证据。
- 预览显式写着「布局预览」「预览使用示例帧率，不能代表游戏测量结果」。当前预览会合成 144 FPS、72 PID Present、120 显示 1% Low、DX12、DLSS FG 等；这些只用于布局，**不能作为传感器/游戏/FG/真实 OSD 证据**。真实 OSD 必须关联当前 PID 的实际样本；无值时缺测，不注入样本来补“通过”。
- 区分四类：`passed` 实测满足；`failed` 已执行且违约；`blocked` 前置/授权/设备/证据不足；`not_run` 本文工作台状态，不是报告 schema 的合法 status。报告合法值为 passed/failed/blocked/skipped，但 17 必需项只有 passed 可放行；不能把缺设备写 skipped 逃过门禁。
- 证据保留原始截图/视频、UI 树、操作时间线、采集日志、进程/ETW 查询、文件快照与 SHA-256。说明工具版本、屏幕坐标系、HWND/PID/进程启动时间、是否前台；截图没有 PID/时间关联时不足以归属。
- 失败和中断也留证据、执行授权范围内的本轮正常退出并核对清理。未获准的清理、强杀、全局 ETW 停止和改系统设置不自动升级权限。清理 Unknown 永远不是 pass。

## 4. 17 项 REQUIRED_CASES（ID 与工具严格一致）

下面每个二级用例标题的 ID 与 [REQUIRED_CASES](<../tools/evidence.ts#L6-L12>)逐字一致；没有新增或替代 ID。每项“证据”指最终写入本 run-id 下、带 hash/bytes 的 artifact；本文件未生成任何此类真实验收产物。

### 01 `bridge-source-provenance`

- **输入**：冻结的桥源/项目/依赖锁、实际候选桥 EXE、Rust 消费端、构建环境与来源记录。
- **操作**：先静态比对源版本、依赖闭包、JSONL 字段/空值/错误与 EOF 退出约定；获授权后分别测试实际候选桥与所声称对应源码的重建桥，保存启动/协议/生命周期记录；若选择重建桥进入候选，必须重新冻结全部 payload 并重做后续验收。
- **可观察通过标准**：能追溯实际发行桥到明确源码、依赖和构建过程，并确认实际协议与消费者一致；不要求 NativeAOT 非确定性产物天然字节相同，但哈希不同必须有可审计说明和重测，不能偷换桥。可选传感器缺失应显式 null/缺测，不冒充正常值。
- **证据**：源/锁/EXE 哈希、构建命令与工具/退出码、协议原始输出和解析对照、stdin EOF 及子进程退出证明、来源审查结论。
- **失败/blocked**：协议错误、孤儿桥为 failed；无源到实际 EXE 的链、仅看到 `PublishAot=true`/编译成功/字符串类似为 blocked。
- **初始**：**blocked**。恢复的 [Program.cs](<../native/app/lhm-bridge/Program.cs>)没有 `igpu_power` 字段，而消费端接受该字段；这不是现 EXE 必然错误的证明，却足以禁止声称已建立源/二进制等价。AOT 诊断编译不是桥运行通过。

### 02 `distribution-licenses`

- **输入**：同一候选完整 payload、实际 Rust 编译闭包、桥 NativeAOT 闭包、字体/图标来源、各许可正文与声明。
- **操作**：逐文件检查来源、版权、适用版本和分发义务；核对许可证是否实际在候选内。获授权打开侧栏「关于」、F1、托盘「关于」，确认都到同一含官方 AboutSlint 的顶层可达页面。
- **可观察通过标准**：许可正文、版权/来源/派生链与真实包一致；无沿用旧 crate 数量/NativeAOT 版本的未验证断言；必需文件非空且哈希绑定；关于页符合所选 Slint 许可的归属要求。字体字节仍是编译输入，即使生产显示使用系统字体也不能直接忽略来源义务。
- **证据**：逐组件审计表、来源/正文哈希、完整 payload 清单、真实关于页与导航证据、待办清零的人工审查记录。
- **失败/blocked**：遗漏/错误正文为 failed；无法确认字体派生、Rust/NativeAOT 闭包或对应源码提供方式为 blocked。仅 verify-assets 文件存在/固定哈希检查不能放行。
- **初始**：**blocked**，完整许可审计独立于所有 UI、构建和证据工具结果。

### 03 `locked-build-tests`

- **输入**：干净冻结 revision、全 tracked inputs、Cargo/Bun/桥锁、实际工具链与 Windows SDK；不得把旧 target 缓存当新候选来源。
- **操作**：在另行获准的构建任务执行冻结依赖的构建与自动回归，保存命令/退出码/完整结果；核对构建输出的哈希进入本候选。当前文档任务不执行这些命令。
- **可观察通过标准**：例如当前开发入口 `cargo build --release --locked --manifest-path native-prototype/Cargo.toml`、相应 `cargo test --release --locked`、Bun typecheck/test 与 build-support/资源适配测试均有同源码记录；锁未漂移。ignored 的交互/OSD 测试须明确列明，不能加到真实通过数。
- **证据**：工具版本、带时间构建与测试日志、源码/锁哈希、候选 EXE 哈希、ignored 名称与后续实际验收映射。
- **失败/blocked**：构建/回归失败为 failed；只有历史计数、未冻结、未建立输出来源为 blocked。
- **初始**：**not_run（本合同候选）**。截至 12:43 的历史回归数字见第 6 节，不能自动将此项置 passed。

### 04 `embedded-admin-dpi-version`

- **输入**：候选主 EXE、Cargo 版本、实际 PE 资源、授权的管理员桌面会话。
- **操作**：静态读取实际 EXE 中 manifest、图标和 VERSIONINFO；再按第 2 节启动并记录 token/PID/映像，查看关于页版本与实际窗口 DPI。
- **可观察通过标准**：实际 PE 有 `requireAdministrator`、PerMonitorV2、图标与 Cargo 对应资源版本；当前 Cargo 三段版本映射四段资源版本，关于页显示 Cargo 版本。真实进程 elevated=true，不因父 shell 或 manifest 模板存在就推断；权限不足不绕过 UAC。
- **证据**：实际 PE 资源提取、EXE 哈希、版本对照、token 查询与 collector-start、关于页/窗口 DPI 记录。
- **失败/blocked**：资源缺失/版本错为 failed；只编译模板、无法查询实际权限或未获启动授权为 blocked。
- **初始**：**not_run**。

### 05 `hardware-live-and-missing`

- **输入**：已确认的候选和硬件环境、真实日志、可安全取得的缺测环境；不为造缺测卸载驱动。
- **操作**：观察硬件总览与至少多个采样周期；对 CPU/GPU/内存/显存/磁盘/网络/温度/功耗逐项比对原始样本与界面单位；记录缺桥、缺驱动、传感器不可用或采集错误的真实场景及恢复。缺测场景需另有受控环境授权，不改冻结 payload 伪造同候选。
- **可观察通过标准**：实际数据新鲜且字段/单位一致；不可用数据为 `--`/`N/A`/明确缺测，不把未知变成 0% 健康绿色。bridge_started 仅说明创建子进程，presentmon_configured 仅说明配置资源，均不等于传感器就绪。无数据时基本概览/错误反馈仍可用，不冻结在旧正常数值。
- **证据**：主实例原始 trace（与 `shutdown-cleanup` 共用同一份，至少两个采样周期）、sample 与 UI 同时段对照、硬件/驱动存在状态、错误与恢复时间线、缺测截图。其他场景的独立记录作为补充，不能拿预览或重启后的日志替代主实例原件。
- **失败/blocked**：假正常/陈旧数值为 failed；无授权采集、桥来源未解封、缺测场景无法安全复现为 blocked。
- **初始**：**not_run**。

### 06 `settings-roundtrip`

- **输入**：本轮独占可写 state、当前设置快照 A；另一个明确归属的保存失败夹具目录。
- **操作**：逐项按第 3 节 A→B→A，覆盖 enabled、八方向、字号、间距、不透明度、四档刷新、每个可切换芯片及顺序；B 可取字号 16/间距 6/不透明度 60/刷新 2000/右下，与实际 A 相同则换合法不同值。每个阶段独立 UI 回读、读盘、页面刷新、正常退出与重启。再在获准的独占失败夹具上验证保存错误，不能写坏日常状态。
- **可观察通过标准**：UI、落盘字段和重启值一致；未改字段和已有行分配保留。OSD enabled/芯片即时提交失败时回滚本次操作；延迟草稿失败显示错误且不能冒充已发布/已保存，隐藏/退出 flush 失败需保留或恢复主窗口。真实 OSD 变化需独立核对，预览不证明落盘。
- **证据**：A/B/A 控件快照、各阶段原始设置副本与 hash、重启 PID/日志、刷新回读、失败文案/哨兵不变、真实 OSD 与启用状态。
- **失败/blocked**：只改内存、未落盘、重启回退、误重置其它字段、保存失败仍宣称成功为 failed；不能安全构造失败夹具或重启/操作未授权为 blocked。
- **初始**：**not_run**。

### 07 `future-settings-readonly`

- **输入**：独占 state 中显式创建的未来版本测试文件：当前 `STYLE_VERSION=4`，至少测试 5，保留未知字段、特殊空白/换行；再测不兼容字段类型及超过 u32 的版本头。夹具不冒充用户配置。
- **操作**：留原始字节/hash，打开 GUI；尝试 enabled、步进与拖拽提交，刷新和重启；确认错误反馈与文件。不得通过将草稿版本改回 4 绕过只读保护。
- **可观察通过标准**：打开提示「只读保护，原文件未覆盖」，后续 commit 被拒绝；原始文件逐字节不变、未知字段不丢失、无成功保存。能够解析的未来设置可作为只读值；不兼容结构可显示默认/归一化内存值，但不能把默认值写回。ThemeStore 是独立偏好文件，本项不虚构其也受 style_version 保护。
- **证据**：夹具原始副本和前/后 hash、警告/失败 UI、每次提交/刷新/重启操作记录及目录内容变化。
- **失败/blocked**：覆盖未来文件、将读取失败退回可写默认为 failed；缺少原字节或没有提交/重启验证为 blocked。
- **初始**：**not_run**。

### 08 `theme-three-modes`

- **输入**：独占状态、当前 OS 应用主题，获授权的系统主题切换计划及恢复值。
- **操作**：标题栏深色→浅色→跟随系统→深色；逐态回读偏好并重启。跟随系统时经本人授权改变 OS 应用主题，观察更新再恢复；在独占失败夹具验证主题保存失败文案。
- **可观察通过标准**：dark/light/system 三态与实际配色、可访问名称、偏好存储相符；system 实时跟随（UI 轮询约 250 ms），查询失败按深色。主题保存失败仍可在本次内存生效，但必须明确「仅本次生效」，不损坏上一份完整偏好；不得套用监控设置的回滚语义。
- **证据**：三态截图/UI 树、偏好副本/hash、重启记录、系统主题前后与恢复记录、失败反馈。
- **失败/blocked**：主题误存、重启错态、无提示保存失败为 failed；未获系统变更授权、不能验证 system 动态跟随为 blocked，不能只点三次算全过。
- **初始**：**not_run**。

### 09 `inline-chips-layout`

- **输入**：当前内联监控页、20 芯片键集合、独占状态、实际窗口宽度/DPI及前台真实指针操作授权。
- **操作**：点击切换 A→B→A；芯片分别向右/左单格、连续至少三格、跨行正反向拖动；从/到 gap、尾部空格和边界验证无误切换；验证 1–4 px 抖动仍为点击。松手后立即切页、刷新、隐藏恢复并重启；改变窗口宽度使网格换行后重复。坐标必须由本次快照 bounds 获取。
- **可观察通过标准**：同一手势到正确目标、不只走前两格、不弹回；拖完不额外切换 enabled，集合无丢失/重复；gap 不算目标，纯 gap 点击无效。完整 item_order 与可见顺序映射正确，跨过隐藏 fg_type 不错一格。20 项标签与操作可达、不裁到无法识别；预览布局和真实 OSD 的可用字段相对顺序一致。
- **证据**：带时间的物理动作/前台 HWND、拖前/中/后录屏或截图及 UI 树、起落坐标和目标键、A/B/A 设置副本、松手后重启回读。
- **失败/blocked**：错落点、拖拽中模型重建吞手势、误切换、未提交为 failed；只有回调单测/辅助功能点击、无真实指针授权或无法可靠定位为 blocked。
- **初始**：**not_run**。

### 10 `tray-hide-exit`

- **输入**：正常候选进程、已知主窗口/托盘归属、持续采样日志、独占状态。
- **操作**：分别最小化/还原、点击「关闭主窗口」和系统关闭；检查隐藏但进程仍活；真实托盘点击或「显示主窗口」恢复，同一 PID；托盘「关于」与 F1 进入当前关于页；最后托盘「退出」。另验证待提交保存失败时隐藏/退出处理。
- **可观察通过标准**：关闭主窗口不等于退出，采样/原设置继续；托盘可恢复，没有幽灵第二主实例；「关于」是同一页面并有 AboutSlint；「退出」先 flush 再停止采集/OSD，正常结束。保存失败不悄悄退出丢草稿，应保留/恢复主窗口并可见错误。
- **证据**：托盘真实菜单与操作记录、前后窗口归属/可见性/PID、隐藏期间样本、退出码、失败反馈及第 17 项清理证据。
- **失败/blocked**：关闭即错误退出、托盘不可恢复、退出留子进程为 failed；只能自动超时关闭或没有托盘/前台授权为 blocked。
- **初始**：**not_run**。

### 11 `osd-no-input`

- **输入**：当前候选真实 OSD、可控的前台窗口/游戏、非空真实样本、窗口归属和 no-input 诊断。
- **操作**：通过正常 enabled 打开/关闭 OSD；验证出现、更新、空帧/禁用隐藏；在获授权的安全窗口覆盖区验证鼠标穿透/前台不变。诊断 `--osd-smoke` 可辅助确认本进程 HWND 样式，但另起独占 state，不能代替正常 UI/游戏操作。
- **可观察通过标准**：layered/topmost/mouse_passthrough/no_activate/tool_window 均符合；自有 HWND 的 WM_NCHITTEST 为 -1（HTTRANSPARENT）；首次 show 前后及验证时 foreground 不变；实际点击到下层，不抢键鼠。空帧隐藏，真实 OSD 不是主窗口预览；窗口/线程关闭可确认。
- **证据**：实际 OverlayVerification/诊断 JSON、HWND→PID、前后台窗口记录、授权点击观察、原始截图、关闭结果。
- **失败/blocked**：抢焦点、挡输入、样式/命中不符为 failed；缺真实 HWND/未显示却声称穿透、无授权或仅看预览为 blocked。独占全屏覆盖不在承诺内，不能据此要求注入游戏。
- **初始**：**not_run**。

### 12 `fps-target-switch-expiry`

- **输入**：至少两个可识别游戏/目标、桌面非游戏窗口、原始采样与 PID/前台时间线，正常采集授权。
- **操作**：游戏 A→游戏 B→桌面→A，记录每次切换及 PID；分别观察有帧、暂停/退出/无新帧后的清空；检查旧代际、交换链地址复用、采集失败/竞争不会将旧目标数据带入新目标。
- **可观察通过标准**：只展示当前前台游戏的 FPS/API/FG；桌面时游戏字段清空，硬件数据可继续。PID Present 通道超过 2 s 无新事件失效；PresentMon 显示通道独立 5 s 过期窗口（stdout 批缓冲），总体样本有效期为 `max(refresh_interval*3, 3000)` ms，未来/零时间戳无效。比较采集事件时间与下一次 UI 发布，不能混淆各窗口或要求切换瞬间零延迟。1% Low 至少 100、0.1% 至少 1000 有效间隔，样本不足保持缺测；当前 UI 不要求增加 0.1% 芯片。
- **证据**：目标 PID/映像/前台切换记录、原始 sample/采集状态与时间戳、游戏画面/真实 OSD、超时前后对照及清理。
- **失败/blocked**：串 PID、桌面遗留游戏数值、过期仍健康、缺测伪造为 failed；无游戏/ETW授权或不能关联时间线为 blocked。
- **初始**：**not_run**。

### 13 `fg-semantics`

- **输入**：可验证的 FG 开/关/未知与近期明确生成帧正例、实际 PresentMon 2.6.0 数据、当前游戏 PID；记录 GPU/驱动/游戏/渲染 API。
- **操作**：本人授权后切换游戏 FG 配置并保留原设置；对照配置证据、进程模块线索、PID Present、显示通道及明确 FrameType。检查开、关、无标记、冲突、停止标记和切目标；完成后恢复原游戏设置。
- **可观察通过标准**：`fps_raw` 只叫目标 PID Present，不能声称所有 FG 的生成前引擎帧；常规 FPS/1% Low 优先有效显示指标，缺测时可按当前展示逻辑回退 Present，但原始 `fps_display*` 缺测仍为 null，不能伪填。`fg_enabled` 是明确配置层线索，不等于生效；DLL/安装目录/倍数差不证明插帧。真实 fg_type 优先取同 PID 近期已显示生成帧的明确标记；当前解码器识别 `Intel XeSS-FG`、`AMD AFMF`，不是通用 DLSS/FSR 检测。没有逐帧标记时，仅采用明确开启且技术已识别的模组配置（如 `dlssg_sm86.ini` 的 `Enabled=1` 与 `Engine`）显示对应类型，不凭仅加载的 DLL 猜；关闭、未知或过期不显示类型，明确逐帧标记约 2 s 过期，独立于显示 FPS 的 5 s。预览的 DLSS FG 不参与判断。
- **证据**：真实游戏设置前后/恢复、原始 CSV/采样及 PID/FrameType/QPC 关联、通道空值和源字段、真实 OSD；隐私路径可脱敏但保留可审计对应。
- **失败/blocked**：按未明确开启或未知配置、仅加载的 DLL 或帧率倍数推断 FG，或将 preview 标签当实测为 failed；缺少实际 FG 正例、必要设备或操作授权为 blocked，不能仅做“未知不显示”就通过全项。
- **初始**：**not_run**。

### 14 `dpi-scaling`

- **输入**：实际显示器与缩放、主窗口/真实 OSD、字号/间距/不透明度设置、八个位置；系统缩放变更须本人明确授权。
- **操作**：在实际可用的 100%/125%/150%/200% 中按预定矩阵逐一验证并记录覆盖不足；每档检查主界面最小可用尺寸、内联展开/芯片换行/滚动、真实 OSD；八方向逐一选择，并测背景/字体和小客户区换行。至少涵盖实际改变缩放前后，而非仅缩放截图。
- **可观察通过标准**：主窗口不靠位图拉伸冒充高 DPI；OSD 逻辑字体/间距按 `round(value*dpi/96)` 变为物理像素，逻辑设置不漂移；背景 opacity 只改背景 alpha，字色保持。正常游戏锚定当前游戏客户区与显示器的可见交集，无锚点才回退显示器；八方向贴边、中心对齐允许整数舍入 1 px，中心格不可选，不能把预览内部留白当真实 OSD 边距。超大内容安全换行/夹紧并可诊断，不越界或丢到屏外。
- **证据**：OS 显示设置/窗口 DPI/物理尺寸、八方向原始截图和矩形、font_pixels/background_alpha/clipped 等实际诊断、设置原值与恢复记录。
- **失败/blocked**：位置错、模糊拉伸、输入命中错、逻辑值意外改变为 failed；系统变更未授权或矩阵所需环境无法覆盖为 blocked，不能把纯几何单测当实机结果。
- **初始**：**not_run**。

### 15 `mixed-dpi-cross-screen`

- **输入**：同时存在至少两台实际 DPI 不同的显示器、真实分辨率/边界（可含负坐标）及 ID；允许搬动主窗口和游戏窗口的授权。
- **操作**：记录起始屏 A/B；把主窗口与可支持的窗口化/无边框游戏从 A→B→A，改变目标客户区大小/位置；每屏核对八方向与可用控制，检查 WM_DPICHANGED/显示变化后的实际 DPI 与客户区归属。
- **可观察通过标准**：每次迁移重新测量和锚定，字体/间距比例、布局、指针命中正确；不残留旧屏 DPI/坐标/位图，不跳出目标可见客户区；逻辑设置仍相同。不能只移动主窗口就宣称游戏 OSD 跨屏已过。
- **证据**：两屏同时在线且 DPI 不同的系统枚举、移动轨迹/前台 PID、每屏原始画面、HWND/DPI/矩形日志及回到 A 的读数。
- **失败/blocked**：旧屏 DPI/锚点残留为 failed；**只有一台屏、两屏同 DPI、远程会话无法呈现真实设备或无移动授权一律 blocked**，不写 skipped/pass，不伪造第二屏。
- **初始**：**blocked（设备与授权尚未确认）**。

### 16 `portable-isolation`

- **输入**：完整候选 assembled 目录、独占状态、与日常版本分离的受控便携运行位置；明确最终在门禁中绑定的实际位置。
- **操作**：在获授权后按真实 EXE/resource-dir/state-dir 启动；从与源码无关的工作目录验证，不借 PATH/编译机路径找资源；核查进程树/模块及资源读取位置，修改设置后正常退出/重启。若把包复制到新的最终位置，先为该最终副本记录 payload 与冻结关系，再验收；不能用另一路径截图替原 launch.image。
- **可观察通过标准**：在已核实的系统前置条件下，主 EXE、同级桥及其完整随包依赖、tools 下固定 PresentMon 足够运行；不依赖 WebView2、Bun、Node、node_modules、源码目录或开发机绝对路径。状态仅落在指定 state，日常旧版/默认状态不被读写；资源和许可文件不被产品改写。无驱动环境只做既定缺测，不自动安装驱动。
- **运行库前置核对**：R73（清单 SHA-256 `eb1031a99fcf28c66973b253c37ef1d04304c12e2cbda108391bfbbd96eb9ff7`）的主程序与 `MonoPosixHelper.dll` 普通导入 `VCRUNTIME140.dll`，载荷未带该库。实测前记录 x64 VC v14 运行库来源和版本，实测时记录实际加载位置；前置条件未知或缺失时不得宣称免安装可用，不自动安装。其他候选须重新核查，不能沿用这一结论。
  - **本机静态对照（R79–R82，不计通过）**：[环境记录](<../native-prototype/.runtime/r79-vcruntime-ff1fc97/assessment.json>)中两个 x64 注册表路径均报 `Installed=1`、`v14.52.37029.00`。本机 System32 下的 `VCRUNTIME140.dll` 为 x64、版本 `14.52.37029.0`、176,488 bytes，SHA-256 `eb1ee979bf02324712346e5bdbfc59c785388bc50d18cc2688aae4b0734915a0`。注册信息不能证明安装包来源。
  - `dumpbin` 与 GNU `objdump` 分别读取普通导入和具名导出。R73 主程序 9 项、辅助库 4 项，去重 10 项，均在本机 DLL 的 71 个具名导出中。另核对 [R78 构建](<RUST-LICENSE-BASELINE.md#14-r78-同轮隔离-cargo-记录与许可快照2026-12-14>)主程序，9 项与 R73 主程序相同；两者 EXE 哈希不同，不共用验收结果。[符号对照记录](<../native-prototype/.runtime/r82-vc-crosscheck/symbols.json>) SHA-256 `6f1b3daed55ca2f91813df18150db967420971f211ab05bde4049ba421da1a4d`。这只核对名称，不证明实际加载、ABI 兼容或最低补丁版本，也未决定系统前置或随包分发。
- **证据**：候选完整文件/hash清单、实际进程/模块/资源路径、独占状态前后快照、受控运行记录与退出、日常状态未改的边界证据（避免无关隐私内容）。
- **独立内容预检（不是 passed）**：可用 [verify-portable.ts](<../tools/verify-portable.ts>)只读比较候选原字节 SHA-256 与仓库外解压目录的精确文件集合/bytes/hash；根重定向、symlink/junction、硬链接、未列目录/文件及开发运行时均拒绝。它不解压 ZIP、不启动应用、不要求完整报告，成功也只输出 `content-verified / release: blocked`；不证明 ZIP 来源、真实解压动作或运行隔离。不能用合成夹具输出替代本项实测。
- **首次启动前快照（不是 passed）**：在创建 trace 前，用[只读预检](<../tools/README.md#首次启动前的空目录快照不启动程序>)指定独立核实的清单 SHA-256、仓库外载荷、全新空 state 及空工作目录。保存 `prelaunch-snapshot / release: blocked` 原件及独立建目录记录。两次空目录观察与身份检查不能证明全程隔离；切勿清空旧状态来满足预检。
- **启动路径关联预检（不是 passed）**：[verify-launch-paths.ts](<../tools/verify-launch-paths.ts>)只读关联普通 GUI `--trace` 的新 `launch-paths` 记录与独立 payload 内容、指定 state 目录及真实 trace 文件，检查唯一启动/收尾事件顺序和 PID。路径失败如实记录 null/error，预检拒绝未知；观察模块不创建目录，但既有 trace 初始化会创建显式 trace 的父目录，故记录不能证明更早的 state 空/不存在。未来获授权的测试前须准备并独立记录全新空 state 目录。输入为最多 32 MiB 的完整 UTF-8 JSONL，成功只为 `path-binding-consistent / release: blocked`，保留 collector-stop 错误；不认证记录、进程/模块、加载字节、动作、状态隔离、时间或清理真实性。诊断模式不生成该 GUI trace。
- **表示/身份边界**：观察模块对无损 `to_str()` 失败返回 null/error，不把 lossy display 当原始 OS 路径，合法字面 U+FFFD 不被拒绝；这不证明整个 GUI/CLI 支持任意非 Unicode 参数。两处路径绑定另以独立 `lstat({ bigint: true })` 的 dev/ino 及可用生成信号核对 image/resources，初末重复检查；新预检内部元数据快照保留精度并拒绝未知/错误值。不仅凭 ASCII 字符串宣布同一文件，但不认证 PID、模块或加载时字节；平台精度与支持有限，Windows 大小写敏感 flag 没有启用/实测，纯元数据反例不能替代本项实测。
- **首次启动记录关联（不是 passed）**：按[关联说明](<../tools/README.md#关联首次启动快照与-gui-日志>)分别封存候选清单、启动前快照和授权运行后的完整 trace。用三份独立 SHA-256 核对原件、载荷文件数、空目录声明、时间顺序和三处目录的路径与身份。`snapshot-trace-consistent / release: blocked` 仅表示记录一致；同毫秒不能判定先后，采集或清理错误须另审，不能证明期间状态未被其他进程读写。
- **当前绑定限制**：策略 2 的 [evidence.ts](<../tools/evidence.ts>)仍要求 `launch.image/resourceRoot` 的 canonical 路径对应仓库内 assembled。Windows 仅折叠 ASCII 大小写，非 ASCII canonical 拼写更严格匹配，不声称 NTFS 全 Unicode 等价。策略 2 的原绑定要求与权限不变；上述预检本身不能认证独立仓库外最终副本的实际启动。外部源码链接别名不等于独立副本；最终位置的完整运行绑定见[策略 3 实现](<EXTERNAL-COPY-BINDING.md#7-实现记录2026-12-17策略-3>)：`policyVersion: 3` 要求 `launch.copyRoot` + `copyBinding.snapshot`，只接受仓库外副本且须经本文件与合成反例验证；不得虚改 launch 字段或以链接回接源码绕过。
- **失败/blocked**：运行需要开发运行时、回退旧源码资源、覆盖日常状态为 failed；缺包/许可/来源或无法证明实际启动副本为 blocked。源码相同不等于不同路径 payload 已测。
- **初始**：**not_run**。

### 17 `shutdown-cleanup`

- **输入**：本 run-id 的主/桥/PresentMon PID、映像和启动时间、自有 ETW 名称/创建信息、启动前与退出后的完整查询、采集/OSD 日志。
- **操作**：通过真实托盘退出与授权的诊断收尾，等待各自实现的有界关闭；独立确认退出码、子进程与 OSD 窗口/线程结束；执行获准的只读 ETW 查询并保留原始状态、完整性和所有权判定。发生故障保留现场，不按相同前缀停止陌生会话。
- **可观察通过标准**：主进程、实际创建的桥/PresentMon 都确认结束；cleanup_error 为空；查询成功且完整、无本轮残留、无归属不明候选与清理错误。未创建子进程须附未创建证据，不能把查不到当已退出。严格会话名仅是归属线索，不是密码学证明；Alive/Unknown/当前 PID 不可被历史回收器当 Dead。
- **证据**：全启动/退出进程记录、collector-stop/诊断收尾/退出码、OSD 结束、ETW 完整查询与逐项归属、错误列表；全都绑定同一 run-id。
- **失败/blocked**：确认残留/清理错误为 failed；查询失败、ERROR_MORE_DATA/部分结果、权限不足、OpenProcess/GetExitCodeProcess Unknown、模糊同前缀或归属不明为 blocked，**空 stopped 或主 PID 消失都不够**。禁止为了得到 pass 全局停 ETW/强杀/删现场。
- **初始**：**not_run**；未启动不等于已验证清理。

## 5. 当前 evidence schema 与可信本地流程

### 5.1 精确字段形状（不是可提交的通过 JSON）

权威实现为最终冻结的 [evidence.ts](<../tools/evidence.ts>)及[测试](<../tools/tests/evidence.test.ts>)。本文按编写时最后读取的结构记录；如工具继续补字段，应先同步合同、测试和冻结输入，不能让旧 schema 报告为新工具背书。

公共类型：

- `FileIdentity = { path: string, sha256: string, bytes: number }`。path 是仓库内规范正斜杠相对文件路径；sha256 为 64 位十六进制（比较时归一化大小写）；bytes 为正 safe integer，0 字节 artifact 不合法。各列表不允许大小写折叠后的重复路径；同一路径跨列表必须具有完全一致的身份。
- `Payload = FileIdentity & { role: string }`。role 为非空字符串；app、bridge、presentmon 各且仅各一个，其他资源/许可角色亦非空。
- `Tools = { rustc, cargo, bun, dotnet, powershell, windowsSdk }`，六个值均为非空版本字符串。candidate/report 同名字段必须完全一致；验证时运行的 Bun.version 也须一致。

**Candidate 必需字段**：

| 字段 | 实际检查 |
| --- | --- |
| schemaVersion / policyVersion | 分别为数字 `1` / `2` 或 `3`（候选与报告必须同版本，不交叉配对）。策略 2 强制带新字体许可及归属，拒绝旧策略报告；策略 3 为仓库外副本模式，见下方说明。 |
| source.revision | 40 位小写十六进制 Git revision，实际 HEAD 必须相同。 |
| source.clean | 必须 `true`；还会实际检查 working tree clean，不能自报覆盖检查。 |
| source.inputs | 非空 FileIdentity[]；包含所有 tracked 源文件和下述必需输入，不只 Cargo 锁。 |
| payload | 非空 Payload[]；整个专用 assembled 目录闭包，不能漏旁文件或混入未列清单的文件。 |
| tools | 上述 Tools。 |
| frozenAt | 可解析且带 Z 或 ±hh:mm 时区的 ISO 时间。 |

必需输入键（同时还须覆盖全部 tracked files）：

```text
native-prototype/Cargo.toml
native-prototype/Cargo.lock
native-prototype/build.rs
native-prototype/build-support.rs
native-prototype/windows_resources.rs
native-prototype/resource_root_check.rs
native/app/lhm-bridge/Program.cs
native/app/lhm-bridge/lhm-bridge.csproj
native/app/lhm-bridge/packages.lock.json
native-prototype/licenses/bridge-materials/SOURCES.json
native-prototype/licenses/bridge-materials/hidsharp/2.6.4/LICENSE.txt
package.json
bun.lock
tools/evidence.ts
tools/verify-assets.ts
tools/lib/paths.ts
tools/lib/launch-trace.ts
```

app.path 必须为专用 assembled 子目录内的 `.exe`，不能直接放仓库根。设该子目录为 `<assembled>`，桥必须为 `<assembled>/lhm-bridge.exe`，PresentMon 必须为 `<assembled>/tools/PresentMon-2.6.0-x64.exe`。payload 全部文件均在此目录内，至少包括下列相对后缀；这只是工具要求的最小集合，不是完整合规结论：

```text
NOTICE.md
licenses/NanoStat-MIT.txt
licenses/NanoStat-MITNC-1.0.txt
licenses/Slint-Royalty-free-2.0.md
licenses/Lucide-LICENSE.txt
licenses/Noto-Sans-SC-OFL.txt
licenses/MPL-2.0.txt
licenses/Apache-2.0.txt
licenses/THIRD-PARTY-RUST.md
licenses/OFL-1.1.txt
licenses/FONT-ATTRIBUTION.txt
tools/PresentMon-LICENSE.txt
tools/PresentMon-THIRD-PARTY.txt
```

**已封存的 [.NET 10 隔离桥](<BRIDGE-NET10-CANDIDATE.md>)**：同候选门禁和独立便携预检都先核对[原始清单](<../tools/lib/net10-bridge-data.json>)的固定 SHA-256，清单损坏或缺失即失败。如果 payload 任意位置命中 `lhm-bridge.*` 五个发布输出（EXE、DLL、deps、runtimeconfig、PDB）之一的哈希，还要：

- 逐一核对 `<assembled>` 下 **203 项**的相对路径、字节数和 SHA-256，包括 PDB。候选和观测同时漏列或替换也不通过。同候选门禁另要求 `source.inputs` 绑定清单的原始字节数和摘要。
- 两种检查均核对载荷中的 HidSharp 许可、.NET 10.0.16 宿主包许可及第三方通知。同候选门禁另要求 `source.inputs` 绑定这三份原文，以及[独立锁](<../tools/lib/net10-bridge.lock.json>)和 `native/app/lhm-bridge/` 下 `BridgeCore.cs`、`LhmHardware.cs`、`Program.cs`、`lhm-bridge.csproj`。这五份构建输入按封存路径、字节数及 SHA-256 检查，不能用产品的 .NET 8 锁替代，也不能沿用漏列独立锁的历史冻结清单。
- 同候选门禁还按[独立基准](<../tools/lib/net10-bridge.ts>)核对 `source.inputs` 中 18 份审查材料的逐字路径、字节数与 SHA-256。宿主包 `REVIEW.json` 和 nuspec、依赖的 4 份 JSON 与 12 份原件均为源码输入，不是新增随包文件。R73 的 18 项中 15 项相符，`MS-RESOURCES.json` 换行不同，缺少后来新增的 `MONO-GNU-REVIEW.json` 和 Info-ZIP 许可原件。保留历史清单，正式验收须重新冻结，不能补写旧清单或移用报告。
- 拒绝清单外的标记副本，以及根目录额外的 `lhm-bridge.*`、DLL、EXE（主程序除外）、`*.deps.json`、`*.runtimeconfig.json` 和 `*.runtimeconfig.dev.json`。这不等于能识别任意外来文件的来源。

**仅供评审的重建桥**：两种检查都拒绝 [R88–R90 的九个差异摘要和 R92 首次重建的两个差异摘要](<BRIDGE-NET10-CANDIDATE.md>)。命中任一个即拒绝，不依赖文件名、目录、角色或另外四个输出是否存在。R92 第二次重建与 R20 同字节，内容检查无法分辨两次构建事件，仍须核对冻结来源，不可移用验收。

旧桥也使用部分相同的依赖 DLL（如 HidSharp），不能靠它们识别桥。评审摘要和 R20 五个输出哈希均未命中时只做通用 payload 检查。新提交重建的字节可能再次改变，未命中不等于可用。清单匹配不证明构建可复现、运行成功、许可完整或允许发布。

**Report 必需字段**：

| 字段 | 实际检查 |
| --- | --- |
| schemaVersion / policyVersion | 分别为数字 `1` / `2` 或 `3`（候选与报告必须同版本，不交叉配对）。策略 2 强制带新字体许可及归属，拒绝旧策略报告；策略 3 为仓库外副本模式，见下方说明。 |
| candidateSha256 | 对实际 candidate JSON 原始字节的 SHA-256，不是重新序列化对象的 hash。 |
| runId | 正则 `^[a-zA-Z0-9][a-zA-Z0-9_-]{7,100}$`，总长 8–101；不可复用旧 run。 |
| startedAt / completedAt | 带时区；`frozenAt <= startedAt <= completedAt`，completedAt 不得超过验证时钟 60 秒。 |
| tools | 六项 Tools，与 candidate 一致。 |
| observedPayload | 非空 FileIdentity[]，数量、path/hash/bytes 与 payload 一一一致；不需要 role。 |
| launch.pid | 正 safe integer，实际主实例 PID；重启/辅助实例另在 artifacts 记录。 |
| launch.elevated | 必须 `true`，来自真实进程 token 核验，不能从模板自动写 true。 |
| launch.image | 实际运行 EXE 的绝对路径，realpath 必须等于 candidate app（策略 2）或 `launch.copyRoot/<候选 app 文件名>`（策略 3）。 |
| launch.resourceRoot | 绝对路径，realpath 必须等于候选 app 所在 assembled 目录（策略 2）或与 `launch.copyRoot` 相等（策略 3）。 |
| launch.copyRoot | 仅策略 3：仓库外规范本机绝对目录，须与仓库及 trace `cwd` 互不为祖先/后代/相等、每级祖先非重定向；`launch.image/resourceRoot` 按它绑定，且由 `verifyPortable` 以候选原始字节 pin 两次核对整套载荷。策略 3 的 `launch` 与 `copyBinding` 必须精确包含约定字段，不能缺省或夹带多余字段。 |
| launch.stateDir | 仓库相对路径，`native-prototype/.runtime/<runId>/.../state`；对应真实独占目录，含实际设置文件。run-id 目录与 assembled 载荷目录不得相同或互相包含（大小写不敏感）：冻结载荷必须先于全新 run 目录存在，状态和日志也不能写入载荷。 |
| launch.tracePath | 必填。主实例 GUI `--trace` 原件在本 run-id 内的仓库相对路径，例如 `native-prototype/.runtime/<runId>/primary/launch-01/samples.jsonl`；`hardware-live-and-missing` 和 `shutdown-cleanup` 都必须列入该 artifact，路径逐字一致、长度及 SHA-256 相同，不能占用两份状态原件的路径。 |
| copyBinding | 仅策略 3：精确为 `{ snapshot: { path, sha256, bytes } }`，指向本 run-id 下 ≤256 KiB 的紧凑 `prelaunch-snapshot` 原件；门禁重新核对原件字节/摘要、状态与空目录声明、`candidateSha256`、`files`、时间顺序，以及 `snapshot.extractionRoot == launch.copyRoot`、`snapshot.workingDirectory == trace cwd` 和二者 `dev/ino/birthtimeNs`。快照的 `stateRoot` 只作结构记录，不等于 `launch.stateDir`（`verify-prelaunch` 要求三个目录都在仓库外）。 |
| environment.os / osBuild | 非空字符串，记录实际 OS/构建。 |
| environment.sessionId | 大于等于 0 的 safe integer。 |
| environment.gpus / games | 非空字符串数组；填写实际 GPU/游戏及必要版本，不以“fixture/unknown”充当真实覆盖。 |
| environment.displays | 非空数组，每项 `{ id, width, height, dpiX, dpiY }`；id 非空，其余正 safe integer。至少 2 屏且 dpiX/dpiY 组合至少两种。 |
| cases | 17 项全部且仅一次；每项 `{ id, status, notes, artifacts }`。id 必须为第 4 节 ID，notes 非空，合法 status 为 passed/failed/blocked/skipped；门禁要求全部 passed。每个 passed 项至少一条真实 FileIdentity artifact 且位于本 run-id 内。`settings-roundtrip` 必须列入 `<launch.stateDir>/settings.json`，`theme-three-modes` 必须列入 `<launch.stateDir>/ui-preferences.json`。报告中的这两条路径必须逐字匹配，包括大小写。 |
| cleanup | 见下表；没有以字符串 Unknown 充当 true 的通道。 |

cleanup 精确键：

| 键 | 放行所需值 |
| --- | --- |
| appExited / bridgeExited / presentmonExited | 全部 boolean `true`，各有真实结束或未创建的可核对证据。 |
| etwQuerySucceeded / etwQueryComplete | 全部 boolean `true`；查询失败/不完整不能补 true。 |
| remainingOwnedEtw / unknownOwnedEtw / cleanupErrors | 全部为空数组；任何未决所有权或错误均阻塞。 |

本轮全部进程退出、状态文件停止写入后，记录主状态目录两份原件的字节数和 SHA-256。门禁核对文件内容和路径隔离，不解析配置语义，也不证明重启后读回正确。日志、备份或仅在其他项列入原件均不能替代对应项的绑定。辅助实例状态与各阶段快照应另列为 artifacts，不会自动递归核验。

主实例 trace 必须是完整 UTF-8 JSONL，末行有换行，最多 32 MiB，不能截取或拼接重启记录。门禁按 artifact 的字节数与 SHA-256 校验原件，再用[共用解析器](<../tools/lib/launch-trace.ts>)核对 `launch-paths` → `collector-start` → 至少两条 `sample` → `collector-stop`。前两条的 PID 必须等于 `launch.pid`，启动记录的毫秒时间须在 `[startedAt, completedAt]` 内，`collector-start.elevated` 必须为 `true`。映像、资源、状态与 trace 的请求和规范路径须对应候选及本轮文件系统对象。收尾的 `result`、`cleanup_error` 都必须是 `null`。缺少原件的旧报告不能沿用。

完整门禁按[原生采样时钟](<../native/app/src/hardware/mod.rs#L158-L159>)核对每条 `sample.stats`：`timestamp` 为非负安全整数（Unix 毫秒），在启动记录时间至报告结束时间的闭区间内严格递增；`run_time_seconds` 为非负安全整数，不得倒退，亚秒采样允许相同。系统校时时若记录无法满足时间顺序，保留现场，另开新 run，不改写时间。`cpu_usage`、`gpu_usage`、`memory_usage` 必须存在且为有限数值或 `null`，不将缺测转换成零。独立目录预检只检查路径和事件结构，允许零采样。

该检查只核对主实例的记录一致性。策略 2 的 `cwd` 仅检查路径观察格式与请求/规范路径一致性，不证明工作目录独立；策略 3 还要求 `cwd` 经 `resolveIndependentDirectory` 与仓库独立、与 `copyRoot` 互不包含、与快照 `workingDirectory` 及目录身份一致。记录不认证真实 token、进程、采样有效性、操作时间线或系统 ETW 清理。独立目录预检仍只呈现收尾错误，不替代本门禁。

当前 schema 没有强制 `launch.logPath`、每次重启 PID 数组、截图专用字段、单项 startedAt/completedAt 或独立签名字段。把启动/日志/重启/动作时间线纳入本轮 artifact，在 notes 指明证据关系。额外自报字段不等于被验证。工作台的 not_run 不直接写入单项 `cases[].status`（不是顶层 report.status）；尚未执行而受阻时使用 blocked 和真实原因，禁止输出伪造的 passed 报告。

### 5.2 它能阻止哪些串证据，不能证明什么

可信本地流程是：**冻结源码与制品 → 本人授权实测 → 保留原始证据 → 人工核对合同 → 运行只读绑定门禁 → 打包入口再校验**。

1. 实际核对 repo root、HEAD 和 clean；Git 查询禁用 optional locks/fsmonitor/untracked cache，本工具不提交、不清理。tracked 输入必须全部在冻结 inputs 中；`assume-unchanged`/`skip-worktree` 等非 `H ` 标志会拒绝，不能隐藏源变动。
2. 固定清单同时绑定源码/锁/工具、完整 payload、实际 launch.image/resourceRoot、唯一 run-id、状态与各项证据。候选/报告文件各限 8 MiB。已冻结清单中的文件改一字节、引用旧轮次路径、换一个 EXE 或使用不同工具版本会导致绑定不一致；但把旧截图复制到本轮目录并重新计算 hash，工具无法识别它的内容年代，必须由原始动作时间线和人工审查防止。
3. 文件路径必须规范且位于根内；assembled 文件集合与 manifest 精确相同，额外 DLL 等旁文件也会被拒绝。拒绝 payload symlink/junction、重定向目录和已知 Bun/Node/node_modules/WebView2 运行时名称，即使列入清单也不例外；名称筛查不替代第 16 项实测。本轮状态与 artifact 不能是旧轮次的别名。payload 与运行文件要求 `nlink === 1`，硬链接或无法确认链接数不能蒙混通过。
4. 检查前后重复核对 candidate/report 原始字节、输入/制品/证据 hash、完整 payload、运行隔离、Git 状态，降低验收期间偶然编辑/串轮风险。采集与证据哈希应在本轮全部进程退出、证据停止写入后完成。
5. 门禁**不启动产品、不运行用例、不判断图片内容、不验证人是否真的点过按钮、不证明 FG/许可结论正确**；它检查的是一致性和本地路径边界。SHA-256 只能绑定字节，不是签名、时间戳公证、可信设备证明或防恶意操作者认证。PID 可复用、自报时间和 elevated 可以被伪填，故必须人工核对其原始 artifact。
6. 假定本地操作者、磁盘与工具可信；恶意人可一起伪造报告/证据/hash，或进行并发换文件。重复核对不是完整 TOCTOU 防御，clean revision 也不是经过审查的证明。测试 fixture 是合成数据，仅验证拒绝规则，绝不是实测报告。
7. 所有 17 项 passed、完整清理为前提；任何 failed/blocked/skipped、缺项/重项/未知 ID、无混合 DPI 环境都会拒绝。工具输出 `status: passed` 只代表**此绑定门禁**通过，不自动解除源码对应、许可和真实验收的人工责任。

只读门禁的 CLI 示例（待真实 candidate/report 已存在且人工审查后使用；本次未执行）：

```powershell
$repo = 'C:\Users\16781\Documents\GitHub\nano-stat'
& bun (Join-Path $repo 'tools\evidence.ts') $repo `
    'native-prototype/.runtime/candidate-20261212-r1/candidate.json' `
    'native-prototype/.runtime/native-acceptance-20261212-r1/report.json'
# 非零退出/blocked 必须保留原因，不生成或回填 passed 数据以绕过门禁。
```

Bun 仅运行这些开发/校验工具；最终产品运行不应启动 Bun。绑定门禁成功后再由负责打包的入口对**同一 payload**校验；不得悄悄重编译后继续使用旧报告。

## 6. 已知状态与最少后续步骤

本轮自动回归为 **Rust 190 passed / 0 failed / 3 ignored；Bun 142 passed / 0 failed**（[原生输入记录](<../native-prototype/.runtime/native-regression-20261212-1223/baseline.json>)、[Bun 最终集成日志](<../native-prototype/.runtime/bun-final-20261212-1300/test.log>)）。原生 79 个输入与 EXE 共 80 项已再次核验 hash/bytes，未发现漂移。这些是源码/工具回归，不保证之后的改动已测，更不能替代真实 GUI、指针拖拽、托盘、游戏、混合 DPI、传感器/ETW 或退出清理。本文件不据此将任何第 4 节用例改为 passed。

仍独立阻塞：

- 保全桥 EXE 与恢复源的对应关系/协议证据未闭合；诊断 AOT 编译成功也只证明该源可编译，不是实际桥已运行、传感器已读到或旧 EXE 已对应。
- 实际 Rust/NativeAOT/字体派生及许可完整性未闭合；固定资源 hash 正确不能替代审计。
- 尚无本合同冻结候选的全部真实验收与完整清理证据；无混合 DPI 设备时持续 blocked。

最少下一步由本人分阶段授权：

1. **先不碰桌面**：负责人完成桥来源/许可审计、冻结候选和适配当前控件的执行计划；把实际 EXE、绝对 resource-dir、独占 state-dir、日志和退出方式交本人确认。
2. **一次受控本机窗口**：本人明确授权管理员产品/硬件/ETW运行、前台芯片拖拽及托盘操作；在约定时间内完成内联 A→B→A/未来版本/主题/真实 OSD，并逐实例确认清理。失败夹具只在本轮独占目录；不碰日常配置，不装驱动。
3. **设备与游戏窗口另确认**：本人提供实际双屏不同 DPI 与游戏/FG组合，授权必要的游戏切换、显示缩放/系统主题变更与恢复；若缺条件记录 blocked，不减少 REQUIRED_CASES。
4. **最后做一致性门禁**：所有进程结束、原始证据冻结并人工审查后，填写真实报告并运行只读 evidence 校验，再交打包负责人。本文不生成 passed JSON、不伪造截图、不自动发布或安装。
