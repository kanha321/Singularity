# Features Catalog — Singularity

This document is the authoritative record of all functional features currently implemented in the **Singularity** ecosystem (Arch Linux Desktop Host & Android Companion App), describing what each feature is and what it does.

For a detailed breakdown of the exact scope, boundaries, and portability level of each feature (Shell-specific, Wayland, Systemd, Linux Kernel, or Android requirements), see [Feature Scope & Portability Catalog](file:///home/kanhaji/Projects/singularity/docs/feature_scopes.md).

---

## 1. Biometric Authentication & Linux PAM Integration (`pam-singularity`)

### 1.1 Remote Biometric `sudo` Authorization
- **What it does:** Allows authorizing `sudo` commands executed in any Arch Linux terminal by tapping your phone's fingerprint sensor instead of typing a password.
- **How it works:** `pam_singularity.so` sends an authentication challenge across the persistent socket to the phone. The phone pops up a biometric prompt (and a high-priority Heads-Up Notification if the screen is on). Tapping the sensor completes the cryptographic handshake and grants `sudo` on the laptop.

### 1.2 Proximity Screen Unlock (`hyprlock` / `swaylock`)
- **What it does:** Unlocks your Wayland lock screen automatically using your phone's presence and fingerprint.
- **How it works:** When waking the laptop from sleep or turning on the screen, PAM checks if the paired phone is reachable over the authenticated ADB TCP bridge with matching RSA keys. Verifying fingerprint on the phone unlocks the desktop session.

### 1.3 Streaming Terminal Feedback
- **What it does:** Displays real-time status updates directly in the Linux terminal (`\r\x1b[2K...`) as the phone progresses through stages (`Sending prompt...`, `Waiting for fingerprint...`, `Authenticated`).

---

## 2. Remote Power Controls & Session Lifecycle

### 2.1 Remote System Power Management
- **What it does:** Enables controlling laptop power states remotely from your phone bed, desk, or across the room.
- **Supported Actions:**
  - **Lock Screen**: Triggers desktop locking via active `ShellAdapter` / `org.freedesktop.login1`.
  - **Sleep / Suspend**: Puts the laptop to sleep via `org.freedesktop.login1.Manager.Suspend` over `zbus`.
  - **Reboot**: Gracefully reboots the laptop via `org.freedesktop.login1.Manager.Reboot` over `zbus`.
  - **Power Off**: Safely shuts down the laptop via `org.freedesktop.login1.Manager.PowerOff` over `zbus`.

### 2.2 Biometric Protection for Destructive Actions
- **What it does:** Safeguards against accidental taps by requiring biometric verification and displaying a custom confirmation dialog before executing Reboot or Power Off.

### 2.3 Session-Aware Power Controls & Dynamic Homescreen FAB
- **What it does:** Adapts the homescreen floating action button and power controls grid dynamically based on desktop session status (`isLoggedIn`) and screen lock state (`isLocked`).
- **Homescreen FAB Hierarchy (`isLoggedIn` Priority):**
  - **Logged Out (`!isLoggedIn`) [Top Priority]:** Renders the **Login FAB** (themed via `primaryContainer` and fingerprint icon) to log into the PC at the display manager / greeter via `HomeBiometricLauncher.launchLogin()`.
  - **Logged In & Screen Locked (`isLoggedIn && isLocked`):** Renders the **Unlock FAB** to unlock the active session screen via `HomeBiometricLauncher.launchUnlock()`.
  - **Logged In & Screen Unlocked (`isLoggedIn && !isLocked`):** Renders the **Hold to Lock FAB** using dynamic Material 3 semantic theme tokens and animated progress stroke.
  - **PC Disconnected:** Renders an offline state FAB displaying a snackbar notification on tap.
- **Contextual Power Grid Filtering:**
  - When logged out, the Power Controls screen automatically filters out session-dependent actions (`Logout`, `Suspend`, `Hibernate`), strictly displaying **Reboot** and **Shutdown**.
  - When logged in, the full hardware lifecycle suite (**Reboot**, **Shutdown**, **Suspend**, **Hibernate**, and **Logout**) is accessible.

### 2.4 Unified Display Abstraction (Wayland + X11) & Extensible Shell Adapters
- **What it does:** Decouples desktop clipboard sync, display wake, idle inhibition, and screen locking from specific display servers using two Dependency Inversion traits (`DisplayBackend` and `ShellAdapter`), supporting both **Wayland** and **X11** transparently.
- **Key Capabilities:**
  - **Display Server Backends (`DisplayBackend`):** Selected automatically at daemon startup from `XDG_SESSION_TYPE`, `WAYLAND_DISPLAY`, and `DISPLAY` (with `--display` override and Xwayland false-positive protection):
    - **Wayland Backend (`WaylandBackend`):** Event-driven clipboard via `wl-clipboard-rs`, `wtype` display wake, and real-time Hyprland `.socket2.sock` lock-event streaming.
    - **X11 Backend (`X11Backend`):** Pure-Rust `x11rb` XFixes event-driven `CLIPBOARD` watcher (ignoring self-owned selection events to avoid echoes), persistent in-process `CLIPBOARD` + `PRIMARY` selection owner, `DPMS` monitor wake, and `ScreenSaverSuspend` idle inhibition.
  - **Extensible Desktop Shell Registry (`ShellAdapter`):** Priority-ordered, display-filtered adapter interface (`builtin_shell_adapters`) supporting:
    - **Caelestia Adapter:** Direct IPC integration via `caelestia shell lock {isLocked, lock, unlock}` and `caelestia shell idleInhibitor {enable, disable}`.
    - **DMS Adapter:** Native IPC integration via `dms ipc call lock {isLocked, status, lock, unlock}` and `dms ipc call inhibit {enable, disable}` + `org.freedesktop.ScreenSaver` signal listener.
    - **Hyprlock Adapter:** Hyprland layer-surface inspection (`hyprctl layers`), `login1` D-Bus, and `DisplayBackend` wake/inhibit.
    - **X11 Locker Adapter:** Supports `i3lock`, `slock`, `xsecurelock`, `xdg-screensaver`, D-Bus `org.freedesktop.ScreenSaver`, `DPMS` wake, and X11 `ScreenSaverSuspend`.
    - **Universal Logind Fallback:** Display-agnostic fallback using `org.freedesktop.login1` (`zbus`), `org.freedesktop.ScreenSaver` (`Inhibit`/`GetActive`/`ActiveChanged`), `/proc` process probing, and the active `DisplayBackend`.

---

## 3. Remote File Browser & Storage System

### 3.1 Nautilus-Inspired Directory Navigation
- **What it does:** Navigates the laptop's entire filesystem from the phone.
- **Key Capabilities:**
  - **Segmented Breadcrumbs**: 48dp breadcrumb bar with horizontal scrolling to jump directly to any parent folder.
  - **In-Place Path Editor**: Tap the edit icon to type an arbitrary path with autocomplete navigation.
  - **Dual-Stack Transition**: Only the directory item list scrolls; top bar and breadcrumbs remain pinned.
  - **Persistent Scroll Memory**: `FsScrollStateManager` retains the exact pixel offset of each directory, making back-navigation instantaneous with zero flicker.

### 3.2 View Options, Sorting & Dotfile Filtering
- **What it does:** Customizes how files and folders are presented in the browser.
- **Key Capabilities:**
  - **Sorting Fields**: Sort by Name, Date Modified, Size, or File Type.
  - **Sort Direction**: Instant Ascending / Descending toggles.
  - **Hidden Dotfiles**: Toggle visibility of hidden Linux configuration files and folders (`.dotfiles`).
  - **Folders on Top**: Keep directories grouped above individual files.

### 3.3 Quick Places & User Bookmarks
- **What it does:** Provides one-tap access to frequently visited laptop locations.
- **Default Places**: Home (`~`), Downloads (`~/Downloads`), Projects (`~/Projects`), Documents (`~/Documents`), Pictures (`~/Pictures`), Videos (`~/Videos`), and Root Filesystem (`/`).
- **Custom Bookmarks**: Bookmark any remote folder to the Quick Places drawer with a single tap.

### 3.4 Biometric-Guarded Sudo Mode
- **What it does:** Protects root and system files from unauthorized access or modification.
- **How it works:** Accessing the root filesystem (`/`) or toggling Sudo Mode in the top bar prompts for phone fingerprint authentication. Elevated sessions are screen-scoped and drop privileges automatically when leaving the screen.

### 3.5 Streaming Folder Size Engine
- **What it does:** Calculates directory size and item counts without locking up the UI.
- **How it works:** The laptop daemon traverses the directory recursively in the background and streams intermediate progress over NDJSON. The phone UI displays real-time item counts and formatted byte sizes as they resolve.

### 3.6 Remote File Management (Write Operations)
- **What it does:** Full file manipulation on laptop storage directly from the phone.
- **Operations Supported:**
  - **New Folder (`mkdir`)**: Create new directories on the laptop via the Speed-Dial FAB.
  - **Rename**: In-place renaming for files and directories with filename validation.
  - **Delete**: Single-item and batch deletion with confirmation dialogs.
  - **Cut, Copy & Paste**: Persistent clipboard mode with a floating paste dock, item count badges, and clear action.

### 3.7 Robocopy-Grade Download Engine ("Save to Phone")
- **What it does:** Transfers single files or entire nested folder trees from laptop to `/sdcard/Download/Singularity/`.
- **Engine Features:**
  - **HTTP Range Resumption (`/z`)**: Automatically resumes interrupted transfers without restarting from byte 0.
  - **Differential Sync**: Checks size and modification timestamp, skipping files that already exist identically on the phone.
  - **Concurrent Worker Pool (`/mt:3`)**: Transfers files across 3 parallel threads for maximum network throughput.
  - **Fault-Tolerant Auto-Retry (`/r:3`)**: Automatically retries failed network chunks up to 3 times before reporting an error.
  - **Smart Exclusions**: Automatically skips temporary files and build artifacts (`.git`, `node_modules`, `target`, `.tmp`).
  - **Empty Folder Preservation (`/e`)**: Recreates empty directory structures accurately.
  - **Persistent Notifications**: Foreground service with real-time transfer progress bars, file counts, and download completion alerts.

### 3.8 Multi-Item Selection Mode
- **What it does:** Batch file management with visual feedback.
- **Capabilities:**
  - Long-press any card to activate selection mode with animated borders and tinted backgrounds.
  - Selection counter in the top bar with "Select All" support.
  - Batch action dock: Save to Phone, Cut, Copy, Delete, Compress to Archive, and Batch Properties Summary.
  - Multi-Folder Properties Dialog displaying individual folder names as horizontal chips alongside async calculated sizes.

### 3.9 Virtual Archive Suite (Browsing, On-Demand Streaming, Extract & Compress)
- **What it does:** Transparent virtual folder navigation, extraction, and compression for archive files on the laptop.
- **Supported Formats:** `.zip`, `.7z`, `.tar`, `.tar.gz`, `.tar.xz`, `.tar.bz2`, `.rar`, `.iso`, `.zst`, `.tgz`, `.txz`.
- **Key Capabilities:**
  - **Transparent Virtual Navigation:** Tap any archive in the file browser to enter it seamlessly like a regular folder (using `<archive_path>!<internal_path>` virtual paths).
  - **Breadcrumb Integration:** Virtual paths inside archives display dedicated zip icons and allow jumping across archive directory levels.
  - **On-Demand Single-File Streaming:** Preview and stream individual text, code, image, and video files stored inside archives without decompressing the entire archive to disk.
  - **Remote Extraction:** Context menu options to "Extract Here" or "Extract to Folder" on the laptop storage via background 7z processes.
  - **Remote Compression:** Compress single or multiple selected files/directories into `.zip`, `.7z`, or `.tar.gz` directly from the selection dock or context menu.
  - **Bidirectional File Operations:** Full Cut, Copy, Paste, Delete, Rename, and New Folder support across all boundaries (Real FS $\leftrightarrow$ Real FS, Archive $\rightarrow$ Real FS, Real FS $\rightarrow$ Archive, Archive $\rightarrow$ Archive). Rename or delete files inside archives (`7z rn`, `7z d`), create subfolders (`7z a`), and paste files into/out of archives with automatic cache invalidation.

### 3.10 Remote File Previews & Cached Thumbnails
- **What it does:** Displays visual previews (thumbnails) for remote images and videos directly within file list cards and the 3-dot context menu sheet instead of generic vector icons.
- **Daemon-Side Optimization:**
  - Dedicated `/api/fs/thumbnail?path=...` endpoint on `singularity-daemon`.
  - Computes deterministic hash keys `(path, mtime, size)` to instantly serve cached thumbnails or invalidate upon file modification.
  - High-speed on-demand extraction via `ffmpeg` downscaling to 128x128 JPEG (~2.5 KB payload per media file) with 7-day HTTP cache headers (`Cache-Control: public, max-age=604800`).
- **Client-Side Optimization:**
  - Seamless Coil Compose integration (`FsItemThumbnail`) with automatic request cancellation during rapid list fling/scroll.
  - Dual-tier caching (RAM LRU + app disk cache) for instant zero-network re-rendering on back navigation.
  - Vector icon placeholder with smooth crossfade to preview upon load completion and seamless fallback on error or non-media files.
  - Integrated into both `FsListCard` and the 3-dot context menu bottom sheet (`FsItemContextMenuSheet`) with enlarged 48dp preview header.

### 3.11 Transparent Phone Storage Auto-Mounting (Rootless & Termux-Free)
- **What it does:** Automatically mounts the connected phone's internal storage (`/sdcard`) to `/mnt/phone` upon connection, providing full read/write access to all user files as well as `/sdcard/Android/data` and `/sdcard/Android/obb`. Cleanly unmounts on disconnect.
- **How it works:**
  - `singularity-daemon`'s storage supervisor detects the connected Android phone via ADB.
  - Spawns the modern ADB FUSE driver (`madbfs`) with `--root=/sdcard` pointing to `/mnt/phone`.
  - Runs under the native Android `shell` UID 2000 context, completely bypassing Scoped Storage / SAF restrictions without requiring root.
  - 100% Termux-free and zero phone-side binary footprint.
  - Rooted system mount: On rooted devices (`RootBridge` active via KernelSU/Magisk), automatically starts an elevated `madbfs-server` instance on port `23238` and mounts the full root filesystem (`/`) to `/mnt/root` alongside `/mnt/phone`.
  - Automatically unmounts active mounts via `fusermount3 -u -z` when the phone disconnects or the daemon terminates.
  - Can be toggled via `--auto-mount=false` in `DaemonConfig` or managed on-demand via `singularity mount` / `singularity unmount`.

---


## 4. In-App Remote Media Streaming & File Viewers

### 4.1 Direct Video & Audio Streaming (YAMP Engine)
- **What it does:** Plays media files (`.mp4`, `.mkv`, `.webm`, `.mp3`, `.flac`) directly from laptop storage with zero download required.
- **Underlying Engine:** ExoPlayer configured to stream from the laptop daemon over HTTP range requests for instant seeking and timeline scrubbing.
- **Tactile Gesture Controls:**
  - **Vertical Swipe (Left Edge)**: Adjusts display brightness with a right-aligned HUD overlay.
  - **Vertical Swipe (Right Edge)**: Adjusts media volume with a left-aligned HUD overlay.
  - **Horizontal Drag**: Real-time scrubbing with relative time delta indicator (`+0:15`, `-1:20`).
  - **Double-Tap**: Animated 10-second seek ripple arrows on left/right edges.
  - **Tap-and-Hold**: Instant $2.0\times$ playback speed acceleration.
- **Track Selection**: Dynamic audio track and subtitle stream selectors inside the player.

### 4.2 Image Viewer
- **What it does:** High-resolution image inspection with smooth pan and zoom.
- **Capabilities:** Boundary-clamped zoom ($1.0\times - 5.0\times$), double-tap to toggle 2.5x zoom, and horizontal gesture paging across images in the directory.

### 4.3 Code & Document Viewer
- **What it does:** Fast preview of text, code, and configuration files.
- **Capabilities:** Monospace font viewer with line numbers and syntax styling for `.txt`, `.md`, `.rs`, `.kt`, `.json`, `.py`, etc.
- **External Document Dispatcher**: Passes PDFs, Office documents, and unrecognized formats to native Android viewers via secure `SingularityFileProvider`.

---

## 5. UI System & Default Tactile Haptics

### 5.1 Universal Default Tactile Haptics
- **What it does:** Provides crisp tactile vibration feedback on every interaction across the entire app.
- **How it works:** Button, icon button, card, chip, switch, and gesture interactions delegate through `rememberHapticClick` (`HapticFeedbackConstants.VIRTUAL_KEY`) and `rememberHapticLongClick` (`HapticFeedbackConstants.LONG_PRESS`) using `FLAG_IGNORE_VIEW_SETTING`.
- **Developer Opt-Out:** Haptics are enabled by default on all components; developers pass `hapticFeedback = false` to explicitly disable feedback for specific widgets.

### 5.2 Singularity Outlined Design Language
- **What it does:** Premium dark-mode visual aesthetic matching the desktop Catppuccin theme.
- **Components:** Outlined dialogs (`SingularityDialog`, `SingularityConfirmDialog`) featuring 1dp primary/outline borders, rounded corners, and pass-through background animations (`AnimatedBackground`).

---

## 6. Infrastructure & Transport Backbone

### 6.1 Persistent ADB TCP Transport (`:5555`)
- **What it does:** High-reliability socket connection between Arch Linux and Android over local Wi-Fi or Hotspot.
- **Resilience:** Immune to Android Doze mode and router AP isolation. Automatically reconnects when network state changes without user interaction.

### 6.2 Reverse HTTP File Server Bridge
- **What it does:** The desktop daemon runs a Tokio HTTP file server on port `8920`, reverse-forwarded directly into Android's localhost via ADB reverse tunnels.

### 6.3 Systemd User Service Supervision
- **What it does:** `singularity-daemon.service` runs as a systemd user service on Arch Linux, starting on login and restarting automatically on failure.

---

## 7. Browser Session Continuity (Web Extension & CLI)

### 7.1 Single-Click Web Extension Tab Transfer
- **What it does:** Instantly continues active desktop browsing sessions on the Android phone with a single click.
- **How it works:** A Manifest V3 browser extension captures the active tab URL and posts it to `singularity-daemon`'s local HTTP API (`http://127.0.0.1:8920/api/browser/open`).
- **Tactile Badge Status:** Toolbar icon displays real-time badge feedback (`✓` in green upon device launch, `!` in red on error or offline state).
- **Context Menus:** Right-click context menus allow sending the entire page or specific hyperlinks ("Send page to phone", "Send link to phone").

### 7.2 Chrome Priority with Graceful Default Fallback
- **What it does:** Opens transferred links in Google Chrome on Android, seamlessly falling back to the user's default browser if Chrome is missing.
- **Underlying Mechanism:** Executed via ADB `ShellBridge` under UID 2000 using an atomic AOSP ActivityManager intent:
  ```bash
  am start -a android.intent.action.VIEW -d '<url>' -p com.android.chrome >/dev/null 2>&1 || am start -a android.intent.action.VIEW -d '<url>'
  ```

### 7.3 CLI & IPC URL Dispatcher
- **What it does:** Allows sending links to open on the phone directly from the Arch Linux terminal, scripts, or window manager keybinds.
- **Command:** `singularity open-url <url>` (or `singularity open <url>`).

---

## 8. Two-Way Notification Sync & Automated 2FA / OTP Auto-Copy

### 8.1 Unredacted Sensitive Notification Sync
- **What it does:** Delivers full Android notification titles and bodies to desktop notifications — including `MessagingStyle` threads and Android 15+ sensitive/2FA notifications — while masking content (`"•••••• (Locked)"`) whenever the desktop screen is locked.
- **How it works:**
  - `ShellBridge::grant_notification_permissions` provisions the `COMPANION_DEVICE_COMPUTER` role (`GRANTED_BY_ROLE`), `RECEIVE_SENSITIVE_NOTIFICATIONS` app-op, and `RECEIVE_SMS` / `READ_SMS` permissions on connect under standard ADB shell (UID 2000) with zero root required.
  - Android `NotificationTextExtractor` inspects `EXTRA_MESSAGES` (`MessagingStyle`), `EXTRA_BIG_TEXT`, `EXTRA_TEXT`, and redaction placeholders (`isSensitive`, `isRedacted`), alongside `SmsOtpReceiver` for direct multipart SMS arrival.
  - When a notification arrives redacted, `NotificationFeature` resolves the unredacted payload through `ShellBridge::read_unredacted_notification` (`dumpsys notification --noredact`) before posting to the desktop.

### 8.2 Pluggable 2FA / OTP Auto-Copy (`OtpAutoCopyFeature`)
- **What it does:** Extracts verification codes from incoming sensitive/2FA notifications, copies the OTP directly to the active desktop clipboard (Wayland or X11) via `DisplayBackend` when unlocked, and raises a confirmation alert without leaving OTP extraction coupled to clipboard internals.
- **How it works:**
  - `OtpAutoCopyFeature` (`features/otp.rs`) runs a 4-stage scored extractor (`otp/extractor.rs`: `Copy` action-button matching, intent keyword gate, currency/date/account/unit disqualifiers, proximity scoring, and 60s TTL deduplication).
  - Emits `DeviceEvent::OtpReceived` across the feature bus so `ClipboardFeature` updates the desktop clipboard asynchronously while suppressing clipboard writes whenever the laptop is locked.
  - Supports runtime inspection and toggling via `singularity feature otp status` / `set_enabled`.

---

## 9. Live Linux System & Process Monitor (`MonitorFeature`)

### 9.1 Real-Time 1Hz Procfs Telemetry Stream
- **What it does:** Streams live Linux workstation CPU, per-core utilization, RAM/swap breakdown, and running process metrics to the Android companion app every 1 second (`1000ms`), with zero polling overhead when no client is watching.
- **How it works:**
  - `MonitorSampler` runs an on-demand Tokio sampler loop over `tokio::sync::broadcast`, reading `/proc/stat`, `/proc/meminfo`, `/proc/loadavg`, `/proc/uptime`, `/proc/pid/stat`, `/proc/pid/statm`, `/proc/pid/cmdline`, and `/proc/pid/status` using zero-fork Rust parsers with a `(pid, starttime)` metadata cache.
  - Exposed on `singularity-daemon` port `8920` as an independent chunked NDJSON stream (`GET /api/system/monitor/stream`), isolated from `AppBridgeService` so audio, biometrics, clipboard, and telephony traffic never contend.
  - Expensive per-process forensics (`/proc/<pid>/io`, `/proc/<pid>/smaps_rollup`, parent name) are fetched on demand via `GET /api/system/monitor/detail?pid=<N>` only when expanding a process card.

### 9.2 Android Monitor Screen & Expandable Cards
- **What it does:** Displays a dedicated `System Monitor` entry on Home (`SystemMonitorScreen`) with an expandable system summary card (`MonitorSummaryCard`, per-core breakdown, load average, swap, and rolling CPU/RAM sparklines) and per-process expandable cards (`ExpandableProcessCard`) with rotating right-side chevron arrows (`KeyboardArrowDown`).
- **Capabilities:**
  - Defaults CPU percentages to **`0–100%` of total machine CPU**, with an optional **`Per-Core CPU Scale`** toggle (`core_count * 100%`).
  - Supports live search, sorting (`CPU`, `RAM`, `PID`, `Name`), `Pause 1s` freeze, `Group Apps` (`proc_aggregate`), and `Hide Kernel Threads`.
  - Dispatches safe POSIX process signals (`SIGTERM`, `SIGKILL`, `SIGSTOP`, `SIGCONT`) through `POST /api/system/monitor/signal` (`MonitorFeature` / `HostMonitorPort`) with explicit confirmation dialogs (`SingularityConfirmDialog`) and `PID <= 1` protection.

---

## 10. Remote PC Terminal with Kitty Graphics & Neovide Motion (`TerminalFeature`)

### 10.1 Persistent Multi-Tab Linux PTY Sessions
- **What it does:** Opens interactive remote workstation shells (`$SHELL`) directly on the phone from the `PC Terminal` Home card, preserving live sessions and scrollback across tabs and reconnects.
- **How it works:**
  - `singularity-daemon` allocates real POSIX PTYs (`openpty` + `TIOCSWINSZ` pixel geometry, `TERM=xterm-kitty`, `COLORTERM=truecolor`) managed by `TerminalManager` (`256 KiB` replay buffer per session).
  - Exposes REST endpoints (`GET /api/terminal/sessions`, `POST /api/terminal/create`, `POST /api/terminal/close`) and an isolated full-duplex binary stream (`GET /api/terminal/attach`, `HTTP/1.1 101 Switching Protocols`, `Upgrade: singularity-pty`) on port `8920`.
  - Automatically closes tabs on remote shell termination (`exit`, `logout`, `Ctrl+D`, or remote EOF via `TerminalFrame::Exit`), reaps exited child processes and prunes dead sessions on `singularity-daemon`, switches to any remaining tab, and hides the soft keyboard before returning Home when the last tab closes.

### 10.2 Termux Engine & Kitty Graphics Protocol (`\x1b_G`)
- **What it does:** Renders crisp VT100/xterm-256color terminal apps (`nvim`, `yazi`, `btop`, `fastfetch`, `zsh`/`fish`) plus inline terminal images directly inside the Android emulator buffer.
- **How it works:**
  - Integrates Termux's `:terminal-emulator` Java VT engine backed by a clean `RemotePtyTransport` abstraction instead of local Android JNI `forkpty`.
  - Adds a dedicated Kitty Graphics Protocol parser/handler (`KittyGraphicsParser` / `KittyGraphicsHandler`) into `TerminalEmulator.doApc()` supporting direct PNG/RGB/RGBA/zlib payloads (`a=q/t/T/p/d`, chunked `m=1/0`), cursor placement (`C=1`), and deletion keys.
  - Runs `KittyFileProxy` in `singularity-daemon` to transparently resolve PC local image file transfers (`t=f` / `t=t`) into inline `t=d` chunks over the socket stream.

### 10.3 Neovide Spring Smear Cursor & Smooth Scroll Physics
- **What it does:** Renders a 120Hz critically damped 4-corner spring smear polygon cursor, optional neon halo glow, smooth pixel scroll deceleration, and automatic TUI shape morphing (Block / Beam / Underline via `DECSCUSR`) with 0.00% idle CPU once motion settles.
- **Tactile Mobile Input:** Includes a scrollable Extra-Keys strip (`^C` interrupt, `PASTE`, sticky `ESC`, `CTRL`, `ALT`, `TAB`, arrows, `HOME`/`END`/`PGUP`/`PGDN`), quick TUI command launcher (`nvim`, `yazi`, `btop`, `fastfetch`, `clear`), and a Motion & Palette settings sheet.

---

## 11. Remote Keyboard & Mouse Forwarding (`InputFeature` / `Super + Alt + Esc`)

### 11.1 Cross-Display Desktop Input Capture (`DisplayBackend`)
- **What it does:** Forwards desktop keyboard, external mouse, and laptop touchpad input directly to the connected Android phone (`Super + Alt + Esc` toggle or `singularity input {on,off,toggle,status}`).
- **How it works:**
  - Extends `DisplayBackend::start_input_capture` symmetrically across **Wayland** (`zwlr_layer_shell_v1` per-output invisible overlay surfaces + `zwp_keyboard_shortcuts_inhibit_manager_v1` + hidden cursor + `zwp_pointer_constraints_v1` pointer lock + `zwp_relative_pointer_v1` deltas) and **X11** (`x11rb` root `GrabPointer`/`GrabKeyboard` + blank cursor + warp relative deltas).
  - Includes an optional passive idle `Super + Alt + Esc` trigger listener (`hotkey.rs`, toggleable via `--no-evdev-hotkey` for WM-bound setups) and connects into Singularity's central Android-style `SessionLifecycleCoordinator` (`DisconnectTier::Urgent`, adaptive `500ms`/`2000ms` zero-fork Companion keepalive + `127.0.0.1:5037` smart-socket heartbeat, `PauseReason::WorkstationLocked` & `TransientLinkLoss` pause/resume hooks, `ScrcpyControlHub` detach broadcast, and UHID write-error trip) so desktop grabs tear down concurrently before FUSE storage unmounts and alert the user on drop.

### 11.2 Headless `scrcpy-server` UHID Injection & Control Multiplexing
- **What it does:** Emulates a real Android physical HID keyboard (`id=1`) and relative OS mouse (`id=2`) with native Android cursor rendering, physical key layouts, wheel/horizontal scrolling, `CapsLock`/`NumLock` LED sync, and sub-pixel residual accumulators — completely headlessly over the existing `scrcpy-server` session (`video=false`).
- **How it works:**
  - `ScrcpyControlHub` multiplexes outbound `SET_CLIPBOARD` (`0x09`) and `TYPE_UHID_{CREATE,INPUT,DESTROY}` (`12`/`13`/`14`) writes alongside inbound `Clipboard` (`0x00`), `Ack` (`0x01`), and `UhidOutput` (`0x02`) packets over the single control TCP stream.
  - Virtual HID devices are created on toggle-ON and destroyed on toggle-OFF so Android's soft keyboard (Gboard) behaves normally whenever forwarding is inactive.
