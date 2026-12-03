use std::os::fd::{AsRawFd, OwnedFd, RawFd};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use tokio::io::unix::AsyncFd;
use super::pty_fd::{apply_winsize, nonblock_read, nonblock_write, open_pty_pair, set_nonblocking};

/// Active Linux PTY child process backed by an async-nonblocking master descriptor.
pub struct PtyProcess {
    pub child_pid: i32,
    child: Mutex<Child>,
    pub master: Arc<AsyncFd<OwnedFd>>,
}

impl PtyProcess {
    pub fn spawn(shell: &str, cwd: &str, cols: u16, rows: u16, xpix: u16, ypix: u16) -> std::io::Result<Self> {
        let (master_fd, slave_fd) = open_pty_pair(cols, rows, xpix, ypix)?;
        let slave_raw = slave_fd.as_raw_fd();
        let master_raw = master_fd.as_raw_fd();

        let child = match spawn_shell(shell, true, cwd, slave_raw, master_raw) {
            Ok(c) => c,
            Err(_) => spawn_shell("/bin/sh", false, cwd, slave_raw, master_raw)?,
        };
        drop(slave_fd);

        set_nonblocking(master_raw);
        let child_pid = child.id() as i32;
        // Safety: `master_fd` owns the valid PTY master descriptor for the full lifetime of `AsyncFd`.
        let async_fd = unsafe { AsyncFd::register(master_fd) }
            .map_err(|e| std::io::Error::other(e.to_string()))?;
        Ok(Self {
            child_pid,
            child: Mutex::new(child),
            master: Arc::new(async_fd),
        })
    }

    pub async fn read_chunk(&self, buf: &mut [u8]) -> std::io::Result<usize> {
        loop {
            let mut guard = self.master.readable().await?;
            match guard.try_io(|fd| nonblock_read(fd.get_ref().as_raw_fd(), buf)) {
                Ok(res) => return res,
                Err(_would_block) => continue,
            }
        }
    }

    pub async fn write_all(&self, mut data: &[u8]) -> std::io::Result<()> {
        while !data.is_empty() {
            let mut guard = self.master.writable().await?;
            match guard.try_io(|fd| nonblock_write(fd.get_ref().as_raw_fd(), data)) {
                Ok(Ok(n)) if n > 0 => data = &data[n..],
                Ok(Ok(_)) => return Err(std::io::Error::new(std::io::ErrorKind::WriteZero, "zero write")),
                Ok(Err(e)) => return Err(e),
                Err(_would_block) => continue,
            }
        }
        Ok(())
    }

    pub fn resize(&self, cols: u16, rows: u16, xpix: u16, ypix: u16) {
        apply_winsize(self.master.get_ref().as_raw_fd(), cols, rows, xpix, ypix);
    }

    pub fn signal_group(&self, sig: i32) {
        if self.child_pid > 1 {
            unsafe { libc::kill(-self.child_pid, sig) };
        }
    }

    /// Waits briefly on a blocking thread to reap an exited shell without leaving `<defunct>` zombies.
    pub async fn wait_reaped_exit(self: &Arc<Self>) -> i32 {
        let this = Arc::clone(self);
        tokio::task::spawn_blocking(move || {
            if let Ok(mut guard) = this.child.lock() {
                for _ in 0..20 {
                    match guard.try_wait() {
                        Ok(Some(status)) => return status.code().unwrap_or(0),
                        Ok(None) => std::thread::sleep(std::time::Duration::from_millis(15)),
                        Err(_) => return -1,
                    }
                }
            }
            0
        })
        .await
        .unwrap_or(0)
    }
}

fn spawn_shell(shell: &str, login: bool, cwd: &str, slave_raw: RawFd, master_raw: RawFd) -> std::io::Result<Child> {
    let mut cmd = Command::new(shell);
    if login { cmd.arg("-l"); }
    cmd.current_dir(cwd)
        .env("TERM", "xterm-kitty")
        .env("COLORTERM", "truecolor")
        .env("TERM_PROGRAM", "Singularity")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());

    // Safety: Only async-signal-safe syscalls execute inside pre_exec before execvp.
    unsafe {
        cmd.pre_exec(move || {
            if libc::setsid() < 0 { return Err(std::io::Error::last_os_error()); }
            if libc::ioctl(slave_raw, libc::TIOCSCTTY as _, 0) < 0 {
                return Err(std::io::Error::last_os_error());
            }
            if libc::dup2(slave_raw, 0) < 0 || libc::dup2(slave_raw, 1) < 0 || libc::dup2(slave_raw, 2) < 0 {
                return Err(std::io::Error::last_os_error());
            }
            if slave_raw > 2 { libc::close(slave_raw); }
            if master_raw > 2 { libc::close(master_raw); }
            Ok(())
        });
    }
    cmd.spawn()
}
