# ⚡ Youtube Downloader

> **Cross-platform video & audio downloader for Desktop and Android built with Tauri v2, Rust, React, and TypeScript.** Search YouTube or paste links from YouTube, TikTok, Instagram, and more to download MP4 video or MP3 audio with custom trimming, embedded ID3 metadata & cover art, download queues, and playlists—powered by `yt-dlp` + `ffmpeg` on PC and RapidAPI on Android.

![Tauri](https://img.shields.io/badge/Tauri_v2-24C8DB?style=for-the-badge&logo=tauri&logoColor=FFFFFF)
![Rust](https://img.shields.io/badge/Rust-000000?style=for-the-badge&logo=rust&logoColor=white)
![React](https://img.shields.io/badge/React_19-20232A?style=for-the-badge&logo=react&logoColor=61DAFB)
![TypeScript](https://img.shields.io/badge/TypeScript-3178C6?style=for-the-badge&logo=typescript&logoColor=white)
![Vite](https://img.shields.io/badge/Vite-646CFF?style=for-the-badge&logo=vite&logoColor=white)
![TailwindCSS](https://img.shields.io/badge/Tailwind_CSS-06B6D4?style=for-the-badge&logo=tailwindcss&logoColor=white)
![DaisyUI](https://img.shields.io/badge/DaisyUI-5A0EF8?style=for-the-badge&logo=daisyui&logoColor=white)
![Framer Motion](https://img.shields.io/badge/Motion-0055FF?style=for-the-badge&logo=framer&logoColor=white)
![yt-dlp](https://img.shields.io/badge/yt--dlp-FF0000?style=for-the-badge&logo=youtube&logoColor=white)
![FFmpeg](https://img.shields.io/badge/FFmpeg-007808?style=for-the-badge&logo=ffmpeg&logoColor=white)

---

## 🛠️ Prerequisites

### 1. Core Toolchain (Desktop & Android)
To develop and build locally on **Windows 10/11 (64-bit)** or **Linux (64-bit)**, ensure you have:

1. **Node.js** (v20 LTS or v22+) & **pnpm** (`corepack enable` or `npm i -g pnpm`).
2. **Rust Toolchain** (`rustup`, `cargo`, `rustc` — e.g. `x86_64-pc-windows-msvc` on Windows).
3. **Desktop OS Dependencies:**
   * **Windows:** **C++ Build Tools for Visual Studio** (*Desktop development with C++*) & **WebView2 Runtime**.
   * **Linux:** Standard Tauri system libraries (`libwebkit2gtk-4.1-dev`, `build-essential`, `curl`, `wget`, `file`, `libxdo-dev`, `libssl-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`).

Verify your installed toolchain with:
```powershell
node -v
pnpm -v
cargo -V
rustc -Vv
```

### 2. Android Toolchain (Required only for Android Builds)
To compile APKs (`pnpm tauri android build`), you also need:

1. **Java JDK 17+** (`JAVA_HOME` configured).
2. **Android Studio / Android SDK** (SDK Platform 37 / `minSdk` 24+) & **Android NDK** (`ANDROID_HOME` and `NDK_HOME` environment variables set).
3. **Rust Android Targets:**
   ```powershell
   rustup target add aarch64-linux-android armv7-linux-androideabi
   ```
4. **Release Signing (Optional):** For signed release APKs, place `release-key.jks` in `src-tauri/gen/android/` (or use `--debug` for unsigned/debug builds).

### 3. Desktop Sidecar Binaries (`yt-dlp` & `ffmpeg`)

> **Note:** These binaries are **required only for Desktop builds** (Windows/Linux) and are not included in the repository. Android builds ignore them automatically.

#### 1. Download `yt-dlp`
* **Official Releases:** https://github.com/yt-dlp/yt-dlp/releases/latest
* **Windows (64-bit):** Under **Assets**, download `yt-dlp.exe` (standalone executable).
* **Linux (64-bit):** Under **Assets**, download `yt-dlp_linux` and grant execute permissions (`chmod +x yt-dlp_linux`).

#### 2. Download `ffmpeg`
* **Official Pre-built Releases:** https://github.com/BtbN/FFmpeg-Builds/releases/latest
* **Windows (64-bit):** Under **Assets**, download `ffmpeg-master-latest-win64-gpl.zip`. Open the archive, navigate to `bin/`, and extract **only** `ffmpeg.exe` (`ffplay.exe` and `ffprobe.exe` are not needed).
* **Linux (64-bit):** Under **Assets**, download `ffmpeg-master-latest-linux64-gpl.tar.xz` and extract the `ffmpeg` binary from `bin/` (ensure it is executable with `chmod +x ffmpeg`).

#### 3. Rename and Place in `src-tauri/binaries/` (Required for Tauri v2)
Tauri v2 requires sidecar binaries to include the OS **target triple** suffix so they can be bundled correctly:

1. Create the `src-tauri/binaries/` directory if it does not exist.
2. Move and rename both binaries according to your target platform:

| Platform | `yt-dlp` Filename | `ffmpeg` Filename |
| :--- | :--- | :--- |
| **Windows (64-bit)** | `yt-dlp-x86_64-pc-windows-msvc.exe` | `ffmpeg-x86_64-pc-windows-msvc.exe` |
| **Linux (64-bit)** | `yt-dlp-x86_64-unknown-linux-gnu` | `ffmpeg-x86_64-unknown-linux-gnu` |

### 4. RapidAPI Keys (Required for Mobile / RapidAPI Mode)
To use YouTube Search, YouTube RapidAPI, and Web RapidAPI downloads (required on Android and optional fallback on Desktop), subscribe to these two RapidAPI services:

* **YouTube API (`RAPID_YOUTUBE_DOWNLOADER_KEY`):** https://rapidapi.com/valsuttlej53/api/youtube-info-download-api
* **Web / Multi-Platform API (`RAPID_WEB_DOWNLOADER_KEY`):** https://rapidapi.com/coder2077/api/instagram-tiktok-youtube-downloader

You can enter these keys directly inside the app under **Ajustes** (`/settings`), or bundle them at compile time by creating a `.env` file in the project root:
```env
RAPID_YOUTUBE_DOWNLOADER_KEY=your_youtube_rapidapi_key
RAPID_WEB_DOWNLOADER_KEY=your_web_rapidapi_key
```

---

## 🚀 Step-by-Step Setup and Execution

### 1. Install Frontend Dependencies
```powershell
pnpm install
```

### 2. Run in Development Mode
Starts the Vite dev server with Hot-Module-Reload and opens the native Tauri desktop window:
```powershell
pnpm run tauri dev
```

### 3. Build for Desktop (PC / Windows)
Generates the fully optimized standalone executable and installers (`.exe` NSIS / `.msi`):
```powershell
pnpm tauri build
```
* **Standalone executable:** `src-tauri/target/release/youtube-downloader.exe`
* **Installers:** `src-tauri/target/release/bundle/nsis/` and `src-tauri/target/release/bundle/msi/`

To compile only the `.exe` without packaging installers:
```powershell
pnpm tauri build --no-bundle
```

### 4. Build for Android (APK)
> Ensure the **Android Toolchain** prerequisites above (`JAVA_HOME`, `ANDROID_HOME`, `NDK_HOME`, and Rust Android targets) are configured.

Generate the Android APK:
```powershell
pnpm tauri android build --apk
```
* **Output APKs:** `src-tauri/gen/android/app/build/outputs/apk/` (`universal/release/` or `arm64/release/`).
* **Quick installable debug APK (no release keystore required):**
```powershell
pnpm tauri android build --apk --debug
```

### 5. Optional: Bundled RapidAPI Keys (`.env`)
If you place a `.env` file in the project root before building, `build.rs` embeds `RAPID_YOUTUBE_DOWNLOADER_KEY` and `RAPID_WEB_DOWNLOADER_KEY` at compile time so distributed builds work out of the box without exposing keys in the UI. Builds without `.env` can enter RapidAPI keys manually in **Ajustes** (`/settings`).
