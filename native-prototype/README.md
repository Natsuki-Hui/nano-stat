# NanoStat 原生开发基线

**Rust + Slint 1.19.1 + Win32 OSD**。本目录仍是既有原生 crate，版本保留 1.5.9；不重新引入 WebView2，不拆 Workspace，不更改默认状态目录。Bun 只用于仓库开发检查，不进入产品运行包。

> 2026-12-22：当前 **1.5.9 r157** 软件渲染构建已完成源码回归：外观与位置支持「显示范围」选择（仅游戏 / 游戏+桌面 / 全部窗口）；只有真正覆盖整屏的非最大化全屏游戏才贴靠顶部，桌面与所有非游戏软件/应用（含 NanoStat 自身窗口、窗口化游戏、最大化窗口与 Tauri 窗口类）都锚定当前可见应用窗口客户区顶部居中并留 16px 逻辑边距；打开托盘溢出、开始菜单、任务视图等系统壳层浮窗时，OSD 继续锚定浮窗后方仍在显示的应用窗口并留在窗口内顶部居中，不缩进托盘弹窗也不跳到屏幕顶端贴边；纯桌面无应用窗口时才按屏幕顶部居中留 16px。最终回归为 212 个主测试通过、3 个既有 ignored，另有 12 / 5 / 11 三组集成测试通过；资产门禁 `verify:assets` 通过，`release = "license-cleared"`。安装包未签名，SmartScreen 可能提示未知发布者。旧 [VERIFICATION.md](<VERIFICATION.md>) 是历史记录，不为当前候选背书；发行材料见 [清关记录](../docs/RELEASE-LICENSE-CLEARANCE.md) 与 [发布流程](../docs/RELEASE.md)。

## 当前实现与限制

- 硬件总览、采集缺测降级、布局预览、真实 Win32 OSD、持久化、三态主题和原生托盘沿用现有实现。
- 监控页面采用 [内联设置与芯片布局](<ui/monitor.slint>)；旧设置弹窗已经移除，不为旧测试恢复旧界面。
- 预览数字不送入真实 OSD；PID Present 不是 FG 前原始引擎帧。帧生成类型优先取目标进程近期明确的逐帧标记；DLSS/FSR 等没有逐帧标记时，仅采用已知模组配置中明确开启的技术选择（如绝区零 `dlssg_sm86.ini`），不依据倍数或仅凭 DLL 猜测。
- OSD 非注入、鼠标穿透、不主动激活；不承诺所有独占全屏环境可见。跨屏混合 DPI 必须有实际设备与证据。
- 顶部关闭是隐藏，托盘退出才是结束；源码测试不能替代实际退出和 ETW 清理验收。
- 字体运行选择、保留编译输入及许可边界见 [NOTICE](<NOTICE.md>)；不宣称与旧 WebView 版字形逐像素一致。

## 构建与不启动产品的回归

从仓库根运行，需要 Windows x64 MSVC Rust 工具链、已有 C++ 构建工具与 Windows SDK：

```powershell
cargo build --release --locked --manifest-path native-prototype/Cargo.toml
cargo test --release --locked --manifest-path native-prototype/Cargo.toml

bun install --ignore-scripts --frozen-lockfile
bun run typecheck
bun test tools/tests
bun run verify:assets
```

缓存齐全时可给 Cargo 加 `--offline`。构建脚本严格检查 `rc.exe`、图标、版本和管理员/DPI manifest；缺失或资源编译失败会终止构建，不再只是告警。构建输出位于本目录的 `target/release`。

本轮锁定回归（R157，源码基线 `f73e5e8`）：主测试 **212 通过、3 ignored**，另有集成测试 12 / 5 / 11 全部通过；`bun run verify:assets` 通过并输出 `release = "license-cleared"`。三个 ignored 是既有性能用例和会创建 HWND 的生命周期 smoke，未擅自启用。发行可执行文件 16,317,440 字节，SHA-256 `AEA44EF6D238295CAB560B86A4417F6F666BC80BB58238B7CEB4B2400F7169AC`；输入哈希、命令和许可清关见 [RELEASE-LICENSE-CLEARANCE.md](../docs/RELEASE-LICENSE-CLEARANCE.md)。

## 启动与资源合同

主程序始终要求管理员，可能出现 UAC；不会绕过 UAC 或自动安装驱动。安装器会检测 PawnIO，未安装时在安装结束时提示需要先安装 PawnIO 才能正常读取温度与功耗，但不会自动安装。界面使用 Slint 软件渲染器（`renderer-software`），不依赖 OpenGL/Femtovg。真实验收及前台操作须先获得明确授权，详细步骤见 [当前验收合同](<../docs/NATIVE-ACCEPTANCE.md>)。

- 默认配置目录仍为 `%LOCALAPPDATA%\NanoStatNativePrototype`；不导入或覆盖旧版设置。
- 开发验收必须显式指定绝对 `--resource-dir`、独占 `--state-dir` 和日志路径。资源根与状态目录不是同一个概念。
- 不传资源根时只查 EXE 同级，不回退编译机源码绝对路径。
- 桥只解析资源目录平铺的 `lhm-bridge.exe`；PresentMon 固定为 `tools/PresentMon-2.6.0-x64.exe`。诊断 publish 目录不会自动优先于保全桥。
- `--hardware-only` 禁用游戏采集和旧 ETW 回收，但仍启动硬件桥，可能调用已安装驱动；不是无副作用的静态测试。
- `--show-osd` 临时显示真实 OSD，不把开启状态写入配置；不能拿示例预览当其输出。
- `--diagnose`/`--osd-smoke` 与正常 UI 运行不同；诊断结果需收集 stdout/stderr，不把未写入的 trace 当证据。

## 验收、打包与回滚

- [当前验收合同](<../docs/NATIVE-ACCEPTANCE.md>)覆盖 17 个必需项；缺权限、设备或可靠数据时记 blocked，不改成 passed。
- [安装脚本](<installer/NanoStat.iss>)与 [打包脚本](<scripts/build-installer.ps1>)从准备好的载荷生成当前正式安装包：安装器先卸载旧原生版、保留用户配置，再安装到 `%LOCALAPPDATA%\NanoStatNative`，且只在结束时提示 PawnIO；完整步骤见 [发布流程](<../docs/RELEASE.md>)。
- [证据门禁](<../tools/evidence.ts>)绑定干净 revision、所有 tracked 输入、工具、候选 payload、运行路径、逐项结果和完整清理；验证文件集合、哈希以及链接隔离。
- [历史便携打包入口](<scripts/package-native.ps1>)按显式候选和报告工作；默认只验证，创建归档需显式 `-CreateArchive`。不构建新 EXE，不用旧报告替新候选背书。
- [旧 UI 弹窗测试](<scripts/verify-parity-ui.ps1>)和 [旧覆盖安装器](<scripts/install-native.ps1>)已加拒绝执行保护；实现保留用于审计，不能作为现行验收或安装入口。
- 其余历史交互脚本也必须先检查与当前控件、资源参数和证据格式是否对应，不能批量直接运行。
- 日常安装、程序切换与配置回滚另行授权；先备份、旁路版本目录，再切换，禁止逐文件覆盖运行中的程序。详见 [迁移与回滚记录](<../docs/MIGRATION.md>)。

## 实现与来源

- [主窗口](<ui/main.slint>)、[硬件页](<ui/hardware.slint>)、[监控页](<ui/monitor.slint>)、[AboutSlint 页面](<ui/about.slint>)。
- [状态接线](<src/app.rs>)、[数据桥接](<src/ui_bridge.rs>)、[主题](<src/native_ui.rs>)、[配置保护](<src/settings.rs>)。
- [Win32 OSD](<src/osd.rs>)、[展示/FG 门控](<src/presentation.rs>)、[采集启动与清理](<src/collector.rs>)、[ETW 回收](<src/etw_reap.rs>)。
- [构建适配器](<build-support.rs>)、[Windows 资源门禁](<windows_resources.rs>)、[桥源码恢复与依赖锁边界](<../native/app/lhm-bridge/SOURCE-PROVENANCE.md>)。
