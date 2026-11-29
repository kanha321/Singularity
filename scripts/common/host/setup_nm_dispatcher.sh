#!/usr/bin/env bash
# Installs NetworkManager dispatcher hook to reconnect Wireless ADB automatically on Wi-Fi up.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=../lib/log.sh
source "${SCRIPT_DIR}/../lib/log.sh"

if ! command -v NetworkManager &>/dev/null && [ ! -d /etc/NetworkManager ]; then
    log_info "NetworkManager not detected; skipping Wi-Fi ADB dispatcher hook."
    exit 0
fi

log_step "Installing NetworkManager ADB Dispatcher..."
dispatcher_path="/etc/NetworkManager/dispatcher.d/90-adb-connect"
sudo mkdir -p /etc/NetworkManager/dispatcher.d
sudo tee "${dispatcher_path}" >/dev/null <<EOF
#!/bin/sh
U=${CURRENT_USER}
USER_HOME_DIR=${USER_HOME}
[ "\$2" = "up" ] || exit 0
case "\$1" in lo|docker*|veth*|virbr*|tun*|tap*) exit 0 ;; esac

for _ in 1 2 3 4 5; do
  GW=\$(ip route show default dev "\$1" 2>/dev/null | awk '{print \$3; exit}')
  [ -n "\$GW" ] && break
  sleep 1
done
[ -z "\$GW" ] && exit 0

runuser -u "\$U" -- env HOME="\$USER_HOME_DIR" adb disconnect >/dev/null 2>&1
timeout 10 runuser -u "\$U" -- env HOME="\$USER_HOME_DIR" adb connect "\$GW:5555" >/dev/null 2>&1 || true
EOF
sudo chmod 755 "${dispatcher_path}"
log_success "Installed ${dispatcher_path}."
