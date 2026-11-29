use singularity_protocol::DiscoveredCamera;

fn extract_val_tokens<'a>(s: &'a str, tag: &str) -> Vec<&'a str> {
    let Some(i) = s.find(tag) else { return Vec::new(); };
    let Some(nl) = s[i..].find('\n') else { return Vec::new(); };
    let val_sub = &s[i + nl + 1..];
    let Some(b) = val_sub.find('[') else { return Vec::new(); };
    let Some(e) = val_sub[b + 1..].find(']') else { return Vec::new(); };
    val_sub[b + 1..b + 1 + e].split_whitespace().collect()
}

/// Parses `dumpsys media.camera` output into typed camera descriptors.
pub fn parse_dumpsys_cameras(output: &str) -> Vec<DiscoveredCamera> {
    let mut list = Vec::new();
    for sec in output.split("== Camera HAL device ").skip(1) {
        let Some((id_str, rest)) = sec.split_once(' ') else { continue; };
        let id_clean: String = id_str.rsplit('/').next().unwrap_or(id_str).chars().filter(|c| c.is_ascii_digit()).collect();
        let Ok(id) = id_clean.parse::<u32>() else { continue; };
        if list.iter().any(|c: &DiscoveredCamera| c.id == id) { continue; }

        let facing = if rest.contains("Facing: Front") { "front" } else { "back" }.to_string();
        let is_logical = rest.contains("LOGICAL_MULTI_CAMERA");
        let focal = extract_val_tokens(rest, "android.lens.info.availableFocalLengths")
            .first().and_then(|x| x.parse().ok()).unwrap_or(0.0);
        let phys_tokens = extract_val_tokens(rest, "android.sensor.info.physicalSize");
        let phys_w = phys_tokens.first().and_then(|x| x.parse().ok()).unwrap_or(0.0f32);
        let pix_tokens = extract_val_tokens(rest, "android.sensor.info.pixelArraySize");
        let (pix_w, pix_h) = if pix_tokens.len() >= 2 {
            (pix_tokens[0].parse().unwrap_or(0), pix_tokens[1].parse().unwrap_or(0))
        } else { (0, 0) };
        let act_tokens = extract_val_tokens(rest, "android.sensor.info.activeArraySize");
        let (act_l, act_w) = if act_tokens.len() >= 4 {
            (act_tokens[0].parse().unwrap_or(0), act_tokens[2].parse().unwrap_or(0))
        } else { (0, 0) };

        let res = if pix_w > 0 && pix_h > 0 { (pix_w, pix_h) } else { (1920, 1080) };
        let mut fov = 0.0f32;
        if phys_w > 0.0 && act_w > act_l && pix_w > 0 && focal > 0.0 {
            let frac_x = (act_w - act_l) as f32 / pix_w as f32;
            fov = 2.0 * ((phys_w * frac_x) / (2.0 * focal)).atan().to_degrees();
        }
        list.push(DiscoveredCamera { id, facing, resolution: res, focal_length: focal, fov_degrees: fov, is_logical });
    }
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_dumpsys_cameras_extracts_sensor_metadata() {
        let sample = "\
== Camera HAL device device@3.5/legacy/0 (v3.5)
  Facing: Back
  android.lens.info.availableFocalLengths:
    [4.71]
  android.sensor.info.physicalSize:
    [7.2 5.4]
  android.sensor.info.pixelArraySize:
    [4000 3000]
  android.sensor.info.activeArraySize:
    [0 0 4000 3000]
== Camera HAL device device@3.5/legacy/1 (v3.5)
  Facing: Front
";
        let cams = parse_dumpsys_cameras(sample);
        assert_eq!(cams.len(), 2);
        assert_eq!(cams[0].id, 0);
        assert_eq!(cams[0].facing, "back");
        assert_eq!(cams[0].resolution, (4000, 3000));
        assert!(cams[0].fov_degrees > 70.0);
        assert_eq!(cams[1].id, 1);
        assert_eq!(cams[1].facing, "front");
    }
}
