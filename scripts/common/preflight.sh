#!/usr/bin/env bash
# Displays collected host environment facts and warns cleanly about unsupported edge cases.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=lib/log.sh
source "${SCRIPT_DIR}/lib/log.sh"

log_step "Detected System Profile"
log_info "Distro:         ${DISTRO_PRETTY:-unknown} (family: ${BOLD}${DISTRO_FAMILY:-unknown}${NC}, ${HOST_ARCH:-unknown})"
log_info "Display/DE:     ${DISPLAY_SERVER:-unknown} (${DESKTOP_ENV:-unknown})"
log_info "PAM Target Dir: ${PAM_LIB_DIR:-unknown}"

warn_count=0

if [ "${DISPLAY_SERVER:-}" = "wayland" ] && [[ "${DESKTOP_ENV,,}" == *"gnome"* ]]; then
    log_warn "GNOME Wayland blocks background clipboard protocols (wlr-data-control / ext-data-control)."
    log_warn "All other features work, but clipboard sync requires KDE/wlroots Wayland or GNOME on X11."
    warn_count=$((warn_count + 1))
fi

if [ "${DISPLAY_SERVER:-}" = "x11" ]; then
    log_warn "X11 backend active: uses native x11rb clipboard/DPMS/ScreenSaver support."
    log_warn "X11 support is new; if using standalone lockers like slock, configure PAM explicitly."
    warn_count=$((warn_count + 1))
elif [ "${DISPLAY_SERVER:-}" = "headless" ]; then
    log_warn "No active Wayland or X11 display detected (clipboard/locker features idle until graphical login)."
    warn_count=$((warn_count + 1))
fi

if [ "${HAS_LOGIND:-false}" != true ]; then
    log_warn "org.freedesktop.login1 (systemd-logind/elogind) not active: session lock/power D-Bus actions unavailable."
    warn_count=$((warn_count + 1))
fi

if [ "${HAS_SYSTEMD_USER:-false}" != true ]; then
    log_warn "systemd --user session bus not reachable: background service auto-start may require manual launch."
    warn_count=$((warn_count + 1))
fi

if [ "${HAS_PACTL_JSON:-false}" != true ]; then
    log_warn "pactl JSON output unavailable (requires PipeWire-Pulse or PulseAudio >= 16.0); audio routing disabled."
    warn_count=$((warn_count + 1))
fi

if [ "${HAS_FUSE_DEV:-false}" != true ]; then
    log_warn "/dev/fuse missing (e.g. unprivileged container); transparent phone storage mounting disabled."
    warn_count=$((warn_count + 1))
fi

if [ "${HAS_V4L2_MOD:-false}" != true ]; then
    log_warn "v4l2loopback kernel module not detected yet (Continuity Camera needs v4l2loopback)."
    warn_count=$((warn_count + 1))
fi

if [ -d /dev/input ] && ! id -nG "${CURRENT_USER}" 2>/dev/null | grep -qw input && [ "${USER_UID}" != "0" ]; then
    if ! ls /dev/input/event* >/dev/null 2>&1; then
        log_warn "User '${CURRENT_USER}' lacks /dev/input read access (run 'sudo usermod -aG input ${CURRENT_USER}' + re-login for hardware idle/cancel detection)."
        warn_count=$((warn_count + 1))
    fi
fi

if command -v rustc &>/dev/null; then
    rustc_ver="$(rustc --version | awk '{print $2}')"
    rustc_minor="$(echo "${rustc_ver}" | cut -d. -f2)"
    if [ -n "${rustc_minor}" ] && [ "${rustc_minor}" -lt 80 ] 2>/dev/null; then
        log_warn "Detected rustc ${rustc_ver} (< 1.80). Distro rust packages on older Debian/Ubuntu may fail; rustup is recommended."
        warn_count=$((warn_count + 1))
    fi
fi

if [ "${warn_count}" -eq 0 ]; then
    log_success "All desktop environment capabilities detected cleanly!"
fi
