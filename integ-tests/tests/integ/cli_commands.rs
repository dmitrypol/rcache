//! Single commands, such as `rcache-cli set foo bar`.

use std::thread;

use crate::support::{CliResult, TestServer};

#[test]
fn set_get_and_replace_a_value() {
    let server = TestServer::start();

    assert_eq!(server.run_cli(&["get", "foo"]), CliResult::success("(nil)"));
    assert_eq!(
        server.run_cli(&["set", "foo", "bar"]),
        CliResult::success("OK")
    );
    assert_eq!(
        server.run_cli(&["GET", "foo"]),
        CliResult::success("\"bar\"")
    );
    assert_eq!(
        server.run_cli(&["set", "foo", "-5"]),
        CliResult::success("OK")
    );
    assert_eq!(
        server.run_cli(&["get", "foo"]),
        CliResult::success("\"-5\"")
    );
}

#[test]
fn del_removes_several_keys() {
    let server = TestServer::start();
    server.run_cli(&["set", "a", "1"]);
    server.run_cli(&["set", "b", "2"]);

    let result = server.run_cli(&["del", "a", "missing", "b"]);

    assert_eq!(result, CliResult::success("(integer) 2"));
    assert_eq!(server.run_cli(&["get", "a"]), CliResult::success("(nil)"));
    assert_eq!(server.run_cli(&["get", "b"]), CliResult::success("(nil)"));
}

#[test]
fn stores_a_large_value() {
    let server = TestServer::start();
    let value = "x".repeat(200_000);

    assert_eq!(
        server.run_cli(&["set", "big", &value]),
        CliResult::success("OK")
    );
    assert_eq!(
        server.run_cli(&["get", "big"]),
        CliResult::success(&format!("\"{value}\""))
    );
}

#[test]
fn invalid_commands_fail_without_a_server() {
    let mut server = TestServer::start();
    server.stop();

    let wrong_count = "(error) ERR wrong number of arguments for 'set' command";
    assert_eq!(
        server.run_cli(&["set", "foo"]),
        CliResult::failure(wrong_count)
    );
    let unknown = "(error) ERR unknown command 'foo'";
    assert_eq!(server.run_cli(&["foo"]), CliResult::failure(unknown));
}

#[test]
fn reports_a_server_that_is_not_running() {
    let mut server = TestServer::start();
    server.stop();

    let result = server.run_cli(&["get", "foo"]);

    let expected = format!("(error) Could not connect to 127.0.0.1:{}", server.port());
    assert!(!result.succeeded);
    assert!(
        result.errors.starts_with(&expected),
        "unexpected errors: {}",
        result.errors
    );
}

#[test]
fn serves_several_clients_at_once() {
    let server = TestServer::start();

    thread::scope(|scope| {
        for number in 0..10 {
            let server = &server;
            scope.spawn(move || {
                let key = format!("key{number}");
                let value = format!("value{number}");
                let expected = format!("\"{value}\"");
                assert_eq!(
                    server.run_cli(&["set", &key, &value]),
                    CliResult::success("OK")
                );
                assert_eq!(
                    server.run_cli(&["get", &key]),
                    CliResult::success(&expected)
                );
            });
        }
    });
}
