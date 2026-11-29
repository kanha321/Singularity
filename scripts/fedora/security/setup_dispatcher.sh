#!/usr/bin/env bash
# Enables NetworkManager-dispatcher.service on Fedora (disabled by default).

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=../../common/lib/log.sh
source "${SCRIPT_DIR}/../../common/lib/log.sh"

if ! command -v systemctl &>/dev/null || ! systemctl list-unit-files NetworkManager-dispatcher.service &>/dev/null; then
    log_info "NetworkManager-dispatcher.service not present; skipping."
    exit 0
fi

log_step "Enabling NetworkManager-dispatcher.service (Fedora)..."
sudo systemctl enable --now NetworkManager-dispatcher.service 2>/dev/null || \
    log_warn "Could not enable NetworkManager-dispatcher.service."
log_success "NetworkManager-dispatcher.service active."
