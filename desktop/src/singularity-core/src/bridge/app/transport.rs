use async_trait::async_trait;
use tokio::sync::mpsc::UnboundedSender;
use singularity_protocol::{
    AppAuthOutcome, AppAuthRequest, AuthProgressEvent, DevicePairingInfo, InboundAppSync,
    OutboundAppSync,
};
use crate::error::Result;

/// Transport boundary for typed communication with the Android companion app.
#[async_trait]
pub trait AppTransport: Send + Sync {
    async fn authenticate(
        &self,
        req: AppAuthRequest,
        progress_tx: UnboundedSender<AuthProgressEvent>,
    ) -> Result<AppAuthOutcome>;

    async fn pair_device(&self) -> Result<DevicePairingInfo>;

    async fn cancel_auth(&self) -> Result<()>;

    async fn set_find_ring(&self, ring: bool) -> Result<()>;

    async fn exchange_session_sync(&self, outbound: OutboundAppSync) -> Result<InboundAppSync>;

    async fn send_feature_message(
        &self,
        feature: &str,
        action: &str,
        payload: serde_json::Value,
    ) -> Result<()>;

    async fn request_feature(
        &self,
        feature: &str,
        action: &str,
        payload: serde_json::Value,
    ) -> Result<serde_json::Value>;
}
