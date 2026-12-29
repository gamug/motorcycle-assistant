# Development environment

Windows 11, on the host (no containers). The repository is public: keep manuals, keys and links to the manuals out of Git.

## Tools

| Tool | Version checked | How to get it |
| :--- | :--- | :--- |
| Visual Studio 2022 Build Tools (C++ x64) and Windows SDK | SDK 10.0.26100 | `winget install Microsoft.VisualStudio.2022.BuildTools`, then select "Desktop development with C++" |
| Git for Windows (Git Bash) | any recent | `winget install Git.Git`; run the `bash` commands here from Git Bash |
| WebView2 runtime | 159.0 | Included in Windows 11 |
| Rust | 1.100.1 | `rustup`; `rust-toolchain.toml` selects it |
| Node | 24.19.0 | See `.nvmrc` |
| Python through `uv` | 3.12 | Only for the SDD validation scripts |
| cocogitto | 7.0.0 | `cargo install --locked cocogitto@7.0.0` |
| cargo-audit | 0.23.0 | `cargo install --locked cargo-audit@0.23.0` |
| gitleaks | 8.30.1 | `winget install Gitleaks.Gitleaks` |
| Tesseract with `spa` and `eng` | 5.5.0 | Installer from the [UB Mannheim page](https://github.com/UB-Mannheim/tesseract/wiki); under "Additional language data" select Spanish, then run the Tesseract check below |
| PDFium | chromium/8244 | `bash scripts/fetch_pdfium.sh` |

Tauri's command-line tool and the npm packages arrive with the code skeleton in WI-008.

## Baseline checks

Run from the project root in Git Bash. Each command must succeed.

```bash
"/c/Program Files/Tesseract-OCR/tesseract.exe" --list-langs          # lists eng and spa
python -c "import ctypes; ctypes.WinDLL('./vendor/pdfium/pdfium.dll'); print('ok')"
printf 'fn main(){}' | rustc - -o target/linkcheck.exe               # proves the C++ linker works
cog --version && cargo audit --version
gitleaks detect --no-banner
python skills/sdd-init/scripts/validate_sdd.py tracking
python skills/sdd-init/scripts/validate_sdd.py design
```

The Cargo and npm checks (build, test, lint, format, `cargo audit`) are not run until WI-008 adds `Cargo.toml` and `app/package.json`. The scripts from WI-006 print a message for each one they skip.

## Settings

Copy `.env.example` to `.env` and fill it in. Set `TESSERACT_PATH` to `C:\Program Files\Tesseract-OCR\tesseract.exe`.

## Installer rule

Every runtime dependency of the desktop app ships inside the Windows installer (`adr-011`). Do not add a dependency the mechanic would have to install.
