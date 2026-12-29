# UX stories

The user stories that have an interface. `US-001` to `US-003` come from [`docs/PRODUCT.md`](../PRODUCT.md); `US-005` was found later, for `FR-023`. Cards are copied from `docs/PRODUCT.md`, except `US-005`. Requirements and acceptance criteria are in [`.sdd/SPEC.md`](../../.sdd/SPEC.md).

"Open for TASK-018" marks what no document states. The user decides it in the design session.

## `US-001` — Get a Cited Answer

- **Card**: As a mechanic, I want an answer from my motorcycle's manual with page references, so that I can trust and check it.
- **Requirements**: `FR-005`, `FR-007`, `FR-008`
- **Acceptance criteria**: `AC-FR005-01`, `AC-FR007-01`, `AC-FR008-01`
- **Main flow**:
  1. The mechanic asks a question in the chat, naming a brand and model.
  2. While the answer is being produced, it appears progressively, in Spanish, with the current step.
  3. Each technical statement in the answer cites a file and page.
  4. In a follow-up question, the mechanic may omit the motorcycle: the one from the same conversation is reused.
  5. With two conversations open, neither shows the other's text, context or downloads.

  Open for TASK-018:
  - How the mechanic starts, switches between and closes conversations, and whether they are kept after the app closes.
  - Which steps are shown, and their Spanish wording.
  - How a citation looks, and whether the mechanic can open the cited page from it.
  - Whether the mechanic sees that a cited passage was read with OCR.
  - How the motorcycle in use is shown, and how the mechanic changes it.
  - What the safety notice that answers carry says, and where it appears.
- **When something goes wrong**: An ambiguous or unknown motorcycle, information not found, an unrelated question, a failing service and a mismatched index are in `US-002`.

  Open for TASK-018:
  - What the mechanic sees when a citation does not pass validation. Citations are validated before the answer is shown, and the answer is also shown progressively: how the two fit is not stated.
  - What the mechanic sees when an answer stops partway, and whether the partial text stays.
  - Whether the mechanic can stop an answer in progress, or ask another question meanwhile.
  - What happens when the first question of a conversation names no motorcycle.
- **Screens**: `pending`

## `US-002` — Be Told When the System Cannot Answer

- **Card**: As a mechanic, I want clear clarification or "not found" messages, so that I never act on a guess.
- **Requirements**: `FR-003`, `FR-006`, `FR-011`, `FR-012`, `FR-022`
- **Acceptance criteria**: `AC-FR003-01`, `AC-FR006-01`, `AC-FR011-01`, `AC-FR012-01`, `AC-FR022-01`
- **Main flow**:
  - **Ambiguous or unknown motorcycle**: when no single match is confident, the mechanic sees the candidates and is asked to choose; the system waits for the choice.
  - **Not covered**: when no passage passes the relevance threshold, the mechanic is told that the manuals do not cover it, and gets no technical values.
  - **Unrelated question**: when the question is not about motorcycles, the system politely declines and invites a motorcycle question.

  Open for TASK-018:
  - How candidates are shown and chosen, and what the mechanic sees after choosing.
  - What the mechanic can do when none of the candidates is right, or there is no candidate to show.
  - The Spanish wording of each message.
- **When something goes wrong**:
  - **Service failure or no internet**: after the retries, the cause is logged and the mechanic sees an error message that says what happened.
  - **Index mismatch**: when the stored vectors were made with a different embedding model or quantization than the configured one, they are not searched, and the mechanic is told why.

  Open for TASK-018:
  - The failure cases to tell apart, and the message for each.
  - What the mechanic can do after an error, such as trying the question again.
  - What the mechanic can do about an index mismatch.
- **Screens**: `pending`

## `US-003` — See Coverage and Keep the Report

- **Card**: As a mechanic, I want to see covered motorcycles and download answers, so that I can use them at the workbench.
- **Requirements**: `FR-009`, `FR-010`
- **Acceptance criteria**: `AC-FR009-01`, `AC-FR010-01`
- **Main flow**:
  - **Coverage**: the mechanic greets the assistant or asks what it covers, and sees its capabilities and the available brands and models.
  - **Report**: when an answer is completed, it is offered as a downloadable report. The report the mechanic downloads holds the answer and its citations.

  Open for TASK-018:
  - How the capabilities and the list of brands and models are presented.
  - The report's format and file name, where it is saved, and what else it holds. User input is never used as a file name.
  - What the mechanic sees after a download.
- **When something goes wrong**: Unrelated questions and service failures are in `US-002`. No document states a failure of listing coverage or of saving the report.

  Open for TASK-018:
  - What the mechanic sees when no motorcycle is available yet.
  - What the mechanic sees when the report cannot be saved.
- **Screens**: `pending`

## `US-005` — Enter the Provider Keys

- **Card**: As a mechanic, I want to enter the provider keys in the app, so that they are held in Windows Credential Manager, never in the installer or in Git.
- **Requirements**: `FR-023`
- **Acceptance criteria**: `AC-FR023-01`
- **Main flow**:
  1. The mechanic, in the installed app without a provider key, enters the key on a settings screen.
  2. The mechanic saves it.
  3. The key is stored in Windows Credential Manager.

  Open for TASK-018:
  - How the mechanic reaches the settings screen, and whether the app opens it when a key is missing.
  - Which keys the screen asks for, and their Spanish labels.
  - Whether a stored key is shown, and whether it can be changed or removed.
  - What the mechanic sees after saving.
- **When something goes wrong**: Open for TASK-018:
  - What the mechanic sees when a key cannot be saved in Windows Credential Manager.
  - Whether a key is checked when it is saved, and what the mechanic sees when it is wrong.
  - What the mechanic sees when asking a question with a key missing or rejected by the provider.
- **Screens**: `pending`

## Open for TASK-018 without a story

These have no requirement ID.

- The app shows the Catena-X CC-BY-4.0 attribution. Where and how it appears is open.
- What, if anything, the mechanic sees of the database backup is open.
- What, if anything, the mechanic sees of the cost per question is open.
