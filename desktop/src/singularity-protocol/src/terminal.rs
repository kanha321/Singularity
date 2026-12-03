use serde::{Deserialize, Serialize};
use crate::error::ProtocolError;

pub const TERM_OP_DATA: u8 = 0x01;
pub const TERM_OP_RESIZE: u8 = 0x02;
pub const TERM_OP_SIGNAL: u8 = 0x03;
pub const TERM_OP_EXIT: u8 = 0x04;
pub const TERM_HEADER_LEN: usize = 5;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TerminalSessionSummary {
    pub id: String,
    pub title: String,
    pub shell: String,
    pub cols: u16,
    pub rows: u16,
    pub clients: usize,
    pub exited: bool,
    pub exit_code: Option<i32>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreateTerminalRequest {
    #[serde(default)]
    pub cols: Option<u16>,
    #[serde(default)]
    pub rows: Option<u16>,
    #[serde(default)]
    pub xpix: Option<u16>,
    #[serde(default)]
    pub ypix: Option<u16>,
    #[serde(default)]
    pub cwd: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TerminalFrame {
    Data(Vec<u8>),
    Resize { cols: u16, rows: u16, xpix: u16, ypix: u16 },
    Signal(i32),
    Exit(i32),
}

impl TerminalFrame {
    pub fn encode(&self) -> Vec<u8> {
        match self {
            Self::Data(bytes) => frame_bytes(TERM_OP_DATA, bytes),
            Self::Resize { cols, rows, xpix, ypix } => {
                let mut payload = Vec::with_capacity(8);
                payload.extend_from_slice(&cols.to_be_bytes());
                payload.extend_from_slice(&rows.to_be_bytes());
                payload.extend_from_slice(&xpix.to_be_bytes());
                payload.extend_from_slice(&ypix.to_be_bytes());
                frame_bytes(TERM_OP_RESIZE, &payload)
            }
            Self::Signal(sig) => frame_bytes(TERM_OP_SIGNAL, &sig.to_be_bytes()),
            Self::Exit(code) => frame_bytes(TERM_OP_EXIT, &code.to_be_bytes()),
        }
    }

    pub fn try_decode(buf: &[u8]) -> Result<Option<(Self, usize)>, ProtocolError> {
        if buf.len() < TERM_HEADER_LEN {
            return Ok(None);
        }
        let op = buf[0];
        let len = u32::from_be_bytes([buf[1], buf[2], buf[3], buf[4]]) as usize;
        if len > 16 * 1024 * 1024 {
            return Err(ProtocolError::Io(std::io::Error::new(std::io::ErrorKind::InvalidData, "terminal frame too large")));
        }
        if buf.len() < TERM_HEADER_LEN + len {
            return Ok(None);
        }
        let payload = &buf[TERM_HEADER_LEN..TERM_HEADER_LEN + len];
        let total = TERM_HEADER_LEN + len;
        let frame = match op {
            TERM_OP_DATA => Self::Data(payload.to_vec()),
            TERM_OP_RESIZE => {
                if payload.len() != 8 {
                    return Err(ProtocolError::Io(std::io::Error::new(std::io::ErrorKind::InvalidData, "resize payload must be 8 bytes")));
                }
                Self::Resize {
                    cols: u16::from_be_bytes([payload[0], payload[1]]),
                    rows: u16::from_be_bytes([payload[2], payload[3]]),
                    xpix: u16::from_be_bytes([payload[4], payload[5]]),
                    ypix: u16::from_be_bytes([payload[6], payload[7]]),
                }
            }
            TERM_OP_SIGNAL | TERM_OP_EXIT => {
                if payload.len() != 4 {
                    return Err(ProtocolError::Io(std::io::Error::new(std::io::ErrorKind::InvalidData, "i32 payload must be 4 bytes")));
                }
                let val = i32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]);
                if op == TERM_OP_SIGNAL { Self::Signal(val) } else { Self::Exit(val) }
            }
            other => return Err(ProtocolError::UnknownOpcode(other)),
        };
        Ok(Some((frame, total)))
    }
}

fn frame_bytes(op: u8, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(TERM_HEADER_LEN + payload.len());
    out.push(op);
    out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    out.extend_from_slice(payload);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminal_frame_encode_decode_roundtrips_all_variants() {
        let frames = vec![
            TerminalFrame::Data(b"\x1b[32mok\x1b[0m\r\n".to_vec()),
            TerminalFrame::Resize { cols: 120, rows: 42, xpix: 1440, ypix: 960 },
            TerminalFrame::Signal(2),
            TerminalFrame::Exit(0),
        ];
        let mut wire = Vec::new();
        for f in &frames { wire.extend_from_slice(&f.encode()); }

        let mut offset = 0;
        let mut decoded = Vec::new();
        while let Some((frame, used)) = TerminalFrame::try_decode(&wire[offset..]).unwrap() {
            decoded.push(frame);
            offset += used;
        }
        assert_eq!(offset, wire.len());
        assert_eq!(decoded, frames);
        assert_eq!(TerminalFrame::try_decode(&wire[..3]).unwrap(), None);
        assert!(TerminalFrame::try_decode(&[0xEE, 0, 0, 0, 0]).is_err());
    }

    #[test]
    fn terminal_session_summary_roundtrips_json() {
        let s = TerminalSessionSummary {
            id: "term-1".into(), title: "zsh".into(), shell: "/bin/zsh".into(),
            cols: 80, rows: 24, clients: 1, exited: false, exit_code: None,
        };
        let encoded = serde_json::to_string(&s).unwrap();
        let back: TerminalSessionSummary = serde_json::from_str(&encoded).unwrap();
        assert_eq!(s, back);
    }
}
