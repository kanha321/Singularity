pub mod cards;
pub mod health;
pub mod router;
pub mod scrcpy_proc;
pub mod server;
pub mod sinks;
pub mod volume;
pub mod worker;

#[allow(unused_imports)]
pub use router::{migrate_sink_inputs, query_active_desktop_stream};
pub use server::{ensure_phone_sink, start_audio_server};
pub use sinks::query_laptop_sinks;
pub use volume::{set_sink_mute, set_sink_volume};
pub use worker::AudioWorker;
