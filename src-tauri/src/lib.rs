mod downloader;

use serde::Serialize;
use sysinfo::{Pid, ProcessesToUpdate, System};

/// DTO serializable que enviaremos a React con el desglose real de RAM
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SystemMemoryReport {
    rust_core_mb: f64,
    total_system_ram_mb: u64,
    used_system_ram_mb: u64,
}

/// Comando invocable desde React: `invoke('get_system_metrics')`
/// Lee directamente del kernel de Windows el consumo de RAM del proceso actual.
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
    // Carga variables desde .env en desarrollo local (no falla si no existe en producción)
    let _ = dotenvy::dotenv();

    #[allow(unused_mut)]
    let mut builder = tauri::Builder::default()
        .manage(downloader::control::DownloadControl::default())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_http::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_dialog::init());

    #[cfg(desktop)]
    {
        builder = builder.plugin(tauri_plugin_shell::init());
    }

    #[cfg(mobile)]
    {
        // En móvil (Android/iOS) se omite `tauri-plugin-shell` y los sidecars nativos;
        // las descargas continúan operando exclusivamente mediante RapidAPI.
    }

    builder
        .invoke_handler(tauri::generate_handler![
            get_system_metrics,
            downloader::commands::get_video_info,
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
