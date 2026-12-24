//! Builds and runs the executables.

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::Once;
use std::time::Duration;

const PROJECT_ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
const TEMP_DIR: &str = env!("CARGO_TARGET_TMPDIR");
const LISTENING_PREFIX: &str = "Listening on 127.0.0.1:";
const READ_TIMEOUT: Duration = Duration::from_secs(5);

static BUILD: Once = Once::new();

/// A running rcache-server on its own port. Dropping it stops the server, even if a test failed.
pub struct TestServer {
    process: Child,
    port: u16,
}

impl TestServer {
    pub fn start() -> Self {
        BUILD.call_once(build_executables);
        let mut process = Command::new(executable("rcache-server"))
            .args(["--port", "0"])
            .stdout(Stdio::piped())
            .spawn()
            .expect("could not start rcache-server");

        let output = process.stdout.take().expect("the server output is piped");
        let mut server = Self { process, port: 0 };
        server.port = read_port(BufReader::new(output));
        server
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn stop(&mut self) {
        // Failing means that the process has already ended.
        let _ = self.process.kill();
        let _ = self.process.wait();
    }

    /// Runs rcache-cli with one command and returns what it printed.
    pub fn run_cli(&self, command: &[&str]) -> CliResult {
        let output = client_command("rcache-cli", self.port)
            .args(command)
            .output()
            .expect("could not run rcache-cli");
        output.into()
    }

    /// Runs rcache-cli in interactive mode, with `input` as the typed lines.
    pub fn run_interactive(&self, input: &str, home: &Path) -> CliResult {
        let mut process = client_command("rcache-cli", self.port)
            .env("HOME", home)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("could not start rcache-cli");

        let mut stdin = process.stdin.take().expect("the CLI input is piped");
        stdin
            .write_all(input.as_bytes())
            .expect("could not write to rcache-cli");
        drop(stdin);
        process
            .wait_with_output()
            .expect("could not read from rcache-cli")
            .into()
    }

    /// Runs rcache-benchmark with these options and returns what it printed.
    pub fn run_benchmark(&self, options: &[&str]) -> CliResult {
        let output = client_command("rcache-benchmark", self.port)
            .args(options)
            .output()
            .expect("could not run rcache-benchmark");
        output.into()
    }

    pub fn connect(&self) -> RawClient {
        let stream = TcpStream::connect(("127.0.0.1", self.port)).expect("could not connect");
        stream
            .set_read_timeout(Some(READ_TIMEOUT))
            .expect("could not set the timeout");
        RawClient { stream }
    }
}

impl Drop for TestServer {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Sends and receives plain bytes, for input that rcache-cli refuses to send.
pub struct RawClient {
    stream: TcpStream,
}

impl RawClient {
    pub fn send(&mut self, bytes: &[u8]) {
        self.stream.write_all(bytes).expect("could not send");
    }

    pub fn assert_reply(&mut self, expected: &str) {
        let mut reply = vec![0; expected.len()];
        self.stream
            .read_exact(&mut reply)
            .expect("the reply is too short");
        assert_eq!(String::from_utf8_lossy(&reply), expected);
    }

    pub fn assert_closed(&mut self) {
        let mut rest = Vec::new();
        self.stream
            .read_to_end(&mut rest)
            .expect("the connection is still open");
        assert!(rest.is_empty(), "unexpected bytes: {rest:?}");
    }
}

/// What rcache-cli or rcache-benchmark printed, and whether its exit code was 0.
#[derive(Debug, PartialEq, Eq)]
pub struct CliResult {
    pub succeeded: bool,
    pub output: String,
    pub errors: String,
}

impl CliResult {
    pub fn success(output: &str) -> Self {
        Self {
            succeeded: true,
            output: format!("{output}\n"),
            errors: String::new(),
        }
    }

    pub fn failure(errors: &str) -> Self {
        Self {
            succeeded: false,
            output: String::new(),
            errors: format!("{errors}\n"),
        }
    }
}

impl From<Output> for CliResult {
    fn from(output: Output) -> Self {
        Self {
            succeeded: output.status.success(),
            output: String::from_utf8(output.stdout).expect("the output is not text"),
            errors: String::from_utf8(output.stderr).expect("the errors are not text"),
        }
    }
}

/// Creates an empty home folder, so tests never touch the real history file.
pub fn empty_home(test_name: &str) -> PathBuf {
    let home = Path::new(TEMP_DIR).join(test_name);
    if home.exists() {
        fs::remove_dir_all(&home).expect("could not remove the old home folder");
    }
    fs::create_dir_all(&home).expect("could not create the home folder");
    home
}

fn build_executables() {
    let status = Command::new(executable("build.sh"))
        .status()
        .expect("could not run build.sh");
    assert!(status.success(), "build.sh failed");
}

/// An executable that connects to the server on this port.
fn client_command(name: &str, port: u16) -> Command {
    let mut command = Command::new(executable(name));
    command.args(["--port", &port.to_string()]);
    command
}

fn executable(name: &str) -> PathBuf {
    Path::new(PROJECT_ROOT).join(name)
}

fn read_port(mut server_output: impl BufRead) -> u16 {
    let mut line = String::new();
    server_output
        .read_line(&mut line)
        .expect("could not read the server output");
    let port = line.trim_end().strip_prefix(LISTENING_PREFIX);
    let port = port.unwrap_or_else(|| panic!("unexpected server output: {line:?}"));
    port.parse().expect("the server printed an invalid port")
}
