#!/usr/bin/env bash
# AppIcon installer: build, binary, SVG/PNG icons, desktop entry and uninstall.
#
#   ./install.sh            — interactive menu: install or uninstall
#   ./install.sh install    — build from source and install
#   ./install.sh rebuild    — clean rebuild and install
#   ./install.sh lite       — install the already built binary
#   ./install.sh uninstall  — remove the app, icons and menu entry
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "${SCRIPT_DIR}"

APP_NAME="appicon"
APP_TITLE="AppIcon"
APP_ID="io.github.appicon"
APP_COMMENT_EN="Manage GNOME .desktop entries and application icons"
APP_COMMENT_RU="Управление .desktop-файлами и иконками приложений GNOME"

DATA_HOME="${XDG_DATA_HOME:-${HOME}/.local/share}"
BIN_DIR="${XDG_BIN_HOME:-${HOME}/.local/bin}"
DESKTOP_DIR="${DATA_HOME}/applications"
DESKTOP_FILE="${DESKTOP_DIR}/${APP_NAME}.desktop"
ICON_THEME_DIR="${DATA_HOME}/icons/hicolor"
ICON_SCALABLE_DIR="${ICON_THEME_DIR}/scalable/apps"
ICON_SIZES=(16 24 32 48 64 128 256 512)
ICON_SOURCE="${SCRIPT_DIR}/assets/${APP_NAME}.svg"
TARGET_BIN="${SCRIPT_DIR}/target/release/${APP_NAME}"

info() {
    echo "==> $*"
}

warn() {
    echo "!!! $*" >&2
}

die() {
    echo "Error: $*" >&2
    exit 1
}

check_deps() {
    command -v cargo >/dev/null 2>&1 \
        || die "cargo not found. Install Rust: curl https://sh.rustup.rs -sSf | sh"
    command -v pkg-config >/dev/null 2>&1 \
        || die "pkg-config not found. Install it: sudo apt install pkg-config"

    pkg-config --exists gtk4 2>/dev/null \
        || die "GTK4 development files not found. Install: sudo apt install libgtk-4-dev"
    pkg-config --atleast-version=4.10 gtk4 \
        || die "GTK >= 4.10 is required, found $(pkg-config --modversion gtk4)"

    pkg-config --exists libadwaita-1 2>/dev/null \
        || die "libadwaita development files not found. Install: sudo apt install libadwaita-1-dev"
    pkg-config --atleast-version=1.4 libadwaita-1 \
        || die "libadwaita >= 1.4 is required, found $(pkg-config --modversion libadwaita-1)"

    echo "    cargo:      $(cargo --version)"
    echo "    gtk4:       $(pkg-config --modversion gtk4)"
    echo "    libadwaita: $(pkg-config --modversion libadwaita-1)"
}

build_app() {
    info "Building ${APP_TITLE} (release)..."
    cargo build --release
}

generate_png_icons() {
    local size target_dir

    if [ ! -f "${ICON_SOURCE}" ]; then
        warn "Icon not found: ${ICON_SOURCE}"
        return 0
    fi

    if command -v rsvg-convert >/dev/null 2>&1; then
        for size in "${ICON_SIZES[@]}"; do
            target_dir="${ICON_THEME_DIR}/${size}x${size}/apps"
            mkdir -p "${target_dir}"
            rsvg-convert --width "${size}" --height "${size}" \
                --output "${target_dir}/${APP_NAME}.png" "${ICON_SOURCE}"
            install -m 644 "${target_dir}/${APP_NAME}.png" "${target_dir}/${APP_ID}.png"
        done
        return 0
    fi

    if command -v python3 >/dev/null 2>&1 \
        && python3 -c "import gi; gi.require_version('Rsvg', '2.0'); from gi.repository import Rsvg; import cairo" >/dev/null 2>&1; then
        python3 - "${ICON_SOURCE}" "${ICON_THEME_DIR}" "${APP_NAME}" "${APP_ID}" <<'PYEOF'
import os
import sys

source, base, name, app_id = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4]

import gi
gi.require_version("Rsvg", "2.0")
from gi.repository import Rsvg
import cairo

handle = Rsvg.Handle.new_from_file(source)

for size in (16, 24, 32, 48, 64, 128, 256, 512):
    target_dir = os.path.join(base, "%dx%d" % (size, size), "apps")
    os.makedirs(target_dir, exist_ok=True)

    surface = cairo.ImageSurface(cairo.FORMAT_ARGB32, size, size)
    cr = cairo.Context(surface)
    viewport = Rsvg.Rectangle()
    viewport.x = 0
    viewport.y = 0
    viewport.width = size
    viewport.height = size
    handle.render_document(cr, viewport)

    for icon_name in (name, app_id):
        surface.write_to_png(os.path.join(target_dir, icon_name + ".png"))
PYEOF
        return 0
    fi

    warn "rsvg-convert and PyGObject/Rsvg are both missing: only the SVG icon is installed."
}

refresh_icon_cache() {
    if command -v gtk-update-icon-cache >/dev/null 2>&1; then
        gtk-update-icon-cache -f -t "${ICON_THEME_DIR}" 2>/dev/null || true
    fi
}

install_icons() {
    [ -f "${ICON_SOURCE}" ] || die "Icon not found: ${ICON_SOURCE}"

    info "Installing icons to ${ICON_SCALABLE_DIR}..."
    mkdir -p "${ICON_SCALABLE_DIR}"
    install -m 644 "${ICON_SOURCE}" "${ICON_SCALABLE_DIR}/${APP_NAME}.svg"
    install -m 644 "${ICON_SOURCE}" "${ICON_SCALABLE_DIR}/${APP_ID}.svg"

    generate_png_icons
    refresh_icon_cache
}

remove_icons() {
    local size target_dir

    rm -f "${ICON_SCALABLE_DIR}/${APP_NAME}.svg"
    rm -f "${ICON_SCALABLE_DIR}/${APP_ID}.svg"

    for size in "${ICON_SIZES[@]}"; do
        target_dir="${ICON_THEME_DIR}/${size}x${size}/apps"
        rm -f "${target_dir}/${APP_NAME}.png"
        rm -f "${target_dir}/${APP_ID}.png"
    done

    refresh_icon_cache
    echo "  Removed icons from ${ICON_THEME_DIR}"
}

update_desktop_database() {
    if command -v update-desktop-database >/dev/null 2>&1; then
        update-desktop-database "${DESKTOP_DIR}" 2>/dev/null || true
    fi
}

write_desktop_entry() {
    info "Registering the application in ${DESKTOP_DIR}..."
    mkdir -p "${DESKTOP_DIR}"

    cat <<EOF > "${DESKTOP_FILE}"
[Desktop Entry]
Type=Application
Version=1.0
Name=${APP_TITLE}
GenericName=Desktop Icon Manager
GenericName[ru]=Менеджер иконок приложений
Comment=${APP_COMMENT_EN}
Comment[ru]=${APP_COMMENT_RU}
Exec=${BIN_DIR}/${APP_NAME}
TryExec=${BIN_DIR}/${APP_NAME}
Icon=${APP_NAME}
Terminal=false
Categories=Utility;Settings;GTK;
Keywords=icon;desktop;gnome;launcher;shortcut;appicon;
StartupNotify=true
StartupWMClass=${APP_ID}
EOF

    chmod 644 "${DESKTOP_FILE}"
    update_desktop_database
}

remove_desktop_entry() {
    rm -f "${DESKTOP_FILE}"
    update_desktop_database
    echo "  Removed ${DESKTOP_FILE}"
}

copy_files() {
    [ -x "${TARGET_BIN}" ] || die "binary not found: ${TARGET_BIN}"

    info "Installing the binary to ${BIN_DIR}..."
    mkdir -p "${BIN_DIR}"
    install -m 755 "${TARGET_BIN}" "${BIN_DIR}/${APP_NAME}"

    install_icons
    write_desktop_entry

    echo ""
    echo "✓ ${APP_TITLE} installed."
    echo "  Binary:     ${BIN_DIR}/${APP_NAME}"
    echo "  Menu entry: ${DESKTOP_FILE}"
    echo "  Icon:       ${ICON_SCALABLE_DIR}/${APP_NAME}.svg"
    echo "  Version:    $("${BIN_DIR}/${APP_NAME}" --version 2>/dev/null || echo unknown)"
    echo ""
}

install_app() {
    check_deps
    build_app
    copy_files
}

rebuild_app() {
    check_deps
    info "Cleaning ${APP_TITLE} package artifacts..."
    cargo clean -p "${APP_NAME}"
    build_app
    copy_files
}

lite_install() {
    copy_files
}

uninstall_app() {
    info "Uninstalling ${APP_TITLE}..."

    if [ -f "${BIN_DIR}/${APP_NAME}" ]; then
        rm -f "${BIN_DIR}/${APP_NAME}"
        echo "  Removed ${BIN_DIR}/${APP_NAME}"
    fi

    remove_desktop_entry
    remove_icons

    echo ""
    echo "✓ ${APP_TITLE} removed completely."
}

usage() {
    cat <<EOF
Usage: $0 [command]

Commands:
  install     Build from source and install
  rebuild     Clean rebuild and install
  lite        Install the already built binary without rebuilding
  uninstall   Remove the application, icons and menu entry
EOF
}

interactive_menu() {
    local choice

    if [ ! -t 0 ]; then
        install_app
        return 0
    fi

    cat <<'EOF'

  AppIcon installer

    1) Install      build and install the application
    2) Rebuild      clean rebuild and install
    3) Uninstall    remove the app, icons and menu entry
    q) Quit

EOF

    while true; do
        printf "  Choose [1/2/3/q]: "
        if ! read -r choice; then
            echo ""
            return 0
        fi
        case "${choice}" in
            1|i|install) install_app; return 0 ;;
            2|r|rebuild) rebuild_app; return 0 ;;
            3|u|uninstall) uninstall_app; return 0 ;;
            q|Q|quit|exit) echo "  Nothing to do."; return 0 ;;
            "") ;;
            *) echo "  Please choose 1, 2, 3 or q." ;;
        esac
    done
}

case "${1:-menu}" in
    menu) interactive_menu ;;
    install) install_app ;;
    rebuild) rebuild_app ;;
    lite) lite_install ;;
    uninstall) uninstall_app ;;
    -h|--help|help) usage ;;
    *)
        echo "Unknown command: $1" >&2
        usage >&2
        exit 1
        ;;
esac
