# ⚡ Youtube Downloader

> **Ultra-lightweight desktop architecture engineered with Tauri v2, Rust, React, and TypeScript.** Optimized at the OS and runtime level to operate with instant responsiveness even on modest or legacy hardware with **4 GB of RAM**.

![Tauri](https://img.shields.io/badge/Tauri_v2-24C8DB?style=for-the-badge&logo=tauri&logoColor=FFFFFF)
![Rust](https://img.shields.io/badge/Rust-000000?style=for-the-badge&logo=rust&logoColor=white)
![React](https://img.shields.io/badge/React_19-20232A?style=for-the-badge&logo=react&logoColor=61DAFB)
![TypeScript](https://img.shields.io/badge/TypeScript-3178C6?style=for-the-badge&logo=typescript&logoColor=white)
![Vite](https://img.shields.io/badge/Vite-646CFF?style=for-the-badge&logo=vite&logoColor=white)
![TailwindCSS](https://img.shields.io/badge/Tailwind_CSS-06B6D4?style=for-the-badge&logo=tailwindcss&logoColor=white)
![DaisyUI](https://img.shields.io/badge/DaisyUI-5A0EF8?style=for-the-badge&logo=daisyui&logoColor=white)
![Framer Motion](https://img.shields.io/badge/Motion-0055FF?style=for-the-badge&logo=framer&logoColor=white)

---

## 🛠️ Prerequisites

To develop and build locally on Windows 10/11 (64-bit), ensure you have:

1. **Node.js** (v20 LTS or v22+) & **pnpm** (`pnpm -v`).
2. **Rust Toolchain** (`rustup`, `cargo`, `rustc` with `x86_64-pc-windows-msvc` target).
3. **C++ Build Tools for Visual Studio** (Desktop development with C++) & **WebView2 Runtime**.

Verify your installed toolchain with:
```powershell
node -v
pnpm -v
cargo -V
rustc -Vv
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

### 3. Build Production Installer (`.msi` / `.exe`)
Generates the fully optimized standalone distribution bundle in `src-tauri/target/release/bundle/`:
```powershell
pnpm run tauri build
```
