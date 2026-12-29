# SDD Tasks

Task register for the hierarchy `FR-001 > WI > Task` defined in [`PLAN.md`](./PLAN.md). Every task has exactly one parent Work Item.

**Completed Work Items:** WI-001, WI-002, WI-003, WI-004, WI-005, WI-006

`$SKILL_DIR` is the directory containing the `sdd-init` skill's `SKILL.md` (see "Running the tooling" there); commands run from the project root.

Every Work Item and task carries a checkbox: `[ ]` is the template value and `[x]` means done. The change that finishes a Work Item's last task also closes the Work Item: it moves the section to `.sdd/CHANGELOG.md` in the shape shown there, adds the ID to the `Completed Work Items` line, and sets the `Status` in `.sdd/PLAN.md` to `done`. A Work Item whose tasks are all checked therefore never stays in `.sdd/TASKS.md`. Work Items and tasks added here carry the same boxes and fields and follow the same rule. Every task added to `.sdd/TASKS.md` for `FR-002` onward also carries: `- **Done when:** its pull request is merged after the review rounds the constitution requires, the last one with no blockers.`

When `.sdd/constitution.md` has an "Agent tiers" section, every task added for `FR-002` onward also carries the two lines below once its Work Item is designed; they are not filled in before the design. Without that section, leave both out. Tasks of a Work Item that had already started when the section was turned on do not carry them.

```text
- **Tier:** cheap, medium, or strong (`medium` when Trivial is yes); one-line reason
- **Trivial:** yes or no; one-line reason
```

## WI-007 — Design the interface with the user

- [ ] **Done** (checked only when every task below is checked)

### TASK-017 — Collect the UX stories

- [x] **Done**
- **Work Item:** WI-007
- **Depends on:** TASK-016
- **Acceptance criteria:** AC-FR003-01, AC-FR005-01, AC-FR006-01, AC-FR007-01, AC-FR008-01, AC-FR009-01, AC-FR010-01, AC-FR011-01, AC-FR012-01, AC-FR022-01, AC-FR023-01
- **Action:** Set up `docs/design/` and write `ux-stories.md` as step 1 of `$SKILL_DIR/references/07-ux-ui-design.md` describes, never copying over an existing file. Add story `US-005` (enter the provider keys) for FR-023. Leave no placeholder in `ux-stories.md`. Replace the template's sample rows in `decisions.md`: keep `pending` rows only for `index.html` and `design-choices.html`. Placeholders in the copied pages stay until TASK-019.
- **Done when:** its pull request is merged after the review rounds the constitution requires, the last one with no blockers.
- **Tier:** medium; turns approved stories into flows and failure cases without inventing behavior
- **Trivial:** no; creates several files

### TASK-018 — Hold the design session

- [x] **Done**
- **Work Item:** WI-007
- **Depends on:** TASK-017
- **Acceptance criteria:** AC-FR003-01, AC-FR003-02, AC-FR005-01, AC-FR005-02, AC-FR005-03, AC-FR006-01, AC-FR007-01, AC-FR007-02, AC-FR008-01, AC-FR009-01, AC-FR010-01, AC-FR011-01, AC-FR012-01, AC-FR012-02, AC-FR022-01, AC-FR023-01, AC-FR023-02, AC-FR023-03, AC-FR023-04, AC-FR024-01, AC-FR024-02, AC-FR025-01, AC-FR026-01, AC-FR026-02
- **Action:** Ask the user about every item in step 2 of the guide, one decision at a time, and record each answer in `docs/design/decisions.md`. Use text sketches; this task makes no pages. When the user cannot decide from a sketch, record the question in `decisions.md` as open for TASK-019, which asks it again with the page. Apply the approved wording that the answers require to `docs/PRODUCT.md`, `.sdd/SPEC.md`, `.sdd/PLAN.md`, `adr.md` and `ux-stories.md`.
- **Done when:** its pull request is merged after the review rounds the constitution requires, the last one with no blockers.
- **Tier:** cheap; the Coordinator records the answers and the Developer only applies given wording to `docs/PRODUCT.md`, `.sdd/SPEC.md`, `.sdd/PLAN.md`, `adr.md` and `ux-stories.md` and updates the status
- **Trivial:** no; the task consists of new decisions

### TASK-019 — Build the pages

- [x] **Done**
- **Work Item:** WI-007
- **Depends on:** TASK-018
- **Acceptance criteria:** AC-FR003-01, AC-FR003-02, AC-FR005-01, AC-FR005-02, AC-FR005-03, AC-FR006-01, AC-FR007-01, AC-FR007-02, AC-FR008-01, AC-FR009-01, AC-FR010-01, AC-FR011-01, AC-FR012-01, AC-FR012-02, AC-FR022-01, AC-FR023-01, AC-FR023-02, AC-FR023-03, AC-FR023-04, AC-FR024-01, AC-FR024-02, AC-FR025-01, AC-FR026-01, AC-FR026-02
- **Action:** Build every new or changed page as step 3 of the guide describes, each with a `pending` row in `docs/design/decisions.md`. Ask the user about anything the answers do not settle. This task makes every page, and settles with the user each question TASK-018 left open for it.
- **Done when:** its pull request is merged after the review rounds the constitution requires, the last one with no blockers.
- **Tier:** medium; builds several linked pages from recorded answers
- **Trivial:** no; creates several files

### TASK-020 — Get the user's approval

- [ ] **Done**
- **Work Item:** WI-007
- **Depends on:** TASK-019
- **Acceptance criteria:** AC-FR003-01, AC-FR003-02, AC-FR005-01, AC-FR005-02, AC-FR005-03, AC-FR006-01, AC-FR007-01, AC-FR007-02, AC-FR008-01, AC-FR009-01, AC-FR010-01, AC-FR011-01, AC-FR012-01, AC-FR012-02, AC-FR022-01, AC-FR023-01, AC-FR023-02, AC-FR023-03, AC-FR023-04, AC-FR024-01, AC-FR024-02, AC-FR025-01, AC-FR026-01, AC-FR026-02
- **Action:** Present the pages, change what the user rejects, and record the approval of every page as step 4 of the guide describes. This task is not done while any row in `docs/design/decisions.md` is `pending`. Close WI-007 in the same pull request, with `validate_sdd.py design` passing at status `done`.
- **Done when:** its pull request is merged after the review rounds the constitution requires, the last one with no blockers.
- **Tier:** medium; changes rejected pages and closes the Work Item
- **Trivial:** no; needs the user's approval and may change several files
