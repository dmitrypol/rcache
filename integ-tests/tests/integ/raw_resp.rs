//! Input that rcache-cli refuses to send, sent to the server directly.

use crate::support::{CliResult, TestServer};

const GET_FOO: &[u8] = b"*2\r\n$3\r\nGET\r\n$3\r\nfoo\r\n";
const NIL: &str = "$-1\r\n";
const PROTOCOL_ERROR: &str = "-ERR Protocol error\r\n";

#[test]
fn connection_stays_open_after_an_invalid_command() {
    let server = TestServer::start();
    let mut client = server.connect();

    client.send(b"*1\r\n$4\r\nPING\r\n");
    client.assert_reply("-ERR unknown command 'PING'\r\n");
    client.send(b"*1\r\n$3\r\nGET\r\n");
    client.assert_reply("-ERR wrong number of arguments for 'get' command\r\n");
    client.send(GET_FOO);
    client.assert_reply(NIL);
}

#[test]
fn invalid_resp_closes_only_that_connection() {
    let server = TestServer::start();
    let mut other_client = server.connect();
    let mut client = server.connect();

    client.send(b"GET foo\r\n");
    client.assert_reply(PROTOCOL_ERROR);
    client.assert_closed();

    other_client.send(GET_FOO);
    other_client.assert_reply(NIL);
}

#[test]
fn disconnecting_mid_command_does_not_affect_others() {
    let server = TestServer::start();
    let mut other_client = server.connect();
    let mut client = server.connect();

    client.send(&GET_FOO[..10]);
    drop(client);

    other_client.send(GET_FOO);
    other_client.assert_reply(NIL);
}

#[test]
fn deeply_nested_arrays_do_not_crash_the_server() {
    let server = TestServer::start();
    let mut client = server.connect();

    client.send(&b"*1\r\n".repeat(10_000));

    assert_eq!(server.run_cli(&["get", "foo"]), CliResult::success("(nil)"));
}

#[test]
fn answers_several_commands_sent_together() {
    let server = TestServer::start();
    let mut client = server.connect();

    let set_foo: &[u8] = b"*3\r\n$3\r\nSET\r\n$3\r\nfoo\r\n$3\r\nbar\r\n";
    client.send(&[set_foo, GET_FOO].concat());

    client.assert_reply("+OK\r\n$3\r\nbar\r\n");
}

#[test]
fn accepts_a_command_in_small_pieces() {
    let server = TestServer::start();
    let mut client = server.connect();

    for byte in GET_FOO {
        client.send(&[*byte]);
    }

    client.assert_reply(NIL);
}
