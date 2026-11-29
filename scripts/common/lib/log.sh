#!/usr/bin/env bash
# Shared logging, paths, and interactive confirmation helpers for Singularity setup scripts.

if [ -t 1 ]; then
    BOLD='\033[1m'
    RED='\033[0;31m'
    GREEN='\033[0;32m'
    YELLOW='\033[0;33m'
    BLUE='\033[0;34m'
    MAGENTA='\033[0;35m'
    CYAN='\033[0;36m'
    NC='\033[0m'
else
    BOLD='' RED='' GREEN='' YELLOW='' BLUE='' MAGENTA='' CYAN='' NC=''
fi

# Resolve common paths if not already exported by install.sh
COMMON_LIB_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SCRIPTS_DIR="${SCRIPTS_DIR:-$(cd "${COMMON_LIB_DIR}/../.." && pwd)}"
WORKSPACE_ROOT="${WORKSPACE_ROOT:-$(cd "${SCRIPTS_DIR}/.." && pwd)}"
DESKTOP_DIR="${DESKTOP_DIR:-${WORKSPACE_ROOT}/desktop}"
ANDROID_DIR="${ANDROID_DIR:-${WORKSPACE_ROOT}/android}"
TARGET_RELEASE="${TARGET_RELEASE:-${WORKSPACE_ROOT}/target/release}"
CURRENT_USER="${CURRENT_USER:-${USER:-$(whoami)}}"
USER_UID="${USER_UID:-$(id -u "${CURRENT_USER}")}"
USER_HOME="${USER_HOME:-${HOME:-$(getent passwd "${CURRENT_USER}" | cut -d: -f6)}}"
ASSUME_YES="${ASSUME_YES:-false}"
DRY_RUN="${DRY_RUN:-false}"

log_banner() {
    echo -e "\n${BOLD}${BLUE}╔════════════════════════════════════════════════════════════════════╗${NC}"
    echo -e "${BOLD}${BLUE}║                  SINGULARITY UNIVERSAL SETUP                       ║${NC}"
    echo -e "${BOLD}${BLUE}╚════════════════════════════════════════════════════════════════════╝${NC}\n"
}

log_step()    { echo -e "${BOLD}${MAGENTA}==>${NC} ${BOLD}$1${NC}"; }
log_info()    { echo -e "  ${CYAN}ℹ${NC} $1"; }
log_success() { echo -e "  ${GREEN}✔${NC} $1"; }
log_warn()    { echo -e "  ${YELLOW}⚠${NC} $1"; }
log_error()   { echo -e "  ${RED}✖${NC} $1" >&2; }

run_script() {
    local script_path="$1"
    shift || true
    if [ ! -f "${script_path}" ]; then
        log_error "Missing setup module: ${script_path}"
        return 1
    fi
    if [ "${DRY_RUN}" = true ]; then
        log_info "[dry-run] Would run: ${script_path#"${WORKSPACE_ROOT}/"} $*"
        return 0
    fi
    bash "${script_path}" "$@"
}

prompt_confirm() {
    if [ "${ASSUME_YES}" = true ]; then
        return 0
    fi
    local prompt_msg="$1"
    echo -ne "  ${YELLOW}?${NC} ${prompt_msg} [Y/n]: "
    read -r response
    case "${response}" in
        [yY][eE][sS]|[yY]|"") return 0 ;;
        *) return 1 ;;
    esac
}
