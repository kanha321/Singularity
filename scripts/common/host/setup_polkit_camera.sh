#!/usr/bin/env bash
# Installs the privileged v4l2loopback reload helper and Polkit action for Continuity Camera.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=../lib/log.sh
source "${SCRIPT_DIR}/../lib/log.sh"

policy_src="${WORKSPACE_ROOT}/resources/polkit/com.kanhaji.singularity.camera.policy"
if [ ! -f "${policy_src}" ]; then
    log_info "Polkit policy missing; skipping camera Polkit helper."
    exit 0
fi

log_step "Installing Continuity Camera Polkit Helper..."
sudo mkdir -p /usr/lib/singularity /usr/share/polkit-1/actions
sudo tee /usr/lib/singularity/reload-v4l2loopback >/dev/null <<'EOF'
#!/bin/sh
set -e
if grep -q '^v4l2loopback ' /proc/modules; then
    modprobe -r v4l2loopback || exit 1
fi
exec modprobe v4l2loopback video_nr=10 card_label="Singularity Camera" exclusive_caps=1
EOF
sudo chmod 755 /usr/lib/singularity/reload-v4l2loopback
sudo install -m 644 "${policy_src}" /usr/share/polkit-1/actions/com.kanhaji.singularity.camera.policy
log_success "Installed /usr/lib/singularity/reload-v4l2loopback and Polkit action."
