# NanoStat · 无 WebView2 原生界面对照版

独立 **Slint 1.19.1 + Rust + Win32 OSD** 本地验证版。按原 WebView 版的结构、配色与布局移植，不是简化仪表盘；原来的 Tauri/WebView2 安装、源码和配置不被替换。

## 已移植范围

- 无边框标题栏、拖动、最小化/最大化/隐藏到原生托盘、可折叠侧栏。
- 硬件总览：设备档案、复制、手动刷新、CPU/GPU 数字与 60 点单调曲线、内存/磁盘/网络卡、缺测及错误态。
- 游戏监控：布局预览、数据可信度、五项内联配置、位置九宫格、显示项开关。
- 设置弹窗：滚动传感器表、五行分配、上下排序与拖拽回调、字号/间距/背景不透明度滑杆、刷新周期、三态主题。
- 深色 → 浅色 → 跟随系统循环，设置页同步；缺失/无效偏好默认深色。保存失败会显示错误，不静默覆盖旧文件。
- 真实硬件与游戏指标沿用原 Rust 采集。帧生成类型使用 PresentMon 对当前游戏进程近期显示帧的明确标记（Intel XeSS-FG、AMD AFMF）；没有标记、标记冲突或过期时不显示。配置、DLL 和帧率变化都不作为生效证据。
- Win32 分层浮层：八个位置贴紧游戏画面边缘；取不到窗口时按主屏摆放。背景透明度与文字分离，浮层置顶、鼠标穿透、不激活、无注入。预览示例帧率只在预览里，绝不送入真实 OSD。
- 同一行的字段按可见字形中线对齐。背景上下沿贴着实际字形，不额外留白；调字号时，行高随文字一起变化，面板仍贴着窗口。

## 运行

将便携包**完整解压到独立目录**，运行 `nanostat-native-prototype.exe`。同目录的 LHM 桥、两个 helper DLL 与 `tools` 必须保留，不能只复制主程序。

- 默认配置：`%LOCALAPPDATA%\NanoStatNativePrototype\settings.json`。
- 默认主题：同目录 `ui-preferences.json`。不读取或写入原版 Roaming NanoStat 配置。
- 开发/验收时始终显式传入本原型目录内的 `--state-dir`，避免污染日常状态。
- 顶部关闭按钮隐藏主窗口，程序仍采集；托盘“显示主窗口”恢复，“退出”真正结束。
- F1 或托盘“界面引擎”显示官方 AboutSlint。
- 设置页支持 Home/End、PageUp/PageDown 滚动、Esc 关闭，按钮 Enter/Space、滑杆方向键；完整键盘焦点体验仍见差异清单。

普通权限可显示基础数据；高级温度/功耗/ETW 仍取决于现有驱动、PawnIO 与权限。本程序不安装驱动、不发 UAC、不改系统主题。Femtovg 需要可用 OpenGL 驱动。

## 构建及验证

从原仓库根目录运行；源码构建要求本目录旁保留原采集源，生成器只在本原型的 `OUT_DIR` 产生适配，不改原 Rust 文件。

```powershell
cargo build --release --locked --manifest-path native-prototype/Cargo.toml
cargo test --release --locked --manifest-path native-prototype/Cargo.toml -- --test-threads=1

# 真实 UIA、保存/刷新/排序/分行/主题、进程树：
.\native-prototype\scripts\verify-parity-ui.ps1 -Name 新的证据目录名

# 目录被本测试普通文件阻塞时的可见错误与回滚：
.\native-prototype\scripts\verify-failure-ui.ps1 -Evidence .\.runtime\新的失败证据目录

# 无输入的 Win32 生命周期 smoke：
cargo test --release --locked --manifest-path native-prototype/Cargo.toml osd::win32::tests::no_input_native_lifecycle_smoke -- --ignored --exact --nocapture --test-threads=1
```

`--show-osd` 只临时开启本次运行的真实浮层，不把开启状态写入配置；`--hardware-only` 禁用本实例游戏采集；`--auto-close 1..3600` 为验收自动退出。诊断模式 `--diagnose --osd-smoke` 会在明确传入的测试目录执行配置往返。

### 字体与打包

**界面跟随系统，OSD 随包内嵌。**

- Slint 界面：读取操作系统当前的消息字体，`SystemParametersInfoW(SPI_GETNONCLIENTMETRICS)` 取 `lfMessageFont` 的族名，经 `Theme.ui-font` 交给 Slint。族名不硬编码，只在查询失败时退回 `Segoe UI`。你在系统里换了默认字体，界面下次启动就会跟着换。
- OSD 悬浮层：`include_bytes!` 内嵌 `ui/fonts/nanostat-sans-bold.ttf`，启动时 `AddFontMemResourceEx` 注册，GDI 以族名 **`NanoStat Sans Native`** 建 HFONT。这是 Noto Sans SC 700 子集（207 glyph / 171 cmap，SIL OFL 1.1），与便携版（WebView2）OSD 的 `'NanoStat Sans'` **同族同字形**，因此原生版与便携版的 OSD 外观一致。

为什么要内嵌：便携版 OSD 用 CSS 指定 `'NanoStat Sans'`（Noto Sans SC），原生版若退回系统消息字体（常见为 Microsoft YaHei UI），两边的字形、字宽、字面高度都不同，同一串 `渲染模式 D3D11` 会看起来「不是同一个东西」。

`GetTextFaceW` 校验：GDI 遇到不可用族**不报错而是静默替换**，所以创建 HFONT 后要读回实际族名并比对；被替换就销毁该 HFONT 退回系统消息字体。诊断 JSON 的 `font_face` 字段因此始终是真实绘制族。回归测试：`bundled_osd_face_is_registered_for_the_whole_process`、`created_face_probe_rejects_substituted_families`。

`scripts/build-osd-font.py` 负责重写该字体的标准 `name` 表（ID 1/2/3/4/5/6/16/17）——缺这些记录时 `AddFontMemResourceEx` 会返回空句柄且 `GetLastError() == ERROR_SUCCESS`，静默失败。它只动 `name` 表，字形、度量、cmap 原样保留。

```powershell
# 打包：先校验交互回归、失败路径与 OSD 证据都是 passed，缺一项即中止
.\native-prototype\scripts\package-native.ps1 -Name 新的包名
```

## 不是“像素完全相同”的声明

已按同样 **1380×800 逻辑尺寸、125% DPI** 对照三页。同尺寸像素比对显示约 8.6%–9.1% 的像素有明显差异（RMSE 23.6–25.8），差分图集中在真实数据不同、字形栅格化、2px 取景偏移和个别徽章位置——**结构一致但并非逐像素相同**。OSD 背景的 3px 圆角已按原版实现，并用成对截图证明四个角透明、角内被压暗。详细证据与未验项见[验收报告](<VERIFICATION.md>)，不会用截图相似度伪造“100%”。

明确边界：原生更新通道尚未发布，更新弹窗只说明隔离；不调用原 WebView 更新器覆盖自身。独占全屏、跨屏连续 DPI 切换、所有显卡/驱动环境、完整键盘焦点圈与物理拖拽体验仍需专项验收。便携运行不依赖源码或 WebView2，但不是正式安装器/正式发行。

## 实现入口

- [主窗口与托盘](<ui/main.slint>)、[共用样式与预览](<ui/common.slint>)。
- [硬件页](<ui/hardware.slint>)、[监控页](<ui/monitor.slint>)、[设置弹窗](<ui/settings-dialog.slint>)。
- [状态与生命周期接线](<src/app.rs>)、[真实数据桥接](<src/ui_bridge.rs>)、[主题/剪贴板](<src/native_ui.rs>)。
- [独立 Win32 OSD](<src/osd.rs>)、[配置事务](<src/settings.rs>)、[展示/FG 门控](<src/presentation.rs>)。
- [只读采集生成器](<build-support.rs>)、[采集启动与清理](<src/collector.rs>)。
- [组件与许可边界](<NOTICE.md>)。
