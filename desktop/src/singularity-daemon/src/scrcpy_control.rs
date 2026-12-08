use std::sync::Arc;
use tokio::io::{AsyncWrite, AsyncWriteExt};
use tokio::sync::{mpsc, watch, RwLock};
use singularity_protocol::{encode_uhid_create, encode_uhid_destroy, encode_uhid_input, HID_ID_KEYBOARD};
use crate::error::{DaemonError, Result};

const CONTROL_QUEUE_CAPACITY: usize = 256;

/// Shared multiplexed outbound control channel and inbound UHID LED hub for `scrcpy-server`.
pub struct ScrcpyControlHub {
    tx: RwLock<Option<mpsc::Sender<Vec<u8>>>>,
    serial: RwLock<Option<String>>,
    conn_tx: watch::Sender<bool>,
    _conn_rx: watch::Receiver<bool>,
    led_tx: watch::Sender<u8>,
    _led_rx: watch::Receiver<u8>,
}

impl ScrcpyControlHub {
    pub fn new() -> Arc<Self> {
        let (conn_tx, conn_rx) = watch::channel(false);
        let (led_tx, led_rx) = watch::channel(0u8);
        Arc::new(Self {
            tx: RwLock::new(None),
            serial: RwLock::new(None),
            conn_tx,
            _conn_rx: conn_rx,
            led_tx,
            _led_rx: led_rx,
        })
    }

    pub async fn set_serial(&self, serial: Option<String>) {
        *self.serial.write().await = serial;
    }

    pub async fn is_connected(&self) -> bool {
        self.tx.read().await.as_ref().is_some_and(|tx| !tx.is_closed())
    }

    pub fn subscribe_connection(&self) -> watch::Receiver<bool> {
        self.conn_tx.subscribe()
    }

    pub fn led_mask(&self) -> u8 {
        *self.led_tx.borrow()
    }

    pub fn subscribe_leds(&self) -> watch::Receiver<u8> {
        self.led_tx.subscribe()
    }

    pub fn handle_uhid_output(&self, id: u16, data: &[u8]) {
        if id == HID_ID_KEYBOARD && !data.is_empty() {
            let _ = self.led_tx.send(data[0]);
        }
    }

    pub async fn detach(&self) {
        *self.tx.write().await = None;
        *self.serial.write().await = None;
        let _ = self.conn_tx.send(false);
        let _ = self.led_tx.send(0);
    }

    /// Attaches a stream writer and spawns the serialized outbound writer loop.
    pub async fn attach_writer<W: AsyncWrite + Unpin + Send + 'static>(
        self: &Arc<Self>,
        mut writer: W,
    ) -> tokio::task::JoinHandle<Result<()>> {
        let (tx, mut rx) = mpsc::channel::<Vec<u8>>(CONTROL_QUEUE_CAPACITY);
        *self.tx.write().await = Some(tx);
        let _ = self.conn_tx.send(true);
        let hub = Arc::clone(self);
        tokio::spawn(async move {
            let res = async {
                while let Some(pkt) = rx.recv().await {
                    writer.write_all(&pkt).await?;
                    while let Ok(more) = rx.try_recv() {
                        writer.write_all(&more).await?;
                    }
                    writer.flush().await?;
                }
                Ok(())
            }.await;
            hub.detach().await;
            res
        })
    }

    pub async fn send_packet(&self, packet: Vec<u8>) -> Result<()> {
        let sender = self.tx.read().await.clone()
            .ok_or_else(|| DaemonError::AdbTunnel("scrcpy control stream not connected".into()))?;
        sender.send(packet).await
            .map_err(|_| DaemonError::AdbTunnel("scrcpy control writer closed".into()))
    }

    pub async fn try_send_motion(&self, packet: Vec<u8>) -> Result<()> {
        let sender = self.tx.read().await.clone()
            .ok_or_else(|| DaemonError::AdbTunnel("scrcpy control stream not connected".into()))?;
        match sender.try_send(packet) {
            Ok(()) | Err(mpsc::error::TrySendError::Full(_)) => Ok(()),
            Err(mpsc::error::TrySendError::Closed(_)) => {
                Err(DaemonError::AdbTunnel("scrcpy control writer closed".into()))
            }
        }
    }

    pub async fn send_uhid_create(&self, id: u16, report_desc: &[u8]) -> Result<()> {
        self.send_packet(encode_uhid_create(id, 0, 0, "", report_desc)).await
    }

    pub async fn send_uhid_input(&self, id: u16, data: &[u8], droppable_motion: bool) -> Result<()> {
        let pkt = encode_uhid_input(id, data);
        if droppable_motion { self.try_send_motion(pkt).await } else { self.send_packet(pkt).await }
    }

    pub async fn send_uhid_destroy(&self, id: u16) -> Result<()> {
        self.send_packet(encode_uhid_destroy(id).to_vec()).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::AsyncReadExt;

    #[tokio::test]
    async fn attach_writer_serializes_uhid_tracks_leds_and_notifies_detach() {
        let hub = ScrcpyControlHub::new();
        let mut conn_rx = hub.subscribe_connection();
        assert!(!*conn_rx.borrow());
        let (client, mut server) = tokio::io::duplex(512);
        let handle = hub.attach_writer(client).await;
        assert!(conn_rx.changed().await.is_ok() && *conn_rx.borrow());

        hub.send_uhid_input(HID_ID_KEYBOARD, &[0x02, 0, 0x04, 0, 0, 0, 0, 0], false).await.unwrap();
        let mut buf = [0u8; 13];
        server.read_exact(&mut buf).await.unwrap();
        assert_eq!(buf[0], singularity_protocol::TYPE_UHID_INPUT);

        hub.handle_uhid_output(HID_ID_KEYBOARD, &[0x03]);
        assert_eq!(hub.led_mask(), 0x03);
        hub.detach().await;
        assert!(conn_rx.changed().await.is_ok() && !*conn_rx.borrow());
        let _ = handle.await;
    }
}
