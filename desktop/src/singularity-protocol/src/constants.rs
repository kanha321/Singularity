use std::path::PathBuf;

/// Default port for the daemon reverse HTTP file and streaming server.
pub const DEFAULT_FILE_SERVER_PORT: u16 = 8920;

/// Default port for the daemon reverse PCM audio stream server.
pub const DEFAULT_AUDIO_SERVER_PORT: u16 = 8921;

/// Direct TCP port used by Android companion Find My Phone trigger.
pub const DIRECT_FIND_TCP_PORT: u16 = 2828;

/// Abstract UNIX domain socket exposed by the Android companion AppBridgeService.
pub const SINGULARITY_APP_SOCKET: &str = "singularity_app";

/// Android companion application package identifier.
pub const APP_PACKAGE_NAME: &str = "com.kanhaji.singularity";

/// Android foreground service component hosting AppBridgeService.
pub const APP_SERVICE_COMPONENT: &str = "com.kanhaji.singularity/.service.AppBridgeService";

/// Default local IPC UNIX socket filename under `/run/user/<uid>/`.
pub const DEFAULT_IPC_SOCKET_NAME: &str = "singularity.sock";

/// Resolves the canonical local IPC UNIX domain socket path for the current user.
pub fn default_ipc_socket_path() -> PathBuf {
    let uid = std::env::var("UID").unwrap_or_else(|_| "1000".into());
    PathBuf::from(format!("/run/user/{uid}/{DEFAULT_IPC_SOCKET_NAME}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_ipc_socket_path_ends_with_singularity_sock() {
        let path = default_ipc_socket_path();
        assert_eq!(path.file_name().and_then(|n| n.to_str()), Some(DEFAULT_IPC_SOCKET_NAME));
        assert!(path.starts_with("/run/user"));
    }

    #[test]
    fn shared_network_and_app_constants_match_contract() {
        assert_eq!(DEFAULT_FILE_SERVER_PORT, 8920);
        assert_eq!(DEFAULT_AUDIO_SERVER_PORT, 8921);
        assert_eq!(DIRECT_FIND_TCP_PORT, 2828);
        assert_eq!(SINGULARITY_APP_SOCKET, "singularity_app");
    }
}
