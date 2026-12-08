# Feature Scope & Portability Catalog — Singularity

This document catalogues the **architectural scope and portability boundaries** for every feature in the **Singularity** ecosystem. It specifies the exact layer at which each capability operates—distinguishing between shell-specific configs, compositor-specific hooks, Wayland-generic protocols, systemd standards, Linux kernel/PAM universals, and phone-side privilege requirements.

---

## 1. Scope Hierarchy Overview

The Singularity architecture is designed as a layered onion model: core services operate at the highest level of Linux OS universality, while shell-specific interfaces are decoupled into swappable adapters.

```text
┌────────────────────────────────────────────────────────────────────────┐
│ LEVEL 1: Shell / Config-Specific      (Caelestia only / DMS only)      │
├────────────────────────────────────────────────────────────────────────┤
│ LEVEL 2: Compositor-Specific          (Hyprland only)                  │
├────────────────────────────────────────────────────────────────────────┤
│ LEVEL 3: Display-Server-Specific      (All Wayland compositors)        │
├────────────────────────────────────────────────────────────────────────┤
│ LEVEL 4: Session / Init-Specific      (All systemd / elogind distros)  │
├────────────────────────────────────────────────────────────────────────┤
│ LEVEL 5: Network-Stack-Specific       (All NetworkManager systems)     │
├────────────────────────────────────────────────────────────────────────┤
│ LEVEL 6: Distro / Package-Specific    (Arch Linux package setup)       │
├────────────────────────────────────────────────────────────────────────┤
│ LEVEL 7: Universal Linux Kernel / PAM (All Linux distributions)        │
├────────────────────────────────────────────────────────────────────────┤
│ LEVEL 8: Completely OS-Agnostic       (Pure Rust / POSIX / HTTP)       │
└────────────────────────────────────────────────────────────────────────┘
```

---

## 2. Master Feature Scope Matrix

| Feature | Feature Scope | Desktop Layer & Subsystem | Phone Requirement | Root Needed? |
| :--- | :--- | :--- | :--- | :---: |
| **Biometric `sudo` Authorization** | 🐧 **Universal Linux** | Linux PAM (`pam_singularity.so`) + UNIX socket | Android App (`AppBridgeService`) | ❌ No |
| **Biometric GUI Greeter / Lock Unlock** | 🐧 **Universal Linux** | Linux PAM + Kernel `evdev` (`/dev/input/*`) | Android App (`AppBridgeService`) | ❌ No |
| **Hardware Keyboard Cancellation** | 🐧 **Universal Linux** | Linux Kernel `evdev` + POSIX `/dev/tty` | None (Local hardware keyboard) | ❌ No |
| **Caelestia Lock & Idle Inhibit** | 🐚 **Caelestia Only** | `caelestia shell {lock,idleInhibitor}` | Android Homescreen Lock FAB & Keep-Awake | ❌ No |
| **DMS Lock & Unlock** | 🐚 **DMS Only** | `dms ipc call lock {isLocked,lock,unlock}` | Android Homescreen Lock FAB | ❌ No |
| **Hyprlock Surface Lock Probe** | 🪟 **Hyprland Only** | `hyprctl layers` surface probe | Android Homescreen Lock FAB | ❌ No |
| **Hyprland Zero-Latency Event Stream** | 🪟 **Hyprland Only** | Socket2 (`/run/user/<UID>/hypr/*/.socket2.sock`) | None (Local event streamer) | ❌ No |
| **Pre-Auth Display Wake** | 🖥️ **Wayland / X11** | `WaylandBackend` (`wtype`) / `X11Backend` (`x11rb` DPMS) | None (Triggered before auth) | ❌ No |
| **Bidirectional Clipboard Sync** | 🖥️ **Wayland / X11** | `DisplayBackend` (`wl-clipboard-rs` / `x11rb` XFixes) | Android `scrcpy-server` highway | ❌ No |
| **Remote Keyboard & Mouse (`Super+Alt+Esc`)** | 🖥️ **Wayland (`wlr`) / X11** | `DisplayBackend` (`wlr-layer-shell`+`relative-pointer` / `x11rb` Grab) + optional `evdev` hotkey | Android `scrcpy-server` `/dev/uhid` (UID 2000) | ❌ No |
| **Power Management (`reboot`, etc.)** | ⚙️ **All logind Distros**| `zbus` D-Bus `org.freedesktop.login1.Manager` `{Reboot,PowerOff,Suspend,Hibernate}`| Android Power Grid & FAB | ❌ No |
| **Session Tracking (`isLoggedIn`)** | ⚙️ **All logind Distros**| `zbus` `org.freedesktop.login1.Manager.ListSessions` | Android UI session state | ❌ No |
| **Generic Lock/Unlock Fallback** | ⚙️ **All logind Distros**| `login1` `LockSession` / D-Bus `org.freedesktop.ScreenSaver` | Android Homescreen Lock FAB | ❌ No |
| **Persistent Daemon Background Run** | ⚙️ **All systemd Distros**| `systemd --user` unit (`default.target`) | None (Host service manager) | ❌ No |
| **Wi-Fi Auto-Reconnection** | 📶 **NetworkManager** | NM Dispatcher (`/etc/NetworkManager/dispatcher.d`) | Wireless ADB enabled (`:5555`) | ❌ No |
| **Universal System Setup (`install.sh`)**| 📦 **Arch / Debian / Fedora** | Modular scripts in `scripts/{arch,debian,fedora,common}` | Android APK deploy optional | ❌ No |
| **Transparent Storage Mount (`/mnt/*`)** | 🐧 **Universal Linux** | Userspace FUSE (`sshfs` over ADB TCP tunnel) | Root OpenSSH / SFTP daemon | ⚡ **Yes** |
| **Live System & Process Monitor** | 🐧 **Universal Linux** | Linux `procfs` (`/proc/*`) + POSIX signals over HTTP `:8920` | Android `SystemMonitorScreen` (`1Hz` NDJSON) | ❌ No |
| **HTTP File Server & Streaming** | 💻 **OS-Agnostic** | Pure Rust Tokio HTTP engine (Port 8920) | Android File Browser Tab | ❌ No |
| **Archive Virtual Inspection / Unpack**| 💻 **OS-Agnostic** | Posix process pipe (`7z l -slt`, `7z e`, `7z x`)| Android Archive Viewer | ❌ No |
| **Browser Tab Transfer (`open-url`)** | 💻 **OS-Agnostic** | HTTP endpoint `/api/browser/open` + Web Extension | Standard Android `am start VIEW` | ❌ No |
| **Desktop Telephony (Call Controls)** | 💻 **OS-Agnostic** | Pure Rust IPC commands | Android `telecom` CLI via ADB | ❌ No |
| **Remote PC Terminal (`PC Terminal`)** | 🐧 **Universal Linux** | POSIX PTY (`openpty` / `TIOCSWINSZ`) + `KittyFileProxy` duplex upgrade on `:8920` | Android `:terminal-emulator` + Kitty APC graphics + Neovide spring overlay | ❌ No |

---

## 3. Detailed Scope Breakdown by Level

### Level 1: Shell / Config-Specific Scope
These features hook directly into specific desktop shell IPC mechanisms. They are decoupled via the `ShellAdapter` trait (`desktop/src/singularity-daemon/src/lock_watcher/adapter.rs`) and `builtin_shell_adapters` registry.

* **Caelestia Shell Adapter (`caelestia.rs`):**
  * **Target:** Systems running the Caelestia QuickShell desktop (`qs -c caelestia`).
  * **IPC Mechanism:** Invokes `caelestia shell lock isLocked|lock|unlock` and `caelestia shell idleInhibitor enable|disable`.
  * **Behavior:** Directly triggers or clears the Caelestia QML lockscreen overlay and manages keep-awake inhibition.
* **DankMaterialShell Adapter (`dms.rs`):**
  * **Target:** Systems running DankMaterialShell (DMS).
  * **IPC Mechanism:** Invokes `dms ipc call lock isLocked|status|lock|unlock` and `dms ipc call inhibit enable|disable`.
* **X11 Locker Adapter (`x11_locker.rs`):**
  * **Target:** X11 desktops and window managers (`i3lock`, `slock`, `xsecurelock`, `xdg-screensaver`, DE `ScreenSaver` services).
  * **Mechanism:** Combines process/D-Bus lock state probing with `X11Backend` DPMS wake and `ScreenSaverSuspend`.

---

### Level 2: Compositor-Specific Scope (Hyprland Only)
These capabilities leverage internal Hyprland IPC sockets and commands.

* **Hyprland Socket2 Real-Time Streamer (`socket2.rs`):**
  * **Target:** Exclusively Hyprland.
  * **Mechanism:** Streams Unix domain socket events from `/run/user/<UID>/hypr/$HYPRLAND_INSTANCE_SIGNATURE/.socket2.sock`.
  * **Events Handled:** `lockscreen>>1`, `lockscreen>>0`, `workspace>>`, `openwindow>>`, `closewindow>>`.
  * **Graceful Degradation:** If Hyprland is not running or the socket is unreachable, the daemon automatically falls back to a 1-second heartbeat polling cycle.
* **Hyprlock Layer Surface Detector (`hyprlock.rs`):**
  * **Target:** Hyprland compositor running `hyprlock`.
  * **Mechanism:** Runs `hyprctl layers` to inspect the Wayland layer shell tree for namespace `hyprlock`.
* **Compositor Clean Exit (`trigger_pc_logout`):**
  * **Mechanism:** Runs `hyprctl dispatch exit` when under Hyprland, falling back to `loginctl terminate-session` otherwise.

---

### Level 3: Display-Server-Specific Scope (Wayland & X11 via `DisplayBackend`)
These capabilities are inverted behind `DisplayBackend` (`desktop/src/singularity-daemon/src/display/backend.rs`) with automatic runtime selection between `WaylandBackend` and `X11Backend`:

* **Bidirectional Clipboard Synchronization (`display/wayland/` & `display/x11/`):**
  * **Wayland (`WaylandBackend`):** Uses `wl-clipboard-rs` (`wlr-data-control`) to read/write `Regular` and `Primary` selections.
  * **X11 (`X11Backend`):** Uses pure-Rust `x11rb` (`XFixes` selection-owner event watching with self-owner filtering + persistent in-process `CLIPBOARD` & `PRIMARY` selection owner).
* **Display Wake & Protocol Idle Inhibition:**
  * **Wayland:** Dispatches `wtype -k Return` for pre-auth/unlock screen wake.
  * **X11:** Uses `x11rb` `DPMSForceLevel(On)` + `ForceScreenSaver(RESET)` for display wake and `ScreenSaverSuspend` for bare-WM idle inhibition.
* **Remote Keyboard & Mouse Input Capture (`display/wayland/input_grab.rs` & `display/x11/input_grab.rs`):**
  * **Wayland (`WaylandBackend`):** Captures keyboard + relative pointer/scroll via an invisible `zwlr_layer_shell_v1` overlay (`Exclusive` keyboard, hidden cursor, `lock_pointer`, `relative_motion`) on wlroots/KDE Wayland compositors.
  * **X11 (`X11Backend`):** Captures root pointer/keyboard directly via `x11rb` (`GrabPointer`/`GrabKeyboard` + blank cursor warp).

---

### Level 4: Session / Init-Specific Scope (All `systemd` / `elogind` Distros)
These features operate across virtually all modern mainstream Linux distributions (Arch, Fedora, Debian, Ubuntu, openSUSE, Pop!_OS, Linux Mint, Manjaro).

* **System Power Controls (`session.rs`):**
  * **Mechanism:** Issues typed D-Bus calls (`Reboot`, `PowerOff`, `Suspend`, `Hibernate`) via `zbus` against `org.freedesktop.login1.Manager` (supporting both `systemd-logind` and `elogind`).
* **Session Login Tracking:**
  * **Mechanism:** Queries `org.freedesktop.login1.Manager.ListSessions` + `Session.Class == "user"` over `zbus` for seat occupancy (`is_logged_in`).
* **Universal Logind Adapter (`logind.rs`):**
  * **Mechanism:** Uses `org.freedesktop.login1` (`LockSession`, `UnlockSession`, `LockedHint`) and `org.freedesktop.ScreenSaver` over `zbus`, plus zero-fork `/proc` locker probing and `DisplayBackend` wake/inhibit.
* **Service Supervisor Lifecycle:**
  * **Mechanism:** Packaged as a standard `systemd --user` service (`default.target`) that starts automatically upon user login and manages convergence across lock boundaries.

---

### Level 5: Network-Stack-Specific Scope (NetworkManager Systems)
* **Wi-Fi Hotspot & Home Network Auto-Discovery:**
  * **Target:** Linux systems managing wireless profiles with NetworkManager.
  * **Mechanism:** `/etc/NetworkManager/dispatcher.d/90-adb-connect` evaluates `$2 == "up"` and `$CONNECTION_ID == "<HOME_SSID>"` to initiate `adb connect <IP>:5555`.
  * **Fallback:** On `systemd-networkd`, `iwd`, or static networks, connectivity can be triggered via `singularity connect <IP>` or a custom timer.

---

### Level 6: Distro / Package-Specific Scope (Arch, Debian/Ubuntu, Fedora)
* **Modular Universal Setup (`scripts/install.sh`):**
  * **Scope:** Auto-detects Arch, Debian/Ubuntu, or Fedora via `/etc/os-release`, runs environment preflight warnings, and dispatches single-task scripts across `scripts/{common,arch,debian,fedora}/`.
  * **Distro-Specific Handling:** Handles `pacman` / `apt` (with `rustup` ≥ 1.80 fallback & multiarch PAM) / `dnf` (with RPM Fusion, `/usr/lib64/security`, `firewalld`, and SELinux).
  * **Portability Note:** Compiled Rust binaries (`singularity-daemon`, `singularity-cli`, `pam_singularity.so`) contain no distro-specific package assumptions.

---

### Level 7: Universal Linux Kernel / PAM Scope (All Linux Distros)
These features depend solely on the Linux Kernel, POSIX system calls, and the PAM C ABI. They function identically across **any** Linux distribution (Debian, Ubuntu, Fedora, Alpine, Void, NixOS, etc.).

* **Biometric PAM Security Module (`pam_singularity.so`):**
  * **Scope:** Standard Linux Pluggable Authentication Module (`/usr/lib/security/pam_singularity.so`).
  * **Compatible Targets:** `sudo`, `su`, `doas`, `login`, `polkit-1`, GDM, SDDM, LightDM, `hyprlock`, `swaylock`.
  * **Handshake:** Bridges PAM authentication requests through `/run/user/<UID>/singularity.sock` to the Android companion app.
* **Hardware Keyboard Cancel Watcher (`input.rs`):**
  * **Scope:** Linux Kernel `evdev` interface & POSIX TTY.
  * **How it works:**
    * In CLI sessions: Monitors `/dev/tty` for key events.
    * In Display Managers & Lock screens: Directly probes `/dev/input/by-path/*-event-kbd` using raw Linux `poll()`. Tapping `Enter` or `Esc` immediately cancels biometric verification and falls back to password entry.
* **Transparent Storage Auto-Mounting (`/mnt/phone`, `/mnt/root`):**
  * **Scope:** Universal Linux FUSE (`fuse3` + `madbfs`).
  * **Permissions:** Runs in unprivileged user space by pointing to pre-created mount directories owned by UID 1000. No root or Termux required for `/mnt/phone` (`/sdcard`).
* **Live System & Process Monitor (`system_monitor/`):**
  * **Scope:** Universal Linux `procfs` (`/proc/stat`, `/proc/meminfo`, `/proc/loadavg`, `/proc/<pid>/*`) and POSIX `libc::kill` signals.
  * **Transport:** Independent on-demand `1Hz` chunked NDJSON stream (`GET /api/system/monitor/stream`), deep inspection (`GET /api/system/monitor/detail`), and signal control (`POST /api/system/monitor/signal`) over HTTP port `8920`.

---

### Level 8: Completely OS-Agnostic Scope (Rust / POSIX / HTTP)
These features contain zero platform-dependent assumptions and operate across any operating system (Linux, macOS, BSD).

* **Embedded HTTP File Server & Streaming Engine:**
  * **Port:** `http://127.0.0.1:8920`
  * **Capabilities:** Streaming HTTP file server, chunked byte-range requests for video playback, async file deletion/creation, directory listing, and recursive folder size calculations.
* **Archive Virtual Inspection Engine:**
  * **Mechanism:** Wraps 7-Zip CLI (`7z`) to provide virtual archive navigation and single-file stream decompression without prior extraction.
* **Browser Tab Push (`open-url`):**
  * **Mechanism:** HTTP receiver endpoint (`/api/browser/open`) dispatches URLs to Android via standard `am start` intents.
* **Desktop Telephony Integration:**
  * **Mechanism:** Accepts and terminates cellular calls via Android's built-in `telecom` utility.

---

### Level 9: Phone-Side Privilege Boundaries (Android)

| Capability | Android Privilege Level | Minimum OS | Mechanism |
| :--- | :---: | :---: | :--- |
| **Biometric Auth Prompt** | ❌ **Non-Root (Standard App)** | Android 10+ | Android `BiometricPrompt` API via `AppBridgeService` |
| **Bidirectional Clipboard** | ❌ **Non-Root (Standard ADB)** | Android 5.0+ | `scrcpy-server` process deployed over ADB |
| **Remote Mouse & Keyboard** | ❌ **Non-Root (Standard ADB UID 2000)** | Android 5.0+ | `scrcpy-server` UHID virtual devices (`/dev/uhid`, group `uhid`) |
| **Browser Tab Receiving** | ❌ **Non-Root (Standard ADB)** | Android 5.0+ | `am start -a android.intent.action.VIEW -d <url>` |
| **Desktop Telephony** | ❌ **Non-Root (Standard ADB)** | Android 8.0+ | `telecom accept-call` / `telecom end-call` |
| **Homescreen Companion UI** | ❌ **Non-Root (Standard App)** | Android 10+ | Jetpack Compose + Material 3 UI |
| **Transparent Storage (/mnt/phone)** | ❌ **Non-Root (Standard ADB UID 2000)** | Android 5.0+ | Modern ADB FUSE (`madbfs`), full access to `/sdcard` & `/sdcard/Android/*` |
| **System Root Mount (/mnt/root)** | ⚡ **Rooted Android (Optional)** | Android 10+ | KernelSU / Magisk root filesystem mount via `madbfs` |

---

## 4. Environment Transition & Portability Guide

If you change components of your workstation environment, consult this guide to understand the impact:

### Scenario A: Switching Desktop Shells (e.g. Caelestia → DMS or Hyprlock)
* **Impact:** **Zero configuration or code changes required.**
* **Mechanism:** The `LockerDetector` automatically probes available shells in order (`Caelestia` → `DMS` → `Hyprlock` → `Logind`) upon daemon startup and dynamically routes locking, unlocking, and status inspection to the active shell.

### Scenario B: Switching Wayland Compositors (e.g. Hyprland → Sway, River, or Niri)
* **What keeps working:**
  * Clipboard sync, Biometric PAM (`sudo` & lockscreen), Transparent Storage mounts, Media Streaming, Power Controls, and Telephony.
* **What changes:**
  * Hyprland Socket2 real-time event streaming gracefully deactivates; the daemon seamlessly falls back to its 1-second heartbeat polling loop.

### Scenario C: Switching Linux Distributions (e.g. Arch → Fedora, Ubuntu, or Debian)
* **What keeps working:**
  * All compiled binaries (`singularity-daemon`, `singularity-cli`, `pam_singularity.so`).
* **What changes:**
  * Re-run setup using the target distribution's package manager (`apt install`, `dnf install`) to acquire runtime dependencies (`android-tools`, `madbfs`, `fd`).

### Scenario D: Using a Non-Rooted Android Phone
* **What keeps working:**
  * **Transparent Storage at `/mnt/phone` (`/sdcard`):** Mounts automatically without root, with full read/write access to user files and `/sdcard/Android/data` & `/sdcard/Android/obb`.
  * Biometric PAM (`sudo` and screen unlock), Clipboard sync, Browser tab push, Media streaming on port 8920, and Desktop Telephony.
* **What changes:**
  * Only `/mnt/root` (the system root partition `/`) requires root.
  * Termux is completely unnecessary and can be removed.

