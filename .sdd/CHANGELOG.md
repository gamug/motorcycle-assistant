# Changelog

Closed Work Items, newest first. The change that finishes a Work Item's last task moves it here from `TASKS.md`, in this shape, with each field once, on one line (more bullets or text may follow):

```text
## WI-007 — Title

- **FR:** FR-002
- **Tasks:** TASK-017, TASK-018
- **Acceptance criteria:** AC-FR002-01, AC-FR002-02
- **PRs:** #12, #15
- **Completed:** YYYY-MM-DD
- **Evidence:** test counts, report files, or real-run results
```

`PRs` may be `none` only for `FR-001` Work Items. Open the last pull request first, then add its number here in a follow-up commit. `validate_sdd.py tracking` fails on the commit before the number is added; only the head of the pull request has to pass. A closed Work Item is not reopened: further work gets a new one.

## WI-009 — Motorcycle catalog and model resolution

- **FR:** FR-002
- **Tasks:** TASK-028, TASK-029, TASK-030, TASK-031
- **Acceptance criteria:** AC-FR002-01, AC-FR002-02, AC-FR002-03
- **PRs:** #17, #18, #19, #20, #21
- **Completed:** 2026-12-30
- **Evidence:** on 2026-12-30, 215 workspace tests pass, among them the accuracy test on `catalog/questions.json`: 95 of 100 correct, 0 `Match` to a motorcycle that is not expected. The scores were 85, 87, 93, 96 and, after the review fixes, 95; only the first is independent, because the rules and lists changed after it, after questions or failures had been read. The questions are invented and agent-written. `docs/catalog.md` holds the catalog counts, what each step changed and the word-list additions. A message of 10,000 characters is resolved within 1 second in a release build: the worst contrived message took 0.31 s, and 2.2 s in a debug build. The tests build `ecta-core` with opt-level 2, because an unoptimised build took 1.24 s on CI.

Five questions fail, by cause:

- A name that the label expects lacks something typed: two "XT1200Z" names lack "Super Tenere" (q044); "Flex Cyclone" lacks 125 (q046); "GSX150 Gixxer" lacks "fi" (q067). q046 answers `Match` for an expected entry, "Flex 125", where a choice was expected.
- "xt660x (10s9)" offers only the "10S3" and "10S5" versions of four expected, because step e of rule 10 leaves out the last number (q077).
- "Gold Wing GL1800" is not covered, and Honda's other 1800 is offered to confirm (q093).

Left open:

- WI-011 measures the accuracy again with real questions from mechanics.
- A misspelled brand of fewer than 5 letters is not noticed, and a full and unique model name then still gives a `Match`.
- A name with no brand in the catalog or in NOT_COVERED, such as "primavera 150", gives `NotNamed`; WI-017 must settle what the conversation does then.

## WI-008 — Workspace, configuration, storage interfaces and library spikes

- **FR:** FR-020
- **Tasks:** TASK-021, TASK-022, TASK-023, TASK-024, TASK-025, TASK-026, TASK-027
- **Acceptance criteria:** AC-FR020-01, AC-FR023-01, AC-FR023-06
- **PRs:** #9, #10, #11, #12, #13, #14, #15, #16
- **Completed:** 2026-12-30
- **Evidence:** on 2026-12-30, 147 workspace tests and 1 frontend test pass, and the 118 tests of the spikes, which CI does not run; the storage contract passes on the in-memory and SQLite implementations and the key-store contract on the in-memory fake and Windows Credential Manager; reports `docs/spikes/pdf-text.md`, `ocr.md`, `local-embeddings.md` and `llm-streaming.md`; one real LLM run of 19 calls, no retry, at most 0.002769 USD of the approved 30 calls and 1 USD. `AC-FR023-01` is delivered for storage only; WI-018 delivers the entry screen. `AC-FR023-06` is delivered as the rule that chooses the key, tested with an invented default; WI-018 delivers it on screen and WI-019 builds in the real key.

Left open:

- Local embeddings: the run with the network switched off was not done (TASK-026); `docs/spikes/local-embeddings.md` gives the commands.
- Local embeddings, for the product: ONNX Runtime's telemetry is on by default and no traffic was captured; a processor without AVX2 was not tried; the program imports `DirectML.dll`, so the installer must rely on Windows' copy or carry one; `candle` was not tried.
- PDF text and OCR (WI-010, WI-015): tables and columns can come out in the wrong order; OCR misreads table numbers without low confidence, and its accuracy on the real manuals is unknown; two manuals need a closer look: M07, mostly characters that are neither letters nor digits, unexplained, and M10, with text under full-page images.
- Installer (WI-019): the licences of the Tesseract libraries and of `DirectML.dll` were not reviewed.
- App (WI-018): `connect-src ipc:` in the content security policy, the navigation guard and a single running copy.
- LLM streaming: a real Ctrl+C was not tried (the tests interrupt with a timer); 401, 402, 429 and loss of the network were seen only against a local server or a closed port; whether DeepSeek stops billing a cancelled request, and what it billed for the run, were not checked.
- LLM streaming: the real run was made before the last code change and not repeated, because 11 of the 30 approved calls remain and a full run needs 19.
- CI does not build or test the spike workspace.
- The libraries tried by the spikes (ONNX Runtime, PDFium and the others) and the embedding model `multilingual-e5-small` need their own ADR before the product uses them, and their licences were not reviewed.

## WI-007 — Design the interface with the user

- **FR:** FR-003
- **Tasks:** TASK-017, TASK-018, TASK-019, TASK-020
- **Acceptance criteria:** AC-FR003-01, AC-FR003-02, AC-FR005-01, AC-FR005-02, AC-FR005-03, AC-FR006-01, AC-FR007-01, AC-FR007-02, AC-FR008-01, AC-FR009-01, AC-FR010-01, AC-FR011-01, AC-FR012-01, AC-FR012-02, AC-FR022-01, AC-FR023-01, AC-FR023-02, AC-FR023-03, AC-FR023-04, AC-FR024-01, AC-FR024-02, AC-FR025-01, AC-FR026-01, AC-FR026-02
- **PRs:** #5, #6, #7, #8
- **Completed:** 2026-12-29
- **Evidence:** the user approved all five pages in `docs/design/` (`decisions.md`, rows 64 and 65); `validate_sdd.py design` passes with 5 pages, 3 of them screen views; no horizontal overflow at 683 px; computed text contrast meets WCAG AA in both modes. No interface code was written.

## WI-006 — Automate environment reproduction

- **FR:** FR-001
- **Tasks:** TASK-015, TASK-016
- **Acceptance criteria:** AC-FR001-06
- **PRs:** none
- **Completed:** 2026-12-29
- **Evidence:** `scripts/init.sh` ran twice and reported a missing Tesseract with exit 1; six commit messages accepted or rejected as expected; `bash scripts/check.sh` passes with the Cargo and npm gates skipped. Procedure in `docs/DEVELOPMENT.md`.

## WI-005 — Set up the system environment

- **FR:** FR-001
- **Tasks:** TASK-013, TASK-014
- **Acceptance criteria:** AC-FR001-05
- **PRs:** none
- **Completed:** 2026-12-29
- **Evidence:** cocogitto 7.0.0 and cargo-audit 0.23.0 installed; PDFium chromium/8244 fetched with a checksum and loaded; Tesseract 5.5.0 lists `spa` and `eng`; an MSVC link build runs; `gitleaks detect` finds no leaks; tracking and design validators pass. Cargo and npm checks are skipped until WI-008 adds the manifests. Setup is in `docs/DEVELOPMENT.md`.

## WI-004 — Create folders and non-programmatic dependencies

- **FR:** FR-001
- **Tasks:** TASK-011, TASK-012
- **Acceptance criteria:** AC-FR001-04
- **PRs:** none
- **Completed:** 2026-12-29
- **Evidence:** ignore rules checked with `git check-ignore`; `.env.example` keys match `docs/PRODUCT.md`; Rust 1.100.1 and Node 24.19.0 resolve; no source code added. `Cargo.toml`, `app/package.json`, `app/tsconfig.json` and `tauri.conf.json` are created with the skeleton in WI-008.

## WI-003 — Render constitution.md and synchronize SDD objects

- **FR:** FR-001
- **Tasks:** TASK-009, TASK-010
- **Acceptance criteria:** AC-FR001-03
- **PRs:** none
- **Completed:** 2026-12-29
- **Evidence:** `validate_config.py render` and the `validate_sdd.py` tracking and design checks

## WI-002 — Create config.yaml

- **FR:** FR-001
- **Tasks:** TASK-005, TASK-006, TASK-007, TASK-008
- **Acceptance criteria:** AC-FR001-02
- **PRs:** none
- **Completed:** 2026-12-29
- **Evidence:** `validate_config.py check` passed with 51 keys

## WI-001 — Run the discovery skill and create PRODUCT.md

- **FR:** FR-001
- **Tasks:** TASK-001, TASK-002, TASK-003, TASK-004
- **Acceptance criteria:** AC-FR001-01
- **PRs:** none
- **Completed:** 2026-12-29
- **Evidence:** `validate_discovery.py` passed (18 passes, 0 errors); `adr-001` to `adr-010` accepted

## Constitution amendments

- **2.0.0 (2026-12-29):** section Project-specific constraints. Replaced "Provider keys are held in Windows Credential Manager, never in the installer or in Git." with two rules: saved keys stay in Windows Credential Manager and no key is ever in Git, CI, a published file or a log; only the owner's release build contains the owner's default LLM key. Rationale: the owner's instruction, with the extraction risk accepted. Migration: none, no code exists yet; WI-008, WI-018 and WI-019 deliver it. See `adr-014`.
- **1.1.0 (2026-12-29):** section Project-specific constraints. Added: "Every runtime dependency of the desktop app ships inside the Windows installer; the mechanic installs nothing else." Rationale: the user's instruction. Migration: none, no code exists yet; WI-019 delivers it. See `adr-011`.
