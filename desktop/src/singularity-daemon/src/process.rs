use std::ffi::OsStr;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

/// Returns `true` if an executable file named `bin` resolves cleanly in `path_env`.
pub fn binary_exists_in_path(bin: &str, path_env: Option<&OsStr>) -> bool {
    if bin.trim().is_empty() {
        return false;
    }
    if bin.contains('/') {
        return is_executable_file(Path::new(bin));
    }
    let Some(path_val) = path_env else {
        return false;
    };
    std::env::split_paths(path_val).any(|dir| is_executable_file(&dir.join(bin)))
}

/// Returns `true` if `bin` exists as an executable binary in `$PATH`.
pub fn binary_exists(bin: &str) -> bool {
    binary_exists_in_path(bin, std::env::var_os("PATH").as_deref())
}

fn is_executable_file(path: &Path) -> bool {
    path.metadata()
        .map(|m| m.is_file() && (m.permissions().mode() & 0o111 != 0))
        .unwrap_or(false)
}

/// Checks `/proc` without spawning `pgrep`, handling Linux's 15-char `/proc/<pid>/comm` limit via `argv[0]`.
pub fn find_pids_by_name(exact_name: &str) -> Vec<u32> { find_pids_matching_any(&[exact_name]) }

/// Returns `true` if at least one process matches `exact_name`.
pub fn process_running(exact_name: &str) -> bool { !find_pids_by_name(exact_name).is_empty() }

/// Single-pass `/proc` check returning `true` if any process matches a name in `names`.
pub fn any_process_running(names: &[&str]) -> bool { !find_pids_matching_any(names).is_empty() }

fn find_pids_matching_any(names: &[&str]) -> Vec<u32> {
    scan_proc_pids(|_pid, proc_dir| {
        if let Ok(comm) = fs::read_to_string(proc_dir.join("comm")) {
            if names.contains(&comm.trim_end_matches(&['\n', '\r'][..])) { return true; }
        }
        if let Ok(cmdline) = fs::read(proc_dir.join("cmdline")) {
            let argv0 = cmdline.split(|&b| b == 0).next().unwrap_or_default();
            if let Some(exe) = std::str::from_utf8(argv0).ok().and_then(|s| Path::new(s).file_name()).and_then(|n| n.to_str()) {
                return names.contains(&exe);
            }
        }
        false
    })
}

/// Checks `/proc/<pid>/cmdline` strings against a caller predicate (replacing `pgrep -f`).
pub fn any_cmdline_matches<F>(predicate: F) -> bool
where
    F: Fn(&str) -> bool,
{
    !scan_proc_pids(|pid, proc_dir| {
        if pid == std::process::id() { return false; }
        let Ok(bytes) = fs::read(proc_dir.join("cmdline")) else { return false; };
        !bytes.is_empty() && predicate(&format_cmdline_bytes(&bytes))
    })
    .is_empty()
}

/// Formats NUL-delimited `/proc/<pid>/cmdline` bytes into a single space-separated string.
pub fn format_cmdline_bytes(bytes: &[u8]) -> String {
    bytes
        .split(|&b| b == 0)
        .filter(|s| !s.is_empty())
        .map(|s| String::from_utf8_lossy(s))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Sends a POSIX signal (e.g. `libc::SIGUSR1`) directly to matching processes without spawning `pkill`.
pub fn signal_processes_by_name(exact_name: &str, sig: libc::c_int) -> usize {
    let mut sent = 0usize;
    for pid in find_pids_by_name(exact_name) {
        if unsafe { libc::kill(pid as libc::pid_t, sig) } == 0 {
            sent += 1;
        }
    }
    sent
}

/// Scans `/proc/<pid>/fd` symlinks to count external processes holding `target_path` open (replacing `fuser`).
pub fn count_external_path_holders(target_path: &str, ignored_pids: &[u32]) -> u32 {
    if !Path::new(target_path).exists() {
        return 0;
    }
    let canonical = fs::canonicalize(target_path).ok();
    scan_proc_pids(|pid, proc_dir| {
        if ignored_pids.contains(&pid) {
            return false;
        }
        let Ok(fds) = fs::read_dir(proc_dir.join("fd")) else {
            return false;
        };
        fds.flatten().any(|fd| {
            let Ok(link) = fs::read_link(fd.path()) else {
                return false;
            };
            link == Path::new(target_path) || canonical.as_ref().is_some_and(|c| link == *c)
        })
    })
    .len() as u32
}

fn scan_proc_pids<F>(mut matcher: F) -> Vec<u32>
where
    F: FnMut(u32, &Path) -> bool,
{
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir("/proc") else {
        return out;
    };
    for entry in entries.flatten() {
        let Some(pid) = entry.file_name().to_str().and_then(|s| s.parse::<u32>().ok()) else {
            continue;
        };
        let path = entry.path();
        if matcher(pid, &path) {
            out.push(pid);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn binary_exists_in_path_checks_executable_bit() {
        let dir = tempfile::tempdir().unwrap();
        let non_exec = dir.path().join("plain_file");
        let exec = dir.path().join("run_me");
        fs::File::create(&non_exec).unwrap().write_all(b"hi").unwrap();
        fs::File::create(&exec).unwrap().write_all(b"#!/bin/sh\n").unwrap();
        let mut perms = fs::metadata(&exec).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&exec, perms).unwrap();

        let path_env = dir.path().as_os_str();
        assert!(!binary_exists_in_path("plain_file", Some(path_env)));
        assert!(binary_exists_in_path("run_me", Some(path_env)));
        assert!(!binary_exists_in_path("missing", Some(path_env)));
    }

    #[test]
    fn format_cmdline_bytes_joins_nul_separated_args() {
        assert_eq!(format_cmdline_bytes(b"qs\0-c\0caelestia\0"), "qs -c caelestia");
    }

    #[test]
    fn count_external_path_holders_excludes_ignored_pid_for_open_file() {
        let tmp = tempfile::NamedTempFile::new().unwrap();
        let path = tmp.path().to_str().unwrap();
        let self_pid = std::process::id();
        assert!(count_external_path_holders(path, &[]) >= 1);
        assert_eq!(count_external_path_holders(path, &[self_pid]), 0);
    }
}
