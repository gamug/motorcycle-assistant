# Spike: text of PDF pages through PDFium

TASK-025 (WI-008). The companion report is [ocr.md](ocr.md).

## Question

Does `pdfium-render`, whose newest bindings target build 8179, work with our PDFium 8244? Are accents, tables and two columns in usable order? How do we detect a page without text? How many pages per second?

## Command

```bash
cargo run --release --locked --manifest-path crates/spikes/Cargo.toml -p spike-pdf-ocr
cargo run --release --locked --manifest-path crates/spikes/Cargo.toml -p spike-pdf-ocr -- status
```

The same command resumes a stopped run. Changed inputs, versions or settings stop it; `--restart` begins again in a new folder under `data/spike-pdf-ocr/`, unless the newest run is unfinished and has the same inputs, versions and settings; then it continues that run and says so. The result file, `results.json`, holds counts and confidence only; timings are in `state.json`. Neither holds text or file names.

## Versions and hashes

| Item | Version | SHA-256 |
| :--- | :--- | :--- |
| `pdfium-render` crate | 0.9.8, `pdfium_8179` bindings | `f47347da074ecde615df259c123f1c3251ba5f5b518fbf4b011e28174320efa0` |
| `pdfium.dll` | chromium/8244 | `f8cea576810eeec19bb58c26a9119759c50d9e418d6be39057e6b1437ef7f760` |
| Invented PDF, 17 pages | made by the spike | `d45838e62a3c89107446e61879b13a4b5c98278dfa87536ffa1cbfb6f3427dbc` |

The crate's hash is its checksum in `crates/spikes/Cargo.lock`. The spike records its own pipeline version, 1, with the saved progress.

Manuals, named by the order of their SHA-256:

| Manual | SHA-256 |
| :--- | :--- |
| M01 | `018c202ee6370d0fd4d0f2be5effc865f87cb7b48853e07f953c6b8256ec344a` |
| M02 | `1eafb8a51d7c2e62373525376414d615a93b1dae0b668f7e041434df29728d33` |
| M03 | `2109e3c437243c737952bbf7477509475f217384edd1cbcde12f4d8a714e5a4b` |
| M04 | `279c43c68cad769aa1dc02d410ea4a84feee161d11ce3434bf2dfd1d175357e5` |
| M05 | `2ac9de0df3a9ee8eeadfcf9be304acfebaf04cdab88a3498bfa42ac50c31e146` |
| M06 | `2c07ad571d28b887bbdbc650762e6be04fffb2775a52f44ca54822162a5a1c91` |
| M07 | `7ce53aff9b74517b46a29dd39007b9b2c0f9660ad63e3ab1484a422e29150faf` |
| M08 | `9081779051cfb1218d4088c2afcdc3d374f2f191fc7e84f919ac1351cdec77d2` |
| M09 | `a09c89267659bcc0387cf2966e9051fe96692fb20b1b5b49f1687c501744dd26` |
| M10 | `db2b38e4b93b2aac2796f3401918768c1b8aa926a835e5d6b74252b193366978` |
| M11 | `e681f22fd570af8fadc06f645d7f9b0b9b766f781fb7b1d4b849c3c7c1ebaf3e` |

## Machine

Windows 11 Pro, AMD Ryzen 7 7735HS (16 logical processors), 31.2 GB of memory. Release build, one page at a time.

## Sample

Up to 20 pages of each manual, each in the middle of one of 20 equal parts of it: 203 of 2,220 pages. No file was skipped or failed to open, and there were no duplicates.

## Results

### The bindings work with PDFium 8244

Every document opened, and text extraction, page objects and rendering worked, with no error on any page. Only those calls were tried.

### Accents and order, on the invented pages

| Page | Characters right | Numbers | Accented letters | Lines kept whole |
| :--- | ---: | ---: | ---: | ---: |
| Spanish text | 100 % | 11 of 11 | 25 of 25 | 12 of 12 |
| English text | 100 % | 11 of 11 | none | 12 of 12 |
| Torque table, written row by row | 100 % | 36 of 36 | 4 of 4 | 13 of 13 |
| Torque table, written column by column | 24.48 % | 36 of 36 | 4 of 4 | 0 of 13 |
| Two columns, written column by column | 100 % | 3 of 3 | 3 of 3 | 20 of 20 |
| Two columns, written line by line across | 31.59 % | 3 of 3 | 3 of 3 | 0 of 20 |

Characters and accents come out exactly. **The order is the order in which the PDF writes the text, not the order on the page.** A table or two columns are usable only when the program that made the PDF wrote them in reading order. The spike did not measure how often the manuals do, because their pages have no reference text.

The invented pages use a standard font with a known encoding. A manual with its own font encoding can give wrong characters; `unmapped` below catches only some of those cases.

### The sample of the manuals

"Characters" are those that are not white space.

| Manual | Pages | Sampled | Without text | Median characters | Accented among letters | Pages with unmapped characters |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: |
| M01 | 48 | 20 | 20 | 0 | (no text) | 0 |
| M02 | 84 | 20 | 2 | 673 | 2.01 % | 1 |
| M03 | 62 | 20 | 0 | 712 | 0 % | 0 |
| M04 | 50 | 20 | 20 | 0 | (no text) | 0 |
| M05 | 297 | 20 | 0 | 964 | 2.12 % | 1 |
| M06 | 48 | 20 | 0 | 2,153 | 1.86 % | 0 |
| M07 | 255 | 20 | 0 | 52,496 | 0 % | 0 |
| M08 | 715 | 20 | 3 | 383 | 0 % | 7 (17 characters) |
| M09 | 126 | 20 | 0 | 1,115 | 2.10 % | 15 (123 characters) |
| M10 | 3 | 3 | 0 | 830 | 1.74 % | 0 |
| M11 | 532 | 20 | 20 | 0 | (no text) | 0 |

- **M01, M04 and M11 are scans.** All their sampled pages lack text, and they hold 630 of the 2,220 pages.
- **M07 has about 52,000 characters on a typical page, but a median of 674 letters and 44 digits.** Almost all of its characters are neither. The spike did not find out what they are. They must be looked at before M07 is cut into passages.
- **M10's three pages have text under an image that covers the whole page.** This may be an earlier OCR of a scan, whose quality is unknown.
- M03, M07 and M08 have no accented letter in the sample. They may be in English; the spike does not detect the language.

### A page without text

A page has no usable text when it has fewer than 25 meaningful characters (all characters but white space and unmapped ones). In the sample the separation is wide: 62 pages had 0, 3 pages had 1 to 24, and none had 25 to 99. Any limit in that gap gives the same answer on this sample. 65 pages (32 %) need OCR.

The share of the page under images does not work as the test. If "scanned" meant images over at least 90 % of the page, it would miss all 20 sampled pages of M01 (their median is 68 %) and 2 of the 20 of M11 (the lowest has 87 %).

### Speed

Text extraction took 0.3 to 0.7 s for the 203 manual pages and the 17 invented ones, in four runs: 1.5 to 3 ms a page, 47 ms at most. This does not include opening and hashing the documents. Extraction is not what limits ingestion; OCR is ([ocr.md](ocr.md)).

## Result

PDFium through `pdfium-render` 0.9.8 is fit for the text layer: exact characters and accents, fast, and a reliable test for pages without text. It does not give reading order.

With the code of commit `5a7f1be`, a run started from a folder outside the repository, stopped by `--stop-after` after 100 of 220 pages and resumed with the same command, gave the result file with SHA-256 `3314dc966c6dbe6e8f837c666fb382a649e44cbfbda31f2356145a48943abff0`. Its saved run is in the Git-ignored `data/spike-pdf-ocr-final-r3/` of the machine that ran it. The program changed after that commit only in the order in which it checks its tools before a run, which changes nothing a page's unit holds; the sample was not run again. Earlier versions of the program gave the same file: in a run that a crash of Windows stopped after 8 pages and that was then resumed, and in two uninterrupted runs from other working folders, which took 8.2 and 4.0 minutes.

The program reads no line-ending setting: the manuals and PDFium are binary, and it writes its files with LF. So the runs on the sample varied only the working folder. The tests also end the one text file it reads, PDFium's tag file, with CR and LF, and get the same results.

## What WI-010 should do

1. Treat a page with fewer than 25 meaningful characters as needing OCR.
2. Not trust the extraction order for tables and columns. PDFium also gives the position of each character; ordering by position needs its own design and test.
3. Look at what M07's extra characters are, and filter them.
4. Decide whether text under a full-page image (M10) is kept or read again.
5. Report unmapped characters per page (M09 and M08 have some).
6. Record a page that always fails, with its reason, and go on with the others. The spike stops at such a page, and every run after it stops there too. No page of the sample failed.
7. Adopting `pdfium-render` in the product needs its own ADR (`adr-013` lists it for trial only).
