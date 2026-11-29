#!/usr/bin/env bash
# Installs and enables the systemd --user service for singularity-daemon.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=../lib/log.sh
source "${SCRIPT_DIR}/../lib/log.sh"

if [ "${HAS_SYSTEMD_USER:-true}" != true ] || ! command -v systemctl &>/dev/null; then
    log_warn "systemd --user is unavailable; skipping systemd user unit installation."
    log_info "Run manually in your session: ${USER_HOME}/.local/bin/singularity-daemon"
    exit 0
fi

log_step "Installing systemd --user service..."
local_unit_dir="${USER_HOME}/.config/systemd/user"
mkdir -p "${local_unit_dir}"
cp "${DESKTOP_DIR}/src/singularity-daemon/singularity-daemon.service" "${local_unit_dir}/singularity-daemon.service"

systemctl --user daemon-reload
systemctl --user enable --now singularity-daemon.service
systemctl --user restart singularity-daemon.service
log_success "singularity-daemon.service enabled and running."
