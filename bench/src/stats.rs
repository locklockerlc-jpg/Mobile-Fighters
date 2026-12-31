//! What a list of times comes to. The words mean what they mean in Sunrise's own benchmark reports.

/// Where each bucket of a report's histogram begins, in milliseconds.
pub const EDGES: [f64; 24] = [
    0.0, 1.0, 2.0, 3.0, 4.17, 5.0, 6.0, 7.0, 8.33, 10.0, 12.0, 14.0, 16.67, 20.0, 25.0, 33.33, 40.0, 50.0, 66.67,
    100.0, 150.0, 250.0, 500.0, 1000.0,
];
/// The rates a screen refreshes at.
const SCREENS: [f64; 7] = [60.0, 72.0, 90.0, 120.0, 144.0, 165.0, 240.0];

/// Times in milliseconds, one for each frame or tick.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Times {
    pub count: usize,
    pub seconds: f64,
    /// How many there were a second.
    pub rate: f64,
    /// The rate over the slowest 1 in 100, and over the slowest 1 in 1000.
    pub low: f64,
    pub lowest: f64,
    pub mean: f64,
    pub p50: f64,
    pub p95: f64,
    pub p99: f64,
    pub p999: f64,
    pub max: f64,
    /// The share of them within a tenth of the middle one.
    pub even: f64,
    pub histogram: Vec<u64>,
}

impl Times {
    pub fn of(ms: &[f64]) -> Option<Times> {
        if ms.is_empty() {
            return None;
        }
        let mut sorted = ms.to_vec();
        sorted.sort_by(f64::total_cmp);
        let n = sorted.len();
        let total: f64 = sorted.iter().sum();
        let slowest = |share: f64| {
            let k = ((n as f64 * share).ceil() as usize).clamp(1, n);
            rate(k, sorted[n - k..].iter().sum())
        };
        let at = |share: f64| sorted[((n as f64 * share).ceil() as usize).clamp(1, n) - 1];
        let even = sorted.iter().filter(|t| (*t / at(0.5) - 1.0).abs() < 0.1).count() as f64 / n as f64;
        let mut histogram = vec![0; EDGES.len()];
        for t in &sorted {
            histogram[EDGES.iter().rposition(|edge| t >= edge).unwrap_or(0)] += 1;
        }
        Some(Times {
            count: n,
            seconds: total / 1000.0,
            rate: rate(n, total),
            low: slowest(0.01),
            lowest: slowest(0.001),
            mean: total / n as f64,
            p50: at(0.50),
            p95: at(0.95),
            p99: at(0.99),
            p999: at(0.999),
            max: sorted[n - 1],
            even,
            histogram,
        })
    }

    /// The screen's rate, if the frames look held to it: then a faster phone would show no more.
    pub fn held(&self) -> Option<u32> {
        let near = |r: &f64| (self.rate / r - 1.0).abs() < 0.02 && (1000.0 / self.p50 / r - 1.0).abs() < 0.03;
        SCREENS.iter().find(|r| self.even > 0.7 && near(r)).map(|r| *r as u32)
    }
}

fn rate(n: usize, ms: f64) -> f64 {
    if ms > 0.0 { n as f64 * 1000.0 / ms } else { 0.0 }
}

/// The geometric mean: no one scene counts for more because its numbers are bigger.
pub fn middle(of: impl IntoIterator<Item = f64>) -> Option<f64> {
    let logs: Vec<f64> = of.into_iter().filter(|x| *x > 0.0).map(f64::ln).collect();
    (!logs.is_empty()).then(|| (logs.iter().sum::<f64>() / logs.len() as f64).exp())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_steady_run_is_all_one_number() {
        let t = Times::of(&[10.0; 500]).unwrap();
        assert_eq!((t.count, t.seconds), (500, 5.0));
        for r in [t.rate, t.low, t.lowest] {
            assert!((r - 100.0).abs() < 1e-9);
        }
        assert_eq!([t.p50, t.p95, t.p99, t.p999, t.max], [10.0; 5]);
        assert_eq!(t.histogram[9], 500);
    }

    #[test]
    fn the_lows_are_the_slowest_frames() {
        // 990 frames of 10 ms and 10 of 50 ms.
        let mut ms = vec![10.0; 990];
        ms.extend([50.0; 10]);
        let t = Times::of(&ms).unwrap();
        assert!((t.low - 20.0).abs() < 1e-9);
        assert!((t.lowest - 20.0).abs() < 1e-9);
        assert!((t.rate - 1000.0 * 1000.0 / 10_400.0).abs() < 1e-9);
        assert_eq!((t.p99, t.p999, t.max), (10.0, 50.0, 50.0));
        assert_eq!(t.histogram.iter().sum::<u64>(), 1000);
    }

    #[test]
    fn a_few_frames_or_none_are_no_trouble() {
        assert_eq!(Times::of(&[]), None);
        let t = Times::of(&[2000.0]).unwrap();
        assert_eq!((t.rate, t.low, t.max, t.histogram[23]), (0.5, 0.5, 2000.0, 1));
    }

    #[test]
    fn a_screens_rate_is_known_by_its_steadiness() {
        assert_eq!(Times::of(&[8.34; 900]).unwrap().held(), Some(120));
        assert_eq!(Times::of(&[9.2; 900]).unwrap().held(), None);
        // The odd frame that misses its turn changes nothing.
        let missed: Vec<f64> = (0..900).map(|i| if i % 100 == 0 { 33.33 } else { 16.67 }).collect();
        assert_eq!(Times::of(&missed).unwrap().held(), Some(60));
        // 60 a second on average and in the middle, but every which way.
        let loose: Vec<f64> = (0..900).map(|i| 10.0 + f64::from(i % 21) * 0.667).collect();
        assert!((Times::of(&loose).unwrap().rate - 60.0).abs() < 0.5);
        assert_eq!(Times::of(&loose).unwrap().held(), None);
        // The same, by turns fast and slow.
        let uneven: Vec<f64> = (0..900).map(|i| if i % 2 == 0 { 5.0 } else { 28.33 }).collect();
        assert_eq!(Times::of(&uneven).unwrap().held(), None);
    }

    #[test]
    fn the_middle_is_geometric() {
        assert!((middle([50.0, 200.0]).unwrap() - 100.0).abs() < 1e-9);
        assert_eq!(middle([]), None);
        assert_eq!(middle([0.0]), None);
    }
}
