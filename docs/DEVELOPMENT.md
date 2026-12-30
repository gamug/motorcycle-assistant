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
| `pre-commit`, `pre-push` | `bash scripts/check.sh`: format, lint, type checks, secret scan, `.env` key check, tracked-installer check, interface design validator |
| `commit-msg` | Conventional Commits ending in `[FR-nnn][WI-nnn][TASK-nnn]` (FR-001 needs only `[FR-001]`) |
| CI, on pull requests and pushes to `master` | `bash scripts/check.sh --ci`: all gates, including tests, the tests of the key check, `cargo audit` and Work Item tracking |

The hooks check the files in the working tree, not only what is staged (the staged secret scan is the exception); CI checks the committed content.

Beyond the gates in `config.yaml`, `check.sh` runs `cargo clippy --workspace --all-targets -- -D warnings`, so that no crate of the workspace is left unlinted, and the same for `ecta-app` with `--features dev-env`, so that the code of a development run stays compiled.

Two more checks keep the keys out of the public repository:

- `scripts/check_env_key.sh` fails, naming the files, when the value of `LLM_API_KEY` in `.env` is in a tracked or staged file. It does nothing without `.env` or with the key empty there, as in CI. With a key there, it also fails, naming the file, when a tracked or staged file starts with a UTF-16 byte order mark, because it cannot search that file. Only UTF-16 files that start with that mark are caught; UTF-16 text without one, such as what PowerShell 5.1 appends with `>>` to an ASCII file, is not. The key check compares against the `.env` of the current working tree, so a second worktree needs its own copy for the check to work. `bash scripts/test_check_env_key.sh` tests it in temporary repositories with invented keys.
- `check.sh` fails when a program or installer (`.exe`, `.msi`, `.msix`, `.appx`) is tracked, because the owner's release build holds a key (`adr-014`). `.gitignore` leaves them out.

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
npm --prefix app run dev                          # development run, live-reloading frontend on port 1420
npm --prefix app run tauri -- build --no-bundle   # installed run: build target/release/ecta-app.exe
cargo build --release                             # every crate except ecta-dev-env
```

The window is empty so far. There is no installer yet (WI-019).

### Development runs and installed runs

A development run is a build with the Cargo feature `dev-env`, which is off by default; `npm run dev` turns it on. Every other build, including `cargo run` and `tauri build`, is an installed run. Nothing changes this at run time.

| | Development run | Installed run |
| :--- | :--- | :--- |
| Provider keys | Read from the process environment, then the repository's `.env`; they cannot be saved or removed | Saved in Windows Credential Manager as `Ecta/llm-api-key`, for this computer only |
| `.env` | Read for the key | Never read |

A development build cannot be released: with `dev-env`, `cargo build -p ecta-app --release` and `tauri build`, also with `--debug`, fail with a message that says so. A test fails if `ecta-app` depends on `ecta-dev-env` with its default features. `ecta-dev-env` is not among the workspace's default members, so a plain `cargo build`, `cargo clippy` or `cargo test` at the root leaves it out; add `--workspace` to include it.

The key is the saved one. Without it, a build that carries a default key uses that one, only for `https://api.deepseek.com` (`adr-014`). No build carries one yet (WI-019).

### Logs

The app writes `ecta.log` in `%LOCALAPPDATA%\dev.ecta.desktop\logs`. At 5 MB it becomes `ecta.log.1`, replacing the older one. Only events of the `ecta` crates are written, and none holds a key or text of a manual or a question. If the file cannot be written the app goes on and says so once on the error stream, which only a development run shows.

### Tests and Windows Credential Manager

`cargo test --workspace` saves and removes invented keys in Windows Credential Manager under names that start with `Ecta-test/`. A test run that is stopped halfway can leave one behind; `cmdkey /list` shows it, and `cmdkey /delete:<its name>` removes it.

The credential libraries (`keyring-core` and its Windows store) make intermediate copies of a key in memory that the adapter cannot clear.

## Code layout

The root `Cargo.toml` is a workspace; shared dependency versions are in its `[workspace.dependencies]`, and `Cargo.lock` is committed.

| Path | Holds |
| :--- | :--- |
| `crates/ecta-core` | Domain types, the typed settings, and the storage and key-store traits; no database, UI or HTTP library |
| `crates/ecta-keys-windows` | The key store in Windows Credential Manager (`adr-012`) |
| `crates/ecta-dev-env` | The read-only key source of development runs |
| `crates/ecta-storage-sqlite` | The SQLite adapter of the storage traits and its migrations |
| `crates/ecta-resilience` | Time limit, retries and circuit breaker of the calls outside the program |
| `crates/ecta-testkit` | In-memory implementations and contract tests; only a dev-dependency |
| `crates/ecta-progress` | Progress, saved state and atomic writes of long processes |
| `crates/spikes` | Library spikes: a workspace of its own, not built by CI, nothing in it ships |
| `app/` | Svelte and TypeScript frontend, built with Vite; tests beside the components |
| `app/src-tauri` | `ecta-app`, the Tauri crate of the desktop app |

## Spikes

The reports are in `docs/spikes/`. The tests of the spikes run only by hand. The PDF and OCR spike needs PDFium and Tesseract; the embeddings spike needs its downloaded model, and its build takes a prebuilt ONNX Runtime from the internet unless it is already cached.

```bash
cargo test --locked --manifest-path crates/spikes/Cargo.toml -p spike-pdf-ocr
cargo test --locked --manifest-path crates/spikes/Cargo.toml -p spike-embeddings
cargo test --locked --manifest-path crates/spikes/Cargo.toml -p spike-llm
cargo audit --file crates/spikes/Cargo.lock
```

The embeddings spike downloads its model once (about 490 MB, into the Git-ignored `vendor/`), then embeds invented text, without a connection of its own, and saves the vectors in `data/spike-embeddings/`:

```bash
cargo run --release --locked --manifest-path crates/spikes/Cargo.toml -p spike-embeddings -- download  # fetch or continue
cargo run --release --locked --manifest-path crates/spikes/Cargo.toml -p spike-embeddings -- status    # how far the download is
cargo run --release --locked --manifest-path crates/spikes/Cargo.toml -p spike-embeddings              # embed
```

`download` takes `--restart`, `--bars` and `--no-bars`, with the same meaning as below.

The PDF and OCR spike reads the manuals in `input/` and saves counts in `data/spike-pdf-ocr/`, both Git-ignored. It is a long process (4 to 8 minutes):

```bash
cargo run --release --locked --manifest-path crates/spikes/Cargo.toml -p spike-pdf-ocr            # run or resume
cargo run --release --locked --manifest-path crates/spikes/Cargo.toml -p spike-pdf-ocr -- status  # what is done and left
```

`--bars` and `--no-bars` choose the kind of progress. After a change of inputs, versions or settings it stops; `--restart` begins again in a new folder, unless the newest run is unfinished and has the same inputs, versions and settings; then it continues that run and says so. It takes the path of Tesseract from `--tesseract` or the `TESSERACT_PATH` environment variable, with the default install path otherwise. Unlike `scripts/init.sh`, it does not read `.env`.

The LLM spike sends invented questions to DeepSeek with `LLM_API_KEY` from the environment or `.env`, so it costs money. Its ledger, `data/spike-llm/ledger.json`, allows 30 calls and 1 USD in total; never delete it. The first real run used 19 calls, so only 11 remain: another full run needs 19, would stop partway and needs a new approval. It is a debug build: `ecta-dev-env` fails a release one, so build the spikes one package at a time with `--release`.

```bash
cargo run --locked --manifest-path crates/spikes/Cargo.toml -p spike-llm            # run or resume
cargo run --locked --manifest-path crates/spikes/Cargo.toml -p spike-llm -- status  # done, left, calls and cost
```

It takes `--restart`, `--bars` and `--no-bars`. Its tests use a local server and need no key or network.

## Settings

Copy `.env.example` to `.env` and fill it in. Set `TESSERACT_PATH` to `C:\Program Files\Tesseract-OCR\tesseract.exe`; `scripts/init.sh` reads it from there.

`ecta-core` checks these application settings when it loads them, from named values or from a `settings.json` file. No program reads them yet.

| Name | Default | Allowed |
| :--- | :--- | :--- |
| `LLM_URL` | `https://api.deepseek.com` | An `https` address, or `http` to this computer (`localhost`, `127.x.x.x`, `[::1]`); no user name, query, fragment or port 0 |
| `LLM_MODEL` | `deepseek-flash` | Text without spaces or control characters |
| `LLM_THINKING` | off | `true` or `false` (in `settings.json`, without quotes) |

An empty value means the default. `settings.json` never holds a key: a name it does not know is refused, and so is a name given twice. An error never repeats any text of the input, so it does not show the unknown name; it lists the allowed ones.

## Installer rule

Every runtime dependency of the desktop app ships inside the Windows installer (`adr-011`). Do not add a dependency the mechanic would have to install.
