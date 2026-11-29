# Singularity `v2.0.0`

> **Next-Generation Hardware Convergence for Linux & Android**  
> Seamlessly bridge your Linux workstation and Android phone into one continuous computing fabric.

---

## What's New in v2.0.0

- **Modular Single-Purpose Architecture:** Strict one-way crate dependencies (`singularity-core` → `singularity-protocol` → `singularity-client` → `{singularity-daemon, singularity-cli, pam-singularity}`) and small, focused modules behind thin front-door interfaces.
- **Display & Shell Dependency Inversion:** Unified `DisplayBackend` (Wayland `wl-clipboard-rs` + pure-Rust X11 `x11rb` XFixes/DPMS/ScreenSaver) and extensible `ShellAdapter` registry (`CaelestiaAdapter`, `DmsAdapter`, `HyprlockAdapter`, `X11LockerAdapter`, and universal `LogindAdapter`).
- **Pure-Rust Host Internals:** Replaced external runtime CLI tools (`wl-clipboard`, `xclip`, `xset`, `which`, `pgrep`, `pkill`, `fuser`, `busctl`, `notify-send`, `loginctl`, `systemctl`) with native `zbus`, `x11rb`, `wl-clipboard-rs`, and `/proc` inspection.
- **Universal Linux Installer (`./scripts/install.sh`):** Modular single-task scripts organized across `scripts/{common,arch,debian,fedora}/` covering Arch, Debian/Ubuntu, and Fedora with preflight compatibility warnings and `--dry-run` simulation.
- **Unredacted 2FA / OTP Auto-Copy & Rooted System Mount:** Captures Android 15+ sensitive verification codes automatically (`OtpAutoCopyFeature`) while unlocked, and mounts `/mnt/root` alongside `/mnt/phone` on KernelSU/Magisk devices.

---

## What is Singularity?

**Singularity** is a seamless device continuity ecosystem designed for Linux power users. Inspired by features like Apple Continuity and KDE Connect, Singularity bridges your Linux desktop and your Android phone without the traditional compromises: no fragile local network discovery, no battery-draining background polling, and no restrictive sandboxes.

Whether you are typing `sudo` in a terminal, listening to music, managing files across devices, locating a misplaced phone, or locking your workstation as you walk away, Singularity makes your PC and phone feel like two screens of the exact same machine.

---

## How It Works (At a Glance)

1. **A Lightweight Desktop Daemon:** Runs quietly in the background on your Linux PC (via `systemd --user`). It monitors desktop state, audio sinks, clipboard, notifications, and security services.
2. **A Native Android Companion App:** Beautiful Material 3 interface running on your phone, providing remote controls, media streaming, hardware-attested biometric authorization, and system Quick Settings integration.
3. **An Always-Ready Connection Highway:** Singularity maintains an authenticated, resilient connection over local Wi-Fi or USB. Devices discover and pair via cryptographic challenge-response without manual PIN prompts, surviving phone sleep and network transitions.

---

## Current Features

### 🔐 Hardware-Attested Biometric Security & Desktop Access
- **Cryptographic Challenge-Response PAM (`pam_singularity`):** Linux PAM integration backed by the Android KeyStore (StrongBox / Hardware TEE). Every authentication request generates a single-use cryptographic challenge signed by the phone's hardware-isolated private key (ECDSA P-256) and verified on PC. Immune to replay attacks and plaintext spoofing.
- **Fingerprint `sudo` in Terminal:** Execute administrative commands on your PC and simply touch your phone's fingerprint sensor to authenticate instead of typing your password.
- **Remote Lockscreen & Login Greeter Unlock:** Wake your laptop from sleep or cold boot at the greeter, and unlock your desktop session directly from your phone.
- **Hardware Keyboard Override:** If you prefer typing your password or your phone isn't nearby, pressing `Esc` or typing directly on your PC keyboard instantly cancels the phone prompt with zero delay.
- **Hold-to-Lock Action Button:** The floating button on your phone dynamically updates with PC session state (**Log In** at greeter, **Unlock** at lockscreen, **Hold to Lock** when logged in). Hold-to-lock features smooth circular progress animation, tactile haptics, and auto-syncs with desktop lock state.
- **Universal Lock & Shell Integration:** Pluggable `ShellAdapter` registry with native support for **systemd-logind**, **Hyprland (`hyprlock`)**, **DankMaterialShell (`dms`)**, **Caelestia (`caelestia`)**, and **X11 lockers** (`i3lock`, `slock`, `xsecurelock`, `xdg-screensaver`, `org.freedesktop.ScreenSaver`), configurable with `--display` / `--shell`.
- **Dynamic Device Identity:** Dynamically resolves and displays real hardware device names and models (e.g., *POCO F5*, *Pixel 8 Pro*) across pairing and authentication events.

---

### 🔊 Audio Convergence & Latency Control
- **Android Quick Settings Audio Route Tile:** A dedicated system QS tile lets you toggle phone audio output with a single swipe down.
  - **Phone Speaker (`STATE_INACTIVE`):** Local on-device audio playback. Subtitle displays `"Phone Speaker"`.
  - **Laptop Speaker (`STATE_ACTIVE`):** Streams phone audio directly to the laptop's active audio sink. Subtitle displays `"Laptop: <Sink Nick>"` (e.g. `"Laptop: Odyssey G5"`).
  - **Disconnected (`STATE_UNAVAILABLE`):** Indicated whenever PC is unreachable or lacks audio sinks.
- **Stream Phone Audio to PC:** Route audio from apps like YouTube, Spotify, or media players directly to your laptop's built-in speakers or external monitor outputs.
- **Low-Latency Mode Switch:** Toggle between **Low Latency Mode** (~45ms buffer) for real-time video/gaming and **Standard Mode** (~110ms buffer) for rock-solid, crackle-free playback.
- **Audio Device Management:** Manage all PC audio sinks with customizable visibility toggles and auto-healing for dormant HDMI/DisplayPort outputs.
- **Smart App Name Badging:** Active output banners display human-friendly application names (e.g., `via Spotify` or `via YouTube`).

---

### 🔔 Bidirectional Notification Sync, 2FA Auto-Copy & Remote Actions
- **Desktop Alerts on Phone:** Linux desktop notifications (`org.freedesktop.Notifications`) instantly mirror to your Android device with clean app names, icons, and interactive action buttons.
- **Phone Notifications on Desktop (Unredacted):** Incoming Android alerts—including Android 15+ sensitive/redacted notifications and `MessagingStyle` threads—mirror to desktop via native `zbus` notifications with automatic privacy masking (`"•••••• (Locked)"`) when your workstation is locked.
- **Automated 2FA / OTP Auto-Copy:** `OtpAutoCopyFeature` detects incoming verification codes, copies them directly to your Wayland or X11 clipboard while unlocked, and raises a confirmation alert (toggleable via `singularity feature otp set_enabled`).
- **Remote Action Execution & Quick Reply:** Tap actions directly from notification popups (e.g., WhatsApp Reply, YouTube controls, Gmail Archive) or use the desktop inline reply prompt (`zenity`) or CLI to send replies straight to your phone.

---

### 🔍 Find My Phone (Emergency Siren)
- **Instant Terminal Locator:** Misplaced your phone under a couch cushion or in another room? Run `singularity find` to instantly trigger the siren.
- **DND & Silent Mode Override:** Rings the phone alarm at 100% volume regardless of silent mode, vibrate-only, or Do Not Disturb settings.
- **High-Visibility Visual Alert:** Displays a pulsing high-visibility alert screen on the phone with an interactive *"I Found My Phone"* button.
- **Two-Way Cancellation:** Silence the siren by tapping the button on your phone or by running `singularity find --stop` in the terminal.

---

### 📷 Continuity Camera (Phone as Webcam)
- **High-Definition Wireless Webcam:** Stream your phone’s high-resolution camera as a virtual Linux camera (`/dev/video*`), usable in Zoom, Discord, Google Meet, and OBS at smooth 60fps.
- **Granular CLI Control:** Switch lenses (`main`, `ultrawide`, `front`), adjust digital zoom (`0.65x` to `10.0x`), toggle the hardware torch/fill-light, and pipe phone audio to a virtual PipeWire microphone.
- **Power-Saving & Conflict Management:** Automatically turns off the phone screen during streaming to prevent overheating, and detects and handles conflicting loopback readers gracefully.

---

### 📋 Universal Clipboard Sync (Wayland & X11)
- **Instant Two-Way Synchronization:** Copy any text, URL, or code snippet on your Linux desktop, and it is instantly ready to paste on your phone—and vice-versa—across both **Wayland** (`wl-clipboard-rs`) and **X11** (`x11rb` XFixes/selection owner) with zero external clipboard binaries required.
- **Zero-Flicker Background Sync:** Operates transparently with echo suppression and lockscreen masking without interrupting your workflow.

---

### 📁 Remote File Browser & Media Streaming
- **Full PC Filesystem Navigation:** Browse your PC's entire storage from your phone with fast directory navigation, breadcrumbs, and search.
- **Zero-Download Media Streaming:** Stream high-definition videos (`.mp4`, `.mkv`, `.webm`) and music directly from your PC without waiting for downloads. Includes intuitive gesture controls for brightness, volume, and timeline scrubbing.
- **Image, Code & Document Previews:** View full-resolution photos with pinch-to-zoom, preview text/code files with syntax formatting, and open documents seamlessly.
- **Virtual Archive Browser:** Browse inside `.zip`, `.7z`, `.tar.gz`, and `.rar` archives as if they were regular folders, previewing files without extracting to disk.
- **Fast Resumable Downloads:** Transfer individual files or entire directory trees to your phone with automatic resume if the connection drops.
- **Biometric Root Protection:** Browsing sensitive system folders or toggling elevated mode requires phone fingerprint verification.

---

### 💾 Transparent Phone Storage on Your PC
- **Auto-Mounted Drive (`/mnt/phone` & `/mnt/root`):** As soon as your phone connects, its internal storage automatically appears at `/mnt/phone` on your Linux workstation via FUSE (`madbfs`). Devices with root access (`RootBridge`) also expose `/mnt/root`. Drag and drop files using Nautilus, Dolphin, Thunar, or Yazi.
- **Zero Phone Dependencies:** Requires no Termux setup or manually managed servers installed on your phone.

---

### ⚡ Remote Power Management
- **Full Power Lifecycle:** Lock your screen, put your PC to sleep, reboot, or shut down remotely from across the room.
- **Biometric Safeguard:** Destructive power actions (Shutdown and Reboot) require biometric confirmation on your phone to prevent accidental triggers.

---

### 🌐 Browser Tab Continuity
- **Send Desktop Tabs to Phone:** Push your active desktop browser tab to your phone with a single click via the browser extension or a terminal command (`singularity open-url <url>`). Links open cleanly in Chrome or your default Android browser.

---

### ✨ Tactile Material 3 Design
- **Polished Dark Aesthetic:** Designed with Catppuccin-themed styling to match modern Linux desktop aesthetics.
- **Universal Tactile Feedback:** Crisp haptic vibrations accompany every button press, slider drag, and gesture across the app.

---

## Command Line Interface (`singularity`)

Singularity provides a unified command line tool to inspect status, control devices, and trigger continuity actions:

| Command | Description |
| :--- | :--- |
| `singularity status` | Inspect daemon connection and individual feature statuses |
| `singularity find` | Locate phone by ringing at 100% volume (overriding DND) |
| `singularity find --stop` | Silence active phone siren |
| `singularity auth [-r <reason>]` | Trigger biometric fingerprint challenge on connected phone |
| `singularity camera start` | Start wireless webcam stream (`--lens`, `--fps`, `--no-mic`) |
| `singularity camera stop` | Stop active webcam stream |
| `singularity camera status` | Inspect webcam status, active device, and reader count |
| `singularity camera lens <name>` | Switch camera lens (`main`, `ultrawide`, `front`) |
| `singularity camera torch <on/off>` | Toggle hardware flash/fill-light |
| `singularity camera zoom <level>` | Set digital zoom level (e.g. `0.65`, `1.5`, `2.0`) |
| `singularity clip <text>` | Push text or URL to device clipboard |
| `singularity open-url <url>` | Open URL on connected Android device |
| `singularity mount [path]` | Mount phone storage to `/mnt/phone` (or custom path) via FUSE |
| `singularity unmount` | Unmount phone storage |
| `singularity notifications` | List active mirrored phone notifications |
| `singularity reply <id> <text>` | Send inline quick reply to notification |
| `singularity notification <subcmd>` | Dismiss, list, or trigger notification actions |
| `singularity call <answer\|end>` | Answer or end incoming phone calls |
| `singularity feature <name> <action> [json]` | Inspect or control pluggable features (e.g. `otp status`) |
| `singularity devices` | List detected, connected, and paired devices |
| `singularity use <serial>` | Switch active target device by serial or IP |
| `singularity pair <serial>` | Add device to trusted paired whitelist |
| `singularity unpair <serial>` | Remove device from trusted paired whitelist |
| `singularity remount [--rw\|--ro]` | Remount system partitions as read-write or read-only (root) |

---

## Supported Environments

| Platform / Subsystem | Status | Notes |
| :--- | :--- | :--- |
| **Arch Linux & Derivatives** *(Arch, EndeavourOS, CachyOS, Manjaro, Garuda, Artix)* | 🟢 **Primary / Verified** | Tested and validated on real hardware. Full setup automated via `./scripts/install.sh`. |
| **Fedora Linux & RHEL Family** *(Fedora, Nobara, Ultramarine, RHEL, Rocky, Alma)* | 🟡 **Supported (Preflight Tested)** | Automated setup handles RPM Fusion, `/usr/lib64/security`, SELinux (`use_fusefs_home_dirs`), and `firewalld` (`2829/udp`, `8920/tcp`). |
| **Debian / Ubuntu & Derivatives** *(Debian, Ubuntu, Mint, Pop!_OS, KDE Neon, Zorin, Kali)* | 🟡 **Supported (Preflight Tested)** | Automated setup handles multiarch PAM directories (`/lib/<triplet>/security`), `fdfind` → `fd`, and `rustup` bootstrap (`rustc < 1.80`). |
| **Wayland & X11 Compositors / WMs** | 🟢 **Universal `DisplayBackend`** | Native **Wayland** (`wl-clipboard-rs`, `wtype`, Hyprland socket2) and **X11** (`x11rb` XFixes clipboard, DPMS wake, ScreenSaver, `i3lock`/`slock`/`xsecurelock`). Edge cases (such as GNOME Wayland blocking `wlr-data-control`) trigger clear installer warnings. |
| **Android Device** | 🟢 **Android 11+ (API 30+)** | Tested on Android 16 (Evolution X). Works unrooted (`AppBridge` + `ShellBridge`); root (KernelSU/Magisk) is optional for `/mnt/root` and kernel charge limits. |

*Note: Non-Arch/Debian/Fedora distributions (e.g., Alpine, NixOS, Void) are rejected cleanly with a clear unsupported-distro message (you can force a family via `--distro arch|debian|fedora` or preview checks with `--dry-run`).*

---

## System Dependencies

Thanks to pure-Rust desktop integrations (`wl-clipboard-rs`, `x11rb`, `zbus`, and `/proc` inspection), Singularity no longer depends on `wl-clipboard`, `xclip`, `xset`, `which`, `pgrep`, `pkill`, `fuser`, `busctl`, `notify-send`, `loginctl`, or `systemctl` binaries at runtime.

The universal installer (`./scripts/install.sh`) installs and configures remaining host dependencies automatically:

| Category | Arch Linux | Debian / Ubuntu | Fedora Linux | Purpose |
| :--- | :--- | :--- | :--- | :--- |
| **Android Transport** | `android-tools`, `curl` | `adb`, `curl` | `android-tools`, `curl` | Persistent ADB transport (`:5555`), reverse tunnels (`:8920`), APK download |
| **Core Build & PAM** | `base-devel`, `rust`, `pam` | `build-essential`, `pkg-config`, `libpam0g-dev`, `libssl-dev`, `rustup` (`>=1.80`) | `rust`, `cargo`, `gcc`, `gcc-c++`, `clang`, `make`, `pam-devel`, `openssl-devel` | Compiling daemon/CLI and `pam_singularity.so` |
| **Audio Routing** | `pipewire`, `wireplumber`, `libpulse` | `pipewire`, `wireplumber`, `pulseaudio-utils` | `pipewire`, `wireplumber`, `pulseaudio-utils` | Live audio capture, sink routing (`pactl`), latency presets |
| **Display & Clipboard** | Built-in (`wl-clipboard-rs`, `x11rb`) | Built-in (`wl-clipboard-rs`, `x11rb`) | Built-in (`wl-clipboard-rs`, `x11rb`) | Pure-Rust Wayland (`wlr-data-control`) & X11 (`XFixes`/`DPMS`/`ScreenSaver`) backends |
| **Storage, Search & UI** | `madbfs`, `fuse3`, `ripgrep`, `fd`, `7zip`, `ffmpeg`, `zenity` | `madbfs`, `fuse3`, `libfuse3-dev`, `ripgrep`, `fd-find`, `7zip` / `p7zip-full`, `ffmpeg`, `zenity` | `madbfs`, `fuse3`, `fuse3-devel`, `ripgrep`, `fd-find`, `7zip`, `ffmpeg`, `zenity` | `/mnt/phone` FUSE mount, fast search, archives, thumbnails, notification replies |
| **Video & Camera** | `scrcpy`, `v4l2loopback-dkms` | `scrcpy`, `v4l2loopback-dkms` | `scrcpy`, `akmod-v4l2loopback` *(RPM Fusion)* | High-throughput mirroring highway and Continuity Camera (`/dev/video*`) |
| **Security & Lockers** | `systemd`, `polkit` + `hyprlock`/`dms`/`caelestia`/`i3lock` | `systemd`, `polkit` + locker of choice | `systemd`, `polkit`, `policycoreutils-python-utils` | Session tracking, SELinux FUSE booleans, and lock integration |

*Note: DankMaterialShell (`dms`) and Caelestia (`caelestia`) are strictly optional; if using DMS, pass `--dms` (and optionally `--dms-focus-patch`) to configure its lockscreen PAM integration. Building the Android APK from source (`--build-apk`) additionally requires OpenJDK 21 and the Android SDK.*

---

## Quick Start

### 1. Universal Linux Setup (`Arch`, `Debian/Ubuntu`, `Fedora`)

Clone the repository and run the universal modular installer (`scripts/install.sh`):

```bash
git clone https://github.com/kanha321/Singularity.git
cd Singularity

# Preview system detection & compatibility warnings without changing anything:
./scripts/install.sh --dry-run

# Run full automated setup (auto-detects Arch, Debian/Ubuntu, or Fedora):
./scripts/install.sh --all
```

Run individual phases anytime as needed:

```bash
./scripts/install.sh --deps       # Distro packages + madbfs
./scripts/install.sh --host       # Build daemon/CLI, systemd service, storage, NM & Polkit camera
./scripts/install.sh --security   # Fedora firewalld + SELinux + dispatcher rules
./scripts/install.sh --pam        # Compile & install pam_singularity.so + sudo/locker configs
./scripts/install.sh --dms        # Configure DankMaterialShell PAM (add --dms-focus-patch if needed)
./scripts/install.sh --android    # Deploy companion APK & grant ADB permissions
./scripts/install.sh --verify     # Run installation health checks
```

<details>
<summary>Modular Installer Directory Structure (<code>scripts/</code>)</summary>

```text
scripts/
├── install.sh                   # Universal entrypoint: system profile detection & dispatch
├── common/
│   ├── lib/                     # Shared logging, sysinfo detection, idempotent PAM AWK helpers
│   ├── host/                    # Desktop build, systemd unit, storage mounts, NM & Polkit camera
│   ├── pam/                     # Shared PAM build, sudo hook, and DMS QML configuration
│   ├── android/                 # ADB target selection, Gradle APK build, APK deploy & permissions
│   ├── preflight.sh             # Distro/DE/pipewire/FUSE/v4l2loopback compatibility warnings
│   └── verify.sh                # Post-install binary, PAM, and systemd health verification
├── arch/                        # pacman dependencies, AUR/cargo madbfs, /usr/lib/security PAM
├── debian/                      # apt dependencies, rustup (>=1.80) bootstrap, multiarch PAM
└── fedora/                      # RPM Fusion, dnf packages, /usr/lib64/security PAM, SELinux & firewalld
```

</details>

---

### 2. Android Companion App (`v2.0.0`)

The installer automatically fetches the pre-built companion APK from [GitHub Releases (`v2.0.0`)](https://github.com/kanha321/Singularity/releases/tag/v2.0.0) and installs it directly to your connected phone. **No Java or Android SDK is required to install or use Singularity.**

If you are developing or wish to build the Android app from source:

```bash
# Via universal installer:
./scripts/install.sh --android --build-apk

# Or directly with Gradle (requires JDK 21 and Android SDK):
cd android
./gradlew assembleDebug
adb install -r app/build/outputs/apk/debug/app-debug.apk
```

Open **Singularity** on your phone, ensure Wireless Debugging or USB debugging is enabled, and your PC will pair automatically.

---

## Architecture Overview

Singularity enforces strict one-way crate boundaries (`singularity-core` → `singularity-protocol` → `singularity-client` → `{singularity-daemon, singularity-cli, pam-singularity}`):

```text
┌────────────────────────────────────────────────────────────────┐
│                       Android Companion                        │
│      Jetpack Compose UI • ExoPlayer • BiometricPrompt (TEE)    │
│    Hardware Keystore (StrongBox/ECDSA) • QS Audio Route Tile   │
└───────────────────────────────┬────────────────────────────────┘
                                │
                 Authenticated ADB / TCP Link
             Challenge-Response Bus & HTTP :8920
                                │
┌───────────────────────────────▼────────────────────────────────┐
│                  Singularity Desktop Daemon                    │
│       Tokio Async Engine • DeviceBridge (Root/Shell/App)       │
│     DisplayBackend (Wayland / X11) • PipeWire Audio Router     │
│      Pure-Rust zbus D-Bus & /proc • HTTP Streaming Server      │
└───────────────┬───────────────────────────────┬────────────────┘
                │                               │
┌───────────────▼─────────────┐   ┌─────────────▼────────────────┐
│   Linux System & Security   │   │   Display & Shell Adapters   │
│ pam_singularity • FUSE/7z   │   │  Wayland (wl-clipboard-rs)   │
│ systemd • NetworkManager    │   │  X11 (x11rb XFixes / DPMS)   │
│ SELinux & firewalld hooks   │   │  Caelestia/DMS/Hyprlock/X11  │
└─────────────────────────────┘   └──────────────────────────────┘
```

- **Universal Core (`singularity-core`):** Domain bridges (`RootBridge`, `ShellBridge`, `AppBridge`), pluggable `Feature` registry, clipboard/OTP pipeline, and HTTP file/archive streaming are completely decoupled from display servers and child processes.
- **Swappable Display & Shell Backends (`DisplayBackend` & `ShellAdapter`):** `singularity-daemon` automatically selects `WaylandBackend` or `X11Backend` (override with `--display wayland|x11`) and dispatches lock/inhibit operations through priority-ordered `ShellAdapter`s (`caelestia`, `dms`, `hyprlock`, `x11`, `logind`, override with `--shell`).
- **One-Command Multi-Distro Setup:** `./scripts/install.sh` cleanly separates distro package managers, PAM multiarch directories, and security subsystems (`SELinux`, `firewalld`) into isolated, single-responsibility shell scripts.

---

## Roadmap & Planned Features

- 📞 **Desktop Telephony:** View incoming cellular call alerts, answer/reject calls, and reply to SMS directly from your desktop.
- 🖥️ **Virtual Display Expansion:** Headless virtual display mirroring to expand your Linux desktop onto your phone screen.

---

## License

This project is licensed under the [MIT License](LICENSE) or Apache 2.0.
