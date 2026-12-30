# The motorcycle catalog

How `catalog/catalog.json` is made from the owner's old list of manuals (`adr-017`). The catalog is not edited by hand: a change goes in `catalog/decisions.json`, and the script runs again.

## Command

```bash
python scripts/catalog_draft.py data/brand.json
```

`data/brand.json` is a copy of the owner's list in the ignored `/data/` folder. It is never committed, because it holds the file names of the manuals. The script accepts only the file with SHA-256 `a2732c6d89a2d67ae0f5490b9f9e9cb712f1e73301ffb84bf118259ab9d1abe5`, and never shows or writes a file name.

A run takes 0.13 seconds, measured on Windows 11 with the whole list. The rules for long processes do not apply.

## Counts

| Old entries | Count |
|---|---|
| General courses, which are not motorcycles | 16 |
| In the catalog | 789 |
| Left out | 6 |
| **Total** | **811** |

The 789 old entries have 669 different names and give 655 catalog entries. Of those names, 460 needed no decision: only their capitals change. The SHA-256 of the catalog is `e740ce2ac5f0ee0ffac7bbc8ffbdb2bbc316bd405e121ddeeadfc65987f08457`.

## Decisions

| Kind | Decisions | Old names | Meaning |
|---|---|---|---|
| rename | 27 | 27 | One name, written differently |
| merge | 42 | 86 | Several names of one motorcycle |
| split | 44 | 52 | A name that covers two or more motorcycles |
| keep | 13 | 44 | A name that looked doubtful and stays |
| leave out | 5 | 5 | No entry |

The owner made 15 of the 131 decisions, on 2026-12-30: the two manuals with no model, and 13 names that the web could not settle. The others were checked on the web.

`catalog/decisions.json` holds the reason for each one, who decided it, and the pages that support it. These rules were followed:

- **Merged:** names that differ only in spelling, spaces, word order or a brand prefix; a short name, when the brand has only one motorcycle it can mean; and a sales name with the factory code of the whole model, such as V-Max 1200 with VMX12, Z800 with ZR800, and V-Strom 650 with DL650.
- **Kept apart:** a model year, or a factory code of some years only, from the name without it and from other years, such as "YZF-R1 (5JJ1)" and "YZF-R1", or "NK650 CF650-7B" and "NK650"; and a version with other equipment, such as injection, ABS, another brake or an upgrade (UG), from the version without it. Their values can differ. Two names with the same model and the same year letter are one motorcycle, even if only one of them adds the code, such as "YZ250FN" and "YZ250FN (5NL1)".
- **Not proven:** names that may be the same motorcycle stay apart unless a page shows it or the owner decides it.
- A name that lists several versions is split when each version is known. Two stay whole, because a split would guess: "Boxer (KS - ES - Titanium)" has no engine size, and the F of "GSF650 (A-S-SA-F)(K7)" was not found. KS, ES and KSE only say how a motorcycle starts, so they do not split the CG125 Titan.
- The years that a manual covers are not part of a model name.
- "yzf-r6(s)" and "yzf-r6s" are different motorcycles. S in parentheses is Yamaha's letter for 2004, so the first is the R6 of that year. The second is the R6S, sold from 2006 beside the R6. The first is named "R6 (YZF-R6(S))", because the two names are equal without the parentheses.

## Possible duplicates left apart

No page proves that these are the same motorcycle, so each name keeps its entry. These are the ones noticed while the names were read; there may be others.

| Brand | Entries | What is known |
|---|---|---|
| AKT | Dynamic 125, AK 125 SC Dynamic | No page was found for "AK 125 SC Dynamic" |
| AKT | Flex 125, Flex Cyclone | A shop lists parts for both, as two references |
| Bajaj | Dominar 400 UD All New, Dominar 400 UG All New, Dominar 400 UG | UD may be a misspelling of UG; no page names a UD, or says what "All New" adds |
| Hero, Honda | Hero ECO Deluxe; Honda ECO Deluxe 100, Eco Deluxe CD Deluxe, ECO Deluxe CD100 (Hero) | The old list has the name under two brands; whether they are one motorcycle was not checked |
| Suzuki | Gsxr 750 (K8-K9), Gsxr750 (K8) | The first covers 2008 and 2009, the second only 2008 |
| TVS | Apache 160, Apache RTR160, Apache RTR160 4V | "Apache 160" may be either of the other two |
| Yamaha | MT-07 MTN690A, MT07A (1XB1) | Both are an MT-07; whether the two codes are one motorcycle was not checked |
| Yamaha | XTZ-250, XTZ250 Lander, XTZ250 Tenere | The XTZ250 is sold as Lander and as Ténéré |

The two Victory Nitro motorcycles are "Nitro 125" and "Nitro 151 R", as the old list writes them. The second was not confirmed on the web.

## Left out

The owner left these out. Ecta does not use their manuals until their motorcycles are known.

| Brand | Old model | Old entries | Reason |
|---|---|---|---|
| Bajaj | none | 1 | No model |
| Bajaj | pulsar ii | 1 | No engine size, and no Pulsar with this name was found |
| BMW | 650 | 1 | Only a number: BMW has several 650 motorcycles |
| Honda | none | 1 | No model |
| Longjia | motorcycle | 2 | Not a model name |

## Accuracy of name resolution

`resolve` is measured on the 100 questions of `catalog/questions.json`, with the test `real_questions` of `ecta-core`. The questions are invented and were written by an agent, so they do not show how mechanics type. WI-011 measures again with real questions.

A question is correct when the result is the labelled one; a choice is correct when it offers every expected motorcycle.

| Step | Correct of 100 | `Match` to a motorcycle that is not expected |
|---|---|---|
| First score, with the rules as designed | 85 | 0 |
| Rules 6 and 9 changed, after reading the questions about motorcycles that are not covered | 87 | 0 |
| Rules 4, 6, 8 and 9 changed, after reading the failed questions | 93 | 0 |
| Well-known models that the catalog does not have added | 96 | 0 |
| Review fixes: a version word after a full name is confirmed, and step e of rule 10 is tried directly after step a | 95 | 0 |

Only the first score is uninfluenced by the questions. Each later one comes after someone read questions or failures, so it is not an independent measure. The score of each step can be run again at its commit, in the order of the table: `93433dc`, `26a115d`, `167acdd` and `e822873`. At the first three the accuracy test is marked ignored, so it needs `--include-ignored`: `cargo test -p ecta-core --locked --test real_questions -- --include-ignored --nocapture`. That the writer of the list of the fourth step had not seen the questions rests on the record of the session.

Five questions still fail:

- "super tenere 1200" does not offer "XT1200Z (23P1)" and "(23PB)", whose names lack "Super Tenere".
- "flex 125" answers "Flex 125" at once, and the label also expects "Flex Cyclone", whose name has no 125. The table does not count it in its last column, because the answered motorcycle is one of the expected ones.
- "gixer fi" does not offer "GSX150 Gixxer", whose name has no "fi".
- "xt660x (10s9)", a code that does not exist, offers only "XT660X (10S3)" and "(10S5)", and the label also expects "XT660X" and "XT660X (S)": step e leaves out the last number, 9, before the later steps are tried. This failure is new with the last step.
- "Gold Wing GL1800" is not covered, but Honda has another 1800, which is offered to confirm.

### Words added to the lists

- **NOT_TYPOS**, ordinary words that are never corrected: `patina`, `patinan`, `bota` and `botan` were added before the first score, because workshop sentences without a motorcycle were corrected to names. The list of rule 8 as it is now came with the third step.
- **NOT_COVERED**, brands that the catalog does not have: the list of rule 6, added with the second step.
- **NOT_COVERED_MODELS**, models that the catalog does not have: the fourth step, a list written by an agent that had not seen the questions. Of its 78 words, `africatwin` and `superduke` were removed, because the catalog has "Africa Twin" and "Super Duke". The other 76 are in `crates/ecta-core/src/catalog/resolve.rs`.
