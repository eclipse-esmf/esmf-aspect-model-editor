/*
 * Copyright (c) 2026 Robert Bosch Manufacturing Solutions GmbH
 *
 * See the AUTHORS file(s) distributed with this work for
 * additional information regarding authorship.
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 *
 * SPDX-License-Identifier: MPL-2.0
 */

use std::path::{Path, PathBuf};
use tauri::menu::{Menu, MenuItem, MenuItemKind, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Emitter, Manager, Runtime};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_dialog::DialogExt;

// ---------------------------------------------------------------------------
// Menu Construction Helpers
// ---------------------------------------------------------------------------

/// Keyboard shortcuts (accelerators) of the application menu, keyed by menu item id.
/// Every actionable menu item has one. `CmdOrCtrl` resolves to Cmd on macOS and Ctrl on Windows/Linux.
/// Keep this the single source of truth so conflicts can be checked in one place (see tests).
///
/// Scheme: letters follow the action (N = new, O = open, E = export, G = go to the external editor, ...), `Shift` marks the
/// "bigger" variant of an action, digits are used for examples (1-2), generators (3-8) and zoom (9-0).
///
/// Not used on purpose:
/// - Cmd/Ctrl+W/Q/M/H (window/app handling), Z/Y/X/C/V/A (text editing), R/P (reload/print),
/// - Cmd/Ctrl+Shift+3/4/5 (macOS screenshots), Cmd/Ctrl+Shift+I (developer tools),
/// - Cmd/Ctrl+Backspace (deletes words/lines in text fields), plain Delete/Backspace/Enter,
/// - Cmd/Ctrl+Alt combinations: on Windows Ctrl+Alt is AltGr, which types characters like @, { or \.
pub(crate) const MENU_SHORTCUTS: &[(&str, &str)] = &[
    // File > New...
    ("NEW_EMPTY_MODEL", "CmdOrCtrl+N"),
    ("LOAD_FILE", "CmdOrCtrl+O"),
    ("LOAD_FROM_TEXT", "CmdOrCtrl+Shift+T"),
    ("LOAD_DEFAULT_EXAMPLE", "CmdOrCtrl+1"),
    ("LOAD_MOVEMENT_EXAMPLE", "CmdOrCtrl+2"),
    // File
    ("NEW_WINDOW", "CmdOrCtrl+Shift+N"),
    ("IMPORT_MODEL", "CmdOrCtrl+Shift+O"),
    ("IMPORT_PACKAGE", "CmdOrCtrl+Shift+P"),
    ("IMPORT_AAS", "CmdOrCtrl+Shift+U"),
    ("COPY_TO_CLIPBOARD", "CmdOrCtrl+Shift+C"),
    ("SAVE_TO_WORKSPACE", "CmdOrCtrl+S"),
    ("EXPORT_MODEL", "CmdOrCtrl+Shift+E"),
    ("EXPORT_PACKAGE", "CmdOrCtrl+Shift+X"),
    ("OPEN_IN_EXTERNAL_EDITOR", "CmdOrCtrl+G"),
    ("OPEN_WORKSPACE_IN_EXTERNAL_EDITOR", "CmdOrCtrl+Shift+G"),
    ("OPEN_SETTINGS", "CmdOrCtrl+,"),
    // View
    ("SHOW_HIDE_TOOLBAR", "CmdOrCtrl+Shift+B"),
    ("SHOW_HIDE_MINIMAP", "CmdOrCtrl+Shift+M"),
    ("FILTER_MODEL_BY_NONE", "CmdOrCtrl+Shift+A"),
    ("FILTER_MODEL_BY_PROPERTIES", "CmdOrCtrl+Shift+R"),
    // `=` is the key code muda understands ("Plus" is silently dropped by Tauri). On Windows it is the
    // "+" key of every layout; on macOS/Linux layouts with a separate "+" key (e.g. German) the
    // editor additionally handles Cmd/Ctrl + "+" itself (see EditorTauriBridge).
    ("ZOOM_IN", "CmdOrCtrl+="),
    ("ZOOM_OUT", "CmdOrCtrl+-"),
    ("ZOOM_TO_FIT", "CmdOrCtrl+9"),
    ("ZOOM_TO_ACTUAL", "CmdOrCtrl+0"),
    // Edit
    ("OPEN_SELECTED_ELEMENT", "CmdOrCtrl+E"),
    ("REMOVE_SELECTED_ELEMENT", "CmdOrCtrl+Shift+Backspace"),
    ("COLLAPSE_EXPAND_MODEL", "CmdOrCtrl+Shift+D"),
    ("FORMAT_MODEL", "CmdOrCtrl+Shift+L"),
    ("CONNECT_ELEMENTS", "CmdOrCtrl+K"),
    // Validate
    ("VALIDATE_MODEL", "CmdOrCtrl+Shift+V"),
    // Generate
    ("GENERATE_HTML_DOCUMENTATION", "CmdOrCtrl+3"),
    ("GENERATE_OPEN_API_SPECIFICATION", "CmdOrCtrl+4"),
    ("GENERATE_ASYNC_API_SPECIFICATION", "CmdOrCtrl+5"),
    ("GENERATE_AAS", "CmdOrCtrl+6"),
    ("GENERATE_JSON_PAYLOAD", "CmdOrCtrl+7"),
    ("GENERATE_JSON_SCHEMA", "CmdOrCtrl+8"),
    ("GENERATE_DIAGRAM", "CmdOrCtrl+Shift+6"),
    ("GENERATE_SQL", "CmdOrCtrl+Shift+7"),
    ("GENERATE_JSON_LD", "CmdOrCtrl+Shift+8"),
    ("GENERATE_PARQUET_PAYLOAD", "CmdOrCtrl+Shift+9"),
    ("GENERATE_JAVA_CLASSES", "CmdOrCtrl+Shift+J"),
    // Search
    ("SEARCH_ELEMENTS", "CmdOrCtrl+F"),
    ("SEARCH_FILES", "CmdOrCtrl+Shift+F"),
];

pub(crate) fn shortcut_for(id: &str) -> Option<&'static str> {
    MENU_SHORTCUTS
        .iter()
        .find(|(item_id, _)| *item_id == id)
        .map(|(_, accelerator)| *accelerator)
}

#[inline]
fn item<R: Runtime>(
    app: &AppHandle<R>,
    id: &'static str,
    text: &str,
    enabled: bool,
) -> Result<MenuItem<R>, tauri::Error> {
    MenuItem::with_id(app, id, text, enabled, shortcut_for(id))
}

fn build_new_submenu<R: Runtime>(app: &AppHandle<R>) -> Result<Submenu<R>, tauri::Error> {
    let empty_model = item(app, "NEW_EMPTY_MODEL", "Empty Model", false)?;
    let load_file = item(app, "LOAD_FILE", "Load File...", true)?;
    let copy_paste = item(app, "LOAD_FROM_TEXT", "Copy Paste", true)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let examples_header = item(app, "EXAMPLES_HEADER", "Examples", false)?;
    let example_simple = item(app, "LOAD_DEFAULT_EXAMPLE", "SimpleAspect.ttl", true)?;
    let example_movement = item(app, "LOAD_MOVEMENT_EXAMPLE", "Movement.ttl", true)?;

    Submenu::with_id_and_items(
        app,
        "MENU_NEW",
        "New...",
        true,
        &[
            &empty_model,
            &load_file,
            &copy_paste,
            &sep,
            &examples_header,
            &example_simple,
            &example_movement,
        ],
    )
}

fn build_file_submenu<R: Runtime>(app: &AppHandle<R>) -> Result<Submenu<R>, tauri::Error> {
    let new_submenu = build_new_submenu(app)?;
    let new_window = item(app, "NEW_WINDOW", "New Window", true)?;
    let import_model = item(app, "IMPORT_MODEL", "Import Model", true)?;
    let import_package = item(app, "IMPORT_PACKAGE", "Import Package", true)?;
    let import_aas = item(app, "IMPORT_AAS", "Import Asset Administration Shell", true)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let copy_clipboard = item(app, "COPY_TO_CLIPBOARD", "Copy to Clipboard", false)?;
    let save_workspace = item(app, "SAVE_TO_WORKSPACE", "Save to Workspace", false)?;
    let export_model = item(app, "EXPORT_MODEL", "Export Model", false)?;
    let export_package = item(app, "EXPORT_PACKAGE", "Export Package", true)?;
    let editor_sep = PredefinedMenuItem::separator(app)?;
    let open_in_editor = item(app, "OPEN_IN_EXTERNAL_EDITOR", "Open in VS Code", false)?;
    let open_workspace_in_editor = item(
        app,
        "OPEN_WORKSPACE_IN_EXTERNAL_EDITOR",
        "Open Workspace in VS Code",
        true,
    )?;

    // On macOS "Settings..." lives in the application menu (see build_macos_app_submenu).
    #[cfg(not(target_os = "macos"))]
    {
        let settings_sep = PredefinedMenuItem::separator(app)?;
        let settings = build_settings_item(app)?;
        Submenu::with_id_and_items(
            app,
            "MENU_FILE",
            "File",
            true,
            &[
                &new_submenu,
                &new_window,
                &import_model,
                &import_package,
                &import_aas,
                &sep,
                &copy_clipboard,
                &save_workspace,
                &export_model,
                &export_package,
                &editor_sep,
                &open_in_editor,
                &open_workspace_in_editor,
                &settings_sep,
                &settings,
            ],
        )
    }

    #[cfg(target_os = "macos")]
    {
        Submenu::with_id_and_items(
            app,
            "MENU_FILE",
            "File",
            true,
            &[
                &new_submenu,
                &new_window,
                &import_model,
                &import_package,
                &import_aas,
                &sep,
                &copy_clipboard,
                &save_workspace,
                &export_model,
                &export_package,
                &editor_sep,
                &open_in_editor,
                &open_workspace_in_editor,
            ],
        )
    }
}

fn build_settings_item<R: Runtime>(app: &AppHandle<R>) -> Result<MenuItem<R>, tauri::Error> {
    item(app, "OPEN_SETTINGS", "Settings...", true)
}

fn build_view_submenu<R: Runtime>(app: &AppHandle<R>) -> Result<Submenu<R>, tauri::Error> {
    let toggle_toolbar = item(app, "SHOW_HIDE_TOOLBAR", "Toggle Toolbar", true)?;
    let toggle_minimap = item(app, "SHOW_HIDE_MINIMAP", "Toggle Minimap", true)?;

    let filter_none = item(app, "FILTER_MODEL_BY_NONE", "None", true)?;
    let filter_props = item(app, "FILTER_MODEL_BY_PROPERTIES", "Properties", true)?;
    let filter_submenu = Submenu::with_id_and_items(
        app,
        "MENU_FILTER_MODEL_BY",
        "Filter Model by",
        false,
        &[&filter_none, &filter_props],
    )?;

    let sep = PredefinedMenuItem::separator(app)?;
    let zoom_in = item(app, "ZOOM_IN", "Zoom in", false)?;
    let zoom_out = item(app, "ZOOM_OUT", "Zoom out", false)?;
    let zoom_fit = item(app, "ZOOM_TO_FIT", "Zoom to Fit", false)?;
    let zoom_actual = item(app, "ZOOM_TO_ACTUAL", "Zoom to 100%", false)?;

    Submenu::with_id_and_items(
        app,
        "MENU_VIEW",
        "View",
        true,
        &[
            &toggle_toolbar,
            &toggle_minimap,
            &filter_submenu,
            &sep,
            &zoom_in,
            &zoom_out,
            &zoom_fit,
            &zoom_actual,
        ],
    )
}

fn build_edit_submenu<R: Runtime>(app: &AppHandle<R>) -> Result<Submenu<R>, tauri::Error> {
    let open_selected = item(app, "OPEN_SELECTED_ELEMENT", "Open selected element", false)?;
    let remove_selected = item(
        app,
        "REMOVE_SELECTED_ELEMENT",
        "Remove selected element",
        false,
    )?;
    let collapse_expand = item(app, "COLLAPSE_EXPAND_MODEL", "Collapse/Expand Model", false)?;
    let format_model = item(app, "FORMAT_MODEL", "Format Model", false)?;
    let connect_elements = item(app, "CONNECT_ELEMENTS", "Connect selected elements", false)?;
    let sep1 = PredefinedMenuItem::separator(app)?;
    let undo = PredefinedMenuItem::undo(app, None)?;
    let redo = PredefinedMenuItem::redo(app, None)?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let cut = PredefinedMenuItem::cut(app, None)?;
    let copy = PredefinedMenuItem::copy(app, None)?;
    let paste = PredefinedMenuItem::paste(app, None)?;
    let select_all = PredefinedMenuItem::select_all(app, None)?;

    Submenu::with_id_and_items(
        app,
        "MENU_EDIT",
        "Edit",
        true,
        &[
            &open_selected,
            &remove_selected,
            &collapse_expand,
            &format_model,
            &connect_elements,
            &sep1,
            &undo,
            &redo,
            &sep2,
            &cut,
            &copy,
            &paste,
            &select_all,
        ],
    )
}

fn build_validate_submenu<R: Runtime>(app: &AppHandle<R>) -> Result<Submenu<R>, tauri::Error> {
    let validate_model = item(app, "VALIDATE_MODEL", "Current Model", false)?;
    Submenu::with_id_and_items(app, "MENU_VALIDATE", "Validate", true, &[&validate_model])
}

fn build_generate_submenu<R: Runtime>(app: &AppHandle<R>) -> Result<Submenu<R>, tauri::Error> {
    let gen_html = item(
        app,
        "GENERATE_HTML_DOCUMENTATION",
        "HTML Documentation",
        false,
    )?;
    let gen_openapi = item(
        app,
        "GENERATE_OPEN_API_SPECIFICATION",
        "OpenAPI Specification",
        false,
    )?;
    let gen_asyncapi = item(
        app,
        "GENERATE_ASYNC_API_SPECIFICATION",
        "AsyncAPI Specification",
        false,
    )?;
    let gen_aasx = item(app, "GENERATE_AAS", "AASX / XML / JSON", false)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let gen_json_sample = item(app, "GENERATE_JSON_PAYLOAD", "Sample JSON Payload", false)?;
    let gen_json_schema = item(app, "GENERATE_JSON_SCHEMA", "JSON Schema", false)?;
    let gen_json_ld = item(app, "GENERATE_JSON_LD", "JSON-LD", false)?;
    let gen_sql = item(app, "GENERATE_SQL", "SQL Table Definition", false)?;
    let gen_diagram = item(app, "GENERATE_DIAGRAM", "Diagram (SVG / PNG)", false)?;
    let gen_parquet = item(
        app,
        "GENERATE_PARQUET_PAYLOAD",
        "Sample Parquet Payload",
        false,
    )?;
    let gen_java = item(app, "GENERATE_JAVA_CLASSES", "Java Classes", false)?;

    Submenu::with_id_and_items(
        app,
        "MENU_GENERATE",
        "Generate",
        true,
        &[
            &gen_html,
            &gen_openapi,
            &gen_asyncapi,
            &gen_aasx,
            &gen_diagram,
            &sep,
            &gen_json_sample,
            &gen_json_schema,
            &gen_json_ld,
            &gen_sql,
            &gen_parquet,
            &gen_java,
        ],
    )
}

fn build_search_submenu<R: Runtime>(app: &AppHandle<R>) -> Result<Submenu<R>, tauri::Error> {
    let search_elements = item(app, "SEARCH_ELEMENTS", "Elements", false)?;
    let search_files = item(app, "SEARCH_FILES", "Files", true)?;
    Submenu::with_id_and_items(
        app,
        "MENU_SEARCH",
        "Search",
        true,
        &[&search_elements, &search_files],
    )
}

fn build_window_submenu<R: Runtime>(app: &AppHandle<R>) -> Result<Submenu<R>, tauri::Error> {
    let minimize = PredefinedMenuItem::minimize(app, None)?;
    let close_win = PredefinedMenuItem::close_window(app, None)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let fullscreen = PredefinedMenuItem::fullscreen(app, None)?;

    Submenu::with_id_and_items(
        app,
        "MENU_WINDOW",
        "Window",
        true,
        &[&minimize, &close_win, &sep, &fullscreen],
    )
}

#[cfg(target_os = "macos")]
fn build_macos_app_submenu<R: Runtime>(app: &AppHandle<R>) -> Result<Submenu<R>, tauri::Error> {
    Submenu::with_items(
        app,
        "Aspect Model Editor",
        true,
        &[
            &PredefinedMenuItem::about(app, None, None)?,
            &PredefinedMenuItem::separator(app)?,
            &build_settings_item(app)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::services(app, None)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::hide(app, None)?,
            &PredefinedMenuItem::hide_others(app, None)?,
            &PredefinedMenuItem::show_all(app, None)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::quit(app, None)?,
        ],
    )
}

// ---------------------------------------------------------------------------
// Public Menu Builder
// ---------------------------------------------------------------------------

pub fn build_menu<R: Runtime>(app: &AppHandle<R>) -> Result<Menu<R>, tauri::Error> {
    let file = build_file_submenu(app)?;
    let view = build_view_submenu(app)?;
    let edit = build_edit_submenu(app)?;
    let validate = build_validate_submenu(app)?;
    let generate = build_generate_submenu(app)?;
    let search = build_search_submenu(app)?;
    let window = build_window_submenu(app)?;

    #[cfg(target_os = "macos")]
    {
        let macos_app = build_macos_app_submenu(app)?;
        Menu::with_items(
            app,
            &[
                &macos_app, &file, &view, &edit, &validate, &generate, &search, &window,
            ],
        )
    }

    #[cfg(not(target_os = "macos"))]
    {
        Menu::with_items(
            app,
            &[&file, &view, &edit, &validate, &generate, &search, &window],
        )
    }
}

// ---------------------------------------------------------------------------
// Event Dispatching & Click Handlers
// ---------------------------------------------------------------------------

pub fn handle_menu_click<R: Runtime>(app: &AppHandle<R>, menu_id: &str) {
    match menu_id {
        "LOAD_FILE" => {
            open_file_dialog_and_emit(app, "Turtle Files", &["ttl"], "LOAD_FILE");
        }
        "IMPORT_MODEL" => {
            open_file_dialog_and_emit(app, "Turtle Files", &["ttl"], "IMPORT_TO_WORKSPACE");
        }
        "IMPORT_PACKAGE" => {
            open_file_dialog_and_emit(app, "ZIP Files", &["zip"], "IMPORT_NAMESPACES");
        }
        "IMPORT_AAS" => {
            open_file_dialog_and_emit(
                app,
                "Asset Administration Shell",
                &["aasx", "xml", "json"],
                "IMPORT_AAS",
            );
        }
        "LOAD_DEFAULT_EXAMPLE" => {
            load_example_and_emit(app, "SimpleAspect.ttl");
        }
        "LOAD_MOVEMENT_EXAMPLE" => {
            load_example_and_emit(app, "Movement.ttl");
        }
        "EXPORT_PACKAGE" => {
            emit_to_focused_or_app(app, "EXPORT_NAMESPACES", serde_json::Value::Null);
        }
        "FILTER_MODEL_BY_NONE" => {
            emit_to_focused_or_app(app, "FILTER_MODEL_BY", serde_json::json!("default"));
        }
        "FILTER_MODEL_BY_PROPERTIES" => {
            emit_to_focused_or_app(app, "FILTER_MODEL_BY", serde_json::json!("properties"));
        }
        "ctx_open" => {
            if let Some(state) = app.try_state::<crate::commands::ContextMenuState>() {
                if let Ok(lock) = state.active_href.lock() {
                    if let Some(ref url) = *lock {
                        let _ = open::that(url);
                    }
                }
            }
        }
        "ctx_copy" => {
            if let Some(state) = app.try_state::<crate::commands::ContextMenuState>() {
                if let Ok(lock) = state.active_href.lock() {
                    if let Some(ref url) = *lock {
                        let _ = app.clipboard().write_text(url.clone());
                    }
                }
            }
        }
        other_id => {
            if let Some(action) = crate::plugin_menu::parse_menu_item_id(other_id) {
                emit_to_focused_or_app(app, crate::plugin_menu::PLUGIN_MENU_ACTION_EVENT, action);
                return;
            }
            emit_to_focused_or_app(app, other_id, serde_json::Value::Null);
        }
    }
}

fn open_file_dialog_and_emit<R: Runtime>(
    app: &AppHandle<R>,
    filter_name: &'static str,
    extensions: &[&'static str],
    event: &'static str,
) {
    let app_handle = app.clone();
    app.dialog()
        .file()
        .add_filter(filter_name, extensions)
        .pick_file(move |file_path| {
            if let Some(path) = file_path {
                let path_buf = path.into_path().unwrap_or_default();
                if let Ok(content) = std::fs::read(&path_buf) {
                    let file_info = serde_json::json!({
                        "path": path_buf.to_string_lossy(),
                        "name": path_buf.file_name().map(|n| n.to_string_lossy()).unwrap_or_default(),
                        "content": content
                    });
                    emit_to_focused_or_app(&app_handle, event, file_info);
                }
            }
        });
}

fn load_example_and_emit<R: Runtime>(app: &AppHandle<R>, name: &str) {
    let Some(path) = find_example_file(app, name) else {
        eprintln!("Example file not found: {name}");
        return;
    };

    let content = match std::fs::read_to_string(&path) {
        Ok(content) => content,
        Err(error) => {
            eprintln!("Failed to read example '{}': {error}", path.display());
            return;
        }
    };

    let file_info = serde_json::json!({
        "path": path,
        "name": name,
        "content": content,
    });

    emit_to_focused_or_app(app, "LOAD_SPECIFIC_FILE", file_info);
}

fn emit_to_focused_or_app<R: Runtime, T: serde::Serialize + Clone>(
    app: &AppHandle<R>,
    event: &str,
    payload: T,
) {
    if let Some(focused) = app
        .webview_windows()
        .into_values()
        .find(|w| w.is_focused().unwrap_or(false))
    {
        let _ = focused.emit(event, payload);
    } else {
        let _ = app.emit(event, payload);
    }
}

// ---------------------------------------------------------------------------
// Menu Mutation (Enable/Disable & Dynamic Translations)
// ---------------------------------------------------------------------------

fn find_menu_item_recursive<R: Runtime>(
    items: &[MenuItemKind<R>],
    target_id: &str,
) -> Option<MenuItemKind<R>> {
    for item in items {
        if item.id().as_ref() == target_id {
            return Some(item.clone());
        }
        if let MenuItemKind::Submenu(submenu) = item {
            if let Ok(children) = submenu.items() {
                if let Some(found) = find_menu_item_recursive(&children, target_id) {
                    return Some(found);
                }
            }
        }
    }
    None
}

pub fn get_menu_item_recursive<R: Runtime>(
    menu: &Menu<R>,
    target_id: &str,
) -> Option<MenuItemKind<R>> {
    let items = menu.items().ok()?;
    find_menu_item_recursive(&items, target_id)
}

fn get_all_active_menus<R: Runtime>(app: &AppHandle<R>) -> Vec<Menu<R>> {
    let mut menus: Vec<Menu<R>> = Vec::new();
    if let Some(m) = app.menu() {
        menus.push(m);
    }
    for win in app.webview_windows().into_values() {
        if let Some(m) = win.menu() {
            menus.push(m);
        }
    }
    menus
}

pub fn update_menu_items<R: Runtime>(
    app: &AppHandle<R>,
    ids: &[String],
    payload: &serde_json::Value,
) {
    let enabled_opt = payload.get("enabled").and_then(|v| v.as_bool());
    let menus = get_all_active_menus(app);

    for menu in &menus {
        for id in ids {
            if let Some(item_kind) = get_menu_item_recursive(menu, id) {
                if let Some(enabled) = enabled_opt {
                    match item_kind {
                        MenuItemKind::MenuItem(item) => {
                            let _ = item.set_enabled(enabled);
                        }
                        MenuItemKind::Submenu(sub) => {
                            let _ = sub.set_enabled(enabled);
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    if let Some(translation) = payload.get("translation") {
        translate_menu(app, translation);
    }
}

pub fn translate_menu<R: Runtime>(app: &AppHandle<R>, translation: &serde_json::Value) {
    let Some(menu_json) = translation.get("menu") else {
        return;
    };

    let mut mappings: Vec<(&str, Option<&str>)> = Vec::new();

    // File
    if let Some(file) = menu_json.get("file") {
        mappings.push(("MENU_FILE", file.get("label").and_then(|v| v.as_str())));
        if let Some(new_sub) = file.get("new") {
            mappings.push(("MENU_NEW", new_sub.get("label").and_then(|v| v.as_str())));
            if let Some(sub) = new_sub.get("submenu") {
                mappings.push((
                    "NEW_EMPTY_MODEL",
                    sub.get("emptyModel").and_then(|v| v.as_str()),
                ));
                mappings.push(("LOAD_FILE", sub.get("loadFile").and_then(|v| v.as_str())));
                mappings.push((
                    "LOAD_FROM_TEXT",
                    sub.get("copyPaste").and_then(|v| v.as_str()),
                ));
                mappings.push((
                    "EXAMPLES_HEADER",
                    sub.get("examples").and_then(|v| v.as_str()),
                ));
            }
        }
        mappings.push(("NEW_WINDOW", file.get("newWindow").and_then(|v| v.as_str())));
        mappings.push((
            "IMPORT_MODEL",
            file.get("importModel").and_then(|v| v.as_str()),
        ));
        mappings.push((
            "IMPORT_PACKAGE",
            file.get("importPackage").and_then(|v| v.as_str()),
        ));
        mappings.push(("IMPORT_AAS", file.get("importAas").and_then(|v| v.as_str())));
        mappings.push((
            "COPY_TO_CLIPBOARD",
            file.get("copyToClipboard").and_then(|v| v.as_str()),
        ));
        mappings.push((
            "SAVE_TO_WORKSPACE",
            file.get("saveToWorkspace").and_then(|v| v.as_str()),
        ));
        mappings.push((
            "EXPORT_MODEL",
            file.get("exportModel").and_then(|v| v.as_str()),
        ));
        mappings.push((
            "EXPORT_PACKAGE",
            file.get("exportPackage").and_then(|v| v.as_str()),
        ));
        mappings.push((
            "OPEN_IN_EXTERNAL_EDITOR",
            file.get("openInExternalEditor").and_then(|v| v.as_str()),
        ));
        mappings.push((
            "OPEN_WORKSPACE_IN_EXTERNAL_EDITOR",
            file.get("openWorkspaceInExternalEditor")
                .and_then(|v| v.as_str()),
        ));
        mappings.push((
            "OPEN_SETTINGS",
            file.get("settings").and_then(|v| v.as_str()),
        ));
    }

    // View
    if let Some(view) = menu_json.get("view") {
        mappings.push(("MENU_VIEW", view.get("label").and_then(|v| v.as_str())));
        mappings.push((
            "SHOW_HIDE_TOOLBAR",
            view.get("toggleToolbar").and_then(|v| v.as_str()),
        ));
        mappings.push((
            "SHOW_HIDE_MINIMAP",
            view.get("toggleMinimap").and_then(|v| v.as_str()),
        ));
        if let Some(filter) = view.get("filter") {
            mappings.push((
                "MENU_FILTER_MODEL_BY",
                filter.get("label").and_then(|v| v.as_str()),
            ));
            if let Some(sub) = filter.get("submenu") {
                mappings.push((
                    "FILTER_MODEL_BY_NONE",
                    sub.get("none").and_then(|v| v.as_str()),
                ));
                mappings.push((
                    "FILTER_MODEL_BY_PROPERTIES",
                    sub.get("properties").and_then(|v| v.as_str()),
                ));
            }
        }
        mappings.push(("ZOOM_IN", view.get("zoomIn").and_then(|v| v.as_str())));
        mappings.push(("ZOOM_OUT", view.get("zoomOut").and_then(|v| v.as_str())));
        mappings.push((
            "ZOOM_TO_FIT",
            view.get("zoomToFit").and_then(|v| v.as_str()),
        ));
        mappings.push((
            "ZOOM_TO_ACTUAL",
            view.get("zoomTo100").and_then(|v| v.as_str()),
        ));
    }

    // Edit
    if let Some(edit) = menu_json.get("edit") {
        mappings.push(("MENU_EDIT", edit.get("label").and_then(|v| v.as_str())));
        mappings.push((
            "OPEN_SELECTED_ELEMENT",
            edit.get("openSelectedElement").and_then(|v| v.as_str()),
        ));
        mappings.push((
            "REMOVE_SELECTED_ELEMENT",
            edit.get("removeSelectedElement").and_then(|v| v.as_str()),
        ));
        mappings.push((
            "COLLAPSE_EXPAND_MODEL",
            edit.get("collapseExpandModel").and_then(|v| v.as_str()),
        ));
        mappings.push((
            "FORMAT_MODEL",
            edit.get("formatModel").and_then(|v| v.as_str()),
        ));
        mappings.push((
            "CONNECT_ELEMENTS",
            edit.get("connectSelectedElements").and_then(|v| v.as_str()),
        ));
    }

    // Validate
    if let Some(validate) = menu_json.get("validate") {
        mappings.push((
            "MENU_VALIDATE",
            validate.get("label").and_then(|v| v.as_str()),
        ));
        mappings.push((
            "VALIDATE_MODEL",
            validate.get("currentModel").and_then(|v| v.as_str()),
        ));
    }

    // Generate
    if let Some(gen) = menu_json.get("generate") {
        mappings.push(("MENU_GENERATE", gen.get("label").and_then(|v| v.as_str())));
        mappings.push((
            "GENERATE_HTML_DOCUMENTATION",
            gen.get("htmlDocumentation").and_then(|v| v.as_str()),
        ));
        mappings.push((
            "GENERATE_OPEN_API_SPECIFICATION",
            gen.get("openApiSpecification").and_then(|v| v.as_str()),
        ));
        mappings.push((
            "GENERATE_ASYNC_API_SPECIFICATION",
            gen.get("asyncApiSpecification").and_then(|v| v.as_str()),
        ));
        mappings.push((
            "GENERATE_AAS",
            gen.get("aasxXmlJson").and_then(|v| v.as_str()),
        ));
        mappings.push((
            "GENERATE_JSON_PAYLOAD",
            gen.get("sampleJsonPayload").and_then(|v| v.as_str()),
        ));
        mappings.push((
            "GENERATE_JSON_SCHEMA",
            gen.get("jsonSchema").and_then(|v| v.as_str()),
        ));
        mappings.push((
            "GENERATE_DIAGRAM",
            gen.get("diagram").and_then(|v| v.as_str()),
        ));
        mappings.push(("GENERATE_SQL", gen.get("sql").and_then(|v| v.as_str())));
        mappings.push((
            "GENERATE_JSON_LD",
            gen.get("jsonLd").and_then(|v| v.as_str()),
        ));
        mappings.push((
            "GENERATE_PARQUET_PAYLOAD",
            gen.get("sampleParquetPayload").and_then(|v| v.as_str()),
        ));
        mappings.push((
            "GENERATE_JAVA_CLASSES",
            gen.get("javaClasses").and_then(|v| v.as_str()),
        ));
    }

    // Search
    if let Some(search) = menu_json.get("search") {
        mappings.push(("MENU_SEARCH", search.get("label").and_then(|v| v.as_str())));
        mappings.push((
            "SEARCH_ELEMENTS",
            search.get("elements").and_then(|v| v.as_str()),
        ));
        mappings.push(("SEARCH_FILES", search.get("files").and_then(|v| v.as_str())));
    }

    let menus = get_all_active_menus(app);
    for menu in &menus {
        for &(id, text_opt) in &mappings {
            if let Some(text) = text_opt {
                if let Some(item_kind) = get_menu_item_recursive(menu, id) {
                    match item_kind {
                        MenuItemKind::MenuItem(item) => {
                            let _ = item.set_text(text);
                        }
                        MenuItemKind::Submenu(sub) => {
                            let _ = sub.set_text(text);
                        }
                        _ => {}
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Resource Resolvers
// ---------------------------------------------------------------------------

fn find_example_file<R: Runtime>(app: &AppHandle<R>, name: &str) -> Option<PathBuf> {
    let relative_path = Path::new("aspect-models")
        .join("com.examples")
        .join("1.0.0")
        .join(name);

    let dev_candidates = [
        PathBuf::from("apps/ame/src/assets").join(&relative_path),
        PathBuf::from("../apps/ame/src/assets").join(&relative_path),
    ];

    if let Some(path) = dev_candidates.into_iter().find(|path| path.is_file()) {
        return Some(path);
    }

    let resource_path = app
        .path()
        .resource_dir()
        .ok()?
        .join("assets")
        .join(&relative_path);

    resource_path.is_file().then_some(resource_path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn normalized(accelerator: &str) -> String {
        let mut parts: Vec<String> = accelerator.split('+').map(|p| p.to_lowercase()).collect();
        let key = parts.pop().unwrap_or_default();
        parts.sort();
        parts.push(key);
        parts.join("+")
    }

    #[test]
    fn shortcuts_are_unique_per_item_and_per_accelerator() {
        let ids: HashSet<_> = MENU_SHORTCUTS.iter().map(|(id, _)| *id).collect();
        assert_eq!(
            ids.len(),
            MENU_SHORTCUTS.len(),
            "a menu item has more than one shortcut"
        );

        let accelerators: HashSet<_> = MENU_SHORTCUTS.iter().map(|(_, a)| normalized(a)).collect();
        assert_eq!(
            accelerators.len(),
            MENU_SHORTCUTS.len(),
            "two menu items share the same shortcut"
        );
    }

    #[test]
    fn shortcuts_use_the_cross_platform_modifier() {
        for (id, accelerator) in MENU_SHORTCUTS {
            assert!(
                accelerator.starts_with("CmdOrCtrl+"),
                "{id} must use CmdOrCtrl so it maps to Cmd on macOS and Ctrl on Windows/Linux"
            );
        }
    }

    #[test]
    fn shortcuts_do_not_override_reserved_os_or_editing_keys() {
        let reserved = [
            "CmdOrCtrl+W",
            "CmdOrCtrl+Q",
            "CmdOrCtrl+M",
            "CmdOrCtrl+H",
            "CmdOrCtrl+Z",
            "CmdOrCtrl+Shift+Z",
            "CmdOrCtrl+Y",
            "CmdOrCtrl+X",
            "CmdOrCtrl+C",
            "CmdOrCtrl+V",
            "CmdOrCtrl+A",
            "CmdOrCtrl+R",
            "CmdOrCtrl+P",
            "CmdOrCtrl+Ctrl+F",
            "CmdOrCtrl+Shift+3",
            "CmdOrCtrl+Shift+4",
            "CmdOrCtrl+Shift+5",
            "CmdOrCtrl+Shift+I",
            "CmdOrCtrl+Shift+Q",
            "CmdOrCtrl+Backspace",
        ]
        .map(normalized);
        for (id, accelerator) in MENU_SHORTCUTS {
            assert!(
                !reserved.contains(&normalized(accelerator)),
                "{id} uses the reserved shortcut {accelerator}"
            );
        }
    }

    #[test]
    fn shortcuts_avoid_altgr_combinations() {
        for (id, accelerator) in MENU_SHORTCUTS {
            assert!(
                !accelerator
                    .to_lowercase()
                    .split('+')
                    .any(|part| part == "alt" || part == "option"),
                "{id}: Ctrl+Alt is AltGr on Windows and would swallow typed characters"
            );
        }
    }

    #[test]
    fn shortcuts_are_valid_accelerators() {
        // Tauri parses accelerators with `.parse().ok()` and silently drops invalid ones,
        // so parse them with the same parser here.
        for (id, accelerator) in MENU_SHORTCUTS {
            assert!(
                accelerator
                    .parse::<muda::accelerator::Accelerator>()
                    .is_ok(),
                "{id}: {accelerator} is not a valid accelerator"
            );
            let modifiers = ["CmdOrCtrl", "Shift"];
            let mut parts: Vec<&str> = accelerator.split('+').collect();
            parts.pop();
            assert!(
                parts.iter().all(|part| modifiers.contains(part)),
                "{id}: unknown modifier in {accelerator}"
            );
        }
    }

    #[test]
    fn keeps_the_existing_shortcuts() {
        let expected = [
            ("LOAD_FILE", "CmdOrCtrl+O"),
            ("NEW_WINDOW", "CmdOrCtrl+Shift+N"),
            ("COPY_TO_CLIPBOARD", "CmdOrCtrl+Shift+C"),
            ("SAVE_TO_WORKSPACE", "CmdOrCtrl+S"),
            ("ZOOM_IN", "CmdOrCtrl+="),
            ("ZOOM_OUT", "CmdOrCtrl+-"),
            ("ZOOM_TO_FIT", "CmdOrCtrl+9"),
            ("ZOOM_TO_ACTUAL", "CmdOrCtrl+0"),
            ("FORMAT_MODEL", "CmdOrCtrl+Shift+L"),
            ("VALIDATE_MODEL", "CmdOrCtrl+Shift+V"),
            ("SEARCH_ELEMENTS", "CmdOrCtrl+F"),
            ("SEARCH_FILES", "CmdOrCtrl+Shift+F"),
            ("OPEN_IN_EXTERNAL_EDITOR", "CmdOrCtrl+G"),
            ("OPEN_WORKSPACE_IN_EXTERNAL_EDITOR", "CmdOrCtrl+Shift+G"),
        ];
        for (id, accelerator) in expected {
            assert_eq!(shortcut_for(id), Some(accelerator), "{id}");
        }
    }

    #[test]
    fn every_actionable_menu_item_has_a_shortcut() {
        let items = [
            "NEW_EMPTY_MODEL",
            "LOAD_FILE",
            "LOAD_FROM_TEXT",
            "LOAD_DEFAULT_EXAMPLE",
            "LOAD_MOVEMENT_EXAMPLE",
            "NEW_WINDOW",
            "IMPORT_MODEL",
            "IMPORT_PACKAGE",
            "IMPORT_AAS",
            "COPY_TO_CLIPBOARD",
            "SAVE_TO_WORKSPACE",
            "EXPORT_MODEL",
            "EXPORT_PACKAGE",
            "OPEN_IN_EXTERNAL_EDITOR",
            "OPEN_WORKSPACE_IN_EXTERNAL_EDITOR",
            "OPEN_SETTINGS",
            "SHOW_HIDE_TOOLBAR",
            "SHOW_HIDE_MINIMAP",
            "FILTER_MODEL_BY_NONE",
            "FILTER_MODEL_BY_PROPERTIES",
            "ZOOM_IN",
            "ZOOM_OUT",
            "ZOOM_TO_FIT",
            "ZOOM_TO_ACTUAL",
            "OPEN_SELECTED_ELEMENT",
            "REMOVE_SELECTED_ELEMENT",
            "COLLAPSE_EXPAND_MODEL",
            "FORMAT_MODEL",
            "CONNECT_ELEMENTS",
            "VALIDATE_MODEL",
            "GENERATE_HTML_DOCUMENTATION",
            "GENERATE_OPEN_API_SPECIFICATION",
            "GENERATE_ASYNC_API_SPECIFICATION",
            "GENERATE_AAS",
            "GENERATE_JSON_PAYLOAD",
            "GENERATE_JSON_SCHEMA",
            "GENERATE_DIAGRAM",
            "GENERATE_SQL",
            "GENERATE_JSON_LD",
            "GENERATE_PARQUET_PAYLOAD",
            "GENERATE_JAVA_CLASSES",
            "SEARCH_ELEMENTS",
            "SEARCH_FILES",
        ];
        for id in items {
            assert!(shortcut_for(id).is_some(), "{id} has no shortcut");
        }
        assert_eq!(
            items.len(),
            MENU_SHORTCUTS.len(),
            "a shortcut belongs to an unknown menu item"
        );
    }

    /// Guards against new menu items without a shortcut: every `item(app, "ID", ...)` call is checked.
    #[test]
    fn every_item_built_in_this_file_has_a_shortcut() {
        let source = include_str!("menu.rs");
        let mut ids = Vec::new();
        for chunk in source.split("item(").skip(1) {
            let rest = chunk.trim_start();
            let Some(rest) = rest.strip_prefix("app,") else {
                continue;
            };
            let rest = rest.trim_start();
            if let Some(rest) = rest.strip_prefix('"') {
                if let Some(end) = rest.find('"') {
                    ids.push(&rest[..end]);
                }
            }
        }
        assert!(ids.len() > 30, "menu items were not found in the source");
        // "ID" is the placeholder of this test's own doc comment.
        for id in ids
            .into_iter()
            .filter(|id| !["EXAMPLES_HEADER", "ID"].contains(id))
        {
            assert!(shortcut_for(id).is_some(), "{id} has no shortcut");
        }
    }

    #[test]
    fn non_action_items_have_no_shortcut() {
        assert_eq!(shortcut_for("EXAMPLES_HEADER"), None);
    }

    #[test]
    fn removing_an_element_needs_a_modifier_that_text_fields_do_not_use() {
        assert_eq!(
            shortcut_for("REMOVE_SELECTED_ELEMENT"),
            Some("CmdOrCtrl+Shift+Backspace")
        );
    }

    #[test]
    fn unknown_items_have_no_shortcut() {
        assert_eq!(shortcut_for("DOES_NOT_EXIST"), None);
    }
}
