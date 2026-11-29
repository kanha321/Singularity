#!/usr/bin/env bash
# Optional persistent DMS shell copy + password focus patch (triggered via --dms-focus-patch).

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=../lib/log.sh
source "${SCRIPT_DIR}/../lib/log.sh"

custom_shell_dir="${USER_HOME}/.config/DankMaterialShell/shell"
runtime_shell_dir="$(find "/run/user/${USER_UID}" -maxdepth 2 -type d \( -name "*danklinux-shell*" -o -name "*dms-shell*" \) 2>/dev/null | head -n 1 || true)"

if [ -z "${runtime_shell_dir}" ] || [ ! -d "${runtime_shell_dir}" ]; then
    log_warn "Active DMS runtime shell directory not found in /run/user/${USER_UID}; skipping QML focus patch."
    exit 0
fi

if ! command -v python3 &>/dev/null; then
    log_warn "python3 not installed; skipping DMS QML focus patch."
    exit 0
fi

log_step "Applying persistent DMS QML auto-focus patch..."
mkdir -p "${custom_shell_dir}"
cp -rn "${runtime_shell_dir}/"* "${custom_shell_dir}/"
chmod -R u+w "${custom_shell_dir}"

python3 - "${custom_shell_dir}" <<'PY'
import sys, pathlib
root = pathlib.Path(sys.argv[1])

ls = root / "Modules/Lock/LockSurface.qml"
if ls.is_file():
    c = ls.read_text()
    if "lockContent.focusPasswordField()" not in c:
        c = c.replace("Component.onCompleted: forceActiveFocus()",
                      "Component.onCompleted: {\n        forceActiveFocus();\n        Qt.callLater(() => lockContent.focusPasswordField());\n    }")
        c = c.replace("onIsLockedChanged: {\n        if (isLocked) {\n            forceActiveFocus();\n            lockContent.resetLockState();",
                      "onIsLockedChanged: {\n        if (isLocked) {\n            forceActiveFocus();\n            lockContent.resetLockState();\n            Qt.callLater(() => lockContent.focusPasswordField());")
        ls.write_text(c)
        print("Patched LockSurface.qml")

lq = root / "Modules/Lock/Lock.qml"
if lq.is_file():
    c = lq.read_text()
    old = "FocusScope {\n        anchors.fill: parent\n        focus: sessionLock.secure\n\n        Keys.onPressed: event => {"
    new = "Item {\n        anchors.fill: parent\n\n        Keys.onPressed: event => {"
    if old in c:
        lq.write_text(c.replace(old, new))
        print("Patched Lock.qml")
PY

mkdir -p "${USER_HOME}/.config/environment.d"
env_file="${USER_HOME}/.config/environment.d/90-dms.conf"
if ! grep -qF "DMS_SHELL_DIR" "${env_file}" 2>/dev/null; then
    echo "DMS_SHELL_DIR=${custom_shell_dir}" >> "${env_file}"
fi

systemctl --user set-environment DMS_SHELL_DIR="${custom_shell_dir}" 2>/dev/null || true
systemctl --user restart dms.service 2>/dev/null || true
log_success "DMS persistent shell configured (${custom_shell_dir})."
