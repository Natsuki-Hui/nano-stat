# NanoStat Native 架构与依赖分层

本文记录 `native-prototype/src` 的依赖关系、分层边界与可执行的架构守卫。
目标不是追求形式上的“层数”，而是让纯策略、展示、平台与 UI 适配可以独立测试和演进，
不再让业务代码为了几个类型反向依赖整个 Win32 OSD 渲染器或 Slint 事件循环。

## 分层总览

```
L4 组合根
  main.rs ── 仅声明模块 + 诊断入口（Slint include 位于 crate root）
  app.rs  ── Slint 事件循环、托盘、窗口生命周期；把 Editor / Sampler / UiBridge 接起来
              │
              ├── editor.rs     设置草稿 → 持久化 → OSD 发布（应用控制器）
              ├── sampler.rs    native-hardware-sampler 线程（通过 SamplerUi 端口输出）
              ├── ui_bridge.rs  Slint 模型适配（唯一的数据 → 控件映射层）
              └── native_ui.rs  剪贴板 / 打开链接 / 主题 / 工作区查询
L3 应用服务 / 适配器
  editor.rs   sampler.rs   collector.rs   ui_bridge.rs
L2 领域策略（纯逻辑，不创建窗口、不操作控件）
  presentation.rs   指标格式化、OSD 行块排版
  settings.rs       配置模型归一、持久化存储、publish_settings 锁序
  osd_policy.rs     可见性、游戏/非游戏锚点、贴顶规则、帧构造统一入口
L1 平台 / 渲染边界
  osd.rs            Win32 layered OSD 渲染与消息线程（只消费 osd_model）
  window_probe.rs   前台窗口客户区矩形探测（只消费 osd_model）
  etw_reap.rs / native_ui.rs / launch_paths.rs / hardware.rs（适配 include）
L0 共享契约 / 纯叶子
  osd_model.rs      与渲染无关的 OSD 位置/锚点/配置/帧数据类型
  trace.rs          JSONL 运行跟踪
  window_layout.rs  主窗口自适应尺寸与居中计算
  hardware::types   硬件/设置/实时指标共享数据结构（只读适配的契约来源）
```

`hardware::types` 是 `native/app/src/hardware/types.rs` 经构建适配后暴露的共享契约。
分层规则允许各层依赖它（以及纯函数 `is_render_mode`），但不允许非适配器层依赖
`hardware` 的运行时子模块（`api_detect`、`gpu`、`presentmon`、`lhm` 等）。

## 当前模块依赖（由 `bun run verify:architecture` 实测）

| 模块 | 行数 | 允许/实际内部依赖 | 职责 |
| --- | ---: | --- | --- |
| `osd_model` | 79 | 无 | 渲染无关 OSD 数据模型、字号上限 |
| `trace` | 44 | 无 | `--trace` JSONL 文件创建/追加 |
| `window_layout` | 68 | 无 | 窗口尺寸与居中纯计算 |
| `native_ui` | 391 | 无 | Win32 系统 UI 适配（剪贴板/链接/主题/工作区） |
| `etw_reap` | 554 | 无 | 残留 ETW 会话清理 |
| `launch_paths` | 118 | 无 | 启动路径诊断快照 |
| `window_probe` | 86 | `osd_model` | 查找 PID 对应的顶层窗口客户区 |
| `osd` | 3392 | `osd_model` | Win32 layered OSD 渲染、GDI/消息线程与自检 |
| `presentation` | 869 | `hardware::types`, `osd_model` | 指标格式化、快照新鲜度、OSD 行/块排版 |
| `settings` | 516 | `hardware::types`, `osd_model` | 配置读写、纯归一规则、`publish_settings` |
| `osd_policy` | 113 | `hardware::types`, `osd_model`, `presentation`, `window_probe` | 显示范围、锚点、贴顶策略与统一 `config_for` |
| `ui_bridge` | 1101 | `hardware::types`, `osd_model`, `presentation`, `settings` | 设置修改/拖拽换算、数据 → Slint 模型映射 |
| `editor` | 265 | 上述核心层 + `osd::OverlaySender` + `ui_bridge` | 草稿/脏标记/延迟提交/重载/OSD 发布 |
| `sampler` | 192 | `collector`, `hardware`, `osd::OverlaySender`, `osd_policy`, `presentation`, `settings`, `trace`, `osd_model` | 采集线程循环、历史队列、失败清理顺序；通过 `SamplerUi` 输出 |
| `collector` | 364 | `hardware`, `etw_reap` | 采集运行时与外部进程/桥接生命周期 |
| `hardware` | 4 | 无（include 适配模块） | 硬件采集共享契约与实现入口 |
| `app` | 1013 | 组合根，白名单 `*` | 事件循环、Slint 回调接线、托盘、窗口适配、关停顺序 |
| `main` | 278 | 组合根，白名单 `*` | 模块声明、参数解析、诊断入口 |

## 关键解耦点

1. **展示层与 Win32 渲染器解耦**
   `presentation.rs`、`settings.rs`、`ui_bridge.rs` 过去因为 `OverlayConfig` / `OsdFrame` /
   `MAX_FONT_SIZE` 直接 `use crate::osd::...`，导致纯格式化与校验代码在编译期拖入 Win32
   浮层模块。现在这些类型位于 `osd_model.rs`，`osd.rs` 反向依赖模型；`presentation`、
   `settings`、`ui_bridge` 不再出现 `osd` 依赖。

2. **窗口探测从渲染器独立**
   原先 `window_client_rect` 寄生在 `osd.rs` 的 `win32` 内部模块里，策略层只能通过
   `osd::window_client_rect` 调它。现迁移到 `window_probe.rs`，`osd_policy` 直接依赖探测
   端口，OSD 渲染器只保留渲染职责。

3. **OSD 策略收敛到单一路径**
   原先 `Editor::config` 与采样线程各自拼装一次“可见性 + 锚点 + 位置 + docked”，两处
   容易漂移。现在统一由 `osd_policy::config_for(settings, stats, forced_osd, forced_anchor)`
   合成；`Editor` 与 `sampler` 共用同一实现，并保留原有行为：
   - 只有检测到游戏窗口（或 `--osd-anchor-pid` 诊断目标）才锚定其客户区；
   - 非游戏软件/桌面锚点为整屏，位置强制屏幕顶部居中；
   - 所有路径 `docked = true`，不内缩留边。
   `is_render_mode` 下沉到 `hardware::types`，策略层不再依赖 `api_detect` 的 ETW/进程探测实现。

4. **`app::run` 单体拆分为可测控制器与后台服务**
   - 设置生命周期 → `editor.rs`（`Editor` + `DraftCheckpoint`，含 250ms 延迟提交与失败回滚）。
   - 采样线程 → `sampler.rs`（`SamplerContext` + `SamplerUi` trait + `retire_sampler` 清理顺序）。
   - `trace` 与窗口布局纯函数 → `trace.rs` / `window_layout.rs`。
   `app.rs` 生产代码从 1077 行降到 586 行（约 -46%），只负责接线与生命周期编排；
   `sampler.rs` 不含任何 `slint::` 或 `ui_bridge` 引用，通过 `SamplerUi` 返回 `false`
   即可通知线程收敛。

5. **锁序与退出顺序保持显式**
   - `publish_settings` 统一放在 `settings.rs`，固定 `active -> latest -> OSD sender` 锁序，
     编辑发布、采样循环与清理路径共用。
   - `retire_sampler` 仍保证“记录失败 → 清样本 → 通知 UI → 阻塞清理”的顺序。
   - 退出顺序保持“flush 设置 → 停止采样线程 → 关闭 OSD”，任一失败上报而不静默吞掉。

## 架构守卫

规则定义在 `tools/lib/architecture.ts`：

- 每个 `native-prototype/src/*.rs` 必须在白名单中声明允许的内部依赖；新增模块未分类会直接失败。
- 检测 `crate::foo` 与 `use crate::{foo, ...}` 两种引用形式，并忽略注释。
- 核心/平台层禁止出现 `slint::`；只有 `main`、`app`、`editor`、`ui_bridge` 可耦合 Slint。
- Win32 调用只允许出现在 `collector`、`etw_reap`、`native_ui`、`osd`、`window_probe`。
- 除组合根 `app` 外，生产模块依赖图不得有环；`main.rs` 必须声明所有模块文件。

执行：

```powershell
bun run verify:architecture
bun test tools/tests/architecture.test.ts
```

当新增模块或调整依赖方向时，先更新 `ALLOWED_DEPENDENCIES` 与本文件，再提交改动。