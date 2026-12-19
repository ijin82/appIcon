use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use crate::desktop;
use crate::i18n::Lang;
use crate::icons;

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub language: Lang,
}

#[derive(Debug, Clone)]
pub struct IconBackupMeta {
    pub original_icon: String,
    pub installed_icon_name: String,
}

pub fn config_dir() -> PathBuf {
    if let Ok(xdg) = env::var("XDG_CONFIG_HOME") {
        let trimmed = xdg.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed).join("appicon");
        }
    }
    dirs::config_dir()
        .unwrap_or_else(|| {
            dirs::home_dir()
                .unwrap_or_else(|| PathBuf::from("."))
                .join(".config")
        })
        .join("appicon")
}

pub fn config_file_path() -> PathBuf {
    config_dir().join("config.ini")
}

pub fn backups_dir() -> PathBuf {
    config_dir().join("backups")
}

pub fn load_config() -> AppConfig {
    load_config_from(&config_file_path())
}

pub fn load_config_from(path: &Path) -> AppConfig {
    let mut language = Lang::detect_system();
    if let Ok(content) = fs::read_to_string(path) {
        for raw_line in content.lines() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = line.split_once('=') {
                if k.trim() == "language" {
                    if let Some(parsed) = Lang::from_code(v) {
                        language = parsed;
                    }
                }
            }
        }
    }
    AppConfig { language }
}

pub fn save_config(cfg: &AppConfig) -> Result<(), String> {
    save_config_to(cfg, &config_file_path())
}

pub fn save_config_to(cfg: &AppConfig, path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create {}: {e}", parent.display()))?;
    }
    let content = format!("language={}\n", cfg.language.code());
    fs::write(path, content).map_err(|e| format!("Failed to write {}: {e}", path.display()))
}

/// Stable directory name for a `.desktop` file's backup.
pub fn backup_key_for_desktop(desktop_path: &Path) -> String {
    desktop::derived_icon_name(desktop_path)
}

pub fn backup_dir_for(backups_root: &Path, desktop_path: &Path) -> PathBuf {
    backups_root.join(backup_key_for_desktop(desktop_path))
}

pub fn has_backup(desktop_path: &Path) -> bool {
    has_backup_in(&backups_dir(), desktop_path)
}

pub fn has_backup_in(backups_root: &Path, desktop_path: &Path) -> bool {
    backup_dir_for(backups_root, desktop_path)
        .join("meta.ini")
        .is_file()
}

pub fn read_backup_meta(backups_root: &Path, desktop_path: &Path) -> Option<IconBackupMeta> {
    let meta_path = backup_dir_for(backups_root, desktop_path).join("meta.ini");
    let content = fs::read_to_string(meta_path).ok()?;
    let mut original_icon = String::new();
    let mut installed_icon_name = String::new();
    let mut saw_installed = false;

    for raw_line in content.lines() {
        if let Some((k, v)) = raw_line.split_once('=') {
            match k.trim() {
                "original_icon" => original_icon = v.trim().to_string(),
                "installed_icon_name" => {
                    installed_icon_name = v.trim().to_string();
                    saw_installed = true;
                }
                _ => {}
            }
        }
    }

    if !saw_installed || installed_icon_name.is_empty() {
        return None;
    }

    Some(IconBackupMeta {
        original_icon,
        installed_icon_name,
    })
}

/// Save a backup of the original icon state before installing a new icon.
/// If a backup already exists for this `.desktop` entry, it is preserved untouched
/// so restoring always reverts to the true original icon.
pub fn ensure_backup_before_install(
    desktop_path: &Path,
    original_icon: &str,
    installed_icon_name: &str,
    hicolor_dir: &Path,
) -> Result<(), String> {
    ensure_backup_before_install_in(
        &backups_dir(),
        desktop_path,
        original_icon,
        installed_icon_name,
        hicolor_dir,
    )
}

pub fn ensure_backup_before_install_in(
    backups_root: &Path,
    desktop_path: &Path,
    original_icon: &str,
    installed_icon_name: &str,
    hicolor_dir: &Path,
) -> Result<(), String> {
    let bdir = backup_dir_for(backups_root, desktop_path);
    let meta_path = bdir.join("meta.ini");
    if meta_path.is_file() {
        // Keep the original backup intact across multiple edits.
        return Ok(());
    }

    fs::create_dir_all(&bdir).map_err(|e| format!("Failed to create {}: {e}", bdir.display()))?;

    // Back up any existing user hicolor files that will be overwritten by `installed_icon_name`.
    let hicolor_backup = bdir.join("hicolor");
    let rel_paths = hicolor_relative_paths(installed_icon_name);
    for rel in rel_paths {
        let src = hicolor_dir.join(&rel);
        if src.is_file() {
            let dst = hicolor_backup.join(&rel);
            if let Some(parent) = dst.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed to create {}: {e}", parent.display()))?;
            }
            fs::copy(&src, &dst)
                .map_err(|e| format!("Failed to back up {}: {e}", src.display()))?;
        }
    }

    let meta_content = format!(
        "original_icon={original_icon}\ninstalled_icon_name={installed_icon_name}\n"
    );
    fs::write(&meta_path, meta_content)
        .map_err(|e| format!("Failed to write {}: {e}", meta_path.display()))?;

    Ok(())
}

/// Restore the original icon from backup, removing installed hicolor files,
/// putting back any pre-existing hicolor files, and returning the original `Icon=` value.
pub fn restore_original_icon(desktop_path: &Path, hicolor_dir: &Path) -> Result<String, String> {
    restore_original_icon_in(&backups_dir(), desktop_path, hicolor_dir)
}

pub fn restore_original_icon_in(
    backups_root: &Path,
    desktop_path: &Path,
    hicolor_dir: &Path,
) -> Result<String, String> {
    let meta = read_backup_meta(backups_root, desktop_path)
        .ok_or_else(|| "No backup found for this application.".to_string())?;

    let bdir = backup_dir_for(backups_root, desktop_path);
    let hicolor_backup = bdir.join("hicolor");

    // 1. Remove files installed by AppIcon for `installed_icon_name`.
    for rel in hicolor_relative_paths(&meta.installed_icon_name) {
        let target = hicolor_dir.join(&rel);
        if target.is_file() {
            let _ = fs::remove_file(&target);
        }

        // 2. Restore pre-existing user hicolor file if one was backed up.
        let backed_up = hicolor_backup.join(&rel);
        if backed_up.is_file() {
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed to create {}: {e}", parent.display()))?;
            }
            fs::copy(&backed_up, &target)
                .map_err(|e| format!("Failed to restore {}: {e}", target.display()))?;
        }
    }

    icons::refresh_icon_cache(hicolor_dir);

    // 3. Remove backup directory since we are back to original state.
    let _ = fs::remove_dir_all(&bdir);

    Ok(meta.original_icon)
}

/// Remove any saved icon backup directory for `desktop_path` (used when deleting a `.desktop` file).
pub fn remove_backup(desktop_path: &Path) {
    remove_backup_in(&backups_dir(), desktop_path);
}

pub fn remove_backup_in(backups_root: &Path, desktop_path: &Path) {
    let bdir = backup_dir_for(backups_root, desktop_path);
    if bdir.exists() {
        let _ = fs::remove_dir_all(&bdir);
    }
}

fn hicolor_relative_paths(icon_name: &str) -> Vec<PathBuf> {
    let mut paths = Vec::with_capacity(icons::ICON_SIZES.len() + 1);
    paths.push(PathBuf::from(format!("scalable/apps/{icon_name}.svg")));
    for &size in icons::ICON_SIZES {
        paths.push(PathBuf::from(format!("{size}x{size}/apps/{icon_name}.png")));
    }
    paths
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_config_roundtrip() {
        let tmp = std::env::temp_dir().join("appicon_test_config_roundtrip.ini");
        let _ = fs::remove_file(&tmp);

        save_config_to(&AppConfig { language: Lang::Ru }, &tmp).unwrap();
        assert_eq!(load_config_from(&tmp).language, Lang::Ru);

        save_config_to(&AppConfig { language: Lang::En }, &tmp).unwrap();
        assert_eq!(load_config_from(&tmp).language, Lang::En);

        let _ = fs::remove_file(&tmp);
    }

    #[test]
    fn test_backup_and_restore_preserves_preexisting_hicolor() {
        let root = std::env::temp_dir().join("appicon_test_backup_restore");
        let _ = fs::remove_dir_all(&root);
        let backups = root.join("backups");
        let hicolor = root.join("hicolor");
        let desktop_path = root.join("demo.desktop");

        // Create a pre-existing user hicolor icon
        let existing_png = hicolor.join("128x128/apps/demo.png");
        fs::create_dir_all(existing_png.parent().unwrap()).unwrap();
        fs::write(&existing_png, b"ORIGINAL_PNG").unwrap();

        // First backup should record original_icon and copy existing_png
        ensure_backup_before_install_in(&backups, &desktop_path, "orig-icon", "demo", &hicolor)
            .unwrap();
        assert!(has_backup_in(&backups, &desktop_path));

        // Simulate overwriting hicolor icon + adding an SVG
        fs::write(&existing_png, b"NEW_PNG").unwrap();
        let new_svg = hicolor.join("scalable/apps/demo.svg");
        fs::create_dir_all(new_svg.parent().unwrap()).unwrap();
        fs::write(&new_svg, b"<svg/>").unwrap();

        // Second backup call must NOT overwrite the original backup
        ensure_backup_before_install_in(&backups, &desktop_path, "demo", "demo", &hicolor)
            .unwrap();

        // Restore should bring back ORIGINAL_PNG, delete new_svg, and return "orig-icon"
        let orig = restore_original_icon_in(&backups, &desktop_path, &hicolor).unwrap();
        assert_eq!(orig, "orig-icon");
        assert_eq!(fs::read(&existing_png).unwrap(), b"ORIGINAL_PNG");
        assert!(!new_svg.exists());
        assert!(!has_backup_in(&backups, &desktop_path));

        let _ = fs::remove_dir_all(&root);
    }
}
