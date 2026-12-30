# Spike: OCR of scanned pages through Tesseract

TASK-025 (WI-008). The command, the machine, the manuals (M01 to M11 with their SHA-256) and the sample are in [pdf-text.md](pdf-text.md).

## Question

What is the character and number accuracy in Spanish and English? Is Tesseract's confidence good enough to flag bad pages? Which resolution is best? How many seconds a page? What must the installer carry?

## Method

- `tesseract.exe` runs as a child process through `ecta-resilience`: 120 s limit, one thread, one page at a time. The image goes through its standard input, its error output is discarded, and the TSV comes back through its standard output.
- Accuracy is measured only on invented scans, because the real pages have no reference text. PDFium renders an invented text page, which is then tilted, blurred and given noise. There are three grades: **fair** (300 dpi, light noise), **weak** (150 dpi, blurred, low contrast) and **poor** (120 dpi, heavier noise, barely readable by any setting). The middle grade was added and tuned after a first look at the results: the fair scans read well and the poor ones not at all, so its noise and contrast were set until it gave something in between. It is therefore not an independent sample of bad scans.
- Invented scans are read at 150, 200, 300 and 400 dpi with `spa+eng`, `spa` and `eng`. Manual pages without text are read once, at 200 dpi with `spa+eng`.

| Item | Version | SHA-256 |
| :--- | :--- | :--- |
| `tesseract.exe` | 5.5.0.20241111 (UB Mannheim installer) | `ccd044d6cf16eaaad151260e1fcc5e3e1504cd1b8644e940b4f7ae3e315dd0d3` |
| `spa.traineddata` | of that installer | `0b0fcbb4665189e01ab8019e591f014dd7260460de072543edd4b2cb4ede7c96` |
| `eng.traineddata` | of that installer | `7d4322bd2a7749724879683fc3912cb542f19906c83bcc1a52132556427170b2` |

## Accuracy

Characters right, then numbers found, on the fair scans with `spa+eng`:

| Scan | 150 dpi | 200 dpi | 300 dpi | 400 dpi |
| :--- | :--- | :--- | :--- | :--- |
| Spanish text | 98.7 %, 11 of 11 | 98.6 %, 11 of 11 | 97.9 %, 11 of 11 | 96.5 %, 10 of 11 |
| English text | 99.9 %, 11 of 11 | 99.7 %, 11 of 11 | 99.7 %, 11 of 11 | 96.8 %, 11 of 11 |
| Torque table | 96.9 %, 31 of 36 | 97.2 %, 30 of 36 | 96.9 %, 33 of 36 | 83.9 %, 26 of 36 |
| Two columns | 100 %, 3 of 3 | 99.8 %, 3 of 3 | 99.6 %, 3 of 3 | 30.5 %, 3 of 3 |

- **Text is read well, tables less so.** Even on a fair scan, 3 to 6 of the 36 numbers of the torque table are wrong or missing.
- **The language set decides the accents.** Of the 25 accented letters of the fair Spanish scan, `spa` reads all 25 at 150 to 300 dpi, `spa+eng` 13 to 20, and `eng` 4. On English, `eng` and `spa+eng` are alike and `spa` is a little worse.
- **On weak scans no setting is good.** With `spa+eng`, characters are 73 to 79 % on the Spanish text, 61 to 96 % on the English text and 1 to 15 % on the table, where at most 2 of 36 numbers survive. `spa` alone does worse than `spa+eng` there.
- **Poor scans give nothing usable**: no words at all, or a few words of noise.
- Two columns come out column after column, except at 400 dpi, where they are read across the page.

## Is the confidence good enough to flag bad pages?

It catches pages that are very bad, not pages that are subtly wrong.

| Invented scans, `spa+eng` | Mean confidence | Characters right |
| :--- | :--- | :--- |
| Fair, 150 to 300 dpi | 91 to 95 | 96 to 100 % |
| Fair, 400 dpi | 78 to 92 | 30 to 97 % |
| Weak text | 61 to 85 | 61 to 96 % |
| Weak table and poor | no words, or 12 to 53 | 0 to 15 % |

- A confidence near 90 does not mean that the numbers are right: the fair table has 91 to 93 with 3 to 6 numbers lost.
- It does not see a wrong reading order: the two columns at 400 dpi have 85 with 30 % of the characters in place.
- It does not see lost accents: the Spanish scan at 300 dpi has 93 with 13 of 25.
- An unreadable page can give no words, and so no confidence at all. That must count as a bad page, not as a page without text.

On the 65 manual pages read with OCR:

| Mean confidence | No words | Under 50 | 50 to 70 | 70 to 80 | 80 to 90 | 90 and over |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: |
| Pages | 3 | 1 | 1 | 8 | 37 | 15 |

| Manual | Pages read | Median confidence | Pages under 80 or with no words |
| :--- | ---: | ---: | ---: |
| M01 | 20 | 85.7 | 1 |
| M02 | 2 | 42.4 (one page; the other has no words) | 2 |
| M04 | 20 | 82.7 | 5 |
| M08 | 3 | 82.1 | 2 |
| M11 | 20 | 91.7 | 3 |

A page with no words may also be blank or only a drawing. Whether the real pages were read correctly is not known.

## Best resolution

150 to 200 dpi. 300 dpi is no better on these scans and takes longer; 400 dpi is clearly worse and slowest. The run uses **200 dpi** for manual pages. The limit of this answer: the invented scans are clean 11-point Helvetica with added noise, and a manual with smaller print may need more.

## Seconds a page

Rendering at 200 dpi and reading with `spa+eng`, on the 65 manual pages, in four runs of the same work on the same machine:

| Run | Mean | Median | At most |
| :--- | ---: | ---: | ---: |
| Resumed after the crash | 2.9 s | 2.5 s | 10.0 s |
| Fresh, from another folder | 2.8 s | 2.5 s | 9.8 s |
| Fresh, later | 1.4 s | 1.3 s | 5.3 s |
| Final code, stopped and resumed | 1.4 s | 1.2 s | 5.3 s |

Rendering is 0.03 to 0.05 s of it. **Plan with 1.4 to 2.9 s a page.** Text extraction differed by the same factor, so the difference is in the speed of the machine at the time; its cause was not looked into.

Estimated for all 11 manuals, one page at a time: each manual's share of sampled pages without text, times its page count, gives about **745 pages** that need OCR (630 in M01, M04 and M11, 107 in M08, 8 in M02). At each manual's own mean time they take **17 to 35 minutes**. The share of the whole sample, 65 of 203, would give 711 pages, but it counts a 3-page manual like a 715-page one. Running pages in parallel was not tried.

## What the installer must carry

Sizes here are decimal: 1 MB is 1,000,000 bytes. The installation on this machine is 108.5 MB (103.4 MiB, which TASK-025 rounds to 104 MB), of which 33.4 MB is language data. The spike needs **37 files, 48.4 MB**:

- `tesseract.exe` and the 34 DLLs it imports, directly or through one another (26.1 MB with the program): `libarchive-13`, `libb2-1`, `libbrotlicommon`, `libbrotlidec`, `libbz2-1`, `libcrypto-3-x64`, `libcurl-4`, `libdeflate`, `libexpat-1`, `libgcc_s_seh-1`, `libgif-7`, `libiconv-2`, `libidn2-0`, `libintl-8`, `libjbig-0`, `libjpeg-8`, `libleptonica-6`, `libLerc`, `liblz4`, `liblzma-5`, `libopenjp2-7`, `libpng16-16`, `libpsl-5`, `libsharpyuv-0`, `libssh2-1`, `libstdc++-6`, `libtesseract-5`, `libtiff-6`, `libunistring-5`, `libwebp-7`, `libwebpmux-3`, `libwinpthread-1`, `libzstd`, `zlib1`;
- `tessdata/spa.traineddata` (18.3 MB) and `tessdata/eng.traineddata` (4.1 MB).

Checked by copying only these files to an empty folder and running the invented pages with that copy, with the installation out of `PATH`. No configuration file and no `osd.traineddata` are needed with these settings.

PDFium adds `pdfium.dll`, 7.9 MB.

WI-019 decides what ships, including the licences of each of these libraries, which this spike did not review. Only ingestion needs Tesseract.

## Result

Tesseract reads fair scans of running text well enough to search them. It is not reliable enough for numbers in tables, and its confidence does not reveal the wrong ones. For a product whose answers must cite exact technical values, OCR text stays flagged, and the cited page is what the mechanic checks.

## What WI-010 should do

1. Read pages without text at 200 dpi.
2. Choose the language per manual (`spa` for Spanish, `eng` or `spa+eng` for English); `spa+eng` loses accents on Spanish. How the language is known needs a decision.
3. Flag every page read with OCR, and report those with a mean confidence under 80 or with no words.
4. Measure the numbers in real tables by comparing a few pages by hand, which only a person may do.
5. Expect 17 to 35 minutes of OCR for the current manuals, so it must show progress and resume, with `ecta-progress`.
6. Review the licences of the Tesseract files before WI-019 ships them.
