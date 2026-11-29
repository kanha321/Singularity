#!/usr/bin/env bash
# Builds singularity-daemon and singularity-cli in release mode and links them into ~/.local/bin.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=../lib/log.sh
source "${SCRIPT_DIR}/../lib/log.sh"

log_step "Building Singularity Daemon & CLI (Release)..."
if ! command -v cargo &>/dev/null; then
    log_error "cargo is not installed or not in PATH."
    exit 1
fi

cargo build --release --manifest-path "${WORKSPACE_ROOT}/Cargo.toml" -p singularity-daemon -p singularity-cli

mkdir -p "${USER_HOME}/.local/bin"
ln -sf "${TARGET_RELEASE}/singularity-daemon" "${USER_HOME}/.local/bin/singularity-daemon"
ln -sf "${TARGET_RELEASE}/singularity-cli" "${USER_HOME}/.local/bin/singularity-cli"
ln -sf "${TARGET_RELEASE}/singularity-cli" "${USER_HOME}/.local/bin/singularity"

log_success "Linked binaries into ${USER_HOME}/.local/bin (singularity-daemon, singularity-cli, singularity)."
