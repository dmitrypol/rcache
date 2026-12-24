//! Interactive mode, with lines sent to the CLI's standard input.

use std::fs;

use crate::support::{self, CliResult, TestServer};

#[test]
fn runs_commands_until_quit() {
    let server = TestServer::start();
    let home = support::empty_home("runs_commands_until_quit");
    let input = "set foo \"hello world\"\n\nget foo\nquit\ndel foo\n";

    let result = server.run_interactive(input, &home);

    assert_eq!(result, CliResult::success("OK\n\"hello world\""));
    assert_eq!(
        server.run_cli(&["get", "foo"]),
        CliResult::success("\"hello world\"")
    );
}

#[test]
fn continues_after_invalid_input() {
    let server = TestServer::start();
    let home = support::empty_home("continues_after_invalid_input");
    let input = "set foo\nfoo\nset foo \"bar\nget foo\n";

    let result = server.run_interactive(input, &home);

    let expected = [
        "(error) ERR wrong number of arguments for 'set' command",
        "(error) ERR unknown command 'foo'",
        "(error) Unbalanced quotes",
        "(nil)",
    ];
    assert_eq!(result, CliResult::success(&expected.join("\n")));
}

#[test]
fn keeps_history_between_sessions() {
    let server = TestServer::start();
    let home = support::empty_home("keeps_history_between_sessions");

    server.run_interactive("set foo bar\n", &home);
    server.run_interactive("get foo\n", &home);

    let history = fs::read_to_string(home.join(".rcache_history")).unwrap();
    assert!(
        history.contains("set foo bar\nget foo\n"),
        "unexpected history: {history}"
    );
}

#[test]
fn fails_when_the_server_is_not_running() {
    let mut server = TestServer::start();
    let home = support::empty_home("fails_when_the_server_is_not_running");
    server.stop();

    let result = server.run_interactive("get foo\n", &home);

    assert!(!result.succeeded);
    assert!(result.errors.starts_with("(error) Could not connect to"));
}
