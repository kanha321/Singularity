use std::collections::HashMap;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWrite, AsyncWriteExt};
use singularity_core::{CommandResponse, FeatureCommand, FeatureContext, FeatureRegistry, HostBridge};
use crate::transport::SharedDeviceBridge;

async fn write_http_json<W: AsyncWrite + Unpin>(writer: &mut W, status: &str, json: &str) -> std::io::Result<()> {
    let resp = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{json}",
        json.len()
    );
    writer.write_all(resp.as_bytes()).await?;
    writer.flush().await
}

async fn write_ndjson_chunk<W: AsyncWrite + Unpin>(writer: &mut W, json_line: &str) -> std::io::Result<()> {
    let payload = format!("{json_line}\n");
    let chunk = format!("{:X}\r\n{}\r\n", payload.len(), payload);
    writer.write_all(chunk.as_bytes()).await?;
    writer.flush().await
}

pub async fn stream_monitor<W: AsyncWrite + Unpin>(
    params: &HashMap<String, String>,
    host_bridge: &Arc<HostBridge>,
    writer: &mut W,
) -> std::io::Result<()> {
    let interval_ms = params.get("interval_ms").and_then(|v| v.parse::<u64>().ok()).unwrap_or(1000);
    let mut rx = match host_bridge.monitor().subscribe_snapshots(interval_ms).await {
        Ok(rx) => rx,
        Err(e) => {
            return write_http_json(writer, "500 Internal Server Error", &serde_json::json!({ "error": e.to_string() }).to_string()).await;
        }
    };

    let header = "HTTP/1.1 200 OK\r\nContent-Type: application/x-ndjson\r\nTransfer-Encoding: chunked\r\nCache-Control: no-cache\r\nConnection: close\r\n\r\n";
    writer.write_all(header.as_bytes()).await?;
    writer.flush().await?;

    while let Some(snap) = rx.recv().await {
        if let Ok(line) = serde_json::to_string(&snap) {
            if write_ndjson_chunk(writer, &line).await.is_err() {
                return Ok(());
            }
        }
    }
    let _ = writer.write_all(b"0\r\n\r\n").await;
    writer.flush().await
}

pub async fn handle_monitor_detail<W: AsyncWrite + Unpin>(
    params: &HashMap<String, String>,
    host_bridge: &Arc<HostBridge>,
    writer: &mut W,
) -> std::io::Result<()> {
    let Some(pid) = params.get("pid").and_then(|v| v.parse::<u32>().ok()).filter(|&p| p > 0) else {
        return write_http_json(writer, "400 Bad Request", r#"{"error":"Missing or invalid pid"}"#).await;
    };
    match host_bridge.monitor().process_detail(pid).await {
        Ok(detail) => {
            let json = serde_json::to_string(&detail).unwrap_or_else(|_| "{}".into());
            write_http_json(writer, "200 OK", &json).await
        }
        Err(e) => write_http_json(writer, "404 Not Found", &serde_json::json!({ "error": e.to_string() }).to_string()).await,
    }
}

pub async fn handle_monitor_signal<R: AsyncReadExt + Unpin, W: AsyncWrite + Unpin>(
    headers: &HashMap<String, String>,
    reader: &mut R,
    writer: &mut W,
    registry: &Arc<FeatureRegistry>,
    device_bridge: &SharedDeviceBridge,
    host_bridge: &Arc<HostBridge>,
) -> std::io::Result<()> {
    let content_len = headers.get("content-length").and_then(|s| s.parse::<usize>().ok()).unwrap_or(0);
    let mut body = vec![0u8; content_len];
    if content_len > 0 { reader.read_exact(&mut body).await?; }
    let Ok(payload) = serde_json::from_slice::<serde_json::Value>(&body) else {
        return write_http_json(writer, "400 Bad Request", r#"{"error":"Invalid JSON body"}"#).await;
    };

    let dev_guard = device_bridge.read().await.clone();
    let ctx = FeatureContext::new(dev_guard.as_deref(), host_bridge);
    let cmd = FeatureCommand { target_feature: "monitor".into(), action: "signal".into(), payload };
    match registry.dispatch_command(&cmd, &ctx).await {
        Ok(CommandResponse::Ok(val)) => write_http_json(writer, "200 OK", &val.to_string()).await,
        Ok(CommandResponse::Err(e)) => write_http_json(writer, "400 Bad Request", &serde_json::json!({ "error": e }).to_string()).await,
        Ok(CommandResponse::Unsupported) => write_http_json(writer, "400 Bad Request", r#"{"error":"Unsupported"}"#).await,
        Err(e) => write_http_json(writer, "500 Internal Server Error", &serde_json::json!({ "error": e.to_string() }).to_string()).await,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[tokio::test]
    async fn monitor_detail_rejects_missing_or_zero_pid() {
        let host = Arc::new(HostBridge::noop());
        let mut out = Vec::new();
        handle_monitor_detail(&HashMap::new(), &host, &mut out).await.unwrap();
        let text = String::from_utf8_lossy(&out);
        assert!(text.starts_with("HTTP/1.1 400 Bad Request"));
    }
}
