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

Tauri's command-line tool and the other npm packages are development dependencies in `app/package.json`; `npm --prefix app ci` installs them.

## Set up a clean checkout

Install the tools above, then run from Git Bash:

```bash
bash scripts/init.sh
```

It reports every missing prerequisite at once, installs cocogitto and cargo-audit if absent, fetches PDFium, installs the locked crates and npm packages, creates `.env` if there is none and turns on the Git hooks. It is safe to run again: after fixing a reported problem, run it once more.

## Hooks and CI

| Where | Runs |
| :--- | :--- |
| `pre-commit`, `pre-push` | `bash scripts/check.sh`: format, lint, type checks, secret scan, interface design validator |
| `commit-msg` | Conventional Commits ending in `[FR-nnn][WI-nnn][TASK-nnn]` (FR-001 needs only `[FR-001]`) |
| CI, on pull requests and pushes to `master` | `bash scripts/check.sh --ci`: all gates, including tests, `cargo audit` and Work Item tracking |

The hooks check the files in the working tree, not only what is staged (the staged secret scan is the exception); CI checks the committed content.

Beyond the gates in `config.yaml`, `check.sh` runs `cargo clippy --workspace --all-targets -- -D warnings`, so that no crate of the workspace is left unlinted.

CI keeps the downloaded crates and the `target/` folder in a cache (`actions/cache`), keyed on `rust-toolchain.toml` and `Cargo.lock`.

To recover: if a hook fails, fix what it reports and commit again. To turn the hooks off on a machine, `git config --unset core.hooksPath`.

## Baseline checks

Run from the project root in Git Bash. Each command must succeed.

```bash
"/c/Program Files/Tesseract-OCR/tesseract.exe" --list-langs          # lists eng and spa
python -c "import ctypes; ctypes.WinDLL('./vendor/pdfium/pdfium.dll'); print('ok')"
printf 'fn main(){}' | rustc - -o target/linkcheck.exe               # proves the C++ linker works
cog --version && cargo audit --version
gitleaks detect --no-banner
python scripts/validate_sdd.py tracking
python scripts/validate_sdd.py design
```

The Rust checks:

```bash
cargo fetch --locked
cargo test --workspace --locked
cargo audit
```

The frontend checks:

```bash
npm --prefix app ci
npm --prefix app run format:check
npm --prefix app run lint
npm --prefix app run check
npm --prefix app test
```

## Run and build the app

```bash
npm --prefix app run dev                          # run with a live-reloading frontend on port 1420
npm --prefix app run tauri -- build --no-bundle   # build target/release/ecta-app.exe
```

The window is empty so far. There is no installer yet (WI-019).

## Code layout

The root `Cargo.toml` is a workspace; shared dependency versions are in its `[workspace.dependencies]`, and `Cargo.lock` is committed.

| Path | Holds |
| :--- | :--- |
| `crates/ecta-core` | Domain types and the typed settings; no database, UI or HTTP library |
| `app/` | Svelte and TypeScript frontend, built with Vite; tests beside the components |
| `app/src-tauri` | `ecta-app`, the Tauri crate of the desktop app |

## Settings

Copy `.env.example` to `.env` and fill it in. Set `TESSERACT_PATH` to `C:\Program Files\Tesseract-OCR\tesseract.exe`.

`ecta-core` checks these application settings when it loads them, from named values or from a `settings.json` file. No program reads them yet.

| Name | Default | Allowed |
| :--- | :--- | :--- |
| `LLM_URL` | `https://api.deepseek.com` | An `https` address, or `http` to this computer (`localhost`, `127.x.x.x`, `[::1]`); no user name, query, fragment or port 0 |
| `LLM_MODEL` | `deepseek-flash` | Text without spaces or control characters |
| `LLM_THINKING` | off | `true` or `false` (in `settings.json`, without quotes) |

An empty value means the default. `settings.json` never holds a key: a name it does not know is refused, and so is a name given twice. An error never repeats any text of the input, so it does not show the unknown name; it lists the allowed ones.

## Installer rule

Every runtime dependency of the desktop app ships inside the Windows installer (`adr-011`). Do not add a dependency the mechanic would have to install.
