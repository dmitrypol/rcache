//! Runs small benchmarks. Speed is never checked, because it differs between computers.

use crate::support::{CliResult, TestServer};

const FIRST_KEY: &str = "key:000000000000";
const LAST_KEY: &str = "key:000000000099";

#[test]
fn runs_every_test_and_leaves_no_keys() {
    let server = TestServer::start();

    let result = server.run_benchmark(&["-c", "3", "-n", "100"]);

    assert!(result.succeeded, "errors: {}", result.errors);
    assert_eq!(titles(&result), ["SET", "GET", "DEL"]);
    let completed = result.output.matches("100 requests completed").count();
    assert_eq!(completed, 3);
    for key in [FIRST_KEY, LAST_KEY] {
        assert_eq!(server.run_cli(&["get", key]), CliResult::success("(nil)"));
    }
}

#[test]
fn set_stores_every_key_with_the_chosen_size() {
    let server = TestServer::start();

    let options = ["-c", "3", "-n", "100", "-d", "5", "-t", "set"];
    let result = server.run_benchmark(&options);

    assert!(result.succeeded, "errors: {}", result.errors);
    assert_eq!(titles(&result), ["SET"]);
    for key in [FIRST_KEY, LAST_KEY] {
        let expected = CliResult::success("\"xxxxx\"");
        assert_eq!(server.run_cli(&["get", key]), expected);
    }
}

#[test]
fn reports_a_server_that_is_not_running() {
    let mut server = TestServer::start();
    server.stop();

    let result = server.run_benchmark(&["-n", "10"]);

    let expected = format!("(error) Could not connect to 127.0.0.1:{}", server.port());
    assert!(!result.succeeded);
    assert_eq!(result.output, "");
    assert!(
        result.errors.starts_with(&expected),
        "unexpected errors: {}",
        result.errors
    );
}

/// The names of the tests that printed a result, in order.
fn titles(result: &CliResult) -> Vec<&str> {
    let lines = result.output.lines();
    lines
        .filter(|line| line.starts_with("======"))
        .map(|line| line.trim_matches(['=', ' ']))
        .collect()
}
