//! Command-line options of the server.

use clap::Parser;
use common::config::{DEFAULT_PORT, Port};

/// In-memory cache server that speaks the Redis protocol
#[derive(Debug, Parser)]
#[command(name = "rcache-server")]
pub(crate) struct ServerArgs {
    /// Port to listen on; 0 picks any free port
    #[arg(short, long, default_value_t = DEFAULT_PORT)]
    pub(crate) port: Port,
}
