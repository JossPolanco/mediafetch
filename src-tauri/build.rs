use std::fs;
use std::path::Path;

fn parse_env_file_for_api_key(path: &Path) -> Option<String> {
    let content = fs::read_to_string(path).ok()?;
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let Some((key, value)) = trimmed.split_once('=') else {
            continue;
        };
        let key = key.trim();
        if key == "RAPID_API_KEY" || key == "RAPPID_API_KEY" {
            let cleaned = value.trim().trim_matches('"').trim_matches('\'').trim();
            if !cleaned.is_empty() {
                return Some(cleaned.to_string());
            }
        }
    }
    None
}

fn resolve_compile_time_api_key() -> Option<String> {
    if let Ok(val) = std::env::var("RAPID_API_KEY").or_else(|_| std::env::var("RAPPID_API_KEY")) {
        let cleaned = val.trim().trim_matches('"').trim_matches('\'').trim();
        if !cleaned.is_empty() {
            return Some(cleaned.to_string());
        }
    }

    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").ok()?;
    let manifest_path = Path::new(&manifest_dir);

    for candidate in [manifest_path.join("../.env"), manifest_path.join(".env")] {
        if let Some(found) = parse_env_file_for_api_key(&candidate) {
            return Some(found);
        }
    }

    None
}

fn main() {
    println!("cargo:rerun-if-changed=../.env");
    println!("cargo:rerun-if-changed=.env");
    println!("cargo:rerun-if-env-changed=RAPID_API_KEY");
    println!("cargo:rerun-if-env-changed=RAPPID_API_KEY");

    if let Some(api_key) = resolve_compile_time_api_key() {
        println!("cargo:rustc-env=BUNDLED_RAPID_API_KEY={api_key}");
    }

    tauri_build::build()
}
