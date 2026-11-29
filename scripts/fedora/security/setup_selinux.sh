#!/usr/bin/env bash
# Configures SELinux FUSE booleans on Fedora hosts when SELinux is active.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=../../common/lib/log.sh
source "${SCRIPT_DIR}/../../common/lib/log.sh"

if ! command -v getenforce &>/dev/null || [ "$(getenforce 2>/dev/null || echo Disabled)" = "Disabled" ]; then
    log_info "SELinux disabled or absent; skipping SELinux configuration."
    exit 0
fi

log_step "Configuring SELinux Booleans for FUSE Storage..."
sudo setsebool -P use_fusefs_home_dirs 1 2>/dev/null || \
    log_warn "Failed to set SELinux boolean use_fusefs_home_dirs."
log_success "SELinux policy check complete."
