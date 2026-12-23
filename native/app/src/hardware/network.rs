//! 网络信息采集模块
//!
//! 负责采集网络接口信息和流量统计。网卡列表只在首次和固定周期完整枚举，
//! 每秒采样复用持久化的 `Networks` 句柄，避免反复调用昂贵的 `GetIfTable2`。

use super::types::{NetworkInfo, NetworkInterface, NetworkStats};
use once_cell::sync::Lazy;
use std::cmp::Ordering;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use sysinfo::{Networks, System};

/// 完整重枚举周期：捕获热插拔/新建虚拟网卡，同时把周期成本摊薄到可忽略。
const FULL_REFRESH_INTERVAL: Duration = Duration::from_secs(30);

/// 上一次采样结果，用于计算速率。按接口数线性扫描远快于每秒重建两个 HashMap。
struct LastSample {
    at: Instant,
    counters: Vec<(String, u64, u64)>,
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
        let mut counters = Vec::new();
        // 复用接口列表容量，避免每秒重建 Vec 及其名称字符串分配。
        let mut interfaces = std::mem::take(&mut self.interfaces);
        interfaces.clear();
        let mut total_rx_rate = 0.0;
        let mut total_tx_rate = 0.0;
        if let Some(networks) = self.networks.as_ref() {
            for (name, data) in networks.iter() {
                if is_virtual_interface(name) {
                    continue;
                }
                let rx_bytes = data.total_received();
                let tx_bytes = data.total_transmitted();
                let (rx_rate, tx_rate) = match (elapsed, self.last_sample.as_ref()) {
                    (Some(dt), Some(previous)) if dt > 0.0 => {
                        let (last_rx, last_tx) = previous
                            .counters
                            .iter()
                            .find(|(last_name, _, _)| last_name == name)
                            .map(|(_, rx, tx)| (*rx, *tx))
                            .unwrap_or((rx_bytes, tx_bytes));
                        (
                            rx_bytes.saturating_sub(last_rx) as f64 / dt,
                            tx_bytes.saturating_sub(last_tx) as f64 / dt,
                        )
                    }
                    _ => (0.0, 0.0),
                };
                total_rx_rate += rx_rate;
                total_tx_rate += tx_rate;
                counters.push((name.to_owned(), rx_bytes, tx_bytes));
                interfaces.push(NetworkInterface {
                    name: name.to_owned(),
                    rx_bytes,
                    tx_bytes,
                    rx_rate,
                    tx_rate,
                });
            }
        }
        interfaces.sort_by(|a, b| compare_ascii_case_insensitive(&a.name, &b.name));
        self.last_sample = Some(LastSample { at: now, counters });
        self.interfaces = interfaces;
        self.stats = NetworkStats {
            download_rate: total_rx_rate / 1024.0,
            upload_rate: total_tx_rate / 1024.0,
            latency: None,
        };
    }
}

/// 大小写无关的 ASCII 子串匹配；不分配临时小写字符串。
fn contains_ascii_case_insensitive(haystack: &str, needle: &str) -> bool {
    let needle = needle.as_bytes();
    !needle.is_empty()
        && haystack
            .as_bytes()
            .windows(needle.len())
            .any(|window| window.eq_ignore_ascii_case(needle))
}

/// 大小写无关的 ASCII 比较器，供接口名称排序使用而不产生小写副本。
fn compare_ascii_case_insensitive(left: &str, right: &str) -> Ordering {
    left.bytes()
        .map(|byte| byte.to_ascii_lowercase())
        .cmp(right.bytes().map(|byte| byte.to_ascii_lowercase()))
}

static NETWORK: Lazy<Mutex<NetworkState>> = Lazy::new(|| Mutex::new(NetworkState::new()));

/// 判断是否为虚拟/回环网络接口（其流量会镜像物理网卡，计入会虚高翻倍）。
fn is_virtual_interface(name: &str) -> bool {
    [
        "vethernet",
        "loopback",
        "pseudo-interface",
        "wfp",
        "tap",
        "virtual",
        "bluetooth",
        "wan miniport",
    ]
    .iter()
    .any(|pattern| contains_ascii_case_insensitive(name, pattern))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn virtual_interface_filter_is_case_insensitive_and_allocation_free() {
        for name in ["vEthernet (WSL)", "Loopback Pseudo-Interface 1", "WFP Native", "TAP-Windows", "Bluetooth PAN", "WAN Miniport (IP)"] {
            assert!(is_virtual_interface(name), "{name} must stay filtered");
        }
        for name in ["Ethernet", "以太网 2", "Wi-Fi", "WLAN"] {
            assert!(!is_virtual_interface(name), "{name} is physical");
        }
    }

    #[test]
    fn interface_sort_matches_lowercase_order_without_allocating() {
        let mut names = vec!["WLAN", "Ethernet", "ethernet 2", "Wi-Fi"];
        names.sort_by(|a, b| compare_ascii_case_insensitive(a, b));
        assert_eq!(names, vec!["Ethernet", "ethernet 2", "Wi-Fi", "WLAN"]);
    }
}