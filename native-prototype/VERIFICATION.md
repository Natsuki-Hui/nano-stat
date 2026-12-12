# 原生验证版验收报告（r11）

所有数字都来自本机实际命令与产物；日志、截图、结果 JSON 都在 `.runtime/ui-parity/` 与 `dist/` 内。未验证的事项单列在最后一节。

> **2026-12-02 OSD 字体高度专项增补**
>
> 当前工作版 release 为 17,329,664 字节，SHA-256 `E83A82065EE11569C5CEB116E490AD0CAAF08B5357258C56F1DFF97CEF408C53`，已替换安装目录 `%LOCALAPPDATA%\NanoStatNative\nanostat-native.exe` 并核对哈希一致。125% DPI、`font_size=12` 下，旧安装版的中文标签墨高为 14 px、数字为 11 px；当前 release 的中文标签与数字墨高均为 11 px。证据与 1 px 基线说明见 [OSD 实测记录](<notes/osd.md>)。
>
> 下方 r11 的交互回归、差分与二进制表属于 2026-11-26 的历史基线，不代表已在该新二进制上重跑。

## 结论

**Slint + Rust + 独立 Win32 GDI OSD 的原生界面可运行、可交互、可持久化，主窗口与 OSD 都不使用 WebView2；字体跟随系统默认设置；窗口按屏幕可用区域自适应并居中打开。** 这是一份独立验证版，不是正式发布，也不替换原 WebView2 安装。

| 项目 | 值 |
|---|---|
| 主程序 | `target\release\nanostat-native-prototype.exe` |
| 大小 | 17,822,208 字节 |
| SHA-256 | `F6C689627037E2F03ADA0A02835AE83E6F16BF0934ACF65CA88B69B040334FBB` |
| 技术栈 | Slint 1.19.1 / Winit / Femtovg + Rust 1.99.1 + Win32 GDI |
| 便携包 | `dist\NanoStat-native-ui-parity-20261126-r11-win-x64.zip` |

## 本轮完成的三项

### 1. 适配常见屏幕与分辨率

主窗口不再假设屏幕足够大，启动时按**主显示器可用区域**（已扣任务栏）决定尺寸：

| 环节 | 实现 |
|---|---|
| 取工作区 | [primary_work_area](<src/native_ui.rs>) 用 `EnumDisplayMonitors` + `MONITORINFOF_PRIMARY` 读 `rcWork` |
| 定尺寸 | [app.rs](<src/app.rs>) 里的 `fit` 闭包：优先 1380×800，放不下按工作区收缩，下限 960×600，四周各留 8px |
| 下限 | [main.slint](<ui/main.slint>) `min-width: 960px; min-height: 600px`，与 1366×768 笔记本扣掉任务栏后的 1093×614 相容 |

布局断点全部以**窗口总宽**为准（含侧栏），在 1390px 与 1180px 两处切换：侧栏 218→202→190px，卡片间距 20→14px，右列从双列并排改为单列堆叠。

实测覆盖（逻辑像素）：

| 尺寸 | 对应屏幕 | 结果 |
|---|---|---|
| 1536×832、1380×800 | 1920×1080 / 2K | 双列布局，无溢出 |
| 1280×693 | 1440×900 | 双列布局，无溢出 |
| 1093×614 | 1366×768 | 转单列堆叠，无横向溢出 |
| 1000×700、960×600 | 最小窗口 | 单列堆叠，滚动正常 |

### 2. 打开即屏幕居中

`show()` 返回时后端还没完成布局，`size()` 仍报最小值，直接居中会偏到右下角。改为 `show()` 之后经 120ms `Timer::single_shot` 再按 [primary_monitor_rect](<src/native_ui.rs>) 居中：实测窗口左上角 `x=97, y=40`，理论值 `97.5, 40`。

### 3. 关于页

侧栏新增第三项「关于 / 版本与许可」，标题栏、托盘菜单「关于」与 `F1` 打开同一页（[about.slint](<ui/about.slint>)）。内容为产品事实、作者（原作者 `Evan Lau（Chunyu33）`、本项目 `Hui（Natsuki-Hui）`）、界面引擎与第三方组件；无赞助/捐赠内容。

Slint Royalty-free 2.0 §2(a) 要求 `AboutSlint` 出现在可从顶层导航进入的「关于」界面——侧栏入口 + 托盘菜单 + F1 三者共同满足，回归脚本逐项断言。

## 窄窗口下修掉的两处真实布局缺陷

截图巡检发现、并已修复：

| 位置 | 症状 | 修法 |
|---|---|---|
| 网络卡片标题 | 卡片宽 ≤1220px 时，右侧「下载/上传」两张速率卡压到标题上 | 标题宽度按卡片宽度在 298px 与 150px 之间切换；宽卡片仍用 298px，默认 1380×800 渲染不变 |
| 处理器卡片指标行 | 卡片窄于 380px 时，「核心数/线程数/频率」三项挤成一行放不下 | 改为两行（前两项一行、频率单独一行），图表高度从 80px 让到 48px |

两处都用宽度阈值门控，默认尺寸下的渲染路径未被改动。

## 清理无效代码

编译警告共 22 个，其中只有 3 个属于本项目代码，已全部删除：

| 删除的函数 | 位置 |
|---|---|
| `optional_number` | `presentation.rs` |
| `collector_status` | `presentation.rs` |
| `refresh_index` | `settings.rs` |

删除前确认无调用点与测试依赖。其余 19 个警告位于父仓库源（`etw_sessions.rs`、`fps.rs`、`presentmon.rs`）或构建生成的 `OUT_DIR` 代码，不属于本任务可改范围。

## 实际验证

| 项目 | 命令 / 证据 | 结果 |
|---|---|---|
| 发布构建 | `cargo build --release --locked` | 退出 0 |
| 完整 Rust 回归 | `cargo test --release --locked -j 4 -- --test-threads=1` | **130 passed, 0 failed, 1 ignored** |
| 界面交互回归 | [interaction-r18/result.json](<.runtime/ui-parity/interaction-r18/result.json>) | **19 项全通过**，`executable_sha256` 与本报告一致 |
| 保存失败回滚 | [failure-r15/result.json](<.runtime/ui-parity/failure-r15/result.json>) | **通过**，`enabled_rolled_back=True`、`sentinel_preserved=True` |
| 便携自检 + OSD smoke | `--diagnose --osd-smoke`（[diag-r14.json](<.runtime/diag-r14.json>)） | 退出 0 |
| 分辨率巡检截图 | [size-probe/inline-3](<.runtime/size-probe/inline-3>)、[inline-4](<.runtime/size-probe/inline-4>)、[inline-5](<.runtime/size-probe/inline-5>) | 见上表 |
| 截图对照 | [parity-diff-r12.json](<.runtime/ui-parity/parity-diff-r12.json>) | 见下 |

便携自检关键字段：

```text
bridge_started          = true
presentmon_configured   = true
osd_shutdown_confirmed  = true
collector_cleanup_error = null
font_face               = Microsoft YaHei UI
settings_round_trip     = true
mouse_passthrough       = true   no_activate = true   topmost = true   layered = true
foreground_unchanged    = true   clipped = false
```

### 交互回归覆盖（interaction-r18，19 项）

侧栏折叠/展开、传感器换行与过滤、字号/间距/不透明度滑杆持久化、显示开关持久化、行分配持久化、可见项排序持久化、刷新后保持已提交设置、标题栏三态主题循环、重开弹窗后 `End` 键仍可见、Esc 关闭弹窗、**F1 打开关于页**、**关于页带官方 AboutSlint 归属**、**侧栏存在关于入口**、最大化/还原、**0 个浏览器子进程**、**0 个 WebView2 模块**、最小化、关闭按钮隐藏而不退出采集、隐藏后原生事件循环仍存活。

真实进程树：`nanostat-native-prototype.exe` + `lhm-bridge.exe`，无 `msedgewebview2`。

### 保存失败路径（failure-r15）

用测试自有普通文件占据 `--state-dir`：`enabled` 回滚、`保存失败：*` 可见、主题保存失败可见、保存失败后弹窗保持打开、哨兵文件 SHA-256 未变。

## 视觉对照：结构一致，但**不是**像素完全相同

同尺寸对照三页（原版物理 1727×1002，原生 1725×1000；按右下公共区域比对，阈值 >12/255）：

| 页面 | 差异像素比 | RMSE |
|---|---|---|
| 硬件总览 | 9.61% | 24.94 |
| 游戏内监控 | 8.67% | 23.63 |
| 设置弹窗 | 8.75% | 25.75 |

差分图：[home](<.runtime/ui-parity/diff-r12-home.png>)、[monitor](<.runtime/ui-parity/diff-r12-monitor.png>)、[settings](<.runtime/ui-parity/diff-r12-settings.png>)。

差异集中在可解释的几类：真实采样数据不同（两次截图不是同一时刻）、字形栅格化差异、约 2px 取景偏移、个别徽章横向位置。因此只主张**逐页结构、层级、配色、控件布局一致**，不主张像素级相同。

## 字体：OSD 随包内嵌，界面跟随系统

- Slint 界面侧：`native_ui::system_ui_font_family()` 取 `SystemParametersInfoW(SPI_GETNONCLIENTMETRICS).lfMessageFont`，经 `Theme.ui-font` 下发；`common.slint` / `main.slint` / `hardware.slint` 无硬编码族名。界面仍跟随系统消息字体。
- OSD 侧（2026-12-01 起）：内嵌 `ui/fonts/nanostat-sans-bold.ttf`，`include_bytes!` 进二进制，启动时 `AddFontMemResourceEx` 注册，`CreateFontIndirectW` 请求族名 **`NanoStat Sans Native`**。目的：与便携版（WebView2）OSD 使用同一字族 `'NanoStat Sans'`（Noto Sans SC 700，SIL OFL 1.1），字形一致。
- 该字体为 **207 glyph / 171 cmap** 子集（OSD 全部中文标签 + 可打印 ASCII + 单位符号），标准 `name` 表由 `scripts/build-osd-font.py` 生成并已校验 `standard_names=complete`。
- `GetTextFaceW` 读回实际选中族名做校验：GDI 对不可用族**静默替换**而不报错，故创建后必须探测；若内嵌族被替换，则销毁该 HFONT 并退回系统消息字体，`font_face` 诊断字段始终反映真实绘制族。回归测试 `created_face_probe_rejects_substituted_families` 用不存在的族名验证替换可被识别，`bundled_osd_face_is_registered_for_the_whole_process` 验证内嵌族可加载。

## 原版与工作区保留

- 原安装程序 `%LOCALAPPDATA%\NanoStat\nanostat.exe` SHA-256 仍是 `21A9EC3521C515578AFC47B566704154E56BFD907F0291AF092E3B656233ADF4`。
- 基线 [142 份文件](<.runtime/ui-parity/preservation-current.json>)里 141 份逐字节未变；唯一的 `docs/PROGRESS.md` 变化来自并行的主题续作，本任务未写入该路径。
- 本任务全部写入都在 `native-prototype/` 内；未运行安装器、未请求 UAC、未安装驱动、未按名称终止原版或游戏进程。

## 尚未验证 / 明确不承诺

- **独占全屏覆盖不承诺**，仅支持桌面/无边框窗口置顶叠加。
- 托盘菜单（显示主窗口 / 关于 / 退出）尚未人工点选验证，仅有脚本枚举证据。
- 拖拽排序的端到端脚本最后一次通过是 `drag-r4`；本轮改动后未重跑（源码逻辑已还原为原始实现）。
- 界面字体（消息字体）只在**启动时读取一次**；运行中改系统字体不会热更新（未验证，也未承诺）。OSD 的内嵌字体不受此影响，但它按 DPI 变化重建 HFONT 的行为仅覆盖当前单显示器配置。
- 跨显示器连续 DPI 切换未长跑；本机只有单显示器（1920×1080 @125%）。
- 键盘焦点环、拖拽手感仅脚本级回归，无逐控件人工走查。
- 二进制仍剩 1 处构建机路径（开发用资源回退，已加存在性检查）。彻底清理需改为脚本显式传 `--resource-dir`。
- 许可仅做本地可核对清单（[NOTICE.md](<NOTICE.md>)），未做完整法律审计；无安装器、无签名、无自动更新通道。
