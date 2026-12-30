# SDD Tasks

Task register for the hierarchy `FR-001 > WI > Task` defined in [`PLAN.md`](./PLAN.md). Every task has exactly one parent Work Item.

**Completed Work Items:** WI-001, WI-002, WI-003, WI-004, WI-005, WI-006, WI-007

`$SKILL_DIR` is the directory containing the `sdd-init` skill's `SKILL.md` (see "Running the tooling" there); commands run from the project root.

Every Work Item and task carries a checkbox: `[ ]` is the template value and `[x]` means done. The change that finishes a Work Item's last task also closes the Work Item: it moves the section to `.sdd/CHANGELOG.md` in the shape shown there, adds the ID to the `Completed Work Items` line, and sets the `Status` in `.sdd/PLAN.md` to `done`. A Work Item whose tasks are all checked therefore never stays in `.sdd/TASKS.md`. Work Items and tasks added here carry the same boxes and fields and follow the same rule. Every task added to `.sdd/TASKS.md` for `FR-002` onward also carries: `- **Done when:** its pull request is merged after the review rounds the constitution requires, the last one with no blockers.`

When `.sdd/constitution.md` has an "Agent tiers" section, every task added for `FR-002` onward also carries the two lines below once its Work Item is designed; they are not filled in before the design. Without that section, leave both out. Tasks of a Work Item that had already started when the section was turned on do not carry them.

```text
- **Tier:** cheap, medium, or strong (`medium` when Trivial is yes); one-line reason
- **Trivial:** yes or no; one-line reason
```

## WI-008 — Workspace, configuration, storage interfaces and library spikes

- [ ] **Done** (checked only when every task below is checked)

### TASK-021 — Create the Cargo workspace and typed configuration

- [x] **Done**
- **Work Item:** WI-008
- **Depends on:** TASK-020
- **Acceptance criteria:** AC-FR020-01
- **Action:** After `adr-013` is `Accepted`, create the root `Cargo.toml` and `Cargo.lock` with `ecta-core`. Pin shared versions in `[workspace.dependencies]`, including `indicatif` (`adr-010`). Add the typed `Settings` with validation, loaded from a map of values or from `settings.json`. `LLM_URL` defaults to `https://api.deepseek.com` and `LLM_MODEL` to `deepseek-flash`; add a typed setting for thinking, off at first. Test that an invalid value names its field, that a non-loopback `http` URL is refused, and that no error prints a value marked secret. Add the gate `cargo clippy --workspace --all-targets -- -D warnings` to `scripts/check.sh`, with a comment saying it is a gate beyond `config.yaml` `quality.ci_gate_order`, which does not change. Remove the "no Cargo.toml yet" branches from `scripts/check.sh`, `scripts/init.sh` and `.github/workflows/validators.yml`, and update `docs/DEVELOPMENT.md`.
- **Verification:** `cargo fetch --locked`; `cargo test --workspace --locked`; `cargo audit`; `bash scripts/check.sh --ci` shows no skipped Rust gate.
- **Done when:** its pull request is merged after the review rounds the constitution requires, the last one with no blockers.
- **Tier:** medium; implements a stated design with common libraries
- **Trivial:** no; creates several files

### TASK-022 — Create the Tauri and Svelte skeleton

- [x] **Done**
- **Work Item:** WI-008
- **Depends on:** TASK-021
- **Acceptance criteria:** AC-FR020-01
- **Action:** Create `app/` (Svelte, TypeScript, Vite, Vitest, ESLint, Prettier, `svelte-check`) and `app/src-tauri/` (`ecta-app`) with the npm scripts that `config.yaml` names, and add the `tauri` and `dev` scripts that this task and TASK-024 use. The window opens an empty page: the skeleton is interface code but shows nothing, so it adds no layout, text or style. Expose no Tauri command, grant no permission the empty window does not need, and set a content security policy that allows only the app's own files. Set `devUrl` so the Rust gates compile without a built frontend. Use a plain placeholder icon, because the Windows build needs one; WI-019 asks for the final icon. Add one frontend test that mounts the page. Remove the "no app/package.json yet" branches. Measure a cold and a warm CI run and report both; add a Cargo cache with `actions/cache`, pinned by commit (approved by the owner).
- **Verification:** `npm --prefix app ci`; `npm --prefix app test`; `npm --prefix app run tauri -- build --no-bundle` succeeds and the program opens an empty window; `bash scripts/check.sh --ci` prints no `SKIPPED` line.
- **Done when:** its pull request is merged after the review rounds the constitution requires, the last one with no blockers.
- **Tier:** medium; standard skeleton with a stated layout
- **Trivial:** no; creates several files and changes CI

### TASK-023 — Add the storage traits with in-memory and SQLite implementations

- [x] **Done**
- **Work Item:** WI-008
- **Depends on:** TASK-021
- **Acceptance criteria:** AC-FR020-01
- **Action:** After `adr-015` is `Accepted`, add `PassageStore` and `VectorSearch` to `ecta-core`, the in-memory implementation and one contract suite to `ecta-testkit`, and `ecta-storage-sqlite` with its first migration through `sqlx`. Run the same suite on both. It covers: replacing a manual twice adds nothing; a failed write leaves the earlier data; removal deletes passages and vectors; search returns only the chosen motorcycle and general material, in a stable order; the first write records the index settings; a settings mismatch is refused by both writes and search, and a refused write changes nothing. Add `ecta-resilience` and run every query through it, with the limits, retries and breaker in the design record. Test each of them with a paused clock. Tests use temporary databases and invented text.
- **Verification:** `cargo test -p ecta-testkit -p ecta-storage-sqlite --locked`; `cargo test -p ecta-resilience --locked`; `cargo tree -p ecta-core -e normal` lists no database library; `bash scripts/check.sh --ci`.
- **Done when:** its pull request is merged after the review rounds the constitution requires, the last one with no blockers.
- **Tier:** medium; the contracts are set in the design record and the schema in `adr-015`
- **Trivial:** no; adds two crates and a schema

### TASK-024 — Add the key store and separate development from installed builds

- [x] **Done**
- **Work Item:** WI-008
- **Depends on:** TASK-022, TASK-023
- **Acceptance criteria:** AC-FR023-01, AC-FR023-06
- **Action:** After `adr-012` and `adr-014` are `Accepted`, add `KeyStore` to `ecta-core`, the in-memory fake and contract suite to `ecta-testkit`, `ecta-keys-windows`, and `ecta-dev-env` with the read-only environment source. Connect them in `ecta-app` through the `dev-env` feature, with both `compile_error!` checks and the `cargo tree` guard test from the design record. Run the key-store suite on the fake and on Windows Credential Manager, with an invented key under a unique `Ecta-test/` name that is removed even when a test fails. Test that the environment source returns a set key, reports a missing one and refuses to write, and that no key appears in `Debug` or error text. Add the rule that chooses between a saved key and a default key, tested with an invented default: a saved key wins, removal returns to the default, a read error is returned, a rejected key does not fall back, and the default is refused for any other address. Add the `.gitignore` entries, the `scripts/check.sh` check for tracked installers, and the key check for the `.env` key in tracked files as its own script, `scripts/check_env_key.sh`, which `scripts/check.sh` calls. The key check strips surrounding quotes and a trailing CR from the `.env` value before the empty test and the search, as `scripts/init.sh` does for `TESSERACT_PATH`. It reads tracked and staged content, reports only file names, and does nothing without `.env` or when `LLM_API_KEY=` there is empty, because an empty search pattern would match every file. The key's value never appears in output or in a command's arguments, which `gate()` echoes. List `default-members` in the root `Cargo.toml` without `ecta-dev-env`; the workspace clippy gate from TASK-021 still lints it, as the design record says. Document development and installed runs in `docs/DEVELOPMENT.md`. The entry screen is WI-018. Run the Windows Credential Manager calls through `ecta-resilience`. Write the log of `ecta-app` to a file of limited size in its local data folder (`adr-016`). The log writer is our own code in `ecta-app`. It writes `ecta.log` in the `logs` folder of the app's local data folder. Before a line would take the file past 5 MB, it closes the file, renames it to `ecta.log.1`, replacing the older one, and starts a new one, so logs never use more than about 10 MB. A failure to write or rename never stops the app and is reported once on the error stream, which an installed window app does not show, so it is seen only in development runs. Only events from `ecta` crates are written. Tests use a small limit and a temporary folder, and cover the rotation, a restart that continues the same file, and a folder that cannot be written.
- **Verification:** `cargo test --workspace --locked`; after the tests, `cmdkey /list` shows no `Ecta-test` entry; `cargo build -p ecta-app --release --features dev-env` fails with the stated message; a plain `cargo build --release` at the root succeeds; `scripts/check_env_key.sh`, run directly with an invented key in a temporary Git repository with its own `.env`, never by editing the real one, names a staged file that holds it, never prints it, and passes without `.env` and with an empty `LLM_API_KEY=`; it finds the key also when the `.env` value is quoted or its line ends in CRLF; `bash scripts/check.sh --ci`.
- **Done when:** its pull request is merged after the review rounds the constitution requires, the last one with no blockers.
- **Tier:** medium; the security boundary is decided in `adr-012`, `adr-014` and the design record
- **Trivial:** no; adds two crates and a security boundary

### TASK-025 — Spike PDF text and OCR

- [x] **Done**
- **Work Item:** WI-008
- **Depends on:** TASK-021
- **Acceptance criteria:** AC-FR020-01
- **Action:** Create `crates/ecta-progress`, the shared helper for long processes: a bar on a terminal and plain lines otherwise, `--bars` and `--no-bars`, done and total, elapsed time, time left and current item; atomic writes; a state file with input hashes, tool versions and settings; and a status command; on a failure or interruption it names the failed step and how to resume, and exits non-zero. Create the separate workspace `crates/spikes/` with one program that extracts text per page through `pdfium-render` and reads scanned pages with `tesseract.exe` as a child process with a timeout. First run it on an invented PDF that it generates: Spanish and English text, a torque table, two columns, and a noisy, slightly tilted scan. Accuracy is measured only there, because the real pages have no reference text. Then run it on up to 20 evenly spaced pages of each manual in `input/`. One page is one unit of work, saved in the Git-ignored `data/`. The same command resumes; changed inputs, versions or settings stop it, and only `--restart` begins again, in a new folder. Result files, which the rerun test compares, hold counts and confidence only; timings are kept in the state file, and may appear in the `docs/spikes/` reports but never in a result file. No program prints manual text or file names, and no agent opens a manual or its extracted text. Write `docs/spikes/pdf-text.md` and `docs/spikes/ocr.md`, answering the questions in the plan's spike table, with manuals listed as M01 to M11 by SHA-256. State what Tesseract adds to the installer: the installation here is 104 MB, 33 MB of it language data. Say which files are needed; WI-019 decides what ships. Run outside calls through `ecta-resilience`.
- **Verification:** `cargo test -p ecta-progress --locked`; `cargo test --locked --manifest-path crates/spikes/Cargo.toml -p spike-pdf-ocr`; a test stops the spike partway on the invented PDF, runs it again and gets the same results as an uninterrupted run; a fresh run from another working folder, with a different line-ending setting, gives byte-identical result files; a changed setting is refused; `cargo run --release --locked --manifest-path crates/spikes/Cargo.toml -p spike-pdf-ocr` completes on the sample; `cargo audit --file crates/spikes/Cargo.lock`; `git status` shows no PDF, image or result file; `bash scripts/check.sh --ci`.
- **Done when:** its pull request is merged after the review rounds the constitution requires, the last one with no blockers.
- **Tier:** medium; bounded experiment with stated questions
- **Trivial:** no; creates the shared helper and several files, and its result guides WI-010

### TASK-026 — Spike local embeddings

- [x] **Done**
- **Note:** the check of the run with the network switched off was not run; `docs/spikes/local-embeddings.md` gives the command.
- **Work Item:** WI-008
- **Depends on:** TASK-025
- **Acceptance criteria:** AC-FR020-01
- **Action:** Write a download command that fetches `multilingual-e5-small` at revision `614241f622f53c4eeff9890bdc4f31cfecc418b3` (about 490 MB) into the Git-ignored `vendor/`, using `ecta-progress`. It continues a partial file, checks each file's SHA-256, renames it only when complete, skips finished files, has a status command, and stops if the pinned revision or checksums differ from its saved state unless `--restart` is given. The model is public, so it does not read or send `HF_TOKEN`. Then embed invented Spanish and English passages offline and write `docs/spikes/local-embeddings.md`, answering the questions in the plan's spike table. The program writes its vectors to a result file in the Git-ignored `data/`; timings may appear in the report but never in that file. Keep the measured run under one minute; if it cannot be, it follows the long-process rules too. Try `candle` only if ONNX Runtime is hard to ship; the owner approved this on 2026-12-29 (it needs `model.safetensors`, about 471 MB more). This does not compare models: WI-012 does. Run the download's network calls through `ecta-resilience`; its limit is on time without progress, not on the whole download.
- **Verification:** `cargo test -p ecta-progress --locked`; `cargo test --locked --manifest-path crates/spikes/Cargo.toml -p spike-embeddings`; a test against a local server stops the download partway, runs it again and gets the same files as an uninterrupted download; a wrong checksum and a changed revision are refused; the real download run again fetches nothing; `cargo run --release --locked --manifest-path crates/spikes/Cargo.toml -p spike-embeddings` gives the same vectors twice with the network off; a fresh rerun from another working folder, with a different line-ending setting, gives a byte-identical result file; `cargo audit --file crates/spikes/Cargo.lock`; `bash scripts/check.sh --ci`.
- **Done when:** its pull request is merged after the review rounds the constitution requires, the last one with no blockers.
- **Tier:** medium; bounded experiment with stated questions
- **Trivial:** no; adds a long download and tries a native runtime

### TASK-027 — Spike LLM streaming

- [ ] **Done**
- **Work Item:** WI-008
- **Depends on:** TASK-024, TASK-025, TASK-026
- **Acceptance criteria:** AC-FR020-01
- **Action:** Stream answers from DeepSeek (`https://api.deepseek.com`, `deepseek-flash`) through `reqwest`, reading `LLM_API_KEY` through the environment source. The real run is a long process and uses `ecta-progress`: progress, `--bars` and `--no-bars`, a status command, and on a failure or interruption the failed step and how to resume, with a non-zero exit. One planned call, with its retries, is a unit of work, saved atomically in the Git-ignored `data/`. The same command resumes and repeats no finished call; changed inputs or settings stop it, and `--restart` follows the rule in the design record. A blank or invalid JSON answer is a recorded result, not a failure, and the run goes on; a rejected key (401) or no balance (402) stops the run at once without retries. Stay within 30 calls and 1 USD in total, retries included. A ledger in `data/` at the repository root, located independently of the working folder and outside the run folders, records each attempt atomically with its worst-case cost before it is sent, then its real cost; neither a restart, `--restart` nor new settings reset it, so an interrupted call counts and its repeat counts again. Set `max_tokens` on every call and refuse to pass either limit. Send only invented questions and passages, and no `user_id`. Compare thinking on and off for speed. Test whether JSON output works while streaming, and validate the JSON ourselves, because DeepSeek offers no schema option here and may return blank content. Parse the event stream with a small parser of our own, tested on invented streams that contain keep-alive comments, are split in the middle of characters, start with a byte order mark, or stop early. Tell apart a rejected key (401), no balance (402), too many requests (429), a server error and no internet, using a local server where possible. Write `docs/spikes/llm-streaming.md`, answering the questions in the plan's spike table. Close WI-008 in the same pull request. Run outside calls through `ecta-resilience`.
- **Verification:** `cargo test --locked --manifest-path crates/spikes/Cargo.toml -p spike-llm` needs no key or network, and against a local server it stops the run partway, runs it again and gets byte-identical result files to an uninterrupted run without repeating a finished call, gets the same files from a fresh run in another working folder with a different line-ending setting, refuses a changed setting, and keeps the call count through `--restart`; these tests use a temporary data folder, so calls to the local server never count against the 30-call or 1 USD limit; one real run within the approved limit, as a debug build because `ecta-dev-env` refuses a release build: `cargo run --locked --manifest-path crates/spikes/Cargo.toml -p spike-llm`; `cargo audit --file crates/spikes/Cargo.lock`; `gitleaks detect --no-banner`; `bash scripts/check.sh --ci`.
- **Done when:** its pull request is merged after the review rounds the constitution requires, the last one with no blockers.
- **Tier:** medium; bounded experiment with stated questions
- **Trivial:** no; uses a key and paid calls, and closes the Work Item
