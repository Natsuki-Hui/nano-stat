//! 采集资源根的构建期检查：从注入的根出发，按冒烟测试实际使用的相对路径逐层查找，
//! 断言最多上溯两层就能命中 PresentMon。
//!
//! 它只做文件系统查询：不启动仪器、不读 ETW、不碰子进程。目的是把“资源根比实际
//! 多一级/少一级”这类只在运行时才暴露的错，提前变成构建失败。

use std::path::{Path, PathBuf};

/// 允许从注入根上溯的最大层数；冒烟测试的路径按这个预算书写。
pub const MAX_UP_LEVELS: usize = 2;

/// 采集脚手架工具文件名。
pub const TOOL_NAME: &str = "PresentMon-2.6.0-x64.exe";

/// 从 `root` 上溯 `up` 层后，命中的工具路径；越界或不存在时返回 `None`。
///
/// `up = 0` 表示根自身就含 `tools/`；`up = 2` 等价于 `root/../../tools/…`。
pub fn tool_at(root: &Path, up: usize) -> Option<PathBuf> {
    if up > MAX_UP_LEVELS {
        return None;
    }
    let mut base = PathBuf::from(root);
    for _ in 0..=up {
        if !base.pop() {
            return None;
        }
    }
    let candidate = base.join("tools").join(TOOL_NAME);
    candidate.is_file().then_some(candidate)
}

/// 在预算内找到第一个命中的层级；找不到返回 `None`。
pub fn tool_within_budget(root: &Path) -> Option<(usize, PathBuf)> {
    (0..=MAX_UP_LEVELS).find_map(|up| tool_at(root, up).map(|path| (up, path)))
}
