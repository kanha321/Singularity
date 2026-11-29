#!/usr/bin/env bash
# Resolves/downloads the companion APK, installs via ADB, grants permissions, and launches services.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=../lib/log.sh
source "${SCRIPT_DIR}/../lib/log.sh"

if ! command -v adb &>/dev/null; then
    log_warn "adb not installed; skipping Android companion deployment."
    exit 0
fi

apk_path="${WORKSPACE_ROOT}/assets/singularity.apk"
if [ "${BUILD_APK:-false}" = true ]; then
    bash "${SCRIPT_DIR}/build_apk.sh"
    apk_path="${ANDROID_DIR}/app/build/outputs/apk/debug/app-debug.apk"
elif [ ! -f "${apk_path}" ] && [ -f "${ANDROID_DIR}/app/build/outputs/apk/debug/app-debug.apk" ]; then
    apk_path="${ANDROID_DIR}/app/build/outputs/apk/debug/app-debug.apk"
elif [ ! -f "${apk_path}" ]; then
    log_info "Downloading pre-built APK from GitHub Releases..."
    mkdir -p "${WORKSPACE_ROOT}/assets"
    if ! curl -fL --progress-bar -o "${apk_path}" "https://github.com/kanha321/Singularity/releases/download/v2.0.0/singularity.apk"; then
        log_error "APK download failed. Build from source using --build-apk."
        exit 1
    fi
fi

log_step "Deploying Android Companion APK..."
if ! target_dev="$(bash "${SCRIPT_DIR}/find_device.sh")"; then
    log_warn "Skipping Android deployment (connect phone later and re-run: ./scripts/install.sh --android)."
    exit 0
fi

log_info "Installing APK (${apk_path#"${WORKSPACE_ROOT}/"}) to ${target_dev}..."
adb -s "${target_dev}" install -r "${apk_path}"

log_info "Granting companion permissions & background whitelisting..."
adb -s "${target_dev}" shell cmd appops set com.kanhaji.singularity USE_FULL_SCREEN_INTENT allow 2>/dev/null || true
adb -s "${target_dev}" shell cmd appops set com.kanhaji.singularity SYSTEM_ALERT_WINDOW allow 2>/dev/null || true
adb -s "${target_dev}" shell pm grant com.kanhaji.singularity android.permission.POST_NOTIFICATIONS 2>/dev/null || true
adb -s "${target_dev}" shell cmd notification allow_listener com.kanhaji.singularity/com.kanhaji.singularity.feature.media.session.SingularityMediaListenerService 2>/dev/null || true
adb -s "${target_dev}" shell dumpsys deviceidle whitelist +com.kanhaji.singularity 2>/dev/null || true

adb -s "${target_dev}" shell am start-foreground-service -n com.kanhaji.singularity/.service.AppBridgeService 2>/dev/null || true
adb -s "${target_dev}" shell am start -n com.kanhaji.singularity/.MainActivity 2>/dev/null || true
log_success "Companion app deployed and launched on ${target_dev}."
