#!/usr/bin/env bash
# Creates FUSE phone storage mount directories and enables user_allow_other in /etc/fuse.conf.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=../lib/log.sh
source "${SCRIPT_DIR}/../lib/log.sh"

log_step "Configuring Transparent FUSE Mount Points..."
sudo mkdir -p /mnt/phone /mnt/root
sudo chown "${CURRENT_USER}:${CURRENT_USER}" /mnt/phone /mnt/root
log_success "Created /mnt/phone and /mnt/root owned by ${CURRENT_USER}."

if [ -f /etc/fuse.conf ] && grep -q '^#user_allow_other' /etc/fuse.conf; then
    log_info "Enabling user_allow_other in /etc/fuse.conf..."
    sudo sed -i 's/^#user_allow_other/user_allow_other/' /etc/fuse.conf
    log_success "Updated /etc/fuse.conf."
fi
