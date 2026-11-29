/// Default host mount point for rootless Android user storage (/sdcard).
pub const DEFAULT_PHONE_MOUNT_PATH: &str = "/mnt/phone";

/// Default host mount point for rooted Android root filesystem (/).
pub const DEFAULT_ROOT_MOUNT_PATH: &str = "/mnt/root";

/// Separate TCP port for the elevated UID 0 madbfs-server backing `/mnt/root`.
pub const DEFAULT_ROOT_STORAGE_PORT: u16 = 23238;

/// Default reconnect interval in seconds when waiting on explicit device IP.
pub const DEFAULT_RECONNECT_SECS: u64 = 5;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn daemon_constants_match_expected_paths() {
        assert_eq!(DEFAULT_PHONE_MOUNT_PATH, "/mnt/phone");
        assert_eq!(DEFAULT_ROOT_MOUNT_PATH, "/mnt/root");
        assert_eq!(DEFAULT_ROOT_STORAGE_PORT, 23238);
        assert_eq!(DEFAULT_RECONNECT_SECS, 5);
    }
}
