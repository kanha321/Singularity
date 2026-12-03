use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use tokio::sync::RwLock;
use singularity_protocol::{CreateTerminalRequest, TerminalSessionSummary};
use super::session::TerminalSession;

/// Coordinates persistent multi-tab PTY sessions hosted inside `singularity-daemon`.
#[derive(Default)]
pub struct TerminalManager {
    sessions: Arc<RwLock<HashMap<String, Arc<TerminalSession>>>>,
    next_id: AtomicU64,
}

impl TerminalManager {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub async fn list_sessions(&self) -> Vec<TerminalSessionSummary> {
        {
            let mut guard = self.sessions.write().await;
            guard.retain(|_, s| !s.summary().exited);
        }
        let guard = self.sessions.read().await;
        let mut list: Vec<_> = guard.values().map(|s| s.summary()).collect();
        list.sort_by(|a, b| a.id.cmp(&b.id));
        list
    }

    pub async fn create_session(&self, req: CreateTerminalRequest) -> std::io::Result<TerminalSessionSummary> {
        let id = format!("term-{}", self.next_id.fetch_add(1, Ordering::Relaxed) + 1);
        let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".into());
        let cwd = req.cwd.unwrap_or_else(|| dirs::home_dir().and_then(|p| p.to_str().map(str::to_string)).unwrap_or_else(|| "/".into()));
        let cols = req.cols.unwrap_or(80);
        let rows = req.rows.unwrap_or(24);
        let session = TerminalSession::spawn(
            id.clone(), shell, cwd, cols, rows, req.xpix.unwrap_or(0), req.ypix.unwrap_or(0),
        )?;
        let summary = session.summary();
        self.sessions.write().await.insert(id, session);
        Ok(summary)
    }

    pub async fn get_or_create(&self, requested_id: Option<&str>, cols: u16, rows: u16, xpix: u16, ypix: u16) -> std::io::Result<Arc<TerminalSession>> {
        if let Some(id) = requested_id.filter(|s| !s.is_empty()) {
            if let Some(existing) = self.sessions.read().await.get(id).cloned() {
                existing.resize(cols, rows, xpix, ypix);
                return Ok(existing);
            }
        }
        if let Some(first_alive) = self.sessions.read().await.values().find(|s| !s.summary().exited).cloned() {
            if requested_id.is_none() {
                first_alive.resize(cols, rows, xpix, ypix);
                return Ok(first_alive);
            }
        }
        let summary = self.create_session(CreateTerminalRequest {
            cols: Some(cols), rows: Some(rows), xpix: Some(xpix), ypix: Some(ypix), cwd: None,
        }).await?;
        self.sessions.read().await.get(&summary.id).cloned().ok_or_else(|| {
            std::io::Error::other("created session missing")
        })
    }

    pub async fn close_session(&self, id: &str) -> bool {
        if let Some(sess) = self.sessions.write().await.remove(id) {
            sess.close();
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use singularity_protocol::TerminalFrame;

    #[tokio::test]
    async fn manager_creates_streams_echo_and_closes_session() {
        let mgr = TerminalManager::new();
        let created = mgr.create_session(CreateTerminalRequest { cols: Some(80), rows: Some(24), ..Default::default() }).await.unwrap();
        let sess = mgr.get_or_create(Some(&created.id), 80, 24, 800, 480).await.unwrap();
        let (_replay, mut rx, _guard) = sess.attach();

        sess.write_input(b"echo SINGULARITY_PTY_OK\n").await.unwrap();
        let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(3);
        let mut captured = Vec::new();
        while tokio::time::Instant::now() < deadline {
            if let Ok(Ok(TerminalFrame::Data(chunk))) = tokio::time::timeout(std::time::Duration::from_millis(200), rx.recv()).await {
                captured.extend_from_slice(&chunk);
                if String::from_utf8_lossy(&captured).contains("SINGULARITY_PTY_OK") {
                    break;
                }
            }
        }
        assert!(String::from_utf8_lossy(&captured).contains("SINGULARITY_PTY_OK"));
        assert!(mgr.close_session(&created.id).await);
    }

    #[tokio::test]
    async fn manager_emits_exit_and_prunes_exited_session_from_list() {
        let mgr = TerminalManager::new();
        let created = mgr.create_session(CreateTerminalRequest { cols: Some(80), rows: Some(24), ..Default::default() }).await.unwrap();
        let sess = mgr.get_or_create(Some(&created.id), 80, 24, 0, 0).await.unwrap();
        let (replay, mut rx, _guard) = sess.attach();

        let mut replied_da1 = replay.windows(4).any(|w| w == b"\x1b[0c");
        if replied_da1 {
            let _ = sess.write_input(b"\x1b[?62;22c").await;
        }
        let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(4);
        let mut sent_exit = false;
        let mut got_exit = false;
        while tokio::time::Instant::now() < deadline {
            let mut allow_exit = replied_da1;
            match tokio::time::timeout(std::time::Duration::from_millis(150), rx.recv()).await {
                Ok(Ok(TerminalFrame::Data(chunk))) => {
                    if chunk.windows(4).any(|w| w == b"\x1b[0c") {
                        let _ = sess.write_input(b"\x1b[?62;22c").await;
                        replied_da1 = true;
                        allow_exit = true;
                    }
                    if chunk.windows(4).any(|w| w == b"\x1b[6n") {
                        let _ = sess.write_input(b"\x1b[1;1R").await;
                    }
                }
                Ok(Ok(TerminalFrame::Exit(_))) => {
                    got_exit = true;
                    break;
                }
                Ok(_) => {}
                Err(_) => allow_exit = true,
            }
            if !sent_exit && allow_exit {
                sent_exit = true;
                let _ = sess.write_input(b"exit\r").await;
            }
        }
        assert!(got_exit);
        assert!(mgr.list_sessions().await.is_empty());
    }
}
