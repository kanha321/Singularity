use std::process::Stdio;
use std::time::Duration;
use tokio::process::{Child, Command};
use crate::error::{DaemonError, Result};

pub fn buffer_ms(low_latency: bool) -> u32 { if low_latency { 45 } else { 110 } }

pub fn spawn_audio_scrcpy(serial: &str, target_sink: &str, low_latency: bool) -> Result<Child> {
    let buf = buffer_ms(low_latency).to_string();
    let mut cmd = Command::new("scrcpy");
    cmd.args([
        "-s", serial, "--no-video", "--no-window", "--no-control", "--audio-source=output",
        &format!("--audio-buffer={buf}"), &format!("--audio-output-buffer={buf}"),
    ])
    .stdin(Stdio::null())
    .stdout(Stdio::null())
    .stderr(Stdio::null())
    .env("SDL_VIDEODRIVER", "dummy")
    .env("PULSE_SINK", target_sink)
    .env("PIPEWIRE_NODE", target_sink);
    cmd.spawn().map_err(DaemonError::Io)
}

pub async fn terminate_worker_child(child: &mut Child) {
    if child.try_wait().ok().flatten().is_some() { return; }
    if let Some(pid) = child.id() {
        unsafe { libc::kill(pid as libc::pid_t, libc::SIGTERM); }
        if tokio::time::timeout(Duration::from_millis(1200), child.wait()).await.is_err() {
            let _ = child.kill().await;
            let _ = child.wait().await;
        }
    }
}

/// Stops any existing local child and phone-side audio server before spawning a fresh stream.
pub async fn respawn_audio_child(
    child_slot: &mut Option<Child>,
    serial: &str,
    target_sink: &str,
    low_latency: bool,
) -> Result<Child> {
    if let Some(mut old) = child_slot.take() {
        terminate_worker_child(&mut old).await;
    }
    if crate::companion::has_live_audio_server(serial).await == Some(true) {
        let _ = crate::companion::kill_audio(serial).await;
    }
    spawn_audio_scrcpy(serial, target_sink, low_latency)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buffer_ms_switches_by_low_latency_flag() {
        assert_eq!(buffer_ms(true), 45);
        assert_eq!(buffer_ms(false), 110);
    }
}
