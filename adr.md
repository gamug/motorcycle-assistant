# Architecture Decision Records (ADRs)

Live ADR log. Rules: the constitution's Architecture decisions section. Discovery snapshot: `docs/PRODUCT.md` § 5.

### `adr-001`: Deterministic Pipeline Instead of Nested Agents

- **Status**: Accepted
- **Proposed on**: 2026-12-29
- **Approved by**: gamug
- **Approved on**: 2026-12-29
- **Rejected by**: N/A
- **Rejected on**: N/A
- **Rejection reason**: N/A
- **Deprecated by**: N/A
- **Deprecated on**: N/A
- **Deprecation reason**: N/A
- **Supersedes**: N/A
- **Superseded By**: N/A
- **Context**: Each question passes through an orchestrator, several sub-agents and one LLM call per retrieved chunk. Data moves between steps as free text and file paths.
- **Decision Drivers**: N/A
- **Considered Options**: N/A
- **Decision**: Code controls the flow: classify and extract, resolve model, rewrite, retrieve, answer. LLM outputs are typed.
- **Consequences (Positive)**: Testable steps, fewer calls, predictable routing.
- **Consequences (Trade-offs)**: New conversation paths need code. Mitigated by one typed intent classifier.
- **Mitigation**: N/A
- **Rejected Options**: N/A
- **Traceability**: `FR-002`, `FR-005`, `FR-011`, `UC-001`
- **External Docs**: N/A

### `adr-002`: Answer Only From Retrieved Manual Text

- **Status**: Accepted
- **Proposed on**: 2026-12-29
- **Approved by**: gamug
- **Approved on**: 2026-12-29
- **Rejected by**: N/A
- **Rejected on**: N/A
- **Rejection reason**: N/A
- **Deprecated by**: N/A
- **Deprecated on**: N/A
- **Deprecation reason**: N/A
- **Supersedes**: N/A
- **Superseded By**: N/A
- **Context**: The legacy code asks the model to add its own knowledge to each passage before answering.
- **Decision Drivers**: N/A
- **Considered Options**: N/A
- **Decision**: Remove enrichment. Pass original passages and validate every citation against them.
- **Consequences (Positive)**: Verifiable answers and lower cost.
- **Consequences (Trade-offs)**: Shorter answers when manuals are thin. Mitigated by saying so explicitly.
- **Mitigation**: N/A
- **Rejected Options**: N/A
- **Traceability**: `FR-005`, `FR-006`
- **External Docs**: N/A

### `adr-003`: Curated Versioned Catalog as the Source of Truth

- **Status**: Accepted
- **Proposed on**: 2026-12-29
- **Approved by**: gamug
- **Approved on**: 2026-12-29
- **Rejected by**: N/A
- **Rejected on**: N/A
- **Rejection reason**: N/A
- **Deprecated by**: N/A
- **Deprecated on**: N/A
- **Deprecation reason**: N/A
- **Supersedes**: N/A
- **Superseded By**: N/A
- **Context**: The catalog is derived from file names with long regular expressions and splits "brand-model" on the first hyphen, which breaks `can-am`.
- **Decision Drivers**: N/A
- **Considered Options**: N/A
- **Decision**: Store brand and model as separate fields with aliases, in a validated and versioned catalog.
- **Consequences (Positive)**: Reliable filtering and correctable entries.
- **Consequences (Trade-offs)**: Needs a one-time review of 811 manual entries. Mitigated by generating a draft from the current `brand.json`.
- **Mitigation**: N/A
- **Rejected Options**: N/A
- **Traceability**: `FR-002`, `FR-003`, `FR-004`
- **External Docs**: N/A

### `adr-004`: Knowledge Graph in a SQL Database Based on the Catena-X Ontology

- **Status**: Accepted
- **Proposed on**: 2026-12-29
- **Approved by**: gamug
- **Approved on**: 2026-12-29
- **Rejected by**: N/A
- **Rejected on**: N/A
- **Rejection reason**: N/A
- **Deprecated by**: N/A
- **Deprecated on**: N/A
- **Deprecation reason**: N/A
- **Supersedes**: N/A
- **Superseded By**: N/A
- **Context**: Mechanical facts such as parts, faults, causes and specifications are relations that passage search alone does not capture. The owner plans to serve them from a knowledge graph in SQL, using `eclipse-tractusx/sldt-ontology-model` as the mechanical model.
- **Decision Drivers**: N/A
- **Considered Options**: N/A
- **Decision**: Model the graph as node and edge tables. Reuse the relevant Catena-X vehicle, bill-of-material and reliability concepts, add workshop concepts in a project namespace, and populate it from the manuals.
- **Consequences (Positive)**: No graph server, and structured queries with a source for every fact.
- **Consequences (Trade-offs)**: The ontology is a schema without motorcycle data, so extraction and validation must be built. Queries are fixed, parameterized SQL (recursive CTEs for part hierarchies). The ontologies are CC-BY-4.0, so the app must attribute them.
- **Mitigation**: N/A
- **Rejected Options**: N/A
- **Traceability**: `FR-016`, `FR-017`, `FR-018`, `FR-019`
- **External Docs**: N/A

### `adr-005`: SQLite Behind Provider-Independent Storage Traits

- **Status**: Accepted
- **Proposed on**: 2026-12-29
- **Approved by**: gamug
- **Approved on**: 2026-12-29
- **Rejected by**: N/A
- **Rejected on**: N/A
- **Rejection reason**: N/A
- **Deprecated by**: N/A
- **Deprecated on**: N/A
- **Deprecation reason**: N/A
- **Supersedes**: N/A
- **Superseded By**: N/A
- **Context**: Graph, passages and vectors all need storage on one laptop with no server, and the provider may change later.
- **Decision Drivers**: N/A
- **Considered Options**: N/A
- **Decision**: Domain code depends on repository and vector-search traits. SQLite is the first adapter, with its own migrations, accessed through `sqlx`.
- **Consequences (Positive)**: One local file, nothing to administer, and the domain is testable with fakes.
- **Consequences (Trade-offs)**: SQL dialects and vector support differ between providers, so a trait cannot hide all of it. Mitigated by one contract test suite that every adapter must pass.
- **Mitigation**: N/A
- **Rejected Options**: N/A
- **Traceability**: `FR-014`, `FR-016`, `FR-020`
- **External Docs**: N/A

### `adr-006`: Rust, Tauri and Svelte Instead of Python and Streamlit

- **Status**: Accepted
- **Proposed on**: 2026-12-29
- **Approved by**: gamug
- **Approved on**: 2026-12-29
- **Rejected by**: N/A
- **Rejected on**: N/A
- **Rejection reason**: N/A
- **Deprecated by**: N/A
- **Deprecated on**: N/A
- **Deprecation reason**: N/A
- **Supersedes**: N/A
- **Superseded By**: N/A
- **Context**: The legacy application is Python with a Streamlit web page. The owner chose to rebuild it as a desktop application.
- **Decision Drivers**: N/A
- **Considered Options**: N/A
- **Decision**: Build a Cargo workspace with a domain crate, provider adapters, an ingestion tool and a Tauri 2 desktop app. The frontend is Svelte with TypeScript and talks to the core through Tauri commands and events.
- **Consequences (Positive)**: Static types on both sides, native Windows installer and mature chat interface components.
- **Consequences (Trade-offs)**: No legacy code is reused directly, there are two languages and toolchains, and Rust LLM and document libraries are less mature than Python's. Mitigated by early spikes on PDF text, OCR and LLM streaming.
- **Mitigation**: N/A
- **Rejected Options**: N/A
- **Traceability**: `FR-007`, `FR-013`, `FR-020`
- **External Docs**: N/A

### `adr-007`: Everything Runs on One Laptop With a Cloud LLM

- **Status**: Superseded
- **Proposed on**: 2026-12-29
- **Approved by**: gamug
- **Approved on**: 2026-12-29
- **Rejected by**: N/A
- **Rejected on**: N/A
- **Rejection reason**: N/A
- **Deprecated by**: N/A
- **Deprecated on**: N/A
- **Deprecation reason**: N/A
- **Supersedes**: N/A
- **Superseded By**: `adr-014`
- **Context**: The only users are the workshop's mechanics, and a server or cloud hosting is not wanted for the MVP.
- **Decision Drivers**: N/A
- **Considered Options**: N/A
- **Decision**: The app, database, index and ingestion tool run on one Windows laptop, with no backend. The LLM is a cloud service. Provider keys are held in Windows Credential Manager, never in the installer or in Git.
- **Consequences (Positive)**: No hosting cost or server to maintain, and manuals stay on the laptop except for the data listed in `adr-009`.
- **Consequences (Trade-offs)**: Answers need internet access, one disk holds all data, and keys live on the laptop. Mitigated by clear offline errors, an index and graph that can be rebuilt from the manuals and keys restricted to the models used.
- **Mitigation**: N/A
- **Rejected Options**: N/A
- **Traceability**: `FR-012`, `FR-020`, `UC-001`
- **External Docs**: N/A
- **Amendment (2026-12-29)**: the database backup is dropped, because the index and graph can be rebuilt and losing conversations is accepted; approved by gamug

### `adr-008`: Choose the Embedding Model and Quantization by Measurement

- **Status**: Accepted
- **Proposed on**: 2026-12-29
- **Approved by**: gamug
- **Approved on**: 2026-12-29
- **Rejected by**: N/A
- **Rejected on**: N/A
- **Rejection reason**: N/A
- **Deprecated by**: N/A
- **Deprecated on**: N/A
- **Deprecation reason**: N/A
- **Supersedes**: N/A
- **Superseded By**: N/A
- **Context**: Vectors for about 20 GB of manuals must fit and be searched on a laptop. Cost in disk, compute and money matters, and the legacy system uses Titan embeddings with Amazon S3 Vectors.
- **Decision Drivers**: N/A
- **Considered Options**: N/A
- **Decision**: Compare a small local multilingual model, a larger local one and Titan V2 on a pilot subset, each with full-precision, 8-bit and binary vectors. Choose the cheapest combination that meets the top-5 retrieval target, preferring local. If no local storage option meets it, ask the owner to approve returning to Amazon S3 Vectors search.
- **Consequences (Positive)**: The choice rests on measured retrieval quality, disk size and speed.
- **Consequences (Trade-offs)**: An evaluation set and harness are needed before full ingestion, and falling back to S3 Vectors adds a cloud dependency. Mitigated by the embedding and vector-search traits.
- **Mitigation**: N/A
- **Rejected Options**: N/A
- **Traceability**: `FR-021`, `FR-022`, `FR-004`
- **External Docs**: N/A

### `adr-009`: Data Sent to Outside Services

- **Status**: Accepted
- **Proposed on**: 2026-12-29
- **Approved by**: gamug
- **Approved on**: 2026-12-29
- **Rejected by**: N/A
- **Rejected on**: N/A
- **Rejection reason**: N/A
- **Deprecated by**: N/A
- **Deprecated on**: N/A
- **Deprecation reason**: N/A
- **Supersedes**: N/A
- **Superseded By**: N/A
- **Context**: Cloud models receive text from the workshop, so what leaves the laptop must be explicit.
- **Decision Drivers**: N/A
- **Considered Options**: N/A
- **Decision**: The LLM provider receives the mechanic's question, the conversation turns needed for context, retrieved passages and graph facts, and, during ingestion, manual page text for extraction. Amazon Bedrock receives passage and query text while Titan is evaluated or selected. No service receives the user's name, email or project details.
- **Consequences (Positive)**: A fixed, reviewable list of outgoing data.
- **Consequences (Trade-offs)**: Manual text reaches third parties, which depends on usage rights. Mitigated by confirming rights and provider data-retention terms before bulk ingestion.
- **Mitigation**: N/A
- **Rejected Options**: N/A
- **Traceability**: `FR-005`, `FR-017`, `FR-021`
- **External Docs**: N/A
- **Amendment (2026-12-30)**: while the first catalog is reviewed (TASK-029), web search services and the public pages opened from them receive motorcycle brand and model names, and nothing else (`adr-017`); approved by gamug

### `adr-010`: `indicatif` for Long-Process Progress

- **Status**: Accepted
- **Proposed on**: 2026-12-29
- **Approved by**: gamug
- **Approved on**: 2026-12-29
- **Rejected by**: N/A
- **Rejected on**: N/A
- **Rejection reason**: N/A
- **Deprecated by**: N/A
- **Deprecated on**: N/A
- **Deprecation reason**: N/A
- **Supersedes**: N/A
- **Superseded By**: N/A
- **Context**: Ingestion, graph extraction and embedding evaluation can run for hours and must show progress.
- **Decision Drivers**: N/A
- **Considered Options**: N/A
- **Decision**: Use `indicatif` in a shared progress helper, with plain periodic lines when the output is not a terminal.
- **Consequences (Positive)**: Consistent progress bars with little code.
- **Consequences (Trade-offs)**: One more dependency. Mitigated by keeping it behind the helper.
- **Mitigation**: N/A
- **Rejected Options**: N/A
- **Traceability**: `FR-014`, `FR-015`
- **External Docs**: N/A

### `adr-011`: The Installer Ships Every Runtime Dependency

- **Status**: Accepted
- **Proposed on**: 2026-12-29
- **Approved by**: gamug
- **Approved on**: 2026-12-29
- **Rejected by**: N/A
- **Rejected on**: N/A
- **Rejection reason**: N/A
- **Deprecated by**: N/A
- **Deprecated on**: N/A
- **Deprecation reason**: N/A
- **Supersedes**: N/A
- **Superseded By**: N/A
- **Context**: The mechanic's laptop cannot be assumed to have any native library or runtime the app needs.
- **Decision**: The Windows installer carries every runtime dependency of the desktop app and the ingestion tool: PDFium, Tesseract with Spanish and English data, the local embedding model if one is chosen, the offline WebView2 installer and the Visual C++ runtime. Setup downloads nothing. The cloud LLM and its keys are not dependencies of this kind.
- **Consequences (Positive)**: One installer and no manual setup.
- **Consequences (Trade-offs)**: A much larger installer, and each bundled component needs its licence shipped and its updates released by us. Mitigated by pinning versions and measuring installer size in WI-019.
- **Traceability**: `FR-013`, WI-019

### `adr-012`: Windows Credential Manager Through `keyring-core`

- **Status**: Accepted
- **Proposed on**: 2026-12-29
- **Approved by**: gamug
- **Approved on**: 2026-12-29
- **Rejected by**: N/A
- **Rejected on**: N/A
- **Rejection reason**: N/A
- **Deprecated by**: N/A
- **Deprecated on**: N/A
- **Deprecation reason**: N/A
- **Supersedes**: N/A
- **Superseded By**: N/A
- **Context**: User-saved provider keys are held in Windows Credential Manager (`adr-014`). Rust has no standard way to reach it, and development runs need keys without storing them there.
- **Decision Drivers**: No unsafe code of our own, control over how a key is stored, few dependencies, active maintenance.
- **Considered Options**: (1) `keyring-core` with `windows-native-keyring-store`; (2) the `keyring` wrapper; (3) our own calls through `windows-sys`; (4) an encrypted file.
- **Decision**: Use `keyring-core` 1.1 and `windows-native-keyring-store` 1.1 without its `search` feature, only inside `ecta-keys-windows` and behind the `KeyStore` trait. Keys are stored as `Ecta/<key name>` with `Local` persistence, so Windows does not copy them to other computers. The adapter allows one operation at a time. The installed app and ingestion tool read and write saved keys only through this adapter; the app's built-in default key is covered by `adr-014`. At run time, keys from `.env` or the environment are read only by `ecta-dev-env`, which is compiled only into development builds and cannot be part of a release build.
- **Consequences (Positive)**: Maintained code makes the Windows calls, and the trait lets us replace the library in one crate.
- **Consequences (Trade-offs)**: Two small dependencies, mostly maintained by one person. Any program running as the same Windows user can read the key, as with every generic credential. Windows limits a credential to 2,560 bytes. Mitigated by the trait, pinned versions, `cargo audit` and keys restricted to the models used.
- **Mitigation**: N/A
- **Rejected Options**: The `keyring` wrapper uses `Enterprise` persistence, which can roam between computers, and its simple interface cannot change it. Our own `windows-sys` calls add unsafe memory handling to maintain, and are the fallback if the library is abandoned. An encrypted file needs a key of its own and contradicts `adr-014`.
- **Traceability**: `FR-023`, `adr-014`, WI-008
- **External Docs**: https://docs.rs/windows-native-keyring-store, https://docs.rs/keyring-core

### `adr-013`: Baseline Libraries and Trial Model of the Workspace

- **Status**: Accepted
- **Proposed on**: 2026-12-29
- **Approved by**: gamug
- **Approved on**: 2026-12-29
- **Rejected by**: N/A
- **Rejected on**: N/A
- **Rejection reason**: N/A
- **Deprecated by**: N/A
- **Deprecated on**: N/A
- **Deprecation reason**: N/A
- **Supersedes**: N/A
- **Superseded By**: N/A
- **Context**: `adr-005`, `adr-006` and `adr-010` name the main frameworks, but the first code also needs small supporting libraries, and the spikes need libraries and a model checkpoint that may not be kept.
- **Decision Drivers**: Common, maintained libraries with permissive licences; no extra C build tools; a passing `cargo audit`.
- **Considered Options**: (1) one ADR for the baseline; (2) one ADR per library; (3) no ADR for small libraries.
- **Decision**: The workspace may use `serde`, `serde_json`, `thiserror`, `tokio`, `zeroize`, `sha2`, `tempfile` (tests only) and `dotenvy` (development builds and the release build script only). The frontend may use Vite, `@sveltejs/vite-plugin-svelte`, TypeScript 6.0, `svelte-check`, Vitest, `jsdom`, ESLint with `typescript-eslint` and `eslint-plugin-svelte`, Prettier with `prettier-plugin-svelte`, and Tauri's `cli` package, and these small helper packages those tools need for their configuration: `@eslint/js`, `globals` and `@types/node`. For trial in `crates/spikes/` only: `pdfium-render`, `image`, `tokenizers`, `fastembed` with ONNX Runtime, `candle-core`, `candle-nn`, `candle-transformers`, and `reqwest` with Windows' own TLS. Also for trial in the spikes only: the model checkpoint `multilingual-e5-small` at revision `614241f622f53c4eeff9890bdc4f31cfecc418b3`, downloaded from Hugging Face; nothing is sent to it and `HF_TOKEN` is not used. Adopting this model in the product needs its own ADR. Lockfiles pin exact versions. Updates within the same major version need no new ADR; another library does.
- **Consequences (Positive)**: One decision covers the routine libraries, and trials cannot reach the installer.
- **Consequences (Trade-offs)**: TypeScript stays at 6.0 until `typescript-eslint` accepts 7. CI does not build the spike workspace. Mitigated by reviewing the pin at each update and by running `cargo audit` on the spike lockfile in each spike task.
- **Mitigation**: N/A
- **Rejected Options**: One ADR per library adds many approvals with little to decide. No ADR contradicts the constitution's Architecture decisions section. `eventsource-stream` is excluded because RUSTSEC-2026-0733 has no fixed release.
- **Traceability**: `FR-020`, `FR-021`, `adr-005`, `adr-006`, WI-008
- **External Docs**: N/A

### `adr-014`: One Laptop, a Cloud LLM and a Built-In Default Key

- **Status**: Accepted
- **Proposed on**: 2026-12-29
- **Approved by**: gamug
- **Approved on**: 2026-12-29
- **Rejected by**: N/A
- **Rejected on**: N/A
- **Rejection reason**: N/A
- **Deprecated by**: N/A
- **Deprecated on**: N/A
- **Deprecation reason**: N/A
- **Supersedes**: `adr-007`
- **Superseded By**: N/A
- **Context**: `adr-007` kept every provider key out of the installer. The owner wants the installed app to answer without anyone typing a key.
- **Decision Drivers**: The mechanic configures nothing; the public repository never holds a key.
- **Considered Options**: (1) build the owner's key into the app; (2) type the key once after installing; (3) a server that holds the key.
- **Decision**: The app, database, index and ingestion tool run on one Windows laptop, with no backend server or cloud hosting and no database backup, because the index and graph can be rebuilt and losing conversations is accepted. The LLM is a cloud service. The owner's release build of the desktop app contains the owner's DeepSeek key as the default, read at build time from the Git-ignored `.env`. A key the user saves is held in Windows Credential Manager and is used instead; removing it returns to the default. The built-in key is sent only to DeepSeek's own address. No other build, the ingestion tool, CI or Git contains it, and a program or installer that does is never published.
- **Consequences (Positive)**: The app works as soon as it is installed, with no hosting cost or server. Manuals stay on the laptop except for the data listed in `adr-009`.
- **Consequences (Trade-offs)**: Anyone with a copy of the app can extract the key and spend the account's balance, which cannot be recovered. DeepSeek's terms (section 2.2) forbid sharing a key or exposing it in client-side code, so DeepSeek can suspend or close the account without notice, and every installed copy without a saved key would stop answering. Revoking the key stops every installed copy that has no saved key. Answers need internet access and one disk holds all data, mitigated by clear offline errors and an index and graph that can be rebuilt from the manuals. On 2026-12-29 the owner accepted the extraction and spending risk and, after being told what section 2.2 says and that the account can be suspended or closed without notice, chose to build the key in anyway.
- **Mitigation**: A small prepaid balance, private distribution, a key that can be revoked, a key limited to the models used, if DeepSeek allows it, and builds that refuse to embed the key in CI.
- **Rejected Options**: Typing the key once was the earlier choice, which the owner replaced. A server contradicts the no-backend decision.
- **Traceability**: `FR-012`, `FR-020`, `FR-023`, `UC-001`, `adr-009`, WI-008, WI-018, WI-019
- **External Docs**: https://cdn.deepseek.com/policies/en-US/deepseek-open-platform-terms-of-service.html

### `adr-015`: First Database Schema

- **Status**: Accepted
- **Proposed on**: 2026-12-29
- **Approved by**: gamug
- **Approved on**: 2026-12-29
- **Rejected by**: N/A
- **Rejected on**: N/A
- **Rejection reason**: N/A
- **Deprecated by**: N/A
- **Deprecated on**: N/A
- **Deprecation reason**: N/A
- **Supersedes**: N/A
- **Superseded By**: N/A
- **Context**: `adr-005` chose SQLite with its own migrations, but no tables are defined yet. WI-008 needs the ones for manuals, passages and vectors.
- **Decision Drivers**: Ingesting a manual again adds nothing; one manual can cover several motorcycles; stored vectors name the model that made them.
- **Considered Options**: (1) the five tables below; (2) every table of the product at once; (3) brand and model as text on each passage.
- **Decision**: The first migration creates five tables; every column is `NOT NULL`.
  - `manual(id TEXT PRIMARY KEY, file TEXT, general INTEGER)`: `id` is the SHA-256 of the file; `general` is 1 for general course material.
  - `manual_motorcycle(manual_id TEXT, catalog_entry_id TEXT)`: primary key on both; `manual_id` references `manual`.
  - `passage(manual_id TEXT, page INTEGER, chunk INTEGER, text TEXT, ocr INTEGER)`: primary key `(manual_id, page, chunk)`; `manual_id` references `manual`; `ocr` is 1 when the text was read with OCR.
  - `passage_vector(manual_id TEXT, page INTEGER, chunk INTEGER, data BLOB)`: the same primary key, which references `passage`; `data` holds little-endian 32-bit floats.
  - `index_settings(id INTEGER PRIMARY KEY CHECK (id = 1), embedding_model TEXT, dimensions INTEGER, quantization TEXT)`: one row.
  - Every reference uses `ON DELETE CASCADE`.
- **Consequences (Positive)**: Replacing or removing a manual by its `id` leaves none of its passages or vectors behind, and an index made with another model is detected.
- **Consequences (Trade-offs)**: A corrected manual is a new file with a new `id`, so WI-010 removes the old `id` when it ingests the corrected one. One database holds one embedding model, so comparisons in WI-012 and WI-013 use separate database files. `catalog_entry_id` has no foreign key until WI-009 adds the catalog. Later tables or other quantizations need their own approved change.
- **Mitigation**: N/A
- **Rejected Options**: Creating every table now would fix the catalog, graph and conversation designs before they exist. Text on each passage repeats data and allows spelling differences.
- **Traceability**: `FR-014`, `FR-020`, `FR-021`, `FR-022`, `adr-005`, WI-008
- **External Docs**: N/A
- **Amendment (2026-12-30)**: `catalog_entry_id` keeps no foreign key, because the catalog is a file (`adr-017`); programs check the ID against that file; approved by gamug

### `adr-016`: Logging, Tauri's Build Crate and Bundled SQLite

- **Status**: Accepted
- **Proposed on**: 2026-12-29
- **Approved by**: gamug
- **Approved on**: 2026-12-29
- **Rejected by**: N/A
- **Rejected on**: N/A
- **Rejection reason**: N/A
- **Deprecated by**: N/A
- **Deprecated on**: N/A
- **Deprecation reason**: N/A
- **Supersedes**: N/A
- **Superseded By**: N/A
- **Context**: The constitution requires failures to be logged with structured context, and no ADR names a logging library. Two crates that come with accepted choices are also not named: Tauri's build crate and the SQLite source that `sqlx` compiles.
- **Decision Drivers**: Structured events, no manual text or keys in logs, nothing extra for the mechanic to install.
- **Considered Options**: (1) `tracing` with `tracing-subscriber`; (2) the `log` crate with a separate logger; (3) our own logging code.
- **Decision**: Libraries emit events through `tracing`. Only programs and tests use `tracing-subscriber`, to write them. The app writes to a log file of limited size in its own local data folder and sends logs nowhere. A log never contains manual, passage or question text, manual file names, keys or addresses. `ecta-app` uses `tauri-build`, which every Tauri app needs to build. `sqlx` compiles SQLite into the program through `libsqlite3-sys`, using the Visual Studio Build Tools that Rust on Windows already needs. The rule on updates in `adr-013` applies to these libraries.
- **Consequences (Positive)**: Failures can be traced on the laptop, and SQLite needs no separate installation.
- **Consequences (Trade-offs)**: One more library in the programs and a first build that compiles C code. Log files stay on the laptop until they are replaced by newer ones.
- **Mitigation**: N/A
- **Rejected Options**: `log` has weaker support for structured fields and spans. Our own code would repeat what `tracing` does.
- **Traceability**: `FR-012`, `FR-020`, `adr-005`, `adr-006`, `adr-013`, WI-008
- **External Docs**: https://docs.rs/tracing

### `adr-017`: Motorcycle Catalog as One Versioned File

- **Status**: Accepted
- **Proposed on**: 2026-12-30
- **Approved by**: gamug
- **Approved on**: 2026-12-30
- **Rejected by**: N/A
- **Rejected on**: N/A
- **Rejection reason**: N/A
- **Deprecated by**: N/A
- **Deprecated on**: N/A
- **Deprecation reason**: N/A
- **Supersedes**: N/A
- **Superseded By**: N/A
- **Context**: `adr-003` requires a validated and versioned catalog but does not say where it is stored. `adr-015` leaves `catalog_entry_id` without a foreign key until WI-009 adds the catalog.
- **Decision Drivers**: One source of truth; changes that can be reviewed; the same catalog in the app and the ingestion tool; no new library.
- **Considered Options**: (1) one JSON file in the repository; (2) a database table; (3) a file copied into a table.
- **Decision**: The catalog is `catalog/catalog.json`, in the public repository, with brands, models, aliases and the names used in the old list. It never holds manual file names or links. Each program includes the file when it is built. There is no catalog table and no foreign key: a program that writes or uses a `catalog_entry_id` checks it against the file and reports an ID that is not there. An ID is never changed, removed or reused once a manual has been ingested with it. `version` increases with every change to the file. While the first catalog is reviewed, the agent may search the web for motorcycle brand and model names, and for nothing else.
- **Consequences (Positive)**: Every change is visible in Git, the checks run on the real catalog, and no migration is needed.
- **Consequences (Trade-offs)**: Anyone can see which motorcycles the manuals cover. The database cannot reject an unknown ID by itself. A catalog change needs a new build of the programs.
- **Mitigation**: Loading the catalog refuses invalid content, and WI-010 tests that an unknown ID is refused.
- **Rejected Options**: A table hides changes from review. A file and a table can disagree.
- **Traceability**: `FR-002`, `FR-003`, `FR-010`, `adr-003`, `adr-009`, `adr-015`, WI-009
- **External Docs**: N/A
