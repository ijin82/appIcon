# AppIcon

![AppIcon](assets/appicon.svg)

**AppIcon** is a lightweight native GNOME desktop utility written in **Rust**, **GTK4**, and **Libadwaita** for managing user `.desktop` entries and installing crisp application icons into the system `hicolor` icon theme.

It is designed for portable binaries, AppImages, Electron apps, and custom launchers in `~/.local/share/applications` that lack a proper icon, display a generic fallback gear in Dash to Dock / `Alt+Tab`, or need their name and description customized.

<img alt="Screenshot From 2026-12-20 15-04-59" src="https://github.com/user-attachments/assets/2dd88e42-a19e-4370-a2d5-c74abd1b1ef4" />

## Key Features

- **Browse, create & delete user `.desktop` entries**:
  - Lists all `.desktop` files from `~/.local/share/applications` (respecting `XDG_DATA_HOME`) with instant search by name, description, or filename.
  - **Create new shortcuts** (`+` button in the sidebar): pick an executable binary/AppImage/script via file dialog (auto-quoting paths with spaces, suggesting `Name`, `StartupWMClass`, and a collision-free `.desktop` filename) and toggle `Terminal=true/false`.
  - **Delete shortcuts with confirmation**: confirmation dialog (`AdwMessageDialog`) before removing a `.desktop` file, with an option to also clean up custom icons installed into `~/.local/share/icons/hicolor` and any saved backup metadata.
  - Displays current icons, file paths, and `Exec=` commands.
- **Automatic square cropping & hicolor icon generation**:
  - **SVG icons**: installs the original vector file to `~/.local/share/icons/hicolor/scalable/apps/<name>.svg` and renders crisp PNG icons for all standard sizes (`16, 24, 32, 48, 64, 128, 256, 512` px) using `resvg` + `tiny-skia`.
  - **Raster images** (PNG, JPEG, WebP, BMP, GIF, TIFF): validates a minimum resolution of `500×500` px, crops the maximal center-inscribed square automatically, removes any stale `.svg` with the same name, and generates Lanczos3-scaled PNGs for `16..512` px.
  - Live square preview before saving.
  - Refreshes the icon theme cache automatically via `gtk-update-icon-cache -f -t`.
- **Icon export & automatic backup/restore**:
  - **Export**: Save a copy of the application's current icon (resolved from absolute paths, user/system `hicolor`, `/usr/share/pixmaps`, or the active GTK icon theme) to any location.
  - **Automatic backup & Restore Original**: Before replacing an application's icon for the first time, AppIcon backs up the original `Icon=` value and any pre-existing user `hicolor` files to `~/.config/appicon/backups/`. Whenever a backup exists, the **Restore Original** button is enabled to revert cleanly to the original icon.
- **Bilingual UI (English / Russian)**:
  - Live `EN` / `RU` language switcher in the header bar; preference is persisted in `~/.config/appicon/config.ini` (respecting `XDG_CONFIG_HOME`).
- **Safe `.desktop` editing**:
  - Edits `Name`, `Comment`, `Icon`, and `StartupWMClass` inside `[Desktop Entry]` while preserving all other keys, comments, and `[Desktop Action ...]` sections.
  - Updates active locale overrides (e.g., `Name[ru]`, `Comment[ru]`) when present so GNOME reflects changes immediately.
  - Automatically suggests `StartupWMClass` from the `Exec=` binary name (or `flatpak run <app-id>`) when it differs from the `.desktop` filename — fixing generic fallback icons in GNOME Dash to Dock and `Alt+Tab` on Wayland.
  - Runs `update-desktop-database` after saving.

---

## Development Setup

### 1. Install Rust

Requires Rust 1.75 or newer (recommended via `rustup`):

```bash
curl https://sh.rustup.rs -sSf | sh
source "$HOME/.cargo/env"
```

### 2. System Dependencies

GTK4 (`>= 4.10`) and Libadwaita (`>= 1.4`) development files are required to build:

#### ALT Linux

```bash
su -
apt-get update
apt-get install -y \
    pkg-config \
    libgtk4-devel \
    libadwaita-devel
```

#### Fedora / RHEL

```bash
sudo dnf install -y \
    pkgconf-pkg-config \
    gtk4-devel \
    libadwaita-devel
```

#### Ubuntu / Debian (24.04+)

```bash
sudo apt update
sudo apt install -y \
    pkg-config \
    libgtk-4-dev \
    libadwaita-1-dev
```

#### Arch Linux

```bash
sudo pacman -S --needed \
    pkgconf \
    gtk4 \
    libadwaita
```

---

## Building & Installing

### Build from source

```bash
# Debug build
cargo build

# Optimized release build
cargo build --release

# Run unit tests
cargo test
```

### Install into GNOME via `install.sh`

`install.sh` builds the release binary, installs it to `~/.local/bin/appicon`, installs the SVG and PNG icons to `~/.local/share/icons/hicolor`, and creates `~/.local/share/applications/appicon.desktop`:

```bash
# Interactive menu (install / rebuild / uninstall)
./install.sh

# Build release and install
./install.sh install

# Clean rebuild and install
./install.sh rebuild

# Install already built release binary without rebuilding
./install.sh lite

# Uninstall binary, icons, and desktop entry
./install.sh uninstall
```

### Run directly

```bash
./target/release/appicon
./target/release/appicon --version
```

---

## Project Architecture

- [`src/main.rs`](src/main.rs) — `adw::Application` bootstrap (`io.github.appicon`) and `--version` CLI flag.
- [`src/config.rs`](src/config.rs) — persistent settings (`~/.config/appicon/config.ini`) and original icon backup/restore (`~/.config/appicon/backups/`).
- [`src/i18n.rs`](src/i18n.rs) — English / Russian localization strings and live language toggling.
- [`src/desktop.rs`](src/desktop.rs) — `.desktop` scanner, section-preserving writer, locale-aware key updates, `StartupWMClass` inference from `Exec=`, and `update-desktop-database` integration.
- [`src/icons.rs`](src/icons.rs) — image validation (`>= 500×500` px for raster), maximal centered square cropping, SVG rasterization via `resvg`, hicolor installation (`16..512` px + `scalable`), icon resolution/export, and `gtk-update-icon-cache`.
- [`src/ui.rs`](src/ui.rs) — GNOME HIG interface built with `AdwNavigationSplitView`, `AdwPreferencesGroup`, `AdwEntryRow`, `GtkFileDialog`, and `AdwToastOverlay`.
- [`assets/appicon.svg`](assets/appicon.svg) — vector application icon for AppIcon itself.
- [`install.sh`](install.sh) — installer and uninstaller script for GNOME.
