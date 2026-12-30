//! The run over the invented PDF and the sample of the manuals. One page is one unit of work,
//! saved as counts in its own file. A document is named `invented` or `M01` onwards, by the
//! order of the SHA-256 of the manuals: no file name leaves [`manuals`].

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use ecta_progress::{Bars, Identity, Interrupt, Progress, Run, write_atomic};
use pdfium_render::prelude::{
    PdfPage, PdfPageObject, PdfPageObjectCommon, PdfPageObjectType, PdfPageObjectsCommon,
    PdfRenderConfig, Pdfium,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::invented::{self, Invented};
use crate::measure::{Accuracy, TextCounts, accuracy, count_text, round2, sample_pages};
use crate::ocr::{LOW_CONFIDENCE, PAGE_SEGMENTATION, THREADS, Tesseract};

/// Raised when a change to the program changes what a unit holds.
const PIPELINE: &str = "1";
const PDFIUM_RENDER: &str = "0.9.8, bindings 8179";
/// A page with fewer meaningful characters than this has no usable text, and is read with OCR.
const MIN_CHARS: u32 = 25;
/// The languages of the manual pages.
const LANGUAGES: &str = "spa+eng";
/// On the invented scans each of these is measured.
const INVENTED_LANGUAGES: [&str; 3] = [LANGUAGES, "spa", "eng"];
/// The longest side of a rendered page, so that a very large page cannot fill the memory.
const MAX_SIDE: f32 = 6000.0;
const INVENTED: &str = "invented";

pub struct Config {
    pub input: PathBuf,
    pub data: PathBuf,
    pub pdfium: PathBuf,
    pub tesseract: PathBuf,
    pub pages: u32,
    pub dpi: u32,
    pub invented_dpis: Vec<u32>,
    pub ocr_timeout: Duration,
    pub restart: bool,
    pub bars: Bars,
    pub stop_after: Option<u64>,
}

/// How a run ended when it did not finish.
pub enum Stop {
    Interrupted(String),
    Failed(String),
}

pub fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn file_hash(path: &Path, what: &str) -> Result<String, String> {
    fs::read(path)
        .map(|bytes| sha256(&bytes))
        .map_err(|error| format!("reading {what} ({})", error.kind()))
}

pub fn bind(library: &Path) -> Result<Pdfium, &'static str> {
    Pdfium::bind_to_library(library)
        .map(Pdfium::new)
        .map_err(|_| "pdfium.library")
}

/// A page as gray pixels.
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub gray: Vec<u8>,
    /// Rendered below the asked resolution because of its size.
    pub capped: bool,
}

impl Image {
    fn pgm(&self) -> Vec<u8> {
        let mut out = format!("P5\n{} {}\n255\n", self.width, self.height).into_bytes();
        out.extend_from_slice(&self.gray);
        out
    }
}

pub fn render(page: &PdfPage<'_>, dpi: u32) -> Result<Image, &'static str> {
    let longest = page.width().value.max(page.height().value).max(1.0);
    let wanted = dpi as f32 / 72.0;
    let scale = wanted.min(MAX_SIDE / longest);
    let pixels = |points: f32| ((points * scale).round() as i32).max(1);
    let config = PdfRenderConfig::new()
        .set_fixed_size(pixels(page.width().value), pixels(page.height().value));
    let bitmap = page
        .render_with_config(&config)
        .map_err(|_| "pdfium.render")?;
    let gray = bitmap
        .as_rgba_bytes()
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| {
            let luma = 299 * u32::from(p[0]) + 587 * u32::from(p[1]) + 114 * u32::from(p[2]);
            (luma / 1000) as u8
        })
        .collect::<Vec<u8>>();
    let (width, height) = (bitmap.width() as u32, bitmap.height() as u32);
    if gray.len() != width as usize * height as usize {
        return Err("pdfium.bitmap");
    }
    Ok(Image {
        width,
        height,
        gray,
        capped: scale < wanted,
    })
}

/// How many images an object holds, itself or inside a form, and the area they cover.
fn images(object: &PdfPageObject<'_>, depth: u32) -> (u32, f32) {
    if object.object_type() == PdfPageObjectType::Image {
        let area = object
            .bounds()
            .map_or(0.0, |b| b.width().value.abs() * b.height().value.abs());
        return (1, area);
    }
    let Some(form) = object.as_x_object_form_object() else {
        return (0, 0.0);
    };
    if depth == 0 {
        return (0, 0.0);
    }
    (0..form.len())
        .filter_map(|index| form.get(index).ok())
        .map(|child| images(&child, depth - 1))
        .fold((0, 0.0), |(n, a), (m, b)| (n + m, a + b))
}

#[derive(Debug, Serialize, Deserialize)]
struct Ocr {
    dpi: u32,
    languages: String,
    capped: bool,
    words: u32,
    mean_confidence: Option<f64>,
    low_words: u32,
    counts: TextCounts,
    #[serde(skip_serializing_if = "Option::is_none")]
    accuracy: Option<Accuracy>,
}

/// What one unit of work saves.
#[derive(Debug, Serialize, Deserialize)]
struct Unit {
    page: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    kind: Option<String>,
    text: TextCounts,
    images: u32,
    /// The share of the page under images, which may overlap, at most 100.
    image_percent: u32,
    needs_ocr: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    text_accuracy: Option<Accuracy>,
    ocr: Vec<Ocr>,
}

#[derive(Serialize)]
struct Document<'a> {
    sha256: &'a str,
    pages_total: u32,
    pages: Vec<Unit>,
}

#[derive(Serialize)]
struct Results<'a> {
    files_skipped: u32,
    duplicates: u32,
    documents: BTreeMap<&'a str, Document<'a>>,
}

struct Source {
    name: String,
    /// `None` for the invented PDF, which is held in memory.
    path: Option<PathBuf>,
    hash: String,
    pages_total: u32,
    sample: Vec<u32>,
}

struct Manuals {
    /// By hash, so their order and names do not depend on their file names.
    by_hash: BTreeMap<String, PathBuf>,
    skipped: u32,
    duplicates: u32,
}

/// Asks Tesseract for its version, unless the user asks to stop: before, during or because
/// Ctrl+C reached Tesseract too.
async fn version(tesseract: &Tesseract, interrupt: &Interrupt) -> Result<String, Stop> {
    let step = "asking Tesseract for its version";
    go_on(interrupt, step)?;
    let asked = tokio::select! {
        asked = tesseract.version() => asked,
        () = interrupt.wait() => {
            go_on(interrupt, step)?;
            return Err(early(step.to_owned()));
        }
    };
    go_on(interrupt, step)?;
    asked.map_err(|code| early(format!("{step} ({code})")))
}

/// A failure before the run is opened, when there is no saved state to record the step in.
fn early(step: String) -> Stop {
    Stop::Failed(format!("{step}; run the same command again to resume"))
}

/// Stops between two manuals, while there is no run yet, if the user has asked to.
fn go_on(interrupt: &Interrupt, step: &str) -> Result<(), Stop> {
    if interrupt.is_set() {
        return Err(Stop::Interrupted(format!(
            "stopped while {step}; run the same command again to resume"
        )));
    }
    Ok(())
}

fn manuals(folder: &Path, bars: Bars, interrupt: &Interrupt) -> Result<Manuals, Stop> {
    let failed = |error: io::Error| early(format!("listing the manuals ({})", error.kind()));
    let mut files = Vec::new();
    let mut found = Manuals {
        by_hash: BTreeMap::new(),
        skipped: 0,
        duplicates: 0,
    };
    for entry in fs::read_dir(folder).map_err(failed)? {
        let path = entry.map_err(failed)?.path();
        let is_pdf = path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("pdf"));
        if !path.is_file() || !is_pdf {
            found.skipped += 1;
            continue;
        }
        files.push(path);
    }
    let progress = Progress::stderr(bars, Some(files.len() as u64), 0);
    for path in files {
        go_on(interrupt, "hashing the manuals")?;
        progress.begin("hashing a manual");
        let hash = file_hash(&path, "a manual").map_err(early)?;
        if found.by_hash.insert(hash, path).is_some() {
            found.duplicates += 1;
        }
        progress.advance();
    }
    progress.finish();
    Ok(found)
}

struct Spike<'a> {
    config: &'a Config,
    pdfium: &'a Pdfium,
    tesseract: Tesseract,
    invented: Invented,
}

impl Spike<'_> {
    async fn identity(&self, sources: &[Source], interrupt: &Interrupt) -> Result<Identity, Stop> {
        let config = self.config;
        let pairs = |pairs: Vec<(&str, String)>| {
            pairs
                .into_iter()
                .map(|(name, value)| (name.to_owned(), value))
                .collect::<BTreeMap<_, _>>()
        };
        let library = &config.pdfium;
        let tag = fs::read_to_string(library.with_file_name(".tag")).unwrap_or_default();
        let hash = |path: &Path, what: &str| file_hash(path, what).map_err(early);
        let data = self.tesseract.exe().with_file_name("tessdata");
        let dpis: Vec<String> = config.invented_dpis.iter().map(u32::to_string).collect();
        let files = pairs(vec![
            ("pdfium.dll", hash(library, "pdfium.dll")?),
            (
                "tesseract.exe",
                hash(self.tesseract.exe(), "tesseract.exe")?,
            ),
            (
                "spa.traineddata",
                hash(&data.join("spa.traineddata"), "spa.traineddata")?,
            ),
            (
                "eng.traineddata",
                hash(&data.join("eng.traineddata"), "eng.traineddata")?,
            ),
        ]);
        // Asked after the files are hashed: its checks of the interrupt then cover that time too,
        // and no later step before the run is opened looks at the interrupt.
        let version = version(&self.tesseract, interrupt).await?;
        let mut versions = pairs(vec![
            ("pipeline", PIPELINE.to_owned()),
            ("pdfium-render", PDFIUM_RENDER.to_owned()),
            ("pdfium", tag.trim().to_owned()),
            ("tesseract", version),
        ]);
        versions.extend(files);
        Ok(Identity {
            inputs: sources
                .iter()
                .map(|source| (source.name.clone(), source.hash.clone()))
                .collect(),
            versions,
            settings: pairs(vec![
                ("pages", config.pages.to_string()),
                ("dpi", config.dpi.to_string()),
                ("invented-dpis", dpis.join(",")),
                ("languages", LANGUAGES.to_owned()),
                ("invented-languages", INVENTED_LANGUAGES.join(",")),
                ("page-segmentation", PAGE_SEGMENTATION.to_owned()),
                ("threads", THREADS.to_owned()),
                ("min-chars", MIN_CHARS.to_string()),
                ("low-confidence", LOW_CONFIDENCE.to_string()),
                ("ocr-timeout-s", config.ocr_timeout.as_secs().to_string()),
            ]),
        })
    }

    fn sources(&self, found: &Manuals, interrupt: &Interrupt) -> Result<Vec<Source>, Stop> {
        let all = self.invented.pages.len() as u32;
        let mut sources = vec![Source {
            name: INVENTED.to_owned(),
            path: None,
            hash: sha256(&self.invented.pdf),
            pages_total: all,
            sample: (0..all).collect(),
        }];
        let manuals = found.by_hash.len() as u64;
        let progress = Progress::stderr(self.config.bars, Some(manuals), 0);
        for (number, (hash, path)) in found.by_hash.iter().enumerate() {
            let name = format!("M{:02}", number + 1);
            go_on(interrupt, &format!("opening {name}"))?;
            progress.begin(&format!("opening {name}"));
            let bytes = fs::read(path)
                .map_err(|error| early(format!("opening {name} (file: {})", error.kind())))?;
            let document = self
                .pdfium
                .load_pdf_from_byte_slice(&bytes, None)
                .map_err(|_| early(format!("opening {name} (pdfium.open)")))?;
            let pages_total = document.pages().len().max(0) as u32;
            sources.push(Source {
                name,
                path: Some(path.clone()),
                hash: hash.clone(),
                pages_total,
                sample: sample_pages(pages_total, self.config.pages),
            });
            progress.advance();
        }
        progress.finish();
        Ok(sources)
    }

    /// The work of one page, and how long its parts took. `Err` holds the code of the failure.
    async fn unit(
        &self,
        page: &PdfPage<'_>,
        number: u32,
        invented: Option<&invented::Page>,
        interrupt: &Interrupt,
    ) -> Result<Option<(Unit, BTreeMap<String, u64>)>, &'static str> {
        let millis =
            |since: Instant| u64::try_from(since.elapsed().as_millis()).unwrap_or(u64::MAX);
        let mut timings = BTreeMap::new();
        let started = Instant::now();
        let text = page.text().map_err(|_| "pdfium.text")?.all();
        timings.insert("text".to_owned(), millis(started));
        let counts = count_text(&text);
        let objects = page.objects();
        let (image_count, area) = (0..objects.len())
            .filter_map(|index| objects.get(index).ok())
            .map(|object| images(&object, 4))
            .fold((0, 0.0), |(n, a), (m, b)| (n + m, a + b));
        let page_area = (page.width().value * page.height().value).max(1.0);
        let needs_ocr = counts.chars - counts.unmapped < MIN_CHARS;
        let reference = invented.and_then(|page| page.reference.as_deref());
        let text_accuracy = reference
            .filter(|_| !needs_ocr)
            .map(|reference| accuracy(reference, &text));
        let mut ocr = Vec::new();
        let dpis = match invented {
            Some(_) => self.config.invented_dpis.clone(),
            None => vec![self.config.dpi],
        };
        let languages: &[&str] = match invented {
            Some(_) => &INVENTED_LANGUAGES,
            None => &[LANGUAGES],
        };
        for dpi in dpis.into_iter().filter(|_| needs_ocr) {
            let started = Instant::now();
            let image = render(page, dpi)?;
            let input = image.pgm();
            let render_ms = millis(started);
            timings.insert(format!("render_{dpi}"), render_ms);
            for &languages in languages {
                let started = Instant::now();
                let read = tokio::select! {
                    read = self.tesseract.read(&input, dpi, languages) => read,
                    () = interrupt.wait() => return Ok(None),
                }?;
                timings.insert(format!("ocr_{dpi}_{languages}"), millis(started));
                ocr.push(Ocr {
                    dpi,
                    languages: languages.to_owned(),
                    capped: image.capped,
                    words: read.words,
                    mean_confidence: read.mean_confidence,
                    low_words: read.low_words,
                    counts: count_text(&read.text),
                    accuracy: reference.map(|reference| accuracy(reference, &read.text)),
                });
            }
        }
        let unit = Unit {
            page: number + 1,
            kind: invented.map(|page| page.kind.to_owned()),
            text: counts,
            images: image_count,
            image_percent: (100.0 * area / page_area).round().min(100.0) as u32,
            needs_ocr,
            text_accuracy,
            ocr,
        };
        Ok(Some((unit, timings)))
    }

    /// Runs every unit that is not finished yet. `Err` is the step it stopped at.
    async fn units(
        &self,
        run: &mut Run,
        sources: &[Source],
        progress: &Progress,
        interrupt: &Interrupt,
    ) -> Result<(), Stop> {
        let folder = run.folder().to_owned();
        let mut finished_here = 0;
        for source in sources {
            let pending: Vec<u32> = source
                .sample
                .iter()
                .copied()
                .filter(|page| !run.is_done(&unit_id(&source.name, *page)))
                .collect();
            if pending.is_empty() {
                continue;
            }
            let name = &source.name;
            let failed = |step: String| Stop::Failed(step);
            let bytes = match &source.path {
                None => self.invented.pdf.clone(),
                Some(path) => fs::read(path)
                    .map_err(|e| failed(format!("opening {name} (file: {})", e.kind())))?,
            };
            if sha256(&bytes) != source.hash {
                return Err(failed(format!(
                    "opening {name} (it changed during the run)"
                )));
            }
            let document = self
                .pdfium
                .load_pdf_from_byte_slice(&bytes, None)
                .map_err(|_| failed(format!("opening {name} (pdfium.open)")))?;
            for number in pending {
                let id = unit_id(name, number);
                let step = format!("reading {name} page {}", number + 1);
                if interrupt.is_set() {
                    return Err(Stop::Interrupted(step));
                }
                progress.begin(&format!("{name} page {}", number + 1));
                let saving = |e: io::Error| failed(format!("{step} (saving: {})", e.kind()));
                run.start(&id).map_err(saving)?;
                let page = document
                    .pages()
                    .get(number as i32)
                    .map_err(|_| failed(format!("{step} (pdfium.page)")))?;
                let invented = source
                    .path
                    .is_none()
                    .then(|| &self.invented.pages[number as usize]);
                let done = self.unit(&page, number, invented, interrupt).await;
                let (unit, timings) = match done {
                    Ok(Some(done)) => done,
                    Ok(None) => return Err(Stop::Interrupted(step)),
                    // Ctrl+C reaches Tesseract too, which then fails.
                    Err(_) if interrupt.is_set() => return Err(Stop::Interrupted(step)),
                    Err(code) => return Err(failed(format!("{step} ({code})"))),
                };
                let bytes = serde_json::to_vec_pretty(&unit)
                    .map_err(|_| failed(format!("{step} (encoding)")))?;
                write_atomic(&unit_file(&folder, &id), &bytes).map_err(saving)?;
                run.finish(&id, timings).map_err(saving)?;
                progress.advance();
                finished_here += 1;
                if self.config.stop_after == Some(finished_here) {
                    interrupt.trigger();
                }
            }
        }
        Ok(())
    }
}

fn unit_id(name: &str, page: u32) -> String {
    format!("{name}-p{:03}", page + 1)
}

fn unit_file(folder: &Path, id: &str) -> PathBuf {
    folder.join("units").join(format!("{id}.json"))
}

fn read_unit(folder: &Path, id: &str) -> Result<Unit, String> {
    let bytes =
        fs::read(unit_file(folder, id)).map_err(|e| format!("gathering {id} ({})", e.kind()))?;
    serde_json::from_slice(&bytes).map_err(|_| format!("gathering {id} (unreadable)"))
}

/// Gathers the units into `results.json`, which holds counts and confidence only.
fn results(folder: &Path, sources: &[Source], found: &Manuals) -> Result<String, String> {
    let mut documents = BTreeMap::new();
    for source in sources {
        let mut pages = Vec::new();
        for page in &source.sample {
            pages.push(read_unit(folder, &unit_id(&source.name, *page))?);
        }
        documents.insert(
            source.name.as_str(),
            Document {
                sha256: &source.hash,
                pages_total: source.pages_total,
                pages,
            },
        );
    }
    let summary = summary(&documents);
    let results = Results {
        files_skipped: found.skipped,
        duplicates: found.duplicates,
        documents,
    };
    let bytes =
        serde_json::to_vec_pretty(&results).map_err(|_| "encoding the results".to_owned())?;
    write_atomic(&folder.join("results.json"), &bytes)
        .map_err(|e| format!("saving the results ({})", e.kind()))?;
    Ok(format!(
        "{summary}files skipped (not a PDF file): {}; duplicates: {}",
        found.skipped, found.duplicates
    ))
}

fn summary(documents: &BTreeMap<&str, Document<'_>>) -> String {
    let mut text = String::new();
    for (name, document) in documents {
        let pages = &document.pages;
        let confidences: Vec<f64> = pages
            .iter()
            .filter(|page| page.needs_ocr)
            .filter_map(|page| {
                let dpi = page.ocr.last()?.dpi;
                page.ocr.iter().find(|ocr| ocr.dpi == dpi)?.mean_confidence
            })
            .collect();
        let mean = if confidences.is_empty() {
            "-".to_owned()
        } else {
            round2(confidences.iter().sum::<f64>() / confidences.len() as f64).to_string()
        };
        text += &format!(
            "{name}: {} of {} pages, {} without text, mean confidence of those {mean}\n",
            pages.len(),
            document.pages_total,
            pages.iter().filter(|page| page.needs_ocr).count(),
        );
    }
    text
}

/// Seconds per page of each part, over every finished unit of the run.
fn timing_summary(run: &Run) -> String {
    let mut parts: BTreeMap<&str, (u64, u64, u64)> = BTreeMap::new();
    for timings in run.timings().values() {
        for (part, ms) in timings {
            let (count, sum, max) = parts.entry(part).or_default();
            *count += 1;
            *sum += ms;
            *max = (*max).max(*ms);
        }
    }
    parts
        .into_iter()
        .map(|(part, (count, sum, max))| {
            format!(
                "time {part}: {count} pages, {:.1} s in all, {:.0} ms each, {max} ms at most\n",
                sum as f64 / 1000.0,
                sum as f64 / count as f64
            )
        })
        .collect()
}

/// Runs the spike, or continues it. Returns what to print at the end.
pub async fn run(config: &Config, interrupt: &Interrupt) -> Result<String, Stop> {
    let started = Instant::now();
    let failed = Stop::Failed;
    let pdfium = bind(&config.pdfium).map_err(|code| early(format!("loading PDFium ({code})")))?;
    let invented = invented::generate(&pdfium)
        .map_err(|code| early(format!("making the invented PDF ({code})")))?;
    let spike = Spike {
        config,
        pdfium: &pdfium,
        tesseract: Tesseract::new(config.tesseract.clone(), config.ocr_timeout),
        invented,
    };
    let found = manuals(&config.input, config.bars, interrupt)?;
    let sources = spike.sources(&found, interrupt)?;
    let identity = spike.identity(&sources, interrupt).await?;
    let versions = identity
        .versions
        .iter()
        .chain(&identity.inputs)
        .map(|(name, value)| format!("{name}: {value}\n"))
        .collect::<String>();
    let mut run = Run::open(&config.data, identity, config.restart)
        .map_err(|error| failed(format!("opening the saved progress: {error}")))?;
    if let Some(number) = run.restart_continued() {
        eprintln!("continuing run-{number:03}, which --restart began and did not finish");
    }
    let distinct: BTreeSet<String> = sources
        .iter()
        .flat_map(|s| s.sample.iter().map(|page| unit_id(&s.name, *page)))
        .collect();
    let folder = run.folder().to_owned();
    let prepare = || -> io::Result<()> {
        fs::create_dir_all(folder.join("units"))?;
        write_atomic(&folder.join("invented.pdf"), &spike.invented.pdf)
    };
    prepare().map_err(|e| failed(run.stop(&format!("preparing the run folder ({})", e.kind()))))?;
    // A finished unit whose file is gone or spoiled is done again.
    for id in &distinct {
        if run.is_done(id) && read_unit(&folder, id).is_err() {
            run.redo(id)
                .map_err(|e| failed(run.stop(&format!("saving the state ({})", e.kind()))))?;
        }
    }
    run.set_total(distinct.len() as u64)
        .map_err(|e| failed(run.stop(&format!("saving the state ({})", e.kind()))))?;
    let progress = Progress::stderr(config.bars, Some(distinct.len() as u64), run.done_count());
    let worked = spike.units(&mut run, &sources, &progress, interrupt).await;
    progress.finish();
    worked.map_err(|stop| match stop {
        Stop::Interrupted(step) => Stop::Interrupted(run.stop(&step)),
        Stop::Failed(step) => Stop::Failed(run.stop(&step)),
    })?;
    let summary = results(&folder, &sources, &found).map_err(|step| failed(run.stop(&step)))?;
    run.complete()
        .map_err(|e| failed(run.stop(&format!("saving the state ({})", e.kind()))))?;
    Ok(format!(
        "{versions}{summary}\n{}this run took {:.1} s",
        timing_summary(&run),
        started.elapsed().as_secs_f64()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn an_interruption_stops_the_hashing_of_the_manuals() {
        let folder = std::env::temp_dir().join(format!("spike-hash-{}", std::process::id()));
        fs::create_dir_all(&folder).expect("creates");
        fs::write(folder.join("invented.pdf"), "not read").expect("writes");
        let interrupt = Interrupt::listen();
        interrupt.trigger();
        let found = manuals(&folder, Bars::Off, &interrupt);
        fs::remove_dir_all(&folder).expect("removes");
        assert!(matches!(found, Err(Stop::Interrupted(_))));
    }

    fn triggered() -> Interrupt {
        let interrupt = Interrupt::listen();
        interrupt.trigger();
        interrupt
    }

    fn stopped_while(result: Result<impl Sized, Stop>, step: &str) -> bool {
        matches!(result, Err(Stop::Interrupted(message)) if message.contains(step))
    }

    #[tokio::test]
    async fn an_interruption_stops_the_opening_of_the_manuals() {
        let nowhere = PathBuf::from("no-such-file");
        let config = config(nowhere.clone(), nowhere.clone());
        let spike = spike(&config, bound());
        let found = Manuals {
            by_hash: BTreeMap::from([("hash".to_owned(), nowhere)]),
            skipped: 0,
            duplicates: 0,
        };
        // The file is not there: opening it would end in another failure.
        let opened = spike.sources(&found, &triggered());
        assert!(stopped_while(opened, "opening M01"));
    }

    #[tokio::test]
    async fn an_interruption_is_seen_while_tesseract_gives_its_version() {
        let exe = std::env::var_os("TESSERACT_PATH").map_or_else(
            || PathBuf::from(r"C:\Program Files\Tesseract-OCR\tesseract.exe"),
            PathBuf::from,
        );
        let tesseract = Tesseract::new(exe, Duration::from_secs(60));
        // Before the call.
        let version = version(&tesseract, &triggered()).await;
        assert!(stopped_while(version, "asking Tesseract"));
        // During it: the signal arrives once the call is waiting for the program.
        let interrupt = Interrupt::listen();
        let later = interrupt.clone();
        tokio::spawn(async move { later.trigger() });
        let version = super::version(&tesseract, &interrupt).await;
        assert!(stopped_while(version, "asking Tesseract"));
    }

    /// A folder with a script that stands in for `tesseract.exe`.
    fn stand_in(name: &str, script: &str) -> (PathBuf, PathBuf) {
        let folder = std::env::temp_dir().join(format!("spike {name} {}", std::process::id()));
        fs::create_dir_all(&folder).expect("creates");
        let exe = folder.join("tesseract.cmd");
        fs::write(&exe, script).expect("writes");
        (folder, exe)
    }

    #[tokio::test]
    async fn an_interruption_is_seen_while_tesseract_does_not_answer() {
        let (folder, exe) = stand_in("hangs", "@ping -n 15 127.0.0.1 >nul\r\n");
        let tesseract = Tesseract::new(exe, Duration::from_secs(60));
        let interrupt = Interrupt::listen();
        let later = interrupt.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(500)).await;
            later.trigger();
        });
        let started = Instant::now();
        let version = version(&tesseract, &interrupt).await;
        let waited = started.elapsed();
        fs::remove_dir_all(&folder).expect("removes");
        assert!(stopped_while(version, "asking Tesseract"));
        assert!(waited < Duration::from_secs(8), "waited {waited:?}");
    }

    /// The checks around `tesseract --version` cover the hashing of the files only if the files
    /// are hashed first: no later step before the run is opened looks at the interrupt.
    #[tokio::test]
    async fn tesseract_is_asked_for_its_version_after_the_files_are_hashed() {
        let (folder, exe) = stand_in("order", "@echo x>\"%~dp0asked\"\r\n");
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let library = root.join("vendor/pdfium/pdfium.dll");
        // No program hashes a language file that is not there.
        let config = config(library, exe.clone());
        let pdfium = bound();
        let spike = spike(&config, pdfium);
        let identity = spike.identity(&[], &Interrupt::listen()).await;
        let asked = folder.join("asked").exists();
        fs::remove_dir_all(&folder).expect("removes");
        assert!(matches!(identity, Err(Stop::Failed(step)) if step.contains("spa.traineddata")));
        assert!(!asked, "asked before the files were hashed");
    }

    /// PDFium can be bound once in a process.
    fn bound() -> &'static Pdfium {
        static BOUND: std::sync::OnceLock<Pdfium> = std::sync::OnceLock::new();
        BOUND.get_or_init(|| {
            let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
            bind(&root.join("vendor/pdfium/pdfium.dll")).expect("binds")
        })
    }

    fn config(pdfium: PathBuf, tesseract: PathBuf) -> Config {
        let nowhere = PathBuf::from("no-such-file");
        Config {
            input: nowhere.clone(),
            data: nowhere,
            pdfium,
            tesseract,
            pages: 1,
            dpi: 150,
            invented_dpis: vec![150],
            ocr_timeout: Duration::from_secs(60),
            restart: false,
            bars: Bars::Off,
            stop_after: None,
        }
    }

    fn spike<'a>(config: &'a Config, pdfium: &'a Pdfium) -> Spike<'a> {
        Spike {
            config,
            pdfium,
            tesseract: Tesseract::new(config.tesseract.clone(), config.ocr_timeout),
            invented: Invented {
                pdf: Vec::new(),
                pages: Vec::new(),
            },
        }
    }

    /// The recorded version of `pdfium-render` is typed by hand: it must be the locked one.
    #[test]
    fn the_recorded_pdfium_render_is_the_one_in_use() {
        let after = |text: &str, mark: &str, end: char| {
            let start = text.find(mark).expect("the mark") + mark.len();
            text[start..].split(end).next().expect("a value").to_owned()
        };
        let lock = include_str!("../../Cargo.lock").replace('\r', "");
        let version = after(&lock, "name = \"pdfium-render\"\nversion = \"", '"');
        let manifest = include_str!("../../Cargo.toml");
        let bindings = after(manifest, "\"pdfium_", '"');
        assert_eq!(PDFIUM_RENDER, format!("{version}, bindings {bindings}"));
    }
}
