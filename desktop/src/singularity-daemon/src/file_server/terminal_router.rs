use std::collections::HashMap;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::sync::broadcast::error::RecvError;
use singularity_protocol::{CreateTerminalRequest, TerminalFrame};
use crate::terminal::TerminalManager;

async fn write_http_json<W: AsyncWrite + Unpin>(writer: &mut W, status: &str, json: &str) -> std::io::Result<()> {
    let resp = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{json}",
        json.len()
    );
    writer.write_all(resp.as_bytes()).await?;
    writer.flush().await
}

pub async fn handle_terminal_http<R: AsyncReadExt + Unpin, W: AsyncWrite + Unpin>(
    method: &str,
    route: &str,
    params: &HashMap<String, String>,
    headers: &HashMap<String, String>,
    reader: &mut R,
    writer: &mut W,
    manager: &Arc<TerminalManager>,
) -> std::io::Result<()> {
    match (method, route) {
        ("GET", "/api/terminal/sessions") => {
            let list = manager.list_sessions().await;
            let json = serde_json::to_string(&list).unwrap_or_else(|_| "[]".into());
            write_http_json(writer, "200 OK", &json).await
        }
        ("POST", "/api/terminal/create") => {
            let req = read_json_body::<CreateTerminalRequest, R>(headers, reader).await?.unwrap_or_default();
            match manager.create_session(req).await {
                Ok(sess) => write_http_json(writer, "200 OK", &serde_json::to_string(&sess).unwrap_or_default()).await,
                Err(e) => write_http_json(writer, "500 Internal Server Error", &serde_json::json!({ "error": e.to_string() }).to_string()).await,
            }
        }
        ("POST", "/api/terminal/close") => {
            let body = read_json_body::<serde_json::Value, R>(headers, reader).await?;
            let id = params.get("id").map(|s| s.as_str())
                .or_else(|| body.as_ref().and_then(|v| v.get("id").and_then(|x| x.as_str())))
                .unwrap_or("");
            if !id.is_empty() && manager.close_session(id).await {
                write_http_json(writer, "200 OK", &serde_json::json!({ "ok": true, "id": id }).to_string()).await
            } else {
                write_http_json(writer, "404 Not Found", r#"{"error":"Terminal session not found"}"#).await
            }
        }
        ("GET", "/api/terminal/attach") => attach_duplex_stream(params, reader, writer, manager).await,
        _ => write_http_json(writer, "404 Not Found", r#"{"error":"Unknown terminal route"}"#).await,
    }
}

async fn read_json_body<T: serde::de::DeserializeOwned, R: AsyncReadExt + Unpin>(
    headers: &HashMap<String, String>,
    reader: &mut R,
) -> std::io::Result<Option<T>> {
    let len = headers.get("content-length").and_then(|v| v.parse::<usize>().ok()).unwrap_or(0).min(64 * 1024);
    if len == 0 { return Ok(None); }
    let mut buf = vec![0u8; len];
    reader.read_exact(&mut buf).await?;
    Ok(serde_json::from_slice(&buf).ok())
}

async fn attach_duplex_stream<R: AsyncReadExt + Unpin, W: AsyncWrite + Unpin>(
    params: &HashMap<String, String>,
    reader: &mut R,
    writer: &mut W,
    manager: &Arc<TerminalManager>,
) -> std::io::Result<()> {
    let cols = params.get("cols").and_then(|v| v.parse::<u16>().ok()).unwrap_or(80);
    let rows = params.get("rows").and_then(|v| v.parse::<u16>().ok()).unwrap_or(24);
    let xpix = params.get("xpix").and_then(|v| v.parse::<u16>().ok()).unwrap_or(0);
    let ypix = params.get("ypix").and_then(|v| v.parse::<u16>().ok()).unwrap_or(0);
    let req_id = params.get("id").map(|s| s.as_str());

    let session = match manager.get_or_create(req_id, cols, rows, xpix, ypix).await {
        Ok(s) => s,
        Err(e) => return write_http_json(writer, "500 Internal Server Error", &serde_json::json!({ "error": e.to_string() }).to_string()).await,
    };

    let (replay, mut rx, _guard) = session.attach();
    let header = format!(
        "HTTP/1.1 101 Switching Protocols\r\nUpgrade: singularity-pty\r\nConnection: Upgrade\r\nX-Terminal-Id: {}\r\n\r\n",
        session.id
    );
    writer.write_all(header.as_bytes()).await?;
    if !replay.is_empty() {
        writer.write_all(&TerminalFrame::Data(replay).encode()).await?;
    }
    if let Some(code) = session.summary().exit_code {
        writer.write_all(&TerminalFrame::Exit(code).encode()).await?;
        writer.flush().await?;
        return Ok(());
    }
    writer.flush().await?;

    let mut in_buf = Vec::with_capacity(4096);
    let mut read_tmp = [0u8; 4096];
    loop {
        tokio::select! {
            out_evt = rx.recv() => match out_evt {
                Ok(frame) => {
                    let is_exit = matches!(frame, TerminalFrame::Exit(_));
                    writer.write_all(&frame.encode()).await?;
                    writer.flush().await?;
                    if is_exit { break; }
                }
                Err(RecvError::Lagged(_)) => continue,
                Err(RecvError::Closed) => break,
            },
            in_read = reader.read(&mut read_tmp) => match in_read {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    in_buf.extend_from_slice(&read_tmp[..n]);
                    while let Ok(Some((frame, used))) = TerminalFrame::try_decode(&in_buf) {
                        in_buf.drain(..used);
                        match frame {
                            TerminalFrame::Data(bytes) => { let _ = session.write_input(&bytes).await; }
                            TerminalFrame::Resize { cols, rows, xpix, ypix } => session.resize(cols, rows, xpix, ypix),
                            TerminalFrame::Signal(sig) => session.send_signal(sig),
                            TerminalFrame::Exit(_) => {}
                        }
                    }
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn terminal_sessions_endpoint_returns_json_array() {
        let mgr = TerminalManager::new();
        let mut reader: &[u8] = &[];
        let mut out = Vec::new();
        handle_terminal_http("GET", "/api/terminal/sessions", &HashMap::new(), &HashMap::new(), &mut reader, &mut out, &mgr).await.unwrap();
        let text = String::from_utf8_lossy(&out);
        assert!(text.starts_with("HTTP/1.1 200 OK"));
        assert!(text.ends_with("[]"));
    }
}
