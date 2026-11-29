#!/usr/bin/env bash
# Configures Debian/Ubuntu screen locker PAM files using `@include common-auth`.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=../../common/lib/log.sh
source "${SCRIPT_DIR}/../../common/lib/log.sh"
# shellcheck source=../../common/lib/pam_utils.sh
source "${SCRIPT_DIR}/../../common/lib/pam_utils.sh"

log_step "Configuring Debian/Ubuntu Screen Locker PAM Stacks..."

for locker in hyprlock swaylock; do
    if command -v "${locker}" &>/dev/null || [ -f "/etc/pam.d/${locker}" ]; then
        pam_ensure_locker_file "/etc/pam.d/${locker}" "common-auth"
        log_success "Configured /etc/pam.d/${locker}."
    fi
done

for svc in i3lock xscreensaver cinnamon-screensaver xfce4-screensaver mate-screensaver; do
    if [ -f "/etc/pam.d/${svc}" ]; then
        pam_insert_after_header "/etc/pam.d/${svc}" "auth        sufficient    pam_singularity.so"
        log_success "Configured /etc/pam.d/${svc}."
    fi
done
