# Technical Discovery Specification Package

## Application: Ecta, Motorcycle Workshop Manual Assistant

- **Project Name**: Ecta Chatbot (rebuild)
- **Document Version**: `1.0.0`
- **Author**: gamug

---

## 1. Executive Summary & Vision

- **Problem Statement**: A motorcycle repair shop needs technical answers from about 20 GB of PDF manuals in many brands and models. Searching them by hand is slow. The current prototype is fragile: it can cite model-invented content, hides errors, shares state between users and loses scanned manuals.
- **Vision**: A desktop chat assistant, in Spanish by default and in English on request, that helps a mechanic solve any motorcycle repair or maintenance question. It identifies the motorcycle, retrieves facts from a mechanical knowledge graph and the supporting manual passages, and answers only from them, with file and page citations and a downloadable report.
- **Success Metrics**:
  - At least 95% correct brand-model resolution on a labelled set of 100 questions.
  - At least 90% of an evaluation set of 50 questions retrieves the correct page in the top 5.
  - 100% of technical statements trace to a cited manual page.
  - First checked part of the answer within 5 s and full answer within 30 s (95th percentile).
- **Personas**:
  - Mechanic (primary and only end user): needs torque values, clearances, procedures, fault codes and diagnostics quickly; pain is searching long manuals.
  - Administrator (the project owner, who maintains the laptop): loads and updates manuals; pain is not knowing which files failed.
- **User interface**: desktop app

---

## 2. Use Case Specifications

### Use Case `UC-001`: Answer a Technical Question

- **Primary Actor**: Mechanic
- **Secondary Actors**: LLM provider, embedding model, local database (knowledge graph, passages, vectors)
- **Preconditions**: The manuals for at least one motorcycle are indexed and loaded into the knowledge graph.
- **Triggers**: The mechanic sends a question in the chat.
- **Postconditions**: The question, the answer and its citations belong to that conversation only. Stored manual data is unchanged.

#### Basic Flow (Happy Path)
1. The mechanic asks a question naming a brand and model.
2. The system resolves it to a canonical catalog entry.
3. The system rewrites the question into technical search queries.
4. The system queries the knowledge graph and retrieves passages, both filtered to that motorcycle.
5. The system shows an answer in the chosen language, in checked parts, with file and page citations.
6. The system offers the answer as a downloadable report.

#### Alternate Flow `UC-001-ALT1`: Follow-up Question
1. At step 1, if the mechanic omits the motorcycle, the system reuses the one in use in the same conversation, until the mechanic names another.

#### Exception Flow `UC-001-EX1`: Ambiguous or Unknown Motorcycle
1. At step 2, if no single match is confident, the system shows candidates and asks the mechanic to choose.
2. If none of the candidates is right, or there is none, the system says it has no manual for that motorcycle and lists the covered ones.

#### Exception Flow `UC-001-EX2`: No Relevant Passage
1. At step 4, if nothing passes the relevance threshold, the system says the manuals do not cover it and gives no technical values.

#### Exception Flow `UC-001-EX3`: Service Failure
1. At any step, if a service fails after retries (including no internet connection), the system logs the cause and shows an error message that says what happened.

### Use Case `UC-002`: Discover Capabilities and Coverage

- **Primary Actor**: Mechanic
- **Preconditions**: The catalog is loaded.
- **Triggers**: The mechanic greets the assistant or asks what it covers.
- **Postconditions**: No stored data changes.

#### Basic Flow (Happy Path)
1. The mechanic greets the assistant.
2. The system presents its capabilities and the available brands and models.

#### Exception Flow `UC-002-EX1`: Off-topic Question
1. At step 1, if the question is not about motorcycles, the system politely declines and invites a motorcycle question.

### Use Case `UC-003`: Ingest Manuals

- **Primary Actor**: Administrator
- **Secondary Actors**: OCR engine, embedding model, LLM provider, local database
- **Preconditions**: PDF files are in a local source folder, organized by brand, copied from the master Google Drive folder.
- **Triggers**: The administrator runs the ingestion command.
- **Postconditions**: Each processed file has its passages, vectors and graph facts stored with file and page; failed files are listed with a reason.

#### Basic Flow (Happy Path)
1. The system finds new or changed files.
2. The system extracts text page by page, using OCR for pages without a text layer.
3. The system splits, embeds and stores each passage with brand, model, file and page.
4. The system extracts entities and relations into the knowledge graph, each linked to its source page.
5. The system reports processed, skipped and failed files.

#### Exception Flow `UC-003-EX1`: Unreadable File or Unknown Model
1. At step 2 or 3, the system records the file and reason, then continues with the next file.

---

## 3. Functional Requirements & User Stories

### Functional Requirements (EARS Syntax)

| Requirement ID | EARS Pattern | Statement | MoSCoW Priority | Traceability |
| :--- | :--- | :--- | :--- | :--- |
| `FR-002` | Event-Driven | WHEN a user names a motorcycle, the system shall resolve it to a canonical catalog entry. | Must Have | `UC-001` |
| `FR-003` | Unwanted | IF the match is ambiguous or below the confidence threshold, THEN the system shall ask the user to choose among candidates. | Must Have | `UC-001` |
| `FR-004` | Event-Driven | WHEN a motorcycle is resolved, the system shall retrieve passages only from its manuals and from general course material. | Must Have | `UC-001` |
| `FR-005` | Ubiquitous | The system shall base every technical statement on retrieved manual text and cite its file and page. | Must Have | `UC-001` |
| `FR-006` | Unwanted | IF no passage passes the relevance threshold, THEN the system shall state that the information was not found. | Must Have | `UC-001` |
| `FR-007` | State-Driven | WHILE an answer is being produced, the system shall show it in parts, each only after its citations are validated, show the current step, and let the mechanic stop it. | Should Have | `UC-001` |
| `FR-008` | State-Driven | WHILE a conversation is open, the system shall keep its context isolated from other conversations. | Must Have | `UC-001` |
| `FR-009` | Event-Driven | WHEN an answer is completed, the system shall offer it as a downloadable report. | Should Have | `UC-001` |
| `FR-010` | Event-Driven | WHEN a user greets or asks about coverage, the system shall list capabilities and available motorcycles. | Should Have | `UC-002` |
| `FR-011` | Unwanted | IF a question is unrelated to motorcycles, THEN the system shall politely decline it. | Must Have | `UC-002` |
| `FR-012` | Unwanted | IF an external service fails after retries, THEN the system shall log the cause and show an accurate error message. | Must Have | `UC-001` |
| `FR-013` | Event-Driven | WHEN ingestion runs, the system shall extract text per page and apply OCR to pages without a text layer. | Must Have | `UC-003` |
| `FR-014` | Ubiquitous | The system shall make ingestion idempotent and resumable, without duplicate passages. | Must Have | `UC-003` |
| `FR-015` | Event-Driven | WHEN ingestion ends, the system shall report processed, skipped and failed files with reasons. | Must Have | `UC-003` |
| `FR-016` | Ubiquitous | The system shall store the mechanical knowledge graph in a SQL database, with a schema mapped from the Catena-X ontology and extended for workshop concepts. | Must Have | `UC-001`, `UC-003` |
| `FR-017` | Event-Driven | WHEN ingestion processes a manual, the system shall extract entities and relations for specifications, procedures, symptoms and causes, and fault codes, and link each one to its file and page. | Must Have | `UC-003` |
| `FR-018` | Unwanted | IF an extracted entity or relation violates the graph schema or has no source page, THEN the system shall reject it and report it. | Must Have | `UC-003` |
| `FR-019` | Event-Driven | WHEN a motorcycle is resolved, the system shall query the knowledge graph for facts about that motorcycle and their sources. | Must Have | `UC-001` |
| `FR-020` | Ubiquitous | The system shall access stored data only through a provider-independent interface, so the database provider can be chosen or replaced without changing domain logic. | Must Have | `UC-001`, `UC-003` |
| `FR-021` | Ubiquitous | The system shall select the embedding model and vector quantization by configuration and record both with the stored vectors. | Must Have | `UC-001`, `UC-003` |
| `FR-022` | Unwanted | IF the stored vectors were made with a different embedding model or quantization than the configured one, THEN the system shall refuse to search them and report the mismatch. | Must Have | `UC-001`, `UC-003` |
| `FR-023` | Ubiquitous | The system shall use a built-in default provider key, and shall let the user enter, replace and remove a key of their own in the app, check it when it is saved, store it in Windows Credential Manager and use it instead of the default. | Must Have | `UC-001` |
| `FR-024` | Ubiquitous | The system shall keep conversations after the app closes, until the mechanic deletes them. | Should Have | `UC-001` |
| `FR-025` | Event-Driven | WHEN the mechanic chooses to open a citation's page, the system shall show the cited manual at that page inside the app. | Should Have | `UC-001` |
| `FR-026` | Ubiquitous | The system shall let the mechanic choose the language (Spanish or English), light or dark mode, text size and spacing, and shall remember the choice. | Should Have | `UC-001`, `UC-002` |

- **MVP Won't Have**: Mobile app, photo or voice input, fine-tuning, appointments or billing, web search for technical content, customer-facing access, user accounts, Linux installers, fully offline answers.

### Non-Functional Requirements

- **Grounding**: No model-knowledge "enrichment" of retrieved passages.
- **Security**: The owner's default LLM key is embedded only in the owner's release build; keys the user saves are in Windows Credential Manager; no key in Git, CI or a published file; user input never used as a file name; rendered content sanitized; Tauri permissions limited to what each window needs.
- **Reliability**: Timeouts and bounded retries on every external call.
- **Cost**: At most 3 LLM calls per question. No monthly budget is set for the MVP; the cost per question and per ingested manual is measured and reported.
- **Resource economy**: Index size on disk, ingestion time and query latency are measured on the laptop before the embedding model and quantization are chosen.
- **Portability**: Windows 11 for the MVP; code keeps paths portable so Linux can be added later.
- **Maintainability**: Typed code, hermetic tests, no network calls at import time.
- **Accessibility**: Usable with the keyboard alone, WCAG AA contrast in light and dark mode, and usable at 200% zoom.
- **Language and tone**: Neutral Spanish; fixed texts use "usted", and answers follow the mechanic's own "tú" or "usted"; answers are short and give the value or steps first.

### User Story `US-001`: Get a Cited Answer

- **Card**: As a mechanic, I want an answer from my motorcycle's manual with page references, so that I can trust and check it.
- **Priority**: Must Have
- **Traceability**: `FR-002`, `FR-004`, `FR-005`, `FR-007`, `FR-008`, `FR-019`, `FR-024`, `FR-025`
- **Interface**: `FR-005`, `FR-007`, `FR-008`, `FR-024`, `FR-025`

#### Acceptance Criteria (Given-When-Then)
```gherkin
SCENARIO: Cited answer
  GIVEN the Bajaj NS200 manual is indexed
  WHEN the mechanic asks for the NS200 valve clearance
  THEN the answer is shown in checked parts, in the chosen language
  AND each value cites a file and page

SCENARIO: Isolated conversations
  GIVEN two open conversations
  WHEN both have a question in progress
  THEN neither shows the other's text, context or downloads
```

### User Story `US-002`: Be Told When the System Cannot Answer

- **Card**: As a mechanic, I want clear clarification or "not found" messages, so that I never act on a guess.
- **Priority**: Must Have
- **Traceability**: `FR-003`, `FR-006`, `FR-011`, `FR-012`, `FR-022`
- **Interface**: `FR-003`, `FR-006`, `FR-011`, `FR-012`, `FR-022`

#### Acceptance Criteria (Given-When-Then)
```gherkin
SCENARIO: Ambiguous model
  GIVEN several catalog entries match "pulsar 200"
  WHEN the mechanic asks a question about it
  THEN the system lists the candidates and waits for a choice

SCENARIO: Not covered
  GIVEN no passage passes the threshold
  WHEN the mechanic asks a question
  THEN the system says it was not found and gives no values

SCENARIO: Index mismatch
  GIVEN vectors made with another embedding model
  WHEN the mechanic asks a question
  THEN the system does not search them and says why
```

### User Story `US-003`: See Coverage and Keep the Report

- **Card**: As a mechanic, I want to see covered motorcycles and download answers, so that I can use them at the workbench.
- **Priority**: Should Have
- **Traceability**: `FR-009`, `FR-010`
- **Interface**: `FR-009`, `FR-010`

#### Acceptance Criteria (Given-When-Then)
```gherkin
SCENARIO: Coverage and download
  GIVEN a loaded catalog
  WHEN the mechanic greets the assistant and later completes a question
  THEN covered brands and models are listed
  AND the answer can be downloaded as a report
```

### User Story `US-004`: Load Manuals Reliably

- **Card**: As an administrator, I want resumable ingestion with a failure report and a compact index, so that no manual is silently lost and the laptop's disk is enough.
- **Priority**: Must Have
- **Traceability**: `FR-013`, `FR-014`, `FR-015`, `FR-016`, `FR-017`, `FR-018`, `FR-020`, `FR-021`
- **Interface**: none

#### Acceptance Criteria (Given-When-Then)
```gherkin
SCENARIO: Scanned manual
  GIVEN a PDF without a text layer
  WHEN ingestion runs
  THEN its pages are read with OCR and cite the true page number

SCENARIO: Rerun
  GIVEN ingestion already completed
  WHEN it runs again on the same files
  THEN no passage is added or duplicated

SCENARIO: Recorded index settings
  GIVEN a configured embedding model and quantization
  WHEN ingestion stores vectors
  THEN both are recorded with them
```

---

## 4. Technology Stack Selection & MCDM Matrix

### Multi-Criteria Decision-Making (MCDM) Evaluation

Agent design:

| Evaluation Criteria | Weight (1-5) | Option A: Deterministic pipeline | Option B: Current multi-agent orchestration |
| :--- | :---: | :---: | :---: |
| **Predictability and testability** | 5 | 5 | 2 |
| **Latency and cost** | 4 | 5 | 2 |
| **Flexibility** | 2 | 3 | 5 |
| **Fit with a Rust codebase** | 2 | 5 | 2 |
| **Weighted Score Total** | -- | **61** | **32** |

**Decision**: Option A, the deterministic pipeline.

Frontend:

| Evaluation Criteria | Weight (1-5) | Option A: Svelte with TypeScript | Option B: Leptos | Option C: React with TypeScript |
| :--- | :---: | :---: | :---: | :---: |
| **Chat, markdown and streaming components** | 5 | 4 | 2 | 5 |
| **LLM coding proficiency** | 4 | 4 | 2 | 5 |
| **Simplicity and bundle size** | 3 | 5 | 4 | 3 |
| **One language with the core** | 2 | 2 | 5 | 2 |
| **Weighted Score Total** | -- | **55** | **40** | **58** |

**Decision**: Svelte with TypeScript, chosen by the owner. React scores slightly higher on components and coding support; Svelte is preferred for less boilerplate and a smaller bundle.

#### Selected Stack

Rust, Tauri, Svelte and TypeScript are the owner's decisions. Check each library's maintenance, license and Windows support during the first sprint before adopting it.

- **Desktop shell**: Tauri 2.
- **Frontend**: Svelte with TypeScript, built with Vite.
- **Core**: Rust on `tokio`, with `serde` typed structures; a deterministic pipeline in its own crate, independent of Tauri.
- **LLM**: a cloud model through an OpenAI-compatible HTTP client (`reqwest`), provider and model set by configuration.
- **Embeddings**: behind a trait; candidates are small and larger multilingual models run locally, and Amazon Titan Text Embeddings V2 through `aws-sdk-bedrockruntime`.
- **Data storage**: SQLite on the laptop through `sqlx`, behind repository and vector-search traits.
- **Ingestion**: a Rust command-line tool; `pdfium-render` for PDF text, Tesseract for OCR (Spanish and English), `text-splitter` for chunking.
- **Progress**: `indicatif` for long processes.
- **DevOps / hosting**: a Windows installer built by Tauri; database, index and app all on one laptop; no backend server.

---

## 5. Architecture Decision Records (ADRs)

### `adr-001`: Deterministic Pipeline Instead of Nested Agents

- **Context**: Each question passes through an orchestrator, several sub-agents and one LLM call per retrieved chunk. Data moves between steps as free text and file paths.
- **Decision**: Code controls the flow: classify and extract, resolve model, rewrite, retrieve, answer. LLM outputs are typed.
- **Consequences (Positive)**: Testable steps, fewer calls, predictable routing.
- **Consequences (Trade-offs)**: New conversation paths need code. Mitigated by one typed intent classifier.
- **Traceability**: `FR-002`, `FR-005`, `FR-011`, `UC-001`

### `adr-002`: Answer Only From Retrieved Manual Text

- **Context**: The legacy code asks the model to add its own knowledge to each passage before answering.
- **Decision**: Remove enrichment. Pass original passages and validate every citation against them.
- **Consequences (Positive)**: Verifiable answers and lower cost.
- **Consequences (Trade-offs)**: Shorter answers when manuals are thin. Mitigated by saying so explicitly.
- **Traceability**: `FR-005`, `FR-006`

### `adr-003`: Curated Versioned Catalog as the Source of Truth

- **Context**: The catalog is derived from file names with long regular expressions and splits "brand-model" on the first hyphen, which breaks `can-am`.
- **Decision**: Store brand and model as separate fields with aliases, in a validated and versioned catalog.
- **Consequences (Positive)**: Reliable filtering and correctable entries.
- **Consequences (Trade-offs)**: Needs a one-time review of 811 manual entries. Mitigated by generating a draft from the current `brand.json`.
- **Traceability**: `FR-002`, `FR-003`, `FR-004`

### `adr-004`: Knowledge Graph in a SQL Database Based on the Catena-X Ontology

- **Context**: Mechanical facts such as parts, faults, causes and specifications are relations that passage search alone does not capture. The owner plans to serve them from a knowledge graph in SQL, using `eclipse-tractusx/sldt-ontology-model` as the mechanical model.
- **Decision**: Model the graph as node and edge tables. Reuse the relevant Catena-X vehicle, bill-of-material and reliability concepts, add workshop concepts in a project namespace, and populate it from the manuals.
- **Consequences (Positive)**: No graph server, and structured queries with a source for every fact.
- **Consequences (Trade-offs)**: The ontology is a schema without motorcycle data, so extraction and validation must be built. Queries are fixed, parameterized SQL (recursive CTEs for part hierarchies). The ontologies are CC-BY-4.0, so the app must attribute them.
- **Traceability**: `FR-016`, `FR-017`, `FR-018`, `FR-019`

### `adr-005`: SQLite Behind Provider-Independent Storage Traits

- **Context**: Graph, passages and vectors all need storage on one laptop with no server, and the provider may change later.
- **Decision**: Domain code depends on repository and vector-search traits. SQLite is the first adapter, with its own migrations, accessed through `sqlx`.
- **Consequences (Positive)**: One local file, nothing to administer, and the domain is testable with fakes.
- **Consequences (Trade-offs)**: SQL dialects and vector support differ between providers, so a trait cannot hide all of it. Mitigated by one contract test suite that every adapter must pass.
- **Traceability**: `FR-014`, `FR-016`, `FR-020`

### `adr-006`: Rust, Tauri and Svelte Instead of Python and Streamlit

- **Context**: The legacy application is Python with a Streamlit web page. The owner chose to rebuild it as a desktop application.
- **Decision**: Build a Cargo workspace with a domain crate, provider adapters, an ingestion tool and a Tauri 2 desktop app. The frontend is Svelte with TypeScript and talks to the core through Tauri commands and events.
- **Consequences (Positive)**: Static types on both sides, native Windows installer and mature chat interface components.
- **Consequences (Trade-offs)**: No legacy code is reused directly, there are two languages and toolchains, and Rust LLM and document libraries are less mature than Python's. Mitigated by early spikes on PDF text, OCR and LLM streaming.
- **Traceability**: `FR-007`, `FR-013`, `FR-020`

### `adr-007`: Everything Runs on One Laptop With a Cloud LLM

- **Context**: The only users are the workshop's mechanics, and a server or cloud hosting is not wanted for the MVP.
- **Decision**: The app, database, index and ingestion tool run on one Windows laptop, with no backend. The LLM is a cloud service. Provider keys are held in Windows Credential Manager, never in the installer or in Git.
- **Consequences (Positive)**: No hosting cost or server to maintain, and manuals stay on the laptop except for the data listed in `adr-009`.
- **Consequences (Trade-offs)**: Answers need internet access, one disk holds all data, and keys live on the laptop. Mitigated by clear offline errors, a backup copy of the database and keys restricted to the models used.
- **Traceability**: `FR-012`, `FR-020`, `UC-001`

### `adr-008`: Choose the Embedding Model and Quantization by Measurement

- **Context**: Vectors for about 20 GB of manuals must fit and be searched on a laptop. Cost in disk, compute and money matters, and the legacy system uses Titan embeddings with Amazon S3 Vectors.
- **Decision**: Compare a small local multilingual model, a larger local one and Titan V2 on a pilot subset, each with full-precision, 8-bit and binary vectors. Choose the cheapest combination that meets the top-5 retrieval target, preferring local. If no local storage option meets it, ask the owner to approve returning to Amazon S3 Vectors search.
- **Consequences (Positive)**: The choice rests on measured retrieval quality, disk size and speed.
- **Consequences (Trade-offs)**: An evaluation set and harness are needed before full ingestion, and falling back to S3 Vectors adds a cloud dependency. Mitigated by the embedding and vector-search traits.
- **Traceability**: `FR-021`, `FR-022`, `FR-004`

### `adr-009`: Data Sent to Outside Services

- **Context**: Cloud models receive text from the workshop, so what leaves the laptop must be explicit.
- **Decision**: The LLM provider receives the mechanic's question, the conversation turns needed for context, retrieved passages and graph facts, and, during ingestion, manual page text for extraction. Amazon Bedrock receives passage and query text while Titan is evaluated or selected. No service receives the user's name, email or project details.
- **Consequences (Positive)**: A fixed, reviewable list of outgoing data.
- **Consequences (Trade-offs)**: Manual text reaches third parties, which depends on usage rights. Mitigated by confirming rights and provider data-retention terms before bulk ingestion.
- **Traceability**: `FR-005`, `FR-017`, `FR-021`

### `adr-010`: `indicatif` for Long-Process Progress

- **Context**: Ingestion, graph extraction and embedding evaluation can run for hours and must show progress.
- **Decision**: Use `indicatif` in a shared progress helper, with plain periodic lines when the output is not a terminal.
- **Consequences (Positive)**: Consistent progress bars with little code.
- **Consequences (Trade-offs)**: One more dependency. Mitigated by keeping it behind the helper.
- **Traceability**: `FR-014`, `FR-015`

---

## 6. Development Environment Setup

- **Target platforms**: Windows 11.
- **Source hosting**: GitHub, the public repository `gamug/motorcycle-assistant`, initialized from `gamug/sdd-template` v2.0.1.
- **Runtimes and version managers**: Stable Rust pinned in `rust-toolchain.toml` with `Cargo.lock` committed; Node LTS pinned in `.nvmrc` with `package-lock.json` committed; Python through `uv` only to run the SDD validation scripts.
- **Environment isolation**: Host-based, because a desktop app needs the native toolkit; Tauri prerequisites, PDFium and Tesseract are documented.
- **Local services**: none; tests use temporary databases and fakes for the LLM and embeddings.
- **Long processes**: Ingestion, graph extraction and embedding evaluation, with `indicatif` progress and resumable checkpoints.
- **Editor configuration**: Template `.editorconfig`, `rust-analyzer`, the Tauri and Svelte extensions.
- **Configuration variables**: `.env.example` for development with `AGENT_NAME`, `LANGUAGE`, `LLM_API_KEY`, `LLM_MODEL`, `LLM_URL`, `LLM_TEMPERATURE`, `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY`, `AWS_REGION`, `DATABASE_URL`, `EMBEDDINGS_PROVIDER`, `EMBEDDINGS_MODEL`, `EMBED_DIMENSIONS`, `VECTOR_QUANTIZATION`, `CHUNK_SIZE`, `CHUNK_OVERLAP`, `TESSERACT_PATH`, `MANUALS_DIR`, `MANUALS_SOURCE_URL`; values in `.env`, outside Git. The installed app uses its settings, Windows Credential Manager and its built-in default key, and reads no `.env`.
- **Code quality**: `rustfmt`, `clippy` with warnings as errors, `cargo-audit`, Prettier, ESLint and `svelte-check`.
- **Verification command**: `cargo test --workspace`

---

## 7. Risk Assessment & MVP Roadmap

### Risk Matrix

| Risk ID | Description | Impact | Probability | Score | Mitigation Plan |
| :--- | :--- | :---: | :---: | :---: | :--- |
| `RSK-001` | A wrong value (torque, clearance) causes damage or injury. | High (3) | Medium (2) | **6** | Grounded answers only, citation checks, evaluation set, safety notice. |
| `RSK-002` | OCR misreads numbers and tables. | High (3) | High (3) | **9** | Flag OCR passages, measure on samples, link to the source page. |
| `RSK-003` | Wrong or missing model metadata hides or mixes manuals. | High (3) | High (3) | **9** | Curated catalog and ingestion validation. |
| `RSK-004` | Ingesting 20 GB is slow and costly. | Medium (2) | High (3) | **6** | Pilot subset first, content hashes, checkpoints, cost estimate before the full run. |
| `RSK-005` | Manuals may not be licensed for this use, including sending their text to cloud models. | High (3) | Medium (2) | **6** | Confirm usage rights and provider terms before bulk ingestion; keep manuals and their links out of the public repository. |
| `RSK-006` | Automatic extraction produces wrong graph facts. | High (3) | High (3) | **9** | Schema validation, source link per fact, reviewed sample before release. |
| `RSK-007` | The automotive manufacturing ontology fits motorcycle repair poorly. | Medium (2) | High (3) | **6** | Pilot on one model; keep a small mapped subset and extend it. |
| `RSK-008` | No local embedding model and quantization meets the retrieval target on the laptop. | Medium (2) | Medium (2) | **4** | Evaluate early; fall back to Titan or S3 Vectors with the owner's approval. |
| `RSK-009` | Provider keys or data on the laptop are exposed or lost. | High (3) | Low (1) | **3** | Saved keys in Windows Credential Manager with restricted permissions; index and graph rebuilt from the manuals; loss of conversations accepted. |
| `RSK-010` | Rust libraries for PDF, OCR, local embeddings or LLM streaming fall short. | Medium (2) | Medium (2) | **4** | Spike them in the first sprint. |
| `RSK-011` | Covering every kind of repair question at once dilutes extraction quality. | Medium (2) | High (3) | **6** | Passages answer any question; validate the graph one fact type at a time, starting with specifications. |
| `RSK-012` | The built-in key is extracted from the app and spent, or DeepSeek restricts the account. | High (3) | Medium (2) | **6** | Accepted by the owner. Small prepaid balance, private distribution, revocable key; the user can save another key. |

### Phased Roadmap

- **MVP**:
  - Sprint 1: Cargo and Svelte workspace, typed configuration, storage traits, library spikes, catalog, evaluation set.
  - Sprint 2: ingestion rebuild on a pilot subset.
  - Sprint 3: embedding and quantization evaluation on the pilot (disk size, ingestion time, query latency, top-5 accuracy), ending in the owner's choice.
  - Sprint 4: knowledge graph schema and extraction pilot for one model, one fact type at a time: specifications, procedures, symptom to cause, fault codes.
  - Sprint 5: graph and passage retrieval with the grounded answer pipeline.
  - Sprint 6: Tauri chat interface, conversations, reports, error handling, Windows installer.
- **Next phases**: mobile app, full corpus ingestion, Linux installers, authentication, feedback capture, photo input.

---

## 8. Governance & Workflow

- **Version control**: Integration branch `master`, no direct commits, 2 review rounds per pull request; unrelated work goes to its own branch and pull request.
- **Commits**: Conventional Commits with the template's `[FR][WI][TASK]` suffix, enforced by `cocogitto`, plus `gitleaks`. Commit messages end with `Co-Authored-By: Claude Sonnet 5.6 <noreply@anthropic.com>` and pull request descriptions end with `🤖 Generated with [Claude Code](https://claude.com/claude-code)`.
- **CI**: In `.github/workflows/validators.yml`: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace`, `cargo audit`, frontend format, lint, type check and tests, `gitleaks`, `python scripts/validate_sdd.py tracking`, `python scripts/validate_sdd.py design`.
- **Tool configuration**: Workspace `Cargo.toml`, `clippy.toml`, `rustfmt.toml`, `tauri.conf.json`, `package.json`, `tsconfig.json`; Rust unit tests beside the code, integration tests in each crate's `tests/`, frontend tests beside the components; fixtures built from invented data.
- **Coding agent**: Claude Code, `CLAUDE.md`, tracked, referencing `.sdd/constitution.md` and `.sdd/SPEC.md`.
- **Agent limits**: Ask before adding services or heavy dependencies, changing the database schema or provider, or running paid bulk ingestion.
- **Naming**: "Ecta" (assistant), "manual", "passage", "catalog", "brand", "model", "knowledge graph".
- **Governance**: Constitution `2.0.0`, ratified on approval, changes in `.sdd/CHANGELOG.md`.

---

## Appendix A. Legacy System Reference

Extracted from `gamug/Chatbot-Taller-Motos` by reading its code; nothing was run.

### Current flow
`app.py` (Streamlit) → orchestrator → brand-model agent (`difflib` match, DuckDuckGo fallback) → query rewrite (3 versions) → S3 Vectors search (top 3 each, deduplicated) → LLM enrichment per chunk → answer agent → HTML file. Ingestion: `process_db.py` → PyMuPDF → splitter → Titan embeddings → S3 Vectors, with a JSON copy in `output/`.

### Data
- About 20 GB of PDFs in `input/`, in folders by brand (not in Git). The master copy is a private Google Drive folder; its link is kept in `MANUALS_SOURCE_URL` in the local `.env`.
- `brand.json`: 811 manual entries, 676 distinct motorcycle keys, 26 brand values (one is `000 cursos basicos`, general courses), 17 entries without a model.
- Passage metadata: `file`, `text`, `page`, `chunk`, `type`, `brand`, `model`.
- The S3 Vectors index is retired. Passages are re-ingested from the PDFs rather than migrated, because of the defects below.

### Knowledge graph source
Repository: https://github.com/eclipse-tractusx/sldt-ontology-model (checked at commit `511c8f6`). It holds OWL ontologies in Turtle for Catena-X automotive data: merged in `ontology.ttl`, per domain in `ontology/`. Ontologies are published under CC-BY-4.0 (attribution required); code is Apache-2.0.

It is a model, not a mechanical database: it has no motorcycle facts, and a text search found no torque, clearance, procedure or symptom terms.

| Reuse from the ontology | Concepts |
| :--- | :--- |
| Vehicle | `Vehicle`, `Part`, `hasPart`, `hasSubpart` |
| Reliability | `Diagnosis`, `DiagnosticTroubleCode`, `ErrorCause`, `possibleCause`, `analysedPart` |
| Bill of material | `BillOfMaterial`, `component`, `quantity` (only if parts lists are ingested) |

Proposed project extensions: `MotorcycleModel`, `Manual`, `SourcePage`, `Symptom`, `Procedure`, `Step`, `Specification` (value, unit), `Tool`.

### Defects the rebuild must not repeat

| Area | Problem |
| :--- | :--- |
| Off-topic path | `answer_agent` uses `result` before assigning it, so it raises an error. |
| Errors | `app.py` turns every exception into "Estoy ocupado..." and logs nothing. |
| Routing | A non-existent chunk path is treated as a greeting. |
| Concurrency | One global agent, callback and download queue are shared by all sessions. |
| Grounding | Enrichment adds model knowledge to manual text. |
| Retrieval | No relevance threshold; distances are discarded. |
| Embeddings | Queries hardcode the model and omit dimensions; ingestion reads both from configuration. |
| OCR | Scanned PDFs yield empty text without an error, so OCR never runs for them. |
| OCR | Language string is malformed (`'"spa+eng'`); page numbers count images, not pages. |
| Ingestion | Random vector keys duplicate passages on reruns. |
| Ingestion | Deleting `manual` from the shared catalog entry breaks a second file with the same name. |
| Maintenance | `clean_vectors` deletes only the first listed batch. |
| Portability | Paths are split on backslashes (Windows only). |
| Catalog | A missing comma merges two regex patterns; hyphenated brands are split wrongly. |
| Files | The raw question becomes the report file name. |
| Interface | One download button labels the HTML report as PDF. |
| Configuration | `LLM_TEMPERATURE` is read but never used; clients are created at import time. |
| Dead code | `extract_moto_models` uses a prompt that does not exist. |
| Project | No tests or CI; `README.md` partly contradicts the code; `requirements.txt` omits direct imports. |

### Worth reusing
The Python code is not reused; port the ideas into Rust. Catalog data in `brand.json`, brand regexes as a draft generator, exponential backoff, parallel embedding, image preprocessing for OCR, the report HTML style, and the Spanish greeting in `temp/agent_description.md` (check its claims of coverage against the real catalog).

---

## 9. Approval

- **Approved by**: gamug
- **First approved on**: 2026-12-29
- **Approved on**: 2026-12-29
- **Approved content**: sha256:a6821467e00eb147e1b8ee7cbb6d2213935c9d603a7e0b0042e5d04051bdb2b8

## Configuration Decisions

Source is `PRODUCT.md § <section>` (an existing heading, or its number, with no
subsections and whose text contains the value) or `user, YYYY-MM-DD` for
values the user decided or confirmed. Lists and maps are recorded as compact JSON; escape `|` as `\|`.

| Key | Value | Source |
| :--- | :--- | :--- |
| `agent.destructive_history_boundary` | {"rule":"ask the user before any reset, checkout over changes, force-push or branch deletion"} | user, 2026-12-29 |
| `agent.init_command_if_missing` | /init | user, 2026-12-29 |
| `agent.instruction_file` | CLAUDE.md | PRODUCT.md § Governance & Workflow |
| `agent.leave_on_pr_branch` | yes | user, 2026-12-29 |
| `agent.must_exist` | true | user, 2026-12-29 |
| `agent.must_reference` | [".sdd/constitution.md",".sdd/SPEC.md"] | PRODUCT.md § Governance & Workflow |
| `agent.scope_expansion_requires_approval` | ["new services or heavy dependencies","database schema or provider changes","paid bulk ingestion"] | user, 2026-12-29 |
| `agent.tracked` | true | user, 2026-12-29 |
| `agents.enabled` | true | user, 2026-12-29 |
| `agents.tiers.cheap` | claude-haiku-5-5 | user, 2026-12-29 |
| `agents.tiers.medium` | claude-sonnet-5-6 | user, 2026-12-29 |
| `agents.tiers.strong` | claude-opus-5-6 | user, 2026-12-29 |
| `code_git.commit_trailer` | Co-Authored-By: Claude Sonnet 5.6 <noreply@anthropic.com> | PRODUCT.md § Governance & Workflow |
| `code_git.direct_commits_to_integration_branch` | no | user, 2026-12-29 |
| `code_git.pr_trailer` | 🤖 Generated with [Claude Code](https://claude.com/claude-code) | PRODUCT.md § Governance & Workflow |
| `code_git.unrelated_work_on_inflight_pr` | goes to its own branch and pull request | user, 2026-12-29 |
| `commands.ci_test` | cargo test --workspace --locked && npm --prefix app test | user, 2026-12-29 |
| `commands.dependency_install` | cargo fetch --locked && npm --prefix app ci | user, 2026-12-29 |
| `commands.format_check` | cargo fmt --check && npm --prefix app run format:check | user, 2026-12-29 |
| `commands.lint` | cargo clippy --all-targets -- -D warnings && npm --prefix app run lint | user, 2026-12-29 |
| `commands.pre_commit` | bash scripts/check.sh | user, 2026-12-29 |
| `commands.test` | cargo test --workspace && npm --prefix app test | user, 2026-12-29 |
| `commands.type_check` | cargo check --workspace --all-targets && npm --prefix app run check | user, 2026-12-29 |
| `domain_sections` | [{"title":"Grounding and citations","rules":["Every technical value and statement comes from retrieved manual text or from graph facts linked to it; no model-knowledge enrichment.","Every citation gives file and page and is validated against the retrieved passages before the answer is shown.","When no passage passes the relevance threshold, the answer says the information was not found and gives no technical values."]},{"title":"Motorcycle catalog","rules":["Brand and model are separate fields with aliases, in a validated and versioned catalog that is the source of truth.","An ambiguous or low-confidence match asks the mechanic to choose among candidates."]},{"title":"Retrieval and embeddings","rules":["Retrieval is limited to the resolved motorcycle and general course material, and applies a relevance threshold.","The embedding model and quantization are recorded with the stored vectors; a mismatch with the configuration refuses the search and reports it."]},{"title":"Knowledge graph","rules":["Every entity and relation passes the graph schema and has a source file and page; rejected ones are reported.","Each fact type (specifications, procedures, symptoms and causes, fault codes) is reviewed on a sample before release."]},{"title":"Manual ingestion","rules":["Ingestion is idempotent and resumable and never duplicates passages.","Every processed, skipped and failed file is reported with its reason.","Text read with OCR is flagged."]},{"title":"Privacy and manual rights","rules":["Only the data listed in adr-009 leaves the laptop.","Manuals, provider keys and links to the manuals are never committed to Git."]},{"title":"Evaluation","rules":["Changes to retrieval, models or prompts are measured against the evaluation set before merge."]}] | user, 2026-12-29 |
| `governance.amendment_log_source` | .sdd/CHANGELOG.md | PRODUCT.md § Governance & Workflow |
| `governance.last_amended` | 2026-12-29 | user, 2026-12-29 |
| `governance.ratified` | 2026-12-29 | user, 2026-12-29 |
| `governance.version` | 2.0.0 | user, 2026-12-29 |
| `known_constraints` | ["Windows 11 only for the MVP.","App, database, index and ingestion run on one laptop with no backend server; answers need internet access for the cloud LLM.","Provider keys the user saves are held in Windows Credential Manager. No provider key is ever in Git, CI, a published file or a log.","Only the owner's release build of the desktop app contains the owner's default LLM key, read at build time from the Git-ignored .env. This is the one exception to the rules that secrets are not hardcoded and do not appear in cache or build files.","The repository is public: manuals and links to them are never committed.","At most 3 LLM calls per question; no monthly budget is set for the MVP.","Usage rights of the manuals and provider terms are confirmed before bulk ingestion.","The Catena-X ontologies (CC-BY-4.0) are attributed in the app.","Every runtime dependency of the desktop app ships inside the Windows installer; the mechanic installs nothing else."] | user, 2026-12-29 |
| `long_running.progress_library` | indicatif | PRODUCT.md § Development Environment Setup |
| `naming.mappings` | {"assistant":"Ecta","source document":"manual","retrieved text unit":"passage","motorcycle list":"catalog","maker":"brand","motorcycle model":"model","fact store":"knowledge graph"} | user, 2026-12-29 |
| `project.excluded_components` | ["backend server","cloud hosting","mobile app","user accounts"] | user, 2026-12-29 |
| `project.integration_branch` | master | PRODUCT.md § Governance & Workflow |
| `project.kind` | local desktop application with a command-line ingestion tool | user, 2026-12-29 |
| `project.name` | Ecta Chatbot (rebuild) | user, 2026-12-29 |
| `project.source_dir` | crates | user, 2026-12-29 |
| `project.tests_dir` | crates/*/tests | user, 2026-12-29 |
| `project_structure.config` | {"rust_workspace":"Cargo.toml","clippy":"clippy.toml","rustfmt":"rustfmt.toml","tauri":"tauri.conf.json","frontend":"app/package.json","typescript":"app/tsconfig.json"} | user, 2026-12-29 |
| `project_structure.tests` | {"rust_unit":"beside the code","rust_integration":"each crate's tests/ folder","frontend":"beside the components in app/","fixtures":"built from invented data; temporary databases and fakes for the LLM and embeddings"} | user, 2026-12-29 |
| `quality.ci_file` | .github/workflows/validators.yml | PRODUCT.md § Governance & Workflow |
| `quality.ci_gate_order` | ["cargo fmt --check","cargo clippy --all-targets -- -D warnings","cargo test --workspace --locked","cargo audit","npm --prefix app run format:check","npm --prefix app run lint","npm --prefix app run check","npm --prefix app test","gitleaks detect","python scripts/validate_sdd.py tracking","python scripts/validate_sdd.py design"] | user, 2026-12-29 |
| `quality.commit_hook` | cocogitto | PRODUCT.md § Governance & Workflow |
| `quality.secret_scanner` | gitleaks | PRODUCT.md § Governance & Workflow |
| `review.min_rounds` | 2 | PRODUCT.md § Governance & Workflow |
| `runtime.dependency_manifest` | Cargo.toml | PRODUCT.md § Governance & Workflow |
| `runtime.language` | Rust | PRODUCT.md § Development Environment Setup |
| `runtime.lockfile` | Cargo.lock | PRODUCT.md § Development Environment Setup |
| `runtime.package_manager` | cargo | user, 2026-12-29 |
| `runtime.version` | 1.100.1 | user, 2026-12-29 |
| `ui.has_interface` | true | user, 2026-12-29 |
| `ui.kinds` | ["desktop app"] | PRODUCT.md § Executive Summary & Vision |
