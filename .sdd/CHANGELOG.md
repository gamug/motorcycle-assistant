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
