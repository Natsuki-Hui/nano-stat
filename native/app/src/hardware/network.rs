//! 网络信息采集模块
//!
//! 负责采集网络接口信息和流量统计。网卡列表只在首次和固定周期完整枚举，
//! 每秒采样复用持久化的 `Networks` 句柄，避免反复调用昂贵的 `GetIfTable2`。

use super::types::{NetworkInfo, NetworkInterface, NetworkStats};
use once_cell::sync::Lazy;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use sysinfo::{Networks, System};

/// 完整重枚举周期：捕获热插拔/新建虚拟网卡，同时把周期成本摊薄到可忽略。
const FULL_REFRESH_INTERVAL: Duration = Duration::from_secs(30);

/// 上一次采样结果，用于计算速率。
struct LastSample {
    at: Instant,
    rx: HashMap<String, u64>,
    tx: HashMap<String, u64>,
}

struct NetworkState {
    networks: Option<Networks>,
    last_full_refresh: Option<Instant>,
    last_sample: Option<LastSample>,
    interfaces: Vec<NetworkInterface>,
    stats: NetworkStats,
}

impl NetworkState {
    fn new() -> Self {
        Self {
            networks: None,
            last_full_refresh: None,
            last_sample: None,
            interfaces: Vec::new(),
            stats: NetworkStats {
                download_rate: 0.0,
                upload_rate: 0.0,
                latency: None,
            },
        }
    }

    /// 刷新底层接口表：到周期才重建完整列表，其余时刻只刷新已有接口计数。
    fn refresh_networks(&mut self, now: Instant) {
        let due = self.networks.is_none()
            || self
                .last_full_refresh
                .is_none_or(|last| now.saturating_duration_since(last) >= FULL_REFRESH_INTERVAL);
        if due {
            self.networks = Some(Networks::new_with_refreshed_list());
            self.last_full_refresh = Some(now);
        } else if let Some(networks) = self.networks.as_mut() {
            networks.refresh();
        }
    }

    /// 采样一次并同时更新接口明细与汇总速率。
    fn sample(&mut self) {
        let now = Instant::now();
        self.refresh_networks(now);
        let elapsed = self
            .last_sample
            .as_ref()
            .map(|previous| now.saturating_duration_since(previous.at).as_secs_f64());
        let mut next_rx = HashMap::new();
        let mut next_tx = HashMap::new();
        let mut interfaces = Vec::new();
        let mut total_rx_rate = 0.0;
        let mut total_tx_rate = 0.0;
        if let Some(networks) = self.networks.as_ref() {
            for (name, data) in networks.iter() {
                if is_virtual_interface(name) {
                    continue;
                }
                let rx_bytes = data.total_received();
                let tx_bytes = data.total_transmitted();
                let (rx_rate, tx_rate) = match (
                    elapsed,
                    self.last_sample.as_ref(),
                ) {
                    (Some(dt), Some(previous)) if dt > 0.0 => {
                        let last_rx = previous.rx.get(name).copied().unwrap_or(rx_bytes);
                        let last_tx = previous.tx.get(name).copied().unwrap_or(tx_bytes);
                        (
                            rx_bytes.saturating_sub(last_rx) as f64 / dt,
                            tx_bytes.saturating_sub(last_tx) as f64 / dt,
                        )
                    }
                    _ => (0.0, 0.0),
                };
                total_rx_rate += rx_rate;
                total_tx_rate += tx_rate;
                next_rx.insert(name.clone(), rx_bytes);
                next_tx.insert(name.clone(), tx_bytes);
                interfaces.push(NetworkInterface {
                    name: name.clone(),
                    rx_bytes,
                    tx_bytes,
                    rx_rate,
                    tx_rate,
                });
            }
        }
        interfaces.sort_by_cached_key(|iface| iface.name.to_lowercase());
        self.last_sample = Some(LastSample {
            at: now,
            rx: next_rx,
            tx: next_tx,
        });
        self.interfaces = interfaces;
        self.stats = NetworkStats {
            download_rate: total_rx_rate / 1024.0,
            upload_rate: total_tx_rate / 1024.0,
            latency: None,
        };
    }
}

static NETWORK: Lazy<Mutex<NetworkState>> = Lazy::new(|| Mutex::new(NetworkState::new()));

/// 判断是否为虚拟/回环网络接口（其流量会镜像物理网卡，计入会虚高翻倍）。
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

/// 获取网络信息。`_sys` 保留旧签名以兼容硬件模块调用。
pub fn get_network_info(_sys: &System) -> NetworkInfo {
    let mut state = NETWORK.lock().unwrap_or_else(|p| p.into_inner());
    state.sample();
    NetworkInfo {
        interfaces: state.interfaces.clone(),
    }
}

/// 获取网络统计数据（用于实时监控）。
pub fn get_network_stats(_sys: &System) -> NetworkStats {
    let mut state = NETWORK.lock().unwrap_or_else(|p| p.into_inner());
    state.sample();
    state.stats.clone()
}

/// 读取最近一次采样的接口明细，供界面复用采样线程结果，避免重复枚举网卡。
pub fn latest_interfaces() -> Vec<NetworkInterface> {
    let state = NETWORK.lock().unwrap_or_else(|p| p.into_inner());
    state.interfaces.clone()
}