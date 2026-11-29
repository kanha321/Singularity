#!/usr/bin/env bash
# Installs madbfs for rootless Android FUSE storage mounting on Debian/Ubuntu via cargo.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=../../common/lib/log.sh
source "${SCRIPT_DIR}/../../common/lib/log.sh"

# shellcheck disable=SC1091
[ -f "${USER_HOME}/.cargo/env" ] && source "${USER_HOME}/.cargo/env"

if command -v madbfs &>/dev/null; then
    log_success "madbfs already installed ($(command -v madbfs))."
    exit 0
fi

log_step "Installing madbfs via cargo (Debian/Ubuntu)..."
cargo install madbfs --root "${USER_HOME}/.local" || \
    log_warn "madbfs cargo install failed; ensure libfuse3-dev is installed for phone storage auto-mount."
