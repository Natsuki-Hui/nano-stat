//! 可选 JSONL 运行跟踪：独立文件职责，不依赖 UI、硬件采集或 OSD。

use std::fs::{File, OpenOptions};
use std::io::Write;

/// 按 `--trace` 参数创建跟踪文件。
///
/// 参数：`path` 为 `None` 时不跟踪；否则必须是绝对路径。
/// 返回：`Ok(None)` 表示不跟踪；`Ok(Some(File))` 为已创建的文件。
/// 副作用：会创建父目录，并以 `create_new` 方式新建文件（已存在则报错，不覆盖旧记录）。
pub(crate) fn trace_file(path: Option<std::path::PathBuf>) -> Result<Option<File>, String> {
    path.map(|path| {
        if !path.is_absolute() {
            return Err("--trace 必须是绝对路径".into());
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(path)
            .map_err(|e| e.to_string())
    })
    .transpose()
}

/// 向跟踪文件追加一行 JSON 并立即 flush。
///
/// 参数：`file` 为跟踪文件（`None` 时静默跳过），`value` 按需构造要记录的事件。
/// 返回：序列化或写入失败时返回错误文本。
/// 注意：每行一条记录且强制 flush，保证进程崩溃时已写内容仍可读。
pub(crate) fn record(
    file: &mut Option<File>,
    value: impl FnOnce() -> serde_json::Value,
) -> Result<(), String> {
    if let Some(file) = file {
        serde_json::to_writer(&mut *file, &value()).map_err(|e| e.to_string())?;
        file.write_all(b"\n")
            .and_then(|_| file.flush())
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}