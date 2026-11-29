use async_trait::async_trait;
use tokio::process::Command;
use crate::display::DisplayServerKind;
use crate::error::Result;
use super::super::adapter::ShellAdapter;
use super::helpers::binary_exists;

const DISPLAYS: &[DisplayServerKind] = &[DisplayServerKind::Wayland];

/// Shell adapter for Caelestia QuickShell (`caelestia shell`).
pub struct CaelestiaAdapter;

#[async_trait]
impl ShellAdapter for CaelestiaAdapter {
    fn name(&self) -> &'static str {
        "caelestia"
    }

    fn supported_displays(&self) -> &'static [DisplayServerKind] {
        DISPLAYS
    }

    fn priority(&self) -> u8 {
        100
    }

    async fn is_available(&self) -> bool {
        if !binary_exists("caelestia").await {
            return false;
        }
        crate::process::any_cmdline_matches(|cmd| {
            cmd.contains("caelestia shell") || (cmd.contains("qs") && cmd.contains("caelestia"))
        })
    }

    async fn is_locked(&self) -> bool {
        Command::new("caelestia")
            .args(["shell", "lock", "isLocked"])
            .output()
            .await
            .map(|o| String::from_utf8_lossy(&o.stdout).trim() == "true")
            .unwrap_or(false)
    }

    async fn lock(&self) -> Result<()> {
        let _ = Command::new("caelestia").args(["shell", "lock", "lock"]).status().await;
        Ok(())
    }

    async fn unlock(&self) -> Result<()> {
        let _ = Command::new("caelestia").args(["shell", "lock", "unlock"]).status().await;
        Ok(())
    }

    async fn inhibit_idle(&self) -> Result<()> {
        let _ = Command::new("caelestia").args(["shell", "idleInhibitor", "enable"]).status().await;
        Ok(())
    }

    async fn uninhibit_idle(&self) -> Result<()> {
        let _ = Command::new("caelestia").args(["shell", "idleInhibitor", "disable"]).status().await;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caelestia_adapter_declares_wayland_high_priority() {
        let adapter = CaelestiaAdapter;
        assert_eq!(adapter.name(), "caelestia");
        assert_eq!(adapter.supported_displays(), &[DisplayServerKind::Wayland]);
        assert_eq!(adapter.priority(), 100);
    }
}
