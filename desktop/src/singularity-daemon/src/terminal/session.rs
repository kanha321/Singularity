use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU16, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use tokio::sync::broadcast;
use singularity_protocol::{TerminalFrame, TerminalSessionSummary};
use super::kitty_proxy::KittyFileProxy;
use super::pty::PtyProcess;

const REPLAY_LIMIT_BYTES: usize = 256 * 1024;

/// Live persistent Linux PTY session with scrollback replay and broadcast distribution.
pub struct TerminalSession {
    pub id: String,
    pub title: String,
    pub shell: String,
    cols: AtomicU16,
    rows: AtomicU16,
    clients: Arc<AtomicUsize>,
    exited: AtomicBool,
    exit_code: AtomicI32,
    pty: Arc<PtyProcess>,
    replay: Arc<Mutex<VecDeque<u8>>>,
    tx: broadcast::Sender<TerminalFrame>,
}

pub struct ClientAttachGuard {
    clients: Arc<AtomicUsize>,
}

impl Drop for ClientAttachGuard {
    fn drop(&mut self) {
        self.clients.fetch_sub(1, Ordering::Relaxed);
    }
}

impl TerminalSession {
    pub fn spawn(
        id: String,
        shell: String,
        cwd: String,
        cols: u16,
        rows: u16,
        xpix: u16,
        ypix: u16,
    ) -> std::io::Result<Arc<Self>> {
        let pty = Arc::new(PtyProcess::spawn(&shell, &cwd, cols, rows, xpix, ypix)?);
        let title = std::path::Path::new(&shell)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("shell")
            .to_string();
        let (tx, _) = broadcast::channel(256);
        let session = Arc::new(Self {
            id,
            title,
            shell,
            cols: AtomicU16::new(cols.max(1)),
            rows: AtomicU16::new(rows.max(1)),
            clients: Arc::new(AtomicUsize::new(0)),
            exited: AtomicBool::new(false),
            exit_code: AtomicI32::new(0),
            pty,
            replay: Arc::new(Mutex::new(VecDeque::with_capacity(16 * 1024))),
            tx,
        });
        Self::start_reader_loop(Arc::clone(&session));
        Ok(session)
    }

    fn start_reader_loop(self_arc: Arc<Self>) {
        tokio::spawn(async move {
            let mut buf = vec![0u8; 16 * 1024];
            let mut proxy = KittyFileProxy::default();
            loop {
                match self_arc.pty.read_chunk(&mut buf).await {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        let processed = proxy.process(&buf[..n]);
                        if let Ok(mut ring) = self_arc.replay.lock() {
                            for &b in &processed {
                                if ring.len() >= REPLAY_LIMIT_BYTES { ring.pop_front(); }
                                ring.push_back(b);
                            }
                        }
                        let _ = self_arc.tx.send(TerminalFrame::Data(processed));
                    }
                }
            }
            let code = self_arc.pty.wait_reaped_exit().await;
            self_arc.exit_code.store(code, Ordering::Relaxed);
            self_arc.exited.store(true, Ordering::Release);
            let _ = self_arc.tx.send(TerminalFrame::Exit(code));
        });
    }

    pub fn attach(&self) -> (Vec<u8>, broadcast::Receiver<TerminalFrame>, ClientAttachGuard) {
        self.clients.fetch_add(1, Ordering::Relaxed);
        let snapshot = self.replay.lock().map(|r| r.iter().copied().collect()).unwrap_or_default();
        (snapshot, self.tx.subscribe(), ClientAttachGuard { clients: Arc::clone(&self.clients) })
    }

    pub async fn write_input(&self, data: &[u8]) -> std::io::Result<()> {
        if self.exited.load(Ordering::Acquire) {
            return Ok(());
        }
        self.pty.write_all(data).await
    }

    pub fn resize(&self, cols: u16, rows: u16, xpix: u16, ypix: u16) {
        self.cols.store(cols.max(1), Ordering::Relaxed);
        self.rows.store(rows.max(1), Ordering::Relaxed);
        self.pty.resize(cols, rows, xpix, ypix);
    }

    pub fn send_signal(&self, sig: i32) {
        self.pty.signal_group(sig);
    }

    pub fn close(&self) {
        if !self.exited.load(Ordering::Acquire) {
            self.pty.signal_group(libc::SIGHUP);
        }
    }

    pub fn summary(&self) -> TerminalSessionSummary {
        let exited = self.exited.load(Ordering::Acquire);
        TerminalSessionSummary {
            id: self.id.clone(),
            title: self.title.clone(),
            shell: self.shell.clone(),
            cols: self.cols.load(Ordering::Relaxed),
            rows: self.rows.load(Ordering::Relaxed),
            clients: self.clients.load(Ordering::Relaxed),
            exited,
            exit_code: if exited { Some(self.exit_code.load(Ordering::Relaxed)) } else { None },
        }
    }
}
