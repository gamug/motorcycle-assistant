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

The 789 old entries have 669 different names and give 651 catalog entries. Of those names, 463 needed no decision: only their capitals change. The SHA-256 of the catalog is `d27deb482dfb086383bb4c8bcf8de00780649acc276d6bf52974107212332cf5`.

## Decisions

| Kind | Decisions | Old names | Meaning |
|---|---|---|---|
| rename | 26 | 26 | One name, written differently |
| merge | 45 | 92 | Several names of one motorcycle |
| split | 43 | 50 | A name that covers two or more motorcycles |
| keep | 10 | 38 | A name that looked doubtful and stays |
| leave out | 5 | 5 | No entry |

The owner made 14 of the 129 decisions, on 2026-12-30: the two manuals with no model, and 12 names that the web could not settle. The others were checked on the web.

`catalog/decisions.json` holds the reason for each one, who decided it, and the pages that support it. These rules were followed:

- Names are merged only when they are the same motorcycle. Model years, factory codes, and versions with injection or ABS keep entries of their own, because their values can differ.
- The years that a manual covers are not part of a model name.
- "yzf-r6(s)" and "yzf-r6s" are different motorcycles. S in parentheses is Yamaha's letter for 2004, so the first is the R6 of that year. The second is the R6S, sold from 2006 beside the R6. The first is named "R6 (YZF-R6(S))", because the two names are equal without the parentheses.

## Left out

The owner left these out. Ecta does not use their manuals until their motorcycles are known.

| Brand | Old model | Old entries | Reason |
|---|---|---|---|
| Bajaj | none | 1 | No model |
| Bajaj | pulsar ii | 1 | No engine size, and no Pulsar with this name was found |
| BMW | 650 | 1 | Only a number: BMW has several 650 motorcycles |
| Honda | none | 1 | No model |
| Longjia | motorcycle | 2 | Not a model name |
