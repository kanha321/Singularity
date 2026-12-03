use base64::Engine as _;
use std::path::Path;

const KITTY_START: &[u8] = b"\x1b_G";
const KITTY_ST: &[u8] = b"\x1b\\";
const MAX_KITTY_FILE_BYTES: u64 = 12 * 1024 * 1024;
const MAX_PENDING_PATH_APC: usize = 8192;

/// Rewrites Kitty graphics APC local-file sequences (`t=f` / `t=t`) into inline `t=d` chunks
/// so terminal image tools running on Linux display seamlessly over the network on Android.
#[derive(Default)]
pub struct KittyFileProxy {
    pending: Vec<u8>,
}

impl KittyFileProxy {
    pub fn process(&mut self, input: &[u8]) -> Vec<u8> {
        if self.pending.is_empty() && !contains_subslice(input, b"\x1b") {
            return input.to_vec();
        }
        self.pending.extend_from_slice(input);
        let mut out = Vec::with_capacity(self.pending.len());
        let mut cursor = 0;

        while cursor < self.pending.len() {
            let slice = &self.pending[cursor..];
            let Some(rel_start) = find_subslice(slice, KITTY_START) else {
                // Keep trailing `\x1b` or `\x1b_` in case `\x1b_G` splits across reads.
                let tail_keep = if slice.ends_with(b"\x1b_") { 2 } else if slice.ends_with(b"\x1b") { 1 } else { 0 };
                let flush_end = slice.len() - tail_keep;
                out.extend_from_slice(&slice[..flush_end]);
                cursor += flush_end;
                break;
            };
            out.extend_from_slice(&slice[..rel_start]);
            cursor += rel_start;

            let apc = &self.pending[cursor..];
            let Some(semi) = apc.iter().position(|&b| b == b';') else {
                if apc.len() > MAX_PENDING_PATH_APC {
                    out.extend_from_slice(apc);
                    cursor = self.pending.len();
                }
                break;
            };
            let header = String::from_utf8_lossy(&apc[KITTY_START.len()..semi]);
            let is_file_medium = header_has_file_medium(&header);
            if !is_file_medium {
                // Inline `t=d` or control query/delete: pass straight through without buffering payload.
                out.extend_from_slice(&apc[..semi + 1]);
                cursor += semi + 1;
                continue;
            }
            let Some(st_rel) = find_subslice(&apc[semi + 1..], KITTY_ST) else {
                if apc.len() > MAX_PENDING_PATH_APC {
                    out.extend_from_slice(apc);
                    cursor = self.pending.len();
                }
                break;
            };
            let payload = &apc[semi + 1..semi + 1 + st_rel];
            let rewritten = rewrite_file_apc(&header, payload);
            match rewritten {
                Some(chunks) => out.extend_from_slice(&chunks),
                None => out.extend_from_slice(&apc[..semi + 1 + st_rel + KITTY_ST.len()]),
            }
            cursor += semi + 1 + st_rel + KITTY_ST.len();
        }
        self.pending.drain(..cursor);
        out
    }
}

fn header_has_file_medium(header: &str) -> bool {
    header.split(',').any(|kv| kv.trim() == "t=f" || kv.trim() == "t=t")
}

fn rewrite_file_apc(header: &str, b64_path: &[u8]) -> Option<Vec<u8>> {
    let cleaned: Vec<u8> = b64_path.iter().copied().filter(|b| !b.is_ascii_whitespace()).collect();
    let decoded = base64::engine::general_purpose::STANDARD.decode(&cleaned).ok()?;
    let path_str = std::str::from_utf8(&decoded).ok()?.trim_end_matches('\0');
    let meta = std::fs::metadata(path_str).ok()?;
    if !meta.is_file() || meta.len() > MAX_KITTY_FILE_BYTES {
        return None;
    }
    let bytes = std::fs::read(path_str).ok()?;
    let is_temp = header.split(',').any(|kv| kv.trim() == "t=t");
    if is_temp && Path::new(path_str).starts_with("/tmp") {
        let _ = std::fs::remove_file(path_str);
    }

    let b64_data = base64::engine::general_purpose::STANDARD.encode(bytes);
    let mut base_params: Vec<String> = header
        .split(',')
        .filter(|kv| {
            let k = kv.trim();
            k != "t=f" && k != "t=t" && k != "m=0" && k != "m=1"
        })
        .map(|s| s.to_string())
        .collect();
    base_params.push("t=d".to_string());
    let first_prefix = base_params.join(",");

    let chunk_size = 4096;
    let total_chunks = b64_data.len().div_ceil(chunk_size).max(1);
    let mut out = Vec::with_capacity(b64_data.len() + total_chunks * 48);
    for idx in 0..total_chunks {
        let start = idx * chunk_size;
        let end = (start + chunk_size).min(b64_data.len());
        let more = if idx + 1 < total_chunks { 1 } else { 0 };
        if idx == 0 {
            out.extend_from_slice(format!("\x1b_G{first_prefix},m={more};").as_bytes());
        } else {
            out.extend_from_slice(format!("\x1b_Gm={more};").as_bytes());
        }
        out.extend_from_slice(&b64_data.as_bytes()[start..end]);
        out.extend_from_slice(KITTY_ST);
    }
    Some(out)
}

fn contains_subslice(haystack: &[u8], needle: &[u8]) -> bool {
    find_subslice(haystack, needle).is_some()
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rewrites_local_file_apc_into_inline_chunks_across_split_reads() {
        let tmp = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(tmp.path(), b"PNGDATA123").unwrap();
        let b64_path = base64::engine::general_purpose::STANDARD.encode(tmp.path().to_str().unwrap().as_bytes());
        let seq = format!("hello \x1b_Ga=T,f=100,t=f;{b64_path}\x1b\\ world");

        let mut proxy = KittyFileProxy::default();
        let split = 12;
        let mut combined = proxy.process(&seq.as_bytes()[..split]);
        combined.extend_from_slice(&proxy.process(&seq.as_bytes()[split..]));
        let text = String::from_utf8(combined).unwrap();

        assert!(text.starts_with("hello \x1b_Ga=T,f=100,t=d,m=0;"));
        assert!(text.ends_with(" world"));
        let expected_b64 = base64::engine::general_purpose::STANDARD.encode(b"PNGDATA123");
        assert!(text.contains(&expected_b64));
    }
}
