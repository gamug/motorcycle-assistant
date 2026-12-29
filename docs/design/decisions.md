# Interface design decisions

## Approval

One row for every HTML page in `docs/design/`. `Status` is `pending` or `approved`. While it is `pending`, the other two columns hold `N/A`. `Approved by` is the name or role the user gave, never an agent.

| Page | Status | Approved by | Approved on |
| :--- | :--- | :--- | :--- |
| `index.html` | approved | gamug | 2026-12-29 |
| `design-choices.html` | approved | gamug | 2026-12-29 |
| `screens/chat.html` | approved | gamug | 2026-12-29 |
| `screens/ajustes.html` | approved | gamug | 2026-12-29 |
| `screens/manual.html` | approved | gamug | 2026-12-29 |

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
| 22 | 2026-12-29 | In which format is the downloadable report? | HTML, which opens in a browser and can be printed or saved as PDF from there. | Chat |
| 23 | 2026-12-29 | How does the mechanic download the report, and where does it go? | A button under each complete answer opens the Windows save window; the file name comes from the date and the catalog motorcycle; a line then confirms it was saved. | Chat |
| 24 | 2026-12-29 | What does the mechanic see when the report cannot be saved? | What failed, and a button to save it in another place. | Chat |
| 25 | 2026-12-29 | Do answers carry a safety notice, and where? | Yes: one line under every technical answer and in the report: "Verifique los valores en el manual antes de intervenir la motocicleta." | Chat |
| 26 | 2026-12-29 | What does an empty new chat show, and how is coverage presented? | The empty chat says what Ecta does and lists the covered motorcycles by brand; asking what it covers gives the same list as a reply. | Chat |
| 27 | 2026-12-29 | What does the chat show before any manual is loaded? | That no manuals are loaded yet and to contact the project owner; the question box is turned off. | Chat |
| 28 | 2026-12-29 | Which keys does Ajustes ask for, and is a saved key shown? | One key, for the AI model (a second only if a cloud embedding service is chosen later). A saved key is never shown; Ajustes says that one is saved and lets it be replaced or removed. | Settings |
| 29 | 2026-12-29 | Is a key checked when it is saved? | Yes, with one small test call. A rejected key is not saved and the screen says so; with no internet it is saved and marked as not checked. | Settings |
| 30 | 2026-12-29 | What does Ajustes show when the key cannot be saved? | That it was not saved and why, keeping what was typed, with "Reintentar". | Settings |
| 31 | 2026-12-29 | Where does the app show the Catena-X CC-BY-4.0 attribution? | In an "Acerca de" section of Ajustes. | Settings |
| 32 | 2026-12-29 | Which languages and colour modes does the app offer? (raised by the user) | Spanish and English, Spanish by default; light and dark mode. No requirement covers English yet. | All screens |
| 33 | 2026-12-29 | What changes when the mechanic chooses English? | Screens, messages, answers and reports are in English; a cited passage stays in the language of the manual. This changes `docs/PRODUCT.md` and `.sdd/SPEC.md`, which the user re-approves. | All screens |
| 34 | 2026-12-29 | Where are the language and colour mode changed? | In Ajustes; the choice is remembered. | Settings |
| 35 | 2026-12-29 | Which colour mode does the app start with? | Dark. | All screens |
| 36 | 2026-12-29 | Is there a database backup? | No. The index and graph can be rebuilt from the owner's Hugging Face copy, which must be private because it holds manual text, and conversations may be lost. This drops the backup in `.sdd/PLAN.md` and `adr-007`, so a new ADR is needed for the user to approve; a Hugging Face copy needs its own ADR too. | None |
| 37 | 2026-12-29 | Does the mechanic see the cost per question? | No. It is logged for the owner. | None |
| 38 | 2026-12-29 | Which name does the app show? | "Ecta". | All screens |
| 39 | 2026-12-29 | Which Spanish does the app use? | Neutral Spanish, avoiding local words as far as possible. | All screens |
| 40 | 2026-12-29 | How does Ecta address the mechanic? | It mimics the mechanic's own style, tú or usted. | Chat |
| 41 | 2026-12-29 | Which form do fixed screen texts and replies to a neutral question use? | Usted. | All screens |
| 42 | 2026-12-29 | Which main colour does the app use? | Blue, with red kept for errors and warnings. | All screens |
| 43 | 2026-12-29 | Which font and text size? | Segoe UI, 18 px by default, with a setting in Ajustes to change the size. | All screens, Settings |
| 44 | 2026-12-29 | Which text sizes does Ajustes offer? | Normal (16 px), Grande (18 px, default) and Muy grande (22 px). | Settings |
| 45 | 2026-12-29 | How spaced is the screen? | Comfortable by default, with a setting in Ajustes to choose compact. | All screens, Settings |
| 46 | 2026-12-29 | Do buttons show words or icons? | Words with a small icon. | All screens |
| 47 | 2026-12-29 | Are there accessibility needs? | Keyboard-only use, WCAG AA contrast in both modes, and working at 200% zoom. | All screens |
| 48 | 2026-12-29 | What do you dislike in the tools already used? | Long wordy answers, too many clicks, small text and clutter, and slow responses. | All screens |
| 49 | 2026-12-29 | Until a Hugging Face copy exists, is a backup needed? (confirms answer 36; the `adr-007` change it needs is an amendment, not a new ADR) | No. Ingestion is idempotent, resumable and additive, and comes first, tested on one brand and model before the complete set. A lost index and graph are rebuilt from the PDFs. | None |
| 50 | 2026-12-29 | Which screens does the app have, and where does the cited page open? | Three screens: Chat, Ajustes and Manual. The cited page opens on its own full-width screen with a button back to the chat. | All screens |
| 51 | 2026-12-29 | What does the 5-second first-text target measure, now that answers appear in checked parts? | The first checked part of the answer on screen. | Chat |
| 52 | 2026-12-29 | Approval of the changed `docs/PRODUCT.md` and of the `adr-007` amendment | Both approved by gamug, including `FR-024` to `FR-026` as Should Have. | None |
| 53 | 2026-12-29 | Open for TASK-019: the four states of each screen | Open; asked with the pages. | All screens |
| 54 | 2026-12-29 | Open for TASK-019: what shows when a cited manual PDF is missing | Open; asked with the page. | Manual |
| 55 | 2026-12-29 | Open for TASK-019: what happens when a key is saved while the provider does not answer | Open; asked with the page. | Settings |
| 56 | 2026-12-29 | Open for TASK-019: the Spanish wording of steps and messages, and the English fixed texts, including the safety notice | Open; approved with the pages. | All screens |
| 57 | 2026-12-29 | Where do the index vectors live? (raised by the user in the session, for `WI-013`) | The local database comes before the cloud option. The user asked whether Parquet files per brand with the vectors, built from a Hugging Face database, could be consumed to create it. Where those files live is open. | None |
| 58 | 2026-12-29 | What happens after the mechanic picks a motorcycle from the buttons? | The original question is answered for it at once, with no retyping. | Chat |
| 59 | 2026-12-29 | What shows when a cited manual PDF is missing from the laptop? (settles row 54) | That the manual file is not on this computer and to contact the project owner; the cited passage stays visible. | Manual |
| 60 | 2026-12-29 | What happens when a key is saved and the provider does not answer? (settles row 55) | It is saved and marked as not checked, as with no internet. | Settings |
| 61 | 2026-12-29 | Approval of the draft pages, asked before the open points were put one by one | The user approved the draft ("I approve it, proceed"). The pages stay as drawn, including the minimum drawn where no answer settled a point; nothing further is added for those points. The approval table is filled in `TASK-020`, and a page the reviews change is shown again first. This approval closes the open rows 53 and 56. | All screens |
| 62 | 2026-12-29 | Approval of the merged draft pages | Rejected for their look; this replaces the approval in row 61. The user asked: "redesign it to make it MORE visually atractive and beautiful", naming the oversized, unstyled "Eliminar" button. Every page stays `pending` and is shown again. | All screens |
| 63 | 2026-12-29 | Three restyled versions of the chat screen (spec sheet, soft chat, workshop sign) | None picked. The user asked: "Please provide a better look an feel for the interface designed. Set it a modern design, maybe with screen translucid, that make it a great aspect." | All screens |
| 64 | 2026-12-29 | Translucent version of the chat screen: frosted-glass panels over blue light with a faint tachometer dial, inside the app window | Accepted: "the design is even better than I thougt, proceed now with the change". Applies to every page, with what the mockup added: a second line (the first question, or "Sin motocicleta") and an icon for each conversation, "Manual de taller" on the cited-page card, the start screen heading with motorcycles grouped by brand, and "Eliminar" only on the selected, pointed or focused conversation. The desktop does not show through the window. | All screens |
| 65 | 2026-12-29 | Do you approve all five pages (overview, design choices, chat, settings and manual), and should the report include the motorcycle and question? (asked after the restyled pages were shown) | All five restyled pages are approved: "Looks great, continue". | All screens |
| 66 | 2026-12-29 | Should the downloaded report name the motorcycle and the question? | Asked with the approval in row 65 and not answered. The report stays as drawn (answer, citations, safety notice); open for `WI-018`. | Chat |
| 67 | 2026-12-29 | For the record, no new question: two changes in the pages approved in row 65 | In `chat.html`, "Su pregunta" is a placeholder with the same accessible name instead of a visible label. The start screen heading "¿En qué motocicleta está trabajando?" and the sentence "Pregunte por especificaciones, procedimientos o fallas. Nombre la motocicleta en la pregunta." replace the earlier introduction: "Ecta", "Respondo preguntas con los manuales de taller y le muestro el archivo y la página." and "Escriba su pregunta con la marca y el modelo." | Chat |
| 68 | 2026-12-29 | For the record, no new question: where the open question of row 66 belongs | Row 66's open question belongs to `WI-019`, which builds the report. | Chat |
| 69 | 2026-12-29 | How does the installed app get its key? (replaces answer 4) | The owner's DeepSeek key is built into the app as the default: "Build it in, I accept", after hearing that anyone with a copy can extract it and spend on the account. Told later that section 2.2 of DeepSeek's terms forbids sharing a key or exposing it in client-side code, and that the account can be suspended or closed without notice, the owner chose "Still build it in". A key saved in Ajustes is used instead. No key is put in Git. | Settings |
| 70 | 2026-12-29 | If the key is built in, what does "Quitar clave" do to a key the user saved? | "Back to built-in key": the saved key is removed and the app uses the built-in one again. | Settings |
| 71 | 2026-12-29 | For the record, no new question: what rows 69 and 70 leave open in the approved pages | Answer 5 now applies only to a build without a built-in key. How Ajustes shows the built-in key, and the message for an account with no balance, are asked in `WI-018`. | Settings, Chat |
