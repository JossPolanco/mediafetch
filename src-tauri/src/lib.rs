mod downloader;

use serde::Serialize;
use sysinfo::{Pid, ProcessesToUpdate, System};

/// DATA STRUCTURE SENT TO REACT WITH REAL RAM USAGE DETAILS
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SystemMemoryReport {
    rust_core_mb: f64,
    total_system_ram_mb: u64,
    used_system_ram_mb: u64,
}

/// COMMAND CALLED FROM REACT: INVOKE('GET_SYSTEM_METRICS')
/// READS THE CURRENT PROCESS RAM USAGE DIRECTLY FROM THE OPERATING SYSTEM.
#[tauri::command]
fn get_system_metrics() -> SystemMemoryReport {
    let mut sys = System::new().expect("Failed to initialize system info");
    sys.refresh_memory();

    let current_pid = Pid::from_u32(std::process::id());
    sys.refresh_processes(ProcessesToUpdate::Some(&[current_pid]), true);

    let bytes_to_mb = |bytes: u64| -> f64 {
        ((bytes as f64 / 1024.0 / 1024.0) * 100.0).round() / 100.0
    };

    let rust_core_mb = sys
        .process(current_pid)
        .map(|p| bytes_to_mb(p.memory()))
        .unwrap_or(0.0);

    SystemMemoryReport {
        rust_core_mb,
        total_system_ram_mb: sys.total_memory() / 1024 / 1024,
        used_system_ram_mb: sys.used_memory() / 1024 / 1024,
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // LOAD ENVIRONMENT VARIABLES FROM .ENV IN LOCAL DEVELOPMENT (DOES NOT FAIL IF MISSING IN PRODUCTION)
    let _ = dotenvy::dotenv();

    #[allow(unused_mut)]
    let mut builder = tauri::Builder::default()
        .manage(downloader::control::DownloadControl::default())
        .manage(downloader::settings::AppSettingsState::default())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_http::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            use tauri::Manager;
            // LOAD SAVED PREFERENCES AND MANUAL API KEYS FROM SETTINGS.JSON
            let settings_state = app.state::<downloader::settings::AppSettingsState>();
            settings_state.load_from_app(app.handle());

            #[cfg(desktop)]
            {
                use tauri::menu::{Menu, MenuItem};
                use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

                // CREATE SYSTEM TRAY ICON WITH SHOW/QUIT MENU (DOES NOT AUTO-MINIMIZE THE WINDOW)
                let show_item =
                    MenuItem::with_id(app, "tray_show", "Mostrar ventana", true, None::<&str>)?;
                let quit_item =
                    MenuItem::with_id(app, "tray_quit", "Salir", true, None::<&str>)?;
                let menu = Menu::with_items(app, &[&show_item, &quit_item])?;

                let mut tray_builder = TrayIconBuilder::with_id("main-tray")
                    .menu(&menu)
                    .tooltip("Youtube Downloader")
                    .show_menu_on_left_click(false)
                    .on_menu_event(|app, event| match event.id.as_ref() {
                        "tray_show" => {
                            if let Some(window) = app.get_webview_window("main") {
                                let _ = window.unminimize();
                                let _ = window.show();
                                let _ = window.set_focus();
                            }
                        }
                        "tray_quit" => {
                            app.exit(0);
                        }
                        _ => {}
                    })
                    .on_tray_icon_event(|tray, event| {
                        if let TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        } = event
                        {
                            if let Some(window) = tray.app_handle().get_webview_window("main") {
                                let _ = window.unminimize();
                                let _ = window.show();
                                let _ = window.set_focus();
                            }
                        }
                    });

                if let Some(icon) = app.default_window_icon() {
                    tray_builder = tray_builder.icon(icon.clone());
                }

                let _ = tray_builder.build(app)?;
            }

            Ok(())
        });

    #[cfg(desktop)]
    {
        // REGISTER DESKTOP-ONLY PLUGINS INCLUDING AUTO-UPDATER AND PROCESS RELAUNCH
        builder = builder
            .plugin(tauri_plugin_shell::init())
            .plugin(tauri_plugin_notification::init())
            .plugin(tauri_plugin_process::init())
            .plugin(tauri_plugin_updater::Builder::new().build());
    }

    #[cfg(mobile)]
    {
        // ON MOBILE (ANDROID/IOS), THE SHELL PLUGIN AND DESKTOP TOOLS ARE SKIPPED;
        // DOWNLOADS CONTINUE USING RAPIDAPI ONLY.
    }

    builder
        .invoke_handler(tauri::generate_handler![
            get_system_metrics,
            downloader::commands::get_app_settings,
            downloader::commands::save_app_settings,
            downloader::commands::get_video_info,
            downloader::commands::get_available_resolutions,
            downloader::commands::get_playlist_info,
            downloader::commands::search_youtube_videos,
            downloader::commands::start_download,
            downloader::commands::get_web_media_info,
            downloader::commands::start_web_download,
            downloader::commands::cancel_download,
            downloader::commands::pause_download,
            downloader::commands::resume_download
        ])
        .run(tauri::generate_context!())
        .expect("Error al ejecutar la aplicación Tauri");
}
