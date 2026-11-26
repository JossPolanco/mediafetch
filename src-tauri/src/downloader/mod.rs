pub mod api;
pub mod commands;
pub mod control;
#[cfg(desktop)]
pub mod desktop_downloader;
pub mod filesystem;
pub mod models;
pub mod mp4_fix;
pub mod web_api;
pub mod youtube_search;

/// Devuelve el identificador del motor de descarga objetivo según la plataforma compilada.
/// Actualmente el flujo de RapidAPI sigue activo en todas las plataformas hasta el siguiente sprint.
#[cfg(desktop)]
#[allow(dead_code)]
pub const PLATFORM_TARGET: &str = "desktop";

#[cfg(mobile)]
#[allow(dead_code)]
pub const PLATFORM_TARGET: &str = "mobile";
