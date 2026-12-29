# SDD Tasks

Task register for the hierarchy `FR-001 > WI > Task` defined in [`PLAN.md`](./PLAN.md). Every task has exactly one parent Work Item.

**Completed Work Items:** WI-001, WI-002, WI-003

`$SKILL_DIR` is the directory containing the `sdd-init` skill's `SKILL.md` (see "Running the tooling" there); commands run from the project root.

Every Work Item and task carries a checkbox: `[ ]` is the template value and `[x]` means done. The change that finishes a Work Item's last task also closes the Work Item: it moves the section to `.sdd/CHANGELOG.md` in the shape shown there, adds the ID to the `Completed Work Items` line, and sets the `Status` in `.sdd/PLAN.md` to `done`. A Work Item whose tasks are all checked therefore never stays in `.sdd/TASKS.md`. Work Items and tasks added here carry the same boxes and fields and follow the same rule. Every task added to `.sdd/TASKS.md` for `FR-002` onward also carries: `- **Done when:** its pull request is merged after the review rounds the constitution requires, the last one with no blockers.`

When `.sdd/constitution.md` has an "Agent tiers" section, every task added for `FR-002` onward also carries the two lines below once its Work Item is designed; they are not filled in before the design. Without that section, leave both out. Tasks of a Work Item that had already started when the section was turned on do not carry them.

```text
- **Tier:** cheap, medium, or strong (`medium` when Trivial is yes); one-line reason
- **Trivial:** yes or no; one-line reason
```

## WI-004 — Create folders and non-programmatic dependencies

- [ ] **Done** (checked only when every task below is checked)

### TASK-011 — Create the approved project structure

- [ ] **Done**
- **Work Item:** WI-004
- **Depends on:** TASK-010
- **Acceptance criteria:** AC-FR001-04
- **Action:** Create approved folders, configuration locations, documentation paths, environment templates, and other non-programmatic dependencies.

### TASK-012 — Verify non-programmatic dependencies

- [ ] **Done**
- **Work Item:** WI-004
- **Depends on:** TASK-011
- **Acceptance criteria:** AC-FR001-04
- **Action:** Check that the structure matches PRODUCT.md and constitution.md without adding application source code.

## WI-005 — Set up the system environment

- [ ] **Done** (checked only when every task below is checked)

### TASK-013 — Implement the selected environment setup

- [ ] **Done**
- **Work Item:** WI-005
- **Depends on:** TASK-012
- **Acceptance criteria:** AC-FR001-05
- **Action:** Configure the approved devcontainer, Docker, host-only, or explicitly no-container environment. If this task adds a long process, it also creates the shared progress helper the constitution describes; otherwise it creates none. Install the library named in `long_running.progress_library` with the other approved dependencies, once an `Accepted` ADR covers it, unless the value is `none` or `own code`.

### TASK-014 — Run baseline environment checks

- [ ] **Done**
- **Work Item:** WI-005
- **Depends on:** TASK-013
- **Acceptance criteria:** AC-FR001-05
- **Action:** Create the environment and run the documented baseline checks without committing secrets.

## WI-006 — Automate environment reproduction

- [ ] **Done** (checked only when every task below is checked)

### TASK-015 — Create initialization automation

- [ ] **Done**
- **Work Item:** WI-006
- **Depends on:** TASK-014
- **Acceptance criteria:** AC-FR001-06
- **Action:** Create `scripts/init.sh` or the approved equivalent to reproduce the environment from a clean checkout. Configure the project's pre-commit hook (the configured `quality.commit_hook`, which also enforces the commit convention) and its CI workflow with the project's own quality gates. Copy `$SKILL_DIR/scripts/validate_sdd.py` to `scripts/validate_sdd.py` unchanged and run `python scripts/validate_sdd.py tracking` and `python scripts/validate_sdd.py design` as CI steps, on pull requests and on pushes to the integration branch. Install both in every project: `design` checks nothing until `.sdd/constitution.md` has an "Interface design" section. It needs only Python 3.10 or later: a CI job that runs it sets up Python 3.10 or later if it does not already have it. The discovery and configuration validators serve initialization only; they are run during WI-001 to WI-003 and are not part of the project's hook or CI. If this task adds a long process, it also creates the shared progress helper the constitution describes; otherwise it creates none.

### TASK-016 — Verify reproducibility and document recovery

- [ ] **Done**
- **Work Item:** WI-006
- **Depends on:** TASK-015
- **Acceptance criteria:** AC-FR001-06
- **Action:** Re-run initialization, verify actionable failures, and document the recovery/reproduction procedure for contributors.

## WI-007 — Design the interface with the user

- [ ] **Done** (checked only when every task below is checked)

### TASK-017 — Collect the UX stories

- [ ] **Done**
- **Work Item:** WI-007
- **Depends on:** TASK-016
- **Acceptance criteria:** AC-FR003-01, AC-FR005-01, AC-FR006-01, AC-FR007-01, AC-FR008-01, AC-FR009-01, AC-FR010-01, AC-FR011-01, AC-FR012-01, AC-FR022-01
- **Action:** Set up `docs/design/` and write `ux-stories.md` as step 1 of `$SKILL_DIR/references/07-ux-ui-design.md` describes, never copying over an existing file.
- **Done when:** its pull request is merged after the review rounds the constitution requires, the last one with no blockers.

### TASK-018 — Hold the design session

- [ ] **Done**
- **Work Item:** WI-007
- **Depends on:** TASK-017
- **Acceptance criteria:** AC-FR003-01, AC-FR005-01, AC-FR006-01, AC-FR007-01, AC-FR008-01, AC-FR009-01, AC-FR010-01, AC-FR011-01, AC-FR012-01, AC-FR022-01
- **Action:** Ask the user about every item in step 2 of the guide, one decision at a time, and record each answer in `docs/design/decisions.md`. Draft pages made during the session may be part of this pull request, with `pending` rows.
- **Done when:** its pull request is merged after the review rounds the constitution requires, the last one with no blockers.

### TASK-019 — Build the pages

- [ ] **Done**
- **Work Item:** WI-007
- **Depends on:** TASK-018
- **Acceptance criteria:** AC-FR003-01, AC-FR005-01, AC-FR006-01, AC-FR007-01, AC-FR008-01, AC-FR009-01, AC-FR010-01, AC-FR011-01, AC-FR012-01, AC-FR022-01
- **Action:** Build every new or changed page as step 3 of the guide describes, each with a `pending` row in `docs/design/decisions.md`. Ask the user about anything the answers do not settle.
- **Done when:** its pull request is merged after the review rounds the constitution requires, the last one with no blockers.

### TASK-020 — Get the user's approval

- [ ] **Done**
- **Work Item:** WI-007
- **Depends on:** TASK-019
- **Acceptance criteria:** AC-FR003-01, AC-FR005-01, AC-FR006-01, AC-FR007-01, AC-FR008-01, AC-FR009-01, AC-FR010-01, AC-FR011-01, AC-FR012-01, AC-FR022-01
- **Action:** Present the pages, change what the user rejects, and record the approval of every page as step 4 of the guide describes. This task is not done while any row in `docs/design/decisions.md` is `pending`.
- **Done when:** its pull request is merged after the review rounds the constitution requires, the last one with no blockers.
