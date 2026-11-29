#!/usr/bin/env bash
# Singularity — Universal System Installer & Orchestrator.
# Detects system environment, warns on edge-case hosts, and dispatches single-task scripts.

set -euo pipefail

SCRIPTS_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
WORKSPACE_ROOT="$(cd "${SCRIPTS_DIR}/.." && pwd)"
export SCRIPTS_DIR WORKSPACE_ROOT

# shellcheck source=common/lib/log.sh
source "${SCRIPTS_DIR}/common/lib/log.sh"
# shellcheck source=common/lib/sysinfo.sh
source "${SCRIPTS_DIR}/common/lib/sysinfo.sh"

DO_DEPS=false DO_HOST=false DO_SECURITY=false DO_PAM=false DO_DMS=false DO_ANDROID=false DO_VERIFY=false
HAS_STEP_FLAG=false
export BUILD_APK=false DMS_FOCUS_PATCH=false GREETER_FPRINT_SYMLINK=false GREETER_PAM=false
export ASSUME_YES=false DRY_RUN=false OVERRIDE_DISTRO=""

show_help() {
    cat <<EOF
Usage: ./scripts/install.sh [OPTIONS]

Universal modular installer for Arch, Debian/Ubuntu, and Fedora hosts.

Step Flags (default when no step flag is given: all steps):
  --all                 Run all setup steps (deps, host, security, PAM, DMS, Android, verify)
  --deps                Install distro dependencies & madbfs
  --host                Build daemon/CLI binaries, storage mounts, systemd unit, NM & Polkit camera
  --security            Configure distro firewall / SELinux / dispatcher service
  --pam                 Build & install pam_singularity.so and configure sudo + screen lockers
  --dms                 Configure DankMaterialShell (DMS) PAM integration if present
  --android             Deploy companion APK and grant ADB permissions
  --verify              Run installation health checks

Modifiers:
  --distro <name>       Force distro family ("arch", "debian", or "fedora")
  --build-apk           Compile Android APK from source using Gradle (implies --android)
  --dms-focus-patch     Copy DMS shell locally and apply lockscreen focus QML patch
  --greeter-pam         Configure /etc/pam.d/greetd with pam_singularity.so
  --greeter-fprint      Symlink pam_fprintd.so -> pam_singularity.so for dms-greeter single-touch
  --dry-run             Detect environment, print warnings, and list scripts without modifying anything
  -y, --yes             Assume "yes" to prompts
  -h, --help            Show this help message
EOF
}

parse_args() {
    while [ $# -gt 0 ]; do
        case "$1" in
            --all) DO_DEPS=true; DO_HOST=true; DO_SECURITY=true; DO_PAM=true; DO_DMS=true; DO_ANDROID=true; DO_VERIFY=true; HAS_STEP_FLAG=true; shift ;;
            --deps) DO_DEPS=true; HAS_STEP_FLAG=true; shift ;;
            --host) DO_HOST=true; HAS_STEP_FLAG=true; shift ;;
            --security|--firewall) DO_SECURITY=true; HAS_STEP_FLAG=true; shift ;;
            --pam) DO_PAM=true; HAS_STEP_FLAG=true; shift ;;
            --dms) DO_DMS=true; HAS_STEP_FLAG=true; shift ;;
            --android) DO_ANDROID=true; HAS_STEP_FLAG=true; shift ;;
            --build-apk) DO_ANDROID=true; BUILD_APK=true; HAS_STEP_FLAG=true; shift ;;
            --verify) DO_VERIFY=true; HAS_STEP_FLAG=true; shift ;;
            --dms-focus-patch) DO_DMS=true; DMS_FOCUS_PATCH=true; HAS_STEP_FLAG=true; shift ;;
            --greeter-pam) GREETER_PAM=true; shift ;;
            --greeter-fprint|--greeter-fprint-symlink) GREETER_FPRINT_SYMLINK=true; shift ;;
            --distro) [ $# -lt 2 ] && { log_error "--distro requires a value"; exit 1; }; OVERRIDE_DISTRO="${2,,}"; shift 2 ;;
            --dry-run) DRY_RUN=true; shift ;;
            -y|--yes) ASSUME_YES=true; shift ;;
            -h|--help) show_help; exit 0 ;;
            *) log_error "Unknown option: $1"; show_help; exit 1 ;;
        esac
    done

    if [ "${HAS_STEP_FLAG}" = false ]; then
        DO_DEPS=true; DO_HOST=true; DO_SECURITY=true; DO_PAM=true; DO_DMS=true; DO_ANDROID=true; DO_VERIFY=true
    fi
}

dispatch_deps() {
    case "${DISTRO_FAMILY}" in
        arch)
            run_script "${SCRIPTS_DIR}/arch/deps/install_packages.sh"
            run_script "${SCRIPTS_DIR}/arch/deps/install_madbfs.sh"
            ;;
        debian)
            run_script "${SCRIPTS_DIR}/debian/deps/install_packages.sh"
            run_script "${SCRIPTS_DIR}/debian/deps/install_madbfs.sh"
            ;;
        fedora)
            run_script "${SCRIPTS_DIR}/fedora/deps/install_rpmfusion.sh"
            run_script "${SCRIPTS_DIR}/fedora/deps/install_packages.sh"
            run_script "${SCRIPTS_DIR}/fedora/deps/install_madbfs.sh"
            ;;
    esac
}

dispatch_host() {
    run_script "${SCRIPTS_DIR}/common/host/setup_storage.sh"
    run_script "${SCRIPTS_DIR}/common/host/build_desktop.sh"
    run_script "${SCRIPTS_DIR}/common/host/setup_systemd.sh"
    run_script "${SCRIPTS_DIR}/common/host/setup_nm_dispatcher.sh"
    run_script "${SCRIPTS_DIR}/common/host/setup_polkit_camera.sh"
}

dispatch_security() {
    if [ "${DISTRO_FAMILY}" = "fedora" ]; then
        run_script "${SCRIPTS_DIR}/fedora/security/setup_firewall.sh"
        run_script "${SCRIPTS_DIR}/fedora/security/setup_selinux.sh"
        run_script "${SCRIPTS_DIR}/fedora/security/setup_dispatcher.sh"
    fi
}

dispatch_pam() {
    run_script "${SCRIPTS_DIR}/common/pam/build_pam.sh"
    run_script "${SCRIPTS_DIR}/${DISTRO_FAMILY}/pam/install_module.sh"
    run_script "${SCRIPTS_DIR}/common/pam/configure_sudo.sh"
    run_script "${SCRIPTS_DIR}/${DISTRO_FAMILY}/pam/configure_lockers.sh"
}

main() {
    log_banner
    parse_args "$@"
    collect_system_info
    bash "${SCRIPTS_DIR}/common/preflight.sh"

    case "${DISTRO_FAMILY}" in
        arch|debian|fedora) ;;
        *)
            log_error "Unsupported distribution: ${DISTRO_PRETTY} (family: '${DISTRO_FAMILY}')."
            log_info "Officially supported: Arch, Debian/Ubuntu, Fedora (override with --distro <name>)."
            exit 1
            ;;
    esac

    [ "${DO_DEPS}" = true ]     && dispatch_deps
    [ "${DO_HOST}" = true ]     && dispatch_host
    [ "${DO_SECURITY}" = true ] && dispatch_security
    [ "${DO_PAM}" = true ]      && dispatch_pam
    [ "${DO_DMS}" = true ]      && run_script "${SCRIPTS_DIR}/common/pam/configure_dms.sh"
    [ "${DO_ANDROID}" = true ]  && run_script "${SCRIPTS_DIR}/common/android/deploy_apk.sh"
    [ "${DO_VERIFY}" = true ]   && run_script "${SCRIPTS_DIR}/common/verify.sh"

    log_success "Singularity setup finished cleanly (${DISTRO_FAMILY})."
}

main "$@"
