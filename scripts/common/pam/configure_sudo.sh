#!/usr/bin/env bash
# Configures /etc/pam.d/sudo to invoke pam_singularity.so before password authentication.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=../lib/log.sh
source "${SCRIPT_DIR}/../lib/log.sh"
# shellcheck source=../lib/pam_utils.sh
source "${SCRIPT_DIR}/../lib/pam_utils.sh"

sudo_pam="/etc/pam.d/sudo"
if [ ! -f "${sudo_pam}" ]; then
    log_warn "${sudo_pam} not found; skipping sudo PAM configuration."
    exit 0
fi

if grep -qF "pam_singularity.so" "${sudo_pam}" 2>/dev/null; then
    log_success "pam_singularity.so already configured in ${sudo_pam}."
    exit 0
fi

log_step "Configuring sudo biometric PAM..."
pam_insert_after_header "${sudo_pam}" "auth        sufficient    pam_singularity.so"
log_success "Configured pam_singularity.so in ${sudo_pam}."
