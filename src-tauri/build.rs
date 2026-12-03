use std::fs;
use std::path::Path;

fn parse_env_file_for_key(path: &Path, target_key: &str) -> Option<String> {
    let content = fs::read_to_string(path).ok()?;
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let Some((key, value)) = trimmed.split_once('=') else {
            continue;
        };
        if key.trim() == target_key {
            let cleaned = value.trim().trim_matches('"').trim_matches('\'').trim();
            if !cleaned.is_empty() {
                return Some(cleaned.to_string());
            }
        }
    }
    None
}

fn resolve_compile_time_key(target_key: &str) -> Option<String> {
    if let Ok(val) = std::env::var(target_key) {
        let cleaned = val.trim().trim_matches('"').trim_matches('\'').trim();
        if !cleaned.is_empty() {
            return Some(cleaned.to_string());
        }
    }

    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").ok()?;
    let manifest_path = Path::new(&manifest_dir);

    for candidate in [manifest_path.join("../.env"), manifest_path.join(".env")] {
        if let Some(found) = parse_env_file_for_key(&candidate, target_key) {
            return Some(found);
        }
    }

    None
}

fn main() {
    println!("cargo:rerun-if-changed=../.env");
    println!("cargo:rerun-if-changed=.env");
    println!("cargo:rerun-if-env-changed=RAPID_YOUTUBE_DOWNLOADER_KEY");
    println!("cargo:rerun-if-env-changed=RAPID_WEB_DOWNLOADER_KEY");

    if let Some(api_key) = resolve_compile_time_key("RAPID_YOUTUBE_DOWNLOADER_KEY") {
        println!("cargo:rustc-env=BUNDLED_RAPID_YOUTUBE_DOWNLOADER_KEY={api_key}");
    }

    if let Some(web_key) = resolve_compile_time_key("RAPID_WEB_DOWNLOADER_KEY") {
        println!("cargo:rustc-env=BUNDLED_RAPID_WEB_DOWNLOADER_KEY={web_key}");
    }

    tauri_build::build()
}
