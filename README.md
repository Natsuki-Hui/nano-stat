# NanoStat

**Windows 硬件监控工具。** 看电脑状态时打开总览；玩游戏时把 FPS、显卡温度等信息放在屏幕上，不必切出去查。

> 仓库目前提供 NanoStat 的原生版源码。它使用 Rust、Slint 和 Windows 原生接口，不需要 WebView2。项目仍在开发验证中；这里没有提供安装包或正式发行版。

## 界面预览

下面的截图用来展示页面布局。硬件读数会随电脑和运行状态变化；游戏监控页中的预览数字是示例，不代表真实游戏测量结果。

### 硬件总览

<p align="center">
  <img src="docs/screenshots/overview.png" alt="NanoStat 硬件总览页面" width="90%">
</p>

在一个页面里查看处理器、显卡、内存、磁盘和网络状态。硬件是否提供温度、频率或功耗数据，取决于设备和驱动。

### 游戏内监控

<p align="center">
  <img src="docs/screenshots/game-monitor.png" alt="游戏监控页面及 OSD 布局预览" width="90%">
</p>

这里可以预览 OSD 排列、调整显示项和外观。页面上的示例数字只是排版预览；实际游戏数据由采集器提供，无法确认的帧生成类型不会靠 FPS 倍数推算。

### 详细设置

<p align="center">
  <img src="docs/screenshots/settings.png" alt="游戏监控详细设置" width="90%">
</p>

可以开关监控项、调整顺序和所在行，也可以设置 OSD 位置、字号、字段间距、背景透明度和刷新频率。

## 能做什么

- **查看硬件状态：** CPU、GPU、内存、显存、磁盘和网络。可用时显示占用率、温度、频率、功耗等信息；总览也提供一段近期变化曲线。
- **游戏时看关键指标：** 把 FPS、渲染 API，以及 CPU / GPU 和内存数据显示在游戏画面上。只有 PresentMon 对当前游戏的近期显示帧给出明确的生成类型时，才显示对应标签。
- **按自己的习惯排版：** 选择显示项、调整顺序、分到不同的行，并设置位置、字号、间距和背景透明度。同一行文字按可见字形的中线对齐。
- **不抢鼠标和焦点：** OSD 是独立的 Windows 分层窗口，保持置顶并支持鼠标穿透，不需要向游戏注入代码。
- **照顾日常使用：** 支持深色、浅色和跟随系统；窗口可收进托盘，需要时再叫出来。

## 获取和构建

目前请从完整源码仓库自行构建。构建环境需要：

- Windows；
- Rust 工具链及 MSVC C++ 构建工具；
- 可用的 OpenGL 驱动（Slint 的 Femtovg 渲染器需要它）。

在仓库根目录打开 PowerShell：

```powershell
cargo build --release --locked --manifest-path native-prototype/Cargo.toml
```

构建完成后，程序位于：

```text
native-prototype/target/release/nanostat-native-prototype.exe
```

运行前请阅读 [原生开发说明](<native-prototype/README.md>)：开发验收必须显式指定绝对资源根、独占状态目录和日志路径，不再隐式回退到源码目录。真实 UI/游戏测试会启动管理员进程并可能操作前台，不能当普通单元测试运行。

Windows SDK 的 `rc.exe` 用于嵌入图标、版本与管理员/DPI manifest；缺失、模板不符或资源编译失败会终止构建，不再只是缺少图标。

> 请保留仓库的目录结构。`native-prototype` 构建时会从 `native/app` 读取硬件采集源码和运行资源；单独复制 `native-prototype` 子目录并不能构建出完整程序。

## 运行时数据与设置

- NanoStat 使用独立配置目录：`%LOCALAPPDATA%\NanoStatNativePrototype\`。它不会读取或覆盖旧版 NanoStat 的设置。
- 游戏采集使用仓库附带的工具和桥接组件。需要哪些数据、能否读取，取决于硬件型号、驱动和 Windows 权限。
- 程序始终要求管理员启动，可能出现 UAC；不会绕过 UAC 或自动安装驱动。温度、功耗与 ETW 是否可用仍取决于设备、驱动与权限，管理员启动不等于传感器数据齐全。
- 数据拿不到时会保留为空或标记不可用，不会把估算值冒充实测值。

## 项目结构

```text
native-prototype/       原生桌面应用的 Rust crate
  src/                  窗口逻辑、硬件接线、设置和 Win32 OSD
  ui/                   Slint 界面与图标
  assets/               程序图标和 Windows 资源
  scripts/              构建、打包和验证脚本
  notes/                开发笔记
  Cargo.toml            Rust 依赖与构建配置
native/app/             复用的硬件采集源码及运行工具
fonts/src/              字体源文件和对应许可
Licenses/               项目许可文本
docs/screenshots/       本 README 使用的界面截图
docs/                  开发记录
```

## 开发与测试

运行 Rust 单元测试：

```powershell
cargo test --release --locked --manifest-path native-prototype/Cargo.toml -- --test-threads=1
```

Bun 只负责开发检查，不作为产品运行依赖：

```powershell
bun install --ignore-scripts --frozen-lockfile
bun run typecheck
bun test tools/tests
bun run verify:assets
```

当前验收以 [原生验收合同](<docs/NATIVE-ACCEPTANCE.md>)为准。历史 UI 弹窗测试与覆盖安装器已加拒绝执行保护；其余脚本也须先审查，不得批量运行。构建与资源完整性通过，不等于真实 UI、游戏、DPI 或发布验收通过。最新进度见 [迁移记录](<docs/MIGRATION.md>)，工具用法见 [开发工具说明](<tools/README.md>)。

## 已知边界

这不是对所有硬件、驱动和游戏环境都作保证的监控器。部分游戏数据需要 PresentMon、ETW 或相应权限；独占全屏、多显示器 DPI 切换等情况仍需在具体设备上验证。项目目前也没有安装器或正式发行包。

## 许可

NanoStat 自有代码采用 MIT 许可，见 [LICENSE](LICENSE)。随仓库提供的第三方组件、工具和字体有各自许可要求，详见 [NOTICE](native-prototype/NOTICE.md)、[Licenses](Licenses/) 和 `native-prototype/licenses/`。
