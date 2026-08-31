mod commands;
mod registry;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            commands::get_items,
            commands::update_item,
            commands::set_enabled,
            commands::delete_item,
            commands::open_in_regedit,
            commands::build_reg_content,
            commands::save_text_file,
            commands::generate_clsid,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
