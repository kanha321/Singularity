use std::collections::HashMap;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use singularity_core::{CommandResponse, FeatureCommand, FeatureContext, FeatureRegistry, HostBridge};
use crate::transport::SharedDeviceBridge;

pub async fn handle_browser_options<W: AsyncWriteExt + Unpin>(write_half: &mut W) -> std::io::Result<()> {
    let resp = "HTTP/1.1 204 No Content\r\n\
Access-Control-Allow-Origin: *\r\n\
Access-Control-Allow-Methods: POST, OPTIONS\r\n\
Access-Control-Allow-Headers: Content-Type\r\n\
Connection: close\r\n\r\n";
    write_half.write_all(resp.as_bytes()).await?;
    write_half.flush().await
}

async fn read_url_body<R: AsyncReadExt + Unpin>(headers: &HashMap<String, String>, reader: &mut R) -> std::io::Result<Option<String>> {
    let content_len = headers.get("content-length").and_then(|v| v.parse::<usize>().ok()).unwrap_or(0);
    let mut body = vec![0u8; content_len];
    if content_len > 0 { reader.read_exact(&mut body).await?; }

    #[derive(serde::Deserialize)]
    struct OpenUrlReq { url: Option<String> }
    Ok(serde_json::from_slice::<OpenUrlReq>(&body).ok().and_then(|r| r.url))
}

async fn write_json<W: AsyncWriteExt + Unpin>(write_half: &mut W, status: &str, json: &str) -> std::io::Result<()> {
    let resp = format!(
        "HTTP/1.1 {status}\r\nAccess-Control-Allow-Origin: *\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{json}",
        json.len()
    );
    write_half.write_all(resp.as_bytes()).await?;
    write_half.flush().await
}

pub async fn handle_browser_post<R: AsyncReadExt + Unpin, W: AsyncWriteExt + Unpin>(
    headers: &HashMap<String, String>,
    reader: &mut R,
    write_half: &mut W,
    registry: &Arc<FeatureRegistry>,
    device_bridge: &SharedDeviceBridge,
    host_bridge: &Arc<HostBridge>,
    action: &str,
) -> std::io::Result<()> {
    let Some(url) = read_url_body(headers, reader).await? else {
        return write_json(write_half, "400 Bad Request", r#"{"error":"Missing or invalid url field"}"#).await;
    };

    let dev_guard = device_bridge.read().await.clone();
    let ctx = FeatureContext::new(dev_guard.as_deref(), host_bridge);
    let cmd = FeatureCommand {
        target_feature: "browser".into(),
        action: action.into(),
        payload: serde_json::json!({ "url": url }),
    };

    match registry.dispatch_command(&cmd, &ctx).await {
        Ok(CommandResponse::Ok(_)) => write_json(write_half, "200 OK", r#"{"status":"ok"}"#).await,
        Ok(CommandResponse::Err(e)) => {
            write_json(write_half, "500 Internal Server Error", &serde_json::json!({ "error": e }).to_string()).await
        }
        Ok(CommandResponse::Unsupported) => {
            write_json(write_half, "400 Bad Request", r#"{"error":"Unsupported browser action"}"#).await
        }
        Err(e) => {
            let status = if dev_guard.is_none() && action == "open_url" {
                "503 Service Unavailable"
            } else {
                "500 Internal Server Error"
            };
            write_json(write_half, status, &serde_json::json!({ "error": e.to_string() }).to_string()).await
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transport::new_shared_device_bridge;

    #[tokio::test]
    async fn handle_browser_post_returns_503_when_device_disconnected() {
        let reg = Arc::new(singularity_core::builtin_registry());
        let dev = new_shared_device_bridge();
        let host = Arc::new(HostBridge::noop());
        let body = br#"{"url":"https://example.com"}"#;
        let mut headers = HashMap::new();
        headers.insert("content-length".into(), body.len().to_string());
        let mut reader = &body[..];
        let mut out = Vec::new();
        handle_browser_post(&headers, &mut reader, &mut out, &reg, &dev, &host, "open_url").await.unwrap();
        let resp = String::from_utf8_lossy(&out);
        assert!(resp.starts_with("HTTP/1.1 503"));
    }
}
