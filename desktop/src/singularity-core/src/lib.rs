pub mod bridge;
pub mod error;
pub mod event;
pub mod feature;
pub mod features;
pub mod host;

pub use self::bridge::{AppBridge, AppTransport, Bridge, DeviceBridge, DeviceInfo, RootBridge, ShellBridge};
pub use self::error::{CoreError, Result};
pub use self::event::DeviceEvent;
pub use self::feature::{
    CommandResponse, Feature, FeatureCommand, FeatureContext, FeatureRegistry, FeatureRequirements,
    FeatureState, FeatureStatus, RequirementLevel,
};
pub use self::features::{
    builtin_registry, AudioFeature, BiometricFeature, BrowserFeature, CallingFeature,
    CameraFeature, ClipboardFeature, FindFeature, MediaFeature, MonitorFeature,
    NotificationFeature, SessionPowerFeature, StorageFeature, TerminalFeature,
};
pub use self::host::HostBridge;
