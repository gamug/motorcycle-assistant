# Interface design decisions

## Approval

One row for every HTML page in `docs/design/`. `Status` is `pending` or `approved`. While it is `pending`, the other two columns hold `N/A`. `Approved by` is the name or role the user gave, never an agent.

| Page | Status | Approved by | Approved on |
| :--- | :--- | :--- | :--- |
| `index.html` | pending | N/A | N/A |
| `design-choices.html` | pending | N/A | N/A |

## Answers

One row for every answer, oldest first. A changed answer gets a new row that names the old one; rows are not edited or deleted.

| No. | Date | Question | Answer | Pages |
| :--- | :--- | :--- | :--- | :--- |
| 1 | 2026-12-29 | In what situation does a mechanic use Ecta most? | Several times a day, standing at the bench between jobs: larger text, short answers, few clicks. | All screens |
| 2 | 2026-12-29 | What screen and input does the workshop laptop have? | 1366×768 with mouse and keyboard. | All screens |
| 3 | 2026-12-29 | How does an answer appear while its citations are being checked? | In checked parts: each sentence or step appears once its citations are validated. The last line of `AC-FR007-01` becomes "THEN it appears progressively with the current step, each part only after its citations are validated". | Chat |
| 4 | 2026-12-29 | How does the mechanic get a working provider key? | Whoever installs the app types the key once in Ajustes; the mechanic finds it working and can change it there. No key is put in the installer or in Git. The user first proposed a default key in the installer and chose this after hearing that such a key can be extracted. | Settings |
| 5 | 2026-12-29 | What does the app show when it starts and no provider key is saved? | Ajustes opens with one line saying what is missing. | Settings |
| 6 | 2026-12-29 | How does the mechanic say which motorcycle it is? | In the chat. If the question names a motorcycle and its manual is in the library, Ecta answers; if not, it offers the valid options and waits for the mechanic to choose. A follow-up question that names none keeps the conversation's motorcycle (`docs/PRODUCT.md`, `UC-001`). | Chat |
| 7 | 2026-12-29 | Does the motorcycle in use stay visible on screen? | Yes: a line above the conversation, and a marker at the left of each question showing its brand and model, because one conversation can cover several motorcycles. Once set, the motorcycle applies to the following questions until the mechanic names another. | Chat |
| 8 | 2026-12-29 | How does the mechanic pick from the options offered? | One button per motorcycle, plus "Ninguna de estas". Typing the name still works. | Chat |
| 9 | 2026-12-29 | What happens when none of the options is right, or there is none to offer? | Ecta says it has no manual for that motorcycle, gives no values, and lists the covered brands and models. | Chat |
| 10 | 2026-12-29 | How does the mechanic start and switch conversations? | A list on the left with "Nueva conversación" at the top; each entry named after its motorcycle or first question. | Chat |
| 11 | 2026-12-29 | Are conversations kept after the app is closed? | Yes. No requirement covers this yet: it needs a new one, a change to `docs/PRODUCT.md` that the user re-approves, and approval of the storage it adds. | Chat |
| 12 | 2026-12-29 | Can the mechanic delete kept conversations? | Yes, one at a time, with a confirmation. Nothing is removed automatically. | Chat |
| 13 | 2026-12-29 | What can the mechanic do while an answer is being written? | Wait, or press "Detener" to cut it off; the next question is sent after it ends. Stopping is new behaviour that the requirements do not state yet. | Chat |
| 14 | 2026-12-29 | What happens to the parts already shown when an answer is cut off, by "Detener" or by a failure? | They are removed and only the reason is shown. | Chat |
| 15 | 2026-12-29 | How is the current step shown? | One line that changes. | Chat |
| 16 | 2026-12-29 | How does a citation look? | Small numbers in the text with file and page listed below. Passing the mouse over a citation shows the cited passage, and selecting it shows it too. | Chat |
| 17 | 2026-12-29 | Can the mechanic open the cited manual page? | Yes: a button opens the manual PDF at that page inside Ecta. No requirement covers this yet. | Chat |
| 18 | 2026-12-29 | Is a citation from a page read by OCR marked? | Yes, with a short note to check the value on the page. | Chat |
| 19 | 2026-12-29 | What does the mechanic see when a part of an answer fails the citation check? | The part is left out and a line warns that something was omitted. | Chat |
| 20 | 2026-12-29 | How are errors shown? | Each cause has its own message and next step: "Reintentar" where retrying helps, "Ir a Ajustes" for key problems. The causes to tell apart are at least no internet, key missing, key rejected and service not answering. | Chat |
| 21 | 2026-12-29 | What is the mechanic told when the manual index cannot be searched? | To contact the project owner, who alone loads manuals. Ingestion is done by scripts that are not available in the running app; to add a manual, mechanics give the owner the new PDF. | Chat |
