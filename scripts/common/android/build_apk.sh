#!/usr/bin/env bash
# Compiles the Android companion APK from source when --build-apk is requested.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=../lib/log.sh
source "${SCRIPT_DIR}/../lib/log.sh"

log_step "Building Android Companion APK from source..."
java_home="${JAVA_HOME:-/usr/lib/jvm/java-21-openjdk}"
if [ ! -d "${java_home}" ] && command -v javac &>/dev/null; then
    java_home="$(dirname "$(dirname "$(readlink -f "$(command -v javac)")")")"
fi
if [ ! -d "${java_home}" ]; then
    log_error "JDK 21 not found (set JAVA_HOME or install OpenJDK 21)."
    exit 1
fi

(
    cd "${ANDROID_DIR}"
    JAVA_HOME="${java_home}" ./gradlew assembleDebug --no-daemon --no-configuration-cache
)

built_apk="${ANDROID_DIR}/app/build/outputs/apk/debug/app-debug.apk"
if [ ! -f "${built_apk}" ]; then
    log_error "Compiled APK missing at ${built_apk}."
    exit 1
fi

log_success "Built Android APK cleanly: ${built_apk}"
