use std::path::PathBuf;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthorizedDevice {
    pub device_id: String,
    pub device_name: String,
    pub model: Option<String>,
    pub public_key: String,
    pub last_counter: u64,
    pub created_at: u64,
    pub revoked: bool,
}

fn auth_file_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("singularity").join("authorized_devices.json"))
}

fn paired_file_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("singularity").join("paired_devices.json"))
}

fn preferred_file_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("singularity").join("preferred_device"))
}

fn read_authorized_list(path: &std::path::Path) -> Vec<AuthorizedDevice> {
    std::fs::read_to_string(path).ok().and_then(|c| serde_json::from_str(&c).ok()).unwrap_or_default()
}

fn write_authorized_list(path: &std::path::Path, list: &[AuthorizedDevice]) -> bool {
    if let Some(parent) = path.parent() { let _ = std::fs::create_dir_all(parent); }
    std::fs::write(path, serde_json::to_string_pretty(list).unwrap_or_default()).is_ok()
}

pub fn get_authorized_devices() -> Vec<AuthorizedDevice> {
    auth_file_path().map(|p| read_authorized_list(&p)).unwrap_or_default()
}

pub fn get_authorized_device(ident: &str) -> Option<AuthorizedDevice> {
    get_authorized_devices().into_iter().find(|d| !d.revoked && (d.device_id == ident || d.model.as_deref() == Some(ident)))
}

pub fn save_authorized_device_to(path: &std::path::Path, dev: AuthorizedDevice) -> bool {
    let mut list = read_authorized_list(path);
    list.retain(|d| d.device_id != dev.device_id && d.model.as_deref() != Some(dev.device_id.as_str()));
    list.push(dev);
    write_authorized_list(path, &list)
}

pub fn save_authorized_device(dev: AuthorizedDevice) -> bool {
    auth_file_path().is_some_and(|p| save_authorized_device_to(&p, dev))
}

pub fn update_counter_in(path: &std::path::Path, device_id: &str, counter: u64) -> bool {
    let mut list = read_authorized_list(path);
    if let Some(dev) = list.iter_mut().find(|d| !d.revoked && (d.device_id == device_id || d.model.as_deref() == Some(device_id))) {
        dev.last_counter = counter;
        return write_authorized_list(path, &list);
    }
    false
}

pub fn update_counter(device_id: &str, counter: u64) -> bool {
    auth_file_path().is_some_and(|p| update_counter_in(&p, device_id, counter))
}

pub fn remove_authorized_device_from(path: &std::path::Path, ident: &str) -> bool {
    let mut list = read_authorized_list(path);
    let before = list.len();
    list.retain(|d| d.device_id != ident && d.model.as_deref() != Some(ident));
    list.len() != before && write_authorized_list(path, &list)
}

pub fn remove_authorized_device(ident: &str) -> bool {
    auth_file_path().is_some_and(|p| remove_authorized_device_from(&p, ident))
}

pub fn get_paired_device_name(serial: &str) -> Option<String> {
    get_authorized_device(serial).map(|d| d.device_name)
}

fn models_match(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
        || a.trim().replace('_', " ").eq_ignore_ascii_case(&b.trim().replace('_', " "))
}

pub fn is_device_paired_in(authorized: &[AuthorizedDevice], legacy: &[String], serial: &str, model: Option<&str>) -> bool {
    if !authorized.is_empty() {
        return authorized.iter().any(|d| !d.revoked && (d.device_id == serial
            || model.is_some_and(|m| models_match(m, &d.device_id) || d.model.as_deref().is_some_and(|dm| models_match(m, dm)))));
    }
    legacy.is_empty() || legacy.iter().any(|p| p == serial || model.is_some_and(|m| models_match(m, p)))
}

pub fn is_device_paired(serial: &str, model: Option<&str>) -> bool {
    let legacy = paired_file_path().and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|c| serde_json::from_str::<Vec<String>>(&c).ok()).unwrap_or_default();
    is_device_paired_in(&get_authorized_devices(), &legacy, serial, model)
}

pub fn get_preferred_device() -> Option<String> {
    preferred_file_path().and_then(|p| std::fs::read_to_string(p).ok())
        .map(|c| c.trim().to_string()).filter(|s| !s.is_empty() && s != "auto")
}

pub fn set_preferred_device(serial: &str) {
    if let Some(path) = preferred_file_path() {
        if let Some(parent) = path.parent() { let _ = std::fs::create_dir_all(parent); }
        let _ = std::fs::write(path, serial.trim());
    }
}

pub fn add_paired_device(ident: &str) -> bool {
    let mut paired: Vec<String> = paired_file_path().and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|c| serde_json::from_str(&c).ok()).unwrap_or_default();
    if !paired.contains(&ident.to_string()) {
        paired.push(ident.to_string());
        if let Some(path) = paired_file_path() {
            if let Some(parent) = path.parent() { let _ = std::fs::create_dir_all(parent); }
            let _ = std::fs::write(path, serde_json::to_string_pretty(&paired).unwrap_or_default());
        }
        return true;
    }
    false
}

pub fn remove_paired_device(ident: &str) -> bool {
    let mut paired: Vec<String> = paired_file_path().and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|c| serde_json::from_str(&c).ok()).unwrap_or_default();
    let initial_len = paired.len();
    paired.retain(|p| p != ident);
    if paired.len() != initial_len {
        if let Some(path) = paired_file_path() {
            let _ = std::fs::write(path, serde_json::to_string_pretty(&paired).unwrap_or_default());
        }
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_auth_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("singularity_pairing_{name}_{}.json", std::process::id()))
    }

    fn sample_dev(id: &str, model: Option<&str>, pk: &str, counter: u64) -> AuthorizedDevice {
        AuthorizedDevice {
            device_id: id.into(),
            device_name: "POCO F5".into(),
            model: model.map(str::to_string),
            public_key: pk.into(),
            last_counter: counter,
            created_at: 100,
            revoked: false,
        }
    }

    #[test]
    fn empty_paired_allows_any_device() {
        let authorized = get_authorized_devices();
        let legacy = paired_file_path().and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|c| serde_json::from_str::<Vec<String>>(&c).ok()).unwrap_or_default();
        if authorized.is_empty() && legacy.is_empty() {
            assert!(is_device_paired("dummy_serial", Some("dummy_model")));
        }
    }

    #[test]
    fn save_authorized_device_to_overwrites_key_and_resets_counter() {
        let path = temp_auth_path("overwrite");
        let _ = std::fs::remove_file(&path);
        assert!(save_authorized_device_to(&path, sample_dev("23049PCD8I", Some("23049PCD8I"), "OLD_KEY", 29)));
        assert!(save_authorized_device_to(&path, sample_dev("23049PCD8I", Some("23049PCD8I"), "NEW_KEY", 0)));
        let list = read_authorized_list(&path);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].public_key, "NEW_KEY");
        assert_eq!(list[0].last_counter, 0);
        assert!(update_counter_in(&path, "23049PCD8I", 7));
        assert_eq!(read_authorized_list(&path)[0].last_counter, 7);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn remove_authorized_device_from_clears_matching_id_and_model() {
        let path = temp_auth_path("remove");
        let _ = std::fs::remove_file(&path);
        assert!(save_authorized_device_to(&path, sample_dev("serial-1", Some("23049PCD8I"), "KEY_A", 3)));
        assert!(save_authorized_device_to(&path, sample_dev("other-id", Some("Pixel"), "KEY_B", 1)));
        assert!(remove_authorized_device_from(&path, "23049PCD8I"));
        let remaining = read_authorized_list(&path);
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].device_id, "other-id");
        assert!(!remove_authorized_device_from(&path, "nonexistent"));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn is_device_paired_in_matches_wifi_ip_by_model_and_normalizes_underscores() {
        let auth = vec![sample_dev("23049PCD8I", Some("Pixel 7"), "PK", 0)];
        assert!(is_device_paired_in(&auth, &[], "10.235.152.66:5555", Some("23049PCD8I")));
        assert!(is_device_paired_in(&auth, &[], "10.235.152.66:5555", Some("Pixel_7")));
        assert!(!is_device_paired_in(&auth, &[], "10.235.152.66:5555", None));
        assert!(!is_device_paired_in(&auth, &[], "10.235.152.66:5555", Some("OtherModel")));
    }
}
