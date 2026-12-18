use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use adw::prelude::*;
use gtk4::gdk;
use gtk4::gio;
use gtk4::glib;

use crate::desktop::{self, DesktopEntry};
use crate::icons::{self, PreparedIcon};

struct AppState {
    entries: Vec<DesktopEntry>,
    filtered_indices: Vec<usize>,
    selected_path: Option<PathBuf>,
    staged_icon: Option<PreparedIcon>,
}

#[derive(Clone)]
struct Widgets {
    window: adw::ApplicationWindow,
    toast_overlay: adw::ToastOverlay,
    list_box: gtk4::ListBox,
    search_entry: gtk4::SearchEntry,
    content_stack: gtk4::Stack,
    content_title: adw::WindowTitle,
    apply_header_btn: gtk4::Button,
    apply_bottom_btn: gtk4::Button,
    preview_image: gtk4::Image,
    icon_status_label: gtk4::Label,
    icon_error_label: gtk4::Label,
    reset_icon_btn: gtk4::Button,
    name_row: adw::EntryRow,
    comment_row: adw::EntryRow,
    wm_class_row: adw::EntryRow,
    file_path_row: adw::ActionRow,
    exec_row: adw::ActionRow,
    icon_name_row: adw::ActionRow,
}

pub fn build_ui(app: &adw::Application) {
    let state = Rc::new(RefCell::new(AppState {
        entries: Vec::new(),
        filtered_indices: Vec::new(),
        selected_path: None,
        staged_icon: None,
    }));

    // --- Sidebar ---
    let sidebar_header = adw::HeaderBar::new();
    let refresh_btn = gtk4::Button::from_icon_name("view-refresh-symbolic");
    refresh_btn.set_tooltip_text(Some("Обновить список .desktop"));
    sidebar_header.pack_end(&refresh_btn);

    let search_entry = gtk4::SearchEntry::new();
    search_entry.set_placeholder_text(Some("Поиск приложений…"));
    search_entry.set_margin_start(12);
    search_entry.set_margin_end(12);
    search_entry.set_margin_top(6);
    search_entry.set_margin_bottom(6);

    let list_box = gtk4::ListBox::new();
    list_box.set_selection_mode(gtk4::SelectionMode::Single);
    list_box.add_css_class("navigation-sidebar");

    let list_scroll = gtk4::ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .vexpand(true)
        .child(&list_box)
        .build();

    let sidebar_content = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    sidebar_content.append(&search_entry);
    sidebar_content.append(&list_scroll);

    let sidebar_toolbar = adw::ToolbarView::new();
    sidebar_toolbar.add_top_bar(&sidebar_header);
    sidebar_toolbar.set_content(Some(&sidebar_content));

    let sidebar_page = adw::NavigationPage::builder()
        .title("Приложения")
        .child(&sidebar_toolbar)
        .build();

    // --- Content Header ---
    let content_title = adw::WindowTitle::new("AppIcon", "");
    let content_header = adw::HeaderBar::new();
    content_header.set_title_widget(Some(&content_title));

    let apply_header_btn = gtk4::Button::with_label("Применить");
    apply_header_btn.add_css_class("suggested-action");
    apply_header_btn.set_sensitive(false);
    content_header.pack_end(&apply_header_btn);

    // --- Empty State ---
    let empty_status = adw::StatusPage::builder()
        .icon_name("preferences-desktop-apps-symbolic")
        .title("Выберите приложение")
        .description("Выберите .desktop-файл из ~/.local/share/applications в списке слева, чтобы изменить его название, описание и иконку.")
        .build();

    // --- Editor Page ---
    let preview_image = gtk4::Image::builder()
        .pixel_size(96)
        .icon_name("application-x-executable")
        .build();
    preview_image.set_size_request(96, 96);

    let preview_frame = gtk4::Frame::new(None);
    preview_frame.set_child(Some(&preview_image));
    preview_frame.set_valign(gtk4::Align::Center);
    preview_frame.set_halign(gtk4::Align::Center);

    let choose_icon_btn = gtk4::Button::with_label("Выбрать картинку…");
    let reset_icon_btn = gtk4::Button::with_label("Сбросить");
    reset_icon_btn.set_visible(false);

    let btn_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    btn_box.append(&choose_icon_btn);
    btn_box.append(&reset_icon_btn);

    let icon_status_label = gtk4::Label::new(None);
    icon_status_label.set_xalign(0.0);
    icon_status_label.set_wrap(true);
    icon_status_label.add_css_class("dim-label");

    let icon_error_label = gtk4::Label::new(None);
    icon_error_label.set_xalign(0.0);
    icon_error_label.set_wrap(true);
    icon_error_label.add_css_class("error");
    icon_error_label.set_visible(false);

    let icon_controls = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
    icon_controls.set_valign(gtk4::Align::Center);
    icon_controls.set_hexpand(true);
    icon_controls.append(&btn_box);
    icon_controls.append(&icon_status_label);
    icon_controls.append(&icon_error_label);

    let icon_card_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 16);
    icon_card_box.set_margin_top(14);
    icon_card_box.set_margin_bottom(14);
    icon_card_box.set_margin_start(14);
    icon_card_box.set_margin_end(14);
    icon_card_box.append(&preview_frame);
    icon_card_box.append(&icon_controls);

    let icon_card = gtk4::ListBox::new();
    icon_card.set_selection_mode(gtk4::SelectionMode::None);
    icon_card.add_css_class("boxed-list");
    let icon_card_row = gtk4::ListBoxRow::new();
    icon_card_row.set_activatable(false);
    icon_card_row.set_child(Some(&icon_card_box));
    icon_card.append(&icon_card_row);

    let icon_group = adw::PreferencesGroup::builder()
        .title("Иконка приложения")
        .description("Поддерживаются SVG и растровые изображения от 500×500 px. Из неквадратных изображений вырезается максимальный центральный квадрат и генерируются размеры 16–512 px.")
        .build();
    icon_group.add(&icon_card);

    let name_row = adw::EntryRow::builder().title("Название (Name)").build();
    let comment_row = adw::EntryRow::builder()
        .title("Описание (Comment)")
        .build();
    let wm_class_row = adw::EntryRow::builder()
        .title("Класс окна (StartupWMClass)")
        .build();
    let auto_wm_btn = gtk4::Button::from_icon_name("system-search-symbolic");
    auto_wm_btn.add_css_class("flat");
    auto_wm_btn.set_valign(gtk4::Align::Center);
    auto_wm_btn.set_tooltip_text(Some("Подставить имя бинарника из Exec"));
    wm_class_row.add_suffix(&auto_wm_btn);

    let props_group = adw::PreferencesGroup::builder()
        .title("Параметры .desktop")
        .description("StartupWMClass связывает запущенное окно с иконкой в Dash to Dock и Alt+Tab, если имя бинарника отличается от имени .desktop-файла.")
        .build();
    props_group.add(&name_row);
    props_group.add(&comment_row);
    props_group.add(&wm_class_row);

    let file_path_row = adw::ActionRow::builder()
        .title("Файл .desktop")
        .subtitle_selectable(true)
        .build();
    file_path_row.add_css_class("property");

    let exec_row = adw::ActionRow::builder()
        .title("Команда запуска (Exec)")
        .subtitle_selectable(true)
        .build();
    exec_row.add_css_class("property");

    let icon_name_row = adw::ActionRow::builder()
        .title("Системное имя иконки (Icon)")
        .subtitle_selectable(true)
        .build();
    icon_name_row.add_css_class("property");

    let hicolor_row = adw::ActionRow::builder()
        .title("Каталог иконок")
        .subtitle(&desktop::hicolor_dir().display().to_string())
        .subtitle_selectable(true)
        .build();
    hicolor_row.add_css_class("property");

    let info_group = adw::PreferencesGroup::builder()
        .title("Расположение")
        .build();
    info_group.add(&file_path_row);
    info_group.add(&exec_row);
    info_group.add(&icon_name_row);
    info_group.add(&hicolor_row);

    let apply_bottom_btn = gtk4::Button::with_label("Сохранить и установить иконку");
    apply_bottom_btn.add_css_class("suggested-action");
    apply_bottom_btn.add_css_class("pill");
    apply_bottom_btn.set_halign(gtk4::Align::Center);
    apply_bottom_btn.set_margin_top(6);
    apply_bottom_btn.set_sensitive(false);

    let editor_box = gtk4::Box::new(gtk4::Orientation::Vertical, 20);
    editor_box.set_margin_top(20);
    editor_box.set_margin_bottom(28);
    editor_box.set_margin_start(20);
    editor_box.set_margin_end(20);
    editor_box.append(&icon_group);
    editor_box.append(&props_group);
    editor_box.append(&info_group);
    editor_box.append(&apply_bottom_btn);

    let editor_clamp = adw::Clamp::builder()
        .maximum_size(640)
        .child(&editor_box)
        .build();

    let editor_scroll = gtk4::ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .vexpand(true)
        .child(&editor_clamp)
        .build();

    let content_stack = gtk4::Stack::new();
    content_stack.add_named(&empty_status, Some("empty"));
    content_stack.add_named(&editor_scroll, Some("editor"));
    content_stack.set_visible_child_name("empty");

    let content_toolbar = adw::ToolbarView::new();
    content_toolbar.add_top_bar(&content_header);
    content_toolbar.set_content(Some(&content_stack));

    let toast_overlay = adw::ToastOverlay::new();
    toast_overlay.set_child(Some(&content_toolbar));

    let content_page = adw::NavigationPage::builder()
        .title("Редактор")
        .child(&toast_overlay)
        .build();

    // --- Split View & Window ---
    let split_view = adw::NavigationSplitView::builder()
        .sidebar(&sidebar_page)
        .content(&content_page)
        .min_sidebar_width(250.0)
        .max_sidebar_width(340.0)
        .build();

    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("AppIcon")
        .default_width(940)
        .default_height(660)
        .content(&split_view)
        .build();

    let widgets = Widgets {
        window: window.clone(),
        toast_overlay,
        list_box,
        search_entry,
        content_stack,
        content_title,
        apply_header_btn,
        apply_bottom_btn,
        preview_image,
        icon_status_label,
        icon_error_label,
        reset_icon_btn,
        name_row,
        comment_row,
        wm_class_row,
        file_path_row,
        exec_row,
        icon_name_row,
    };

    // --- Signals ---
    {
        let state = Rc::clone(&state);
        let widgets = widgets.clone();
        refresh_btn.connect_clicked(move |_| {
            reload_entries(&state, &widgets);
        });
    }

    {
        let state = Rc::clone(&state);
        let widgets_cb = widgets.clone();
        widgets.search_entry.connect_search_changed(move |_| {
            rebuild_list(&state, &widgets_cb);
        });
    }

    {
        let state = Rc::clone(&state);
        let widgets_cb = widgets.clone();
        widgets.list_box.connect_row_selected(move |_, row| {
            let Some(row) = row else {
                return;
            };
            let idx = row.index();
            if idx < 0 {
                return;
            }
            let entry = {
                let mut st = state.borrow_mut();
                let Some(&entry_idx) = st.filtered_indices.get(idx as usize) else {
                    return;
                };
                let entry = st.entries[entry_idx].clone();
                st.selected_path = Some(entry.path.clone());
                st.staged_icon = None;
                entry
            };
            populate_editor(&entry, &widgets_cb);
        });
    }

    {
        let state = Rc::clone(&state);
        let widgets_cb = widgets.clone();
        choose_icon_btn.connect_clicked(move |_| {
            open_image_picker(Rc::clone(&state), widgets_cb.clone());
        });
    }

    {
        let state = Rc::clone(&state);
        let widgets_cb = widgets.clone();
        widgets.reset_icon_btn.connect_clicked(move |_| {
            let current_entry = {
                let mut st = state.borrow_mut();
                st.staged_icon = None;
                st.selected_path.as_ref().and_then(|p| {
                    st.entries.iter().find(|e| &e.path == p).cloned()
                })
            };
            if let Some(entry) = current_entry {
                update_preview_for_entry(&entry, None, &widgets_cb);
            }
        });
    }

    {
        let state = Rc::clone(&state);
        let widgets_cb = widgets.clone();
        auto_wm_btn.connect_clicked(move |_| {
            let suggested = {
                let st = state.borrow();
                st.selected_path
                    .as_ref()
                    .and_then(|p| st.entries.iter().find(|e| &e.path == p))
                    .and_then(|e| desktop::suggest_wm_class(&e.exec))
            };
            if let Some(wm) = suggested {
                widgets_cb.wm_class_row.set_text(&wm);
            } else {
                show_toast(
                    &widgets_cb.toast_overlay,
                    "Не удалось определить имя бинарника из Exec",
                );
            }
        });
    }

    {
        let state = Rc::clone(&state);
        let widgets_cb = widgets.clone();
        widgets.apply_header_btn.connect_clicked(move |_| {
            save_changes(&state, &widgets_cb);
        });
    }

    {
        let state = Rc::clone(&state);
        let widgets_cb = widgets.clone();
        widgets.apply_bottom_btn.connect_clicked(move |_| {
            save_changes(&state, &widgets_cb);
        });
    }

    // Initial load
    reload_entries(&state, &widgets);
    window.present();
}

fn reload_entries(state: &Rc<RefCell<AppState>>, widgets: &Widgets) {
    let dir = desktop::applications_dir();
    match desktop::list_desktop_entries(&dir) {
        Ok(entries) => {
            state.borrow_mut().entries = entries;
            rebuild_list(state, widgets);
        }
        Err(err) => {
            show_toast(&widgets.toast_overlay, &err);
        }
    }
}

fn rebuild_list(state: &Rc<RefCell<AppState>>, widgets: &Widgets) {
    while let Some(child) = widgets.list_box.first_child() {
        widgets.list_box.remove(&child);
    }

    let query = widgets.search_entry.text().to_string().to_lowercase();
    let selected_path = state.borrow().selected_path.clone();

    let mut filtered = Vec::new();
    let mut row_to_select: Option<usize> = None;

    {
        let st = state.borrow();
        for (i, entry) in st.entries.iter().enumerate() {
            if !query.is_empty()
                && !entry.name.to_lowercase().contains(&query)
                && !entry.file_name.to_lowercase().contains(&query)
                && !entry.comment.to_lowercase().contains(&query)
            {
                continue;
            }
            if selected_path.as_ref() == Some(&entry.path) {
                row_to_select = Some(filtered.len());
            }
            filtered.push(i);
            widgets.list_box.append(&build_sidebar_row(entry));
        }
    }

    state.borrow_mut().filtered_indices = filtered;

    if let Some(row_idx) = row_to_select {
        if let Some(row) = widgets.list_box.row_at_index(row_idx as i32) {
            widgets.list_box.select_row(Some(&row));
        }
    }
}

fn build_sidebar_row(entry: &DesktopEntry) -> gtk4::ListBoxRow {
    let icon = gtk4::Image::builder().pixel_size(32).build();
    set_image_from_desktop_icon(&icon, &entry.icon);

    let title = gtk4::Label::new(Some(&entry.name));
    title.set_xalign(0.0);
    title.set_ellipsize(gtk4::pango::EllipsizeMode::End);

    let subtitle = gtk4::Label::new(Some(&entry.file_name));
    subtitle.set_xalign(0.0);
    subtitle.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    subtitle.add_css_class("dim-label");
    subtitle.add_css_class("caption");

    let text_box = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
    text_box.set_hexpand(true);
    text_box.append(&title);
    text_box.append(&subtitle);

    let hbox = gtk4::Box::new(gtk4::Orientation::Horizontal, 10);
    hbox.set_margin_top(6);
    hbox.set_margin_bottom(6);
    hbox.set_margin_start(6);
    hbox.set_margin_end(6);
    hbox.append(&icon);
    hbox.append(&text_box);

    let row = gtk4::ListBoxRow::new();
    row.set_child(Some(&hbox));
    row
}

fn populate_editor(entry: &DesktopEntry, widgets: &Widgets) {
    widgets.content_stack.set_visible_child_name("editor");
    widgets.content_title.set_title(&entry.name);
    widgets.content_title.set_subtitle(&entry.file_name);
    widgets.name_row.set_text(&entry.name);
    widgets.comment_row.set_text(&entry.comment);

    if !entry.startup_wm_class.is_empty() {
        widgets.wm_class_row.set_text(&entry.startup_wm_class);
    } else {
        let stem = entry
            .path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        if let Some(suggested) = desktop::suggest_wm_class(&entry.exec) {
            if !suggested.eq_ignore_ascii_case(stem) {
                widgets.wm_class_row.set_text(&suggested);
            } else {
                widgets.wm_class_row.set_text("");
            }
        } else {
            widgets.wm_class_row.set_text("");
        }
    }
    widgets
        .file_path_row
        .set_subtitle(&entry.path.display().to_string());
    widgets.exec_row.set_subtitle(if entry.exec.is_empty() {
        "—"
    } else {
        &entry.exec
    });
    widgets.apply_header_btn.set_sensitive(true);
    widgets.apply_bottom_btn.set_sensitive(true);

    update_preview_for_entry(entry, None, widgets);
}

fn update_preview_for_entry(
    entry: &DesktopEntry,
    staged: Option<&PreparedIcon>,
    widgets: &Widgets,
) {
    widgets.icon_error_label.set_visible(false);

    if let Some(prepared) = staged {
        let (rgba, size) = prepared.preview_rgba();
        let bytes = glib::Bytes::from(rgba);
        let texture = gdk::MemoryTexture::new(
            size as i32,
            size as i32,
            gdk::MemoryFormat::R8g8b8a8,
            &bytes,
            (size * 4) as usize,
        );
        widgets.preview_image.set_paintable(Some(&texture));
        widgets.icon_status_label.set_text(&prepared.summary());
        widgets.reset_icon_btn.set_visible(true);

        let target_icon = desktop::derived_icon_name(&entry.path);
        widgets.icon_name_row.set_subtitle(&target_icon);
    } else {
        set_image_from_desktop_icon(&widgets.preview_image, &entry.icon);
        if entry.icon.is_empty() {
            widgets
                .icon_status_label
                .set_text("Иконка не задана. Выберите PNG/JPG/WebP (от 500×500) или SVG.");
        } else {
            widgets
                .icon_status_label
                .set_text(&format!("Текущая иконка: {}", entry.icon));
        }
        widgets.reset_icon_btn.set_visible(false);

        let display_icon = if entry.icon.is_empty() {
            desktop::derived_icon_name(&entry.path)
        } else {
            entry.icon.clone()
        };
        widgets.icon_name_row.set_subtitle(&display_icon);
    }
}

fn set_image_from_desktop_icon(image: &gtk4::Image, icon_value: &str) {
    if icon_value.is_empty() {
        image.set_icon_name(Some("application-x-executable"));
        return;
    }

    let as_path = Path::new(icon_value);
    if as_path.is_absolute() && as_path.exists() {
        image.set_from_file(Some(as_path));
        return;
    }

    // Check freshly installed user hicolor icons directly so updates show up immediately
    // even before the GTK icon theme cache reloads.
    let hicolor = desktop::hicolor_dir();
    let candidates = [
        hicolor.join(format!("128x128/apps/{icon_value}.png")),
        hicolor.join(format!("256x256/apps/{icon_value}.png")),
        hicolor.join(format!("512x512/apps/{icon_value}.png")),
        hicolor.join(format!("scalable/apps/{icon_value}.svg")),
    ];
    for candidate in candidates {
        if candidate.exists() {
            image.set_from_file(Some(&candidate));
            return;
        }
    }

    image.set_icon_name(Some(icon_value));
}

fn open_image_picker(state: Rc<RefCell<AppState>>, widgets: Widgets) {
    let filter = gtk4::FileFilter::new();
    filter.set_name(Some("Изображения (PNG, SVG, JPG, WebP)"));
    filter.add_mime_type("image/png");
    filter.add_mime_type("image/svg+xml");
    filter.add_mime_type("image/jpeg");
    filter.add_mime_type("image/webp");
    filter.add_mime_type("image/bmp");
    filter.add_mime_type("image/gif");
    filter.add_mime_type("image/tiff");
    filter.add_pattern("*.png");
    filter.add_pattern("*.svg");
    filter.add_pattern("*.jpg");
    filter.add_pattern("*.jpeg");
    filter.add_pattern("*.webp");

    let filters = gio::ListStore::new::<gtk4::FileFilter>();
    filters.append(&filter);

    let dialog = gtk4::FileDialog::builder()
        .title("Выберите изображение для иконки")
        .filters(&filters)
        .default_filter(&filter)
        .modal(true)
        .build();

    let parent_window = widgets.window.clone();
    dialog.open(Some(&parent_window), gio::Cancellable::NONE, move |res| {
        let Ok(file) = res else {
            return;
        };
        let Some(path) = file.path() else {
            return;
        };

        match icons::prepare_icon(&path) {
            Ok(prepared) => {
                let entry_opt = {
                    let mut st = state.borrow_mut();
                    st.staged_icon = Some(prepared.clone());
                    st.selected_path.as_ref().and_then(|p| {
                        st.entries.iter().find(|e| &e.path == p).cloned()
                    })
                };
                if let Some(entry) = entry_opt {
                    update_preview_for_entry(&entry, Some(&prepared), &widgets);
                }
            }
            Err(err) => {
                widgets.icon_error_label.set_text(&err);
                widgets.icon_error_label.set_visible(true);
                show_toast(&widgets.toast_overlay, &err);
            }
        }
    });
}

fn save_changes(state: &Rc<RefCell<AppState>>, widgets: &Widgets) {
    let (selected_path, staged_icon) = {
        let st = state.borrow();
        (st.selected_path.clone(), st.staged_icon.clone())
    };

    let Some(path) = selected_path else {
        return;
    };

    let new_name = widgets.name_row.text().to_string();
    if new_name.trim().is_empty() {
        show_toast(&widgets.toast_overlay, "Название не может быть пустым.");
        return;
    }
    let new_comment = widgets.comment_row.text().to_string();
    let new_wm_class = widgets.wm_class_row.text().to_string();

    let mut installed_icon_name: Option<String> = None;
    let mut summary_msg = String::new();

    if let Some(prepared) = staged_icon {
        let icon_name = desktop::derived_icon_name(&path);
        let hicolor = desktop::hicolor_dir();
        match icons::install_icon(&prepared, &icon_name, &hicolor) {
            Ok(report) => {
                let svg_note = if report.installed_svg.is_some() {
                    " + SVG"
                } else {
                    ""
                };
                summary_msg = format!(
                    "Сохранено! Установлено {} PNG{svg_note} ({icon_name})",
                    report.installed_pngs.len()
                );
                installed_icon_name = Some(icon_name);
            }
            Err(err) => {
                show_toast(&widgets.toast_overlay, &err);
                return;
            }
        }
    }

    if let Err(err) = desktop::update_desktop_file(
        &path,
        &new_name,
        &new_comment,
        &new_wm_class,
        installed_icon_name.as_deref(),
    ) {
        show_toast(&widgets.toast_overlay, &err);
        return;
    }

    state.borrow_mut().staged_icon = None;
    reload_entries(state, widgets);

    // Refresh editor fields from the newly reloaded entry
    let updated_entry = {
        let st = state.borrow();
        st.entries.iter().find(|e| e.path == path).cloned()
    };
    if let Some(entry) = updated_entry {
        populate_editor(&entry, widgets);
    }

    if summary_msg.is_empty() {
        summary_msg = "Параметры .desktop обновлены".to_string();
    }
    show_toast(&widgets.toast_overlay, &summary_msg);
}

fn show_toast(overlay: &adw::ToastOverlay, message: &str) {
    let toast = adw::Toast::new(message);
    toast.set_timeout(4);
    overlay.add_toast(toast);
}
