# SDD Tasks

Task register for the hierarchy `FR-001 > WI > Task` defined in [`PLAN.md`](./PLAN.md). Every task has exactly one parent Work Item.

**Completed Work Items:** WI-001, WI-002, WI-003, WI-004, WI-005, WI-006, WI-007, WI-008

`$SKILL_DIR` is the directory containing the `sdd-init` skill's `SKILL.md` (see "Running the tooling" there); commands run from the project root.

Every Work Item and task carries a checkbox: `[ ]` is the template value and `[x]` means done. The change that finishes a Work Item's last task also closes the Work Item: it moves the section to `.sdd/CHANGELOG.md` in the shape shown there, adds the ID to the `Completed Work Items` line, and sets the `Status` in `.sdd/PLAN.md` to `done`. A Work Item whose tasks are all checked therefore never stays in `.sdd/TASKS.md`. Work Items and tasks added here carry the same boxes and fields and follow the same rule. Every task added to `.sdd/TASKS.md` for `FR-002` onward also carries: `- **Done when:** its pull request is merged after the review rounds the constitution requires, the last one with no blockers.`

When `.sdd/constitution.md` has an "Agent tiers" section, every task added for `FR-002` onward also carries the two lines below once its Work Item is designed; they are not filled in before the design. Without that section, leave both out. Tasks of a Work Item that had already started when the section was turned on do not carry them.

```text
- **Tier:** cheap, medium, or strong (`medium` when Trivial is yes); one-line reason
- **Trivial:** yes or no; one-line reason
```

## WI-009 — Motorcycle catalog and model resolution

- [ ] **Done**

### TASK-028 — Define, load and validate the catalog

- [x] **Done**
- **Work Item:** WI-009
- **Depends on:** TASK-027
- **Acceptance criteria:** AC-FR002-01
- **Action:** Add the `catalog` module to `ecta-core` with the types, `from_json`, `entry`, `entries`, and rules 1 and 3 of the design record as shared normalization. Add an invented catalog to `ecta-testkit`. Write the tests first, one for every refusal in the design record. Add an LF rule for `catalog/*.json` to `.gitattributes`. Set the `Status` of WI-009 in `.sdd/PLAN.md` to `in progress`.
- **Verification:** `cargo test --workspace --locked`; `bash scripts/check.sh --ci`.
- **Done when:** its pull request is merged after the review rounds the constitution requires, the last one with no blockers.
- **Tier:** medium; the format and contract are decided in `adr-017` and the design record
- **Trivial:** no; adds a public contract and changes several files

### TASK-029 — Build and review the catalog

- [x] **Done**
- **Work Item:** WI-009
- **Depends on:** TASK-028
- **Acceptance criteria:** AC-FR002-01
- **Action:** Write `scripts/catalog_draft.py` with the Python standard library only. It takes the path of `brand.json` as an argument; the owner's file is copied to the ignored `/data/` folder and never committed. It refuses a file whose SHA-256 is not `a2732c6d89a2d67ae0f5490b9f9e9cb712f1e73301ffb84bf118259ab9d1abe5`, applies `catalog/decisions.json`, and writes `catalog/catalog.json` atomically. It refuses to write while a decision is pending, and never prints or writes the `manual` field. Read every name, and record a decision (rename, merge, split or leave out) for each doubtful one: every merge, every name that may cover several motorcycles, ranges, years, misspellings, damaged characters, names that are only a number, "motorcycle", and the two manuals with no model. Check each on the web, sending only brand and model names, and record the reason and the source page. Never cite a page that offers a manual. Check in particular whether "yzf-r6(s)" and "yzf-r6s" are the same motorcycle. Return what the web cannot settle to the owner. Write the run report `docs/catalog.md` with the command, hash, counts, decisions by kind, entries left out and the measured run time. If a run takes more than one minute, the constitution's rules for long processes apply before the task is accepted. Add the script's tests, on invented data, to `scripts/check.sh --ci`.
- **Verification:** the script's tests; two runs on the real `brand.json`, from different folders, with different `PYTHONHASHSEED` values, and with `catalog/decisions.json` in LF and then in CRLF, give identical bytes; a Rust test loads the real catalog; every old entry is a source, a general course or listed as left out; `gitleaks detect --no-banner`; `bash scripts/check.sh --ci`.
- **Done when:** its pull request is merged after the review rounds the constitution requires, the last one with no blockers.
- **Tier:** strong; it decides which names are the same motorcycle, and WI-010 makes those IDs permanent
- **Trivial:** no; creates the project's source of truth from real data

### TASK-030 — Write the 100 labelled questions

- [x] **Done**
- **Work Item:** WI-009
- **Depends on:** TASK-029
- **Acceptance criteria:** AC-FR002-01, AC-FR002-02, AC-FR002-03
- **Action:** Write `catalog/questions.json` with 100 invented questions, marked as written by an agent and provisional: 36 full names, 21 incomplete or shared names, 17 typing mistakes, 12 wrong codes or engine numbers, 7 motorcycles that are not covered and 7 messages without a motorcycle. Use at least 15 brands, and write them as a mechanic would, most in Spanish and some in English. Label each from the catalog and `.sdd/SPEC.md`. For a `Choose`, list every motorcycle the message could mean, found by reading the catalog. The Developer's prompt holds the catalog, FR-002 and FR-003, the owner's answers, the four results of `resolve` and how an answer is scored. It leaves out the rules and word lists of `resolve` and says not to open them; the pull request says whether they were opened. A test confirms that there are 100 and that every expected ID exists. No question holds a customer's name, plate or phone number. The owner's 30 questions are no longer awaited; on 2026-12-30 the owner wrote: "about my 30 questions, I don't have it yet and it won't arrive soon. Tailore the 100 questions yourself and proceed with this silver data meanwhile we can get the stuff from mechanics".
- **Verification:** `cargo test --workspace --locked`; the Reviewer labels 20 questions without seeing the labels and reports every difference; `bash scripts/check.sh --ci`.
- **Done when:** its pull request is merged after the review rounds the constitution requires, the last one with no blockers.
- **Tier:** medium; the labels decide whether the Work Item passes
- **Trivial:** no; its labels decide whether the Work Item passes

### TASK-031 — Resolve names and measure the accuracy

- [ ] **Done**
- **Work Item:** WI-009
- **Depends on:** TASK-030
- **Acceptance criteria:** AC-FR002-01, AC-FR002-02, AC-FR002-03
- **Action:** Implement `resolve` with the rules of the design record, tests first, on the invented catalog. Then test on the real catalog: every full name typed with its brand gives a `Match` to its entry or a `Choose` that offers it; typed without the brand it does the same, or gives `NotNamed` only when it is a number, one GENERIC word or fewer than 4 letters; one generated mistake in each word of 5 or more letters, brand words included, never gives a `Match`, unless the result is itself a full name; at least 40 new workshop sentences without a motorcycle give `NotNamed`; a message of 10,000 characters returns within 1 second; every model or alias in the catalog that starts with a STOP word has it joined to the next group; one that does not goes back to the Manager. Run the labelled questions only after these pass, and record the first and final scores in `docs/catalog.md`. A needed change to a rule goes back to the Manager; adding a word to a list is reported in the pull request. Close WI-009 in the same pull request: move its section to `.sdd/CHANGELOG.md` with the evidence, add it to `Completed Work Items`, and set its `Status` in `.sdd/PLAN.md` to `done`.
- **Verification:** `cargo test --workspace --locked`, with the accuracy test failing below 95 of 100 or on any wrong `Match`; `python scripts/validate_sdd.py tracking`; `bash scripts/check.sh --ci`.
- **Done when:** its pull request is merged after the review rounds the constitution requires, the last one with no blockers.
- **Tier:** medium; the rules are written step by step, and a second failed fix moves it to strong
- **Trivial:** no; new logic that decides which manual is used
