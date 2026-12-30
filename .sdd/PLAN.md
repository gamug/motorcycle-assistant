# Implementation Plan

## FR-001 — Discover and initialize the project

FR-001 is the initialization requirement, fulfilled by completing WI-001 through WI-006 in order. Product requirements, numbered from FR-002, are defined in `docs/PRODUCT.md` and `SPEC.md`.

### Acceptance criteria

The acceptance criteria `AC-FR001-01` through `AC-FR001-06` are defined in [`SPEC.md`](./SPEC.md#acceptance-criteria). Each Work Item below names the criterion it satisfies.

## Work items

### WI-001 — Run the discovery skill and create PRODUCT.md

**Parent:** FR-001  
**Depends on:** none  
**Acceptance criteria:** AC-FR001-01  
**Status:** done

Run [`SKILL.md`](../skills/sdd-init/SKILL.md) through all six phases. Collect the user's problem definition, actors, workflows, requirements, user stories, stack evaluation, ADRs, environment and governance decisions, risks, and roadmap in `docs/PRODUCT.md`, built from the skill's `templates/product-template.md`, and seed the root `adr.md` from its ADRs. Discovery runs first: no other FR-001 work starts before it, and `validate_config.py` refuses to run until `docs/PRODUCT.md` is approved; it does not check `adr.md`, so the acceptance of the seeded ADRs is a manual exit criterion below.

The skill must ask focused questions interactively. It must not guess missing inputs. When an answer is required, the question must state what decision is needed, why it affects the project, and what concrete options or examples the user should consider.

**Exit criteria:** Every `UNRESOLVED:` decision has been resolved with the user, `docs/PRODUCT.md` records the user's approval and the hash of the approved content in its `## Approval` section, `validate_discovery.py docs/PRODUCT.md` passes without `--draft`, and every seeded ADR in `adr.md` is `Accepted` with `Approved by` and `Approved on` filled from the approver and first approval date recorded in `docs/PRODUCT.md`.

### WI-002 — Create config.yaml

**Parent:** FR-001  
**Depends on:** WI-001 (approved `docs/PRODUCT.md` and accepted seeded ADRs)  
**Acceptance criteria:** AC-FR001-02  
**Status:** done

Build root `config.yaml` from scratch with `validate_config.py scaffold`, which lists every key required by the generic `$SKILL_DIR/memory/constitution.md` template and the PRODUCT.md section each one usually comes from.

1. Fill values that `docs/PRODUCT.md` states explicitly, with source `PRODUCT.md § <section>`. The cited section must have no subsections and contain each value (every item, for lists and maps) as a whole token.
2. Define the project's domain sections (`domain_sections`) from the use cases, requirements, ADRs, and risks, and confirm them with the user. The template carries no domain rules of its own. Their source is always `user, YYYY-MM-DD`.
3. Ask the user for every other value. A value PRODUCT.md only implies is proposed and confirmed, never written silently. Record answers with source `user, YYYY-MM-DD`.

Every value and its source is recorded in the `Configuration Decisions` table of `docs/PRODUCT.md`. `validate_config.py check` must pass.

**Exit criteria:** `check` passes: every key is defined and has a recorded source matching its value.

### WI-003 — Render constitution.md and synchronize SDD objects

**Parent:** FR-001  
**Depends on:** WI-002  
**Acceptance criteria:** AC-FR001-03  
**Status:** done

Render `.sdd/constitution.md` from root `config.yaml` and the immutable `$SKILL_DIR/memory/constitution.md` template with `validate_config.py render`. Rendering re-runs `check` and fails on any missing value or leftover placeholder; no questions are asked in this WI. The rendered file is never edited by hand: any later `config.yaml` change updates its `Configuration Decisions` row and re-runs `render`.

Then create or update all SDD objects under `.sdd/`—`SPEC.md`, `PLAN.md`, `TASKS.md`, and `CHANGELOG.md`—to match the approved `docs/PRODUCT.md` definition while preserving the `FR > WI > Task` hierarchy and traceability. `FR-001` stays the initialization requirement; product requirements are numbered from `FR-002`. Task and Work Item progress starts being tracked in `.sdd/TASKS.md` here, with WI-001 to WI-003 recorded in `.sdd/CHANGELOG.md` and WI-004 to WI-006 open.

**Exit criteria:** `validate_config.py render --verify` passes, and all SDD objects agree with `docs/PRODUCT.md`.

### WI-004 — Create folders and non-programmatic dependencies

**Parent:** FR-001  
**Depends on:** WI-003  
**Acceptance criteria:** AC-FR001-04  
**Status:** done

Create the directories, configuration locations, documentation locations, environment templates, container metadata, and other non-programmatic dependencies selected in `docs/PRODUCT.md`. Do not implement application source code in this WI.

**Exit criteria:** Required non-programmatic project structure exists and matches the approved constitution and PRODUCT definition.

### WI-005 — Set up the system environment

**Parent:** FR-001  
**Depends on:** WI-004  
**Acceptance criteria:** AC-FR001-05  
**Status:** done

Set up the development environment using the approach selected in `docs/PRODUCT.md`: devcontainer, Docker, host tooling, or an explicitly approved no-container setup. Configure runtimes, package managers, services, environment variables, quality tools, and CI prerequisites as applicable.

**Exit criteria:** The selected environment can be created and the documented baseline checks can run without committed secrets. The Cargo and npm manifests arrive in WI-008, so until then the checks that need one are skipped with a message that says so.

### WI-006 — Automate environment reproduction

**Parent:** FR-001  
**Depends on:** WI-005  
**Acceptance criteria:** AC-FR001-06  
**Status:** done

Create the automation needed to reproduce the environment setup from a clean checkout. Prefer `scripts/init.sh` when compatible with the approved environment; otherwise use the project-appropriate equivalent and document why. Configure the fork's pre-commit hook and `.github/workflows/validators.yml` with the project's own quality gates. Copy `validate_sdd.py` from the skill to `scripts/` unchanged and run `python scripts/validate_sdd.py tracking` and `python scripts/validate_sdd.py design` in CI, on pull requests and on pushes to the integration branch. The discovery and configuration validators serve initialization only and are not part of them.

**Exit criteria:** Re-running the initialization automation produces the documented environment or reports actionable errors, the procedure is documented for contributors, the pre-commit hook and CI run the project's quality gates, and CI runs `validate_sdd.py tracking` and `validate_sdd.py design`. A Rust or frontend gate or dependency install is skipped, with a message, only while its manifest does not exist. `indicatif` is added to `Cargo.toml` in WI-008.

The pre-commit and pre-push hooks both run `scripts/check.sh`, which includes the `gitleaks` scan. CI runs the configured dependency install (`cargo fetch --locked`, `npm ci`) before any gate, so an out-of-date lockfile fails the run. The `cocogitto` check ignores merge commits and the commits before the convention (up to `cea90da`), and requires the `[FR][WI][TASK]` suffix only from FR-002 on, because FR-001 tasks are exempt.

## Product Work Items

Each design record (architecture, contracts, risks, verification) and its tasks are added by a planning pull request before the Work Item starts, as the constitution's Agent tiers section describes.

### WI-007 — Design the interface with the user

**Parent:** FR-003  
**Also covers:** FR-005, FR-006, FR-007, FR-008, FR-009, FR-010, FR-011, FR-012, FR-022, FR-023, FR-024, FR-025, FR-026  
**Depends on:** WI-006  
**Acceptance criteria:** AC-FR003-01, AC-FR003-02, AC-FR005-01, AC-FR005-02, AC-FR005-03, AC-FR006-01, AC-FR007-01, AC-FR007-02, AC-FR008-01, AC-FR009-01, AC-FR010-01, AC-FR011-01, AC-FR012-01, AC-FR012-02, AC-FR022-01, AC-FR023-01, AC-FR023-02, AC-FR023-03, AC-FR023-04, AC-FR024-01, AC-FR024-02, AC-FR025-01, AC-FR026-01, AC-FR026-02  
**Interface work:** design  
**Status:** done

Design the screens with the user in `docs/design/`: collect the UX stories, hold the design session, build the pages, and get the user's approval. This Work Item writes no interface code.

**Exit criteria:** Every requirement it covers has a screen view, and the user has approved every page in `docs/design/decisions.md`.

The design is in Spanish and includes a settings screen where the provider keys are entered.

**Design record**

Scope
- Output is limited to `docs/design/`, the `.sdd/SPEC.md` changes that an answer requires, and status updates. No interface code, library, font file or outside service is added.
- TASK-017 sets up the folder and the stories, TASK-018 holds the session, TASK-019 owns the pages, TASK-020 gets the approvals and closes the Work Item. TASK-018 uses text sketches only; a question that a sketch cannot settle is recorded as open and asked again in TASK-019 with the page.
- The screen list is the user's decision in TASK-018. Whatever the list, the pages cover the ten interface requirements from discovery and the settings requirement, FR-023, and `FR-024` to `FR-026` from the design session.
- The safety notice, Catena-X attribution, cost display and follow-up question have no requirement ID. The session decides what the user sees of each; an answer that changes required behavior also updates `.sdd/SPEC.md`.
- FR-023 was added after discovery, so no story in `docs/PRODUCT.md` names it. Its story is `US-005`, which TASK-017 writes in `docs/design/ux-stories.md`, as step 1 of the design guide provides for a story found later.

Contracts
- Pages are static HTML that open from disk without a build step or a network connection. Styles come only from `design.css`; there are no remote fonts, scripts or images.
- Pages are drawn in Spanish, with `lang="es"`; `design-choices.html` lists every fixed text in Spanish and English for approval. `ux-stories.md` and `decisions.md` are in English, like the other project documents, and quote Spanish interface text exactly.
- Every page can be viewed in dark and light mode with a switch made in CSS; `design-choices.html` shows the three text sizes and both spacings.
- Every screen view has the sections `empty`, `loading`, `error` and `filled`. A state the screen cannot have is named with the reason. Variants such as candidate choice, not found, no internet and index mismatch are drawn inside the state they belong to.
- `sdd-covers` lists only IDs the page really shows. The template's sample IDs are replaced.
- Examples use invented brands, models, manuals and values. No real manual text, key or link appears.
- `decisions.md` has one dated row per answer and one approval row per page, `pending` until the user approves that page.
- WI-018 and WI-019 implement the approved pages; what a page shows is not changed to suit the code without the user's approval.

Risks
- An agent fills a gap with a plausible default. Mitigation: every visible element traces to a recorded answer or a requirement; review treats one that does not as a blocker.
- A page shows something that needs a library, a schema change or a new outside call. Mitigation: the question says so before the user answers, and the change follows Architecture decisions in its own Work Item.
- The session is long and may be interrupted. Mitigation: each answer is written before the next question, so the session resumes at the first unanswered one.
- A page changes after approval. Mitigation: its row goes back to `pending` in the same pull request, including pages changed through `design.css`.
- Placeholders or template sample data remain. Mitigation: the search under Verification.

Verification
- `python scripts/validate_sdd.py design` and `python scripts/validate_sdd.py tracking` pass in every pull request. The design check requires full coverage only once this Work Item is `done`, so TASK-020 runs it with that status.
- Review confirms what the script does not check: every `US-nnn` exists in `docs/PRODUCT.md` or `ux-stories.md`; every page has a row; every approval matches an answer by the user; no approved page changed afterwards; and, from TASK-019 on, no `[...]` placeholder remains in `docs/design/`.
- The reviewer checks that every page is reachable from `index.html`, that every link and state anchor resolves, and that no page has a remote reference.
- Mutation checks do not apply, because the Work Item has no code or tests.

Rollout and rollback
- Nothing ships to users. A pull request is rolled back by reverting it; reverting an approved page also returns its row to `pending`.

### WI-008 — Workspace, configuration, storage interfaces and library spikes

**Parent:** FR-020  
**Also covers:** FR-023  
**Depends on:** WI-006, WI-007  
**Acceptance criteria:** AC-FR020-01, AC-FR023-01, AC-FR023-06  
**Interface work:** code  
**Status:** done

Create the Cargo workspace and Svelte app skeleton, typed configuration, storage and vector-search traits with the SQLite adapter, and spikes on PDF text, OCR, local embeddings and LLM streaming.

**Exit criteria:** The storage contract tests pass on both storage implementations, the key-store contract tests pass on the in-memory fake and on the real Windows Credential Manager adapter, each spike has a written result, and the hook and CI run every Rust and frontend gate with none skipped.

AC-FR020-01 needs two storage implementations: add an in-memory one beside the SQLite adapter and run the same contract tests on both.

Also delivers: a key-store trait for the provider keys, with three implementations: a Windows Credential Manager adapter (`adr-012`), which is the only store for saved keys in the installed app and ingestion tool; a read-only source that takes the keys from environment variables (`.env`), for development runs and the spikes only; and an in-memory fake for tests. Every other crate reads and writes keys only through this trait. This Work Item's planning pull request defines how a development run is told apart from an installed one. The library behind the adapter needs its own ADR, `Proposed` in this Work Item's planning pull request and `Accepted` by the owner before the adapter is written. WI-008 delivers the storage part of `AC-FR023-01`; WI-018 delivers the entry screen. The adapter's tests run in CI on Windows with an invented key under a test-only name, and remove it afterwards. The environment source is read-only, so it has its own tests: it returns a key that is set, reports a missing one, and refuses to write.

**Design record**

Audit
- No `Cargo.toml`, `app/package.json` or source code exists; `crates/` and `app/` hold only `.gitkeep`. PDFium and Tesseract are already fetched and checked by `scripts/init.sh`.

Structure
- `crates/ecta-core`: domain types, `Settings`, and the traits `PassageStore`, `VectorSearch` and `KeyStore`. It depends on no database, UI or HTTP library.
- `crates/ecta-testkit`: in-memory implementations and the contract test suites. Used only as a dev-dependency.
- `crates/ecta-storage-sqlite`: the SQLite adapter and its migrations (`adr-005`).
- `crates/ecta-keys-windows`: the Windows Credential Manager adapter (`adr-012`).
- `crates/ecta-dev-env`: reads `.env` and the process environment, for development runs only.
- `crates/ecta-progress`: the shared helper for long processes, with `indicatif` (`adr-010`).
- `crates/ecta-resilience`: runs an outside operation with a time limit, bounded retries with growing waits, and a circuit breaker. It uses `tokio`; `ecta-core` does not depend on it.
- `app/`: Svelte frontend; `app/src-tauri/`: the Tauri crate `ecta-app`, built with `tauri-build` (`adr-016`).
- The skeleton's content security policy has no `connect-src ipc: http://ipc.localhost`, so IPC falls back to `postMessage`; the first task that adds a Tauri command adds it. Nothing stops the window from navigating away; the first task that shows content adds a navigation guard.
- `crates/spikes/`: a separate Cargo workspace with its own `Cargo.lock`, excluded from the main one. CI does not build it, and nothing in it ships. WI-010 creates the ingestion tool.

Development run and installed run
- A development run is a build of the app or the ingestion tool with the Cargo feature `dev-env`, which is off by default. Every other build is treated as installed. No command-line flag, environment variable, file or setting changes this at run time.
- In the program, only `ecta-dev-env` can read `.env` or a key from the environment. It is an optional dependency behind `dev-env`, so an installed build does not contain that code. Outside the program, the release build script (`adr-014`) and the repository scripts also read `.env`.
- `ecta-dev-env` has a `compile_error!` when debug assertions are off, so a release build with it fails. `ecta-app` has a `compile_error!` when `dev-env` is on without Tauri's `dev` cfg, so `tauri build --debug` with it also fails.
- So that a plain `cargo build --release` at the root does not hit the first of these, the root `Cargo.toml` lists `default-members` without `ecta-dev-env`. A plain `cargo clippy` then skips that crate, so `scripts/check.sh` also runs `cargo clippy --workspace --all-targets -- -D warnings`, added by TASK-021. `cargo test --workspace` still includes it.
- An installed build ignores environment variables for settings too. Otherwise a stray `LLM_URL` could send the stored key to another server. It reads `settings.json` in the app's local data folder, which never holds a key.
- `npm --prefix app run dev` turns `dev-env` on; the build script never does. A guard test runs `cargo tree` and fails if `ecta-app` depends on `ecta-dev-env` with default features. WI-010 adds the ingestion tool to that test; WI-019 repeats the check on the installer build.

Built-in default key (`adr-014`)
- `ecta-core` chooses the key: the saved one, otherwise the default given to it. It reports which one it used. A read error is returned, never replaced by the default, and a rejected saved key does not fall back.
- The default is used only when the scheme, host and port of the LLM address are exactly those of `https://api.deepseek.com`, never by comparing the start of the text.
- WI-008 tests this with an invented default and embeds no real key. WI-019 adds the build script and the `built-in-key` feature.
- The check that the key in `.env` is in no tracked or staged file is its own script, `scripts/check_env_key.sh`, called by `scripts/check.sh` and tested directly in a temporary repository.

Contracts
- `Settings` is typed and validated when loaded. An error about a known setting names it; no error repeats input text, because an unknown name or a wrong value may be a key. `LLM_URL` must be `https`; `http` is accepted only for a loopback address, in every build, because that text never leaves the computer. An address with a user name, a password or a backslash is refused.
- `PassageStore`: `replace_manual(settings, ...)` writes a manual, its motorcycles, passages and vectors in one transaction, so repeating it adds nothing. The first write records `index_settings`; a later write with a different embedding model, dimension count or quantization returns `SettingsMismatch` and changes nothing; `remove_manual`; `passage` by ID.
- `VectorSearch`: `search(settings, vector, scope, limit)` returns passage IDs with cosine scores, highest first, ties by passage ID. The scope is one catalog entry plus general course material, or general material only. A different embedding model, dimension count or quantization returns `SettingsMismatch` and no results.
- WI-008 stores full-precision vectors and searches them exactly in Rust. WI-013 chooses the index and quantization.
- `KeyStore`: `get` returns the key or none; `set`; `remove` says whether one existed. Errors are `ReadOnly`, `Invalid` and `Backend`. The key type hides its value in `Debug` and clears its memory on drop. `KeyName` starts with the LLM key; WI-012 adds the AWS ones if Titan is evaluated.
- Windows Credential Manager can bring back a removed key when another write runs at the same moment. `ecta-keys-windows` therefore runs one operation at a time in the whole program, and holds that turn until Windows answers, even after a timeout. This does not cover two programs at once, so only the app saves or removes keys, the ingestion tool only reads them, and WI-018 lets one copy of the app run at a time.
- Every adapter that calls a database, a network service or another program runs the call through `ecta-resilience` and limits how many run at once. For SQLite: 10 s in total, 4 connections, at most 3 attempts with waits of 100 and 200 ms, and only for a busy or locked database. After 5 operations in a row fail because the database is unavailable, calls fail at once with `Unavailable` for 30 s, then one trial is allowed. Opening and migrating has its own limit of 60 s. Waits for a lock run longer than their nominal time, and the commit is outside the 10 s limit, so a write can exceed it by the wait on a locked database; the same holds for opening and its 60 s.
- Logging (`adr-016`): libraries emit `tracing` events, and only programs and tests write them. `ecta-resilience` and the adapters log each retry, each failure and the breaker, with the operation, a stable code and no text of an error. The app writes its log file in TASK-024; ingestion does in WI-010.
- `ecta-progress`: the same command continues a stopped run. `--restart` begins a new folder, unless the newest run is unfinished and has the same inputs, versions and settings; then it continues that run and says so.

First schema: `adr-015`, which the owner accepts before TASK-023 starts.

Spikes
- Each has a report in `docs/spikes/`: question, command, versions and hashes, machine, counts and timings, result, and what the next Work Item should do. A report never contains manual text, manual file names, links or keys.
- Spike code is not reused without its own task. Adopting a library that `adr-013` lists only for trial needs a new ADR.

| Spike | Must answer | Input | Report | Needed from the owner first |
| :--- | :--- | :--- | :--- | :--- |
| PDF text | Does `pdfium-render`, whose newest bindings target build 8179, work with our PDFium 8244? Are accents, tables and two columns in usable order? How do we detect a page without text? Pages per second? | Invented PDF and a sample of the 11 manuals in `input/` | `docs/spikes/pdf-text.md` | Received |
| OCR | Character and number accuracy in Spanish and English? Is Tesseract's confidence good enough to flag bad pages? Best resolution? Seconds per page? What must the installer carry? | Invented PDF and a sample of the 11 manuals in `input/` | `docs/spikes/ocr.md` | Received |
| Local embeddings | Does it run offline after the download? Same vectors on every run? Passages per second and memory? What do the runtime and model add to the installer? If ONNX Runtime is hard to ship, does `candle` work? | Invented passages | `docs/spikes/local-embeddings.md` | Received; the owner approved on 2026-12-29 a `candle` trial, only if ONNX Runtime is hard to ship; it needs `model.safetensors`, about 471 MB more |
| LLM streaming | Time to first text and to the full answer? Does JSON output that we validate work while streaming (`adr-001`)? Can a request be cancelled? Can we tell a rejected key from no internet (`AC-FR023-02`, `-03`)? Are tokens and cost reported? | Invented question and passages | `docs/spikes/llm-streaming.md` | Received |

Risks
- Tauri makes CI slower than 5 minutes. Mitigation: TASK-022 measures a cold and a warm run and reports them; it also adds a Cargo cache with `actions/cache`, pinned by commit (approved by the owner).
- Credential Manager does not work in the CI session. Mitigation: TASK-024 shows it early; the test is never skipped, and the owner decides if it cannot run.
- A library falls short (`RSK-010`). Mitigation: the report names the fallback.

Rerun exceptions
- TASK-027's real run calls a provider whose answers are not deterministic, so a fresh run on the same inputs may give different answers, token counts and cost in its result files and report. Everything else there, and every run against the local test server, is byte-identical. Timings stay in the state file. Approved by gamug on 2026-12-29.
- `sqlx` records when each migration ran and how long it took, in `installed_on` and `execution_time` of its table `_sqlx_migrations`. These two columns, and so the bytes of the database file, may differ between runs. Every other value in every table is identical. Approved by gamug on 2026-12-29.

Verification
- `bash scripts/check.sh --ci` passes with no `SKIPPED` line.
- The storage contract suite passes on the in-memory and SQLite implementations; the key-store suite passes on the in-memory and Windows ones.

Rollout and rollback
- Nothing ships to users. A pull request is rolled back by reverting it. No database exists yet, so the first migration needs no down step.

### WI-009 — Motorcycle catalog and model resolution

**Parent:** FR-002  
**Also covers:** none  
**Depends on:** WI-008  
**Acceptance criteria:** AC-FR002-01, AC-FR002-02, AC-FR002-03  
**Interface work:** none  
**Status:** done

Build the versioned catalog from a draft generated from `brand.json`, review it, and resolve names and aliases to entries or candidates.

**Exit criteria:** Resolution is at least 95% correct on a labelled set of 100 questions.

**Design record**

Owner's answers (2026-12-30)
- Mechanics name a motorcycle "by their technical name"; when it is not clear, "we can ask for clarification".
- Typing mistakes are tolerated and always confirmed with a choice: "yeah, proceed with it".
- The list is published: "Yes, publish". Ecta answers at once for a "Full, unique name". A wrong short code: "Show choices".
- Review of the list: "Check yourself the problematic names verifying that in web".
- Test questions: first "You 30, agent 70", then replaced on 2026-12-30 by: "about my 30 questions, I don't have it yet and it won't arrive soon. Tailore the 100 questions yourself and proceed with this silver data meanwhile we can get the stuff from mechanics".
- A code in parentheses left out: "Confirm first". A wrong code with a brand and number: "Show brand choices".
- A name that is only a number or a common word may need its brand, and a number-only name is confirmed: "Yes".

Scope
- A `catalog` module in `ecta-core`, the catalog file, the script that made it, and the labelled questions. No screen, table, crate or library is added (`adr-017`).

Catalog file
- `catalog/catalog.json` has `schema` (1), `version` (starts at 1) and `entries` sorted by `id`. Each entry has `id`, `brand`, `model`, `aliases` and `sources`. It is UTF-8 with LF line endings.
- `id` is readable, such as `bajaj-pulsar-ns200`, and stays a plain string, as in `Scope` and `Manual`.
- `sources` holds the brand and model names of the old list, as `{"brand": ..., "model": ...}` objects. WI-010 links manuals to entries through them, so no manual file name is committed.
- Loading refuses an unknown field or schema, an empty text, a repeated `id` or source within an entry, and two entries whose names or aliases are equal after rule 1 and rule 3. Errors name the entry, or the line and column when the JSON cannot be read, and follow the `thiserror` pattern.
- Two motorcycles in one old name become two entries with the same source.
- The 16 general-course entries are not motorcycles. They stay out of the catalog and are counted in the report; WI-010 marks their manuals as `general`.

Contract
- `Catalog::from_json(text)`, `entry(id)`, `entries()` and `resolve(message)`. The module reads no files.
- `resolve` returns one of:
  - `Match(id)`: answer at once.
  - `Choose { candidates, reason }`: ordered IDs; the reason is `Ambiguous`, `Incomplete` or `Corrected`. One candidate is allowed.
  - `Unknown`: a motorcycle was named and is not covered.
  - `NotNamed`: no motorcycle was recognized.

Rules of `resolve`
1. Normalize: lowercase; replace á à â ä ã å, é è ê ë, í ì î ï, ó ò ô ö õ, ú ù û ü, ñ and ç with their plain letters from a fixed table; drop combining marks.
2. Mask with a break, in the message only: oil grades such as 10w40, a number directly after "sae", "dot", "api" or "iso", decimals, a number from 1970 to 2039 (a year) unless a catalog name has it, punctuation and new lines.
3. Split into runs of letters and runs of digits, called groups. Delete "cc". A number followed by a unit becomes a break. Units: km kms mm cm nm kg kgf lb lbs psi bar rpm ohm ohms ml hz mil volt volts voltios amp amperios litros grados, and "v" after 5, 6, 9, 12, 14 or 24.
4. A typed name is contained in a catalog name when its groups appear there in order; other groups may stand between them. One group may equal several consecutive groups on the other side (`vstrom`, `v strom`). Numbers are compared whole. So "pulsar 200" is also contained in "pulsar ns200", and Ecta asks. When candidates are looked for, words of 4 or more letters may stand anywhere in the name; codes and numbers keep their order. A full name still needs its own order.
5. Full names are the model and each alias, without brand words. Text in parentheses is part of the name.
6. A brand is recognized over one or two groups (`can am`), applies to the whole message, and filters the candidates. Each word of a brand with 5 or more letters can be corrected by rule 8 ("harlley"). A NOT_TYPOS word directly before a mention counts as a corrected brand when it is one mistake away from the brand of that mention's candidates ("onda xr150l"). NOT_COVERED lists brands that the catalog does not have: vespa piaggio peugeot guzzi agusta derbi gilera lambretta norton jawa ural gasgas sherco husaberg buell daelim hyosung lifan loncin zontes voge haojue jialing shineray. Each is an unknown mention and is never corrected. A test fails when one of them is a brand or a word in the catalog. NOT_COVERED_MODELS lists well-known model names that the catalog does not have, written by an agent that had not seen the labelled questions. Each one, with the numbers and codes that follow it, is an unknown mention and is never corrected. A test fails when one of them is a word or a name in the catalog.
7. STOP words never start a name, unless typed joined to the next group, directly or with a hyphen, as in "en125" and "e-storm": a y o u e de del en el la lo al es se le me un que con por sin no si su mi us on or be to of in is it para una los las ya va da ni tu te ha he. GENERIC words do not identify a family alone: access activ advance adventure africa baja best black brute caliber carburada cargo city classic click dash dawn deluxe digital downtown dream dynamic elite enduro evolution excel explorer falcon flex force glamour king komfort lead like mach magna monster motorcycle movie naked neon new next passion platino quad rocket runner scooter special sport star storm super switch tank thriller tiger titan titanium track twin twins volta wave wind. A family word is any other catalog letter group of 4 or more letters. A code is a catalog letter group of 1 to 3. A typed group that equals several consecutive groups of a catalog name counts as those groups, so "vstrom" has the family word "strom". Any other letter group, such as "cbz", is neither: it cannot start a mention, and joins one only through the extension in rule 9.
8. Correction applies to a typed letter group that is not a STOP word, a catalog word, joined catalog words or a brand. Its target is a catalog word or brand of 5 or more letters. Both are folded (ll to y, z to s, v to b), then may differ by at most one insertion, deletion, substitution or swap of neighbours. Correction runs before rule 9: the corrected word replaces the typed one and can start a mention, so "pulzar" alone offers every Pulsar. A mention with a corrected word or a corrected brand is corrected. When several corrections are possible, rules 9 and 10 run for each, up to 8 in alphabetical order, and their candidates are joined. Codes and numbers are never corrected. NOT_TYPOS lists ordinary words that are never corrected: baja bajan bajar bajas bajo block bota botan bruta bruto calibre carburado carga cargos carro crack electro especial fonda guide largo libera litro move moves onda ondas patina patinan platino platinos pulsa pulsan pulsas rocker ronda short slide socket sonda sondas spot store supera supero tener tenerle tenerse timer torneado trace traces traer trick truck volt voltea volts. A mention that is only one corrected word is dropped when the message has another mention without a correction, other than a brand alone.
9. Scan from left to right. Take the longest span of up to 9 groups contained in a name, then extend it over following numbers, letter groups of 1 or 2 letters that are not STOP words, and codes of 3. It is a mention when it has a family word; or equals a full name, is not one GENERIC word, and has letters and digits or at least 4 characters; or has a number and at least 2 letters; or a brand is named and it is a number of 50 or more that an entry of that brand has; or a brand is named and it has letters and a number; or it stands directly next to the named brand, with no group between them, and has letters contained in a name of that brand. A brand with no other mention is a mention of every entry of that brand. When a named brand is followed by a number from 50 to 2500 that none of its entries has, with at most 3 letter groups between them and no STOP word, break or other number, the brand and that number are an unknown mention instead of a mention of every entry. A mention without a number whose groups are all in an exact mention of the same message, as "la pulsar" in "la pulsar ns200 ... la pulsar", repeats it and is dropped, unless a VARIANT word follows it directly.
10. Find the candidates of a mention with the first step that gives any:
    a. the entries whose names contain the mention, filtered by the named brand;
    b. only if the mention has a family word: the entries of any brand whose names contain the mention, as corrected;
    c. only if the mention has a family word: the entries with all its family words and numbers, ignoring codes, filtered by the named brand, as corrected;
    d. only if the mention has letters and no family word: the entries of any brand whose names contain the mention, together with the named brand's entries with the same number when it is 50 or more, as corrected.
    e. tried directly after step a, only if the mention ends in a number under 50 and has another number: the candidates of steps a to d without that last number, as corrected.
    If no step gives any, the mention is unknown in each of these cases: it has a family word; or a brand is named and it has a number of 50 or more; or it has a code of 2 or more letters and a number of 10 or more. The brand is not part of the mention's letters.
11. A mention is exact when nothing was corrected, it equals a full name that has letters, and it has one candidate. A name that is only a number is therefore always confirmed. A mention is also not exact when the next group is a VARIANT word. VARIANT words, directly after a name with no STOP word, break or brand between, mean another version: adventure black cafe classic cross custom dakar deluxe edition elite enduro limited max motard naked plus racer racing rally scrambler special sport street supermoto tourer touring trail. Order candidates by exact full name, fewest groups, brand, then model.
12. `Match` needs exactly one candidate overall, every mention exact and no unknown mention. Any other candidates give `Choose`. No candidates give `Unknown` when a mention is unknown, otherwise `NotNamed`. The reason is `Corrected` if any mention is corrected, or has candidates that rule 10 marks as corrected; otherwise `Ambiguous` if the message has more than one mention; otherwise `Incomplete`.

Examples of rules 9 and 10
- "pulsar nz200": step c, every Pulsar with a 200.
- "honda cbz 250": "cbz" is skipped; step a, the Hondas with a 250. If there are none, it is unknown.
- "honda 333": unknown. "mi honda no prende hace 60 dias": every Honda, if none has a 60, because "no" stands between.
- "vespa 150": unknown. "vespa 150 o pulsar 200 ug": a choice, because one of the two is not covered.
- "honda xt 250": step d, the Hondas with a 250 and the Yamaha XT250.
- "yamaha pulsar 200 ug": step b, the Bajaj Pulsar 200 UG, to confirm.
- "honda 250": the same as "honda cbz 250"; no other brand is offered.
- "pulsar 205" and "bajaj pulsar 205": unknown.
- "mi honda no prende hace 3 dias", "que liquido dot 4 usa mi honda" and "aceite sae 90 para honda": every Honda.
- "que aceite sae 50 usa la honda xr150l": `Match`.

Evidence and limits
- Counts come from read-only scripts on the `brand.json` whose SHA-256 is in TASK-029: 811 entries, 794 with a model, 673 different brand and model pairs, 672 without general courses, and 11 fewer when spelling variants are merged. `docs/catalog.md` replaces them with the final counts.
- A prototype that was not kept gave no wrong `Match` on the 672 names, and offered the right entry in 93% to 97% of cases with one mistake in a long word. The rules changed after it, so it guided the design and proves nothing; TASK-031 measures the final rules.
- 362 of the 673 pairs have no word of 4 or more letters. For them only the brand can be corrected; a wrong code gives choices, `Unknown` or, without a brand, `NotNamed`.
- Two motorcycles written with only a brand between them, such as "pulsar ns200 honda 333", can be read as one name and give `Unknown`. With "y" or "o" between them they are read apart.
- A GENERIC word with a number that the catalog does not have, such as "tiger 900", gives `NotNamed` when no brand is named.
- A name in NOT_COVERED_MODELS is recognized only as one word. Written as two words, it can show the brand's motorcycles instead.
- A version word that is not in VARIANT, typed after a full name, is ignored, and the name still gives a `Match`.
- Only the word directly after a full name is checked for a version word: one after another word, a comma or a brand, or typed with a mistake, is ignored and the name still gives a `Match`.
- The limit of 1 second for 10,000 characters holds in a release build: the worst contrived message took 0.31 s, and 2.2 s in a debug build. The tests build `ecta-core` with opt-level 2, because an unoptimised build took 1.24 s on CI.
- "pulsar" is also a Spanish verb, so "al pulsar el boton" can add the Pulsars as choices. A misspelled brand of fewer than 5 letters is not noticed; a full and unique model name then still gives a `Match`.
- One letter with a number that is not a full name, such as "r15", gives `NotNamed` when no brand is named, because "m8" and "m10" are bolts. Real questions from mechanics will show whether they write this; if they do, the rule is reconsidered.

Accuracy
- A labelled question holds the message and the expected result. `Match`, `Unknown` and `NotNamed` are correct when equal. `Choose` is correct when every expected entry is offered.
- At least 95 of the 100 are correct, and none gives a `Match` to a wrong motorcycle, which means one that is not among the expected entries. A `Match` to an expected entry where a `Choose` was expected counts as an error, but not as a wrong motorcycle. The report gives the first score, before any change made because of the set, and the final one.
- The 100 questions are written by an agent and are provisional. A score of 95 closes the Work Item, but does not show how real mechanics type.
- After reading the questions about motorcycles that are not covered, and before `resolve` was written, the Manager changed rules 6 and 9. The first score is measured without those two changes. The final score is therefore not independent for that group.
- After the first two scores, the Manager read the failed questions and changed rules 4, 6, 8 and 9. The set is therefore no longer an independent measure: the first score, 85, is the only one that no question influenced. `docs/catalog.md` gives the score after every step. WI-011 measures again with real questions.

Risks
- The word lists are tuned to known sentences. Mitigation: the labelled questions are written before the matching code by another agent, which does not read these rules.
- A wrong web page settles a name wrongly. Mitigation: each decision records its evidence, and one that is not clear goes to the owner.
- A name that is not in the catalog and has no brand in the catalog or in NOT_COVERED, such as "primavera 150", or a short one such as "r15", gives `NotNamed`. In an open conversation the app could then answer for the previous motorcycle. WI-017 must settle this.

Rollout and rollback
- Nothing ships to users. A pull request is rolled back by reverting it. IDs become permanent when WI-010 ingests the first manual.

### WI-010 — Manual ingestion on a pilot subset

**Parent:** FR-013  
**Also covers:** FR-014, FR-015  
**Depends on:** WI-009  
**Acceptance criteria:** AC-FR013-01, AC-FR014-01, AC-FR014-02, AC-FR015-01  
**Interface work:** none  
**Status:** pending

Command-line ingestion: text per page, OCR, chunking, resumable checkpoints and a report. Usage rights of the manuals are confirmed first.

Open for the planning pull request: whether ingestion runs on the workshop laptop or on the owner's computer, and how the index, graph and manuals then reach the laptop. An answer that moves ingestion off the laptop needs a new ADR that supersedes `adr-014`, and a constitution amendment.

**Exit criteria:** The pilot subset is ingested, a rerun adds nothing, and every failed file is reported.

Also delivers: the cost per ingested manual is measured and reported.

Also delivers: a corrected manual is a new file with a new `id`, so ingesting it removes the old `id` (`adr-015`).

Also delivers: the ingestion log keeps only events from `ecta` crates, because the warnings of the `sqlx` pool include error text (`adr-016`).

Also delivers: the ingestion tool only reads the saved provider key and never saves or removes one (see the WI-008 design record). If no key is saved, it stops and says to save one in the app.

Also delivers: manuals are linked to catalog entries through `sources`, and an ID that is not in the catalog is refused (`adr-017`). An old entry without a model is first completed from its decision in `catalog/decisions.json`; one that was left out is reported as skipped, with the reason.

Also delivers: before a manual is ingested for a name that was kept whole or is listed under "Possible duplicates left apart" in `docs/catalog.md`, the owner settles that name, because its ID then becomes permanent (`adr-017`). The pilot subset leaves these out.

Input from the spikes (`docs/spikes/pdf-text.md`, `docs/spikes/ocr.md`), for the planning pull request:
- PDFium returns text in the order the PDF writes it, so tables and columns can come out scrambled. Ordering by position needs its own design and test before passages are made from such pages.
- Even on fair invented scans, OCR with `spa+eng` lost or misread 3 to 6 of 36 table numbers at 150 to 300 dpi, with a confidence above 90. Confidence flags unreadable pages, never correct values.
- `spa+eng` loses Spanish accents that `spa` keeps. How a manual's language is known is open.
- A page that always fails is recorded with its reason and ingestion goes on. A page where OCR finds no words is reported, not treated as empty.
- One sampled manual has about 52,000 characters on a typical page, almost none of them letters or digits, and another has text under full-page images. Both are examined before they are ingested.
- `pdfium-render` needs its own ADR before the product uses it.

Input from the embeddings spike (`docs/spikes/local-embeddings.md`):
- With `multilingual-e5-small`, a question found its passage first in 8 of 8 cases in the same language and in 3 of 8 across languages. Among the passages in the answer's language, 7 of 8 were found first: the model prefers passages in the language of the question. This rests on 16 invented questions; WI-012 measures it on real material.
- `ort` asks for ONNX Runtime's telemetry by default. The runtime file used in the spike shows no uploader of its own, only events handed to Windows, but this is not proven. Before the product uses ONNX Runtime, its ADR turns telemetry off with `ort` as a direct dependency, and a test on real network traffic confirms that nothing is sent (`adr-009` allows nothing here).
- The prebuilt runtime needs a processor with AVX2 and makes the program import `DirectML.dll` although it uses only the CPU. Both are checked on the workshop laptop before the model is chosen.
- The trial model reads at most 512 tokens, so a longer passage loses its end without an error. Passage size is counted in the model's own tokens. Each passage's language is stored, which needs an approved schema change.

### WI-011 — Evaluation set and retrieval harness

**Parent:** FR-004  
**Also covers:** none  
**Depends on:** WI-010  
**Acceptance criteria:** AC-FR004-01  
**Interface work:** none  
**Status:** pending

Label at least 50 questions with their correct pages and build the harness that measures top-5 accuracy, index size, ingestion time and query latency.

The evaluation set includes some questions in English.

**Exit criteria:** The labelled evaluation set exists and the harness produces its report, tested with fake embeddings. Reports on real models come from WI-012.

Also delivers: when the owner has real questions from mechanics, they replace 30 of the 100 in `catalog/questions.json` and the accuracy of `resolve` is measured again.

### WI-012 — Compare embedding models

**Parent:** FR-021  
**Also covers:** none  
**Depends on:** WI-011  
**Acceptance criteria:** AC-FR021-01  
**Interface work:** none  
**Status:** pending

Run a small local multilingual model, a larger local one and Titan V2 on the pilot, measuring accuracy, disk use, compute time and cost (`adr-008`).

Also measures, for each model: Spanish questions on English manuals and the reverse, compared with three remedies: searching each language separately, translating the question first (within the limit of 3 LLM calls), and a larger model. Also measures peak memory and speed on the workshop laptop; the spike used about 1.3 GiB.

**Exit criteria:** A report compares the three models at full precision.

### WI-013 — Evaluate quantization and choose the index

**Parent:** FR-021  
**Also covers:** FR-022  
**Depends on:** WI-012  
**Acceptance criteria:** AC-FR021-01, AC-FR022-01  
**Interface work:** none  
**Status:** pending

Compare 8-bit and binary vectors with full precision, record the model and quantization with the index and refuse mismatches. If no local storage option meets the target, ask the owner before returning to Amazon S3 Vectors. Input from the design session (2026-12-29): the owner prefers the local database over S3 Vectors and asked about distributing vectors as Parquet files per brand, built from a Hugging Face database, that the laptop imports. Open: where those files live (manual text is never published) and the dependency and ADR they need. A Hugging Face copy needs its own ADR.

**Exit criteria:** The owner has chosen the model and quantization that meet at least 90% top-5, or decided on the fallback.

### WI-014 — Knowledge graph schema

**Parent:** FR-016  
**Also covers:** none  
**Depends on:** WI-008  
**Acceptance criteria:** AC-FR016-01  
**Interface work:** none  
**Status:** pending

Node and edge tables mapped from the Catena-X ontology and extended with workshop concepts.

**Exit criteria:** The schema is created by migration and covers the four fact types.

### WI-015 — Extract specifications for one model

**Parent:** FR-017  
**Also covers:** FR-018  
**Depends on:** WI-010, WI-014  
**Acceptance criteria:** AC-FR017-01, AC-FR018-01  
**Interface work:** none  
**Status:** pending

Extract specifications with units and source pages, validate them and reject invalid ones.

**Exit criteria:** A reviewed sample is accepted by the owner.

Input from the OCR spike: a specification read with OCR is not accepted as a graph fact on OCR confidence alone. The planning pull request asks the owner how such values are checked.

### WI-016 — Extract procedures, symptoms and causes, and fault codes

**Parent:** FR-017  
**Also covers:** FR-018  
**Depends on:** WI-015  
**Acceptance criteria:** AC-FR017-01, AC-FR018-01  
**Interface work:** none  
**Status:** pending

Add the remaining fact types one at a time, each with its own reviewed sample.

**Exit criteria:** Each fact type has an accepted sample.

### WI-017 — Grounded answer pipeline

**Parent:** FR-004  
**Also covers:** FR-005, FR-006, FR-007, FR-011, FR-012, FR-019, FR-026  
**Depends on:** WI-013, WI-016  
**Acceptance criteria:** AC-FR004-01, AC-FR005-01, AC-FR005-02, AC-FR005-03, AC-FR006-01, AC-FR007-01, AC-FR007-02, AC-FR011-01, AC-FR012-01, AC-FR012-02, AC-FR019-01, AC-FR026-01  
**Interface work:** none  
**Status:** pending

Deterministic pipeline: classify, resolve, rewrite, retrieve from graph and passages, answer with validated citations, at most 3 LLM calls.

**Exit criteria:** The evaluation set meets the targets and every statement traces to a cited page.

Also delivers: answers are in the chosen language, and the cost per question is measured and reported.

Also delivers: a limit on the length of a question, checked before `resolve` runs.

Also delivers: a follow-up question reuses the motorcycle of its conversation (`UC-001-ALT1`), and the latency targets (first checked part of the answer within 5 s, full answer within 30 s, 95th percentile) are measured.

Open for the planning pull request: `NotNamed` also covers motorcycles the catalog does not know when no brand is named, such as "primavera 150". Decide how a follow-up question avoids reusing the previous motorcycle in that case.

Input from the LLM spike (`docs/spikes/llm-streaming.md`), for the planning pull request:

- Start with thinking off; turn it on only if the evaluation shows better answers. The measured times are for very short requests.
- JSON can only be validated once it is complete, but the first checked part must show within 5 s. The answer format therefore has to be checkable part by part.
- A blank, invalid or cut-off answer is a normal case with its own message.
- A broken stream is retried only while nothing of it has been shown.
- `reqwest` needs its own ADR before the product uses it. That ADR also decides whether the app follows proxy environment variables, because an installed build ignores the environment for its settings.

Open question for the owner, to settle in the planning pull request: does the source page of a graph fact count as a valid citation, and may graph facts answer when no passage passes the relevance threshold?

### WI-018 — Chat interface and conversations

**Parent:** FR-003  
**Also covers:** FR-005, FR-006, FR-007, FR-008, FR-011, FR-012, FR-022, FR-023, FR-024, FR-025, FR-026  
**Depends on:** WI-007, WI-017  
**Acceptance criteria:** AC-FR003-01, AC-FR003-02, AC-FR005-01, AC-FR005-02, AC-FR005-03, AC-FR006-01, AC-FR007-01, AC-FR007-02, AC-FR008-01, AC-FR011-01, AC-FR012-01, AC-FR012-02, AC-FR022-01, AC-FR023-01, AC-FR023-02, AC-FR023-03, AC-FR023-04, AC-FR023-06, AC-FR024-01, AC-FR024-02, AC-FR025-01, AC-FR026-01, AC-FR026-02  
**Interface work:** code  
**Status:** pending

Tauri chat window: streaming, current step, citations, candidate choice, isolated conversations and error messages. The report part of `AC-FR026-01` is met in WI-019. Also checks keyboard-only use, WCAG AA contrast in both modes and 200% zoom.

**Exit criteria:** The covered criteria pass and the screens match their approved pages.

Open for the planning pull request: a corrected or incomplete name can show one motorcycle button, and a brand alone can give more than 100. The approved page sets no maximum; the owner decides.

Also delivers: the interface is in Spanish and English, and a settings screen where the mechanic enters the provider keys, saved through the key-store trait of WI-008. Interface code never calls Windows Credential Manager directly.

Also delivers: a safety notice with answers (`RSK-001`), sanitized rendering of answer content, and Tauri permissions limited to what each window needs.

Also delivers, unless an earlier task already has (see the WI-008 design record): `connect-src ipc: http://ipc.localhost` in the content security policy with the first Tauri command, and a navigation guard on the window with the first content shown.

Also delivers: each conversation's "Eliminar" button has an accessible name that includes the conversation title, and the chosen option in Ajustes stays visibly selected under Windows contrast themes (forced colours), not by colour alone.

Also delivers: a rejected key, no balance, too many requests, a provider failure and no internet have separate messages. Cancelling an answer does not promise that its cost stops.

Also delivers: a check that the blurred panels stay smooth on the workshop laptop while an answer is arriving; the approved opaque panels are the fallback.

Also delivers: Ajustes shows when the built-in key is in use, and the chat shows when the provider account has no balance. The first task asks the owner about both and gets the changed pages approved again.

Also delivers, before any screen can save or remove a key: only one copy of the app runs at a time, enforced with a locked file in its local data folder through Rust's standard library. This protects saved keys and the size limit of the log. The planning pull request asks the owner what a second start shows; bringing the open window to the front may need a library, and so an ADR.

### WI-019 — Reports, coverage and Windows installer

**Parent:** FR-009  
**Also covers:** FR-010, FR-023, FR-026  
**Depends on:** WI-007, WI-018  
**Acceptance criteria:** AC-FR009-01, AC-FR010-01, AC-FR023-05, AC-FR026-01  
**Interface work:** code  
**Status:** pending

Downloadable report, capability and coverage listing, and the Windows installer. Also checks keyboard-only use, WCAG AA contrast in both modes and 200% zoom.

**Exit criteria:** The covered criteria pass and the installer runs on a clean Windows 11 account.

The installer ships every runtime dependency (`adr-011`): PDFium, Tesseract with Spanish and English data, the local embedding model if one is chosen, the offline WebView2 installer and the Visual C++ runtime. The clean-account check runs with none of them preinstalled and no download during setup.

If a local model is chosen, the installer also carries about 487 MB of model and the Visual C++ runtime. The clean-account check covers `DirectML.dll`, including its licence if we ship it, and a clear message on a processor without AVX2.

Also delivers: the Catena-X CC-BY-4.0 attribution shown in the app.

Also delivers: user input is never used as a report file name.

Open question for the owner, to settle in the planning pull request: should the downloaded report name the motorcycle and the question? The approved page shows the answer, citations and safety notice (`docs/design/decisions.md`, row 66).

Also delivers: the owner's release command, `npm --prefix app run release`, which embeds the default key (`adr-014`). The build script reads `LLM_API_KEY` from `.env`, prints nothing of it, and fails when it is missing, in CI, or together with `dev-env`. The script's logic takes its environment as input and is tested apart from the CI refusal, with invented keys, so those tests pass in CI. The key is never passed through `cargo:rustc-env`. The installer is built only on the owner's computer and is never published.

## Planning rules

- `TASKS.md` contains the tasks of a Work Item once it is designed, with one explicit parent WI per task.
- Work Items and tasks must be completed in dependency order.
- Every Work Item has a `**Status:**` line: `pending`, `in progress`, or `done`. It is `done` exactly when the Work Item is in `CHANGELOG.md`.
- Material ambiguity is a question for the user, not an implementation guess.
- When `.sdd/constitution.md` has an "Agent tiers" section, the Manager's split of a Work Item into tasks, and the `Tier` and `Trivial` choice of each task, are reviewed in the planning pull request before the first task starts. The user can overrule them.
- When `.sdd/constitution.md` has an "Interface design" section, the design Work Item is planned before any Work Item that writes interface code, and each of those Work Items depends on it. A screen added after it is done gets a new design Work Item of the same shape.
