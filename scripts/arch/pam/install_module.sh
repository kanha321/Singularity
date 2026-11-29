#!/usr/bin/env bash
# Safely installs libpam_singularity.so into Arch Linux's /usr/lib/security/pam_singularity.so.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=../../common/lib/log.sh
source "${SCRIPT_DIR}/../../common/lib/log.sh"

target_dir="${PAM_LIB_DIR:-/usr/lib/security}"
log_step "Installing PAM module to ${target_dir}/pam_singularity.so..."

sudo mkdir -p "${target_dir}"
# install unlinks existing inode safely before writing so active processes never crash
sudo install -m 755 "${TARGET_RELEASE}/libpam_singularity.so" "${target_dir}/pam_singularity.so"
log_success "Installed ${target_dir}/pam_singularity.so."
