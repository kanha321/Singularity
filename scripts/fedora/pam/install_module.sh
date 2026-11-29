#!/usr/bin/env bash
# Installs libpam_singularity.so into /usr/lib64/security and restores SELinux context on Fedora.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=../../common/lib/log.sh
source "${SCRIPT_DIR}/../../common/lib/log.sh"

target_dir="${PAM_LIB_DIR:-/usr/lib64/security}"
log_step "Installing PAM module to ${target_dir}/pam_singularity.so..."

sudo mkdir -p "${target_dir}"
sudo install -m 755 "${TARGET_RELEASE}/libpam_singularity.so" "${target_dir}/pam_singularity.so"

if command -v restorecon &>/dev/null; then
    sudo restorecon -v "${target_dir}/pam_singularity.so" 2>/dev/null || true
fi
log_success "Installed ${target_dir}/pam_singularity.so."
