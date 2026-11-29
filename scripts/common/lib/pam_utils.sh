#!/usr/bin/env bash
# Idempotent POSIX awk PAM editor & desktop config helpers (no Python required).

# Inserts a single auth rule right after the `#%PAM` header (or at line 1) if missing.
pam_insert_after_header() {
    local pam_file="$1"
    local rule_line="$2"

    if [ ! -f "${pam_file}" ]; then
        return 1
    fi
    if grep -qF "pam_singularity.so" "${pam_file}" 2>/dev/null; then
        return 0
    fi

    local tmp_file
    tmp_file="$(mktemp)"
    awk -v rule="${rule_line}" '
        BEGIN { inserted = 0 }
        {
            print $0
            if (!inserted && $0 ~ /^#[[:space:]]*%PAM/) {
                print rule
                inserted = 1
            }
        }
        END {
            if (!inserted) {
                # Handled below if no header found
            }
        }
    ' "${pam_file}" > "${tmp_file}"

    if ! grep -qF "pam_singularity.so" "${tmp_file}" 2>/dev/null; then
        { echo "${rule_line}"; cat "${pam_file}"; } > "${tmp_file}"
    fi

    sudo install -m 644 "${tmp_file}" "${pam_file}"
    rm -f "${tmp_file}"
}

# Creates a standard PAM service file using the distro's base stack (system-auth or common-auth).
pam_ensure_locker_file() {
    local pam_file="$1"
    local include_style="$2" # "system-auth" or "common-auth"
    local rule="auth        sufficient    pam_singularity.so"

    if [ -f "${pam_file}" ]; then
        pam_insert_after_header "${pam_file}" "${rule}"
        return 0
    fi

    if [ "${include_style}" = "common-auth" ]; then
        sudo tee "${pam_file}" >/dev/null <<EOF
#%PAM-1.0
${rule}
@include common-auth
@include common-account
@include common-password
@include common-session
EOF
    else
        sudo tee "${pam_file}" >/dev/null <<EOF
#%PAM-1.0
${rule}
auth        include       ${include_style}
account     include       ${include_style}
password    include       ${include_style}
session     include       ${include_style}
EOF
    fi
}
