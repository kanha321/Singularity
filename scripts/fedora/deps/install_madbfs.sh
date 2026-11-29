#!/usr/bin/env bash
# Installs madbfs for rootless Android FUSE storage mounting on Fedora via cargo.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=../../common/lib/log.sh
source "${SCRIPT_DIR}/../../common/lib/log.sh"

if command -v madbfs &>/dev/null; then
    log_success "madbfs already installed ($(command -v madbfs))."
    exit 0
fi

log_step "Installing madbfs via cargo (Fedora)..."
cargo install madbfs --root "${USER_HOME}/.local" || \
    log_warn "madbfs cargo install failed; ensure fuse3-devel is installed for phone storage mounting."
