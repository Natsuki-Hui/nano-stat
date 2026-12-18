//! PresentMon 2.6.0 默认指标的纯 UTF-8 单行 CSV 解码与显示交换链统计。
//!
//! 协议依据：官方 v2.6.0 PresentMon/CsvOutput.cpp，以及 CommonUtilities/mc/
//! MetricsCalculatorAnimation.cpp 的 CalculateBasePresentMetrics（timeInSeconds =
//! present.presentStartTime）和 MetricsCalculatorDisplay.cpp 的 ComputeMsUntilDisplayed。
//! TimeInQPC 是本次 Present 起点；CPUStartQPC 是另一指标，绝不用于重建显示时间。
//! DisplayTimeAbs 是相对采集会话的毫秒，仅用于有效性、间隔校验和显示去重。
//! stdout 字节编码、进程生命周期、QPC 查询和锁全部由调用者负责。
//!
//! CSV 把 NotSet/Repeated 合并成 Application，不能据此证明生成前帧；本模块只
//! 输出观测到的显示数据及明确的 Intel XeSS-FG / AMD AFMF 标签，不推断 DLSS/FSR。

use super::frame_stats::{
    is_fresh_within, FrameHistory, FrameMetrics, MAX_FRAME_SAMPLES, PRESENTMON_STALE_SECONDS,
};
use std::collections::VecDeque;

pub(super) const MAX_CHAINS: usize = 8;
const MAX_CSV_BYTES: usize = 64 * 1024;
const MAX_CSV_COLUMNS: usize = 256;
// 选链窗口与新鲜度同源：PresentMon 整批到达时，2 秒窗口会把活跃链误判成没有样本。
const WINDOW_SECONDS: u64 = 5;
// 比 FPS 窗口短：停止收到标记后尽快撤下类型，不必等显示帧率整段过期。
const GENERATED_TYPE_STALE_SECONDS: u64 = 2;

#[derive(Clone, Debug)]
pub(super) struct CsvHeader {
    columns: usize,
    pid: usize,
    swap_chain: usize,
    present_qpc: usize,
    until_displayed: usize,
    display_time_abs: usize,
    frame_type: Option<usize>,
    source: Option<usize>,
    layer: Option<usize>,
    dropped: Option<usize>,
    present_id: Option<usize>,
}

impl CsvHeader {
    /// 严格匹配默认指标字段名；列顺序可变，缺列、重名、v1/v2 CPU-only 协议拒绝。
    pub(super) fn parse(line: &str) -> Option<Self> {
        let fields = csv_fields(line.trim_start_matches('\u{feff}'))?;
        for (index, field) in fields.iter().enumerate() {
            if field.is_empty() || fields[..index].contains(field) {
                return None;
            }
        }
        let column = |name: &str| fields.iter().position(|field| field == name);
        Some(Self {
            columns: fields.len(),
            pid: column("ProcessID")?,
            swap_chain: column("SwapChainAddress")?,
            present_qpc: column("TimeInQPC")?,
            until_displayed: column("MsUntilDisplayed")?,
            display_time_abs: column("DisplayTimeAbs")?,
            frame_type: column("FrameType"),
            source: column("VidPnSourceId"),
            layer: column("LayerIndex"),
            dropped: column("Dropped"),
            present_id: column("PresentId"),
        })
    }

    /// 调用者必须传同一会话的原始 QueryPerformanceFrequency；不接受 QPC 毫秒。
    pub(super) fn parse_row(&self, line: &str, frequency: u64) -> Option<DisplaySample> {
        if frequency == 0 {
            return None;
        }
        let line = validated_csv_line(line)?;
        if line.contains('"') {
            // Keep the original strict decoder for quoted fields and escaped quotes.
            return self.parse_fields(&csv_fields(line)?, frequency);
        }
        // PresentMon's usual unquoted rows borrow slices of the input buffer.
        let mut fields = [""; MAX_CSV_COLUMNS];
        let mut count = 0;
        for field in line.split(',') {
            *fields.get_mut(count)? = field;
            count += 1;
        }
        self.parse_fields(&fields[..count], frequency)
    }

    fn parse_fields(&self, fields: &[impl AsRef<str>], frequency: u64) -> Option<DisplaySample> {
        if fields.len() != self.columns {
            return None;
        }
        let field = |index: usize| fields[index].as_ref();
        let pid = field(self.pid).trim().parse::<u32>().ok()?;
        let swap_chain = parse_chain(field(self.swap_chain))?;
        let present_qpc = field(self.present_qpc).trim().parse::<u64>().ok()?;
        let latency_ms = nonnegative_number(field(self.until_displayed))?;
        let display_time_abs_ms = nonnegative_number(field(self.display_time_abs))?;
        if pid == 0 || present_qpc == 0 || display_time_abs_ms == 0.0 {
            return None;
        }
        let source = optional_u32(&fields, self.source)?;
        let layer = optional_u32(&fields, self.layer)?;
        // PresentId 只校验格式：Vulkan 经 GPU GDI 合成路径会出现 SwapChainAddress=0 且 PresentId=0，
        // 此时显示面仍由明确的 VidPnSourceId/LayerIndex 确定。
        let _present_id = optional_u64(&fields, self.present_id)?;
        let key = tracking_key(swap_chain, source, layer)?;
        if let Some(column) = self.dropped {
            // 默认协议无 Dropped 列；如扩展协议提供，必须明确是未丢帧。
            if field(column).trim() != "0" {
                return None;
            }
        }
        let frame_type = self.frame_type.map(|index| field(index).trim());
        if frame_type == Some("Repeated") {
            return None;
        }
        let generated_type = match frame_type {
            Some("Intel XeSS-FG") => Some("Intel XeSS-FG"),
            Some("AMD AFMF") => Some("AMD AFMF"),
            _ => None,
        };
        // 只转换小的延迟差值再整数相加，避免大 QPC 转 f64 后丢失低位精度。
        let latency_ticks = (latency_ms * frequency as f64 / 1000.0).round();
        if !latency_ticks.is_finite() || latency_ticks >= u64::MAX as f64 {
            return None;
        }
        let display_qpc = present_qpc.checked_add(latency_ticks as u64)?;
        Some(DisplaySample {
            pid,
            key,
            swap_chain,
            present_qpc,
            display_qpc,
            display_time_abs_ms,
            generated_type,
            source,
            layer,
        })
    }
}

/// 真交换链与显示 surface 是不同归因证据，枚举隔离避免零地址/数值键碰撞。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum TrackingKey {
    SwapChain(u64),
    Surface { source: u32, layer: u32 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct DisplaySample {
    pub(super) pid: u32,
    pub(super) key: TrackingKey,
    pub(super) swap_chain: u64,
    pub(super) present_qpc: u64,
    pub(super) display_qpc: u64,
    pub(super) display_time_abs_ms: f64,
    pub(super) generated_type: Option<&'static str>,
    pub(super) source: Option<u32>,
    pub(super) layer: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct DisplaySnapshot {
    pub(super) pid: u32,
    pub(super) swap_chain: Option<u64>,
    /// 零交换链地址仅有 source/layer 时降级为显示面（Vulkan 的 GPU GDI 合成路径没有 PresentId），
    /// 不声称主交换链。
    pub(super) display_surface: Option<(u32, u32)>,
    pub(super) metrics: FrameMetrics,
    pub(super) generated_type: Option<&'static str>,
    /// 多链竞争接近或主链尚未连续稳定 250ms；此时所有统计保持缺测。
    pub(super) ambiguous: bool,
}

#[derive(Debug)]
struct Chain {
    key: TrackingKey,
    history: FrameHistory,
    // 与 FrameHistory 相同的 2048 样本上限；不另存无界 present/source/layer 集合。
    displays: VecDeque<DisplaySample>,
}

impl Chain {
    fn new(key: TrackingKey) -> Self {
        Self {
            key,
            history: FrameHistory::default(),
            displays: VecDeque::new(),
        }
    }

    fn recent_count(&self, frequency: u64, now: u64) -> usize {
        self.displays
            .iter()
            .rev()
            .take_while(|sample| {
                now.checked_sub(sample.display_qpc)
                    .is_some_and(|age| age <= frequency.saturating_mul(WINDOW_SECONDS))
            })
            .count()
    }

    fn has_interval(&self, frequency: u64) -> bool {
        let Some(first) = self.displays.front() else {
            return false;
        };
        let Some(last) = self.displays.back() else {
            return false;
        };
        // 至少两个真实显示样本、50ms 观测跨度，不要求 20 帧而掩盖低 FPS。
        self.displays.len() >= 2
            && (last.display_qpc - first.display_qpc) as u128 * 20 >= frequency as u128
    }

    fn known_generated_type(&self, frequency: u64, now: u64) -> Option<&'static str> {
        let mut known = None;
        for sample in self.displays.iter().rev() {
            if !is_fresh_within(
                Some(sample.display_qpc), frequency, now, GENERATED_TYPE_STALE_SECONDS,
            ) {
                break;
            }
            if let Some(value) = sample.generated_type {
                if known.is_some_and(|previous| previous != value) {
                    return None;
                }
                known = Some(value);
            }
        }
        known
    }
}

#[derive(Debug)]
pub(super) struct DisplayTracker {
    pid: u32,
    frequency: u64,
    chains: Vec<Chain>,
    candidate: Option<(TrackingKey, u64)>, // 归因键与首次连续主导的 now_qpc
    last_now: u64,
}

impl DisplayTracker {
    pub(super) fn new(pid: u32, frequency: u64) -> Self {
        Self {
            pid,
            frequency,
            chains: Vec::new(),
            candidate: None,
            last_now: 0,
        }
    }

    /// 只接受目标 PID 的新鲜、非未来、严格递增的实际显示。返回是否新增样本。
    pub(super) fn ingest(&mut self, sample: DisplaySample, now_qpc: u64) -> bool {
        if self.pid == 0
            || sample.pid != self.pid
            || tracking_key(sample.swap_chain, sample.source, sample.layer) != Some(sample.key)
            || sample.present_qpc == 0
            || sample.present_qpc > sample.display_qpc
            || !sample.display_time_abs_ms.is_finite()
            || sample.display_time_abs_ms <= 0.0
            || now_qpc < self.last_now
            || !is_fresh_within(Some(sample.display_qpc), self.frequency, now_qpc, PRESENTMON_STALE_SECONDS)
        {
            return false;
        }
        self.last_now = now_qpc;
        self.prune_stale(now_qpc);
        let index = match self.chains.iter().position(|chain| chain.key == sample.key) {
            Some(index) => index,
            None => {
                if self.chains.len() == MAX_CHAINS {
                    // 最近最久未显示的链让位；被淘汰地址再出现时从空池开始。
                    let oldest = self
                        .chains
                        .iter()
                        .enumerate()
                        .min_by_key(|(_, chain)| chain.history.last_timestamp())
                        .map(|(index, _)| index)
                        .unwrap();
                    let evicted = self.chains.remove(oldest);
                    if self
                        .candidate
                        .is_some_and(|(address, _)| address == evicted.key)
                    {
                        self.candidate = None;
                    }
                }
                self.chains.push(Chain::new(sample.key));
                self.chains.len() - 1
            }
        };
        let chain = &mut self.chains[index];
        if let Some(previous) = chain.displays.back() {
            // source/layer 或 present 不同而 DisplayTimeAbs 相同，仍是同次显示。
            if sample.display_qpc <= previous.display_qpc
                || sample.display_time_abs_ms <= previous.display_time_abs_ms
            {
                self.update_candidate(now_qpc);
                return false;
            }
            let qpc_delta_ms =
                (sample.display_qpc - previous.display_qpc) as f64 / self.frequency as f64 * 1000.0;
            let csv_delta_ms = sample.display_time_abs_ms - previous.display_time_abs_ms;
            // 两列均四位小数：延迟差和 DisplayTimeAbs 差的综合舍入误差<=0.0002ms。
            // 相对会话原点未知，因此只校验差值，不把 DisplayTimeAbs 当绝对 QPC。
            let tolerance_ms = 0.00021
                + 2000.0 / self.frequency as f64
                + sample.display_time_abs_ms.abs() * f64::EPSILON * 4.0;
            if (qpc_delta_ms - csv_delta_ms).abs() > tolerance_ms {
                self.update_candidate(now_qpc);
                return false;
            }
        }
        if !chain.history.push(sample.display_qpc) {
            return false;
        }
        if chain.displays.len() == MAX_FRAME_SAMPLES {
            chain.displays.pop_front();
        }
        chain.displays.push_back(sample);
        self.update_candidate(now_qpc);
        true
    }

    /// 以调用者提供的当前 QPC 选链；没有唯一可靠候选绝不混合链或续报旧值。
    pub(super) fn snapshot(&mut self, now_qpc: u64) -> DisplaySnapshot {
        let mut snapshot = DisplaySnapshot {
            pid: self.pid,
            swap_chain: None,
            display_surface: None,
            metrics: FrameMetrics::default(),
            generated_type: None,
            ambiguous: false,
        };
        if self.frequency == 0 || now_qpc < self.last_now {
            return snapshot;
        }
        self.last_now = now_qpc;
        self.prune_stale(now_qpc);
        let winner = self.update_candidate(now_qpc);
        if self.chains.len() > 1 {
            snapshot.ambiguous = true;
            let Some((_, since)) = self.candidate else {
                return snapshot;
            };
            if (now_qpc - since) as u128 * 4 < self.frequency as u128 {
                return snapshot;
            }
        }
        let Some(address) = winner else {
            return snapshot;
        };
        let chain = self
            .chains
            .iter()
            .find(|chain| chain.key == address)
            .unwrap();
        if !chain.has_interval(self.frequency) {
            return snapshot;
        }
        match address {
            TrackingKey::SwapChain(value) => snapshot.swap_chain = Some(value),
            TrackingKey::Surface { source, layer } => {
                snapshot.display_surface = Some((source, layer))
            }
        }
        snapshot.metrics = chain
            .history
            .metrics_within(self.frequency, now_qpc, PRESENTMON_STALE_SECONDS);
        snapshot.generated_type = chain.known_generated_type(self.frequency, now_qpc);
        snapshot.ambiguous = false;
        snapshot
    }

    fn prune_stale(&mut self, now: u64) {
        self.chains
            .retain(|chain| {
                is_fresh_within(
                    chain.history.last_timestamp(),
                    self.frequency,
                    now,
                    PRESENTMON_STALE_SECONDS,
                )
            });
        // 地址复用不能继承旧生命周期的主导稳定时间。
        if self
            .candidate
            .is_some_and(|(address, _)| !self.chains.iter().any(|chain| chain.key == address))
        {
            self.candidate = None;
        }
    }

    fn update_candidate(&mut self, now: u64) -> Option<TrackingKey> {
        let mut counts: Vec<(TrackingKey, usize)> = self
            .chains
            .iter()
            .map(|chain| (chain.key, chain.recent_count(self.frequency, now)))
            .filter(|(_, count)| *count != 0)
            .collect();
        counts.sort_unstable_by(|left, right| right.1.cmp(&left.1).then(left.0.cmp(&right.0)));
        let winner = counts.first().and_then(|&(address, count)| {
            // 整数比例比较：第一链至少是第二链实际显示数的 1.5 倍。
            (counts.len() == 1 || count * 2 >= counts[1].1 * 3).then_some(address)
        });
        match (winner, self.candidate) {
            (Some(address), Some((previous, _))) if address == previous => {}
            (Some(address), _) => self.candidate = Some((address, now)),
            (None, _) => self.candidate = None,
        }
        winner
    }
}

fn tracking_key(swap_chain: u64, source: Option<u32>, layer: Option<u32>) -> Option<TrackingKey> {
    if swap_chain != 0 {
        return Some(TrackingKey::SwapChain(swap_chain));
    }
    // 不用零地址兜底全局桶：无交换链地址时必须由明确的 VidPnSourceId/LayerIndex 定位显示面。
    // Vulkan 的 Composed: Copy with GPU GDI 路径通常是 SwapChainAddress=0、PresentId=0。
    Some(TrackingKey::Surface {
        source: source?,
        layer: layer?,
    })
}

fn optional_u64(fields: &[impl AsRef<str>], column: Option<usize>) -> Option<Option<u64>> {
    let Some(column) = column else {
        return Some(None);
    };
    match fields[column].as_ref().trim() {
        "" | "NA" => Some(None),
        value => value.parse().ok().map(Some),
    }
}

fn nonnegative_number(value: &str) -> Option<f64> {
    let value = value.trim().parse::<f64>().ok()?;
    (value.is_finite() && value >= 0.0).then_some(value)
}

fn parse_chain(value: &str) -> Option<u64> {
    let value = value.trim();
    if let Some(hex) = value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
    {
        u64::from_str_radix(hex, 16).ok()
    } else {
        value.parse().ok()
    }
}

fn optional_u32(fields: &[impl AsRef<str>], column: Option<usize>) -> Option<Option<u32>> {
    let Some(column) = column else {
        return Some(None);
    };
    match fields[column].as_ref().trim() {
        "" | "NA" => Some(None),
        value => value.parse().ok().map(Some),
    }
}

fn validated_csv_line(line: &str) -> Option<&str> {
    let line = line.strip_suffix('\n').unwrap_or(line);
    let line = line.strip_suffix('\r').unwrap_or(line);
    (line.len() <= MAX_CSV_BYTES && !line.contains(['\r', '\n', '\0'])).then_some(line)
}

/// 单行标准 CSV：支持 UTF-8、逗号、引号转义；拒绝未闭合引号与多行数据。
fn csv_fields(line: &str) -> Option<Vec<String>> {
    let mut characters = validated_csv_line(line)?.chars().peekable();
    let mut fields = Vec::new();
    loop {
        if fields.len() == MAX_CSV_COLUMNS {
            return None;
        }
        let mut field = String::new();
        if characters.peek() == Some(&'"') {
            characters.next();
            loop {
                match characters.next()? {
                    '"' if characters.peek() == Some(&'"') => {
                        characters.next();
                        field.push('"');
                    }
                    '"' => break,
                    character => field.push(character),
                }
            }
            if characters.peek().is_some_and(|character| *character != ',') {
                return None;
            }
        } else {
            while characters.peek().is_some_and(|character| *character != ',') {
                let character = characters.next()?;
                if character == '"' {
                    return None;
                }
                field.push(character);
            }
        }
        fields.push(field);
        if characters.next().is_none() {
            break;
        }
    }
    Some(fields)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FREQ: u64 = 1_000_000;
    const PID: u32 = 42;
    // 官方 2.6.0 默认 + qpc/frame-type/app-timing/display-metadata/display-time/frame-id 顺序。
    const OFFICIAL_HEADER: &str = "Application,ProcessID,SwapChainAddress,PresentRuntime,SyncInterval,PresentFlags,VidPnSourceId,LayerIndex,AllowsTearing,PresentMode,FrameType,TimeInQPC,MsBetweenSimulationStart,MsBetweenPresents,MsBetweenDisplayChange,MsInPresentAPI,MsRenderPresentLatency,MsUntilDisplayed,CPUStartQPC,MsBetweenAppStart,MsCPUBusy,MsCPUWait,MsGPULatency,MsGPUTime,MsGPUBusy,MsGPUWait,MsAnimationError,AnimationTime,MsFlipDelay,MsAllInputToPhotonLatency,MsClickToPhotonLatency,MsInstrumentedLatency,DisplayTimeAbs,FrameId,PresentId,AppFrameId";
    const SIMPLE_HEADER: &str = "Application,ProcessID,SwapChainAddress,TimeInQPC,MsUntilDisplayed,DisplayTimeAbs,FrameType";

    fn sample(chain: u64, qpc: u64) -> DisplaySample {
        DisplaySample {
            pid: PID,
            key: TrackingKey::SwapChain(chain),
            swap_chain: chain,
            present_qpc: qpc - 1_000,
            display_qpc: qpc,
            display_time_abs_ms: qpc as f64 / FREQ as f64 * 1000.0,
            generated_type: None,
            source: None,
            layer: None,
        }
    }

    fn close(actual: Option<f64>, expected: f64) {
        assert!((actual.unwrap() - expected).abs() < 1e-8);
    }

    #[test]
    #[ignore = "manual PresentMon CSV performance benchmark"]
    fn perf_presentmon_decode() {
        let header = CsvHeader::parse(OFFICIAL_HEADER).unwrap();
        let rows = ["Application", "Intel XeSS-FG", "AMD AFMF"].map(|kind| format!(
            "NanoStat.exe,42,0x000000000000ABCD,DXGI,1,0,0,1,0,Composed: Flip,{kind},1000000,NA,16.6667,16.6667,0.1000,1.2000,5.0000,900000,16.6667,16.0000,0.6667,1.0000,2.0000,1.0000,1.0000,NA,0.0000,NA,NA,NA,NA,123.4567,8,9,0"));
        for i in 0..5000 {
            std::hint::black_box(header.parse_row(&rows[i % 3], FREQ).unwrap());
        }
        for trial in 0..3 {
            let start = std::time::Instant::now();
            let mut tagged = 0;
            for i in 0..300_000 {
                let row = std::hint::black_box(rows[i % 3].as_str());
                let parsed = std::hint::black_box(header.parse_row(row, FREQ).unwrap());
                tagged += usize::from(parsed.generated_type.is_some());
            }
            assert_eq!(tagged, 200_000);
            println!("PERF_CSV trial={trial} rows=300000 ns={} tagged={tagged}", start.elapsed().as_nanos());
        }
    }

    #[test]
    fn official_order_reconstructs_present_not_cpu_start() {
        let header = CsvHeader::parse(OFFICIAL_HEADER).unwrap();
        let row = "NanoStat.exe,42,0x000000000000ABCD,DXGI,1,0,0,1,0,Composed: Flip,Application,1000000,NA,16.6667,16.6667,0.1000,1.2000,5.0000,900000,16.6667,16.0000,0.6667,1.0000,2.0000,1.0000,1.0000,NA,0.0000,NA,NA,NA,NA,123.4567,8,9,0";
        let result = header.parse_row(row, FREQ).unwrap();
        assert_eq!(result.pid, PID);
        assert_eq!(result.swap_chain, 0xabcd);
        assert_eq!(result.present_qpc, 1_000_000);
        assert_eq!(result.display_qpc, 1_005_000);
        assert_eq!(result.source, Some(0));
        assert_eq!(result.layer, Some(1));
        assert_eq!(result.generated_type, None);
    }

    #[test]
    fn unquoted_and_quoted_rows_preserve_frame_type_and_validation() {
        let header = CsvHeader::parse(SIMPLE_HEADER).unwrap();
        for label in ["Application", "Intel XeSS-FG", "AMD AFMF", "Repeated", "Unknown"] {
            let plain = format!("game.exe,42,0xabcd,1000000,5.0,12.0,{label}\r\n");
            let quoted = format!("\"游戏,\"\"名称\"\".exe\",42,0xabcd,1000000,5.0,12.0,\"{label}\"\r\n");
            let full_decoder = csv_fields(&plain).unwrap();
            let expected = header.parse_fields(&full_decoder, FREQ);
            assert_eq!(header.parse_row(&plain, FREQ), expected);
            assert_eq!(header.parse_row(&quoted, FREQ), expected);
        }
        for line in [
            "game.exe,42,0xabcd,1000000,5.0,12.0,AMD AFMF,",
            "game.exe,42,0xabcd,1000000,5.0,12.0,AMD AFMF\0",
            "game.exe,42,0xabcd,1000000,5.0,12.0,AMD\nAFMF",
            "game\".exe,42,0xabcd,1000000,5.0,12.0,AMD AFMF",
            "game.exe,42,0xabcd,1000000,5.0,12.0,\"AMD AFMF",
        ] {
            assert!(header.parse_row(line, FREQ).is_none());
        }
    }

    #[test]
    fn strict_header_rejects_missing_duplicate_and_cpu_alias() {
        for missing in [
            "ProcessID",
            "SwapChainAddress",
            "TimeInQPC",
            "MsUntilDisplayed",
            "DisplayTimeAbs",
        ] {
            assert!(CsvHeader::parse(&SIMPLE_HEADER.replace(missing, "Wrong")).is_none());
        }
        assert!(CsvHeader::parse(&SIMPLE_HEADER.replace("TimeInQPC", "CPUStartQPC")).is_none());
        assert!(CsvHeader::parse(&format!("{SIMPLE_HEADER},ProcessID")).is_none());
        assert!(CsvHeader::parse("TimeInQPC,CPUStartQPC").is_none());
        assert!(CsvHeader::parse(&format!("\u{feff}{SIMPLE_HEADER}\r\n")).is_some());
    }

    #[test]
    fn reordered_columns_and_utf8_escaped_application_are_supported() {
        let header = CsvHeader::parse(
            "DisplayTimeAbs,MsUntilDisplayed,TimeInQPC,SwapChainAddress,Application,ProcessID",
        )
        .unwrap();
        let result = header
            .parse_row(
                "500.0000,2.5,1000000,0XABC,\"游戏,\"\"测试\"\".exe\",42\r\n",
                FREQ,
            )
            .unwrap();
        assert_eq!(result.display_qpc, 1_002_500);
        assert_eq!(result.swap_chain, 0xabc);
        assert!(header
            .parse_row("500,2.5,1000000,0xABC,游戏,测试.exe,42", FREQ)
            .is_none());
    }

    #[test]
    fn missing_nonfinite_negative_and_zero_identifiers_do_not_create_display() {
        let header = CsvHeader::parse(SIMPLE_HEADER).unwrap();
        for value in ["NA", "NaN", "inf", "-1", "", "-inf"] {
            assert!(header
                .parse_row(&format!("a,42,0x1,1000000,{value},100,Application"), FREQ)
                .is_none());
            assert!(header
                .parse_row(&format!("a,42,0x1,1000000,1,{value},Application"), FREQ)
                .is_none());
        }
        for row in [
            "a,0,0x1,1000000,1,100,Application",
            "a,42,0x0,1000000,1,100,Application",
            "a,42,0x1,0,1,100,Application",
            "a,42,0x1,1000000,1,0,Application",
        ] {
            assert!(header.parse_row(row, FREQ).is_none());
        }
        assert!(header
            .parse_row("a,42,0x1,1000000,0,100,Application", FREQ)
            .is_some());
        assert!(header
            .parse_row("a,42,0x1,1000000,1,100,Application", 0)
            .is_none());
    }

    #[test]
    fn qpc_reconstruction_preserves_large_integer_and_rejects_overflow() {
        let header = CsvHeader::parse(SIMPLE_HEADER).unwrap();
        let present = (1u64 << 53) + 1;
        let row = format!("a,42,0x1,{present},0.0001,100,Application");
        assert_eq!(
            header.parse_row(&row, 10_000_000).unwrap().display_qpc,
            present + 1
        );
        let row = format!("a,42,0x1,{},1,100,Application", u64::MAX);
        assert!(header.parse_row(&row, FREQ).is_none());
        assert!(header
            .parse_row("a,42,0x1,1000000,1e300,100,Application", FREQ)
            .is_none());
    }

    #[test]
    fn only_official_generated_strings_are_known() {
        let header = CsvHeader::parse(SIMPLE_HEADER).unwrap();
        for value in [
            "Application",
            "NotSet",
            "Unknown",
            "DLSS",
            "FSR",
            "AMD FSR-FG",
            "Unspecified",
        ] {
            assert_eq!(
                header
                    .parse_row(&format!("a,42,1,1000000,1,100,{value}"), FREQ)
                    .unwrap()
                    .generated_type,
                None
            );
        }
        for value in ["Intel XeSS-FG", "AMD AFMF"] {
            assert_eq!(
                header
                    .parse_row(&format!("a,42,1,1000000,1,100,{value}"), FREQ)
                    .unwrap()
                    .generated_type,
                Some(value)
            );
        }
        assert!(header
            .parse_row("a,42,1,1000000,1,100,Repeated", FREQ)
            .is_none());
        let header = CsvHeader::parse(&format!("{SIMPLE_HEADER},Dropped")).unwrap();
        assert!(header
            .parse_row("a,42,1,1000000,1,100,Application,1", FREQ)
            .is_none());
    }

    #[test]
    fn malformed_or_unbounded_csv_is_rejected() {
        for row in [
            "\"unclosed",
            "\"closed\"junk,42",
            "un\"quoted,42",
            "a\nb",
            "a\0b",
        ] {
            assert!(csv_fields(row).is_none());
        }
        assert!(csv_fields(&"x".repeat(MAX_CSV_BYTES + 1)).is_none());
        assert!(csv_fields(&vec!["x"; MAX_CSV_COLUMNS + 1].join(",")).is_none());
        assert_eq!(csv_fields("\"\"\"\",x,").unwrap(), ["\"", "x", ""]);
    }

    #[test]
    fn metadata_can_be_missing_but_not_malformed() {
        let header =
            CsvHeader::parse(&format!("{SIMPLE_HEADER},VidPnSourceId,LayerIndex")).unwrap();
        let result = header
            .parse_row("a,42,1,1000000,1,100,Application,NA,", FREQ)
            .unwrap();
        assert_eq!((result.source, result.layer), (None, None));
        assert!(header
            .parse_row("a,42,1,1000000,1,100,Application,no,1", FREQ)
            .is_none());
    }

    #[test]
    fn pid_pollution_future_stale_and_nonmonotonic_are_rejected() {
        let mut tracker = DisplayTracker::new(PID, FREQ);
        let mut wrong = sample(1, FREQ);
        wrong.pid = 4;
        assert!(!tracker.ingest(wrong, FREQ));
        assert!(!tracker.ingest(sample(1, FREQ + 1), FREQ));
        assert!(!tracker.ingest(sample(1, FREQ), 6 * FREQ + 1));
        assert!(tracker.chains.is_empty());
        assert!(tracker.ingest(sample(1, FREQ), FREQ));
        assert!(!tracker.ingest(sample(1, FREQ), FREQ));
        assert!(!tracker.ingest(sample(1, FREQ - 1), FREQ));
        assert!(tracker.ingest(sample(1, FREQ + 100_000), FREQ + 100_000));
        close(tracker.snapshot(FREQ + 100_000).metrics.fps, 10.0);
        assert_eq!(tracker.snapshot(FREQ).metrics, FrameMetrics::default());
    }

    #[test]
    fn empty_single_and_short_span_remain_missing_but_low_fps_is_visible() {
        let mut tracker = DisplayTracker::new(PID, FREQ);
        assert_eq!(tracker.snapshot(FREQ).swap_chain, None);
        tracker.ingest(sample(1, FREQ), FREQ);
        assert_eq!(tracker.snapshot(FREQ).swap_chain, None);
        tracker.ingest(sample(1, FREQ + 10_000), FREQ + 10_000);
        assert_eq!(tracker.snapshot(FREQ + 10_000).swap_chain, None);
        tracker.ingest(sample(1, 2 * FREQ), 2 * FREQ);
        let snapshot = tracker.snapshot(2 * FREQ);
        assert_eq!(snapshot.swap_chain, Some(1));
        close(snapshot.metrics.fps, 2.0);
        // 两个样本足够显示 1FPS，不设置二十样本门槛。
        let mut low = DisplayTracker::new(PID, FREQ);
        low.ingest(sample(1, FREQ), FREQ);
        low.ingest(sample(1, 2 * FREQ), 2 * FREQ);
        close(low.snapshot(2 * FREQ).metrics.fps, 1.0);
    }

    #[test]
    fn same_display_across_sources_layers_or_rounding_is_deduplicated() {
        let mut tracker = DisplayTracker::new(PID, FREQ);
        let first = sample(1, FREQ);
        assert!(tracker.ingest(first, FREQ));
        let mut duplicate = first;
        duplicate.source = Some(2);
        duplicate.layer = Some(3);
        duplicate.present_qpc -= 10;
        duplicate.display_qpc += 1; // 不同 Present/四位小数重建的微小误差不能造新帧。
        assert!(!tracker.ingest(duplicate, FREQ + 1));
        assert_eq!(tracker.chains[0].displays.len(), 1);
    }

    #[test]
    fn multiple_actual_displays_of_one_present_are_not_present_deduplicated() {
        let mut tracker = DisplayTracker::new(PID, FREQ);
        let first = sample(1, FREQ);
        let mut second = sample(1, FREQ + 100_000);
        second.present_qpc = first.present_qpc;
        second.generated_type = Some("Intel XeSS-FG");
        assert!(tracker.ingest(first, FREQ));
        assert!(tracker.ingest(second, FREQ + 100_000));
        let snapshot = tracker.snapshot(FREQ + 100_000);
        close(snapshot.metrics.fps, 10.0);
        assert_eq!(snapshot.generated_type, Some("Intel XeSS-FG"));
    }

    #[test]
    fn inconsistent_relative_display_time_is_rejected() {
        let mut tracker = DisplayTracker::new(PID, FREQ);
        tracker.ingest(sample(1, FREQ), FREQ);
        let mut bad = sample(1, FREQ + 100_000);
        bad.display_time_abs_ms += 1.0;
        assert!(!tracker.ingest(bad, FREQ + 100_000));
        assert_eq!(tracker.chains[0].displays.len(), 1);
        // 会话原点可以不是 0，合法固定偏移不能被当作异常绝对 QPC。
        let mut valid = sample(1, FREQ + 100_000);
        valid.display_time_abs_ms += 0.0001;
        assert!(tracker.ingest(valid, FREQ + 100_000));
    }

    #[test]
    fn close_competing_chains_return_unknown_instead_of_mixed_fps() {
        let mut tracker = DisplayTracker::new(PID, FREQ);
        for index in 0..10 {
            let now = FREQ + index * 100_000;
            tracker.ingest(sample(1, now), now);
            tracker.ingest(sample(2, now), now);
        }
        let snapshot = tracker.snapshot(2 * FREQ);
        assert!(snapshot.ambiguous);
        assert_eq!(snapshot.swap_chain, None);
        assert_eq!(snapshot.metrics, FrameMetrics::default());
        assert_eq!(snapshot.generated_type, None);
    }

    #[test]
    fn dominant_chain_requires_250ms_continuous_evidence() {
        let mut tracker = DisplayTracker::new(PID, FREQ);
        tracker.ingest(sample(2, FREQ), FREQ);
        tracker.ingest(sample(1, FREQ), FREQ);
        tracker.ingest(sample(1, FREQ + 100_000), FREQ + 100_000);
        assert!(tracker.snapshot(FREQ + 349_999).ambiguous);
        let snapshot = tracker.snapshot(FREQ + 350_000);
        assert_eq!(snapshot.swap_chain, Some(1));
        close(snapshot.metrics.fps, 10.0);
        assert!(!snapshot.ambiguous);
        tracker.ingest(sample(2, FREQ + 400_000), FREQ + 400_000);
        assert!(tracker.snapshot(FREQ + 400_000).ambiguous);
        tracker.ingest(sample(1, FREQ + 500_000), FREQ + 500_000);
        assert!(tracker.snapshot(FREQ + 749_999).ambiguous);
        assert_eq!(tracker.snapshot(FREQ + 750_000).swap_chain, Some(1));
    }

    #[test]
    fn exact_dominance_threshold_and_recent_counts_are_used() {
        let mut tracker = DisplayTracker::new(PID, FREQ);
        for (chain, qpc) in [
            (1, FREQ),
            (2, FREQ),
            (1, FREQ + 100_000),
            (2, FREQ + 100_000),
            (1, FREQ + 200_000),
        ] {
            tracker.ingest(sample(chain, qpc), qpc);
        }
        assert_eq!(tracker.snapshot(FREQ + 450_000).swap_chain, Some(1)); // 3:2 恰为 1.5
                                                                          // 一链旧高频数据不永久压住新主链；选择按 now 的选链窗口，而非整个 low 历史。
        let now = 8 * FREQ;
        tracker.ingest(sample(2, now), now);
        tracker.ingest(sample(2, now + 100_000), now + 100_000);
        assert_eq!(tracker.snapshot(now + 100_000).swap_chain, Some(2));
    }

    #[test]
    fn chain_switch_keeps_independent_intervals() {
        let mut tracker = DisplayTracker::new(PID, FREQ);
        tracker.ingest(sample(1, FREQ), FREQ);
        tracker.ingest(sample(1, FREQ + 100_000), FREQ + 100_000);
        close(tracker.snapshot(FREQ + 100_000).metrics.fps, 10.0);
        let later = 6 * FREQ;
        tracker.ingest(sample(2, later), later);
        tracker.ingest(sample(2, later + 500_000), later + 500_000);
        let snapshot = tracker.snapshot(later + 500_000);
        assert_eq!(snapshot.swap_chain, Some(2));
        close(snapshot.metrics.fps, 2.0);
        close(snapshot.metrics.frame_time_ms, 500.0);
    }

    #[test]
    /// PresentMon 的 stdout 是块缓冲：整批行同时到达时，最早的行可能已超过两秒。
    /// 这类延迟不能当作样本过期清空历史，否则 1% / 0.1% Low 永远攒不满 100 / 1000 个间隔。
    fn buffered_batches_keep_history_past_two_seconds() {
        let mut tracker = DisplayTracker::new(PID, FREQ);
        // 一次性灌入三秒的量（每 10ms 一帧，共 300 个间隔），模拟一整批到达。
        let mut qpc = FREQ;
        for _ in 0..301 {
            assert!(tracker.ingest(sample(1, qpc), qpc));
            qpc += 10_000;
        }
        // 下一批直到 4 秒后才到：间隔 3 秒 < 5 秒容忍上限。
        let gap_now = qpc + 4 * FREQ;
        let snapshot = tracker.snapshot(gap_now);
        assert_eq!(tracker.chains.len(), 1, "批次延迟不得清空链历史");
        assert!(snapshot.metrics.fps.is_some(), "延迟批次仍可发布帧率");
        assert!(
            snapshot.metrics.fps_1pct.is_some(),
            "已攒满的 1% Low 不能在批次间隙丢失"
        );
        // 超过容忍上限仍必须作废，绝不续报旧值。
        let expired = gap_now + PRESENTMON_STALE_SECONDS * FREQ;
        assert_eq!(tracker.snapshot(expired).metrics.frame_time_ms, None);
    }

    #[test]
    fn staleness_and_address_reuse_reset_old_history() {
        let mut tracker = DisplayTracker::new(PID, FREQ);
        tracker.ingest(sample(1, FREQ), FREQ);
        tracker.ingest(sample(1, 2 * FREQ), 2 * FREQ);
        close(tracker.snapshot(6 * FREQ).metrics.fps, 1.0);
        assert_eq!(tracker.snapshot(7 * FREQ + 1).swap_chain, None);
        assert!(tracker.chains.is_empty());
        tracker.ingest(sample(1, 9 * FREQ), 9 * FREQ);
        assert_eq!(tracker.snapshot(9 * FREQ).swap_chain, None);
        tracker.ingest(sample(1, 9 * FREQ + 100_000), 9 * FREQ + 100_000);
        close(
            tracker.snapshot(9 * FREQ + 100_000).metrics.frame_time_ms,
            100.0,
        );
    }

    #[test]
    fn generated_label_expires_before_display_fps() {
        let mut tracker = DisplayTracker::new(PID, FREQ);
        let mut generated = sample(1, FREQ);
        generated.generated_type = Some("Intel XeSS-FG");
        assert!(tracker.ingest(generated, FREQ));
        assert!(tracker.ingest(sample(1, FREQ + 100_000), FREQ + 100_000));
        let cutoff = FREQ * (1 + GENERATED_TYPE_STALE_SECONDS);
        assert_eq!(tracker.snapshot(cutoff).generated_type, Some("Intel XeSS-FG"));
        assert!(tracker.ingest(sample(1, cutoff + 1), cutoff + 1));
        let after_cutoff = tracker.snapshot(cutoff + 1);
        assert_eq!(after_cutoff.generated_type, None);
        assert!(after_cutoff.metrics.fps.is_some());
    }

    #[test]
    fn known_generated_label_expires_and_conflicts_are_unknown() {
        let mut tracker = DisplayTracker::new(PID, FREQ);
        let mut generated = sample(1, FREQ);
        generated.generated_type = Some("Intel XeSS-FG");
        tracker.ingest(generated, FREQ);
        tracker.ingest(sample(1, FREQ + 100_000), FREQ + 100_000);
        assert_eq!(
            tracker.snapshot(FREQ + 100_000).generated_type,
            Some("Intel XeSS-FG")
        );
        let mut other = sample(1, FREQ + 200_000);
        other.generated_type = Some("AMD AFMF");
        tracker.ingest(other, FREQ + 200_000);
        assert_eq!(tracker.snapshot(FREQ + 200_000).generated_type, None);
        tracker.ingest(sample(1, 3 * FREQ + 100_000), 3 * FREQ + 100_000);
        tracker.ingest(sample(1, 3 * FREQ + 300_000), 3 * FREQ + 300_000);
        assert_eq!(tracker.snapshot(3 * FREQ + 300_000).generated_type, None);
    }

    #[test]
    fn sample_and_chain_memory_are_bounded_and_evicted_chain_restarts() {
        let mut tracker = DisplayTracker::new(PID, FREQ);
        for index in 0..3000 {
            let qpc = FREQ + index * 100;
            assert!(tracker.ingest(sample(1, qpc), qpc));
        }
        assert_eq!(tracker.chains[0].displays.len(), MAX_FRAME_SAMPLES);
        close(tracker.snapshot(FREQ + 299_900).metrics.frame_time_ms, 0.1);
        for chain in 2..=MAX_CHAINS as u64 + 1 {
            let qpc = 2 * FREQ + chain;
            tracker.ingest(sample(chain, qpc), qpc);
        }
        assert_eq!(tracker.chains.len(), MAX_CHAINS);
        assert!(!tracker
            .chains
            .iter()
            .any(|chain| chain.key == TrackingKey::SwapChain(1)));
        tracker.ingest(sample(1, 2 * FREQ + 100), 2 * FREQ + 100);
        assert_eq!(tracker.chains.len(), MAX_CHAINS);
        assert_eq!(
            tracker
                .chains
                .iter()
                .find(|chain| chain.key == TrackingKey::SwapChain(1))
                .unwrap()
                .displays
                .len(),
            1
        );
    }

    #[test]
    fn reused_address_cannot_inherit_stability_without_a_stale_snapshot() {
        let mut tracker = DisplayTracker::new(PID, FREQ);
        tracker.ingest(sample(1, FREQ), FREQ);
        tracker.ingest(sample(1, FREQ + 100_000), FREQ + 100_000);
        assert_eq!(tracker.candidate, Some((TrackingKey::SwapChain(1), FREQ)));
        // 无中间 snapshot，下一批样本自己清除过期生命周期。
        let late = 7 * FREQ;
        tracker.ingest(sample(1, late), late);
        assert_eq!(tracker.candidate, Some((TrackingKey::SwapChain(1), late)));
        tracker.ingest(sample(2, late), late);
        tracker.ingest(sample(1, late + 100_000), late + 100_000);
        assert!(tracker.snapshot(late + 349_999).ambiguous);
        assert_eq!(tracker.snapshot(late + 350_000).swap_chain, Some(1));
    }

    #[test]
    fn four_decimal_latency_and_display_rounding_are_tolerated() {
        let header = CsvHeader::parse(SIMPLE_HEADER).unwrap();
        let frequency = 10_000_000;
        let mut tracker = DisplayTracker::new(PID, frequency);
        // 不同列独立四舍五入，差值只相差 0.0001ms，不应拒绝真实显示。
        for row in [
            "a,42,1,10000000,1.2345,1.2346,Application",
            "a,42,1,11000000,2.2346,102.2345,Application",
        ] {
            let display = header.parse_row(row, frequency).unwrap();
            assert!(tracker.ingest(display, display.display_qpc));
        }
        assert_eq!(tracker.chains[0].displays.len(), 2);
        close(tracker.snapshot(11_100_000).metrics.frame_time_ms, 101.0001);
    }

    #[test]
    fn zero_chain_requires_explicit_surface_and_valid_present_id_format() {
        let header = CsvHeader::parse(&format!(
            "{SIMPLE_HEADER},VidPnSourceId,LayerIndex,PresentId"
        ))
        .unwrap();
        for suffix in ["NA,1,9", "0,NA,9", "NA,NA,9", "0,1,wrong"] {
            assert!(header
                .parse_row(&format!("a,42,0,1000000,1,100,Application,{suffix}"), FREQ)
                .is_none());
        }
        for suffix in ["0,1,9", "0,1,0", "0,1,NA", "0,0,0"] {
            let result = header
                .parse_row(&format!("a,42,0,1000000,1,100,Application,{suffix}"), FREQ)
                .unwrap();
            assert!(matches!(result.key, TrackingKey::Surface { .. }));
            assert_eq!(result.swap_chain, 0);
        }
        let result = header
            .parse_row("a,42,0,1000000,1,100,Application,0,1,9", FREQ)
            .unwrap();
        assert_eq!(
            result.key,
            TrackingKey::Surface {
                source: 0,
                layer: 1
            }
        );
        let mut forged = result;
        forged.key = TrackingKey::SwapChain(1);
        assert!(!DisplayTracker::new(PID, FREQ).ingest(forged, result.display_qpc));
    }

    #[test]
    fn surfaces_never_collide_with_swap_chains_or_other_surfaces() {
        let header = CsvHeader::parse(&format!(
            "{SIMPLE_HEADER},VidPnSourceId,LayerIndex,PresentId"
        ))
        .unwrap();
        let mut tracker = DisplayTracker::new(PID, FREQ);
        for index in 0..3 {
            let qpc = FREQ + index * 100_000;
            for (chain, source, layer) in [(1, 0, 1), (0, 0, 1), (0, 1, 0)] {
                let row = format!(
                    "a,42,{chain},{qpc},0,{},Application,{source},{layer},1",
                    qpc / 1000
                );
                let result = header.parse_row(&row, FREQ).unwrap();
                assert!(tracker.ingest(result, qpc));
            }
        }
        assert_eq!(tracker.chains.len(), 3);
        let snapshot = tracker.snapshot(FREQ + 200_000);
        assert!(snapshot.ambiguous);
        assert_eq!(snapshot.swap_chain, None);
        assert_eq!(snapshot.display_surface, None);
        assert_eq!(snapshot.metrics, FrameMetrics::default());
    }

    #[test]
    fn actual_260_fixture_header_and_surface_rows_decode_without_swapchain_claim() {
        // 来自真实 pm-zzz-contract-utf8.csv 的第1/2/3598/3599行。
        // 该抓取有 ETW loss，仅用作协议回归，不作为无损帧率验收。
        let header = CsvHeader::parse("Application,ProcessID,SwapChainAddress,PresentRuntime,SyncInterval,PresentFlags,VidPnSourceId,LayerIndex,AllowsTearing,PresentMode,FrameType,TimeInQPC,MsBetweenSimulationStart,MsBetweenPresents,MsBetweenDisplayChange,MsInPresentAPI,MsRenderPresentLatency,MsUntilDisplayed,CPUStartQPC,MsBetweenAppStart,MsCPUBusy,MsCPUWait,MsAnimationError,AnimationTime,MsFlipDelay,MsInstrumentedLatency,DisplayTimeAbs,FrameId,PresentId,AppFrameId").unwrap();
        assert!(header.parse_row("ZenlessZoneZero.exe,21896,0x0,Other,-1,0,0,0,0,Composed: Flip,Application,272057978110,NA,2181.24479999999994,NA,0.00000000000000,4.86910000000000,NA,272036165662,2181.2448,2181.2448,0.0000,NA,NA,NA,NA,NA,41,0,0", 10_000_000).is_none());
        let rows = [
            "ZenlessZoneZero.exe,21896,0x0,Other,0,0,0,2,1,Hardware Composed: Independent Flip,Application,272248998644,NA,5.94900000000000,5.92130000000000,0.00000000000000,3.15290000000000,3.3039,272248939154,5.9490,5.9490,0.0000,-0.4442,27038.6272,NA,NA,27047.8801,3780,2408,0",
            "ZenlessZoneZero.exe,21896,0x0,Other,0,0,0,2,1,Hardware Composed: Independent Flip,Application,272249071823,NA,7.31790000000000,7.33960000000000,0.00000000000000,3.16600000000000,3.3256,272248998644,7.3179,7.3179,0.0000,-1.3906,27044.5762,NA,NA,27055.2197,3781,2409,0",
        ];
        let mut tracker = DisplayTracker::new(21896, 10_000_000);
        let mut now = 0;
        for row in rows {
            let display = header.parse_row(row, 10_000_000).unwrap();
            assert_eq!(
                display.key,
                TrackingKey::Surface {
                    source: 0,
                    layer: 2
                }
            );
            assert_eq!(display.generated_type, None);
            now = display.display_qpc + 1_000_000;
            assert!(tracker.ingest(display, now));
        }
        // 两行仅7.3ms，仍应缺测而不是把不足观测跨度变成 FPS。
        assert_eq!(tracker.snapshot(now).metrics, FrameMetrics::default());
        close(
            tracker.chains[0]
                .history
                .metrics(10_000_000, now)
                .frame_time_ms,
            7.3396,
        );
        // 表明 surface 的单独测试数据有>=50ms跨度，允许指标但绝不伪造交换链地址。
        let previous = *tracker.chains[0].displays.back().unwrap();
        let extra = DisplaySample {
            display_qpc: previous.display_qpc + 1_000_000,
            present_qpc: previous.display_qpc,
            display_time_abs_ms: previous.display_time_abs_ms + 100.0,
            ..previous
        };
        assert!(tracker.ingest(extra, extra.display_qpc + 1_000_000));
        let snapshot = tracker.snapshot(extra.display_qpc + 1_000_000);
        assert_eq!(snapshot.swap_chain, None);
        assert_eq!(snapshot.display_surface, Some((0, 2)));
        assert!(snapshot.metrics.fps.is_some());
    }

    #[test]
    /// 真实 Longshot（Vulkan，经 RTX Encore）抓包：SwapChainAddress=0、PresentId=0，
    /// 只由 VidPnSourceId/LayerIndex 明确给出显示面；这类行此前被全部丢弃导致没有 FPS。
    fn actual_longshot_vulkan_gpu_gdi_rows_track_surface_without_present_id() {
        let header = CsvHeader::parse(
            "Application,ProcessID,SwapChainAddress,PresentRuntime,SyncInterval,PresentFlags,VidPnSourceId,LayerIndex,AllowsTearing,PresentMode,FrameType,TimeInQPC,MsBetweenSimulationStart,MsBetweenPresents,MsBetweenDisplayChange,MsInPresentAPI,MsRenderPresentLatency,MsUntilDisplayed,CPUStartQPC,MsBetweenAppStart,MsCPUBusy,MsCPUWait,MsAnimationError,AnimationTime,MsFlipDelay,MsInstrumentedLatency,DisplayTimeAbs,FrameId,PresentId,AppFrameId",
        )
        .unwrap();
        let captured = "longshot-game.exe,19324,0x0,Other,-1,0,0,0,0,Composed: Copy with GPU GDI,Application,676690220634,NA,10.81330000000000,13.89060000000000,0.00000000000000,0.35360000000000,12.9276,676690112501,10.8133,10.8133,0.0000,NA,13.6565,NA,NA,37.3974,5,0,0";
        const QPC_FREQ: u64 = 10_000_000;
        let parsed = header.parse_row(captured, QPC_FREQ).unwrap();
        assert_eq!(parsed.key, TrackingKey::Surface { source: 0, layer: 0 });
        assert_eq!(parsed.swap_chain, 0);
        assert_eq!(parsed.display_qpc, 676690220634 + 129_276);

        // 连续显示面行必须能组成 FPS；零地址但缺 source/layer 的行仍被拒绝。
        let mut tracker = DisplayTracker::new(19324, QPC_FREQ);
        let row = |step: u64| {
            format!(
                "longshot-game.exe,19324,0x0,Other,-1,0,0,0,0,Composed: Copy with GPU GDI,Application,{},NA,10.0,10.0,0.0,0.5,5.0,0,10.0,10.0,0.0,NA,10.0,NA,NA,{:.4},1,0,0",
                1_000_000 + step * 100_000,
                100.0 + step as f64 * 10.0
            )
        };
        for step in 0..8 {
            let sample = header.parse_row(&row(step), QPC_FREQ).unwrap();
            let display = sample.display_qpc;
            assert!(tracker.ingest(sample, display));
        }
        let snapshot = tracker.snapshot(1_000_000 + 8 * 100_000);
        assert_eq!(snapshot.swap_chain, None);
        assert_eq!(snapshot.display_surface, Some((0, 0)));
        close(snapshot.metrics.fps, 100.0);
        close(snapshot.metrics.frame_time_ms, 10.0);
        assert!(!snapshot.ambiguous);
    }

    #[test]
    fn invalid_tracker_clock_never_creates_metrics() {
        let mut zero_clock = DisplayTracker::new(PID, 0);
        assert!(!zero_clock.ingest(sample(1, FREQ), FREQ));
        assert_eq!(zero_clock.snapshot(FREQ).metrics, FrameMetrics::default());
        let mut zero_pid = DisplayTracker::new(0, FREQ);
        assert!(!zero_pid.ingest(sample(1, FREQ), FREQ));
    }
}
