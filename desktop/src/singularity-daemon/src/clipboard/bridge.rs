use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::sync::watch;
use crate::display::DisplayBackend;
use crate::error::{DaemonError, Result};
use crate::scrcpy_control::ScrcpyControlHub;
use super::pending::ClipboardSyncState;
use super::wire::{read_device_packet, ClipTxSink, ScrcpyDevicePacket};

pub const CLIPBOARD_ACK_TIMEOUT: Duration = Duration::from_secs(3);

pub type LocalClipWriter = Arc<dyn Fn(&str) + Send + Sync>;
type DisplayLabelFn = Arc<dyn Fn() -> &'static str + Send + Sync>;
type HubRef = Option<Arc<ScrcpyControlHub>>;

fn display_clip_writer(display: Arc<dyn DisplayBackend>) -> LocalClipWriter {
    Arc::new(move |text: &str| {
        if let Err(e) = display.write_clipboard(text) {
            let kind = display.kind();
            tracing::warn!(target: "clipboard_bridge", display = %kind, error = %e, "Failed to inject clip into display");
        }
    })
}

/// Synchronizes clipboard text bidirectionally across a scrcpy stream with ACK verification.
pub struct ClipboardBridge {
    state: Arc<ClipboardSyncState>,
    ack_timeout: Duration,
    local_writer: LocalClipWriter,
    display_label: DisplayLabelFn,
}

impl ClipboardBridge {
    pub fn new(state: Arc<ClipboardSyncState>, display: Arc<dyn DisplayBackend>) -> Self {
        let d_label = Arc::clone(&display);
        Self { state, ack_timeout: CLIPBOARD_ACK_TIMEOUT, local_writer: display_clip_writer(display), display_label: Arc::new(move || d_label.kind().as_str()) }
    }

    #[cfg(test)]
    pub(crate) fn with_test_writer(state: Arc<ClipboardSyncState>, ack_timeout: Duration, local_writer: LocalClipWriter) -> Self {
        Self { state, ack_timeout, local_writer, display_label: Arc::new(|| "test") }
    }

    /// Runs bidirectional clipboard and shared UHID control loop over an active scrcpy TCP session.
    pub async fn run(&self, read_half: OwnedReadHalf, write_half: OwnedWriteHalf, dead_link: watch::Receiver<u64>, hub: Arc<ScrcpyControlHub>) -> Result<()> {
        let mut writer_task = hub.attach_writer(write_half).await;
        let outcome = tokio::select! {
            res = self.drive_loops(read_half, ClipTxSink::<tokio::io::Sink>::Hub(Arc::clone(&hub)), Some(Arc::clone(&hub)), dead_link) => res,
            res = &mut writer_task => res.map_err(|e| DaemonError::AdbTunnel(format!("Control writer panicked: {e}")))?,
        };
        writer_task.abort();
        hub.detach().await;
        outcome
    }

    /// Socket-agnostic runner supporting in-memory duplex tests.
    #[cfg_attr(not(test), allow(dead_code))]
    pub async fn run_io<R, W>(&self, reader: R, writer: W, dead_link: watch::Receiver<u64>) -> Result<()>
    where
        R: AsyncRead + Unpin + Send + 'static,
        W: AsyncWrite + Unpin + Send + 'static,
    {
        self.drive_loops(reader, ClipTxSink::Direct(writer), None, dead_link).await
    }

    async fn drive_loops<R, W>(&self, reader: R, sink: ClipTxSink<W>, hub: HubRef, mut dead_link: watch::Receiver<u64>) -> Result<()>
    where
        R: AsyncRead + Unpin + Send + 'static,
        W: AsyncWrite + Unpin + Send + 'static,
    {
        let (tx_state, rx_state) = (Arc::clone(&self.state), Arc::clone(&self.state));
        let (ack_timeout, local_writer) = (self.ack_timeout, Arc::clone(&self.local_writer));
        let (tx_label, rx_label) = (Arc::clone(&self.display_label), Arc::clone(&self.display_label));

        let mut tx_task = tokio::spawn(async move { Self::pc_to_phone_loop(tx_state, sink, ack_timeout, tx_label).await });
        let mut rx_task = tokio::spawn(async move { Self::phone_to_pc_loop(rx_state, reader, local_writer, rx_label, hub).await });

        let outcome = tokio::select! {
            res = &mut tx_task => res.map_err(|e| DaemonError::AdbTunnel(format!("PC->Phone task panicked: {e}")))?,
            res = &mut rx_task => res.map_err(|e| DaemonError::AdbTunnel(format!("Phone->PC task panicked: {e}")))?,
            _ = dead_link.changed() => Err(DaemonError::AdbTunnel("ADB dead-link reset signaled".into())),
        };
        tx_task.abort(); rx_task.abort();
        self.state.clear_in_flight();
        outcome
    }

    async fn pc_to_phone_loop<W: AsyncWrite + Unpin>(state: Arc<ClipboardSyncState>, mut sink: ClipTxSink<W>, ack_timeout: Duration, display_label: DisplayLabelFn) -> Result<()> {
        let mut local_rx = state.subscribe_local();
        let (mut seq, mut last_gen) = (1u64, 0u64);
        loop {
            let Some((gen, text)) = state.next_to_send(last_gen) else {
                if local_rx.changed().await.is_err() { break; }
                continue;
            };
            last_gen = gen;
            let mut ack_rx = state.subscribe_ack();
            state.mark_in_flight(seq, gen, &text);
            if let Err(e) = sink.send(seq, &text).await { state.clear_in_flight(); return Err(e); }
            if tokio::time::timeout(ack_timeout, wait_for_ack(&state, &mut ack_rx, seq)).await.is_err() {
                state.clear_in_flight();
                return Err(DaemonError::AdbTunnel(format!("Clipboard ACK timed out for seq {seq}")));
            }
            tracing::info!(target: "clipboard_bridge", display = display_label(), seq = seq, len = text.len(), "Synced: PC -> Android");
            seq = seq.wrapping_add(1).max(1);
        }
        Ok(())
    }

    async fn phone_to_pc_loop<R: AsyncRead + Unpin>(state: Arc<ClipboardSyncState>, mut reader: R, local_writer: LocalClipWriter, display_label: DisplayLabelFn, hub: HubRef) -> Result<()> {
        while let Some(pkt) = read_device_packet(&mut reader).await? {
            match pkt {
                ScrcpyDevicePacket::Clipboard(text) => {
                    if !state.accept_remote_clip(&text) { tracing::debug!(target: "clipboard_bridge", "Echo suppressed: remote clip originated from PC"); continue; }
                    let (writer, payload) = (Arc::clone(&local_writer), text.clone());
                    let _ = tokio::task::spawn_blocking(move || writer(&payload)).await;
                    tracing::info!(target: "clipboard_bridge", display = display_label(), len = text.len(), "Synced: Android -> PC");
                }
                ScrcpyDevicePacket::Ack(seq) => { state.confirm_ack(seq); tracing::trace!(target: "clipboard_bridge", seq = seq, "Received clipboard ack from phone"); }
                ScrcpyDevicePacket::UhidOutput { id, data } => { if let Some(h) = hub.as_ref() { h.handle_uhid_output(id, &data); } }
                ScrcpyDevicePacket::Other(op) => { tracing::trace!(target: "clipboard_bridge", opcode = op, "Received other scrcpy message"); }
            }
        }
        Ok(())
    }
}

async fn wait_for_ack(state: &ClipboardSyncState, ack_rx: &mut watch::Receiver<u64>, seq: u64) {
    while !state.is_ack_resolved(seq) {
        if ack_rx.changed().await.is_err() { break; }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use singularity_protocol::TYPE_ACK_CLIPBOARD;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    fn decode_set_packet(buf: &[u8]) -> (u8, u64, String) {
        let opcode = buf[0];
        let seq = u64::from_be_bytes(buf[1..9].try_into().unwrap());
        let len = u32::from_be_bytes(buf[10..14].try_into().unwrap()) as usize;
        let text = String::from_utf8(buf[14..14 + len].to_vec()).unwrap();
        (opcode, seq, text)
    }

    #[tokio::test]
    async fn offline_pending_clip_replays_immediately_on_connect_and_acks() {
        let state = Arc::new(ClipboardSyncState::new());
        assert!(state.submit_local("copied-while-screen-off"));

        let captured = Arc::new(Mutex::new(Vec::<String>::new()));
        let cap_clone = Arc::clone(&captured);
        let bridge = ClipboardBridge::with_test_writer(Arc::clone(&state), Duration::from_secs(2), Arc::new(move |t| cap_clone.lock().unwrap().push(t.to_string())));

        let (client, server) = tokio::io::duplex(4096);
        let (cr, cw) = tokio::io::split(client);
        let (mut sr, mut sw) = tokio::io::split(server);
        let (_dead_tx, dead_rx) = watch::channel(0u64);

        let runner = tokio::spawn(async move { bridge.run_io(cr, cw, dead_rx).await });

        let mut hdr = [0u8; 14];
        sr.read_exact(&mut hdr).await.unwrap();
        let len = u32::from_be_bytes(hdr[10..14].try_into().unwrap()) as usize;
        let mut payload = vec![0u8; len];
        sr.read_exact(&mut payload).await.unwrap();
        let full = [hdr.as_slice(), payload.as_slice()].concat();
        let (op, seq, text) = decode_set_packet(&full);
        assert_eq!(op, singularity_protocol::TYPE_SET_CLIPBOARD);
        assert_eq!(text, "copied-while-screen-off");

        let mut ack = vec![TYPE_ACK_CLIPBOARD];
        ack.extend_from_slice(&seq.to_be_bytes());
        sw.write_all(&ack).await.unwrap();
        sw.flush().await.unwrap();
        tokio::time::sleep(Duration::from_millis(20)).await;
        assert!(state.next_to_send(0).is_none());

        drop(sw);
        drop(sr);
        let _ = runner.await.unwrap();
        assert!(captured.lock().unwrap().is_empty());
    }

    #[tokio::test(start_paused = true)]
    async fn ack_timeout_aborts_stalled_session_and_preserves_pending_clip() {
        let state = Arc::new(ClipboardSyncState::new());
        let bridge = ClipboardBridge::with_test_writer(Arc::clone(&state), Duration::from_secs(3), Arc::new(|_| {}));

        let (client, server) = tokio::io::duplex(4096);
        let (cr, cw) = tokio::io::split(client);
        let (mut sr, _sw) = tokio::io::split(server);
        let (_dead_tx, dead_rx) = watch::channel(0u64);

        let runner = tokio::spawn(async move { bridge.run_io(cr, cw, dead_rx).await });
        assert!(state.submit_local("stalled-clip"));

        let mut discard = [0u8; 26];
        sr.read_exact(&mut discard).await.unwrap();
        tokio::task::yield_now().await;
        tokio::time::advance(Duration::from_secs(4)).await;

        let res = runner.await.unwrap();
        assert!(res.is_err());
        assert_eq!(state.next_to_send(0).unwrap().1, "stalled-clip");
    }

    #[tokio::test]
    async fn dead_link_signal_terminates_idle_session() {
        let state = Arc::new(ClipboardSyncState::new());
        let bridge = ClipboardBridge::with_test_writer(Arc::clone(&state), Duration::from_secs(3), Arc::new(|_| {}));

        let (client, _server) = tokio::io::duplex(1024);
        let (cr, cw) = tokio::io::split(client);
        let (dead_tx, dead_rx) = watch::channel(0u64);

        let runner = tokio::spawn(async move { bridge.run_io(cr, cw, dead_rx).await });
        dead_tx.send(1).unwrap();
        assert!(runner.await.unwrap().is_err());
    }

    #[tokio::test]
    async fn clipboard_bridge_routes_phone_clip_to_display_backend() {
        let state = Arc::new(ClipboardSyncState::new());
        let fake_display = Arc::new(crate::display::backend::test_support::FakeDisplayBackend::new(crate::display::DisplayServerKind::X11));
        let bridge = ClipboardBridge::new(Arc::clone(&state), fake_display.clone());

        let (client, server) = tokio::io::duplex(4096);
        let (cr, cw) = tokio::io::split(client);
        let (_sr, mut sw) = tokio::io::split(server);
        let (_dead_tx, dead_rx) = watch::channel(0u64);

        let runner = tokio::spawn(async move { bridge.run_io(cr, cw, dead_rx).await });
        let msg = "from-phone-to-x11";
        let mut frame = vec![singularity_protocol::TYPE_CLIPBOARD_EVENT];
        frame.extend_from_slice(&(msg.len() as u32).to_be_bytes());
        frame.extend_from_slice(msg.as_bytes());
        sw.write_all(&frame).await.unwrap();
        sw.flush().await.unwrap();
        drop(sw);
        drop(_sr);

        let _ = runner.await.unwrap();
        assert_eq!(fake_display.writes.lock().unwrap().as_slice(), &[msg]);
    }
}
