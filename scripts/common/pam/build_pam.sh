#!/usr/bin/env bash
# Compiles the pam-singularity cdylib in release mode.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=../lib/log.sh
source "${SCRIPT_DIR}/../lib/log.sh"

log_step "Building pam-singularity (Release)..."
if ! command -v cargo &>/dev/null; then
    log_error "cargo is not installed or not in PATH."
    exit 1
fi

cargo build --release --manifest-path "${WORKSPACE_ROOT}/Cargo.toml" -p pam-singularity
if [ ! -f "${TARGET_RELEASE}/libpam_singularity.so" ]; then
    log_error "Expected output missing: ${TARGET_RELEASE}/libpam_singularity.so"
    exit 1
fi
log_success "Built ${TARGET_RELEASE}/libpam_singularity.so."
