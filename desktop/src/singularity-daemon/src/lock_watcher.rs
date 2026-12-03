pub mod action_handler;
pub mod adapter;
pub mod adapters;
pub mod adaptive;
pub mod audio_action;
pub mod clipboard_sync;
pub mod detector;
pub mod input_activity;
pub mod media_sync;
pub mod proximity;
pub mod runner;
pub mod session;
pub mod stream;

#[allow(unused_imports)]
pub use adapter::ShellAdapter;
pub use adaptive::AdaptiveShellAdapter;
#[allow(unused_imports)]
pub use detector::resolve_adapter;
pub use media_sync::MediaSynchronizer;
pub use runner::start_lock_watcher;
