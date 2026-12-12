//! 不依赖 ETW、QPC 查询或全局状态的帧间隔统计。
//!
//! FPS 使用最近约 2 秒（保留跨窗口边界的一个间隔）；平均帧间隔与 low
//! 使用保留的整个有界历史。low = nearest-rank p99 / p99.9 帧间隔的倒数，
//! 分别至少需要 100 / 1000 个有效间隔，不声称复刻任何第三方工具的算法。
//! 无显式暂停/切目标信号时，长间隔就是观测到的卡顿，不能凭 500ms 阈值删除。

use std::collections::VecDeque;

pub(super) const MAX_FRAME_SAMPLES: usize = 2048;
const FPS_WINDOW_SECONDS: u64 = 2;
const STALE_AFTER_SECONDS: u64 = 2;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct FrameMetrics {
    pub fps: Option<f64>,
    pub fps_1pct: Option<f64>,
    pub fps_01pct: Option<f64>,
    pub frame_time_ms: Option<f64>,
}

/// 只接受严格递增且非零的事件时间戳；重复/乱序事件不生成零间隔或伪大间隔。
#[derive(Debug, Default)]
pub(super) struct FrameHistory {
    timestamps: VecDeque<u64>,
}

impl FrameHistory {
    /// 插入严格递增的有效时间戳，拒绝重复、乱序和零值。
    pub fn push(&mut self, timestamp: u64) -> bool {
        if timestamp == 0 || self.last_timestamp().is_some_and(|last| timestamp <= last) {
            return false;
        }
        if self.timestamps.len() == MAX_FRAME_SAMPLES {
            self.timestamps.pop_front();
        }
        self.timestamps.push_back(timestamp);
        true
    }

    /// 返回最近一个已接受的时间戳。
    pub fn last_timestamp(&self) -> Option<u64> {
        self.timestamps.back().copied()
    }

    /// 根据显式时钟参数计算 FPS、百分位 low 和平均帧间隔。
    pub fn metrics(&self, frequency: u64, now: u64) -> FrameMetrics {
        self.metrics_within(frequency, now, STALE_AFTER_SECONDS)
    }

    /// 同上，但由调用方指定容忍的样本年龄上限。
    pub fn metrics_within(&self, frequency: u64, now: u64, stale_seconds: u64) -> FrameMetrics {
        if !is_fresh_within(self.last_timestamp(), frequency, now, stale_seconds)
            || self.timestamps.len() < 2
        {
            return FrameMetrics::default();
        }

        // push() 的单调不变量保证差值严格为正；不按帧间隔长度过滤。
        let mut intervals_ms: Vec<f64> = self
            .timestamps
            .iter()
            .zip(self.timestamps.iter().skip(1))
            .map(|(&first, &last)| (last - first) as f64 / frequency as f64 * 1000.0)
            .collect();
        let frame_time_ms = Some(intervals_ms.iter().sum::<f64>() / intervals_ms.len() as f64);
        intervals_ms.sort_by(f64::total_cmp);

        FrameMetrics {
            fps: self.window_fps(frequency),
            fps_1pct: percentile_low(&intervals_ms, 100),
            fps_01pct: percentile_low(&intervals_ms, 1000),
            frame_time_ms,
        }
    }

    /// 使用约两秒窗口及跨边界锚点计算事件发生速率。
    fn window_fps(&self, frequency: u64) -> Option<f64> {
        let last = self.last_timestamp()?;
        let window_ticks = frequency.saturating_mul(FPS_WINDOW_SECONDS);
        let mut first = last;
        let mut intervals = 0usize;
        for &timestamp in self.timestamps.iter().rev().skip(1) {
            first = timestamp;
            intervals += 1;
            // 保留跨过窗口起点的锚点：即便单个间隔超过 2 秒，也不能把卡顿丢掉。
            if last - timestamp >= window_ticks {
                break;
            }
        }
        let span_seconds = (last - first) as f64 / frequency as f64;
        if intervals > 0 && span_seconds >= 0.05 {
            Some(intervals as f64 / span_seconds)
        } else {
            None
        }
    }
}

/// 时钟无效、事件来自未来、最近事件过期均视为缺测，绝不使用旧窗口续报 FPS。
pub(super) fn is_fresh(last: Option<u64>, frequency: u64, now: u64) -> bool {
    is_fresh_within(last, frequency, now, STALE_AFTER_SECONDS)
}

/// PresentMon 的 stdout 是块缓冲：一整批行同时到达时，最早的行龄可达数秒。
/// 这份延迟只影响实时性、不影响帧间隔本身的准确性，因此单独放宽它自己的通道。
pub(super) const PRESENTMON_STALE_SECONDS: u64 = 5;

/// 按调用方给出的容忍秒数判断样本是否仍可参与统计。
pub(super) fn is_fresh_within(last: Option<u64>, frequency: u64, now: u64, seconds: u64) -> bool {
    if frequency == 0 {
        return false;
    }
    last.and_then(|timestamp| now.checked_sub(timestamp))
        .is_some_and(|age| age <= frequency.saturating_mul(seconds))
}

/// ceil(n * 0.99/0.999) 的整数 nearest-rank，避免浮点边界偏一。
fn percentile_low(sorted_ms: &[f64], denominator: usize) -> Option<f64> {
    let count = sorted_ms.len();
    if count < denominator {
        return None;
    }
    let rank = count - count / denominator;
    Some(1000.0 / sorted_ms[rank - 1])
}

#[cfg(test)]
mod tests {
    use super::*;

    const FREQ: u64 = 1_000_000;

    /// 测试工具：从明确的正帧间隔构造历史，不修改全局状态。
    fn from_intervals(intervals: impl IntoIterator<Item = u64>) -> FrameHistory {
        let mut history = FrameHistory::default();
        let mut timestamp = 1_000_000;
        history.push(timestamp);
        for interval in intervals {
            timestamp += interval;
            history.push(timestamp);
        }
        history
    }

    /// 测试工具：在末帧发生时计算当前指标。
    fn current_metrics(history: &FrameHistory) -> FrameMetrics {
        history.metrics(FREQ, history.last_timestamp().unwrap())
    }

    /// 测试工具：按固定绝对误差核对独立预期值。
    fn close(actual: Option<f64>, expected: f64) {
        assert!((actual.unwrap() - expected).abs() < 1e-8);
    }

    #[test]
    /// 验证等间隔序列的速率、均值和两个百分位。
    fn constant_intervals_produce_independent_expected_values() {
        let history = from_intervals(std::iter::repeat(10_000).take(1000));
        let stats = current_metrics(&history);
        close(stats.fps, 100.0);
        close(stats.frame_time_ms, 10.0);
        close(stats.fps_1pct, 100.0);
        close(stats.fps_01pct, 100.0);
    }

    #[test]
    /// 验证百分位门槛按有效间隔而非时间戳数量判断。
    fn lows_require_interval_counts_not_timestamp_counts() {
        let below_one = from_intervals(std::iter::repeat(10_000).take(99));
        assert_eq!(current_metrics(&below_one).fps_1pct, None);
        let exactly_one = from_intervals(std::iter::repeat(10_000).take(100));
        close(current_metrics(&exactly_one).fps_1pct, 100.0);
        let below_point_one = from_intervals(std::iter::repeat(10_000).take(999));
        assert_eq!(current_metrics(&below_point_one).fps_01pct, None);
        let exactly_point_one = from_intervals(std::iter::repeat(10_000).take(1000));
        close(current_metrics(&exactly_point_one).fps_01pct, 100.0);
    }

    #[test]
    /// 验证最近秩百分位不被替换成最慢子集均值。
    fn nearest_rank_is_not_worst_subset_mean() {
        let history = from_intervals(
            std::iter::repeat(10_000)
                .take(98)
                .chain([500_000, 1_000_000]),
        );
        let stats = current_metrics(&history);
        // 一百个间隔的 p99 取第九十九项（五百毫秒），不是最慢的一秒间隔。
        close(stats.fps_1pct, 2.0);
        close(stats.frame_time_ms, 24.8);
        let thousand = from_intervals(
            std::iter::repeat(10_000)
                .take(998)
                .chain([500_000, 1_000_000]),
        );
        close(current_metrics(&thousand).fps_01pct, 2.0);
    }

    #[test]
    /// 验证超过五百毫秒或整个速率窗口的卡顿仍保留。
    fn long_stalls_are_not_automatically_discarded() {
        let history = from_intervals(
            std::iter::repeat(10_000)
                .take(98)
                .chain([600_000, 3_000_000]),
        );
        let stats = current_metrics(&history);
        close(stats.fps_1pct, 1000.0 / 600.0);
        close(stats.frame_time_ms, 45.8);
        // 最后一个间隔跨过整个速率窗口，仍须纳入测量。
        close(stats.fps, 1.0 / 3.0);
    }

    #[test]
    /// 验证重复、非单调和零时间戳不能制造假间隔。
    fn duplicate_non_monotonic_and_zero_timestamps_do_not_fabricate_intervals() {
        let mut history = FrameHistory::default();
        assert!(!history.push(0));
        assert!(history.push(100_000));
        assert!(!history.push(100_000));
        assert!(!history.push(90_000));
        assert!(history.push(200_000));
        let stats = current_metrics(&history);
        close(stats.fps, 10.0);
        close(stats.frame_time_ms, 100.0);
        assert_eq!(history.timestamps.len(), 2);
        assert_eq!(stats.fps_1pct, None);
    }

    #[test]
    /// 验证过期、未来时间戳和无效时钟整组缺测。
    fn stale_future_and_invalid_clock_samples_are_missing() {
        let history = from_intervals(std::iter::repeat(10_000).take(1000));
        let last = history.last_timestamp().unwrap();
        assert_ne!(
            history.metrics(FREQ, last + 2 * FREQ),
            FrameMetrics::default()
        );
        assert_eq!(
            history.metrics(FREQ, last + 2 * FREQ + 1),
            FrameMetrics::default()
        );
        assert_eq!(history.metrics(FREQ, last - 1), FrameMetrics::default());
        assert_eq!(history.metrics(0, last), FrameMetrics::default());
    }

    #[test]
    /// 验证空历史或单个时间戳不能生成帧间隔。
    fn empty_or_one_timestamp_is_missing() {
        let mut history = FrameHistory::default();
        assert_eq!(history.metrics(FREQ, FREQ), FrameMetrics::default());
        history.push(FREQ);
        assert_eq!(history.metrics(FREQ, FREQ), FrameMetrics::default());
    }

    #[test]
    /// 验证短间隔不被过滤且历史容量有界。
    fn short_valid_intervals_are_not_filtered_and_history_is_bounded() {
        let history = from_intervals(std::iter::repeat(100).take(3000));
        assert_eq!(history.timestamps.len(), MAX_FRAME_SAMPLES);
        let stats = current_metrics(&history);
        close(stats.frame_time_ms, 0.1);
        close(stats.fps_01pct, 10_000.0);
    }

    #[test]
    /// 验证 low 保留的历史长于短 FPS 窗口。
    fn lows_retain_history_older_than_the_short_fps_window() {
        let history = from_intervals(
            [600_000, 600_000]
                .into_iter()
                .chain(std::iter::repeat(30_000).take(100)),
        );
        // 卡顿后有三秒正常帧：短速率窗口不含旧卡顿，p99 仍保留。
        let stats = current_metrics(&history);
        close(stats.fps, 1000.0 / 30.0);
        close(stats.fps_1pct, 1000.0 / 600.0);
    }
}
