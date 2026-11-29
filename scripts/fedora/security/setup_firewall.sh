#!/usr/bin/env bash
# Opens Singularity UDP discovery (2829) and HTTP file streaming (8920) ports in firewalld.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=../../common/lib/log.sh
source "${SCRIPT_DIR}/../../common/lib/log.sh"

if ! command -v firewall-cmd &>/dev/null || ! systemctl is-active --quiet firewalld 2>/dev/null; then
    log_info "firewalld inactive or absent; skipping firewall rule setup."
    exit 0
fi

log_step "Configuring firewalld Ports (2829/udp, 8920/tcp)..."
sudo firewall-cmd --add-port=2829/udp --permanent >/dev/null 2>&1 || true
sudo firewall-cmd --add-port=8920/tcp --permanent >/dev/null 2>&1 || true
sudo firewall-cmd --reload >/dev/null 2>&1 || true
log_success "firewalld ports configured."
