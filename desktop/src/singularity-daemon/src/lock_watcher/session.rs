use std::sync::Arc;
use crate::display::DisplayBackend;
use super::adapter::ShellAdapter;
use super::adapters::helpers::{
    list_user_seat_sessions, logind_power_action, logind_terminate_user_sessions,
};
use super::detector::resolve_adapter;

#[allow(dead_code)]
pub async fn get_shell_adapter(display: Arc<dyn DisplayBackend>) -> Arc<dyn ShellAdapter> {
    resolve_adapter(None, display).await
}

pub async fn query_pc_screen_locked(adapter: &dyn ShellAdapter) -> bool {
    adapter.is_locked().await
}

pub async fn query_pc_logged_in() -> bool {
    !list_user_seat_sessions().await.is_empty()
}

pub async fn trigger_pc_unlock(adapter: &dyn ShellAdapter) {
    tracing::info!(target: "lock_watcher", adapter = adapter.name(), "Triggering PC screen unlock");
    let _ = tokio::time::timeout(std::time::Duration::from_millis(1500), adapter.unlock()).await;
}

pub async fn trigger_pc_lock(adapter: &dyn ShellAdapter) {
    tracing::info!(target: "lock_watcher", adapter = adapter.name(), "Triggering PC screen lock");
    let _ = tokio::time::timeout(std::time::Duration::from_millis(1500), adapter.lock()).await;
}

pub async fn trigger_pc_logout() {
    tracing::info!(target: "lock_watcher", "Triggering PC session logout via logind D-Bus");
    logind_terminate_user_sessions().await;
}

pub async fn trigger_pc_reboot() {
    tracing::info!(target: "lock_watcher", "Triggering PC reboot via logind D-Bus");
    logind_power_action("Reboot").await;
}

pub async fn trigger_pc_shutdown() {
    tracing::info!(target: "lock_watcher", "Triggering PC poweroff via logind D-Bus");
    logind_power_action("PowerOff").await;
}

pub async fn trigger_pc_suspend(adapter: &dyn ShellAdapter) {
    tracing::info!(target: "lock_watcher", "Locking screen and suspending PC");
    trigger_pc_lock(adapter).await;
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    logind_power_action("Suspend").await;
}

pub async fn trigger_pc_hibernate(adapter: &dyn ShellAdapter) {
    tracing::info!(target: "lock_watcher", "Locking screen and hibernating PC");
    trigger_pc_lock(adapter).await;
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    logind_power_action("Hibernate").await;
}
