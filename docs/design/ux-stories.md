# UX stories

The user stories that have an interface. `US-001` to `US-003` come from [`docs/PRODUCT.md`](../PRODUCT.md); `US-005` was found later, for `FR-023`; `US-006` was found in the design session, for `FR-026`. Cards are copied from `docs/PRODUCT.md`, except `US-005` and `US-006`. Requirements and acceptance criteria are in [`.sdd/SPEC.md`](../../.sdd/SPEC.md).

"Settled by answers" gives the rows of [`docs/design/decisions.md`](decisions.md) that settle an item.

## `US-001` — Get a Cited Answer

- **Card**: As a mechanic, I want an answer from my motorcycle's manual with page references, so that I can trust and check it.
- **Requirements**: `FR-005`, `FR-007`, `FR-008`, `FR-024`, `FR-025`
- **Acceptance criteria**: `AC-FR005-01`, `AC-FR005-02`, `AC-FR005-03`, `AC-FR007-01`, `AC-FR007-02`, `AC-FR008-01`, `AC-FR024-01`, `AC-FR024-02`, `AC-FR025-01`
- **Main flow**:
  1. The mechanic asks a question in the chat, naming a brand and model.
  2. While the answer is being produced, it appears progressively, in the chosen language, with the current step.
  3. Each technical statement in the answer cites a file and page.
  4. In a follow-up question, the mechanic may omit the motorcycle: the one from the same conversation is reused.
  5. With two conversations open, neither shows the other's text, context or downloads.
  6. The conversation is kept after the app closes, and the mechanic can delete it with a confirmation.
  7. The mechanic can open the cited page on the Manual screen and return to the chat.

  Settled by answers 3, 6, 7, 10, 11, 12, 15, 16, 17, 18 and 25 in `decisions.md`. The Spanish wording of each step is settled by answers 56 and 61.
- **When something goes wrong**: An ambiguous or unknown motorcycle, information not found, an unrelated question, a failing service and a mismatched index are in `US-002`.

  Settled by answers 6, 13, 14 and 19 in `decisions.md`.
- **Screens**: [`chat.html`](screens/chat.html), [`manual.html`](screens/manual.html)

## `US-002` — Be Told When the System Cannot Answer

- **Card**: As a mechanic, I want clear clarification or "not found" messages, so that I never act on a guess.
- **Requirements**: `FR-003`, `FR-006`, `FR-011`, `FR-012`, `FR-022`
- **Acceptance criteria**: `AC-FR003-01`, `AC-FR003-02`, `AC-FR006-01`, `AC-FR011-01`, `AC-FR012-01`, `AC-FR012-02`, `AC-FR022-01`
- **Main flow**:
  - **Ambiguous or unknown motorcycle**: when no single match is confident, the mechanic sees the candidates and is asked to choose; the system waits for the choice.
  - **Not covered**: when no passage passes the relevance threshold, the mechanic is told that the manuals do not cover it, and gets no technical values.
  - **Unrelated question**: when the question is not about motorcycles, the system politely declines and invites a motorcycle question.

  Settled by answers 6, 8 and 9 in `decisions.md`. What the mechanic sees after choosing a candidate is settled by answer 58, and the Spanish wording of each message by answers 56 and 61.
- **When something goes wrong**:
  - **Service failure or no internet**: after the retries, the cause is logged and the mechanic sees an error message that says what happened.
  - **Index mismatch**: when the stored vectors were made with a different embedding model or quantization than the configured one, they are not searched, and the mechanic is told why.

  Settled by answers 20 and 21 in `decisions.md`.
- **Screens**: [`chat.html`](screens/chat.html)

## `US-003` — See Coverage and Keep the Report

- **Card**: As a mechanic, I want to see covered motorcycles and download answers, so that I can use them at the workbench.
- **Requirements**: `FR-009`, `FR-010`
- **Acceptance criteria**: `AC-FR009-01`, `AC-FR010-01`
- **Main flow**:
  - **Coverage**: the mechanic greets the assistant or asks what it covers, and sees its capabilities and the available brands and models.
  - **Report**: when an answer is completed, it is offered as a downloadable report. The report the mechanic downloads holds the answer, its citations and the safety notice.

  Settled by answers 22, 23 and 26 in `decisions.md`. User input is never used as a file name.
- **When something goes wrong**: Unrelated questions and service failures are in `US-002`. Settled by answers 24 and 27 in `decisions.md`.
- **Screens**: [`chat.html`](screens/chat.html)

## `US-005` — Enter the Provider Keys

- **Card**: As a mechanic, I want Ecta to work with its built-in key and to let me save another one, so that I can start at once and change the key when needed.
- **Requirements**: `FR-023`
- **Acceptance criteria**: `AC-FR023-01`, `AC-FR023-02`, `AC-FR023-03`, `AC-FR023-04`, `AC-FR023-05`, `AC-FR023-06`
- **Main flow**:
  1. The mechanic, in the installed app without a saved provider key, enters the key on a settings screen.
  2. The mechanic saves it.
  3. The key is stored in Windows Credential Manager.

  Settled by answers 4, 5, 28, 29, 30, 69 and 70 in `decisions.md`. The Spanish labels of the keys are settled by answers 56 and 61.
- **When something goes wrong**: Settled by answers 20, 29 and 30 in `decisions.md`.
- **Screens**: [`ajustes.html`](screens/ajustes.html)

## `US-006` — Choose Language and Display

- **Card**: As a mechanic, I want to choose the language and how the screen looks, so that I can read it easily at the bench.
- **Requirements**: `FR-026`
- **Acceptance criteria**: `AC-FR026-01`, `AC-FR026-02`
- **Settled by answers**: 32 to 35 and 43 to 46 in `decisions.md`.
- **Screens**: [`ajustes.html`](screens/ajustes.html), [`chat.html`](screens/chat.html)

## Without a story

These have no requirement ID.

- The app shows the Catena-X CC-BY-4.0 attribution: settled by answer 31.
- The database backup: settled by answers 36 and 49.
- The cost per question: settled by answer 37.
