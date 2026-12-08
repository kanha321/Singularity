pub mod app;
pub mod audio;
pub mod camera;
pub mod constants;
pub mod device;
pub mod error;
pub mod event;
pub mod ipc;
pub mod lifecycle;
pub mod media;
pub mod monitor;
pub mod notification;
pub mod scrcpy;
pub mod status;
pub mod terminal;

pub use self::app::{
    AppAuthOutcome, AppAuthRequest, DevicePairingInfo, FeatureAppEvent, InboundAppSync,
    OutboundAppSync,
};
pub use self::audio::{ActiveAudioRouteInfo, AudioRouteCommand, AudioSinkInfo};
pub use self::camera::{CameraConfig, CameraLens, CameraResolution, CameraStatus, DiscoveredCamera};
pub use self::device::{DeviceEntry, DeviceInfo};
pub use self::error::{ProtocolError, Result};
pub use self::event::DeviceEvent;
pub use self::ipc::{AuthProgressEvent, IpcEvent, IpcRequest, IpcResponse, RemoteInputStatus};
pub use self::lifecycle::{DisconnectReason, DisconnectTier, PauseReason, SessionPhase};
pub use self::media::{MediaAction, MediaState};
pub use self::monitor::{
    CoreCpuSample, ProcessDetail, ProcessSample, ProcessSignal, ProcessSignalRequest,
    SystemMonitorSnapshot,
};
pub use self::notification::{
    DesktopNotification, NotificationActionInvoke, NotificationButton, NotificationDismiss,
    PhoneNotification,
};
pub use self::scrcpy::{
    decode_device_msg, encode_set_clipboard, encode_uhid_create, encode_uhid_destroy,
    encode_uhid_input, evdev_to_hid_usage, HidKey, ScrcpyDeviceMsg, HID_ID_KEYBOARD, HID_ID_MOUSE,
    KEYBOARD_REPORT_DESC, MOUSE_REPORT_DESC, TYPE_ACK_CLIPBOARD, TYPE_CLIPBOARD_EVENT,
    TYPE_SET_CLIPBOARD, TYPE_UHID_CREATE, TYPE_UHID_DESTROY, TYPE_UHID_INPUT, TYPE_UHID_OUTPUT,
};
pub use self::status::{
    CommandResponse, FeatureCommand, FeatureRequirements, FeatureState, FeatureStatus,
    RequirementLevel,
};
pub use self::terminal::{
    CreateTerminalRequest, TerminalFrame, TerminalSessionSummary, TERM_HEADER_LEN, TERM_OP_DATA,
    TERM_OP_EXIT, TERM_OP_RESIZE, TERM_OP_SIGNAL,
};
