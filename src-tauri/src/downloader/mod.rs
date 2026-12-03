pub mod api;
pub mod commands;
pub mod control;
#[cfg(desktop)]
pub mod desktop_downloader;
pub mod filesystem;
pub mod metadata_tags;
pub mod models;
pub mod mp4_fix;
pub mod settings;
pub mod web_api;
pub mod youtube_search;

/// RETURNS THE TARGET PLATFORM NAME ("DESKTOP" OR "MOBILE") DEPENDING ON WHERE THE APP IS BUILT.
#[cfg(desktop)]
#[allow(dead_code)]
pub const PLATFORM_TARGET: &str = "desktop";

#[cfg(mobile)]
#[allow(dead_code)]
pub const PLATFORM_TARGET: &str = "mobile";
