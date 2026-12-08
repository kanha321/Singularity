use std::time::{Duration, Instant};
use async_trait::async_trait;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::TcpStream;
use crate::assets::COMPANION_PORT;
use crate::transport::AdbTunnel;

const PROBE_TIMEOUT: Duration = Duration::from_millis(750);
const RECONNECT_COOLDOWN: Duration = Duration::from_secs(5);
const DEFAULT_ADB_SERVER: &str = "127.0.0.1:5037";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProbeOutcome {
    Alive,
    HardFail,
    TimedOut,
}

#[async_trait]
pub trait LinkProbe: Send + Sync {
    async fn check(&mut self, serial: &str) -> ProbeOutcome;
}

pub async fn adb_smart_shell_ping(addr: &str, serial: &str) -> ProbeOutcome {
    let Ok(res) = tokio::time::timeout(PROBE_TIMEOUT, run_adb_smart_shell(addr, serial)).await else {
        return ProbeOutcome::TimedOut;
    };
    res
}

async fn run_adb_smart_shell(addr: &str, serial: &str) -> ProbeOutcome {
    let Ok(mut stream) = TcpStream::connect(addr).await else { return ProbeOutcome::HardFail; };
    if !adb_write_cmd(&mut stream, &format!("host:transport:{serial}")).await {
        return ProbeOutcome::HardFail;
    }
    if !adb_write_cmd(&mut stream, "shell:echo ok").await {
        return ProbeOutcome::HardFail;
    }
    let mut buf = [0u8; 32];
    match stream.read(&mut buf).await {
        Ok(n) if n > 0 => ProbeOutcome::Alive,
        _ => ProbeOutcome::HardFail,
    }
}

async fn adb_write_cmd(stream: &mut TcpStream, cmd: &str) -> bool {
    let frame = format!("{:04x}{}", cmd.len(), cmd);
    if stream.write_all(frame.as_bytes()).await.is_err() { return false; }
    let mut status = [0u8; 4];
    stream.read_exact(&mut status).await.is_ok() && &status == b"OKAY"
}

struct PersistentCompanionConn {
    serial: String,
    _tunnel: AdbTunnel,
    reader: BufReader<OwnedReadHalf>,
    writer: OwnedWriteHalf,
}

/// Zero-fork keepalive probe using one persistent Companion TCP stream with 127.0.0.1:5037 fallback.
pub struct CombinedLinkProbe {
    conn: Option<PersistentCompanionConn>,
    last_connect_attempt: Option<Instant>,
    adb_server_addr: String,
}

impl Default for CombinedLinkProbe {
    fn default() -> Self { Self::new(DEFAULT_ADB_SERVER) }
}

impl CombinedLinkProbe {
    pub fn new(adb_server_addr: impl Into<String>) -> Self {
        Self { conn: None, last_connect_attempt: None, adb_server_addr: adb_server_addr.into() }
    }

    async fn try_open_companion(&mut self, serial: &str) {
        if self.last_connect_attempt.is_some_and(|t| t.elapsed() < RECONNECT_COOLDOWN) {
            return;
        }
        self.last_connect_attempt = Some(Instant::now());
        let Ok(Ok(tunnel)) = tokio::time::timeout(PROBE_TIMEOUT, AdbTunnel::open_tcp(serial, COMPANION_PORT)).await else {
            return;
        };
        let Ok(Ok(sock)) = tokio::time::timeout(PROBE_TIMEOUT, TcpStream::connect(("127.0.0.1", tunnel.local_port()))).await else {
            return;
        };
        let (r, w) = sock.into_split();
        self.conn = Some(PersistentCompanionConn {
            serial: serial.to_string(),
            _tunnel: tunnel,
            reader: BufReader::new(r),
            writer: w,
        });
    }

    async fn ping_persistent(&mut self) -> Option<ProbeOutcome> {
        let c = self.conn.as_mut()?;
        let res = tokio::time::timeout(PROBE_TIMEOUT, async {
            c.writer.write_all(b"{\"action\":\"ping\",\"keepalive\":true}\n").await.ok()?;
            let mut line = String::new();
            let n = c.reader.read_line(&mut line).await.ok()?;
            Some((n, line))
        }).await;
        match res {
            Ok(Some((n, line))) if n > 0 && line.contains("\"ok\":true") => Some(ProbeOutcome::Alive),
            Err(_) => { self.conn = None; Some(ProbeOutcome::TimedOut) }
            Ok(_) => { self.conn = None; None }
        }
    }
}

#[async_trait]
impl LinkProbe for CombinedLinkProbe {
    async fn check(&mut self, serial: &str) -> ProbeOutcome {
        if self.conn.as_ref().is_some_and(|c| c.serial != serial) {
            self.conn = None;
        }
        if self.conn.is_none() {
            self.try_open_companion(serial).await;
        }
        if let Some(outcome) = self.ping_persistent().await {
            return outcome;
        }
        adb_smart_shell_ping(&self.adb_server_addr, serial).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::TcpListener;

    #[tokio::test]
    async fn smart_socket_probe_detects_alive_hard_fail_and_timeout() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap().to_string();
        let srv = tokio::spawn(async move {
            for mode in ["alive", "fail", "stall"] {
                let (mut sock, _) = listener.accept().await.unwrap();
                let mut hdr = [0u8; 4];
                sock.read_exact(&mut hdr).await.unwrap();
                let len = usize::from_str_radix(std::str::from_utf8(&hdr).unwrap(), 16).unwrap();
                let mut payload = vec![0u8; len];
                sock.read_exact(&mut payload).await.unwrap();
                if mode == "fail" {
                    sock.write_all(b"FAIL").await.unwrap();
                    continue;
                }
                sock.write_all(b"OKAY").await.unwrap();
                sock.read_exact(&mut hdr).await.unwrap();
                let len2 = usize::from_str_radix(std::str::from_utf8(&hdr).unwrap(), 16).unwrap();
                let mut p2 = vec![0u8; len2];
                sock.read_exact(&mut p2).await.unwrap();
                sock.write_all(b"OKAY").await.unwrap();
                if mode == "alive" { sock.write_all(b"ok\n").await.unwrap(); }
                else { tokio::time::sleep(Duration::from_secs(2)).await; }
            }
        });
        assert_eq!(adb_smart_shell_ping(&addr, "dev").await, ProbeOutcome::Alive);
        assert_eq!(adb_smart_shell_ping(&addr, "dev").await, ProbeOutcome::HardFail);
        assert_eq!(adb_smart_shell_ping(&addr, "dev").await, ProbeOutcome::TimedOut);
        srv.abort();
    }
}
