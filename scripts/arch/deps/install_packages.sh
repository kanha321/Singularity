#!/usr/bin/env bash
# Installs core build toolchain and runtime dependencies on Arch Linux via pacman.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=../../common/lib/log.sh
source "${SCRIPT_DIR}/../../common/lib/log.sh"

log_step "Installing Arch Linux Dependencies (pacman)..."
if ! command -v pacman &>/dev/null; then
    log_error "pacman not found; cannot install Arch packages."
    exit 1
fi

core_pkgs=(
    base-devel rust pam android-tools curl fuse3
    pipewire wireplumber libpulse
    ripgrep fd 7zip ffmpeg scrcpy zenity
)

sudo pacman -S --needed --noconfirm "${core_pkgs[@]}"

# Optional out-of-tree webcam kernel module (skip failure on custom/container kernels)
if ! pacman -Qi v4l2loopback-dkms &>/dev/null; then
    log_info "Attempting optional v4l2loopback-dkms install for Continuity Camera..."
    sudo pacman -S --needed --noconfirm v4l2loopback-dkms || \
        log_warn "v4l2loopback-dkms skipped/failed (ensure matching linux-headers are installed for Continuity Camera)."
fi

log_success "Arch system packages installed."
