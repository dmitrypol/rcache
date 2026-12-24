//! Accepts connections and handles each one in its own task.

use std::io;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use common::config::{DEFAULT_HOST, Port};
use tokio::net::{TcpListener, TcpStream};
use tokio::time;

use crate::connection::Connection;
use crate::store::Store;

/// Avoids a busy loop when accepting keeps failing, such as with too many open files.
const ACCEPT_RETRY_DELAY: Duration = Duration::from_millis(100);

#[derive(Debug)]
pub(crate) struct Server {
    listener: TcpListener,
    store: Arc<Store>,
}

impl Server {
    pub(crate) async fn bind(port: Port) -> io::Result<Self> {
        let listener = TcpListener::bind((DEFAULT_HOST, port.number())).await?;
        Ok(Self {
            listener,
            store: Arc::default(),
        })
    }

    /// The actual address, which matters when the port was 0.
    pub(crate) fn address(&self) -> io::Result<SocketAddr> {
        self.listener.local_addr()
    }

    pub(crate) async fn run(self) {
        loop {
            match self.listener.accept().await {
                Ok((stream, _)) => self.start_connection(stream),
                Err(error) => {
                    eprintln!("Could not accept a connection: {error}");
                    time::sleep(ACCEPT_RETRY_DELAY).await;
                }
            }
        }
    }

    fn start_connection(&self, stream: TcpStream) {
        let connection = Connection::new(stream, Arc::clone(&self.store));
        tokio::spawn(async move {
            if let Err(error) = connection.run().await {
                eprintln!("Connection failed: {error}");
            }
        });
    }
}
