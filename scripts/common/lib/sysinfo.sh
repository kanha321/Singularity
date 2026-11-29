#!/usr/bin/env bash
# System inspection utilities exporting detected distro, display server, audio, init, and kernel facts.

detect_distro_family_from_os_release() {
    local id_val="${1,,}"
    local id_like_val="${2,,}"

    case "${id_val}" in
        arch|endeavouros|manjaro|cachyos|garuda|artix) echo "arch"; return 0 ;;
        fedora|nobara|ultramarine|rhel|centos|rocky|almalinux) echo "fedora"; return 0 ;;
        debian|ubuntu|linuxmint|pop|neon|zorin|elementary|kali) echo "debian"; return 0 ;;
    esac

    if [[ " ${id_like_val} " == *" arch "* ]]; then echo "arch"; return 0; fi
    if [[ " ${id_like_val} " == *" fedora "* ]] || [[ " ${id_like_val} " == *" rhel "* ]]; then echo "fedora"; return 0; fi
    if [[ " ${id_like_val} " == *" debian "* ]] || [[ " ${id_like_val} " == *" ubuntu "* ]]; then echo "debian"; return 0; fi
    echo "unknown"
}

detect_display_server() {
    if [ -n "${XDG_SESSION_TYPE:-}" ]; then
        case "${XDG_SESSION_TYPE,,}" in
            wayland) echo "wayland"; return 0 ;;
            x11) echo "x11"; return 0 ;;
        esac
    fi
    if [ -n "${WAYLAND_DISPLAY:-}" ]; then
        echo "wayland"
    elif [ -n "${DISPLAY:-}" ]; then
        echo "x11"
    else
        echo "headless"
    fi
}

detect_pam_lib_dir() {
    local family="$1"
    case "${family}" in
        arch) echo "/usr/lib/security" ;;
        fedora) echo "/usr/lib64/security" ;;
        debian)
            local triplet=""
            if command -v gcc &>/dev/null; then
                triplet="$(gcc -print-multiarch 2>/dev/null || true)"
            fi
            if [ -n "${triplet}" ] && [ -d "/lib/${triplet}/security" ]; then
                echo "/lib/${triplet}/security"
            elif [ -n "${triplet}" ] && [ -d "/usr/lib/${triplet}/security" ]; then
                echo "/usr/lib/${triplet}/security"
            elif [ -d "/lib/x86_64-linux-gnu/security" ]; then
                echo "/lib/x86_64-linux-gnu/security"
            elif [ -d "/lib/aarch64-linux-gnu/security" ]; then
                echo "/lib/aarch64-linux-gnu/security"
            else
                echo "/lib/security"
            fi
            ;;
        *) echo "/lib/security" ;;
    esac
}

collect_system_info() {
    local os_id="" os_like="" os_pretty="Linux"
    if [ -r /etc/os-release ]; then
        # shellcheck disable=SC1091
        source /etc/os-release
        os_id="${ID:-}"
        os_like="${ID_LIKE:-}"
        os_pretty="${PRETTY_NAME:-${ID:-Linux}}"
    fi

    if [ -n "${OVERRIDE_DISTRO:-}" ]; then
        DISTRO_FAMILY="${OVERRIDE_DISTRO}"
    else
        DISTRO_FAMILY="$(detect_distro_family_from_os_release "${os_id}" "${os_like}")"
    fi

    DISTRO_PRETTY="${os_pretty}"
    HOST_ARCH="$(uname -m)"
    DISPLAY_SERVER="$(detect_display_server)"
    DESKTOP_ENV="${XDG_CURRENT_DESKTOP:-unknown}"
    PAM_LIB_DIR="$(detect_pam_lib_dir "${DISTRO_FAMILY}")"

    HAS_SYSTEMD_USER=false
    if systemctl --user show-environment &>/dev/null; then
        HAS_SYSTEMD_USER=true
    fi

    HAS_LOGIND=false
    if command -v busctl &>/dev/null && busctl status org.freedesktop.login1 &>/dev/null; then
        HAS_LOGIND=true
    elif [ -d /run/systemd/seats ]; then
        HAS_LOGIND=true
    fi

    HAS_PACTL_JSON=false
    if command -v pactl &>/dev/null && pactl -f json list sinks &>/dev/null; then
        HAS_PACTL_JSON=true
    fi

    HAS_FUSE_DEV=false
    [ -c /dev/fuse ] && HAS_FUSE_DEV=true

    HAS_V4L2_MOD=false
    if modinfo v4l2loopback &>/dev/null || grep -q '^v4l2loopback ' /proc/modules 2>/dev/null; then
        HAS_V4L2_MOD=true
    fi

    export DISTRO_FAMILY DISTRO_PRETTY HOST_ARCH DISPLAY_SERVER DESKTOP_ENV PAM_LIB_DIR
    export HAS_SYSTEMD_USER HAS_LOGIND HAS_PACTL_JSON HAS_FUSE_DEV HAS_V4L2_MOD
}
