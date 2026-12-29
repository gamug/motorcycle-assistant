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

- [ ] **Done**
- **Work Item:** WI-008
- **Depends on:** TASK-020
- **Acceptance criteria:** AC-FR020-01
- **Action:** After `adr-013` is `Accepted`, create the root `Cargo.toml` and `Cargo.lock` with `ecta-core`. Pin shared versions in `[workspace.dependencies]`, including `indicatif` (`adr-010`). Add the typed `Settings` with validation, loaded from a map of values or from `settings.json`. Test that an invalid value names its field, that a non-loopback `http` URL is refused, and that no error prints a value marked secret. Remove the "no Cargo.toml yet" branches from `scripts/check.sh`, `scripts/init.sh` and `.github/workflows/validators.yml`, and update `docs/DEVELOPMENT.md`.
- **Verification:** `cargo fetch --locked`; `cargo test --workspace --locked`; `cargo audit`; `bash scripts/check.sh --ci` shows no skipped Rust gate.
- **Done when:** its pull request is merged after the review rounds the constitution requires, the last one with no blockers.
- **Tier:** medium; implements a stated design with common libraries
- **Trivial:** no; creates several files

### TASK-022 — Create the Tauri and Svelte skeleton

- [ ] **Done**
- **Work Item:** WI-008
- **Depends on:** TASK-021
- **Acceptance criteria:** AC-FR020-01
- **Action:** Create `app/` (Svelte, TypeScript, Vite, Vitest, ESLint, Prettier, `svelte-check`) and `app/src-tauri/` (`ecta-app`) with the npm scripts that `config.yaml` names. The window opens an empty page: no layout, text or style, because this Work Item writes no interface code. Expose no Tauri command, grant no permission the empty window does not need, and set a content security policy that allows only the app's own files. Set `devUrl` so the Rust gates compile without a built frontend. Use a plain placeholder icon, because the Windows build needs one; WI-019 asks for the final icon. Add one frontend test that mounts the page. Remove the "no app/package.json yet" branches. Measure a cold and a warm CI run and report both; add the Cargo cache only if the owner approved it.
- **Verification:** `npm --prefix app ci`; `npm --prefix app test`; `npm --prefix app run tauri -- build --no-bundle` succeeds and the program opens an empty window; `bash scripts/check.sh --ci` prints no `SKIPPED` line.
- **Done when:** its pull request is merged after the review rounds the constitution requires, the last one with no blockers.
- **Tier:** medium; standard skeleton with a stated layout
- **Trivial:** no; creates several files and changes CI

### TASK-023 — Add the storage traits with in-memory and SQLite implementations

- [ ] **Done**
- **Work Item:** WI-008
- **Depends on:** TASK-021
- **Acceptance criteria:** AC-FR020-01
- **Action:** After the owner approves the first schema, add `PassageStore` and `VectorSearch` to `ecta-core`, the in-memory implementation and one contract suite to `ecta-testkit`, and `ecta-storage-sqlite` with its first migration through `sqlx`. Run the same suite on both. It covers: replacing a manual twice adds nothing; a failed write leaves the earlier data; removal deletes passages and vectors; search returns only the chosen motorcycle and general material, in a stable order; a settings mismatch is refused. Queries have a timeout. Tests use temporary databases and invented text.
- **Verification:** `cargo test -p ecta-testkit -p ecta-storage-sqlite --locked`; `cargo tree -p ecta-core -e normal` lists no database library; `bash scripts/check.sh --ci`.
- **Done when:** its pull request is merged after the review rounds the constitution requires, the last one with no blockers.
- **Tier:** medium; the contracts and schema are fixed in the design record
- **Trivial:** no; adds two crates and a schema

### TASK-024 — Add the key store and separate development from installed builds

- [ ] **Done**
- **Work Item:** WI-008
- **Depends on:** TASK-022, TASK-023
- **Acceptance criteria:** AC-FR023-01
- **Action:** After `adr-012` is `Accepted`, add `KeyStore` to `ecta-core`, the in-memory fake and contract suite to `ecta-testkit`, `ecta-keys-windows`, and `ecta-dev-env` with the read-only environment source. Connect them in `ecta-app` through the `dev-env` feature, with both `compile_error!` checks and the `cargo tree` guard test from the design record. Run the key-store suite on the fake and on Windows Credential Manager, with an invented key under a unique `Ecta-test/` name that is removed even when a test fails. Test that the environment source returns a set key, reports a missing one and refuses to write, and that no key appears in `Debug` or error text. Document development and installed runs in `docs/DEVELOPMENT.md`. The entry screen is WI-018.
- **Verification:** `cargo test --workspace --locked`; after the tests, `cmdkey /list` shows no `Ecta-test` entry; `cargo build -p ecta-app --release --features dev-env` fails with the stated message; `bash scripts/check.sh --ci`.
- **Done when:** its pull request is merged after the review rounds the constitution requires, the last one with no blockers.
- **Tier:** medium; the security boundary is decided in `adr-012` and the design record
- **Trivial:** no; adds two crates and a security boundary

### TASK-025 — Spike PDF text and OCR

- [ ] **Done**
- **Work Item:** WI-008
- **Depends on:** TASK-021
- **Acceptance criteria:** AC-FR020-01
- **Action:** Create the separate workspace `crates/spikes/` with one program that extracts text per page through `pdfium-render` and reads scanned pages with `tesseract.exe` as a child process with a timeout. It generates its own invented PDF: Spanish and English text, a torque table, two columns, and a scanned page with noise and a slight tilt. If the owner provided sample manuals, run it on them too and commit only counts and rates. Write `docs/spikes/pdf-text.md` and `docs/spikes/ocr.md`, answering the questions in the plan's spike table.
- **Verification:** `cargo run --locked --manifest-path crates/spikes/Cargo.toml -p spike-pdf-ocr`; `cargo audit --file crates/spikes/Cargo.lock`; `git status` shows no PDF or image; `bash scripts/check.sh --ci`.
- **Done when:** its pull request is merged after the review rounds the constitution requires, the last one with no blockers.
- **Tier:** medium; bounded experiment with stated questions
- **Trivial:** no; creates several files and its result guides WI-010

### TASK-026 — Spike local embeddings

- [ ] **Done**
- **Work Item:** WI-008
- **Depends on:** TASK-025
- **Acceptance criteria:** AC-FR020-01
- **Action:** After the owner approves the download, fetch `multilingual-e5-small` at a pinned revision into the Git-ignored `vendor/`, with checksums, a resumable transfer, a rename only when a file is complete, and a status option. Embed invented Spanish and English passages offline and write `docs/spikes/local-embeddings.md`, answering the questions in the plan's spike table. Keep the measured run under one minute. This does not compare models: WI-012 does.
- **Verification:** `cargo run --release --locked --manifest-path crates/spikes/Cargo.toml -p spike-embeddings` gives the same vectors twice with the network off; the download run twice fetches nothing the second time; `cargo audit --file crates/spikes/Cargo.lock`; `bash scripts/check.sh --ci`.
- **Done when:** its pull request is merged after the review rounds the constitution requires, the last one with no blockers.
- **Tier:** medium; bounded experiment with stated questions
- **Trivial:** no; downloads a model and tries a native runtime

### TASK-027 — Spike LLM streaming

- [ ] **Done**
- **Work Item:** WI-008
- **Depends on:** TASK-024, TASK-026
- **Acceptance criteria:** AC-FR020-01
- **Action:** After the owner names the provider, model and spending limit, stream answers through `reqwest` from its OpenAI-compatible endpoint, reading the key through the environment source. Send only invented questions and passages. Parse the event stream with a small parser of our own, tested on invented streams that are split in the middle of characters, start with a byte order mark, or stop early. Use timeouts and bounded retries, and print the number of calls and the cost. Write `docs/spikes/llm-streaming.md`, answering the questions in the plan's spike table. Close WI-008 in the same pull request.
- **Verification:** `cargo test --locked --manifest-path crates/spikes/Cargo.toml -p spike-llm` needs no key or network; one real run within the approved limit; `cargo audit --file crates/spikes/Cargo.lock`; `gitleaks detect --no-banner`; `bash scripts/check.sh --ci`.
- **Done when:** its pull request is merged after the review rounds the constitution requires, the last one with no blockers.
- **Tier:** medium; bounded experiment with stated questions
- **Trivial:** no; uses a key and paid calls, and closes the Work Item
