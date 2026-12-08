use std::sync::Arc;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use singularity_protocol::{encode_set_clipboard, TYPE_ACK_CLIPBOARD, TYPE_CLIPBOARD_EVENT, TYPE_UHID_OUTPUT};
use crate::error::{DaemonError, Result};
use crate::scrcpy_control::ScrcpyControlHub;

const MAX_CLIPBOARD_PACKET_BYTES: usize = 1 << 20;
const MAX_UHID_OUTPUT_BYTES: usize = 4096;

#[derive(Debug, PartialEq, Eq)]
pub enum ScrcpyDevicePacket {
    Clipboard(String),
    Ack(u64),
    UhidOutput { id: u16, data: Vec<u8> },
    Other(u8),
}

pub(crate) enum ClipTxSink<W> {
    Hub(Arc<ScrcpyControlHub>),
    Direct(W),
}

impl<W: AsyncWrite + Unpin> ClipTxSink<W> {
    pub(crate) async fn send(&mut self, seq: u64, text: &str) -> Result<()> {
        match self {
            Self::Hub(h) => h.send_packet(encode_set_clipboard(seq, false, text)).await,
            Self::Direct(w) => send_set_clipboard(w, seq, text).await,
        }
    }
}

/// Writes an outgoing `SET_CLIPBOARD` packet (`0x09`) and flushes the stream.
pub async fn send_set_clipboard<W: AsyncWrite + Unpin>(writer: &mut W, seq: u64, text: &str) -> Result<()> {
    let packet = encode_set_clipboard(seq, false, text);
    writer.write_all(&packet).await?;
    writer.flush().await?;
    Ok(())
}

/// Reads the next framed message from scrcpy-server, returning `Ok(None)` on clean EOF.
pub async fn read_device_packet<R: AsyncRead + Unpin>(reader: &mut R) -> Result<Option<ScrcpyDevicePacket>> {
    let mut type_buf = [0u8; 1];
    if reader.read_exact(&mut type_buf).await.is_err() {
        return Ok(None);
    }
    match type_buf[0] {
        TYPE_CLIPBOARD_EVENT => {
            let mut len_buf = [0u8; 4];
            reader.read_exact(&mut len_buf).await?;
            let len = u32::from_be_bytes(len_buf) as usize;
            if len > MAX_CLIPBOARD_PACKET_BYTES {
                return Err(DaemonError::AdbTunnel(format!("Oversized clipboard packet: {len}")));
            }
            let mut text_buf = vec![0u8; len];
            reader.read_exact(&mut text_buf).await?;
            Ok(Some(ScrcpyDevicePacket::Clipboard(String::from_utf8_lossy(&text_buf).into_owned())))
        }
        TYPE_ACK_CLIPBOARD => {
            let mut seq_buf = [0u8; 8];
            reader.read_exact(&mut seq_buf).await?;
            Ok(Some(ScrcpyDevicePacket::Ack(u64::from_be_bytes(seq_buf))))
        }
        TYPE_UHID_OUTPUT => {
            let mut hdr = [0u8; 4];
            reader.read_exact(&mut hdr).await?;
            let id = u16::from_be_bytes([hdr[0], hdr[1]]);
            let len = u16::from_be_bytes([hdr[2], hdr[3]]) as usize;
            if len > MAX_UHID_OUTPUT_BYTES {
                return Err(DaemonError::AdbTunnel(format!("Oversized UHID output packet: {len}")));
            }
            let mut data = vec![0u8; len];
            reader.read_exact(&mut data).await?;
            Ok(Some(ScrcpyDevicePacket::UhidOutput { id, data }))
        }
        other => Ok(Some(ScrcpyDevicePacket::Other(other))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn send_and_read_roundtrip_set_and_ack_packets() {
        let (mut client, mut server) = tokio::io::duplex(256);
        send_set_clipboard(&mut client, 42, "abc").await.unwrap();

        let mut raw = [0u8; 17];
        server.read_exact(&mut raw).await.unwrap();
        assert_eq!(raw[0], singularity_protocol::TYPE_SET_CLIPBOARD);
        assert_eq!(u64::from_be_bytes(raw[1..9].try_into().unwrap()), 42);
        assert_eq!(&raw[14..17], b"abc");

        let mut ack = vec![TYPE_ACK_CLIPBOARD];
        ack.extend_from_slice(&42u64.to_be_bytes());
        server.write_all(&ack).await.unwrap();
        assert_eq!(read_device_packet(&mut client).await.unwrap(), Some(ScrcpyDevicePacket::Ack(42)));

        let uhid_frame = [TYPE_UHID_OUTPUT, 0, 1, 0, 1, 0x02];
        server.write_all(&uhid_frame).await.unwrap();
        assert_eq!(
            read_device_packet(&mut client).await.unwrap(),
            Some(ScrcpyDevicePacket::UhidOutput { id: 1, data: vec![0x02] })
        );
    }
}
