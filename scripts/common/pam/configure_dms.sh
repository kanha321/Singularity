#!/usr/bin/env bash
# Configures DankMaterialShell (DMS) lockscreen PAM and optional persistent focus patch.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=../lib/log.sh
source "${SCRIPT_DIR}/../lib/log.sh"

dms_pam_paths=(
    "${USER_HOME}/.local/state/DankMaterialShell/pam/dankshell"
    "${USER_HOME}/.local/state/dms/pam/dankshell"
)

has_dms=false
if command -v dms &>/dev/null; then
    has_dms=true
fi
for p in "${dms_pam_paths[@]}"; do
    [ -f "${p}" ] && has_dms=true
done

if [ "${has_dms}" != true ]; then
    log_info "DMS not detected on this system; skipping DMS configuration."
    exit 0
fi

log_step "Configuring DMS Lockscreen PAM..."
for dms_pam in "${dms_pam_paths[@]}"; do
    if [ ! -f "${dms_pam}" ]; then
        continue
    fi
    if grep -qF "pam_singularity.so" "${dms_pam}" 2>/dev/null; then
        log_success "DMS PAM already configured (${dms_pam})."
        continue
    fi
    tmp_file="$(mktemp)"
    awk '
        {
            if ($0 ~ /pam_unix\.so/ && !done) {
                print "auth       sufficient                  pam_singularity.so"
                done = 1
            }
            print $0
        }
    ' "${dms_pam}" > "${tmp_file}"
    if grep -qF "pam_singularity.so" "${tmp_file}"; then
        install -m 644 "${tmp_file}" "${dms_pam}"
        log_success "Added pam_singularity.so to ${dms_pam}."
    fi
    rm -f "${tmp_file}"
done

if [ "${DMS_FOCUS_PATCH:-false}" = true ] && [ -f "${SCRIPT_DIR}/patch_dms_qml.sh" ]; then
    bash "${SCRIPT_DIR}/patch_dms_qml.sh"
fi
