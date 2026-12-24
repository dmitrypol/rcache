//! Turns results into the text to print, in the style of redis-benchmark.

use std::time::Duration;

use crate::args::BenchmarkArgs;
use crate::runner::TestResult;

/// Ends with an empty line, to separate the tests.
pub(crate) fn format_result(result: &TestResult, args: &BenchmarkArgs) -> String {
    let operation = result.operation;
    let requests = args.requests;
    let clients = args.clients;
    let data_size = args.data_size;
    let seconds = result.elapsed.as_secs_f64();
    let throughput = requests.get() as f64 / seconds;
    let latency_table = format_latency_table(result);

    format!(
        "====== {operation} ======
  {requests} requests completed in {seconds:.2} seconds
  {clients} parallel clients
  {data_size} bytes payload

  throughput: {throughput:.2} requests per second
  latency (ms):
{latency_table}
"
    )
}

fn format_latency_table(result: &TestResult) -> String {
    let latency = &result.latency;
    let columns = [
        ("avg", latency.average),
        ("min", latency.minimum),
        ("p50", latency.p50),
        ("p95", latency.p95),
        ("p99", latency.p99),
        ("max", latency.maximum),
    ];
    let names: String = columns
        .iter()
        .map(|(name, _)| format!("{name:>10}"))
        .collect();
    let values: String = columns
        .iter()
        .map(|(_, value)| format_milliseconds(*value))
        .collect();
    format!("  {names}\n  {values}")
}

fn format_milliseconds(duration: Duration) -> String {
    let milliseconds = duration.as_secs_f64() * 1000.0;
    format!("{milliseconds:>10.3}")
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::*;
    use crate::latency::LatencySummary;
    use crate::operation::Operation;

    #[test]
    fn formats_a_result() {
        let args = BenchmarkArgs::parse_from(["rcache-benchmark"]);
        let result = TestResult {
            operation: Operation::Set,
            elapsed: Duration::from_millis(1250),
            latency: LatencySummary {
                average: Duration::from_micros(610),
                minimum: Duration::from_micros(50),
                p50: Duration::from_micros(580),
                p95: Duration::from_micros(950),
                p99: Duration::from_micros(1400),
                maximum: Duration::from_micros(4200),
            },
        };

        let expected = "====== SET ======
  100000 requests completed in 1.25 seconds
  50 parallel clients
  3 bytes payload

  throughput: 80000.00 requests per second
  latency (ms):
         avg       min       p50       p95       p99       max
       0.610     0.050     0.580     0.950     1.400     4.200
";
        assert_eq!(format_result(&result, &args), expected);
    }
}
