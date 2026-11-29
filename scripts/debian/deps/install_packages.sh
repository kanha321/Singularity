#!/usr/bin/env bash
# Installs core build toolchain, runtime tools, and modern Rust (>=1.80) on Debian/Ubuntu.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=../../common/lib/log.sh
source "${SCRIPT_DIR}/../../common/lib/log.sh"

if ! command -v apt-get &>/dev/null; then
    log_error "apt-get not found; cannot install Debian/Ubuntu packages."
    exit 1
fi

log_step "Installing Debian/Ubuntu Dependencies (apt)..."
sudo apt-get update -y

base_pkgs=(
    build-essential pkg-config libpam0g-dev libssl-dev curl
    adb fuse3 libfuse3-dev ripgrep fd-find ffmpeg scrcpy zenity
    pipewire wireplumber pulseaudio-utils
)
sudo apt-get install -y "${base_pkgs[@]}"

if ! command -v 7z &>/dev/null; then
    sudo apt-get install -y 7zip 2>/dev/null || sudo apt-get install -y p7zip-full || \
        log_warn "Neither 7zip nor p7zip-full could be installed (virtual archive browsing disabled)."
fi

mkdir -p "${USER_HOME}/.local/bin"
if ! command -v fd &>/dev/null && command -v fdfind &>/dev/null; then
    ln -sf "$(command -v fdfind)" "${USER_HOME}/.local/bin/fd"
    log_success "Linked fdfind -> ${USER_HOME}/.local/bin/fd."
fi

if ! sudo apt-get install -y v4l2loopback-dkms 2>/dev/null; then
    log_warn "v4l2loopback-dkms unavailable or failed; Continuity Camera requires v4l2loopback."
fi

need_rustup=false
if ! command -v cargo &>/dev/null || ! command -v rustc &>/dev/null; then
    need_rustup=true
else
    rustc_minor="$(rustc --version | awk '{print $2}' | cut -d. -f2)"
    if [ -n "${rustc_minor}" ] && [ "${rustc_minor}" -lt 80 ] 2>/dev/null; then
        log_warn "System rustc $(rustc --version | awk '{print $2}') is older than required 1.80; installing rustup..."
        need_rustup=true
    fi
fi

if [ "${need_rustup}" = true ]; then
    log_info "Installing latest stable Rust via rustup..."
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain stable
    # shellcheck disable=SC1091
    [ -f "${USER_HOME}/.cargo/env" ] && source "${USER_HOME}/.cargo/env"
fi

log_success "Debian/Ubuntu dependencies installed."
