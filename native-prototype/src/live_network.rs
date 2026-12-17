//! 桌面网络卡片的实时接口采样。
//!
//! 读取系统累计收发字节并在原型内计算两次采样间的速率；不修改只读共享的
//! `native/app` 硬件采集契约，也不依赖概览快照，保证网络卡片与其它卡片同频刷新。

use once_cell::sync::Lazy;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Instant;
use sysinfo::Networks;

/// 单个网络接口的实时累计量与速率（bytes、bytes/s）。
pub struct LiveInterface {
    pub name: String,
    pub rx_bytes: u64,
    pub tx_bytes: u64,
    pub rx_rate: f64,
    pub tx_rate: f64,
}

/// 上一次采样结果，用于计算速率差值。
struct LastSample {
    at: Instant,
    rx: HashMap<String, u64>,
    tx: HashMap<String, u64>,
}

static LAST_SAMPLE: Lazy<Mutex<Option<LastSample>>> = Lazy::new(|| Mutex::new(None));

/// 判断是否为虚拟/回环网络接口，与生产采集器保持同一口径，避免流量翻倍。
fn is_virtual_interface(name: &str) -> bool {
    let n = name.to_lowercase();
    n.contains("vethernet")
        || n.contains("loopback")
        || n.contains("pseudo-interface")
        || n.contains("wfp")
        || n.contains("tap")
        || n.contains("virtual")
        || n.contains("bluetooth")
        || n.contains("wan miniport")
}

/// 采样一次物理网络接口的累计字节与速率。
///
/// 返回：按名称排序的接口列表；首次调用没有历史差值，速率记为 0。
/// 注意：调用方应在 UI 线程每秒调用一次，静态状态保证时间间隔连续。
pub fn sample() -> Vec<LiveInterface> {
    let networks = Networks::new_with_refreshed_list();
    let now = Instant::now();
    let mut last = LAST_SAMPLE.lock().unwrap_or_else(|p| p.into_inner());
    let (elapsed, prev_rx, prev_tx) = match last.as_ref() {
        Some(previous) => (
            Some(now.saturating_duration_since(previous.at).as_secs_f64()),
            previous.rx.clone(),
            previous.tx.clone(),
        ),
        None => (None, HashMap::new(), HashMap::new()),
    };

    let mut result = Vec::new();
    let mut next_rx = HashMap::new();
    let mut next_tx = HashMap::new();
    for (name, data) in networks.iter() {
        if is_virtual_interface(name) {
            continue;
        }
        let rx_bytes = data.total_received();
        let tx_bytes = data.total_transmitted();
        let (rx_rate, tx_rate) = match (
            elapsed,
            prev_rx.get(name).copied(),
            prev_tx.get(name).copied(),
        ) {
            (Some(dt), Some(last_rx), Some(last_tx)) if dt > 0.0 => (
                rx_bytes.saturating_sub(last_rx) as f64 / dt,
                tx_bytes.saturating_sub(last_tx) as f64 / dt,
            ),
            _ => (0.0, 0.0),
        };
        next_rx.insert(name.clone(), rx_bytes);
        next_tx.insert(name.clone(), tx_bytes);
        result.push(LiveInterface {
            name: name.clone(),
            rx_bytes,
            tx_bytes,
            rx_rate,
            tx_rate,
        });
    }
    *last = Some(LastSample {
        at: now,
        rx: next_rx,
        tx: next_tx,
    });
    result.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    result
}