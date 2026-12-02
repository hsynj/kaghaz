<div align="center">
  <img src="public/kaghaz-icon.png" alt="Kaghaz Icon" width="96" height="96" />

  <h1>Kaghaz (کاغذ)</h1>

  <p>
    <strong>A fast, modern, native word processor with first-class Persian/RTL &amp; BiDi support.</strong><br />
    <em>واژه‌پرداز مدرن، سریع و بومی با پشتیبانی درجه‌یک از زبان فارسی و راست‌به‌چپ</em>
  </p>

  <p>
    Flagship Word Processor of the upcoming <strong>Daftar</strong> desktop office suite (<strong>Kaghaz</strong> · <strong>Jadval</strong> · <strong>Pardeh</strong>).
  </p>

  <p>
    <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue.svg" alt="MIT License" /></a>
    <img src="https://img.shields.io/badge/Tauri-v2-24C8D8?logo=tauri&logoColor=white" alt="Tauri v2" />
    <img src="https://img.shields.io/badge/Rust-Backend-DEA584?logo=rust&logoColor=black" alt="Rust" />
    <img src="https://img.shields.io/badge/React-19-61DAFB?logo=react&logoColor=black" alt="React 19" />
  </p>
</div>

---

<div align="center">
  <img src="docs/screenshot.png" alt="Kaghaz Screenshot" width="900" />
</div>

## Key Features

- **Native `.docx` Read & Write (Rust AST)** — Opens and saves standard OOXML `.docx` files directly through a dedicated Rust AST parser/serializer with round-trip fidelity.
- **First-Class Persian / RTL & BiDi Support** — Native right-to-left paragraph direction, mixed bidirectional text handling, and clean typography built from the ground up.
- **Zero-Dependency Native PDF Export** — Powered by an embedded [Typst](https://typst.app/) engine compiled directly into the binary — no LibreOffice, LaTeX, or external print tools required.
- **Tables & Document Styles** — Create, edit, and format structured tables alongside headings, text styles, highlights, colors, links, and alignment controls.
- **Rich Image Controls** — Insert images with customizable opacity and text-wrapping layouts.
- **Auto-Save & Crash Recovery** — Continuous background snapshots protect your work against unexpected shutdowns or crashes.
- **Recent Files** — Quick access to your recently opened and edited documents right from launch.
- **Lightweight Native Binary (~22 MiB)** — Built with Tauri v2 and Rust for instant startup and minimal memory footprint compared to Electron-based editors.

## Download & Install

Pre-built installers are published on the [GitHub Releases](../../releases) page.

### Linux

- **Debian / Ubuntu (`.deb`):**
  ```bash
  sudo apt install ./kaghaz_*_amd64.deb
  ```
- **Universal (`.AppImage`):**
  ```bash
  chmod +x kaghaz_*_amd64.AppImage
  ./kaghaz_*_amd64.AppImage
  ```

### Windows

- **NSIS Installer (`.exe`):** Download and run `kaghaz_*_x64-setup.exe`.
- **MSI Package (`.msi`):** Download and run `kaghaz_*_x64_en-US.msi`.

## Build from Source

### Prerequisites

- [Node.js](https://nodejs.org/) (v20+)
- [Rust](https://www.rust-lang.org/tools/install) (stable toolchain)
- **Linux only** — Tauri v2 system libraries (Ubuntu/Debian):
  ```bash
  sudo apt-get update
  sudo apt-get install -y \
    libwebkit2gtk-4.1-dev \
    libayatana-appindicator3-dev \
    librsvg2-dev \
    patchelf \
    build-essential \
    curl \
    wget \
    file \
    libxdo-dev \
    libssl-dev
  ```

### Clone & Run

```bash
git clone https://github.com/<your-username>/kaghaz.git
cd kaghaz
npm ci
```

Start the app in development mode:

```bash
npm run tauri dev
```

Build optimized production installers:

```bash
npm run tauri build
```

Run frontend and Rust tests:

```bash
npm test
cargo test --manifest-path src-tauri/Cargo.toml
```

## Roadmap — The Daftar Office Suite

**Kaghaz** is the first pillar of **Daftar (دفتر)**, an open-source, lightweight, Persian-friendly native desktop office suite:

- [x] **Kaghaz (کاغذ)** — Word Processor (`.docx` + embedded Typst PDF export)
- [ ] **Jadval (جدول)** — Spreadsheets (`.xlsx` compatible, fast Rust calculation engine)
- [ ] **Pardeh (پرده)** — Presentations (`.pptx` compatible, crisp slide layouts & export)

## License

This project is licensed under the [MIT License](LICENSE).
