// PREVENTS AN EXTRA CONSOLE WINDOW ON WINDOWS IN RELEASE MODE. DO NOT REMOVE!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    tauri_app_lib::run()
}
