//! rcache server binary.

mod args;
mod connection;
mod executor;
mod server;
mod store;

use std::io;
use std::process::ExitCode;

use clap::Parser;
use common::config::DEFAULT_HOST;

use crate::args::ServerArgs;
use crate::server::Server;

#[tokio::main]
async fn main() -> ExitCode {
    let args = ServerArgs::parse();
    let Err(error) = run(&args).await else {
        return ExitCode::SUCCESS;
    };
    eprintln!("Could not listen on {DEFAULT_HOST}:{}: {error}", args.port);
    ExitCode::FAILURE
}

async fn run(args: &ServerArgs) -> io::Result<()> {
    let server = Server::bind(args.port).await?;
    println!("Listening on {}", server.address()?);
    server.run().await;
    Ok(())
}
