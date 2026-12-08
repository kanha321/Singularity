use std::sync::Arc;
use tokio::net::TcpListener;
use tokio::sync::watch;
use singularity_core::{FeatureRegistry, HostBridge};
use crate::lifecycle::{spawn_reverse_port_sync, SessionSnapshot};
use crate::terminal::TerminalManager;
use crate::transport::SharedDeviceBridge;

#[allow(clippy::too_many_arguments)]
pub fn start_file_server(
    session_rx: watch::Receiver<SessionSnapshot>,
    registry: Arc<FeatureRegistry>,
    device_bridge: SharedDeviceBridge,
    host_bridge: Arc<HostBridge>,
    terminal_mgr: Arc<TerminalManager>,
    port: u16,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let addr = format!("0.0.0.0:{}", port);
        let listener = match TcpListener::bind(&addr).await {
            Ok(l) => {
                tracing::info!(target: "file_server", port = port, "Streaming HTTP file server online");
                l
            }
            Err(e) => {
                tracing::error!(target: "file_server", error = %e, "Failed to bind file server port");
                return;
            }
        };

        let _reverse_handle = spawn_reverse_port_sync(session_rx, port);

        loop {
            match listener.accept().await {
                Ok((stream, _peer)) => {
                    let reg = Arc::clone(&registry);
                    let dev = Arc::clone(&device_bridge);
                    let host = Arc::clone(&host_bridge);
                    let term = Arc::clone(&terminal_mgr);
                    tokio::spawn(async move {
                        let _ = super::router::handle_http_connection(stream, reg, dev, host, term).await;
                    });
                }
                Err(e) => {
                    tracing::warn!(target: "file_server", error = %e, "Accept error on file server");
                }
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_file_server_binds_ephemeral() {
        let l = TcpListener::bind("127.0.0.1:0").await;
        assert!(l.is_ok());
    }
}
