use std::path::Path;
use std::process::Command;
use crate::error::{DaemonError, Result};

pub fn check_madbfs_installed() -> Result<()> {
    match Command::new("which").arg("madbfs").output() {
        Ok(out) if out.status.success() => Ok(()),
        _ => Err(DaemonError::Storage(
            "madbfs client not found on host. Install via: yay -S madbfs-bin".into(),
        )),
    }
}

pub fn build_madbfs_args(
    serial: &str,
    root_path: &str,
    mount_point: &Path,
    port: Option<u16>,
    no_server: bool,
) -> Vec<String> {
    let mut args = Vec::new();
    let trimmed_serial = serial.trim();
    if !trimmed_serial.is_empty() && trimmed_serial != "auto" {
        args.push(format!("--serial={trimmed_serial}"));
    }
    if no_server {
        args.push("--no-server".into());
    }
    if let Some(p) = port {
        args.push(format!("--port={p}"));
    }
    args.push(format!("--root={root_path}"));
    args.push(mount_point.to_string_lossy().into_owned());
    args
}

pub fn mount_phone<P: AsRef<Path>>(
    serial: &str,
    remote_path: &str,
    mount_point: P,
) -> Result<()> {
    mount_phone_with_opts(serial, remote_path, mount_point, None, false)
}

pub fn mount_phone_with_opts<P: AsRef<Path>>(
    serial: &str,
    remote_path: &str,
    mount_point: P,
    port: Option<u16>,
    no_server: bool,
) -> Result<()> {
    check_madbfs_installed()?;

    let mount_point = mount_point.as_ref();
    let _ = Command::new("fusermount3")
        .args(["-u", "-z", mount_point.to_string_lossy().as_ref()])
        .status();

    if !mount_point.exists() {
        std::fs::create_dir_all(mount_point).map_err(|e| {
            DaemonError::Storage(format!("Failed to create mount directory: {}", e))
        })?;
    }

    let root_path = if remote_path.trim().is_empty() {
        "/sdcard"
    } else {
        remote_path.trim()
    };

    tracing::info!(
        target: "storage_process",
        serial,
        root_path,
        mount_point = %mount_point.display(),
        "Invoking madbfs to mount phone storage over ADB"
    );

    let args = build_madbfs_args(serial, root_path, mount_point, port, no_server);
    let mut cmd = Command::new("madbfs");
    cmd.args(&args);

    let status = cmd
        .status()
        .map_err(|e| DaemonError::Storage(format!("Failed executing madbfs: {}", e)))?;

    if !status.success() {
        return Err(DaemonError::Storage(format!(
            "madbfs failed with exit code: {:?}",
            status.code()
        )));
    }

    tracing::info!(
        target: "storage_process",
        mount_point = %mount_point.display(),
        "Phone storage successfully mounted via ADB FUSE"
    );
    Ok(())
}

pub fn unmount_phone<P: AsRef<Path>>(mount_point: P) -> Result<()> {
    let mount_point = mount_point.as_ref();
    if !mount_point.exists() {
        return Ok(());
    }

    tracing::info!(
        target: "storage_process",
        mount_point = %mount_point.display(),
        "Unmounting phone storage with fusermount3"
    );

    let _ = Command::new("fusermount3")
        .args(["-u", "-z", mount_point.to_string_lossy().as_ref()])
        .status();

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unmount_non_existent_path_returns_ok() {
        let fake_path = Path::new("/tmp/non_existent_singularity_mount_test_123");
        assert!(unmount_phone(fake_path).is_ok());
    }

    #[test]
    fn check_madbfs_installed_verifies_presence() {
        assert!(check_madbfs_installed().is_ok());
    }

    #[test]
    fn build_madbfs_args_default_shell_mount() {
        let args = build_madbfs_args("10.0.0.1:5555", "/sdcard", Path::new("/mnt/phone"), None, false);
        assert_eq!(args, vec!["--serial=10.0.0.1:5555", "--root=/sdcard", "/mnt/phone"]);
    }

    #[test]
    fn build_madbfs_args_rooted_custom_port() {
        let args = build_madbfs_args("10.0.0.1:5555", "/", Path::new("/mnt/root"), Some(23238), true);
        assert_eq!(
            args,
            vec!["--serial=10.0.0.1:5555", "--no-server", "--port=23238", "--root=/", "/mnt/root"]
        );
    }
}
