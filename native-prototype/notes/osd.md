# 独立原生 Win32 OSD：最终接口与验证边界

实现文件：[osd.rs](<D:/dev/nano-stat/native-prototype/src/osd.rs>)。

根已接管并冻结该源文件；本说明不修改 Cargo、Slint UI、presentation、采集器或原版任何文件。最终全量构建、测试和 GUI 回归由根统一执行。

## 最终 API

合同接口不变；额外验证接口按根的要求固定如下：

```rust
NativeOverlay::new() -> Result<NativeOverlay, String>
NativeOverlay::sender(&self) -> OverlaySender
NativeOverlay::diagnostics(&self) -> OverlayDiagnostics
NativeOverlay::shutdown(&mut self) -> Result<(), String>
OverlaySender::update(&self, frame: OsdFrame, config: OverlayConfig)
    -> Result<(), String>

NativeOverlay::wait_for_idle(&self, timeout: std::time::Duration)
    -> Result<(), String>
NativeOverlay::verify_no_input(&self)
    -> Result<OverlayVerification, String>
```

- `OverlaySender` 实现 `Clone + Send + Sync`；只把 Rust 文本/配置及整数 HWND 跨线程传递，没有为 HWND 指针编写 `unsafe impl Send/Sync`。
- `update` 是异步接收，不表示已经显示；生产端输入错误同步返回，绘制错误进入 `diagnostics.last_error`。被新帧替代的旧 pending 帧不会继续排队。
- `wait_for_idle` 用 Condvar 等待调用时已接收的最新序列，不忙等、不等待之后的新帧；超时、线程关闭或绘制错误返回 `Err`。成功后再读取 `diagnostics()`。
- `verify_no_input` 只验证本进程自己的 HWND，读取 styles 并以 250ms 有界 `SendMessageTimeoutW(WM_NCHITTEST)` 请求 hit-test。不移动鼠标、不发送用户输入、不使用 UIA、不设置/恢复前台窗口。

`OverlayVerification` 派生 `Clone + Debug + serde::Serialize`，字段：

```rust
hwnd: isize
process_id: u32
window_process_id: u32
ex_style: u32
layered: bool
topmost: bool
mouse_passthrough: bool
no_activate: bool
tool_window: bool
hittest: isize
visible: bool
foreground_before: isize
foreground_after: isize
foreground_unchanged: bool
foreground_before_show: Option<isize>
foreground_after_show: Option<isize>
foreground_unchanged_on_last_show: Option<bool>
```

`foreground_before/after` 是 probe 前后的只读实测；`*_show` 是最近一次隐藏→显示时，在 `UpdateLayeredWindow + SetWindowPos` 前后的实测。尚未显示时后三项为 `None`。若用户自己切换前台，不会擅自恢复它。

## 绘制与几何语义

- 独立顶层 popup HWND：`WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW`；`WM_NCHITTEST` 返回 `HTTRANSPARENT`，`WM_MOUSEACTIVATE` 返回 `MA_NOACTIVATE`。
- `opacity` 为 **0..=100 的黑色背景百分比**，转为 0..=255 alpha；`BLENDFUNCTION.SourceConstantAlpha` 始终 255。文字不是随整个窗口一起淡出。
- 字体（2026-12-01 起）：内嵌 `ui/fonts/nanostat-sans-bold.ttf`（`include_bytes!`），启动时 `AddFontMemResourceEx` 注册，`CreateFontIndirectW` 请求族名 **`NanoStat Sans Native`**（Noto Sans SC 700 子集，207 glyph / 171 cmap，SIL OFL 1.1）。目的是与便携版 WebView2 OSD 的 `'NanoStat Sans'` 使用同一字族，逐字形一致。HFONT 仍覆盖字重与抗锯齿质量（`CLEARTYPE_QUALITY`：GDI 的灰度 `ANTIALIASED_QUALITY` 会把每个字形推进取整到整数像素，与浏览器亚像素累积相差可达 1.9px/串；ClearType 只作用于 `lfQuality` 的定位精度，字形仍按 coverage 合成到 premultiplied BGRA，不引入彩色边缘）；字号仍按 `dpi / 96` 缩放，不按 point 转换。
- GDI 对不可用族**静默替换**且 `CreateFontIndirectW` 不失败，因此创建后必须用 `GetTextFaceW` 探测实际族：若与请求不符，销毁该 HFONT 并退回系统消息字体（`SPI_GETNONCLIENTMETRICS.lfMessageFont`）。`font_face` 诊断字段因此恒为真实绘制族。回归测试见 `created_face_probe_rejects_substituted_families` 与 `bundled_osd_face_is_registered_for_the_whole_process`。
- 行盒（2026-12-01 修正）：每行高度**恒等于** `css_line_height(font_size, dpi)` = round(字号 × 1409 × dpi / 96000)，与便携版 CSS `line-height: calc(font-size * 1.409)` 在浏览器里得到的行盒严格同值。旧实现为使上下留白"完全相等"，会在墨高余量为奇数时把行盒收窄 1px（12px@125% 时 21→20），整条面板因此比便携版矮 1px，字形上下抗锯齿被面板边缘切掉——实测就是"`CPU` 字顶被削平、`°C` 度号缺一截"。墨迹在行盒内的垂直放置由 `centered_ink_rows` 独立决定，不再回头改写行盒高度。
- CJK 光学字号（2026-12-02）：同一字体里 CJK 墨高约为拉丁大写的 **1.24 倍**（`渲` 919 units vs `D` 741 units，unitsPerEm=1000），共享基线时中文标签明显大于同级数字。仅对**块首 CJK 标签**使用 82% 字号（`cjk_label_pixels`，独立 HFONT，宽度也按小字号重测），数值、单位与 `CPU`/`GPU`/`FPS` 等拉丁标签保持配置字号；两套字体都以基础字体 `tmAscent` 为基线（`TA_BASELINE`），行高仍为 `css_line_height`，不因缩放改变。
- 历史记录：更早的版本内嵌过一份仅 91 codepoint 的 Noto Sans SC 700 子集，缺 49 个 ASCII 位（含 `D`/`F`/`G`/`S` 之类），OSD 数值字段会大面积回退，故一度改回系统字体；同时该字体曾因缺少标准 `name` 记录被 `AddFontMemResourceEx` 静默拒绝（返回空句柄而 `GetLastError()==ERROR_SUCCESS`）。本轮已用完整子集重做并经 `scripts/build-osd-font.py` 校验，两问题均已消除，资源重新参与构建。
- 白色灰度 glyph mask（覆盖率来自白色文字绘制的 DIB 通道，与所建字体的 `lfQuality` 无关），`GdiFlush` 后读取覆盖率，再按传入 RGB 合成 premultiplied BGRA DIB。实体字形覆盖率 255 时文字 alpha 为 255；不更改 presentation 的配色规则。
- `gap` 控制段/块边界、行之间及左右 padding；上下 padding 为 0，外缘 inset 为 0。`block_starts` 保留 CPU/GPU 等连续硬件族边界，按主屏可用宽保组换行；只有单组过宽才逐段退让，超宽单段也必须推进，不丢失/复制指标。
- 通过 `EnumDisplayMonitors + MONITORINFOF_PRIMARY` 取得主显示器 `rcMonitor`，不是工作区 `rcWork`；八方向按该 bounds 定位，保留负坐标，并把窗口尺寸/坐标 clamp 到显示器。超出的内容标为 `clipped`。
- 宽度来自逐段 `GetTextExtentPoint32W`，CSS 行高为逻辑字号 ×1.409 再按 DPI 一次取整；整行共同 glyph ink 上下界用于居中并保留基线。DIB 为文字块紧凑尺寸，不创建整屏 GPU 表面。背景按原版 CSS 实现 3px 圆角：半径经 DPI 缩放，在文字合成后按圆角覆盖率同时缩放 BGRA 四通道，保持预乘不变量，只访问四个角区。仍不宣称像素完全一致。
- 空行忽略，全空/纯空白 frame 或 `enabled=false` 隐藏；隐藏 HWND 缩为 1×1 并释放 DIB，`allocated_bitmap_bytes=0`。
- 输入安全上限：64 行、512 段、单段 8192 UTF-16 units、整帧 65536 units，单 DIB 4,194,304 pixels。字号 0、opacity>100、控制字符/换行及超限数据会被拒绝。根负责硬件值 valid、缺失值与 FG 门控；本模块不采集、不生成演示遥测。

## 生命周期

- 每个 controller 创建专有 Win32 消息线程和自己的唯一 window class。线程 DPI context 设为 Per-Monitor V2（失败可退 V1），退出时恢复；不改 Slint 主线程或全进程 DPI context。
- 线程使用阻塞 `GetMessageW`；一个 bounded notification channel 配一个 latest-wins mailbox，用 `PostMessageW` 唤醒。DPI/display/settings 变化在消息线程重新测量/定位，不在 WNDPROC 重入绘制。
- shutdown 先拒绝新帧并清 pending，再唤醒自己的精确 HWND/线程；等待自己的 native thread handle 最多 3000ms，实际终止后 `join`。DIB/字体选择恢复，bitmap/DC/font/window/class 由 owner-thread RAII 清理。
- 超时返回错误并保留 controller 的 join handle，供显式调用方重试；不会 `TerminateThread`、`TerminateProcess` 或按名称关闭进程。不能把 OS API 卡死情况下的超时当作强制销毁权限。
- 不注入游戏；支持桌面/无边框窗口的普通置顶叠加，不承诺独占全屏覆盖。

## 测试与核查证据

以下计数为首版浮层的历史记录；本次字体/换行/行高改动新增回归后，以 [最新完整测试日志](<../.runtime/ui-parity/tests-final.log>)及[最终验收报告](<../VERIFICATION.md>)为准，不将旧日志冒充本次结果。

[单测](<D:/dev/nano-stat/native-prototype/src/osd.rs#L1622-L1742>) 与 [纯函数单测](<D:/dev/nano-stat/native-prototype/src/osd.rs#L1787-L1971>) 共 9 个默认测试及 1 个默认 ignored 的 no-input lifecycle smoke：八位置/负坐标/clamp、DPI/gap、背景与文字 alpha 分离、premultiplied invariant、空帧/中文原样 RGB、错误处理、sender 的 Clone+Send+Sync/关闭拒绝。ignored smoke 仅使用明确标记的中文测试文本，不冒充硬件数据；普通 `cargo test` 不显示窗口。

本子 agent 未执行全 crate cargo/fetch 或 headed input。根反馈先前 103 项测试已通过，并已验证真实 GUI/零 WebView 进程树；该全项目反馈不等于本子 agent 自行重跑最终 smoke。最终实测以根流水线及 CLI smoke 输出为准。

### 2026-12-02：CJK 标签与数字墨高实测

测试环境：主显示器 1920×1080 @ 125%（120 DPI）；用户设置 `font_size = 12`、`item_gap = 5`。OSD 诊断显示基础字体 `font_pixels = 15`、`base_height = 22`、`base_ascent = 18`，块首 CJK 标签字体 `label_pixels = 12`、`label_height = 17`、`label_ascent = 14`；`内存`、`显存` 均被判定为块首 CJK 标签并应用光学字号。

| 版本 | 中文标签墨高 | 数字/拉丁大写墨高 | 证据 |
|---|---:|---:|---|
| 旧安装版（16:10 前） | **14 px**（`y=2..15`） | **11 px**（`y=4..14`） | [old-asinvoker-printwindow.png](<../.runtime/font-scale-check/old-asinvoker-printwindow.png>) |
| 当前 release | **11 px**（`y=5..15`） | **11 px**（`y=4..14`） | [new-final-check-printwindow.png](<../.runtime/font-scale-check/new-final-check-printwindow.png>) |

当前 release 仍保留 1 px 的纵向基线差：12 px CJK 字体在 ClearType 下比 15 px 基础字体多向下落 1 px。两套字体的墨高已经相同，这是小字号栅格化的基线延伸，不是字号或行高不一致。若只是继续放大中文标签字号，会重新造成 14 px 墨高，因此没有采用。

部署记录：

| 项 | 值 |
|---|---|
| release | `target\release\nanostat-native-prototype.exe`，17,329,664 字节 |
| release / 安装版 SHA-256 | `E83A82065EE11569C5CEB116E490AD0CAAF08B5357258C56F1DFF97CEF408C53` |
| 安装路径 | `%LOCALAPPDATA%\NanoStatNative\nanostat-native.exe` |
| 旧版备份 | `nanostat-native.exe.bak-20261202-1610-before-fontfix`，17,319,424 字节，SHA-256 `A75DD1DB73C7F879D782F2157D54A790B603434F6F8750C6D1C223B17356B291` |

安装文件已经替换并核对哈希一致。替换时旧版进程仍在运行，Windows 保留了它的内存映像；**必须完全退出并重新启动 NanoStat，新的 OSD 代码才会生效**。替换没有强制结束用户进程。

补充测试状态：`cargo test cjk_labels_get_an_optical_size_but_values_keep_the_configured_size` 已完成编译，但测试二进制沿用应用的 `requireAdministrator` 清单，当前执行环境启动它时返回 OS error 740，因此本轮没有新的单测通过计数；不把历史测试结果冒充为本次重跑。

Win32 签名通过 Context7 和本机 `windows-0.59.0` generated types 核对；官方行为依据：

- [UpdateLayeredWindow：每像素 alpha、窗口应尽量紧凑](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-updatelayeredwindow)
- [BLENDFUNCTION：premultiplied alpha，SourceConstantAlpha=255](https://learn.microsoft.com/en-us/windows/win32/api/wingdi/ns-wingdi-blendfunction)
- [CreateDIBSection：GdiFlush 后才能直接访问 bitmap bits](https://learn.microsoft.com/en-us/windows/win32/api/wingdi/nf-wingdi-createdibsection)
- [Layered Windows：WS_EX_TRANSPARENT 使鼠标穿透整个 layered window](https://learn.microsoft.com/en-us/windows/win32/winmsg/window-features#layered-windows)
- [Mixed-Mode DPI：线程级 context 与 GetDpiForWindow](https://learn.microsoft.com/en-us/windows/win32/hidpi/high-dpi-improvements-for-desktop-applications)

### 2026-12-02：阶段记录——光学字号校准（历史，已被下方单一粗体方案替代）

- [字体校准](<../src/osd.rs>)：中英文使用同一 Windows 消息字体族和字重；不同字形的轮廓本身不同，中文标签的光学字号和基线按真实 GDI 墨迹匹配 `D3D11`，不再写死 82% 或按 DPI 强抬 1px。只在字体或物理字号变更后重新测；失败时用基础字体继续显示。
- [行盒](<../src/osd.rs>)：所有行共用 `round(逻辑字号 × 1.409 × DPI / 96)`，不因语言、笔画或换行变高变矮。值、单位和拉丁标签仍用基础字号。
- 本机微软雅黑 UI，72 组离屏样本的主体上、下沿最大差 2px→1px。字号 14、125% 下，内存/显存/硬盘/网络与 `D3D11` 的主体墨迹均为 5–18 行。装机实例 PID 15948 的可见悬浮窗实测 1272×25、DPI 120；隔离诊断无裁切，空帧可隐藏。全量测试 144 通过 / 2 个原有 PresentMon 资源失败 / 1 忽略。
- 构建与安装版 SHA-256 `EA90B551A06C6ADE76B950DB2F49974555903466C4BA44121DC881B99B04DFA0`，用户设置哈希未变。旧版回滚备份为 `nanostat-native.exe.bak-20261202-unified-7A4ECC8C`。

### 2026-12-02：单一系统粗体（当前安装版）

用户实拍显示上一版虽量得对齐，视觉仍比便携版细。按同内容对照采用 B：一个系统粗体 HFONT、一个字号和基线，取消中文光学校准，不引入内置字体。125% / 14 逻辑 px 的行盒仍是 25 物理 px，窗口诊断无裁切。构建 `7EE5D4ED4881…` 已装机重启，用户设置未变。
