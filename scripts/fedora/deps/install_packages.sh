#!/usr/bin/env bash
# Installs core build toolchain and runtime dependencies on Fedora via dnf.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=../../common/lib/log.sh
source "${SCRIPT_DIR}/../../common/lib/log.sh"

if ! command -v dnf &>/dev/null; then
    log_error "dnf not found; cannot install Fedora packages."
    exit 1
fi

log_step "Installing Fedora Dependencies (dnf)..."
core_pkgs=(
    cargo rust gcc gcc-c++ clang make pam-devel openssl-devel fuse3-devel pkgconf-pkg-config
    android-tools systemd polkit ripgrep fd-find 7zip fuse3 curl
    pipewire wireplumber pulseaudio-utils ffmpeg zenity
    policycoreutils-python-utils
)
sudo dnf install -y "${core_pkgs[@]}"

# Optional multimedia/camera packages from RPM Fusion
sudo dnf install -y scrcpy || log_warn "scrcpy package not found in active dnf repos (camera/audio streaming unavailable)."
sudo dnf install -y akmod-v4l2loopback || log_warn "akmod-v4l2loopback unavailable; Continuity Camera requires v4l2loopback."

mkdir -p "${USER_HOME}/.local/bin"
if ! command -v fd &>/dev/null && command -v fdfind &>/dev/null; then
    ln -sf "$(command -v fdfind)" "${USER_HOME}/.local/bin/fd"
    log_success "Linked fdfind -> ${USER_HOME}/.local/bin/fd."
fi

log_success "Fedora system packages installed."
