use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectedAdbDevice {
    pub serial: String,
    pub model: Option<String>,
}

/// Parses `adb devices` or `adb devices -l` lines for active (`device` state) targets.
pub fn parse_adb_devices_l(stdout: &str) -> Vec<ConnectedAdbDevice> {
    stdout.lines().filter_map(|line| {
        let mut parts = line.split_whitespace();
        let serial = parts.next()?;
        (parts.next()? == "device").then(|| ConnectedAdbDevice {
            serial: serial.to_string(),
            model: parts.find_map(|p| p.strip_prefix("model:")).map(str::to_string),
        })
    }).collect()
}

pub fn parse_proc_net_route(content: &str) -> Option<String> {
    for line in content.lines().skip(1) {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 3 && parts[1] == "00000000" {
            if let Ok(val) = u32::from_str_radix(parts[2], 16) {
                if val != 0 {
                    let b = val.to_le_bytes();
                    return Some(format!("{}.{}.{}.{}", b[0], b[1], b[2], b[3]));
                }
            }
        }
    }
    None
}

pub fn get_default_gateway() -> Option<String> {
    std::fs::read_to_string("/proc/net/route")
        .ok()
        .and_then(|c| parse_proc_net_route(&c))
}

/// Selects the highest-priority already-connected ADB device matching pairing policy.
pub fn select_best_connected_device<F>(
    configured: &str,
    devices: &[ConnectedAdbDevice],
    preferred: Option<&str>,
    is_paired: F,
) -> Option<String>
where
    F: Fn(&str, Option<&str>) -> bool,
{
    if configured != "auto" {
        return devices.iter().find(|d| d.serial == configured).map(|d| d.serial.clone());
    }
    if let Some(pref) = preferred {
        if let Some(d) = devices.iter().find(|d| d.serial == pref && is_paired(&d.serial, d.model.as_deref())) {
            return Some(d.serial.clone());
        }
    }
    devices.iter()
        .find(|d| !d.serial.contains(':') && is_paired(&d.serial, d.model.as_deref()))
        .or_else(|| devices.iter().find(|d| is_paired(&d.serial, d.model.as_deref())))
        .map(|d| d.serial.clone())
}

pub fn should_attempt_connect(last_failure: Option<std::time::Instant>, cooldown: Duration) -> bool {
    last_failure.is_none_or(|t| t.elapsed() >= cooldown)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_adb_devices_l_extracts_model_and_ignores_offline() {
        let sample = "List of devices attached\n10.235.152.66:5555 device product:marble model:23049PCD8I transport_id:7\n10.196.94.46:5555\tdevice\nABC123 offline\n";
        assert_eq!(parse_adb_devices_l(sample), vec![
            ConnectedAdbDevice { serial: "10.235.152.66:5555".into(), model: Some("23049PCD8I".into()) },
            ConnectedAdbDevice { serial: "10.196.94.46:5555".into(), model: None },
        ]);
    }

    #[test]
    fn parse_proc_net_route_extracts_gateway_ip() {
        let sample = "Iface\tDestination\tGateway\tFlags\nwlo1\t00000000\t2E5EC40A\t0003\n";
        assert_eq!(parse_proc_net_route(sample), Some("10.196.94.46".to_string()));
    }

    #[test]
    fn select_best_connected_device_picks_paired_wifi_even_with_stale_preferred() {
        let devs = vec![ConnectedAdbDevice { serial: "10.235.152.66:5555".into(), model: Some("23049PCD8I".into()) }];
        let chosen = select_best_connected_device("auto", &devs, Some("10.164.42.127:5555"), |_, m| m == Some("23049PCD8I"));
        assert_eq!(chosen.as_deref(), Some("10.235.152.66:5555"));
    }

    #[test]
    fn select_best_connected_device_prefers_usb_over_wifi() {
        let devs = vec![
            ConnectedAdbDevice { serial: "10.235.152.66:5555".into(), model: Some("23049PCD8I".into()) },
            ConnectedAdbDevice { serial: "usb123".into(), model: Some("23049PCD8I".into()) },
        ];
        let chosen = select_best_connected_device("auto", &devs, None, |_, m| m == Some("23049PCD8I"));
        assert_eq!(chosen.as_deref(), Some("usb123"));
    }
}
