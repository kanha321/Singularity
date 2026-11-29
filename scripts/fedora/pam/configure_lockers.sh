#!/usr/bin/env bash
# Configures Fedora screen locker PAM stacks (hyprlock, swaylock, i3lock, optional greeter).

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=../../common/lib/log.sh
source "${SCRIPT_DIR}/../../common/lib/log.sh"
# shellcheck source=../../common/lib/pam_utils.sh
source "${SCRIPT_DIR}/../../common/lib/pam_utils.sh"

log_step "Configuring Fedora Screen Locker PAM Stacks..."

if command -v hyprlock &>/dev/null || [ -f /etc/pam.d/hyprlock ]; then
    pam_ensure_locker_file /etc/pam.d/hyprlock "system-auth"
    log_success "Configured /etc/pam.d/hyprlock."
fi

if command -v swaylock &>/dev/null || [ -f /etc/pam.d/swaylock ]; then
    pam_ensure_locker_file /etc/pam.d/swaylock "system-auth"
    log_success "Configured /etc/pam.d/swaylock."
fi

if [ -f /etc/pam.d/i3lock ]; then
    pam_insert_after_header /etc/pam.d/i3lock "auth        sufficient    pam_singularity.so"
    log_success "Configured /etc/pam.d/i3lock."
fi

if [ "${GREETER_FPRINT_SYMLINK:-false}" = true ] && command -v dms-greeter &>/dev/null; then
    fprint_path="${PAM_LIB_DIR:-/usr/lib64/security}/pam_fprintd.so"
    if [ -f "${fprint_path}" ] && [ ! -L "${fprint_path}" ]; then
        sudo mv "${fprint_path}" "${fprint_path}.orig"
    fi
    sudo ln -sf "${PAM_LIB_DIR:-/usr/lib64/security}/pam_singularity.so" "${fprint_path}"
    dms-greeter sync -a -y || true
    log_success "Linked dms-greeter pam_fprintd.so -> pam_singularity.so."
fi
