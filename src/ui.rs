use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use adw::prelude::*;
use gtk4::gdk;
use gtk4::gio;
use gtk4::glib;

use crate::config::{self, AppConfig};
use crate::desktop::{self, DesktopEntry, NewDesktopSpec};
use crate::i18n::{self, Lang};
use crate::icons::{self, PreparedIcon};

struct AppState {
    entries: Vec<DesktopEntry>,
    filtered_indices: Vec<usize>,
    selected_path: Option<PathBuf>,
    staged_icon: Option<PreparedIcon>,
    lang: Lang,
}

#[derive(Clone)]
struct Widgets {
    window: adw::ApplicationWindow,
    toast_overlay: adw::ToastOverlay,
    sidebar_page: adw::NavigationPage,
    content_page: adw::NavigationPage,
    new_btn: gtk4::Button,
    refresh_btn: gtk4::Button,
    lang_btn: gtk4::Button,
    list_box: gtk4::ListBox,
    search_entry: gtk4::SearchEntry,
    content_stack: gtk4::Stack,
    empty_status: adw::StatusPage,
    content_title: adw::WindowTitle,
    apply_bottom_btn: gtk4::Button,
    delete_bottom_btn: gtk4::Button,
    preview_image: gtk4::Image,
    choose_icon_btn: gtk4::Button,
    cancel_icon_btn: gtk4::Button,
    export_icon_btn: gtk4::Button,
    restore_original_btn: gtk4::Button,
    icon_status_label: gtk4::Label,
    icon_error_label: gtk4::Label,
    icon_group: adw::PreferencesGroup,
    props_group: adw::PreferencesGroup,
    name_row: adw::EntryRow,
    comment_row: adw::EntryRow,
    wm_class_row: adw::EntryRow,
    auto_wm_btn: gtk4::Button,
    info_group: adw::PreferencesGroup,
    file_path_row: adw::ActionRow,
    exec_row: adw::ActionRow,
    icon_name_row: adw::ActionRow,
    hicolor_row: adw::ActionRow,
}

pub fn build_ui(app: &adw::Application) {
    let cfg = config::load_config();
    let initial_lang = cfg.language;
    let s = i18n::tr(initial_lang);

    let state = Rc::new(RefCell::new(AppState {
        entries: Vec::new(),
        filtered_indices: Vec::new(),
        selected_path: None,
        staged_icon: None,
        lang: initial_lang,
    }));

    // --- Sidebar ---
    let sidebar_header = adw::HeaderBar::new();
    let new_btn = gtk4::Button::from_icon_name("list-add-symbolic");
    new_btn.set_tooltip_text(Some(s.new_shortcut_tooltip));
    sidebar_header.pack_start(&new_btn);

    let refresh_btn = gtk4::Button::from_icon_name("view-refresh-symbolic");
    refresh_btn.set_tooltip_text(Some(s.refresh_tooltip));
    sidebar_header.pack_end(&refresh_btn);

    let search_entry = gtk4::SearchEntry::new();
    search_entry.set_placeholder_text(Some(s.search_placeholder));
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
        .title(s.sidebar_title)
        .child(&sidebar_toolbar)
        .build();

    // --- Content Header ---
    let content_title = adw::WindowTitle::new("AppIcon", "");
    let content_header = adw::HeaderBar::new();
    content_header.set_title_widget(Some(&content_title));

    let lang_btn = gtk4::Button::with_label(s.lang_btn_label);
    lang_btn.set_tooltip_text(Some(s.lang_btn_tooltip));
    content_header.pack_end(&lang_btn);

    // --- Empty State ---
    let empty_status = adw::StatusPage::builder()
        .icon_name("preferences-desktop-apps-symbolic")
        .title(s.empty_title)
        .description(s.empty_description)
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

    let choose_icon_btn = gtk4::Button::with_label(s.choose_image_btn);
    let cancel_icon_btn = gtk4::Button::with_label(s.cancel_staged_btn);
    cancel_icon_btn.set_visible(false);

    let primary_btn_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    primary_btn_box.append(&choose_icon_btn);
    primary_btn_box.append(&cancel_icon_btn);

    let export_icon_btn = gtk4::Button::with_label(s.export_icon_btn);
    export_icon_btn.set_tooltip_text(Some(s.export_icon_tooltip));
    export_icon_btn.set_sensitive(false);

    let restore_original_btn = gtk4::Button::with_label(s.restore_original_btn);
    restore_original_btn.set_tooltip_text(Some(s.restore_original_tooltip));
    restore_original_btn.set_sensitive(false);

    let secondary_btn_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    secondary_btn_box.append(&export_icon_btn);
    secondary_btn_box.append(&restore_original_btn);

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
    icon_controls.append(&primary_btn_box);
    icon_controls.append(&secondary_btn_box);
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
        .title(s.icon_group_title)
        .description(s.icon_group_desc)
        .build();
    icon_group.add(&icon_card);

    let name_row = adw::EntryRow::builder().title(s.name_row_title).build();
    let comment_row = adw::EntryRow::builder().title(s.comment_row_title).build();
    let wm_class_row = adw::EntryRow::builder().title(s.wm_class_row_title).build();
    let auto_wm_btn = gtk4::Button::from_icon_name("system-search-symbolic");
    auto_wm_btn.add_css_class("flat");
    auto_wm_btn.set_valign(gtk4::Align::Center);
    auto_wm_btn.set_tooltip_text(Some(s.auto_wm_tooltip));
    wm_class_row.add_suffix(&auto_wm_btn);

    let props_group = adw::PreferencesGroup::builder()
        .title(s.props_group_title)
        .description(s.props_group_desc)
        .build();
    props_group.add(&name_row);
    props_group.add(&comment_row);
    props_group.add(&wm_class_row);

    let file_path_row = adw::ActionRow::builder()
        .title(s.file_path_title)
        .subtitle_selectable(true)
        .build();
    file_path_row.add_css_class("property");

    let exec_row = adw::ActionRow::builder()
        .title(s.exec_title)
        .subtitle_selectable(true)
        .build();
    exec_row.add_css_class("property");

    let icon_name_row = adw::ActionRow::builder()
        .title(s.icon_name_title)
        .subtitle_selectable(true)
        .build();
    icon_name_row.add_css_class("property");

    let hicolor_row = adw::ActionRow::builder()
        .title(s.hicolor_dir_title)
        .subtitle(&desktop::hicolor_dir().display().to_string())
        .subtitle_selectable(true)
        .build();
    hicolor_row.add_css_class("property");

    let info_group = adw::PreferencesGroup::builder()
        .title(s.info_group_title)
        .build();
    info_group.add(&file_path_row);
    info_group.add(&exec_row);
    info_group.add(&icon_name_row);
    info_group.add(&hicolor_row);

    let apply_bottom_btn = gtk4::Button::with_label(s.save_btn_label);
    apply_bottom_btn.add_css_class("suggested-action");
    apply_bottom_btn.add_css_class("pill");
    apply_bottom_btn.set_sensitive(false);

    let delete_bottom_btn = gtk4::Button::with_label(s.delete_shortcut_btn);
    delete_bottom_btn.add_css_class("destructive-action");
    delete_bottom_btn.add_css_class("pill");
    delete_bottom_btn.set_sensitive(false);

    let bottom_actions_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 16);
    bottom_actions_box.set_halign(gtk4::Align::Center);
    bottom_actions_box.set_margin_top(6);
    bottom_actions_box.append(&apply_bottom_btn);
    bottom_actions_box.append(&delete_bottom_btn);

    let editor_box = gtk4::Box::new(gtk4::Orientation::Vertical, 20);
    editor_box.set_margin_top(20);
    editor_box.set_margin_bottom(28);
    editor_box.set_margin_start(20);
    editor_box.set_margin_end(20);
    editor_box.append(&icon_group);
    editor_box.append(&props_group);
    editor_box.append(&info_group);
    editor_box.append(&bottom_actions_box);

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
        .title(s.editor_page_title)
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
        sidebar_page,
        content_page,
        new_btn,
        refresh_btn,
        lang_btn,
        list_box,
        search_entry,
        content_stack,
        empty_status,
        content_title,
        apply_bottom_btn,
        delete_bottom_btn,
        preview_image,
        choose_icon_btn,
        cancel_icon_btn,
        export_icon_btn,
        restore_original_btn,
        icon_status_label,
        icon_error_label,
        icon_group,
        props_group,
        name_row,
        comment_row,
        wm_class_row,
        auto_wm_btn,
        info_group,
        file_path_row,
        exec_row,
        icon_name_row,
        hicolor_row,
    };

    // --- Signals ---
    {
        let state = Rc::clone(&state);
        let widgets_cb = widgets.clone();
        widgets.new_btn.connect_clicked(move |_| {
            open_new_shortcut_dialog(Rc::clone(&state), widgets_cb.clone());
        });
    }

    {
        let state = Rc::clone(&state);
        let widgets_cb = widgets.clone();
        widgets.refresh_btn.connect_clicked(move |_| {
            reload_entries(&state, &widgets_cb);
        });
    }

    {
        let state = Rc::clone(&state);
        let widgets_cb = widgets.clone();
        widgets.lang_btn.connect_clicked(move |_| {
            let new_lang = {
                let mut st = state.borrow_mut();
                st.lang = st.lang.toggled();
                st.lang
            };
            if let Err(err) = config::save_config(&AppConfig { language: new_lang }) {
                show_toast(&widgets_cb.toast_overlay, &err);
            }
            apply_language(&state, &widgets_cb);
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
            populate_editor(&entry, &state, &widgets_cb);
        });
    }

    {
        let state = Rc::clone(&state);
        let widgets_cb = widgets.clone();
        widgets.choose_icon_btn.connect_clicked(move |_| {
            open_image_picker(Rc::clone(&state), widgets_cb.clone());
        });
    }

    {
        let state = Rc::clone(&state);
        let widgets_cb = widgets.clone();
        widgets.cancel_icon_btn.connect_clicked(move |_| {
            let (current_entry, lang) = {
                let mut st = state.borrow_mut();
                st.staged_icon = None;
                let entry = st
                    .selected_path
                    .as_ref()
                    .and_then(|p| st.entries.iter().find(|e| &e.path == p).cloned());
                (entry, st.lang)
            };
            if let Some(entry) = current_entry {
                update_preview_for_entry(&entry, None, lang, &widgets_cb);
                update_save_button_state(&state, &widgets_cb);
            }
        });
    }

    {
        let state = Rc::clone(&state);
        let widgets_cb = widgets.clone();
        widgets.export_icon_btn.connect_clicked(move |_| {
            open_export_dialog(Rc::clone(&state), widgets_cb.clone());
        });
    }

    {
        let state = Rc::clone(&state);
        let widgets_cb = widgets.clone();
        widgets.restore_original_btn.connect_clicked(move |_| {
            restore_original(&state, &widgets_cb);
        });
    }

    {
        let state = Rc::clone(&state);
        let widgets_cb = widgets.clone();
        widgets.auto_wm_btn.connect_clicked(move |_| {
            let (suggested, lang) = {
                let st = state.borrow();
                let sug = st
                    .selected_path
                    .as_ref()
                    .and_then(|p| st.entries.iter().find(|e| &e.path == p))
                    .and_then(|e| desktop::suggest_wm_class(&e.exec));
                (sug, st.lang)
            };
            if let Some(wm) = suggested {
                widgets_cb.wm_class_row.set_text(&wm);
            } else {
                show_toast(&widgets_cb.toast_overlay, i18n::tr(lang).err_no_wm_class);
            }
        });
    }

    for row in [&widgets.name_row, &widgets.comment_row, &widgets.wm_class_row] {
        let state = Rc::clone(&state);
        let widgets_cb = widgets.clone();
        row.connect_changed(move |_| {
            update_save_button_state(&state, &widgets_cb);
        });
    }

    {
        let state = Rc::clone(&state);
        let widgets_cb = widgets.clone();
        widgets.apply_bottom_btn.connect_clicked(move |_| {
            save_changes(&state, &widgets_cb);
        });
    }

    {
        let state = Rc::clone(&state);
        let widgets_cb = widgets.clone();
        widgets.delete_bottom_btn.connect_clicked(move |_| {
            confirm_delete_shortcut(Rc::clone(&state), widgets_cb.clone());
        });
    }

    // Initial load
    reload_entries(&state, &widgets);
    window.present();
}

fn apply_language(state: &Rc<RefCell<AppState>>, widgets: &Widgets) {
    let (lang, current_entry, staged) = {
        let st = state.borrow();
        let entry = st
            .selected_path
            .as_ref()
            .and_then(|p| st.entries.iter().find(|e| &e.path == p).cloned());
        (st.lang, entry, st.staged_icon.clone())
    };
    let s = i18n::tr(lang);

    widgets.sidebar_page.set_title(s.sidebar_title);
    widgets.content_page.set_title(s.editor_page_title);
    widgets
        .new_btn
        .set_tooltip_text(Some(s.new_shortcut_tooltip));
    widgets.refresh_btn.set_tooltip_text(Some(s.refresh_tooltip));
    widgets.search_entry.set_placeholder_text(Some(s.search_placeholder));
    widgets.lang_btn.set_label(s.lang_btn_label);
    widgets.lang_btn.set_tooltip_text(Some(s.lang_btn_tooltip));
    widgets.delete_bottom_btn.set_label(s.delete_shortcut_btn);

    widgets.empty_status.set_title(s.empty_title);
    widgets.empty_status.set_description(Some(s.empty_description));

    widgets.icon_group.set_title(s.icon_group_title);
    widgets.icon_group.set_description(Some(s.icon_group_desc));
    widgets.choose_icon_btn.set_label(s.choose_image_btn);
    widgets.cancel_icon_btn.set_label(s.cancel_staged_btn);
    widgets.export_icon_btn.set_label(s.export_icon_btn);
    widgets
        .export_icon_btn
        .set_tooltip_text(Some(s.export_icon_tooltip));
    widgets.restore_original_btn.set_label(s.restore_original_btn);
    widgets
        .restore_original_btn
        .set_tooltip_text(Some(s.restore_original_tooltip));

    widgets.props_group.set_title(s.props_group_title);
    widgets.props_group.set_description(Some(s.props_group_desc));
    widgets.name_row.set_title(s.name_row_title);
    widgets.comment_row.set_title(s.comment_row_title);
    widgets.wm_class_row.set_title(s.wm_class_row_title);
    widgets.auto_wm_btn.set_tooltip_text(Some(s.auto_wm_tooltip));

    widgets.info_group.set_title(s.info_group_title);
    widgets.file_path_row.set_title(s.file_path_title);
    widgets.exec_row.set_title(s.exec_title);
    widgets.icon_name_row.set_title(s.icon_name_title);
    widgets.hicolor_row.set_title(s.hicolor_dir_title);

    if let Some(entry) = current_entry {
        update_preview_for_entry(&entry, staged.as_ref(), lang, widgets);
    }
    update_save_button_state(state, widgets);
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

fn populate_editor(entry: &DesktopEntry, state: &Rc<RefCell<AppState>>, widgets: &Widgets) {
    let lang = state.borrow().lang;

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

    update_preview_for_entry(entry, None, lang, widgets);
    update_icon_action_buttons(entry, widgets);
    widgets.delete_bottom_btn.set_sensitive(true);
    update_save_button_state(state, widgets);
}

fn update_icon_action_buttons(entry: &DesktopEntry, widgets: &Widgets) {
    let can_export = resolve_icon_for_export(&entry.icon, &widgets.window).is_some();
    widgets.export_icon_btn.set_sensitive(can_export);

    let has_backup = config::has_backup(&entry.path);
    widgets.restore_original_btn.set_sensitive(has_backup);
}

fn update_save_button_state(state: &Rc<RefCell<AppState>>, widgets: &Widgets) {
    let st = state.borrow();
    let s = i18n::tr(st.lang);

    let Some(selected_path) = st.selected_path.as_ref() else {
        widgets.apply_bottom_btn.set_sensitive(false);
        widgets.apply_bottom_btn.set_label(s.save_btn_label);
        return;
    };
    let Some(entry) = st.entries.iter().find(|e| &e.path == selected_path) else {
        widgets.apply_bottom_btn.set_sensitive(false);
        widgets.apply_bottom_btn.set_label(s.save_btn_label);
        return;
    };

    let has_staged_icon = st.staged_icon.is_some();
    let has_text_changes = widgets.name_row.text().trim() != entry.name.trim()
        || widgets.comment_row.text().trim() != entry.comment.trim()
        || widgets.wm_class_row.text().trim() != entry.startup_wm_class.trim();

    widgets
        .apply_bottom_btn
        .set_sensitive(has_staged_icon || has_text_changes);
    widgets.apply_bottom_btn.set_label(if has_staged_icon {
        s.save_icon_btn_label
    } else {
        s.save_btn_label
    });
}

fn update_preview_for_entry(
    entry: &DesktopEntry,
    staged: Option<&PreparedIcon>,
    lang: Lang,
    widgets: &Widgets,
) {
    let s = i18n::tr(lang);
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
        widgets.icon_status_label.set_text(&prepared.summary(lang));
        widgets.cancel_icon_btn.set_visible(true);

        let target_icon = desktop::derived_icon_name(&entry.path);
        widgets.icon_name_row.set_subtitle(&target_icon);
    } else {
        set_image_from_desktop_icon(&widgets.preview_image, &entry.icon);
        if entry.icon.is_empty() {
            widgets.icon_status_label.set_text(s.icon_not_set);
        } else {
            widgets
                .icon_status_label
                .set_text(&i18n::fmt_current_icon(lang, &entry.icon));
        }
        widgets.cancel_icon_btn.set_visible(false);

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

fn resolve_icon_for_export(icon_value: &str, widget: &impl WidgetExt) -> Option<PathBuf> {
    if let Some(path) = icons::resolve_icon_in_dirs(icon_value, &desktop::hicolor_dir()) {
        return Some(path);
    }

    let trimmed = icon_value.trim();
    if trimmed.is_empty() {
        return None;
    }

    let theme = gtk4::IconTheme::for_display(&widget.display());
    if !theme.has_icon(trimmed) {
        return None;
    }

    let paintable = theme.lookup_icon(
        trimmed,
        &[],
        512,
        1,
        gtk4::TextDirection::None,
        gtk4::IconLookupFlags::empty(),
    );
    paintable.file().and_then(|f| f.path()).filter(|p| p.is_file())
}

fn open_image_picker(state: Rc<RefCell<AppState>>, widgets: Widgets) {
    let lang = state.borrow().lang;
    let s = i18n::tr(lang);

    let filter = gtk4::FileFilter::new();
    filter.set_name(Some(s.picker_filter_name));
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
        .title(s.picker_title)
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

        let cur_lang = state.borrow().lang;
        match icons::prepare_icon(&path, cur_lang) {
            Ok(prepared) => {
                let entry_opt = {
                    let mut st = state.borrow_mut();
                    st.staged_icon = Some(prepared.clone());
                    st.selected_path
                        .as_ref()
                        .and_then(|p| st.entries.iter().find(|e| &e.path == p).cloned())
                };
                if let Some(entry) = entry_opt {
                    update_preview_for_entry(&entry, Some(&prepared), cur_lang, &widgets);
                    update_save_button_state(&state, &widgets);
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

fn open_export_dialog(state: Rc<RefCell<AppState>>, widgets: Widgets) {
    let (entry_opt, lang) = {
        let st = state.borrow();
        let entry = st
            .selected_path
            .as_ref()
            .and_then(|p| st.entries.iter().find(|e| &e.path == p).cloned());
        (entry, st.lang)
    };
    let s = i18n::tr(lang);

    let Some(entry) = entry_opt else {
        return;
    };

    let Some(source_path) = resolve_icon_for_export(&entry.icon, &widgets.window) else {
        show_toast(&widgets.toast_overlay, s.err_icon_not_found);
        return;
    };

    let ext = source_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("png");
    let stem = desktop::derived_icon_name(&entry.path);
    let suggested_name = format!("{stem}.{ext}");

    let dialog = gtk4::FileDialog::builder()
        .title(s.export_dialog_title)
        .initial_name(&suggested_name)
        .modal(true)
        .build();

    let parent_window = widgets.window.clone();
    dialog.save(Some(&parent_window), gio::Cancellable::NONE, move |res| {
        let Ok(file) = res else {
            return;
        };
        let Some(dest_path) = file.path() else {
            return;
        };

        let cur_lang = state.borrow().lang;
        match icons::export_icon_file(&source_path, &dest_path) {
            Ok(()) => {
                let msg = i18n::fmt_exported(cur_lang, &dest_path.display().to_string());
                show_toast(&widgets.toast_overlay, &msg);
            }
            Err(err) => {
                let msg = i18n::fmt_export_failed(cur_lang, &err);
                show_toast(&widgets.toast_overlay, &msg);
            }
        }
    });
}

fn restore_original(state: &Rc<RefCell<AppState>>, widgets: &Widgets) {
    let (selected_path, lang) = {
        let st = state.borrow();
        (st.selected_path.clone(), st.lang)
    };
    let Some(path) = selected_path else {
        return;
    };

    let hicolor = desktop::hicolor_dir();
    let original_icon = match config::restore_original_icon(&path, &hicolor) {
        Ok(orig) => orig,
        Err(err) => {
            show_toast(&widgets.toast_overlay, &err);
            return;
        }
    };

    if let Err(err) = desktop::update_desktop_icon_only(&path, &original_icon) {
        show_toast(&widgets.toast_overlay, &err);
        return;
    }

    state.borrow_mut().staged_icon = None;
    reload_entries(state, widgets);

    let updated_entry = {
        let st = state.borrow();
        st.entries.iter().find(|e| e.path == path).cloned()
    };
    if let Some(entry) = updated_entry {
        populate_editor(&entry, state, widgets);
    }

    show_toast(&widgets.toast_overlay, i18n::tr(lang).toast_icon_restored);
}

fn save_changes(state: &Rc<RefCell<AppState>>, widgets: &Widgets) {
    let (selected_path, staged_icon, original_icon, lang) = {
        let st = state.borrow();
        let orig_icon = st
            .selected_path
            .as_ref()
            .and_then(|p| st.entries.iter().find(|e| &e.path == p))
            .map(|e| e.icon.clone())
            .unwrap_or_default();
        (st.selected_path.clone(), st.staged_icon.clone(), orig_icon, st.lang)
    };
    let s = i18n::tr(lang);

    let Some(path) = selected_path else {
        return;
    };

    let new_name = widgets.name_row.text().to_string();
    if new_name.trim().is_empty() {
        show_toast(&widgets.toast_overlay, s.err_empty_name);
        return;
    }
    let new_comment = widgets.comment_row.text().to_string();
    let new_wm_class = widgets.wm_class_row.text().to_string();

    let mut installed_icon_name: Option<String> = None;
    let mut summary_msg = String::new();

    if let Some(prepared) = staged_icon {
        let icon_name = desktop::derived_icon_name(&path);
        let hicolor = desktop::hicolor_dir();

        if let Err(err) =
            config::ensure_backup_before_install(&path, &original_icon, &icon_name, &hicolor)
        {
            show_toast(&widgets.toast_overlay, &err);
            return;
        }

        match icons::install_icon(&prepared, &icon_name, &hicolor) {
            Ok(report) => {
                summary_msg = i18n::fmt_saved_with_icon(
                    lang,
                    report.installed_pngs.len(),
                    report.installed_svg.is_some(),
                    &icon_name,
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
        populate_editor(&entry, state, widgets);
    }

    if summary_msg.is_empty() {
        summary_msg = s.toast_desktop_updated.to_string();
    }
    show_toast(&widgets.toast_overlay, &summary_msg);
}

fn open_new_shortcut_dialog(state: Rc<RefCell<AppState>>, widgets: Widgets) {
    let lang = state.borrow().lang;
    let s = i18n::tr(lang);

    let dialog_win = adw::Window::builder()
        .transient_for(&widgets.window)
        .modal(true)
        .title(s.new_dialog_title)
        .default_width(520)
        .build();

    let header = adw::HeaderBar::new();
    header.set_show_start_title_buttons(false);
    header.set_show_end_title_buttons(false);

    let cancel_btn = gtk4::Button::with_label(s.new_cancel_btn);
    let create_btn = gtk4::Button::with_label(s.new_create_btn);
    create_btn.add_css_class("suggested-action");
    create_btn.set_sensitive(false);

    header.pack_start(&cancel_btn);
    header.pack_end(&create_btn);

    let name_row = adw::EntryRow::builder().title(s.name_row_title).build();

    let exec_row = adw::EntryRow::builder().title(s.new_exec_title).build();
    let browse_exec_btn = gtk4::Button::from_icon_name("document-open-symbolic");
    browse_exec_btn.add_css_class("flat");
    browse_exec_btn.set_valign(gtk4::Align::Center);
    browse_exec_btn.set_tooltip_text(Some(s.new_browse_exec_tooltip));
    exec_row.add_suffix(&browse_exec_btn);

    let comment_row = adw::EntryRow::builder().title(s.comment_row_title).build();

    let wm_row = adw::EntryRow::builder().title(s.wm_class_row_title).build();
    let auto_wm_btn = gtk4::Button::from_icon_name("system-search-symbolic");
    auto_wm_btn.add_css_class("flat");
    auto_wm_btn.set_valign(gtk4::Align::Center);
    auto_wm_btn.set_tooltip_text(Some(s.auto_wm_tooltip));
    wm_row.add_suffix(&auto_wm_btn);

    let file_row = adw::EntryRow::builder().title(s.new_file_name_title).build();

    let terminal_row = adw::SwitchRow::builder()
        .title(s.new_terminal_title)
        .subtitle(s.new_terminal_subtitle)
        .active(false)
        .build();

    let group = adw::PreferencesGroup::new();
    group.add(&name_row);
    group.add(&exec_row);
    group.add(&comment_row);
    group.add(&wm_row);
    group.add(&file_row);
    group.add(&terminal_row);

    let content_box = gtk4::Box::new(gtk4::Orientation::Vertical, 16);
    content_box.set_margin_top(18);
    content_box.set_margin_bottom(22);
    content_box.set_margin_start(18);
    content_box.set_margin_end(18);
    content_box.append(&group);

    let clamp = adw::Clamp::builder()
        .maximum_size(520)
        .child(&content_box)
        .build();

    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&header);
    toolbar.set_content(Some(&clamp));

    let dlg_toast = adw::ToastOverlay::new();
    dlg_toast.set_child(Some(&toolbar));
    dialog_win.set_content(Some(&dlg_toast));

    // Close on Escape
    let key_ctrl = gtk4::EventControllerKey::new();
    {
        let dialog_win_cb = dialog_win.clone();
        key_ctrl.connect_key_pressed(move |_, key, _, _| {
            if key == gdk::Key::Escape {
                dialog_win_cb.close();
                glib::Propagation::Stop
            } else {
                glib::Propagation::Proceed
            }
        });
    }
    dialog_win.add_controller(key_ctrl);

    {
        let dialog_win_cb = dialog_win.clone();
        cancel_btn.connect_clicked(move |_| {
            dialog_win_cb.close();
        });
    }

    let filename_manual = Rc::new(Cell::new(false));
    let updating_filename = Rc::new(Cell::new(false));

    let update_create_sensitivity = {
        let name_row = name_row.clone();
        let exec_row = exec_row.clone();
        let file_row = file_row.clone();
        let create_btn = create_btn.clone();
        move || {
            let ok = !name_row.text().trim().is_empty()
                && !exec_row.text().trim().is_empty()
                && desktop::normalize_desktop_filename(&file_row.text()).is_some();
            create_btn.set_sensitive(ok);
        }
    };

    {
        let file_row_cb = file_row.clone();
        let filename_manual = Rc::clone(&filename_manual);
        let updating_filename = Rc::clone(&updating_filename);
        let update_sens = update_create_sensitivity.clone();
        name_row.connect_changed(move |row| {
            if !filename_manual.get() {
                let txt = row.text();
                let trimmed = txt.trim();
                updating_filename.set(true);
                if trimmed.is_empty() {
                    file_row_cb.set_text("");
                } else {
                    let suggested =
                        desktop::unique_desktop_filename(&desktop::applications_dir(), trimmed);
                    file_row_cb.set_text(&suggested);
                }
                updating_filename.set(false);
            }
            update_sens();
        });
    }

    {
        let filename_manual = Rc::clone(&filename_manual);
        let updating_filename = Rc::clone(&updating_filename);
        let update_sens = update_create_sensitivity.clone();
        file_row.connect_changed(move |row| {
            if !updating_filename.get() {
                filename_manual.set(!row.text().trim().is_empty());
            }
            update_sens();
        });
    }

    {
        let update_sens = update_create_sensitivity.clone();
        exec_row.connect_changed(move |_| {
            update_sens();
        });
    }

    {
        let exec_row_cb = exec_row.clone();
        let wm_row_cb = wm_row.clone();
        let dlg_toast_cb = dlg_toast.clone();
        let state_cb = Rc::clone(&state);
        auto_wm_btn.connect_clicked(move |_| {
            let cur_lang = state_cb.borrow().lang;
            if let Some(wm) = desktop::suggest_wm_class(&exec_row_cb.text()) {
                wm_row_cb.set_text(&wm);
            } else {
                show_toast(&dlg_toast_cb, i18n::tr(cur_lang).err_no_wm_class);
            }
        });
    }

    {
        let dialog_win_cb = dialog_win.clone();
        let exec_row_cb = exec_row.clone();
        let name_row_cb = name_row.clone();
        let wm_row_cb = wm_row.clone();
        let state_cb = Rc::clone(&state);
        browse_exec_btn.connect_clicked(move |_| {
            let cur_lang = state_cb.borrow().lang;
            let picker = gtk4::FileDialog::builder()
                .title(i18n::tr(cur_lang).new_exec_picker_title)
                .modal(true)
                .build();

            let parent = dialog_win_cb.clone();
            let exec_row_inner = exec_row_cb.clone();
            let name_row_inner = name_row_cb.clone();
            let wm_row_inner = wm_row_cb.clone();
            picker.open(Some(&parent), gio::Cancellable::NONE, move |res| {
                let Ok(file) = res else {
                    return;
                };
                let Some(path) = file.path() else {
                    return;
                };

                let formatted_exec = desktop::format_exec_path(&path);
                exec_row_inner.set_text(&formatted_exec);

                if name_row_inner.text().trim().is_empty() {
                    if let Some(fname) = path.file_name().and_then(|n| n.to_str()) {
                        let nice = fname
                            .strip_suffix(".AppImage")
                            .or_else(|| fname.strip_suffix(".appimage"))
                            .or_else(|| fname.strip_suffix(".sh"))
                            .unwrap_or(fname);
                        name_row_inner.set_text(nice);
                    }
                }

                if wm_row_inner.text().trim().is_empty() {
                    if let Some(wm) = desktop::suggest_wm_class(&formatted_exec) {
                        wm_row_inner.set_text(&wm);
                    }
                }
            });
        });
    }

    {
        let dialog_win_cb = dialog_win.clone();
        let dlg_toast_cb = dlg_toast.clone();
        let name_row = name_row.clone();
        let exec_row = exec_row.clone();
        let comment_row = comment_row.clone();
        let wm_row = wm_row.clone();
        let file_row = file_row.clone();
        let terminal_row = terminal_row.clone();
        create_btn.connect_clicked(move |_| {
            let cur_lang = state.borrow().lang;
            let name_val = name_row.text().to_string();
            let exec_val = exec_row.text().to_string();
            let comment_val = comment_row.text().to_string();
            let wm_val = wm_row.text().to_string();
            let file_val = file_row.text().to_string();

            let spec = NewDesktopSpec {
                file_name: &file_val,
                name: &name_val,
                comment: &comment_val,
                exec: &exec_val,
                startup_wm_class: &wm_val,
                terminal: terminal_row.is_active(),
            };

            match desktop::create_desktop_file(&desktop::applications_dir(), &spec, cur_lang) {
                Ok(created_path) => {
                    dialog_win_cb.close();
                    {
                        let mut st = state.borrow_mut();
                        st.selected_path = Some(created_path.clone());
                        st.staged_icon = None;
                    }
                    // Clear search filter if active so the newly created entry is visible and selected
                    if !widgets.search_entry.text().is_empty() {
                        widgets.search_entry.set_text("");
                    }
                    reload_entries(&state, &widgets);
                    let created_entry = {
                        let st = state.borrow();
                        st.entries.iter().find(|e| e.path == created_path).cloned()
                    };
                    if let Some(entry) = created_entry {
                        populate_editor(&entry, &state, &widgets);
                    }
                    show_toast(
                        &widgets.toast_overlay,
                        i18n::tr(cur_lang).toast_shortcut_created,
                    );
                }
                Err(err) => {
                    show_toast(&dlg_toast_cb, &err);
                }
            }
        });
    }

    dialog_win.present();
    name_row.grab_focus();
}

fn confirm_delete_shortcut(state: Rc<RefCell<AppState>>, widgets: Widgets) {
    let (entry_opt, lang) = {
        let st = state.borrow();
        let entry = st
            .selected_path
            .as_ref()
            .and_then(|p| st.entries.iter().find(|e| &e.path == p).cloned());
        (entry, st.lang)
    };

    let Some(entry) = entry_opt else {
        return;
    };

    let s = i18n::tr(lang);
    let hicolor = desktop::hicolor_dir();

    // Check if AppIcon installed custom hicolor icons for this shortcut.
    let removable_icon_name = config::read_backup_meta(&config::backups_dir(), &entry.path)
        .map(|m| m.installed_icon_name)
        .or_else(|| {
            let derived = desktop::derived_icon_name(&entry.path);
            if !entry.icon.is_empty() && entry.icon == derived {
                Some(derived)
            } else {
                None
            }
        })
        .filter(|icon_name| icons::has_user_hicolor_icons(icon_name, &hicolor));

    let body = i18n::fmt_delete_dialog_body(lang, &entry.name, &entry.file_name);
    let dialog = adw::MessageDialog::new(
        Some(&widgets.window),
        Some(s.delete_dialog_heading),
        Some(&body),
    );
    dialog.add_response("cancel", s.delete_cancel_btn);
    dialog.add_response("delete", s.delete_confirm_btn);
    dialog.set_response_appearance("delete", adw::ResponseAppearance::Destructive);
    dialog.set_default_response(Some("cancel"));
    dialog.set_close_response("cancel");

    let remove_icons_check = removable_icon_name.as_ref().map(|_| {
        let check = gtk4::CheckButton::with_label(s.delete_remove_icons_check);
        check.set_active(true);
        check.set_halign(gtk4::Align::Center);
        dialog.set_extra_child(Some(&check));
        check
    });

    dialog.connect_response(None, move |_, response| {
        if response != "delete" {
            return;
        }

        let cur_lang = state.borrow().lang;
        if let Err(err) = desktop::delete_desktop_file(&entry.path) {
            show_toast(&widgets.toast_overlay, &err);
            return;
        }

        let should_remove_icons = remove_icons_check
            .as_ref()
            .map(|c| c.is_active())
            .unwrap_or(false);
        if should_remove_icons {
            if let Some(icon_name) = removable_icon_name.as_deref() {
                icons::remove_user_hicolor_icons(icon_name, &desktop::hicolor_dir());
            }
        }

        config::remove_backup(&entry.path);

        {
            let mut st = state.borrow_mut();
            st.selected_path = None;
            st.staged_icon = None;
        }
        widgets.list_box.unselect_all();
        widgets.content_stack.set_visible_child_name("empty");
        widgets.content_title.set_title("AppIcon");
        widgets.content_title.set_subtitle("");
        widgets.apply_bottom_btn.set_sensitive(false);
        widgets.delete_bottom_btn.set_sensitive(false);

        reload_entries(&state, &widgets);
        show_toast(
            &widgets.toast_overlay,
            i18n::tr(cur_lang).toast_shortcut_deleted,
        );
    });

    dialog.present();
}

fn show_toast(overlay: &adw::ToastOverlay, message: &str) {
    let toast = adw::Toast::new(message);
    toast.set_timeout(4);
    overlay.add_toast(toast);
}
