use std::collections::HashMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::i18n::{self, Lang};

#[derive(Debug, Clone)]
pub struct DesktopEntry {
    pub path: PathBuf,
    pub file_name: String,
    pub name: String,
    pub comment: String,
    pub icon: String,
    pub exec: String,
    pub startup_wm_class: String,
}

pub fn data_home() -> PathBuf {
    if let Ok(xdg) = env::var("XDG_DATA_HOME") {
        let trimmed = xdg.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".local/share")
}

pub fn applications_dir() -> PathBuf {
    data_home().join("applications")
}

pub fn hicolor_dir() -> PathBuf {
    data_home().join("icons/hicolor")
}

/// Detect the primary language code from LC_ALL / LC_MESSAGES / LANG (e.g. "ru" from "ru_RU.UTF-8").
pub fn current_lang() -> Option<String> {
    for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(val) = env::var(var) {
            let trimmed = val.trim();
            if trimmed.is_empty() || trimmed == "C" || trimmed == "POSIX" {
                continue;
            }
            let base = trimmed.split('.').next().unwrap_or(trimmed);
            let lang = base.split('_').next().unwrap_or(base);
            if !lang.is_empty() {
                return Some(lang.to_string());
            }
        }
    }
    None
}

/// Derive a clean icon name from a `.desktop` filename stem.
/// Keeps ASCII alphanumeric characters, `-`, `_`, and `.` so simple names like
/// `aster` or `io.github.aster` remain unchanged while unusual characters are sanitized.
pub fn derived_icon_name(path: &Path) -> String {
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("custom-app");

    let mut out = String::with_capacity(stem.len());
    let mut prev_dash = false;
    for ch in stem.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' || ch == '.' {
            out.push(ch);
            prev_dash = false;
        } else if !prev_dash {
            out.push('-');
            prev_dash = true;
        }
    }

    let cleaned = out.trim_matches(|c| c == '-' || c == '.').to_string();
    if cleaned.is_empty() {
        "custom-app-icon".to_string()
    } else {
        cleaned
    }
}

pub fn list_desktop_entries(dir: &Path) -> Result<Vec<DesktopEntry>, String> {
    if !dir.exists() {
        return Ok(Vec::new());
    }

    let entries = fs::read_dir(dir)
        .map_err(|e| format!("Не удалось прочитать каталог {}: {e}", dir.display()))?;

    let lang = current_lang();
    let mut result = Vec::new();

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let is_desktop = path
            .extension()
            .and_then(|s| s.to_str())
            .map(|ext| ext.eq_ignore_ascii_case("desktop"))
            .unwrap_or(false);
        if !is_desktop {
            continue;
        }

        if let Ok(parsed) = parse_desktop_file(&path, lang.as_deref()) {
            result.push(parsed);
        }
    }

    result.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.file_name.to_lowercase().cmp(&b.file_name.to_lowercase()))
    });

    Ok(result)
}

pub fn parse_desktop_file(path: &Path, lang: Option<&str>) -> Result<DesktopEntry, String> {
    let content = fs::read_to_string(path)
        .map_err(|e| format!("Не удалось прочитать {}: {e}", path.display()))?;

    let mut in_desktop_entry = false;
    let mut kv: HashMap<String, String> = HashMap::new();

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            in_desktop_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_desktop_entry {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            kv.insert(k.trim().to_string(), v.trim().to_string());
        }
    }

    let file_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_string();

    let fallback_name = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Unknown")
        .to_string();

    let name = lookup_localized(&kv, "Name", lang).unwrap_or(fallback_name);
    let comment = lookup_localized(&kv, "Comment", lang).unwrap_or_default();
    let icon = kv.get("Icon").cloned().unwrap_or_default();
    let exec = kv.get("Exec").cloned().unwrap_or_default();
    let startup_wm_class = kv.get("StartupWMClass").cloned().unwrap_or_default();

    Ok(DesktopEntry {
        path: path.to_path_buf(),
        file_name,
        name,
        comment,
        icon,
        exec,
        startup_wm_class,
    })
}

/// Extract a likely `StartupWMClass` (Wayland `app_id` / X11 `WM_CLASS`) from a `.desktop` `Exec=` line.
/// Handles quoted paths, leading `env VAR=VAL`, and `flatpak run <app-id>`.
pub fn suggest_wm_class(exec: &str) -> Option<String> {
    let tokens = split_exec_tokens(exec);
    let mut i = 0;

    // Skip leading `env` and `KEY=VALUE` assignments.
    while i < tokens.len() {
        let tok = tokens[i].as_str();
        if tok == "env" || tok.ends_with("/env") {
            i += 1;
            continue;
        }
        if tok.contains('=') && !tok.starts_with('/') && !tok.starts_with('-') {
            i += 1;
            continue;
        }
        break;
    }

    let cmd = tokens.get(i)?;
    let bin = Path::new(cmd)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(cmd.as_str());

    if bin == "flatpak" {
        // Look for `flatpak run [options...] <app-id>`
        if let Some(run_pos) = tokens.iter().position(|t| t == "run") {
            for arg in &tokens[run_pos + 1..] {
                if !arg.starts_with('-') && arg.contains('.') {
                    return Some(arg.clone());
                }
            }
        }
        return None;
    }

    // Avoid suggesting generic interpreters/shells as a WMClass.
    if matches!(
        bin,
        "sh" | "bash" | "zsh" | "fish" | "dash" | "python" | "python3" | "xdg-open" | "gio"
    ) {
        return None;
    }

    if bin.is_empty() {
        None
    } else {
        Some(bin.to_string())
    }
}

fn split_exec_tokens(exec: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut in_single = false;
    let mut in_double = false;
    let mut escaped = false;

    for ch in exec.chars() {
        if escaped {
            current.push(ch);
            escaped = false;
            continue;
        }
        match ch {
            '\\' if !in_single => escaped = true,
            '\'' if !in_double => in_single = !in_single,
            '"' if !in_single => in_double = !in_double,
            c if c.is_whitespace() && !in_single && !in_double => {
                if !current.is_empty() {
                    tokens.push(std::mem::take(&mut current));
                }
            }
            c => current.push(c),
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}

fn lookup_localized(kv: &HashMap<String, String>, key: &str, lang: Option<&str>) -> Option<String> {
    if let Some(l) = lang {
        let loc_key = format!("{key}[{l}]");
        if let Some(v) = kv.get(&loc_key) {
            if !v.is_empty() {
                return Some(v.clone());
            }
        }
    }
    kv.get(key).cloned()
}

/// Update `Name`, `Comment`, `StartupWMClass`, and optionally `Icon` in the `[Desktop Entry]` section
/// while preserving all other keys, comments, and additional sections.
pub fn update_desktop_file(
    path: &Path,
    new_name: &str,
    new_comment: &str,
    new_wm_class: &str,
    new_icon: Option<&str>,
) -> Result<(), String> {
    let content = fs::read_to_string(path)
        .map_err(|e| format!("Не удалось прочитать {}: {e}", path.display()))?;

    let lang = current_lang();
    let updated = apply_desktop_edits(
        &content,
        new_name.trim(),
        new_comment.trim(),
        new_wm_class.trim(),
        new_icon,
        lang.as_deref(),
    );

    fs::write(path, updated)
        .map_err(|e| format!("Не удалось сохранить {}: {e}", path.display()))?;

    if let Some(parent) = path.parent() {
        update_desktop_database(parent);
    }

    Ok(())
}

fn apply_desktop_edits(
    content: &str,
    new_name: &str,
    new_comment: &str,
    new_wm_class: &str,
    new_icon: Option<&str>,
    lang: Option<&str>,
) -> String {
    let name_loc_key = lang.map(|l| format!("Name[{l}]"));
    let comment_loc_key = lang.map(|l| format!("Comment[{l}]"));

    let mut out_lines: Vec<String> = Vec::new();
    let mut in_desktop_entry = false;
    let mut saw_desktop_entry = false;
    let mut wrote_name = false;
    let mut wrote_comment = false;
    let mut wrote_wm_class = false;
    let mut wrote_icon = false;

    let flush_missing = |out: &mut Vec<String>,
                         wrote_name: &mut bool,
                         wrote_comment: &mut bool,
                         wrote_wm_class: &mut bool,
                         wrote_icon: &mut bool| {
        if !*wrote_name && !new_name.is_empty() {
            out.push(format!("Name={new_name}"));
            *wrote_name = true;
        }
        if !*wrote_comment && !new_comment.is_empty() {
            out.push(format!("Comment={new_comment}"));
            *wrote_comment = true;
        }
        if !*wrote_wm_class && !new_wm_class.is_empty() {
            out.push(format!("StartupWMClass={new_wm_class}"));
            *wrote_wm_class = true;
        }
        if !*wrote_icon {
            if let Some(icon) = new_icon {
                if !icon.is_empty() {
                    out.push(format!("Icon={icon}"));
                }
                *wrote_icon = true;
            }
        }
    };

    for raw_line in content.lines() {
        let trimmed = raw_line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            if in_desktop_entry {
                flush_missing(
                    &mut out_lines,
                    &mut wrote_name,
                    &mut wrote_comment,
                    &mut wrote_wm_class,
                    &mut wrote_icon,
                );
            }
            in_desktop_entry = trimmed == "[Desktop Entry]";
            if in_desktop_entry {
                saw_desktop_entry = true;
            }
            out_lines.push(raw_line.to_string());
            continue;
        }

        if in_desktop_entry && !trimmed.is_empty() && !trimmed.starts_with('#') {
            if let Some((k, _)) = raw_line.split_once('=') {
                let key = k.trim();
                if key == "Name" {
                    out_lines.push(format!("Name={new_name}"));
                    wrote_name = true;
                    continue;
                }
                if name_loc_key.as_deref() == Some(key) {
                    out_lines.push(format!("{key}={new_name}"));
                    continue;
                }
                if key == "Comment" {
                    if !new_comment.is_empty() {
                        out_lines.push(format!("Comment={new_comment}"));
                    }
                    wrote_comment = true;
                    continue;
                }
                if comment_loc_key.as_deref() == Some(key) {
                    if !new_comment.is_empty() {
                        out_lines.push(format!("{key}={new_comment}"));
                    }
                    continue;
                }
                if key == "StartupWMClass" {
                    if !new_wm_class.is_empty() {
                        out_lines.push(format!("StartupWMClass={new_wm_class}"));
                    }
                    wrote_wm_class = true;
                    continue;
                }
                if key == "Icon" {
                    if let Some(icon) = new_icon {
                        if !icon.is_empty() {
                            out_lines.push(format!("Icon={icon}"));
                        }
                        wrote_icon = true;
                        continue;
                    }
                }
            }
        }

        out_lines.push(raw_line.to_string());
    }

    if in_desktop_entry {
        flush_missing(
            &mut out_lines,
            &mut wrote_name,
            &mut wrote_comment,
            &mut wrote_wm_class,
            &mut wrote_icon,
        );
    } else if !saw_desktop_entry {
        out_lines.push("[Desktop Entry]".to_string());
        out_lines.push("Type=Application".to_string());
        flush_missing(
            &mut out_lines,
            &mut wrote_name,
            &mut wrote_comment,
            &mut wrote_wm_class,
            &mut wrote_icon,
        );
    }

    let mut result = out_lines.join("\n");
    result.push('\n');
    result
}

pub fn update_desktop_database(dir: &Path) {
    let _ = Command::new("update-desktop-database").arg(dir).status();
}

/// Update only the `Icon=` key inside `[Desktop Entry]` (removing it if `new_icon` is empty)
/// while leaving all other keys and sections untouched.
pub fn update_desktop_icon_only(path: &Path, new_icon: &str) -> Result<(), String> {
    let content = fs::read_to_string(path)
        .map_err(|e| format!("Failed to read {}: {e}", path.display()))?;

    let updated = apply_icon_only_edit(&content, new_icon.trim());

    fs::write(path, updated)
        .map_err(|e| format!("Failed to save {}: {e}", path.display()))?;

    if let Some(parent) = path.parent() {
        update_desktop_database(parent);
    }

    Ok(())
}

fn apply_icon_only_edit(content: &str, new_icon: &str) -> String {
    let mut out_lines: Vec<String> = Vec::new();
    let mut in_desktop_entry = false;
    let mut wrote_icon = false;

    for raw_line in content.lines() {
        let trimmed = raw_line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            if in_desktop_entry && !wrote_icon && !new_icon.is_empty() {
                out_lines.push(format!("Icon={new_icon}"));
                wrote_icon = true;
            }
            in_desktop_entry = trimmed == "[Desktop Entry]";
            out_lines.push(raw_line.to_string());
            continue;
        }

        if in_desktop_entry && !trimmed.is_empty() && !trimmed.starts_with('#') {
            if let Some((k, _)) = raw_line.split_once('=') {
                if k.trim() == "Icon" {
                    if !new_icon.is_empty() {
                        out_lines.push(format!("Icon={new_icon}"));
                    }
                    wrote_icon = true;
                    continue;
                }
            }
        }

        out_lines.push(raw_line.to_string());
    }

    if in_desktop_entry && !wrote_icon && !new_icon.is_empty() {
        out_lines.push(format!("Icon={new_icon}"));
    }

    let mut result = out_lines.join("\n");
    result.push('\n');
    result
}

pub struct NewDesktopSpec<'a> {
    pub file_name: &'a str,
    pub name: &'a str,
    pub comment: &'a str,
    pub exec: &'a str,
    pub startup_wm_class: &'a str,
    pub terminal: bool,
}

/// Convert an arbitrary name or binary stem into a clean lowercase `.desktop` filename stem.
pub fn slugify_desktop_stem(input: &str) -> String {
    let trimmed = input.trim();
    let stripped = trimmed
        .strip_suffix(".desktop")
        .or_else(|| trimmed.strip_suffix(".DESKTOP"))
        .or_else(|| trimmed.strip_suffix(".AppImage"))
        .or_else(|| trimmed.strip_suffix(".appimage"))
        .or_else(|| trimmed.strip_suffix(".sh"))
        .unwrap_or(trimmed);

    let mut out = String::with_capacity(stripped.len());
    let mut prev_dash = false;
    for ch in stripped.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' || ch == '.' {
            out.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash {
            out.push('-');
            prev_dash = true;
        }
    }
    out.trim_matches(|c| c == '-' || c == '.').to_string()
}

/// Normalize a user-supplied `.desktop` filename (with or without `.desktop`), preserving valid case.
pub fn normalize_desktop_filename(input: &str) -> Option<String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }
    // Strip any leading directory components if the user pasted a path
    let base = trimmed.rsplit(['/', '\\']).next().unwrap_or(trimmed);
    let stem = if base.len() > 8 && base[base.len() - 8..].eq_ignore_ascii_case(".desktop") {
        &base[..base.len() - 8]
    } else {
        base
    };

    let mut out = String::with_capacity(stem.len());
    let mut prev_dash = false;
    for ch in stem.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' || ch == '.' || ch == '-' {
            out.push(ch);
            prev_dash = ch == '-';
        } else if !prev_dash {
            out.push('-');
            prev_dash = true;
        }
    }

    let cleaned = out.trim_matches(|c| c == '-' || c == '.');
    if cleaned.is_empty() {
        None
    } else {
        Some(format!("{cleaned}.desktop"))
    }
}

/// Pick a collision-free `<stem>.desktop` filename inside `dir`.
pub fn unique_desktop_filename(dir: &Path, raw_stem: &str) -> String {
    let base = {
        let s = slugify_desktop_stem(raw_stem);
        if s.is_empty() {
            "custom-app".to_string()
        } else {
            s
        }
    };

    let first = format!("{base}.desktop");
    if !dir.join(&first).exists() {
        return first;
    }

    for n in 2..1000 {
        let candidate = format!("{base}-{n}.desktop");
        if !dir.join(&candidate).exists() {
            return candidate;
        }
    }
    first
}

/// Format an executable path for the `Exec=` field, quoting it if it contains spaces or special characters.
pub fn format_exec_path(path: &Path) -> String {
    let raw = path.to_string_lossy();
    if raw.chars().any(|c| c.is_whitespace() || c == '"' || c == '\'') {
        let escaped = raw.replace('\\', "\\\\").replace('"', "\\\"");
        format!("\"{escaped}\"")
    } else {
        raw.into_owned()
    }
}

/// Create a new `.desktop` file in `dir`, refusing to overwrite an existing file.
pub fn create_desktop_file(
    dir: &Path,
    spec: &NewDesktopSpec<'_>,
    lang: Lang,
) -> Result<PathBuf, String> {
    let file_name = normalize_desktop_filename(spec.file_name)
        .ok_or_else(|| i18n::tr(lang).err_empty_filename.to_string())?;

    let name = spec.name.trim();
    if name.is_empty() {
        return Err(i18n::tr(lang).err_empty_name.to_string());
    }

    let exec = spec.exec.trim();
    if exec.is_empty() {
        return Err(i18n::tr(lang).err_empty_exec.to_string());
    }

    fs::create_dir_all(dir)
        .map_err(|e| format!("Failed to create {}: {e}", dir.display()))?;

    let target_path = dir.join(&file_name);
    if target_path.exists() {
        return Err(i18n::fmt_desktop_already_exists(lang, &file_name));
    }

    let mut lines = vec![
        "[Desktop Entry]".to_string(),
        "Version=1.0".to_string(),
        "Type=Application".to_string(),
        format!("Name={name}"),
    ];

    let comment = spec.comment.trim();
    if !comment.is_empty() {
        lines.push(format!("Comment={comment}"));
    }

    lines.push(format!("Exec={exec}"));
    lines.push(format!(
        "Terminal={}",
        if spec.terminal { "true" } else { "false" }
    ));
    lines.push("StartupNotify=true".to_string());

    let wm_class = spec.startup_wm_class.trim();
    if !wm_class.is_empty() {
        lines.push(format!("StartupWMClass={wm_class}"));
    }

    let mut content = lines.join("\n");
    content.push('\n');

    fs::write(&target_path, content)
        .map_err(|e| format!("Failed to write {}: {e}", target_path.display()))?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&target_path, fs::Permissions::from_mode(0o644));
    }

    update_desktop_database(dir);

    Ok(target_path)
}

/// Delete an existing `.desktop` file and refresh the desktop database.
pub fn delete_desktop_file(path: &Path) -> Result<(), String> {
    let parent = path.parent().map(Path::to_path_buf);
    fs::remove_file(path)
        .map_err(|e| format!("Failed to delete {}: {e}", path.display()))?;

    if let Some(dir) = parent {
        update_desktop_database(&dir);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_derived_icon_name() {
        assert_eq!(derived_icon_name(Path::new("/a/b/aster.desktop")), "aster");
        assert_eq!(
            derived_icon_name(Path::new("/a/b/io.github.aster.desktop")),
            "io.github.aster"
        );
        assert_eq!(
            derived_icon_name(Path::new("/a/b/Battle\u{2024}net.desktop")),
            "Battle-net"
        );
        assert_eq!(
            derived_icon_name(Path::new("/a/b/My Cool App!.desktop")),
            "My-Cool-App"
        );
    }

    #[test]
    fn test_apply_desktop_edits_preserves_other_sections() {
        let input = "\
[Desktop Entry]
Type=Application
Name=Old Name
Name[ru]=Старое имя
Comment=Old comment
Comment[ru]=Старое описание
Exec=/usr/bin/foo
Icon=old-icon

[Desktop Action new-window]
Name=New Window
Exec=/usr/bin/foo --new-window
";
        let updated = apply_desktop_edits(input, "New Name", "New Desc", "foo-app", Some("foo"), Some("ru"));
        assert!(updated.contains("Name=New Name\n"));
        assert!(updated.contains("Name[ru]=New Name\n"));
        assert!(updated.contains("Comment=New Desc\n"));
        assert!(updated.contains("Comment[ru]=New Desc\n"));
        assert!(updated.contains("StartupWMClass=foo-app\n"));
        assert!(updated.contains("Icon=foo\n"));
        assert!(updated.contains("[Desktop Action new-window]\nName=New Window\n"));
    }

    #[test]
    fn test_apply_desktop_edits_inserts_missing_keys() {
        let input = "[Desktop Entry]\nType=Application\nExec=/usr/bin/bar\n";
        let updated = apply_desktop_edits(input, "Bar", "Bar desc", "bar-bin", Some("bar"), None);
        assert!(updated.contains("Name=Bar\n"));
        assert!(updated.contains("Comment=Bar desc\n"));
        assert!(updated.contains("StartupWMClass=bar-bin\n"));
        assert!(updated.contains("Icon=bar\n"));
    }

    #[test]
    fn test_suggest_wm_class() {
        assert_eq!(
            suggest_wm_class("/home/ijin/Antigravity-x64/antigravity-app %U").as_deref(),
            Some("antigravity-app")
        );
        assert_eq!(
            suggest_wm_class("env FOO=1 \"/opt/My App/my-app\" --flag").as_deref(),
            Some("my-app")
        );
        assert_eq!(
            suggest_wm_class("/usr/bin/flatpak run --branch=stable io.github.aster @@u %U @@")
                .as_deref(),
            Some("io.github.aster")
        );
        assert_eq!(suggest_wm_class("sh -c 'echo hi'"), None);
    }

    #[test]
    fn test_apply_icon_only_edit() {
        let input = "[Desktop Entry]\nName=App\nIcon=new-icon\nExec=/usr/bin/app\n";
        let restored = apply_icon_only_edit(input, "orig-icon");
        assert!(restored.contains("Icon=orig-icon\n"));
        assert!(restored.contains("Name=App\n"));

        let removed = apply_icon_only_edit(input, "");
        assert!(!removed.contains("Icon="));
        assert!(removed.contains("Name=App\n"));
    }

    #[test]
    fn test_slugify_and_normalize_filename() {
        assert_eq!(slugify_desktop_stem("My Cool App!"), "my-cool-app");
        assert_eq!(slugify_desktop_stem("Telegram.AppImage"), "telegram");
        assert_eq!(
            normalize_desktop_filename("my-tool").as_deref(),
            Some("my-tool.desktop")
        );
        assert_eq!(
            normalize_desktop_filename("My Tool.desktop").as_deref(),
            Some("My-Tool.desktop")
        );
        assert_eq!(normalize_desktop_filename("   "), None);
    }

    #[test]
    fn test_format_exec_path() {
        assert_eq!(
            format_exec_path(Path::new("/opt/app/run")),
            "/opt/app/run"
        );
        assert_eq!(
            format_exec_path(Path::new("/home/user/My Apps/app.AppImage")),
            "\"/home/user/My Apps/app.AppImage\""
        );
    }

    #[test]
    fn test_create_and_delete_desktop_file() {
        let dir = std::env::temp_dir().join("appicon_test_create_delete");
        let _ = fs::remove_dir_all(&dir);

        let spec = NewDesktopSpec {
            file_name: "demo-tool",
            name: "Demo Tool",
            comment: "Helpful utility",
            exec: "/usr/local/bin/demo-tool",
            startup_wm_class: "demo-tool",
            terminal: true,
        };

        let created = create_desktop_file(&dir, &spec, Lang::En).expect("create should succeed");
        assert_eq!(created, dir.join("demo-tool.desktop"));
        assert!(created.is_file());

        // Refuses to overwrite existing file
        assert!(create_desktop_file(&dir, &spec, Lang::En).is_err());

        // unique_desktop_filename picks -2 when demo-tool.desktop exists
        assert_eq!(unique_desktop_filename(&dir, "Demo Tool"), "demo-tool-2.desktop");

        let parsed = parse_desktop_file(&created, None).expect("parse should succeed");
        assert_eq!(parsed.name, "Demo Tool");
        assert_eq!(parsed.comment, "Helpful utility");
        assert_eq!(parsed.exec, "/usr/local/bin/demo-tool");
        assert_eq!(parsed.startup_wm_class, "demo-tool");

        let raw = fs::read_to_string(&created).unwrap();
        assert!(raw.contains("Terminal=true\n"));

        delete_desktop_file(&created).expect("delete should succeed");
        assert!(!created.exists());

        let _ = fs::remove_dir_all(&dir);
    }
}
