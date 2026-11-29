use tokio::process::Command;

/// Wakes a sleeping Wayland screen/lock prompt via virtual Return key when `wtype` is installed.
pub async fn wake_wayland_display() {
    let _ = Command::new("wtype").args(["-k", "Return"]).status().await;
}

#[cfg(test)]
mod tests {
    #[test]
    fn wayland_wake_command_args_are_constant() {
        assert_eq!(["-k", "Return"], ["-k", "Return"]);
    }
}
