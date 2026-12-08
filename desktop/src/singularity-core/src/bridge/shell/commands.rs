/// Builds an Android intent command prioritizing Chrome with default-browser fallback.
pub(super) fn build_open_url_command(url: &str) -> String {
    let escaped = url.replace('\'', "'\\''");
    format!(
        "am start -a android.intent.action.VIEW -c android.intent.category.BROWSABLE -d '{escaped}' -p com.android.chrome >/dev/null 2>&1 || am start -a android.intent.action.VIEW -c android.intent.category.BROWSABLE -d '{escaped}'"
    )
}

/// Builds the foreground service launch command for AppBridgeService.
pub(super) fn build_start_service_command(component: &str) -> String {
    format!("am start-foreground-service -n {component}")
}

/// Builds the detached app_process launch script for SingularityCompanion DEX.
pub(super) fn build_launch_companion_command(dex_path: &str) -> String {
    format!(
        "for p in $(pidof app_process); do case \"$(tr '\\0' ' ' < /proc/$p/cmdline 2>/dev/null)\" in *SingularityCompanion*) kill -9 $p 2>/dev/null;; esac; done; CLASSPATH={dex_path} nohup app_process / SingularityCompanion >/dev/null 2>&1 &"
    )
}

/// Builds the cleanup script terminating orphaned scrcpy audio-capture processes.
pub(super) fn build_cleanup_audio_script() -> &'static str {
    r#"for pid in $(pidof app_process); do if [ -f /proc/$pid/cmdline ]; then cmd=$(cat /proc/$pid/cmdline | tr '\0' ' '); case "$cmd" in *"video=false"*"control=false"*) case "$cmd" in *"audio=false"*) ;; *) kill -9 $pid 2>/dev/null ;; esac ;; esac; fi; done"#
}

/// Builds the cleanup script terminating orphaned headless clipboard scrcpy-server processes.
pub(super) fn build_cleanup_clipboard_script() -> &'static str {
    r#"for pid in $(pidof app_process); do if [ -f /proc/$pid/cmdline ]; then cmd=$(cat /proc/$pid/cmdline | tr '\0' ' '); case "$cmd" in *"com.genymobile.scrcpy.Server"*"video=false"*"audio=false"*"control=true"*"clipboard_autosync=true"*) kill -9 $pid 2>/dev/null ;; esac; fi; done"#
}

pub(super) fn build_exists_command(path: &str) -> String {
    let escaped = path.replace('\'', "'\\''");
    format!("[ -e '{escaped}' ] && echo YES || echo NO")
}

pub(super) fn build_grant_notification_permissions_script(package: &str) -> String {
    let pkg = package.replace('\'', "'\\''");
    format!(
        "cmd role set-bypassing-role-qualification true 2>/dev/null || true; \
         cmd role add-role-holder --user 0 android.app.role.COMPANION_DEVICE_COMPUTER '{pkg}' 2>/dev/null || true; \
         cmd role set-bypassing-role-qualification false 2>/dev/null || true; \
         cmd appops set --user 0 '{pkg}' RECEIVE_SENSITIVE_NOTIFICATIONS allow 2>/dev/null || true; \
         pm grant '{pkg}' android.permission.RECEIVE_SMS 2>/dev/null || true; \
         pm grant '{pkg}' android.permission.READ_SMS 2>/dev/null || true"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_open_url_command_escapes_single_quotes() {
        let cmd = build_open_url_command("https://example.com/a?q='x'");
        assert!(cmd.contains("https://example.com/a?q='\\''x'\\''"));
        assert!(cmd.contains("-p com.android.chrome"));
    }

    #[test]
    fn build_start_service_command_targets_component() {
        let cmd = build_start_service_command("com.example/.Svc");
        assert_eq!(cmd, "am start-foreground-service -n com.example/.Svc");
    }

    #[test]
    fn build_launch_companion_command_sets_classpath() {
        let cmd = build_launch_companion_command("/data/local/tmp/comp.dex");
        assert!(cmd.contains("CLASSPATH=/data/local/tmp/comp.dex"));
        assert!(cmd.contains("SingularityCompanion"));
    }

    #[test]
    fn grant_notification_permissions_script_sets_role_and_resets_bypass() {
        let cmd = build_grant_notification_permissions_script("com.kanhaji.singularity");
        assert!(cmd.contains("COMPANION_DEVICE_COMPUTER"));
        assert!(cmd.contains("set-bypassing-role-qualification true"));
        assert!(cmd.contains("set-bypassing-role-qualification false"));
        assert!(cmd.contains("RECEIVE_SENSITIVE_NOTIFICATIONS allow"));
        assert!(cmd.contains("RECEIVE_SMS"));
    }

    #[test]
    fn cleanup_clipboard_script_targets_headless_control_server_only() {
        let cmd = build_cleanup_clipboard_script();
        assert!(cmd.contains("com.genymobile.scrcpy.Server"));
        assert!(cmd.contains("audio=false"));
        assert!(cmd.contains("control=true"));
        assert!(cmd.contains("clipboard_autosync=true"));
    }
}
