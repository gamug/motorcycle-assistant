# Specification

## Functional requirements

### FR-001 — Discover and initialize the project

The project must complete the ordered Work Items in [`PLAN.md`](./PLAN.md). The hierarchy is strictly:

```text
FR-001
└── Work Items
    └── Tasks
```

FR-001 does not define the project's purpose, scope, product, stack, or architecture in advance. Those decisions are discovered through WI-001 and then applied by the remaining Work Items. FR-001 is reserved for initialization: the product requirements discovered in WI-001 are numbered from `FR-002`, and `validate_discovery.py` rejects an `FR-001` row in `docs/PRODUCT.md`.

## Acceptance criteria

Each criterion uses the constitution's executable GIVEN-WHEN-THEN form. A criterion may have several scenarios under the same ID.

- **AC-FR001-01:**

  ```gherkin
  SCENARIO: Discovery package approved
    GIVEN the discovery phases are complete
    WHEN the user approves `docs/PRODUCT.md`
    THEN it contains the complete discovery package
    AND it has no unresolved decisions
    AND it records the user's approval
    AND `validate_discovery.py` passes without `--draft`
  ```

  ```gherkin
  SCENARIO: Discovery ADRs accepted
    GIVEN `docs/PRODUCT.md` is approved
    WHEN the seeded ADRs are accepted
    THEN the root `adr.md` holds the discovery ADRs
    AND each is `Accepted` with `Approved by` and `Approved on` filled from the approver and first approval date recorded in `docs/PRODUCT.md`
  ```

- **AC-FR001-02:**

  ```gherkin
  SCENARIO: Configuration built
    GIVEN an approved `docs/PRODUCT.md`
    WHEN root `config.yaml` is built
    THEN it defines every key the constitution template requires
    AND each value's source (`PRODUCT.md § <section>` or `user, YYYY-MM-DD`) is recorded in the `Configuration Decisions` table of `docs/PRODUCT.md`
    AND `validate_config.py check` passes
  ```

- **AC-FR001-03:**

  ```gherkin
  SCENARIO: Constitution rendered
    GIVEN a `config.yaml` that passes `validate_config.py check`
    WHEN `validate_config.py render` runs
    THEN `.sdd/constitution.md` has no placeholders left
  ```

  ```gherkin
  SCENARIO: SDD objects synchronized
    GIVEN a rendered `.sdd/constitution.md`
    WHEN the other canonical `.sdd/` artifacts are created
    THEN they are synchronized with `docs/PRODUCT.md`
  ```

- **AC-FR001-04:**

  ```gherkin
  SCENARIO: Project structure created
    GIVEN the approved constitution and `docs/PRODUCT.md`
    WHEN the project structure is created
    THEN the approved project structure and non-programmatic dependencies exist
    AND no product source code has been implemented
  ```

- **AC-FR001-05:**

  ```gherkin
  SCENARIO: Environment created
    GIVEN the approved project structure exists
    WHEN the selected development environment is created
    THEN its documented baseline checks pass without committed secrets
  ```

- **AC-FR001-06:**

  ```gherkin
  SCENARIO: Environment reproduced
    GIVEN a clean checkout and every documented prerequisite
    WHEN the environment initialization is run
    THEN it reproduces the documented setup
  ```

  ```gherkin
  SCENARIO: Missing prerequisite reported
    GIVEN a clean checkout missing a documented prerequisite
    WHEN the environment initialization is run
    THEN it reports an actionable error
  ```

  ```gherkin
  SCENARIO: Work Item closing enforced
    GIVEN the project's CI is configured
    WHEN a finished Work Item is still in `.sdd/TASKS.md`
    THEN `validate_sdd.py tracking` fails the CI run
  ```

## Product requirements

Source: `docs/PRODUCT.md`. Personas, use cases, user stories and success metrics are defined there.

### FR-002 — Resolve the motorcycle

**Interface:** no

WHEN a user names a motorcycle, the system shall resolve it to a canonical catalog entry.

Priority: Must Have. Traceability: `UC-001`.

- **AC-FR002-01:**

  ```gherkin
  SCENARIO: Named motorcycle
    GIVEN a catalog with a motorcycle and its aliases
    WHEN the mechanic names it by an alias
    THEN the system resolves it to that catalog entry
  ```

- **AC-FR002-02:**

  ```gherkin
  SCENARIO: Full and unique name
    GIVEN a catalog where one motorcycle has the full name typed and no other name contains it
    WHEN the mechanic names it, with or without capitals, accents, spaces and hyphens
    THEN the system resolves it to that entry without asking
  ```

  ```gherkin
  SCENARIO: Name that is only a number or a common word
    GIVEN a motorcycle whose full name is only a number, one common word or fewer than 4 letters
    WHEN the mechanic names it without its brand
    THEN the system may report that no motorcycle was named
    AND a name that is only a number is confirmed with a choice even with its brand
  ```

- **AC-FR002-03:**

  ```gherkin
  SCENARIO: Name that is not certain
    GIVEN a name that is incomplete, has a typing mistake or has a wrong short letter code
    WHEN the system finds motorcycles it could mean
    THEN it returns them as candidates and never picks one itself
  ```

  ```gherkin
  SCENARIO: Engine number not in the catalog
    GIVEN a known model family and an engine number it does not have
    WHEN the mechanic names it
    THEN the system does not correct the number and reports that the motorcycle is not covered
  ```

### FR-003 — Ask when the motorcycle is ambiguous

**Interface:** yes

IF the match is ambiguous or below the confidence threshold, THEN the system shall ask the user to choose among candidates.

Priority: Must Have. Traceability: `UC-001`.

- **AC-FR003-01:**

  ```gherkin
  SCENARIO: Several candidates
    GIVEN several catalog entries match the name
    WHEN the mechanic asks a question
    THEN the system lists the candidates and waits for a choice
  ```

  ```gherkin
  SCENARIO: Candidate chosen
    GIVEN the candidates listed for a question
    WHEN the mechanic chooses one
    THEN the original question is answered for that motorcycle without being typed again
  ```

- **AC-FR003-02:**

  ```gherkin
  SCENARIO: No candidate fits
    GIVEN no candidate, or none the mechanic accepts
    WHEN the mechanic asks about that motorcycle
    THEN the system says it has no manual for it, gives no technical values and lists the covered motorcycles
  ```

### FR-004 — Retrieve only the motorcycle's passages

**Interface:** no

WHEN a motorcycle is resolved, the system shall retrieve passages only from its manuals and from general course material.

Priority: Must Have. Traceability: `UC-001`.

- **AC-FR004-01:**

  ```gherkin
  SCENARIO: Filtered retrieval
    GIVEN manuals for two motorcycles and general course material
    WHEN a question is resolved to one of them
    THEN no passage from the other motorcycle is retrieved
  ```

### FR-005 — Ground and cite every statement

**Interface:** yes

The system shall base every technical statement on retrieved manual text and cite its file and page.

Priority: Must Have. Traceability: `UC-001`.

- **AC-FR005-01:**

  ```gherkin
  SCENARIO: Cited answer
    GIVEN an indexed manual
    WHEN the mechanic asks for a value it contains
    THEN each technical statement cites a file and page among the retrieved passages
  ```

- **AC-FR005-02:**

  ```gherkin
  SCENARIO: Citation fails its check
    GIVEN an answer with a part whose citation does not pass validation
    WHEN the answer is shown
    THEN that part is left out and a line warns that something was omitted
  ```

- **AC-FR005-03:**

  ```gherkin
  SCENARIO: Page read with OCR
    GIVEN a citation to a page read with OCR
    WHEN the answer is shown
    THEN the citation is marked with a note to check the value on the page
  ```

### FR-006 — Say when the information is not found

**Interface:** yes

IF no passage passes the relevance threshold, THEN the system shall state that the information was not found.

Priority: Must Have. Traceability: `UC-001`.

- **AC-FR006-01:**

  ```gherkin
  SCENARIO: Not covered
    GIVEN no passage passes the relevance threshold
    WHEN the mechanic asks a question
    THEN the system says it was not found and gives no technical values
  ```

### FR-007 — Show the answer in checked parts

**Interface:** yes

WHILE an answer is being produced, the system shall show it in parts, each only after its citations are validated, show the current step, and let the mechanic stop it.

Priority: Should Have. Traceability: `UC-001`.

- **AC-FR007-01:**

  ```gherkin
  SCENARIO: Streaming
    GIVEN a question in progress
    WHEN the answer is being produced
    THEN it appears progressively with the current step, each part only after its citations are validated
  ```

- **AC-FR007-02:**

  ```gherkin
  SCENARIO: Answer cut off
    GIVEN an answer being produced
    WHEN the mechanic stops it or a failure interrupts it
    THEN the parts already shown are removed and the reason is shown
  ```

### FR-008 — Isolate conversations

**Interface:** yes

WHILE a conversation is open, the system shall keep its context isolated from other conversations.

Priority: Must Have. Traceability: `UC-001`.

- **AC-FR008-01:**

  ```gherkin
  SCENARIO: Isolated conversations
    GIVEN two open conversations
    WHEN both have a question in progress
    THEN neither shows the other's text, context or downloads
  ```

### FR-009 — Offer a downloadable report

**Interface:** yes

WHEN an answer is completed, the system shall offer it as a downloadable report.

Priority: Should Have. Traceability: `UC-001`.

- **AC-FR009-01:**

  ```gherkin
  SCENARIO: Report
    GIVEN a completed answer
    WHEN the mechanic downloads it
    THEN the report is an HTML file with the answer, its citations and the safety notice
  ```

### FR-010 — Show capabilities and coverage

**Interface:** yes

WHEN a user greets or asks about coverage, the system shall list capabilities and available motorcycles.

Priority: Should Have. Traceability: `UC-002`.

- **AC-FR010-01:**

  ```gherkin
  SCENARIO: Coverage
    GIVEN a loaded catalog
    WHEN the mechanic greets the assistant or asks what it covers
    THEN the capabilities and covered brands and models are listed
  ```

### FR-011 — Decline unrelated questions

**Interface:** yes

IF a question is unrelated to motorcycles, THEN the system shall politely decline it.

Priority: Must Have. Traceability: `UC-002`.

- **AC-FR011-01:**

  ```gherkin
  SCENARIO: Off topic
    GIVEN an open conversation
    WHEN the mechanic asks something unrelated to motorcycles
    THEN the system politely declines and invites a motorcycle question
  ```

### FR-012 — Report service failures

**Interface:** yes

IF an external service fails after retries, THEN the system shall log the cause and show an accurate error message.

Priority: Must Have. Traceability: `UC-001`.

- **AC-FR012-01:**

  ```gherkin
  SCENARIO: Service failure
    GIVEN an external service that keeps failing, or no internet
    WHEN the mechanic asks a question
    THEN the cause is logged and the message says what happened
  ```

- **AC-FR012-02:**

  ```gherkin
  SCENARIO: Cause and next step
    GIVEN no internet, a missing key, a rejected key or a service that does not answer
    WHEN the mechanic asks a question
    THEN the message names that cause and offers its next step
  ```

### FR-013 — Extract text per page with OCR

**Interface:** no

WHEN ingestion runs, the system shall extract text per page and apply OCR to pages without a text layer.

Priority: Must Have. Traceability: `UC-003`.

- **AC-FR013-01:**

  ```gherkin
  SCENARIO: Scanned manual
    GIVEN a PDF without a text layer
    WHEN ingestion runs
    THEN its pages are read with OCR and keep their true page numbers
  ```

### FR-014 — Idempotent and resumable ingestion

**Interface:** no

The system shall make ingestion idempotent and resumable, without duplicate passages.

Priority: Must Have. Traceability: `UC-003`.

- **AC-FR014-01:**

  ```gherkin
  SCENARIO: Rerun
    GIVEN a completed ingestion
    WHEN it runs again on the same files
    THEN no passage is added or duplicated
  ```

- **AC-FR014-02:**

  ```gherkin
  SCENARIO: Resume
    GIVEN an ingestion stopped partway
    WHEN it runs again
    THEN it continues and gives the same result as an uninterrupted run
  ```

### FR-015 — Ingestion report

**Interface:** no

WHEN ingestion ends, the system shall report processed, skipped and failed files with reasons.

Priority: Must Have. Traceability: `UC-003`.

- **AC-FR015-01:**

  ```gherkin
  SCENARIO: Report
    GIVEN a folder with good, unchanged and unreadable files
    WHEN ingestion ends
    THEN processed, skipped and failed files are listed with reasons
  ```

### FR-016 — Knowledge graph storage

**Interface:** no

The system shall store the mechanical knowledge graph in a SQL database, with a schema mapped from the Catena-X ontology and extended for workshop concepts.

Priority: Must Have. Traceability: `UC-001`, `UC-003`.

- **AC-FR016-01:**

  ```gherkin
  SCENARIO: Graph schema
    GIVEN an empty database
    WHEN the graph schema is created
    THEN it represents the reused Catena-X concepts and the workshop concepts
  ```

### FR-017 — Extract graph facts with sources

**Interface:** no

WHEN ingestion processes a manual, the system shall extract entities and relations for specifications, procedures, symptoms and causes, and fault codes, and link each one to its file and page.

Priority: Must Have. Traceability: `UC-003`.

- **AC-FR017-01:**

  ```gherkin
  SCENARIO: Sourced facts
    GIVEN a manual with specifications, a procedure, a symptom with causes and a fault code
    WHEN ingestion processes it
    THEN each extracted entity and relation links to its file and page
  ```

### FR-018 — Reject invalid graph facts

**Interface:** no

IF an extracted entity or relation violates the graph schema or has no source page, THEN the system shall reject it and report it.

Priority: Must Have. Traceability: `UC-003`.

- **AC-FR018-01:**

  ```gherkin
  SCENARIO: Invalid fact
    GIVEN an extracted fact that breaks the schema or has no source page
    WHEN it is validated
    THEN it is rejected and reported
  ```

### FR-019 — Query graph facts for the motorcycle

**Interface:** no

WHEN a motorcycle is resolved, the system shall query the knowledge graph for facts about that motorcycle and their sources.

Priority: Must Have. Traceability: `UC-001`.

- **AC-FR019-01:**

  ```gherkin
  SCENARIO: Graph query
    GIVEN graph facts for a motorcycle
    WHEN a question about it is answered
    THEN only that motorcycle's facts are used, each with its source
  ```

### FR-020 — Provider-independent storage

**Interface:** no

The system shall access stored data only through a provider-independent interface, so the database provider can be chosen or replaced without changing domain logic.

Priority: Must Have. Traceability: `UC-001`, `UC-003`.

- **AC-FR020-01:**

  ```gherkin
  SCENARIO: Replaceable storage
    GIVEN two implementations of the storage interface
    WHEN the same contract tests run
    THEN both pass without changes to domain logic
  ```

### FR-021 — Configurable embeddings and quantization

**Interface:** no

The system shall select the embedding model and vector quantization by configuration and record both with the stored vectors.

Priority: Must Have. Traceability: `UC-001`, `UC-003`.

- **AC-FR021-01:**

  ```gherkin
  SCENARIO: Recorded settings
    GIVEN a configured embedding model and quantization
    WHEN ingestion stores vectors
    THEN both are recorded with the vectors
  ```

### FR-022 — Refuse a mismatched index

**Interface:** yes

IF the stored vectors were made with a different embedding model or quantization than the configured one, THEN the system shall refuse to search them and report the mismatch.

Priority: Must Have. Traceability: `UC-001`, `UC-003`.

- **AC-FR022-01:**

  ```gherkin
  SCENARIO: Index mismatch
    GIVEN vectors made with another model or quantization
    WHEN the mechanic asks a question
    THEN the system does not search them and says why
  ```

### FR-023 — Enter the provider keys

**Interface:** yes

The system shall use a built-in default provider key, and shall let the user enter, replace and remove a key of their own in the app, check it when it is saved, store it in Windows Credential Manager and use it instead of the default.

Priority: Must Have. Traceability: `UC-001`.

- **AC-FR023-01:**

  ```gherkin
  SCENARIO: Key entered
    GIVEN the installed app without a saved provider key
    WHEN the mechanic enters the key and saves it
    THEN it is stored in Windows Credential Manager
  ```

- **AC-FR023-02:**

  ```gherkin
  SCENARIO: Key rejected
    GIVEN a key the provider rejects
    WHEN the user saves it
    THEN it is not stored and the screen says so
  ```

- **AC-FR023-03:**

  ```gherkin
  SCENARIO: Key saved without a check
    GIVEN no internet, or a provider that does not answer
    WHEN the user saves a key
    THEN it is stored and marked as not checked
  ```

- **AC-FR023-04:**

  ```gherkin
  SCENARIO: Saved key
    GIVEN a stored key
    WHEN the user opens the settings
    THEN the key is not shown and can be replaced or removed
  ```

- **AC-FR023-05:**

  ```gherkin
  SCENARIO: Default key
    GIVEN the app from the owner's release build and no saved key
    WHEN the mechanic asks a question
    THEN the app uses its built-in key without asking for one
  ```

- **AC-FR023-06:**

  ```gherkin
  SCENARIO: The user's own key
    GIVEN the app with a built-in key
    WHEN the user saves a key and later removes it
    THEN the saved key is used while it exists, and the built-in key after it is removed
  ```

### FR-024 — Keep conversations

**Interface:** yes

The system shall keep conversations after the app closes, until the mechanic deletes them.

Priority: Should Have. Traceability: `UC-001`.

- **AC-FR024-01:**

  ```gherkin
  SCENARIO: Kept conversations
    GIVEN a conversation with a completed answer
    WHEN the app is closed and opened again
    THEN the conversation is listed with its questions, answers and citations
  ```

- **AC-FR024-02:**

  ```gherkin
  SCENARIO: Deleted conversation
    GIVEN two kept conversations
    WHEN the mechanic deletes one and confirms
    THEN only that one is removed, also after a restart
  ```

### FR-025 — Open the cited page

**Interface:** yes

WHEN the mechanic chooses to open a citation's page, the system shall show the cited manual at that page inside the app.

Priority: Should Have. Traceability: `UC-001`.

- **AC-FR025-01:**

  ```gherkin
  SCENARIO: Cited page
    GIVEN an answer with a citation and its manual on the laptop
    WHEN the mechanic opens the cited page
    THEN the manual is shown inside the app at that page
  ```

  ```gherkin
  SCENARIO: Manual file missing
    GIVEN an answer with a citation whose manual file is not on the laptop
    WHEN the mechanic opens the cited page
    THEN the system says the file is missing and to contact the project owner, and the cited passage stays visible
  ```

### FR-026 — Choose language and display

**Interface:** yes

The system shall let the mechanic choose the language (Spanish or English), light or dark mode, text size and spacing, and shall remember the choice.

Priority: Should Have. Traceability: `UC-001`, `UC-002`.

- **AC-FR026-01:**

  ```gherkin
  SCENARIO: English
    GIVEN the app in Spanish, its default
    WHEN the mechanic chooses English
    THEN screens, messages, new answers and new reports are in English
    AND cited passages stay in the language of the manual
  ```

- **AC-FR026-02:**

  ```gherkin
  SCENARIO: Display settings
    GIVEN a mode, text size and spacing chosen in the settings
    WHEN the app is closed and opened again
    THEN the choices still apply
  ```

## Quality requirements

Approved in `docs/PRODUCT.md`; each is checked in the Work Item named.

- Language and tone as in `docs/PRODUCT.md` (`FR-026`): WI-007, WI-017, WI-018, WI-019.
- Keyboard-only use, WCAG AA contrast in both modes and 200% zoom: WI-007, WI-018, WI-019.
- The user's provider keys are entered in the app and stored in Windows Credential Manager, and the owner's release build has a default key (`FR-023`): WI-007, WI-008, WI-018, WI-019.
- Cost per question and per ingested manual is measured and reported: WI-010, WI-017.
- The app shows the Catena-X CC-BY-4.0 attribution: WI-019.
- Every runtime dependency of the desktop app ships inside the Windows installer; the mechanic installs nothing else. WI-019.
- A follow-up question reuses the motorcycle of its conversation (`UC-001-ALT1`): WI-017.
- First checked part of the answer within 5 s and full answer within 30 s (95th percentile): WI-017.
- Every technical answer and its report carry the safety notice (`RSK-001`): WI-018, WI-019.
- Rendered content is sanitized and Tauri permissions are limited to what each window needs: WI-018.
- User input is never used as a file name: WI-019.

## Traceability

- FR-001 contains WI-001 through WI-006.
- WI-001 through WI-006 implement `AC-FR001-01` through `AC-FR001-06`, respectively.
- Each WI contains its own implementation tasks in [`TASKS.md`](./TASKS.md).
- Every task must identify exactly one parent WI.
- Every task must reference the acceptance-criteria ID it implements.
- No task may exist without a WI, and no initialization WI (WI-001 to WI-006) may exist without FR-001; each later WI names its parent requirement in `PLAN.md`.
