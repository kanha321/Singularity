#!/usr/bin/env bash
# Verifies daemon service, UNIX IPC socket, PAM module installation, storage mounts, and ADB state.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=lib/log.sh
source "${SCRIPT_DIR}/lib/log.sh"

log_step "Verifying Singularity Installation (${DISTRO_FAMILY:-unknown} / ${DISPLAY_SERVER:-unknown})..."

echo -n "  • singularity-daemon binary: "
if [ -x "${USER_HOME}/.local/bin/singularity-daemon" ]; then echo -e "${GREEN}INSTALLED${NC}"; else echo -e "${RED}MISSING${NC}"; fi

echo -n "  • singularity CLI:           "
if [ -x "${USER_HOME}/.local/bin/singularity" ]; then echo -e "${GREEN}INSTALLED${NC}"; else echo -e "${RED}MISSING${NC}"; fi

echo -n "  • systemd user service:      "
if command -v systemctl &>/dev/null && systemctl --user is-active --quiet singularity-daemon.service 2>/dev/null; then
    echo -e "${GREEN}RUNNING${NC}"
else
    echo -e "${YELLOW}INACTIVE${NC}"
fi

sock_path="/run/user/${USER_UID}/singularity.sock"
echo -n "  • IPC UNIX socket:           "
if [ -S "${sock_path}" ]; then echo -e "${GREEN}ACTIVE${NC} (${sock_path})"; else echo -e "${YELLOW}MISSING${NC} (${sock_path})"; fi

pam_bin="${PAM_LIB_DIR:-/usr/lib/security}/pam_singularity.so"
echo -n "  • PAM binary:                "
if [ -f "${pam_bin}" ]; then echo -e "${GREEN}INSTALLED${NC} (${pam_bin})"; else echo -e "${RED}MISSING${NC} (${pam_bin})"; fi

echo -n "  • /etc/pam.d/sudo:           "
if grep -qF "pam_singularity.so" /etc/pam.d/sudo 2>/dev/null; then echo -e "${GREEN}CONFIGURED${NC}"; else echo -e "${YELLOW}NOT CONFIGURED${NC}"; fi

echo -n "  • madbfs binary:             "
if command -v madbfs &>/dev/null; then echo -e "${GREEN}AVAILABLE${NC}"; else echo -e "${YELLOW}MISSING (storage mount skipped)${NC}"; fi

if command -v adb &>/dev/null; then
    dev_count="$(adb devices 2>/dev/null | awk 'NR>1 && $2=="device" {c++} END {print c+0}')"
    echo -n "  • Connected ADB devices:     "
    if [ "${dev_count}" -gt 0 ]; then echo -e "${GREEN}${dev_count} online${NC}"; else echo -e "${YELLOW}0 online${NC}"; fi
fi

echo ""
log_info "Quick smoke checks:"
echo -e "      ${BOLD}sudo -k && sudo echo 'Hello from Singularity'${NC}"
echo -e "      ${BOLD}singularity status${NC}"
