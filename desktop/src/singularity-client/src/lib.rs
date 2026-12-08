pub mod camera;
pub mod client;
pub mod device;
pub mod error;
pub mod find;
pub mod framed;
pub mod input;
pub mod notification;

pub use self::client::{AuthOutcome, SingularityClient};
pub use self::error::{ClientError, Result};
pub use singularity_protocol::{AuthProgressEvent, DeviceEntry, FeatureState, FeatureStatus, IpcRequest, IpcResponse, RemoteInputStatus};
