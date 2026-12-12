# 原生采集核心交接

## 范围与 API

基础适配由 native-core 完成；根 agent 已接管并冻结三份源码，本 agent 后续只维护本文说明。

- [build-support.rs](<D:/dev/nano-stat/native-prototype/build-support.rs>)：`hardware_build::prepare() -> Result<(), String>`，从只读原采集源生成本次构建自己的 `OUT_DIR` 文件；所有转换锚点必须恰好匹配一次，否则给出原源变化及转换标签并终止。
- [hardware.rs](<D:/dev/nano-stat/native-prototype/src/hardware.rs>)：include 生成模块；原 `get_hardware_overview() -> HardwareOverview`、`get_realtime_stats() -> RealtimeStats`、`hardware::types::*` 契约不变。生成时仅统一 CRLF 为 LF、重定向模块声明；采样与 FG fail-closed 函数体不改写。
- [collector.rs](<D:/dev/nano-stat/native-prototype/src/collector.rs>)：

```rust
pub fn start(resource_root: &std::path::Path, enable_game_capture: bool) -> RuntimeInfo;
pub fn shutdown() -> Result<(), String>;

#[derive(Debug, Clone, Default)]
pub struct RuntimeInfo {
    pub bridge_available: bool,
    pub presentmon_configured: bool,
    pub elevated: bool,
    pub notices: Vec<String>,
}
```

`bridge_available` 仅指本实例成功创建了 bridge 子进程，不代表传感器/驱动已就绪；`presentmon_configured` 指资源已通过原固定大小及 SHA-256 校验，不代表已收到目标游戏的显示统计。权限、缺工具、缺驱动使用 notices 与原有 WMI/NVML/空值降级，不发起 UAC、不安装驱动。

## 根集成须知

1. 传入绝对、明确可信的资源根目录；在任何硬件轮询前调用 `collector::start`。可传原 src-tauri 资源根或 portable 制品目录。候选仅为传入 root 和当前 exe 同目录内以下固定相对路径；不搜索 cwd/PATH。工具经 symlink/junction 解析后越出 root 会被拒绝。

```text
lhm-bridge/bin/Release/net8.0/win-x64/publish/lhm-bridge.exe
lhm-bridge.exe
tools/PresentMon-2.6.0-x64.exe
```

2. 每进程只配置一次；同参数重复 start 幂等。不同 root/模式不会重配，而是记录 notice。shutdown 后不可重新启动，需新进程。
3. `enable_game_capture=false` 在首次轮询前锁住原 FPS `stop_requested` 标记，防止 `settle_fps()` 自动启动 ETW；PM 也关闭并禁止重新配置。硬件采集独立继续。
4. 退出先停止/唤醒并 join 根的轮询线程，再调用 `collector::shutdown()` 并记录其 Result；错误不能记作清理成功。函数先按本进程持有句柄停止 FPS，再取消 PM 目标、关闭自己的 LHM，最后确认 PM 控制线程退出。
5. collector 从不调用原 orphan reaper；不能使用按 NanoStat 名字杀进程或按其他 PID 接管会话的清理。FPS 使用原成功创建的控制句柄；PM 原唯一名称包含本进程 PID/代际/QPC。
6. LHM 生成适配采用串行生命周期与 reader 代际：旧线程不得回写新实例；退出保留过程所有权直到确认。先关本实例 stdin（EOF）等待 1500ms，必要时只终止自有 Child 并关闭其 KILL_ON_JOB_CLOSE Job，再等待 2000ms；reader 最多两轮 500ms 等待，超时仅取消自己的同步读。未确认退出保留自有所有权、禁重启并返回 Err，不假报成功。
7. 根追加的 `STARTUPINFOEXW / PROC_THREAD_ATTRIBUTE_HANDLE_LIST` 白名单只继承 `stdin_r / stdout_w`，避免与 PM 并发创建进程时跨实例继承管道。属性缓冲及 HANDLE 数组须存活到 CreateProcess 返回；创建过程仍在恢复子进程执行前完成本实例 Job 绑定。
8. 根已在现有 windows 0.59 features 加 `Win32_System_IO`，用于 `windows::Win32::System::IO::CancelSynchronousIo`；不是 Threading namespace。没有新增 Tauri 或浏览器依赖。

## 已执行验证

### 基础适配版本（native-core 执行）

环境：Windows，`rustc 1.99.1`；工作目录 `<repo>\native-prototype`。

```powershell
$env:CARGO_MANIFEST_DIR = (Resolve-Path '.').Path
$env:OUT_DIR = Join-Path $env:CARGO_MANIFEST_DIR '.runtime\core-out'
rustc --edition=2021 --test build-support.rs -o "$env:OUT_DIR\build-support-tests.exe"
& "$env:OUT_DIR\build-support-tests.exe" --nocapture
```

- 8 passed / 0 failed，最终复验 0.13s，exit 0。
- 覆盖原 mod 采样/FG 函数体与模块路径保留、LHM 可选 JSON 与有效值 freshness 条件保留、代际门/有界清理代码、PM SHA/CSV/tracker/owned 清理整段保留。
- missing / duplicate / 漂移转换锚点及残留框架 import 负例都 fail-closed。
- 生成前后原 hardware 共 16 份源文件逐字节一致；独立 Get-FileHash SHA256 两次结果也一致。
- 三份生成 Rust 文件经 rustfmt 仅 stdout 语法解析通过（3/3，exit 0），没有格式化原采集源。
- 对原 hardware 扫描仅 LHM/PM 的资源层有 Tauri 依赖；去除后的生成核心无 `tauri::`/`webview`/`wry::`。当时 prototype Cargo.lock 对 Tauri/Wry/WebView2 包名检索无匹配。
- 未建立/编译独立 core Cargo crate；未自行跑全 crate build/check。根报告已执行的运行时测试由根持有日志，不冒充本 agent 执行证据。

### 恢复后最新集成版本（2026-11-25 13:01 后）

根新增 HANDLE_LIST 后有 9 项转换测试。native-core 在收到冻结指令前复验得到 **5 passed / 4 failed，exit 1**；这不是原源变化，而是新转换的执行顺序破坏了后续旧锚点：

```text
native core adapter: lhm.rs process creation failure:
expected exactly one original block, found 0
```

故障位置当时为 [build-support.rs:453–455](<D:/dev/nano-stat/native-prototype/build-support.rs#L453-L455>)：先插入 `drop(attributes);`，随后 CreateProcess 失败处理仍要求 `}\n        // 子进程持有继承副本` 紧邻，因中间新增 drop 而不再匹配。

**已通知根、未自行编辑冻结源码；根已执行顺序修复。** 当前转换顺序为 flags → process creation failure → drop(attributes)，保持 fail-closed 校验及原源码不变。根正在统一重新生成并安排 9 项转换测试、103 项运行时测试、ignored no-input 测试与最终制品诊断；本 agent 不再独立复测。本文的基础版本 8/8 不应被当成最新集成版本已通过的证据。

## 尚待最终验收的边界

- 根已修复最新生成器转换顺序，统一复验结果及日志尚待根确认；继续保持原安装、原未提交修改与原 src/src-tauri 等只读。
- 正常退出的真实 LHM/PM 子进程与自有 ETW 会话停止确认，原版当前活跃 PID 的前后对照，由根最终制品 smoke/diagnose 验收；本 agent 未声称完成真实游戏/FG 场景验证。
- 如果温度或显示通道缺测，不补造 raw FPS，不把未知 FG 配置等同关闭；所有消费者继续沿用原契约。
