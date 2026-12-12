//! NanoStat 硬件采集引擎（框架无关）。
//!
//! 本库只负责"读本机硬件与前台游戏"，不依赖 Tauri、Slint 或任何前端：
//!
//! ```text
//! src/
//! ├── collector.rs  采集器生命周期：桥子进程、PresentMon 会话、优雅退出
//! └── hardware/
//!     ├── mod.rs    get_hardware_overview / get_realtime_stats 两个入口
//!     ├── types.rs  前后端数据契约（serde）
//!     └── ...       逐项采集实现
//! ```
//!
//! 原生版（Slint）作为 Workspace 成员直接依赖本库；归档在主仓库 `build/`
//! 下的 WebView2 壳不再依赖它，也不要为它保留第二份拷贝。
//!
//! # 用法
//!
//! 1. 进程启动、任何硬件轮询之前调用一次 [`collector::start`]，传入资源根目录；
//! 2. 轮询 [`hardware::get_hardware_overview`]（慢，设备档案）与
//!    [`hardware::get_realtime_stats`]（快，实时读数）；
//! 3. 退出前先停掉自己的轮询线程，再调用 [`collector::shutdown`]，并检查返回值。
//!
//! 采集器不确定的数据一律留空（fail-closed），不做推算或跨窗口顶替。

pub mod hardware;
