#!/usr/bin/env bash
# Installs madbfs for rootless Android FUSE storage mounting on Arch Linux (AUR or cargo).

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=../../common/lib/log.sh
source "${SCRIPT_DIR}/../../common/lib/log.sh"

if command -v madbfs &>/dev/null; then
    log_success "madbfs already installed ($(command -v madbfs))."
    exit 0
fi

log_step "Installing madbfs (Arch)..."
if command -v yay &>/dev/null; then
    yay -S --needed --noconfirm madbfs-bin && exit 0
elif command -v paru &>/dev/null; then
    paru -S --needed --noconfirm madbfs-bin && exit 0
fi

log_info "No AUR helper succeeded/found; installing madbfs via cargo into ${USER_HOME}/.local..."
cargo install madbfs --root "${USER_HOME}/.local" || \
    log_warn "madbfs install failed; phone storage auto-mount will be unavailable until madbfs is installed."
