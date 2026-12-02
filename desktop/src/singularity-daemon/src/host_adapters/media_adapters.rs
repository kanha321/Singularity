use async_trait::async_trait;
use std::sync::Arc;
use tokio::sync::Mutex;
use singularity_core::error::{CoreError, Result};
use singularity_core::host::{HostAudioPort, HostCameraPort};
use singularity_protocol::{
    ActiveAudioRouteInfo, AudioRouteCommand, AudioSinkInfo, CameraConfig, CameraLens, CameraStatus,
    DiscoveredCamera, MediaState,
};
use crate::audio::AudioWorker;
use crate::camera::CameraSupervisor;
use crate::lock_watcher::audio_action::{compute_active_audio_route, handle_audio_action};

pub struct DaemonAudioAdapter {
    pub worker: Arc<Mutex<AudioWorker>>,
    pub cached_sinks: Arc<Mutex<Vec<AudioSinkInfo>>>,
}

#[async_trait]
impl HostAudioPort for DaemonAudioAdapter {
    async fn query_sinks(&self) -> Vec<AudioSinkInfo> {
        let sinks = crate::audio::query_laptop_sinks().await;
        *self.cached_sinks.lock().await = sinks.clone();
        sinks
    }

    async fn active_route(&self, phone_media: Option<&MediaState>) -> Option<ActiveAudioRouteInfo> {
        let mut w = self.worker.lock().await;
        let sink = if w.is_active() { w.current_sink().map(str::to_string) } else { None };
        drop(w);
        let sinks = self.cached_sinks.lock().await.clone();
        compute_active_audio_route(sink.as_deref(), &sinks, phone_media).await
    }

    async fn active_phone_sink(&self) -> Option<String> {
        self.worker.lock().await.active_phone_sink()
    }

    async fn ensure_healthy(&self, serial: &str) -> Result<()> {
        self.worker.lock().await.ensure_healthy(serial).await
            .map_err(|e| CoreError::FeatureError { feature: "audio", message: e.to_string() })
    }

    async fn set_volume(&self, sink: &str, volume: u32) -> Result<()> {
        crate::audio::set_sink_volume(sink, volume).await
            .map_err(|e| CoreError::FeatureError { feature: "audio", message: e.to_string() })
    }

    async fn set_mute(&self, sink: &str, mute: bool) -> Result<()> {
        crate::audio::set_sink_mute(sink, mute).await
            .map_err(|e| CoreError::FeatureError { feature: "audio", message: e.to_string() })
    }

    async fn set_route(&self, serial: &str, target_sink: Option<&str>) -> Result<()> {
        let cmd = AudioRouteCommand {
            action: "set_route".into(), target_sink: target_sink.map(str::to_string),
            laptop_to_phone: false, volume: None, mute: None, low_latency: None,
        };
        let mut w = self.worker.lock().await;
        let mut sinks = self.cached_sinks.lock().await;
        handle_audio_action(&cmd, &mut w, serial, &mut sinks).await;
        Ok(())
    }

    async fn start_laptop_stream(&self) -> Result<()> {
        let cmd = AudioRouteCommand {
            action: "start_laptop_stream".into(), target_sink: None,
            laptop_to_phone: false, volume: None, mute: None, low_latency: None,
        };
        let mut w = self.worker.lock().await;
        let mut sinks = self.cached_sinks.lock().await;
        handle_audio_action(&cmd, &mut w, "", &mut sinks).await;
        Ok(())
    }

    async fn set_low_latency(&self, low_latency: bool) -> Result<()> {
        self.worker.lock().await.set_low_latency(low_latency).await
            .map_err(|e| CoreError::FeatureError { feature: "audio", message: e.to_string() })
    }

    async fn stop_stream(&self) -> Result<()> { self.worker.lock().await.stop().await; Ok(()) }
}

pub struct DaemonCameraAdapter {
    pub supervisor: CameraSupervisor,
}

#[async_trait]
impl HostCameraPort for DaemonCameraAdapter {
    async fn start(&self, serial: &str, config: Option<CameraConfig>, discovered: &[DiscoveredCamera]) -> Result<CameraStatus> {
        self.supervisor.start_with_discovered(serial, config, discovered).await
            .map_err(|e| CoreError::FeatureError { feature: "camera", message: e.to_string() })
    }
    async fn stop(&self) -> Result<()> {
        self.supervisor.stop().await
            .map_err(|e| CoreError::FeatureError { feature: "camera", message: e.to_string() })
    }
    async fn switch_lens(&self, serial: &str, lens: CameraLens, discovered: &[DiscoveredCamera]) -> Result<CameraStatus> {
        self.supervisor.switch_lens_with_discovered(serial, lens, discovered).await
            .map_err(|e| CoreError::FeatureError { feature: "camera", message: e.to_string() })
    }
    async fn set_zoom(&self, zoom: f32) -> Result<()> {
        self.supervisor.set_zoom(zoom).await.map(|_| ())
            .map_err(|e| CoreError::FeatureError { feature: "camera", message: e.to_string() })
    }
    async fn set_torch_state(&self, enabled: bool) -> Result<()> {
        self.supervisor.set_torch(enabled).await
            .map_err(|e| CoreError::FeatureError { feature: "camera", message: e.to_string() })
    }
    async fn status(&self) -> CameraStatus { self.supervisor.status().await }
    async fn is_streaming(&self) -> bool { self.supervisor.is_streaming().await }
}
