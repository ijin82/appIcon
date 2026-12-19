use crate::desktop;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    Ru,
}

impl Lang {
    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Ru => "ru",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code.trim().to_ascii_lowercase().as_str() {
            "en" => Some(Lang::En),
            "ru" => Some(Lang::Ru),
            _ => None,
        }
    }

    pub fn detect_system() -> Self {
        match desktop::current_lang().as_deref() {
            Some("ru") => Lang::Ru,
            _ => Lang::En,
        }
    }

    pub fn toggled(self) -> Self {
        match self {
            Lang::En => Lang::Ru,
            Lang::Ru => Lang::En,
        }
    }
}

pub struct Strings {
    // Sidebar
    pub sidebar_title: &'static str,
    pub new_shortcut_tooltip: &'static str,
    pub refresh_tooltip: &'static str,
    pub search_placeholder: &'static str,

    // Header / Language switcher
    pub editor_page_title: &'static str,
    pub lang_btn_label: &'static str,
    pub lang_btn_tooltip: &'static str,

    // Empty state
    pub empty_title: &'static str,
    pub empty_description: &'static str,

    // Icon card & group
    pub icon_group_title: &'static str,
    pub icon_group_desc: &'static str,
    pub choose_image_btn: &'static str,
    pub cancel_staged_btn: &'static str,
    pub export_icon_btn: &'static str,
    pub export_icon_tooltip: &'static str,
    pub restore_original_btn: &'static str,
    pub restore_original_tooltip: &'static str,
    pub icon_not_set: &'static str,

    // Desktop properties group
    pub props_group_title: &'static str,
    pub props_group_desc: &'static str,
    pub name_row_title: &'static str,
    pub comment_row_title: &'static str,
    pub wm_class_row_title: &'static str,
    pub auto_wm_tooltip: &'static str,

    // Location / Info group
    pub info_group_title: &'static str,
    pub file_path_title: &'static str,
    pub exec_title: &'static str,
    pub icon_name_title: &'static str,
    pub hicolor_dir_title: &'static str,

    // Save & Delete buttons
    pub save_btn_label: &'static str,
    pub save_icon_btn_label: &'static str,
    pub delete_shortcut_btn: &'static str,

    // New shortcut dialog
    pub new_dialog_title: &'static str,
    pub new_cancel_btn: &'static str,
    pub new_create_btn: &'static str,
    pub new_file_name_title: &'static str,
    pub new_exec_title: &'static str,
    pub new_browse_exec_tooltip: &'static str,
    pub new_exec_picker_title: &'static str,
    pub new_terminal_title: &'static str,
    pub new_terminal_subtitle: &'static str,

    // Delete confirmation dialog
    pub delete_dialog_heading: &'static str,
    pub delete_remove_icons_check: &'static str,
    pub delete_cancel_btn: &'static str,
    pub delete_confirm_btn: &'static str,

    // File dialogs
    pub picker_filter_name: &'static str,
    pub picker_title: &'static str,
    pub export_dialog_title: &'static str,

    // Toasts & errors
    pub err_empty_name: &'static str,
    pub err_empty_exec: &'static str,
    pub err_empty_filename: &'static str,
    pub err_no_wm_class: &'static str,
    pub err_icon_not_found: &'static str,
    pub toast_desktop_updated: &'static str,
    pub toast_icon_restored: &'static str,
    pub toast_shortcut_created: &'static str,
    pub toast_shortcut_deleted: &'static str,
}

pub const EN: Strings = Strings {
    sidebar_title: "Applications",
    new_shortcut_tooltip: "Create new shortcut…",
    refresh_tooltip: "Refresh .desktop list",
    search_placeholder: "Search applications…",

    editor_page_title: "Editor",
    lang_btn_label: "EN",
    lang_btn_tooltip: "Switch language (English / Русский)",

    empty_title: "Select an Application",
    empty_description: "Choose a .desktop file from ~/.local/share/applications on the left to edit its name, description, and icon.",

    icon_group_title: "Application Icon",
    icon_group_desc: "Supports SVG and raster images from 500×500 px. Non-square images are center-cropped to a square and generated in 16–512 px sizes.",
    choose_image_btn: "Choose Image…",
    cancel_staged_btn: "Cancel",
    export_icon_btn: "Export…",
    export_icon_tooltip: "Save a copy of the current icon",
    restore_original_btn: "Restore Original",
    restore_original_tooltip: "Revert to the original icon saved before editing",
    icon_not_set: "No icon set. Choose a PNG/JPG/WebP (≥ 500×500) or SVG.",

    props_group_title: ".desktop Properties",
    props_group_desc: "StartupWMClass links a running window to its icon in Dash to Dock and Alt+Tab when the binary name differs from the .desktop filename.",
    name_row_title: "Name (Name)",
    comment_row_title: "Description (Comment)",
    wm_class_row_title: "Window Class (StartupWMClass)",
    auto_wm_tooltip: "Detect binary name from Exec",

    info_group_title: "Locations",
    file_path_title: ".desktop File",
    exec_title: "Launch Command (Exec)",
    icon_name_title: "System Icon Name (Icon)",
    hicolor_dir_title: "Icon Theme Directory",

    save_btn_label: "Save Changes",
    save_icon_btn_label: "Save & Install Icon",
    delete_shortcut_btn: "Delete Shortcut…",

    new_dialog_title: "New Shortcut",
    new_cancel_btn: "Cancel",
    new_create_btn: "Create",
    new_file_name_title: "File Name (.desktop)",
    new_exec_title: "Launch Command (Exec)",
    new_browse_exec_tooltip: "Choose executable file…",
    new_exec_picker_title: "Choose Executable",
    new_terminal_title: "Run in Terminal",
    new_terminal_subtitle: "Enable for console utilities and scripts",

    delete_dialog_heading: "Delete Shortcut?",
    delete_remove_icons_check: "Also delete installed custom icons from hicolor",
    delete_cancel_btn: "Cancel",
    delete_confirm_btn: "Delete",

    picker_filter_name: "Images (PNG, SVG, JPG, WebP)",
    picker_title: "Choose Icon Image",
    export_dialog_title: "Export Icon",

    err_empty_name: "Name cannot be empty.",
    err_empty_exec: "Launch command (Exec) cannot be empty.",
    err_empty_filename: "File name cannot be empty.",
    err_no_wm_class: "Could not detect binary name from Exec",
    err_icon_not_found: "Could not find an icon file to export.",
    toast_desktop_updated: ".desktop properties updated",
    toast_icon_restored: "Original icon restored",
    toast_shortcut_created: "Shortcut created",
    toast_shortcut_deleted: "Shortcut deleted",
};

pub const RU: Strings = Strings {
    sidebar_title: "Приложения",
    new_shortcut_tooltip: "Создать новый ярлык…",
    refresh_tooltip: "Обновить список .desktop",
    search_placeholder: "Поиск приложений…",

    editor_page_title: "Редактор",
    lang_btn_label: "RU",
    lang_btn_tooltip: "Переключить язык (Русский / English)",

    empty_title: "Выберите приложение",
    empty_description: "Выберите .desktop-файл из ~/.local/share/applications в списке слева, чтобы изменить его название, описание и иконку.",

    icon_group_title: "Иконка приложения",
    icon_group_desc: "Поддерживаются SVG и растровые изображения от 500×500 px. Из неквадратных изображений вырезается максимальный центральный квадрат и генерируются размеры 16–512 px.",
    choose_image_btn: "Выбрать картинку…",
    cancel_staged_btn: "Отменить",
    export_icon_btn: "Экспорт…",
    export_icon_tooltip: "Сохранить копию текущей иконки",
    restore_original_btn: "Вернуть оригинал",
    restore_original_tooltip: "Откатить иконку к оригиналу, сохранённому до изменения",
    icon_not_set: "Иконка не задана. Выберите PNG/JPG/WebP (от 500×500) или SVG.",

    props_group_title: "Параметры .desktop",
    props_group_desc: "StartupWMClass связывает запущенное окно с иконкой в Dash to Dock и Alt+Tab, если имя бинарника отличается от имени .desktop-файла.",
    name_row_title: "Название (Name)",
    comment_row_title: "Описание (Comment)",
    wm_class_row_title: "Класс окна (StartupWMClass)",
    auto_wm_tooltip: "Подставить имя бинарника из Exec",

    info_group_title: "Расположение",
    file_path_title: "Файл .desktop",
    exec_title: "Команда запуска (Exec)",
    icon_name_title: "Системное имя иконки (Icon)",
    hicolor_dir_title: "Каталог иконок",

    save_btn_label: "Сохранить изменения",
    save_icon_btn_label: "Сохранить и установить иконку",
    delete_shortcut_btn: "Удалить ярлык…",

    new_dialog_title: "Новый ярлык",
    new_cancel_btn: "Отмена",
    new_create_btn: "Создать",
    new_file_name_title: "Имя файла (.desktop)",
    new_exec_title: "Команда запуска (Exec)",
    new_browse_exec_tooltip: "Выбрать исполняемый файл…",
    new_exec_picker_title: "Выберите исполняемый файл",
    new_terminal_title: "Запускать в терминале",
    new_terminal_subtitle: "Включите для консольных утилит и скриптов",

    delete_dialog_heading: "Удалить ярлык?",
    delete_remove_icons_check: "Также удалить установленные иконки из hicolor",
    delete_cancel_btn: "Отмена",
    delete_confirm_btn: "Удалить",

    picker_filter_name: "Изображения (PNG, SVG, JPG, WebP)",
    picker_title: "Выберите изображение для иконки",
    export_dialog_title: "Экспортировать иконку",

    err_empty_name: "Название не может быть пустым.",
    err_empty_exec: "Команда запуска (Exec) не может быть пустой.",
    err_empty_filename: "Имя файла не может быть пустым.",
    err_no_wm_class: "Не удалось определить имя бинарника из Exec",
    err_icon_not_found: "Не удалось найти файл текущей иконки для экспорта.",
    toast_desktop_updated: "Параметры .desktop обновлены",
    toast_icon_restored: "Оригинальная иконка восстановлена",
    toast_shortcut_created: "Ярлык создан",
    toast_shortcut_deleted: "Ярлык удалён",
};

pub fn tr(lang: Lang) -> &'static Strings {
    match lang {
        Lang::En => &EN,
        Lang::Ru => &RU,
    }
}

pub fn fmt_current_icon(lang: Lang, icon: &str) -> String {
    match lang {
        Lang::En => format!("Current icon: {icon}"),
        Lang::Ru => format!("Текущая иконка: {icon}"),
    }
}

pub fn fmt_saved_with_icon(lang: Lang, png_count: usize, has_svg: bool, icon_name: &str) -> String {
    let svg_note = if has_svg { " + SVG" } else { "" };
    match lang {
        Lang::En => format!("Saved! Installed {png_count} PNG{svg_note} ({icon_name})"),
        Lang::Ru => format!("Сохранено! Установлено {png_count} PNG{svg_note} ({icon_name})"),
    }
}

pub fn fmt_exported(lang: Lang, dest: &str) -> String {
    match lang {
        Lang::En => format!("Icon exported to {dest}"),
        Lang::Ru => format!("Иконка экспортирована в {dest}"),
    }
}

pub fn fmt_export_failed(lang: Lang, err: &str) -> String {
    match lang {
        Lang::En => format!("Failed to export icon: {err}"),
        Lang::Ru => format!("Не удалось экспортировать иконку: {err}"),
    }
}

pub fn fmt_raster_too_small(lang: Lang, w: u32, h: u32, min: u32) -> String {
    match lang {
        Lang::En => format!(
            "Image is too small: {w}×{h} px. Minimum size is {min}×{min} px (or choose an .svg)."
        ),
        Lang::Ru => format!(
            "Изображение слишком маленькое: {w}×{h} px. Минимальный размер — {min}×{min} px (или выберите .svg)."
        ),
    }
}

pub fn fmt_raster_summary_square(lang: Lang, fname: &str, w: u32, h: u32) -> String {
    match lang {
        Lang::En => format!("{fname} — {w}×{h} (square) → PNG 16..512 px"),
        Lang::Ru => format!("{fname} — {w}×{h} (квадрат) → PNG 16..512 px"),
    }
}

pub fn fmt_raster_summary_cropped(lang: Lang, fname: &str, w: u32, h: u32, side: u32) -> String {
    match lang {
        Lang::En => format!("{fname} — {w}×{h} → square {side}×{side} → PNG 16..512 px"),
        Lang::Ru => format!("{fname} — {w}×{h} → квадрат {side}×{side} → PNG 16..512 px"),
    }
}

pub fn fmt_delete_dialog_body(lang: Lang, name: &str, file_name: &str) -> String {
    match lang {
        Lang::En => format!(
            "Are you sure you want to delete “{name}” ({file_name})? This action cannot be undone."
        ),
        Lang::Ru => format!(
            "Вы действительно хотите удалить «{name}» ({file_name})? Это действие нельзя отменить."
        ),
    }
}

pub fn fmt_desktop_already_exists(lang: Lang, file_name: &str) -> String {
    match lang {
        Lang::En => format!("File {file_name} already exists."),
        Lang::Ru => format!("Файл {file_name} уже существует."),
    }
}
