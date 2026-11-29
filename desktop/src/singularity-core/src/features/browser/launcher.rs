use crate::bridge::DeviceBridge;
use crate::error::Result;
use crate::host::HostBridge;

pub async fn launch_url_on_device(device: &DeviceBridge, url: &str) -> Result<()> {
    device.shell().open_url(url).await
}

pub async fn launch_url_on_host(host: &HostBridge, url: &str) -> Result<()> {
    host.launcher().open_url(url).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use std::sync::Arc;
    use tokio::sync::Mutex;
    use crate::bridge::{DeviceInfo, ShellBridge, ShellCommandRunner};

    struct CapturingRunner { cmds: Mutex<Vec<String>> }

    #[async_trait]
    impl ShellCommandRunner for CapturingRunner {
        async fn exec_command(&self, command: &str) -> Result<String> {
            self.cmds.lock().await.push(command.to_string());
            Ok(String::new())
        }
    }

    #[tokio::test]
    async fn launch_url_on_device_delegates_through_shell_bridge() {
        let runner = Arc::new(CapturingRunner { cmds: Mutex::new(Vec::new()) });
        let shell = Arc::new(ShellBridge::with_runner(runner.clone()));
        let info = DeviceInfo { serial: "s".into(), model: "m".into(), android_version: "16".into() };
        let device = DeviceBridge::unrooted(info, shell, None);

        launch_url_on_device(&device, "https://example.com").await.unwrap();
        let cmds = runner.cmds.lock().await;
        assert_eq!(cmds.len(), 1);
        assert!(cmds[0].contains("https://example.com"));
    }
}
