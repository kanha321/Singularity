#!/usr/bin/env bash
# Waits for an authorized Android ADB device and upgrades USB links to Wireless ADB (:5555).

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=../lib/log.sh
source "${SCRIPT_DIR}/../lib/log.sh"

adb start-server >/dev/null 2>&1 || true

log_info "Prepare your Android device (Developer Options -> USB/Wireless Debugging -> Allow prompt)." >&2

target_dev=""
timeout_secs=20

while true; do
    log_info "Waiting for authorized Android device (${timeout_secs}s timeout)..." >&2
    elapsed=0
    last_warn=-5

    while [ "${elapsed}" -lt "${timeout_secs}" ]; do
        dev_list="$(adb devices 2>/dev/null | sed '1d' | grep -v '^$' || true)"
        found_dev="$(echo "${dev_list}" | awk '$2=="device" {print $1; exit}')"
        if [ -n "${found_dev}" ]; then
            target_dev="${found_dev}"
            break 2
        fi

        unauth_dev="$(echo "${dev_list}" | awk '$2=="unauthorized" {print $1; exit}')"
        if [ -n "${unauth_dev}" ] && [ $((elapsed - last_warn)) -ge 5 ]; then
            log_warn "Device '${unauth_dev}' is unauthorized — tap 'Allow' on your phone." >&2
            last_warn="${elapsed}"
        fi

        sleep 1
        elapsed=$((elapsed + 1))
    done

    log_warn "No authorized Android device found within ${timeout_secs}s." >&2
    if [ "${ASSUME_YES}" = true ]; then
        exit 1
    fi
    echo -ne "  ${YELLOW}?${NC} Retry discovery? [y/N]: " >&2
    read -r ans
    case "${ans}" in
        [yY][eE][sS]|[yY]) ;;
        *) exit 1 ;;
    esac
done

log_success "Authorized ADB device detected: ${target_dev}" >&2

if [[ "${target_dev}" != *":"* ]]; then
    log_info "Switching ${target_dev} to persistent Wireless ADB port 5555..." >&2
    adb -s "${target_dev}" tcpip 5555 >/dev/null 2>&1 || true
    sleep 2
    phone_ip="$(adb -s "${target_dev}" shell "ip route" 2>/dev/null | awk '{for(i=1;i<=NF;i++) if($i=="src" && $(i+1)!="127.0.0.1" && $(i+1)!~"^192\\.0\\.0") {print $(i+1); exit}}' || true)"
    if [ -n "${phone_ip}" ]; then
        adb connect "${phone_ip}:5555" >/dev/null 2>&1 || true
        sleep 1
        if adb devices 2>/dev/null | grep -q "${phone_ip}:5555.*device"; then
            target_dev="${phone_ip}:5555"
            log_success "Switched to Wireless ADB: ${target_dev}" >&2
        fi
    fi
fi

echo "${target_dev}"
