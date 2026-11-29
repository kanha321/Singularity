use std::ffi::CStr;
use std::io::Write;
use std::os::raw::{c_char, c_int};
use singularity_client::SingularityClient;

mod args;
mod input;
pub use args::parse_timeout;
pub use input::KeyboardWatcher;

pub const PAM_SUCCESS: c_int = 0;
pub const PAM_AUTH_ERR: c_int = 7;
pub const PAM_IGNORE: c_int = 25;

#[repr(C)]
pub struct PamHandle {
    _opaque: [u8; 0],
}

pub const PAM_SERVICE: c_int = 1;

extern "C" {
    fn pam_get_user(pamh: *const PamHandle, user: *mut *const c_char, prompt: *const c_char) -> c_int;
    fn pam_get_item(pamh: *const PamHandle, item_type: c_int, item: *mut *const std::ffi::c_void) -> c_int;
}

/// Authenticates the user using Singularity proximity biometrics or keyboard fallback.
///
/// # Safety
///
/// Must be called with a valid `PamHandle` pointer provided by the Linux PAM library.
#[no_mangle]
pub unsafe extern "C" fn pam_sm_authenticate(
    pamh: *mut PamHandle,
    _flags: c_int,
    argc: c_int,
    argv: *const *const c_char,
) -> c_int {
    let mut user_ptr: *const c_char = std::ptr::null();
    let res = pam_get_user(pamh, &mut user_ptr, std::ptr::null());
    if res != PAM_SUCCESS || user_ptr.is_null() {
        return PAM_IGNORE;
    }

    let mut service_ptr: *const std::ffi::c_void = std::ptr::null();
    let s_res = pam_get_item(pamh, PAM_SERVICE, &mut service_ptr);
    let service = if s_res == PAM_SUCCESS && !service_ptr.is_null() {
        CStr::from_ptr(service_ptr as *const c_char).to_string_lossy().to_string()
    } else {
        "sudo".to_string()
    };

    if is_login_service(&service) {
        return PAM_IGNORE;
    }

    let username = CStr::from_ptr(user_ptr).to_string_lossy().to_string();
    let timeout = parse_timeout(argc, argv, 15).max(10);

    let rt = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(_) => return PAM_IGNORE,
    };

    rt.block_on(async move {
        authenticate_user(&username, &service, timeout).await
    })
}

async fn authenticate_user(username: &str, service: &str, timeout_secs: u32) -> c_int {
    let client = SingularityClient::new();
    let reason = format!("{}: {}", service, username);
    let watcher = KeyboardWatcher::new();
    let mut dev = "phone".to_string();

    eprint!("\r📱 Touch fingerprint on phone (or press Enter for password)... ");
    let _ = std::io::stderr().flush();

    tokio::select! {
        auth_res = client.authenticate_biometric_outcome(&reason, timeout_secs, |event| {
            match event {
                singularity_client::AuthProgressEvent::Ready { device_name } => {
                    if let Some(d) = device_name { dev = d; }
                    eprint!("\r\x1b[2K📱 Touch fingerprint on {} (or press Enter for password)... ", dev);
                    let _ = std::io::stderr().flush();
                }
                singularity_client::AuthProgressEvent::FingerMismatch { attempt } => {
                    eprint!("\r\x1b[2K📱 Touch fingerprint on {}... \x1b[33m❌ Try again (Attempt {}/5)\x1b[0m", dev, attempt);
                    let _ = std::io::stderr().flush();
                }
                singularity_client::AuthProgressEvent::SensorLockout { duration_secs, .. } => {
                    eprintln!("\r\x1b[2K📱 Sensor locked out for {}s. Switching to password...", duration_secs);
                }
                singularity_client::AuthProgressEvent::Cancelled => {
                    eprintln!("\r\x1b[2K📱 Biometric authentication canceled on phone.");
                }
            }
        }) => {
            match auth_res {
                Ok(out) if out.success => {
                    eprintln!("\r\x1b[2K📱 Touch fingerprint on {}... \x1b[32m✔ Approved!\x1b[0m", dev);
                    PAM_SUCCESS
                }
                Ok(out) => {
                    eprintln!("\r\x1b[2K{}", format_auth_failure(out.reason.as_deref()));
                    PAM_IGNORE
                }
                Err(e) => {
                    eprintln!("\r\x1b[2K{}", format_auth_failure(Some(&e.to_string())));
                    PAM_IGNORE
                }
            }
        }
        _ = watcher.wait_for_key() => {
            eprintln!("\r\x1b[2K📱 Switched to password prompt.");
            let _ = client.cancel_biometric().await;
            PAM_IGNORE
        }
    }
}

fn format_auth_failure(reason: Option<&str>) -> String {
    match reason.map(str::trim).filter(|r| !r.is_empty()) {
        Some(r) if !matches!(r.to_ascii_lowercase().as_str(), "timeout" | "timed out" | "cancelled" | "canceled" | "user canceled") => {
            format!("📱 Biometric verification failed: {r}")
        }
        _ => "📱 Biometric authentication canceled or timed out.".into(),
    }
}

fn is_login_service(service: &str) -> bool {
    let s = service.to_lowercase();
    s.contains("greetd") || s.contains("login")
}

/// Sets PAM credentials (no-op for Singularity biometric module).
///
/// # Safety
/// Must only be invoked by the Linux PAM runtime with valid PAM handle pointers.
#[no_mangle]
pub unsafe extern "C" fn pam_sm_setcred(
    _pamh: *mut PamHandle, _flags: c_int, _argc: c_int, _argv: *const *const c_char,
) -> c_int {
    PAM_SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pam_constants_are_standard() {
        assert_eq!(PAM_SUCCESS, 0);
        assert_eq!(PAM_AUTH_ERR, 7);
        assert_eq!(PAM_IGNORE, 25);
    }

    #[test]
    fn test_login_service_detection() {
        assert!(is_login_service("greetd"));
        assert!(is_login_service("system-local-login"));
        assert!(!is_login_service("sudo"));
        assert!(!is_login_service("hyprlock"));
    }

    #[test]
    fn format_auth_failure_preserves_diagnostic_reason() {
        let msg = format_auth_failure(Some("Device key mismatch (run 'singularity pair' to resync)"));
        assert!(msg.contains("Device key mismatch"));
        assert!(!msg.contains("canceled or timed out"));
    }

    #[test]
    fn format_auth_failure_handles_timeout_and_cancel() {
        assert_eq!(format_auth_failure(None), "📱 Biometric authentication canceled or timed out.");
        assert_eq!(format_auth_failure(Some("timeout")), "📱 Biometric authentication canceled or timed out.");
        assert_eq!(format_auth_failure(Some("User canceled")), "📱 Biometric authentication canceled or timed out.");
    }
}
