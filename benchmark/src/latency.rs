//! Summarizes how long the requests of one test took.

use std::time::Duration;

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct LatencySummary {
    pub(crate) average: Duration,
    pub(crate) minimum: Duration,
    pub(crate) p50: Duration,
    pub(crate) p95: Duration,
    pub(crate) p99: Duration,
    pub(crate) maximum: Duration,
}

impl LatencySummary {
    /// Needs at least one latency.
    pub(crate) fn new(mut latencies: Vec<Duration>) -> Self {
        latencies.sort_unstable();
        let total: Duration = latencies.iter().sum();
        Self {
            average: total.div_f64(latencies.len() as f64),
            minimum: latencies[0],
            p50: percentile(&latencies, 50),
            p95: percentile(&latencies, 95),
            p99: percentile(&latencies, 99),
            maximum: latencies[latencies.len() - 1],
        }
    }
}

/// The smallest latency that at least `percent` of the requests did not exceed.
fn percentile(sorted_latencies: &[Duration], percent: usize) -> Duration {
    let rank = (sorted_latencies.len() * percent).div_ceil(100);
    sorted_latencies[rank - 1]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summarizes_unsorted_latencies() {
        let latencies = (1..=200).rev().map(Duration::from_millis).collect();

        let expected = LatencySummary {
            average: Duration::from_micros(100_500),
            minimum: Duration::from_millis(1),
            p50: Duration::from_millis(100),
            p95: Duration::from_millis(190),
            p99: Duration::from_millis(198),
            maximum: Duration::from_millis(200),
        };
        assert_eq!(LatencySummary::new(latencies), expected);
    }

    #[test]
    fn one_latency_is_every_percentile() {
        let latency = Duration::from_millis(7);
        let summary = LatencySummary::new(vec![latency]);

        assert_eq!(summary.p50, latency);
        assert_eq!(summary.p99, latency);
    }
}
