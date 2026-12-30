//! Fetches the model files. It continues a partial file, checks each file's SHA-256 and renames
//! it into place only then. It sends no key: the model is public.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use ecta_progress::{Bars, Identity, Interrupt, Progress, Run};
use ecta_resilience::{Error, Failure, Policy, Resilient, Verdict};
use reqwest::header::{CONTENT_RANGE, RANGE};
use reqwest::{Client, Response, StatusCode};
use sha2::{Digest, Sha256};
use tokio::sync::Mutex;

use crate::manifest::{Manifest, ModelFile};
use crate::{Stop, hex};

const MIB: u64 = 1024 * 1024;
/// Requests that may bring nothing new before the run gives up. Each is one request: the waits
/// and the repeats are here, not in `ecta-resilience` as well.
const ATTEMPTS: u32 = 4;

pub struct Config {
    pub manifest: Manifest,
    pub model: PathBuf,
    /// Where the saved progress is kept.
    pub state: PathBuf,
    /// The longest time without an answer or new bytes. The whole download has no limit.
    pub idle_timeout: Duration,
    pub retry_wait: Duration,
    pub restart: bool,
    pub bars: Bars,
    /// The time between plain progress lines.
    pub progress_interval: Duration,
    /// Interrupts after this many bytes of this run, for the tests.
    pub stop_after_bytes: Option<u64>,
}

enum Call {
    Connect,
    Status(u16),
    Stream,
}

fn classify(call: &Call) -> Verdict {
    let (failure, code, result_code) = match call {
        Call::Connect => (Failure::Busy, "model.connect", None),
        Call::Status(status) if *status == 408 || *status == 429 || *status >= 500 => {
            (Failure::Busy, "model.http", Some(u32::from(*status)))
        }
        Call::Status(status) => (Failure::Refused, "model.http", Some(u32::from(*status))),
        // A broken answer cannot be read further: the next attempt asks again.
        Call::Stream => (Failure::Unavailable, "model.stream", None),
    };
    Verdict {
        failure,
        code,
        result_code,
    }
}

/// The code to show. It never holds the text of an error, which may name an address.
fn code(error: &Error<Call>) -> String {
    match error {
        Error::Open => "model.unavailable".to_owned(),
        Error::TimedOut => "model.timed_out".to_owned(),
        Error::Failed(Call::Status(status)) => format!("model.http.{status}"),
        Error::Failed(call) => classify(call).code.to_owned(),
    }
}

/// Why one file did not arrive.
enum Missed {
    Interrupted,
    /// Stopped while a whole replacement file was being checked.
    InterruptedCheck,
    /// Another attempt may bring the rest.
    Again(String),
    Failed(String),
}

fn saving(error: io::Error) -> Missed {
    Missed::Failed(format!("saving: {}", error.kind()))
}

/// The count of MiB shown, which only moves forward.
struct Shown {
    progress: Progress,
    done: u64,
}

impl Shown {
    fn new(config: &Config, total_bytes: u64, done_bytes: u64) -> Self {
        let (total, done) = (Some(total_bytes.div_ceil(MIB)), done_bytes / MIB);
        let progress = if config.bars == Bars::Off {
            Progress::plain(total, done, config.progress_interval, io::stderr())
        } else {
            Progress::stderr(config.bars, total, done)
        };
        Self { progress, done }
    }

    fn reach(&mut self, mib: u64) {
        while self.done < mib {
            self.progress.advance();
            self.done += 1;
        }
    }
}

/// The SHA-256 of a file, read in pieces so that an interruption is seen and progress moves.
/// `None` if it was interrupted.
fn hash_file(
    path: &Path,
    interrupt: &Interrupt,
    mut read: impl FnMut(u64),
) -> io::Result<Option<String>> {
    let mut file = File::open(path)?;
    let mut digest = Sha256::new();
    let mut buffer = vec![0; MIB as usize];
    loop {
        if interrupt.is_set() {
            return Ok(None);
        }
        let count = file.read(&mut buffer)?;
        if count == 0 {
            return Ok(Some(hex(digest)));
        }
        digest.update(&buffer[..count]);
        read(count as u64);
    }
}

fn absent(error: io::Error) -> io::Result<()> {
    if error.kind() == io::ErrorKind::NotFound {
        Ok(())
    } else {
        Err(error)
    }
}

fn length(path: &Path) -> u64 {
    fs::metadata(path)
        .ok()
        .filter(fs::Metadata::is_file)
        .map_or(0, |found| found.len())
}

/// The partial file carries the start of the pinned hash: bytes of another content are never
/// continued.
fn part_file(target: &Path, file: &ModelFile) -> PathBuf {
    let mut name = target.as_os_str().to_owned();
    let hash = file.sha256.get(..8).unwrap_or(&file.sha256);
    name.push(format!(".{hash}.part"));
    PathBuf::from(name)
}

/// Where a whole file goes while there is a partial one.
fn beside(part: &Path) -> PathBuf {
    let mut name = part.as_os_str().to_owned();
    name.push(".new");
    PathBuf::from(name)
}

struct Fetcher<'a> {
    config: &'a Config,
    interrupt: &'a Interrupt,
    client: Client,
    calls: Resilient,
    /// Bytes received in this run.
    received: u64,
}

impl Fetcher<'_> {
    async fn request(&self, file: &ModelFile, from: u64) -> Result<Response, Missed> {
        let manifest = &self.config.manifest;
        let url = format!(
            "{}/resolve/{}/{}",
            manifest.base_url, manifest.revision, file.path
        );
        let asked = self.calls.run("model.request", classify, || {
            let mut request = self.client.get(&url);
            if from > 0 {
                request = request.header(RANGE, format!("bytes={from}-"));
            }
            async move {
                let response = request.send().await.map_err(|_| Call::Connect)?;
                if response.status().is_success() {
                    Ok(response)
                } else {
                    Err(Call::Status(response.status().as_u16()))
                }
            }
        });
        tokio::select! {
            asked = asked => asked.map_err(|error| match &error {
                Error::Failed(call) if classify(call).failure == Failure::Refused => {
                    Missed::Failed(code(&error))
                }
                _ => Missed::Again(code(&error)),
            }),
            () = self.interrupt.wait() => Err(Missed::Interrupted),
        }
    }

    /// One request. Its bytes are appended to the partial file. A whole file sent in answer to a
    /// request for the rest goes beside it, and replaces it only once it is the pinned one.
    async fn attempt(
        &mut self,
        file: &ModelFile,
        part: &Path,
        shown: &mut Shown,
        before: u64,
    ) -> Result<(), Missed> {
        let mut have = length(part);
        let response = match self.request(file, have).await {
            // The server holds no more than is already here, and that is less than the file.
            Err(Missed::Failed(why)) if why == "model.http.416" => {
                fs::remove_file(part).or_else(absent).map_err(saving)?;
                return Err(Missed::Failed("model.size".to_owned()));
            }
            response => response?,
        };
        let mut replacing = false;
        if have > 0 && response.status() == StatusCode::PARTIAL_CONTENT {
            let starts = format!("bytes {have}-");
            let range = response.headers().get(CONTENT_RANGE);
            if !range.is_some_and(|range| range.as_bytes().starts_with(starts.as_bytes())) {
                return Err(Missed::Failed("model.range".to_owned()));
            }
        } else {
            // The server sends the whole file.
            replacing = have > 0;
            have = 0;
        }
        if response
            .content_length()
            .is_some_and(|length| length > file.size - have)
        {
            if !replacing {
                fs::remove_file(part).or_else(absent).map_err(saving)?;
            }
            return Err(Missed::Failed("model.size".to_owned()));
        }
        if !replacing {
            return self
                .receive(response, file, part, have, shown, before)
                .await;
        }
        let new = beside(part);
        let got = self.receive(response, file, &new, 0, shown, before).await;
        if got.is_err() {
            fs::remove_file(&new).or_else(absent).map_err(saving)?;
            return got;
        }
        self.promote(file, &new, part, shown)
    }

    /// Puts a whole replacement in the place of the partial file if it is the pinned file, and
    /// removes it if it is not. Stopped or unable to tell, it leaves both as they are.
    fn promote(
        &self,
        file: &ModelFile,
        new: &Path,
        part: &Path,
        shown: &Shown,
    ) -> Result<(), Missed> {
        match self.checked(file, new, shown).map_err(saving)? {
            Some(hash) if hash == file.sha256 => fs::rename(new, part).map_err(saving),
            Some(_) => {
                fs::remove_file(new).map_err(saving)?;
                Err(Missed::Failed("model.checksum".to_owned()))
            }
            None => Err(Missed::InterruptedCheck),
        }
    }

    /// Writes the body into a file, after the `have` bytes it keeps.
    async fn receive(
        &mut self,
        response: Response,
        file: &ModelFile,
        into: &Path,
        mut have: u64,
        shown: &mut Shown,
        before: u64,
    ) -> Result<(), Missed> {
        // Not `append`: Windows does not let such a file be shortened.
        let mut out = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(into)
            .map_err(saving)?;
        out.set_len(have).map_err(saving)?;
        out.seek(SeekFrom::Start(have)).map_err(saving)?;
        let response = Arc::new(Mutex::new(response));
        // Nothing is read after the last byte, so that a stop asked for then is seen by the check.
        while have < file.size {
            let next = self.calls.run("model.stream", classify, || {
                let response = response.clone();
                async move {
                    response
                        .lock()
                        .await
                        .chunk()
                        .await
                        .map_err(|_| Call::Stream)
                }
            });
            let chunk = tokio::select! {
                next = next => next.map_err(|error| Missed::Again(code(&error)))?,
                () = self.interrupt.wait() => return Err(Missed::Interrupted),
            };
            let Some(chunk) = chunk else { break };
            have += chunk.len() as u64;
            if have > file.size {
                drop(out);
                fs::remove_file(into).map_err(saving)?;
                return Err(Missed::Failed("model.size".to_owned()));
            }
            out.write_all(&chunk).map_err(saving)?;
            shown.reach((before + have) / MIB);
            self.received += chunk.len() as u64;
            if self
                .config
                .stop_after_bytes
                .is_some_and(|stop| self.received >= stop)
            {
                self.interrupt.trigger();
            }
            if self.interrupt.is_set() && have < file.size {
                return Err(Missed::Interrupted);
            }
        }
        out.sync_all().map_err(saving)?;
        if have < file.size {
            // Ended in order and too soon: what arrived is kept, and the rest is asked for.
            return Err(Missed::Again("model.short".to_owned()));
        }
        Ok(())
    }

    /// The SHA-256 of a fetched file, showing how far the reading is. `None` if interrupted.
    fn checked(&self, file: &ModelFile, at: &Path, shown: &Shown) -> io::Result<Option<String>> {
        let (path, total) = (&file.path, file.size.div_ceil(MIB));
        let mut read = 0;
        shown.progress.begin(&format!("checking {path} (MiB)"));
        hash_file(at, self.interrupt, |count| {
            read += count;
            let done = read.div_ceil(MIB);
            shown
                .progress
                .begin(&format!("checking {path} (MiB, {done} of {total})"));
        })
    }

    /// Fetches what is missing of one file, checks it and renames it into place. `Err` holds the
    /// step it stopped at and why.
    async fn fetch(
        &mut self,
        file: &ModelFile,
        target: &Path,
        shown: &mut Shown,
        before: u64,
    ) -> Result<bool, Stop> {
        let path = &file.path;
        let fetching = format!("fetching {path}");
        let checking = format!("checking {path}");
        let stop = |step: &str, missed: Missed| match missed {
            Missed::Interrupted => Stop::Interrupted(step.to_owned()),
            Missed::InterruptedCheck => Stop::Interrupted(checking.clone()),
            Missed::Again(why) | Missed::Failed(why) => Stop::Failed(format!("{step} ({why})")),
        };
        let failed = |error: io::Error| stop(&fetching, saving(error));
        let part = part_file(target, file);
        if let Some(folder) = target.parent() {
            fs::create_dir_all(folder).map_err(failed)?;
        }
        // Left by a run that was stopped while a whole file replaced the partial one: a complete
        // one is checked, anything else is removed.
        let new = beside(&part);
        if length(&new) == file.size {
            match self.promote(file, &new, &part, shown) {
                // Removed; the partial file is continued.
                Ok(()) | Err(Missed::Failed(_)) => {}
                Err(missed) => return Err(stop(&checking, missed)),
            }
        } else {
            fs::remove_file(&new).or_else(absent).map_err(failed)?;
        }
        if length(&part) > file.size {
            fs::remove_file(&part).map_err(failed)?;
        }
        shown.progress.begin(&format!("{fetching} (MiB)"));
        let asked = length(&part) < file.size;
        let (mut best, mut fruitless, mut wait) = (length(&part), 0, self.config.retry_wait);
        while length(&part) < file.size {
            if self.interrupt.is_set() {
                return Err(Stop::Interrupted(fetching.clone()));
            }
            match self.attempt(file, &part, shown, before).await {
                Ok(()) => {}
                Err(Missed::Again(why)) => {
                    if length(&part) > best {
                        (best, fruitless, wait) = (length(&part), 0, self.config.retry_wait);
                    } else {
                        fruitless += 1;
                    }
                    if fruitless >= ATTEMPTS {
                        return Err(stop(&fetching, Missed::Failed(why)));
                    }
                    tokio::select! {
                        () = tokio::time::sleep(wait) => {}
                        () = self.interrupt.wait() => {}
                    }
                    wait = wait.saturating_mul(2);
                }
                Err(missed) => return Err(stop(&fetching, missed)),
            }
        }
        let hash = self.checked(file, &part, shown).map_err(failed)?;
        let Some(hash) = hash else {
            return Err(Stop::Interrupted(checking));
        };
        if hash != file.sha256 {
            fs::remove_file(&part).map_err(failed)?;
            return Err(Stop::Failed(format!("{checking} (model.checksum)")));
        }
        fs::rename(&part, target).map_err(|e| stop(&format!("saving {path}"), saving(e)))?;
        shown.reach((before + file.size) / MIB);
        Ok(asked)
    }
}

/// Hashes the files already under their final names, and returns those that are the pinned ones.
fn check_present(config: &Config, run: &mut Run, interrupt: &Interrupt) -> Result<Vec<bool>, Stop> {
    let folder = config.manifest.folder(&config.model);
    let files = &config.manifest.files;
    let present = |file: &ModelFile| length(&folder.join(&file.path)) == file.size;
    let total: u64 = files.iter().filter(|f| present(f)).map(|f| f.size).sum();
    if total == 0 {
        return Ok(vec![false; files.len()]);
    }
    let mut shown = Shown::new(config, total, 0);
    let mut read = 0;
    let mut good = Vec::new();
    for file in files {
        if !present(file) {
            good.push(false);
            continue;
        }
        let step = format!("checking {}", file.path);
        shown.progress.begin(&format!("{step} (MiB)"));
        // A finished run is not finished while its files are read again, however this ends.
        run.start(&file.path)
            .map_err(|e| Stop::Failed(format!("saving the state ({})", e.kind())))?;
        let hash = hash_file(&folder.join(&file.path), interrupt, |count| {
            read += count;
            shown.reach(read / MIB);
        })
        .map_err(|e| Stop::Failed(format!("{step} (file: {})", e.kind())));
        match hash {
            Ok(Some(hash)) => good.push(hash == file.sha256),
            Ok(None) => {
                shown.progress.finish();
                return Err(Stop::Interrupted(step));
            }
            Err(stop) => return Err(stop),
        }
    }
    shown.reach(total.div_ceil(MIB));
    shown.progress.finish();
    Ok(good)
}

async fn files(config: &Config, run: &mut Run, interrupt: &Interrupt) -> Result<u32, Stop> {
    let state = |e: io::Error| Stop::Failed(format!("saving the state ({})", e.kind()));
    let manifest = &config.manifest;
    let folder = manifest.folder(&config.model);
    run.set_total(manifest.files.len() as u64).map_err(state)?;
    let good = check_present(config, run, interrupt)?;
    for (file, good) in manifest.files.iter().zip(&good) {
        if *good {
            run.finish(&file.path, BTreeMap::new()).map_err(state)?;
        } else {
            run.redo(&file.path).map_err(state)?;
        }
    }
    let missing = || manifest.files.iter().zip(&good).filter(|(_, good)| !**good);
    if missing().next().is_none() {
        return Ok(0);
    }
    let total: u64 = manifest.files.iter().map(|file| file.size).sum();
    let mut before: u64 = total - missing().map(|(file, _)| file.size).sum::<u64>();
    let partial: u64 = missing()
        .map(|(file, _)| length(&part_file(&folder.join(&file.path), file)).min(file.size))
        .sum();
    let client = Client::builder()
        .user_agent("ecta-spike")
        .referer(false)
        .build()
        .map_err(|_| Stop::Failed("preparing the connection (model.client)".to_owned()))?;
    let calls = Resilient::new(Policy {
        total_timeout: config.idle_timeout,
        max_attempts: 1,
        first_wait: config.retry_wait,
        breaker_threshold: ATTEMPTS + 1,
        breaker_open: config.idle_timeout,
    });
    let mut fetcher = Fetcher {
        config,
        interrupt,
        client,
        calls,
        received: 0,
    };
    let mut shown = Shown::new(config, total, before + partial);
    let mut fetched = 0;
    for (file, _) in missing() {
        run.start(&file.path).map_err(state)?;
        let target = folder.join(&file.path);
        let done = fetcher.fetch(file, &target, &mut shown, before).await;
        match done {
            Ok(asked) => fetched += u32::from(asked),
            Err(stop) => {
                shown.progress.finish();
                return Err(stop);
            }
        }
        run.finish(&file.path, BTreeMap::new()).map_err(state)?;
        before += file.size;
    }
    shown.reach(total.div_ceil(MIB));
    shown.progress.finish();
    Ok(fetched)
}

/// Holds the model folder until the file it returns is dropped.
fn lock_model(model: &Path) -> Result<File, Stop> {
    let failed = |e: io::Error| Stop::Failed(format!("locking the model folder ({})", e.kind()));
    fs::create_dir_all(model).map_err(failed)?;
    let lock = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(model.join("lock"))
        .map_err(failed)?;
    if lock.try_lock().is_err() {
        return Err(Stop::Failed(
            "another run is using the model folder; run the same command again when it ends"
                .to_owned(),
        ));
    }
    Ok(lock)
}

/// Downloads the model, or continues doing so. Returns what to print at the end.
pub async fn download(config: &Config, interrupt: &Interrupt) -> Result<String, Stop> {
    let manifest = &config.manifest;
    let identity = Identity {
        inputs: manifest
            .files
            .iter()
            .map(|file| (file.path.clone(), file.sha256.clone()))
            .collect(),
        versions: BTreeMap::from([("revision".to_owned(), manifest.revision.clone())]),
        settings: BTreeMap::new(),
    };
    // Another run with another `--data` must not write the same files.
    let _model = lock_model(&config.model)?;
    let mut run = Run::open(&config.state, identity, config.restart)
        .map_err(|error| Stop::Failed(format!("opening the saved progress: {error}")))?;
    if let Some(number) = run.restart_continued() {
        eprintln!("continuing run-{number:03}, which --restart began and did not finish");
    }
    let fetched = files(config, &mut run, interrupt)
        .await
        .map_err(|stop| match stop {
            Stop::Interrupted(step) => Stop::Interrupted(run.stop(&step)),
            Stop::Failed(step) => Stop::Failed(run.stop(&step)),
        })?;
    run.complete()
        .map_err(|e| Stop::Failed(run.stop(&format!("saving the state ({})", e.kind()))))?;
    Ok(format!(
        "fetched {fetched} of {} files; all match their SHA-256 (revision {})",
        manifest.files.len(),
        manifest.revision
    ))
}
