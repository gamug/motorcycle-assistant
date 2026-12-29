# Development environment

Windows 11, on the host (no containers). The repository is public: keep manuals, keys and links to the manuals out of Git.

## Tools

| Tool | Version checked | How to get it |
| :--- | :--- | :--- |
| Visual Studio 2022 Build Tools (C++ x64) and Windows SDK | SDK 10.0.26100 | `winget install Microsoft.VisualStudio.2022.BuildTools`, then select "Desktop development with C++" |
| WebView2 runtime | 159.0 | Included in Windows 11 |
| Rust | 1.100.1 | `rustup`; `rust-toolchain.toml` selects it |
| Node | 24.19.0 | See `.nvmrc` |
| Python through `uv` | 3.12 | Only for the SDD validation scripts |
| cocogitto | 7.0.0 | `cargo install --locked cocogitto@7.0.0` |
| cargo-audit | 0.23.0 | `cargo install --locked cargo-audit@0.23.0` |
| gitleaks | 8.30.1 | `winget install Gitleaks.Gitleaks` |
| Tesseract with `spa` and `eng` | 5.5.0 | Installer from the [UB Mannheim page](https://github.com/UB-Mannheim/tesseract/wiki); under "Additional language data" select Spanish, then check with `tesseract --list-langs` |
| PDFium | chromium/8244 | `bash scripts/fetch_pdfium.sh` |

Tauri's command-line tool and the npm packages arrive with the code skeleton in WI-008.

## Settings

Copy `.env.example` to `.env` and fill it in. Set `TESSERACT_PATH` to `C:\Program Files\Tesseract-OCR\tesseract.exe`.

## Installer rule

Every runtime dependency of the desktop app ships inside the Windows installer (`adr-011`). Do not add a dependency the mechanic would have to install.
