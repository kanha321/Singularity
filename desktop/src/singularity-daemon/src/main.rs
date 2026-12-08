mod assets;
mod audio;
mod auth_cache;
mod biometric;
mod camera;
mod clipboard;
pub mod companion;
mod config;
mod constants;
pub mod crypto;
mod deployer;
mod display;
mod error;
mod file_server;
pub mod find;
mod host_adapters;
mod input;
mod lifecycle;
mod lock_watcher;
mod media;
pub mod notification;
mod process;
mod scrcpy_control;
mod server;
mod singleton;
mod storage;
mod supervisor;
mod system_monitor;
mod terminal;
mod transport;

use std::sync::Arc;
use clap::Parser;
use config::DaemonConfig;
use server::IpcServer;
use singularity_protocol::constants::{DEFAULT_AUDIO_SERVER_PORT, DEFAULT_FILE_SERVER_PORT};
use singleton::SingletonLock;
use tokio::sync::Mutex;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::registry()
        .with(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "singularity=debug,info".into()))
        .with(tracing_subscriber::fmt::layer())
        .init();

    let config = DaemonConfig::parse();
    let socket_path = config.resolved_socket_path();
    let _singleton = SingletonLock::acquire(&socket_path)?;

    tracing::info!("Starting Singularity Daemon v{}", env!("CARGO_PKG_VERSION"));
    if config.simulate_non_root {
        tracing::warn!("⚠️  SIMULATE NON-ROOT ACTIVE: DeviceBridge will treat target as unrooted (root: None)");
    }

    let clip_sync = Arc::new(clipboard::ClipboardSyncState::new());
    let scrcpy_hub = scrcpy_control::ScrcpyControlHub::new();
    let (dead_link_tx, _) = tokio::sync::watch::channel(0u64);
    let registry = Arc::new(singularity_core::builtin_registry());
    let device_bridge = transport::new_shared_device_bridge();
    let active_device = Arc::new(tokio::sync::RwLock::new(config.adb_address.clone()));
    let wake_supervisor = Arc::new(tokio::sync::Notify::new());

    let storage_tunnel = Arc::new(Mutex::new(None));
    let active_mounts = Arc::new(Mutex::new(Vec::new()));
    let auth_cache = auth_cache::new_auth_cache();
    let camera = camera::CameraSupervisor::new();
    let audio_worker = Arc::new(Mutex::new(audio::AudioWorker::new()));
    let cached_sinks = Arc::new(Mutex::new(Vec::new()));
    let display_adaptive = Arc::new(display::AdaptiveDisplayBackend::new(config.display.as_deref()));
    let display: Arc<dyn display::DisplayBackend> = Arc::clone(&display_adaptive) as _;
    display.ensure_env();
    let media_sync = Arc::new(Mutex::new(lock_watcher::MediaSynchronizer::start().await));
    let terminal_mgr = terminal::TerminalManager::new();
    let input_mgr = input::InputManager::new(Arc::clone(&scrcpy_hub), Arc::clone(&display), true);
    if !config.no_evdev_hotkey {
        input::hotkey::start_idle_hotkey_listener(Arc::clone(&input_mgr), tokio::runtime::Handle::current());
    }
    let locker_adaptive = Arc::new(lock_watcher::AdaptiveShellAdapter::new(config.shell.as_deref(), Arc::clone(&display_adaptive)).await);
    let locker: Arc<dyn lock_watcher::ShellAdapter> = Arc::clone(&locker_adaptive) as _;

    let host_bridge = host_adapters::build_host_bridge(
        Arc::clone(&device_bridge),
        Arc::clone(&clip_sync),
        Arc::clone(&display),
        Arc::clone(&locker),
        camera,
        audio_worker,
        cached_sinks,
        active_mounts,
        storage_tunnel,
        config.auto_mount,
        media_sync,
        Arc::clone(&terminal_mgr), Arc::clone(&input_mgr),
    );
    let coordinator = lifecycle::SessionLifecycleCoordinator::new(Arc::clone(&registry), Arc::clone(&host_bridge));
    input_mgr.bind_lifecycle(coordinator.subscribe(), coordinator.cadence_wake());

    let server = IpcServer::bind(
        &socket_path,
        Arc::clone(&registry),
        Arc::clone(&device_bridge),
        Arc::clone(&host_bridge),
        Arc::clone(&active_device),
        Arc::clone(&auth_cache),
        Arc::clone(&wake_supervisor),
    )?;

    let local_clip_sync = Arc::clone(&clip_sync);
    let display_kind = display.kind();
    let _watcher_handle = match display.start_clipboard_watcher(Arc::new(move |text| { local_clip_sync.submit_local(text); })) {
        Ok(h) => { tracing::info!(target: "daemon", display = %display_kind, "Native desktop clipboard watcher online"); Some(h) }
        Err(e) => { tracing::warn!(target: "daemon", display = %display_kind, error = %e, "Desktop clipboard watcher unavailable"); None }
    };

    let _lock_handle = lock_watcher::start_lock_watcher(
        Arc::clone(&active_device), auth_cache, locker_adaptive,
        Arc::clone(&registry), Arc::clone(&device_bridge), Arc::clone(&host_bridge),
        Arc::clone(&clip_sync), dead_link_tx.clone(), Arc::clone(&coordinator),
    );
    let _file_server_handle = file_server::start_file_server(
        coordinator.subscribe(), Arc::clone(&registry), Arc::clone(&device_bridge),
        Arc::clone(&host_bridge), Arc::clone(&terminal_mgr), DEFAULT_FILE_SERVER_PORT,
    );
    let _audio_server_handle = audio::start_audio_server(coordinator.subscribe(), DEFAULT_AUDIO_SERVER_PORT);
    let _beacon_handle = transport::discovery::start_beacon_listener(Arc::clone(&active_device), Arc::clone(&wake_supervisor));

    let supervisor = supervisor::start_supervisor(
        config.adb_address, config.reconnect_interval_secs, config.simulate_non_root, config.auto_mount,
        active_device, Arc::clone(&coordinator), device_bridge, Arc::clone(&host_bridge),
        clip_sync, Arc::clone(&display), dead_link_tx, wake_supervisor, scrcpy_hub,
    );

    tokio::select! {
        _ = server.accept_loop() => {},
        _ = supervisor => {},
        _ = tokio::signal::ctrl_c() => { tracing::info!("Received SIGINT, initiating graceful shutdown"); }
    }

    coordinator.disconnect(singularity_protocol::DisconnectReason::DaemonShutdown).await;
    let _ = host_bridge.storage().unmount().await;
    if socket_path.exists() { let _ = std::fs::remove_file(&socket_path); }

    tracing::info!("Singularity Daemon stopped");
    Ok(())
}
