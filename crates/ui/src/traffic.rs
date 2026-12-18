use super::*;
use component::chart::AreaChart;
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

pub(super) const PERIOD: Duration = Duration::from_secs(1);
const SPANS: [u64; 5] = [60, 300, 1800, 7200, 86400];
const MAX_POINTS: usize = 360;

#[derive(Clone)]
struct Sample {
    at: Instant,
    elapsed: Duration,
    bytes: i64,
}

#[derive(Clone, Default)]
pub(super) struct History {
    previous: i64,
    samples: VecDeque<Sample>,
    views: [Series; SPANS.len()],
}
impl Global for History {}

#[derive(Clone, Default)]
pub(super) struct Series {
    points: Vec<(u64, i64)>,
    peak: i64,
    bytes: i64,
    average: i64,
    current: i64,
}

fn per_second(bytes: i64, elapsed: Duration) -> i64 {
    (bytes as f64 / elapsed.as_secs_f64()) as i64
}

impl History {
    pub(super) fn sample(&mut self, now: Instant, elapsed: Duration, total: i64) -> bool {
        if total == 0 {
            return false;
        }
        let bytes = total - self.previous;
        self.previous = total;
        self.samples.push_back(Sample {
            at: now,
            elapsed,
            bytes,
        });
        while self
            .samples
            .front()
            .is_some_and(|s| now.duration_since(s.at).as_secs() >= SPANS[4])
        {
            self.samples.pop_front();
        }
        // Project once per sample, never rescan a day of history per table refresh.
        let samples = self.samples.make_contiguous();
        for (series, seconds) in self.views.iter_mut().zip(SPANS) {
            let start = samples.partition_point(|s| now.duration_since(s.at).as_secs() >= seconds);
            *series = Series::from_samples(now, &samples[start..]);
        }
        true
    }

    pub(super) fn recent(&self) -> &Series {
        &self.views[0]
    }
    pub(super) fn range(&self, index: usize) -> &Series {
        &self.views[index + 1]
    }
}

impl Series {
    fn from_samples(now: Instant, samples: &[Sample]) -> Self {
        let mut series = Self::default();
        let mut duration = Duration::ZERO;
        // Bin from the newest edge so a partial bucket stays at the left.
        for chunk in samples.rchunks(samples.len().div_ceil(MAX_POINTS)).rev() {
            let mut elapsed = Duration::ZERO;
            let mut bytes = 0;
            for s in chunk {
                bytes += s.bytes;
                elapsed += s.elapsed;
                series.current = per_second(s.bytes, s.elapsed);
                series.peak = series.peak.max(series.current);
            }
            series.bytes += bytes;
            duration += elapsed;
            let age = now.duration_since(chunk[chunk.len() - 1].at).as_secs();
            series.points.push((age, per_second(bytes, elapsed)));
        }
        series.average = per_second(series.bytes, duration);
        series
    }

    pub(super) fn has_data(&self) -> bool {
        !self.points.is_empty()
    }
    pub(super) fn peak_rate(&self) -> i64 {
        self.peak
    }
    pub(super) fn readings(&self) -> [(&'static str, String); 4] {
        [
            (t::CURRENT_RATE, list::rate(self.current)),
            (t::PEAK, list::rate(self.peak)),
            (t::AVERAGE, list::rate(self.average)),
            (t::VOLUME, list::bytes(self.bytes)),
        ]
    }

    pub(super) fn graph(&self, mini: bool, cx: &App) -> AnyElement {
        if self.points.len() < 2 {
            return h_flex()
                .size_full()
                .items_center()
                .justify_center()
                .when(!mini, |v| v.child(kit::ShimmerHint::new(t::SAMPLING)))
                .into_any_element();
        }
        let color = cx.theme().chart_1;
        let fill = linear_gradient(
            180.,
            linear_color_stop(color.opacity(if mini { 0.30 } else { 0.34 }), 0.0),
            linear_color_stop(color.opacity(0.02), 1.0),
        );
        // 使用 gpui-kit 原生 AreaChart：自然样条曲线 + 自上而下垂直渐变填充 + 虚线参考网格。
        // 统计页额外叠加均值参考线，帮助一眼对比瞬时波动与时段均速。
        AreaChart::new(self.points.clone())
            .id(if mini {
                "speed-preview"
            } else {
                "speed-history"
            })
            .accessibility_label(t::NETWORK)
            .x(|(age, _)| t::elapsed(*age))
            .y(|(_, speed)| *speed as f64)
            .name(t::CURRENT_RATE)
            .natural()
            .stroke(color)
            .fill(fill)
            .grid(!mini)
            .grid_columns(6)
            .grid_dashed(true)
            .x_axis(!mini)
            .x_tick_count(6.min(self.points.len()))
            .y_axis(!mini)
            .y_tick_count(5)
            .y_domain(0., self.peak.max(4) as f64 * 1.15)
            .y_tick_format(|speed| list::rate(speed as i64))
            .when(!mini && self.average > 0, |chart| {
                chart.reference_line(self.average as f64)
            })
            .interactive(!mini)
            .tooltip_value(|(_, speed), _, _| list::rate(*speed).into())
            .tooltip_value_color(move |_, _, _| color)
            .appear(false)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{History, Instant, MAX_POINTS, PERIOD, Sample, Series};
    #[test]
    fn idle_resume_and_expiration() {
        let mut h = History::default();
        let start = Instant::now();
        assert!(!h.sample(start, PERIOD, 0));
        assert!(!h.recent().has_data());
        h.sample(start + PERIOD, PERIOD, 90);
        h.sample(start + PERIOD * 2, PERIOD, 90);
        h.sample(start + PERIOD * 4, PERIOD * 2, 150);
        assert_eq!(h.recent().points, [(3, 90), (2, 0), (0, 30)]);
        assert_eq!(h.recent().average, 37);
        h.sample(start + PERIOD * 62, PERIOD, 150);
        assert_eq!(h.recent().bytes, 60);
        assert_eq!(h.range(0).bytes, 150);
        h.sample(start + PERIOD * 86470, PERIOD, 150);
        assert_eq!(h.range(3).bytes, 0);
    }
    #[test]
    fn long_windows_bound_points_without_losing_peaks_or_bytes() {
        let now = Instant::now();
        let samples: Vec<_> = (0..1000)
            .map(|i| Sample {
                at: now + PERIOD * i,
                elapsed: PERIOD,
                bytes: if i == 999 { 900 } else { 0 },
            })
            .collect();
        let series = Series::from_samples(now + PERIOD * 999, &samples);
        assert!(series.points.len() <= MAX_POINTS);
        assert_eq!((series.bytes, series.current, series.peak), (900, 900, 900));
        assert_eq!(series.points.last(), Some(&(0, 300)));
    }
}
