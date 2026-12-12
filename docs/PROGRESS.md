# NanoStat 开发进展

> 本文记录截至 2026-11-25 11:59（UTC+08:00）的界面、构建与实际安装状态。
> 版本 1.5.1，本轮主题续作已更新到日常安装版、未发布。README 中的「本版本完成与未完成」一节早于本轮改动，口径已过时，以本文为准。

## 一、本轮已完成

### 1. 字段间距可调（新增设置项）

| 层 | 改动 |
|---|---|
| `src-tauri/src/hardware/types.rs` | 新增 `item_gap: u8`，`#[serde(default = "default_item_gap")]` 缺省 10；`STYLE_VERSION` 3 → 4，迁移回填 10 |
| `src/types/hardware.ts` | `MonitorSettings.item_gap: number` |
| `src/utils/monitorSettings.ts` | 默认值 `item_gap: 10` |
| `src/components/MonitorBar.tsx` | 注入 `--panel-gap` |
| `src/styles/monitor-bar.css` | 四处硬编码 `gap: 10px`（panel/row/block/seg）改为 `var(--panel-gap, 10px)`，预览 `row-gap` 一并替换 |
| `SettingsDialog.tsx` | 「文字大小」下方新增「字段间距」滑杆 0–20px |

一个滑杆控制全部间距：标签↔数值、指标↔指标、行↔行、整条内边距。

### 2. 游戏内监控页重排

- 预览画布：`aspect-ratio: 16/9` 反推高度会撑破视口，改为 `height: clamp(190px, 30vh, 300px)`
- 「游戏画面」标签与 OSD 叠在一起（同为 absolute top），拆成 `canvas-topline` 顶栏 + `canvas-stage` 舞台两层
- 「数据可信度」：原两张 120px 空态卡片压缩成标题行右侧一行文字，`status-line`，未归因时转琥珀色
- 删除底部黄色提示条（与关于页「数据边界」重复）
- 「当前配置」摘要由四格扩到五格，补 `字段间距`

### 3. 主页配置格可编辑

五个格子（显示位置 / 字号 / 字段间距 / 背景不透明度 / 采样刷新）点击就地展开编辑器，不再需要开设置弹窗。

- 位置：3×3 小九宫格，中心虚线不可选
- 数值项：`−` / 值 / `+` 步进器，范围与设置页滑杆一致（字号 10–20、间距 0–20、不透明度 20–100）
- 采样刷新：500/1000/2000/5000 四档胶囊
- 写入走 250ms 防抖 + 顺序队列，失败显示红色 `保存失败：…`，不静默

### 4. 显示项胶囊可点开关

- 胶囊改为 `<button role="switch">`，点击切换 `display_items[key]`
- `is-on` 态用 accent 描边 + 浅底
- 顺序**读取用户保存的 `item_order`**（曾误写 `resolveItemOrder([])` 导致退回默认顺序）
- 自动跟随 FG 的项（`fg_type`）不参与手动开关

### 5. 关于页已删除

用户判定其信息量撑不起单独一页。已删除：

- `src/pages/AboutPage.tsx` 整个文件
- `App.tsx` 的 about 路由与 `pageTitles` 条目
- `Sidebar.tsx` 的 about 导航项、底部「应用」分组，`NavItem` 收窄为 `hardware | monitor`
- `globals.css` 的 `.about-*` / `.capability-*` / `.boundary-*` 全部样式（−54 行）
- `api/hardware.ts` 的 `getAppPaths` 与 `AppPaths`
- `lib.rs` 的 `get_app_paths` 命令与 `AppPaths` 结构
- 测试中 6 条关于页断言

净减 265 行。更新入口保留在标题栏图标。

### 6. 开发工具链修复

本项目 `lhm-bridge` 使用 NativeAOT 发布，需要 MSVC 链接器，本机原缺失。

- 装入 VS Build Tools 2022 至 `D:\VSBuildTools`，仅含三组件：
  `Microsoft.VisualStudio.Workload.VCTools`、`Microsoft.VisualStudio.Component.VC.Tools.x86.x64`、`Microsoft.Windows.SDK.BuildTools`
- 验证结果：`link.exe` 14.44.35207 在 `bin\Hostx64\x64\`；Windows SDK 10.0.26100.0 与 10.0.22621.0 在 `C:\Program Files (x86)\Windows Kits\10\Lib\`
- **注意**：Windows SDK 不落在 `--installPath` 下，固定装到系统 Common 目录。曾因只查 `D:\VSBuildTools\Windows Kits` 而误判「SDK 未装」，导致多装一份 10.0.22621.0（约 1 GB，现为冗余，保留未删）
- 真实验证方式：清空 `lhm-bridge\bin\Release\net8.0\win-x64\native\` 后重新 publish，观察 `Generating native code`、`obj` 下生成 `.obj`、产物时间戳与哈希变化。单纯 `-t:Rebuild` 或缓存命中都不会触发 AOT 编译，容易被误认为「链接器可用」

### 7. 安装包可生成

`npx tauri build` 已能出 NSIS 安装包：

```
src-tauri/target/release/bundle/nsis/NanoStat_1.5.1_x64-setup.exe
8.42 MB（10:30:43 那次构建）
```

静默安装验证通过（`/S`，退出码 0），装入 `%LOCALAPPDATA%\NanoStat`，含 `lhm-bridge.exe` 与 `tools\PresentMon-2.6.0-x64.exe`。

### 8. git 基线已建立

```
9a66ae1  删除关于页
5b25665  关于页重做，并建立 git 基线
df04976  baseline: NanoStat 1.5.1 源码基线
```

`.gitignore` 补充排除：`src-tauri/target/`（约 14 GB）、`.checkpoint/`、`releases/`、`portable/`、`NanoStat_*_x64-portable/` 及其 zip、`*.etl`。

## 二、标题栏主题续作（已测试、已构建、已更新安装版）

**截至 2026-11-25 11:59（UTC+08:00），日常安装版已替换并启动，标题栏三态循环已在该实例实测；代码尚未提交、尚未发布。**

- 单图标循环切换：深色 → 浅色 → 跟随系统；图标为 Moon / Sun / Laptop，提示当前档位与下一档。
- 标题栏与设置页共用 ThemeProvider，选择任一入口立即同步；system 模式保留用户选择，系统变色只影响实际颜色。
- 修复损坏/历史主题值导致标题栏读取图标时崩溃的问题；非法值或存储不可读时回退深色。
- 主题写入失败时本次切换仍生效，但两个入口明确显示「主题保存失败，当前切换仅本次生效。」；成功重试会清除提示。

代码：[标题栏](<D:/dev/nano-stat/src/components/TitleBar.tsx>)、[主题状态](<D:/dev/nano-stat/src/hooks/useTheme.tsx>)、[设置页](<D:/dev/nano-stat/src/components/SettingsDialog.tsx>)、[新增主题回归](<D:/dev/nano-stat/scripts/test-theme.mjs>)。

### 本轮验证

| 验证 | 实际结果 |
|---|---|
| `npm test` | 原有 137 项、设置保存事务回归、新增 56 项主题回归全部通过 |
| `npm run build` | TypeScript 与 Vite 生产构建通过 |
| `cargo test --manifest-path src-tauri/Cargo.toml --lib` | 71 项通过 |
| `npm run tauri -- build --bundles nsis` | x64 主程序与 NSIS 安装包生成成功 |
| `npm run test:bridge` | 新发布桥的 11 项 JSON 通信契约通过，`--once` 退出码 0 |
| 独立 Chromium 生产界面 | 留存 18 个检查点：循环、键盘 Enter、设置双向同步、系统深浅色、刷新持久化、损坏值恢复、写入失败与重试 |
| 日常安装版更新 | 使用 `/S /UPDATE /D=…`，退出码 0；程序及桥/采集器/许可证哈希与本轮构建一致 |
| 安装版原生标题栏 | PID 22156：跟随系统 → 深色 → 浅色 → 跟随系统，名称及下一档提示逐次核对通过 |
| 安装版原生设置页 | 读回「跟随系统」为选中项；验收弹窗已关闭，恢复验收前主题，监控配置哈希未变化 |

证据：[浏览器检查点](<D:/dev/nano-stat/.checkpoint/theme-switch-20261125-side-16813cef/browser-results.json>)、[安装结果](<D:/dev/nano-stat/.checkpoint/installed-theme-20261125-1135-side-16813cef/install-result.json>)、[原生三态循环](<D:/dev/nano-stat/.checkpoint/installed-theme-20261125-1135-side-16813cef/native-cycle.json>)、[原生验收范围](<D:/dev/nano-stat/.checkpoint/installed-theme-20261125-1135-side-16813cef/native-ui-result.json>)。独立浏览器及预览服务已关闭；日常安装程序保持运行。

### 本轮制品、安装及边界

- 主题续作安装包 `NanoStat_1.5.1_theme-switch_20261125_x64-setup.exe`：8,837,783 字节；仍标记版本 1.5.1，已安装、未发布。
- 原生验收运行的是日常安装程序（`%LOCALAPPDATA%\NanoStat\nanostat.exe`），而不是开发目录里的构建。验收实例 PID 22156，2026-11-25 11:45（UTC+08:00）启动；该进程号仅是当时记录，后续操作必须重新核对实际实例。
- 构建元数据记录安装时间和 SHA-256；安装包为 `408241DFDF3664A6FD0614A2823A663B466CA05518A71BFDED2BEA9609EF5A11`，已安装主程序为 `21A9EC3521C515578AFC47B566704154E56BFD907F0291AF092E3B656233ADF4`。
- [安装前备份](<D:/dev/nano-stat/.checkpoint/installed-theme-20261125-1135-side-16813cef/>)包含旧程序、资源、监控配置及主题 Local Storage；副本已逐项核对哈希。监控配置与验收前主题选择保留。
- 旧实例的退出请求只关掉窗口，进程及采集会话仍在运行。安装前已定向清理其自有会话并结束该实例；未批量停止其他程序、游戏或采集会话，也未改动驱动/SDK。
- 原生设置单选框的反向点击自动化未单独验证：UIA 的可见性判定报告 `live hidden state unavailable`，两次点击均未派发。不能记作原生反向点击通过，也不能据此认定真实鼠标交互失败；浏览器下的双向同步已有验证。
- 普通浏览器没有 Tauri IPC，其结果只证明主题 DOM 与交互。原生标题栏验收不等于游戏 FPS、FG 或全部传感器验收。
- LHM NativeAOT 的裁剪/WMI 兼容警告仍在。桥通信通过不代表全部传感器或存储设备兼容路径都已覆盖。

## 三、已知事实与数据边界

以下结论有实测依据，改动相关代码前请先读这一节。

### 帧生成（FG）无法从外部观测

- **原始帧（帧生成前渲染帧率）不可观测。** 需要进程内 injection 才能拿到。
- GamePP 能显示 `实际帧 / 生成帧`，是因为它注入游戏进程（`InjectHelper_x64.exe`、`GPP64.dll`、`GPP_VKLayer64.dll`），钩住 DLSS/FSR/XeSS 的 FG API。不是外部观测。
- PresentMon 的 `FrameType` 列需要 Intel-PresentMon provider instrumentation，否则恒为 `Application`。绝区零实测：开帧率锁 602 帧全 `Application`；解锁后 1001 帧全 `Application`（fps 59.66 → 79.61）。
- 因此 **「实际帧」「原始帧时间」「帧时间」已整组从 OSD 删除**。不要重新加回，除非改为注入方案并接受反作弊风险。
- 模块存在 ≠ FG 生效。绝区零同时加载 `amd_fidelityfx_framegeneration_dx12.dll` 与 `libxess_fg.dll`，切到 DLSS FG 后加载 `nvngx_dlss.dll`，但**不加载** `nvngx_dlssg.dll` / `sl.dlss_g.dll`。按模块名判断 FG 技术不可靠。

### 采集来源

- `display_source` 两个取值：`presentmon-surface`（显示面归因）、`presentmon-swapchain`（交换链归因）。决定该 FPS 能否当作游戏上屏帧率使用。
- `presentmon.rs` 在 `data.ambiguous` 时置 `status = "ambiguous"`，有 FPS 但无显示面时归为交换链。
- 采集器状态码：`idle` / `waiting` / `ambiguous` / `active` / `unavailable` / `preview`。界面需翻译，未知值不擅自美化。

### 硬件桥

`lhm-bridge` 通过 LibreHardwareMonitor 读温度，`--once` 模式输出一行 JSON 后退出，契约：

- 退出码 `0` 正常 / `1` 初始化失败 / `2` PawnIO 驱动未装
- 缺驱动时输出 `{"error":"PAWNIO_NOT_INSTALLED"}` 到 stdout
- JSON 字段：`cpu_temp` / `gpu_temp` / `mb_temp` / `cpu_power` / `igpu_power` / `timestamp`，任一可为 `null` 但键必须存在

`npm run test:bridge` 专门验证这条通路（11 项断言）。改动桥的发布方式（如 AOT → 自包含单文件）后必须先跑它。

## 四、项目原则

1. **fail-closed**：拿不到可信数据就不显示，不推测、不推算、不用相邻窗口数据顶替。
2. **不发布可疑 FPS**：`raw_frame_source` 不是 FG 前引擎标记时，按 FG 状态门控。
3. **颜色与间距必须可溯源**：OSD 配色来自游戏加加实测 RGB，写在 `monitorColors.ts`；不要凭审美改。
4. **设置写入失败必须可见**：不静默吞异常。
5. **交付要落到主人实际使用的安装版**：主人日常运行的是已安装程序。更新不能只停在源码或开发制品；说明替换影响、备份程序与配置后，更新安装版并在该实例验收。

## 五、测试

```powershell
npm test                 # 原有 137 项 + 保存事务 + 56 项主题（SSR / 受控 hooks）
npm run test:bridge      # 11 项：桥通信（需要管理员权限）
npm run build            # 类型检查与前端生产构建
cargo test --manifest-path src-tauri/Cargo.toml --lib # 71 项 Rust 库测试
npm run tauri -- build --bundles nsis # 生成安装包，不安装
```

测试里有多条防回归断言，改相关代码时会失败，属正常保护：

- `胶囊顺序不退回默认`：禁止再出现 `resolveItemOrder([])`
- `手动开关排除自动项`：`fg_type` 不得出现在手动开关里
- `间距不再散落硬编码`：CSS 中不得再出现 `gap: 10px;`
- `预览画布不再用16:9反推`
- `空态卡片已移除`：`status-tile` 不得复活

## 六、待办

- [x] 标题栏主题按钮：补回归、修复坏配置/写入错误、生产构建及真实浏览器验收
- [x] 备份并更新日常安装版，启动并核对原生标题栏三态循环及设置当前选择
- [ ] 原生设置单选框的反向点击自动化待补：UIA 可见性判定超时，两次点击均未派发；浏览器双向同步已通过
- [ ] `README.md` / `README-zh.md` 的「本版本完成与未完成」仍按旧版帧率口径描述，需重写
- [ ] `git config user.name` 为 `Hui`，`package.json` author 与 LICENSE 为 `Evan Lau`，需确认是否统一
- [ ] Windows SDK `10.0.22621.0` 冗余约 1 GB，保留未删（删除有误伤 MSVC 链风险）
- [ ] `src/components/SettingsDialog.tsx` 仍列出 `fps_raw` 兼容字段，OSD 中已无对应项
