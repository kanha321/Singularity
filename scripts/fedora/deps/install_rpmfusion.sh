#!/usr/bin/env bash
# Enables RPM Fusion Free and Nonfree repositories on Fedora (required for ffmpeg/scrcpy/v4l2loopback).

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=../../common/lib/log.sh
source "${SCRIPT_DIR}/../../common/lib/log.sh"

if ! command -v dnf &>/dev/null || ! command -v rpm &>/dev/null; then
    log_error "dnf or rpm not found; cannot configure RPM Fusion."
    exit 1
fi

log_step "Enabling RPM Fusion Free & Nonfree Repositories..."
fedora_ver="$(rpm -E %fedora)"
sudo dnf install -y \
    "https://mirrors.rpmfusion.org/free/fedora/rpmfusion-free-release-${fedora_ver}.noarch.rpm" \
    "https://mirrors.rpmfusion.org/nonfree/fedora/rpmfusion-nonfree-release-${fedora_ver}.noarch.rpm" \
    || log_warn "RPM Fusion repo install returned non-zero (may already be configured)."
log_success "RPM Fusion check complete."
