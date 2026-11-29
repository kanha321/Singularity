#!/usr/bin/env bash
# Installs libpam_singularity.so into Debian/Ubuntu's multiarch PAM security directory.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=../../common/lib/log.sh
source "${SCRIPT_DIR}/../../common/lib/log.sh"

target_dir="${PAM_LIB_DIR:-/lib/x86_64-linux-gnu/security}"
log_step "Installing PAM module to ${target_dir}/pam_singularity.so..."

sudo mkdir -p "${target_dir}"
sudo install -m 755 "${TARGET_RELEASE}/libpam_singularity.so" "${target_dir}/pam_singularity.so"
log_success "Installed ${target_dir}/pam_singularity.so."
