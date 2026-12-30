//! The shared helper for long processes: a bar on a terminal and plain lines otherwise, atomic
//! writes, saved state that a rerun continues from, a status text and interruption.
//!
//! It writes the names it is given, of units, items and steps, to the terminal and to the state
//! file, so a caller passes only names that may be shown.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{self, Debug};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use indicatif::{ProgressBar, ProgressDrawTarget, ProgressState, ProgressStyle, TermLike};
use serde::{Deserialize, Serialize};
use tokio::sync::watch;

const STATE_FILE: &str = "state.json";
const LOCK_FILE: &str = "lock";
const RUN_PREFIX: &str = "run-";

/// Whether progress is a bar: the terminal decides unless `--bars` or `--no-bars` does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bars {
    Auto,
    On,
    Off,
}

impl Bars {
    pub fn visible(self, terminal: bool) -> bool {
        match self {
            Self::Auto => terminal,
            Self::On => true,
            Self::Off => false,
        }
    }
}

/// Removes `--bars` and `--no-bars` from the arguments. The last one given wins.
pub fn take_bars_flag(args: &mut Vec<String>) -> Bars {
    let mut bars = Bars::Auto;
    args.retain(|arg| {
        match arg.as_str() {
            "--bars" => bars = Bars::On,
            "--no-bars" => bars = Bars::Off,
            _ => return true,
        }
        false
    });
    bars
}

/// Writes to a temporary file in the same folder, then renames it over the file, so a stop at
/// any moment leaves no half-written file.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut name = path
        .file_name()
        .ok_or(io::ErrorKind::InvalidInput)?
        .to_owned();
    name.push(".tmp");
    let temporary = path.with_file_name(name);
    let mut file = File::create(&temporary)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    // Windows refuses the rename for a moment while another program reads the file.
    let mut attempts = 0;
    loop {
        match fs::rename(&temporary, path) {
            Err(error) if error.kind() == io::ErrorKind::PermissionDenied && attempts < 50 => {
                attempts += 1;
                thread::sleep(Duration::from_millis(20));
            }
            result => return result,
        }
    }
}

/// What the saved progress was made with. A run continues only with the same three.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Identity {
    /// Each input under a name that may be shown, with its hash.
    pub inputs: BTreeMap<String, String>,
    pub versions: BTreeMap<String, String>,
    pub settings: BTreeMap<String, String>,
}

impl Identity {
    fn differences(&self, other: &Self) -> Vec<String> {
        [
            ("input", &self.inputs, &other.inputs),
            ("version", &self.versions, &other.versions),
            ("setting", &self.settings, &other.settings),
        ]
        .into_iter()
        .flat_map(|(kind, old, new)| {
            let names: BTreeSet<&String> = old.keys().chain(new.keys()).collect();
            names
                .into_iter()
                .filter(|name| old.get(*name) != new.get(*name))
                .map(move |name| format!("{kind} {name}"))
                .collect::<Vec<_>>()
        })
        .collect()
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct State {
    identity: Identity,
    total: Option<u64>,
    /// Each finished unit with its timings in milliseconds.
    done: BTreeMap<String, BTreeMap<String, u64>>,
    running: Option<String>,
    stopped_while: Option<String>,
    finished: bool,
}

#[derive(Debug)]
pub enum OpenError {
    /// The saved progress was made with other inputs, versions or settings: these differ.
    Changed(Vec<String>),
    /// Another process is running on the same folder.
    Busy,
    BadState,
    Read(io::Error),
    Io(io::Error),
}

impl fmt::Display for OpenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Changed(what) => write!(
                f,
                "the saved progress was made with a different {}; use --restart to start over \
                 in a new folder",
                what.join(", ")
            ),
            Self::Busy => f.write_str("another run is using this folder"),
            Self::BadState => f.write_str(
                "the saved state cannot be read; use --restart to start over in a new folder",
            ),
            // The errors of the system may name a path.
            Self::Read(error) => write!(
                f,
                "the saved state cannot be read ({}); use --restart to start over in a new folder",
                error.kind()
            ),
            Self::Io(error) => write!(f, "the saved state cannot be written ({})", error.kind()),
        }
    }
}

impl std::error::Error for OpenError {}

impl From<io::Error> for OpenError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

fn run_folders(root: &Path) -> io::Result<Vec<(u32, PathBuf)>> {
    let mut folders = Vec::new();
    for entry in fs::read_dir(root)? {
        let path = entry?.path();
        let number = path
            .file_name()
            .and_then(|name| name.to_str())
            .and_then(|name| name.strip_prefix(RUN_PREFIX))
            .and_then(|number| number.parse().ok());
        if let Some(number) = number {
            folders.push((number, path));
        }
    }
    folders.sort();
    Ok(folders)
}

fn read_state(folder: &Path) -> Result<Option<State>, OpenError> {
    match fs::read(folder.join(STATE_FILE)) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|_| OpenError::BadState),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(OpenError::Read(error)),
    }
}

fn lock_file(root: &Path) -> io::Result<File> {
    OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(root.join(LOCK_FILE))
}

/// One run of a long process: its folder and its saved state. It holds the folder until dropped.
pub struct Run {
    folder: PathBuf,
    state: State,
    restart_continued: Option<u32>,
    _lock: File,
}

impl Run {
    /// Continues the newest run under `root`, or begins the first one. With `restart` it begins
    /// a new one and leaves the earlier ones as they are, unless the newest is unfinished and was
    /// made with this same identity: then it is continued, so that a command with `--restart`
    /// resumes like any other when it is run again.
    pub fn open(root: &Path, identity: Identity, restart: bool) -> Result<Self, OpenError> {
        fs::create_dir_all(root)?;
        let lock = lock_file(root)?;
        if lock.try_lock().is_err() {
            return Err(OpenError::Busy);
        }
        let new_folder = |number: u32| root.join(format!("{RUN_PREFIX}{number:03}"));
        let mut restart_continued = None;
        let (folder, saved) = match run_folders(root)?.pop() {
            None => (new_folder(1), None),
            Some((_, folder)) if !restart => {
                let saved = read_state(&folder)?;
                (folder, saved)
            }
            Some((number, folder)) => match read_state(&folder) {
                Ok(None) => (folder, None),
                Ok(Some(state)) if !state.finished && state.identity == identity => {
                    restart_continued = Some(number);
                    (folder, Some(state))
                }
                _ => (new_folder(number + 1), None),
            },
        };
        fs::create_dir_all(&folder)?;
        let mut state = match saved {
            Some(state) => {
                let changed = state.identity.differences(&identity);
                if !changed.is_empty() {
                    return Err(OpenError::Changed(changed));
                }
                state
            }
            None => State {
                identity,
                total: None,
                done: BTreeMap::new(),
                running: None,
                stopped_while: None,
                finished: false,
            },
        };
        state.running = None;
        state.stopped_while = None;
        let run = Self {
            folder,
            state,
            restart_continued,
            _lock: lock,
        };
        run.save()?;
        Ok(run)
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn is_done(&self, unit: &str) -> bool {
        self.state.done.contains_key(unit)
    }

    pub fn done_count(&self) -> u64 {
        self.state.done.len() as u64
    }

    /// The timings of every finished unit, in milliseconds.
    pub fn timings(&self) -> &BTreeMap<String, BTreeMap<String, u64>> {
        &self.state.done
    }

    pub fn set_total(&mut self, total: u64) -> io::Result<()> {
        self.state.total = Some(total);
        self.save()
    }

    pub fn start(&mut self, unit: &str) -> io::Result<()> {
        self.state.running = Some(unit.to_owned());
        self.state.finished = false;
        self.save()
    }

    /// Marks a unit finished. Its output must be in place already.
    pub fn finish(&mut self, unit: &str, timings: BTreeMap<String, u64>) -> io::Result<()> {
        self.state.done.insert(unit.to_owned(), timings);
        self.state.running = None;
        self.save()
    }

    /// The number of the run that was continued although a restart was asked for, so that the
    /// program can say so.
    pub fn restart_continued(&self) -> Option<u32> {
        self.restart_continued
    }

    /// Marks a finished unit as still to be done, because its output is no longer usable.
    pub fn redo(&mut self, unit: &str) -> io::Result<()> {
        if self.state.done.remove(unit).is_none() {
            return Ok(());
        }
        self.state.finished = false;
        self.save()
    }

    /// Marks the whole run finished.
    pub fn complete(&mut self) -> io::Result<()> {
        self.state.running = None;
        self.state.finished = true;
        self.save()
    }

    /// Records that the run stops here because of an error or an interruption, and returns what
    /// to tell the user.
    pub fn stop(&mut self, step: &str) -> String {
        self.state.stopped_while = Some(step.to_owned());
        let saved = match self.save() {
            Ok(()) => "",
            Err(_) => " (the state file could not be updated)",
        };
        format!("stopped while {step}; run the same command again to resume{saved}")
    }

    fn save(&self) -> io::Result<()> {
        let bytes = serde_json::to_vec_pretty(&self.state).map_err(io::Error::other)?;
        write_atomic(&self.folder.join(STATE_FILE), &bytes)
    }
}

/// What finished, what is running and what is left in the newest run under `root`.
pub fn status(root: &Path) -> String {
    let newest = run_folders(root).ok().and_then(|mut folders| folders.pop());
    let Some((number, folder)) = newest else {
        return "no run yet".to_owned();
    };
    let state = match read_state(&folder) {
        Ok(Some(state)) => state,
        Ok(None) => return format!("run {number}: no state saved yet"),
        Err(error) => return format!("run {number}: {error}"),
    };
    let running = lock_file(root).is_ok_and(|lock| lock.try_lock().is_err());
    let word = if running {
        "running"
    } else if state.finished {
        "finished"
    } else {
        "stopped before the end; run the same command again to resume"
    };
    let done = state.done.len() as u64;
    let mut text = format!("run {number}: {word}\n");
    match state.total {
        Some(total) => {
            text += &format!(
                "done: {done} of {total}\nleft: {}\n",
                total.saturating_sub(done)
            );
        }
        None => text += &format!("done: {done}\nleft: unknown\n"),
    }
    if let Some(unit) = &state.running {
        text += &format!("{}: {unit}\n", if running { "now" } else { "was at" });
    }
    if let Some(step) = &state.stopped_while {
        text += &format!("stopped while: {step}\n");
    }
    text
}

fn clock(duration: Duration) -> String {
    let seconds = duration.as_secs();
    format!(
        "{:02}:{:02}:{:02}",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60
    )
}

struct Count {
    total: Option<u64>,
    done: u64,
    /// Finished before this process started: it says nothing about how fast this one is.
    already_done: u64,
    started: Instant,
    item: String,
}

impl Count {
    fn time_left(&self) -> String {
        let new = self.done - self.already_done;
        match self.total {
            Some(total) if new > 0 => {
                let each = self.started.elapsed().as_secs_f64() / new as f64;
                let left = total.saturating_sub(self.done);
                clock(Duration::from_secs_f64(each * left as f64))
            }
            _ => "unknown".to_owned(),
        }
    }

    fn counts(&self) -> String {
        match self.total {
            Some(total) => format!("{}/{total} done", self.done),
            None => format!("{} done, total unknown", self.done),
        }
    }

    fn line(&self) -> String {
        format!(
            "progress: {}, elapsed {}, time left {}, now {}",
            self.counts(),
            clock(self.started.elapsed()),
            self.time_left(),
            if self.item.is_empty() {
                "-"
            } else {
                &self.item
            },
        )
    }
}

type Output = Arc<Mutex<Box<dyn Write + Send>>>;

/// No code that can panic runs while these locks are held.
fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn print(out: &Output, line: &str) {
    // Progress that cannot be shown does not stop the work.
    let mut out = locked(out);
    let _ = writeln!(out, "{line}").and_then(|()| out.flush());
}

/// A terminal behind any writer, for a bar forced where there is no terminal.
struct Ansi(Output);

impl Debug for Ansi {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Ansi")
    }
}

impl Ansi {
    fn put(&self, text: &str) -> io::Result<()> {
        locked(&self.0).write_all(text.as_bytes())
    }

    fn step(&self, lines: usize, code: char) -> io::Result<()> {
        match lines {
            0 => Ok(()),
            _ => self.put(&format!("\x1b[{lines}{code}")),
        }
    }
}

impl TermLike for Ansi {
    fn width(&self) -> u16 {
        120
    }
    fn move_cursor_up(&self, n: usize) -> io::Result<()> {
        self.step(n, 'A')
    }
    fn move_cursor_down(&self, n: usize) -> io::Result<()> {
        self.step(n, 'B')
    }
    fn move_cursor_right(&self, n: usize) -> io::Result<()> {
        self.step(n, 'C')
    }
    fn move_cursor_left(&self, n: usize) -> io::Result<()> {
        self.step(n, 'D')
    }
    fn write_line(&self, text: &str) -> io::Result<()> {
        self.put(&format!("{text}\n"))
    }
    fn write_str(&self, text: &str) -> io::Result<()> {
        self.put(text)
    }
    fn clear_line(&self) -> io::Result<()> {
        self.put("\r\x1b[2K")
    }
    fn flush(&self) -> io::Result<()> {
        locked(&self.0).flush()
    }
}

enum Shown {
    Bar(ProgressBar),
    Lines {
        out: Output,
        /// Dropping it ends the thread that prints at the interval.
        ticker: Mutex<Option<(mpsc::Sender<()>, JoinHandle<()>)>>,
    },
}

/// Shows done and total, elapsed time, time left and the current item.
pub struct Progress {
    count: Arc<Mutex<Count>>,
    shown: Shown,
}

impl Progress {
    /// On standard error: a bar on a terminal, plain lines otherwise.
    pub fn stderr(bars: Bars, total: Option<u64>, already_done: u64) -> Self {
        let terminal = io::IsTerminal::is_terminal(&io::stderr());
        if !bars.visible(terminal) {
            Self::plain(total, already_done, Duration::from_secs(5), io::stderr())
        } else if terminal {
            Self::bar(total, already_done, ProgressDrawTarget::stderr())
        } else {
            Self::bar_to(total, already_done, io::stderr())
        }
    }

    /// Plain lines, one at each interval and one at the end.
    pub fn plain(
        total: Option<u64>,
        already_done: u64,
        interval: Duration,
        out: impl Write + Send + 'static,
    ) -> Self {
        let count = Arc::new(Mutex::new(Count::new(total, already_done)));
        let out: Output = Arc::new(Mutex::new(Box::new(out)));
        let (stop, stopped) = mpsc::channel();
        let (their_count, their_out) = (count.clone(), out.clone());
        let thread = thread::spawn(move || {
            while stopped.recv_timeout(interval) == Err(RecvTimeoutError::Timeout) {
                let line = locked(&their_count).line();
                print(&their_out, &line);
            }
        });
        let line = locked(&count).line();
        print(&out, &line);
        Self {
            count,
            shown: Shown::Lines {
                out,
                ticker: Mutex::new(Some((stop, thread))),
            },
        }
    }

    /// A bar drawn with terminal codes into any writer.
    pub fn bar_to(total: Option<u64>, already_done: u64, out: impl Write + Send + 'static) -> Self {
        let out: Output = Arc::new(Mutex::new(Box::new(out)));
        let target = ProgressDrawTarget::term_like(Box::new(Ansi(out)));
        Self::bar(total, already_done, target)
    }

    fn bar(total: Option<u64>, already_done: u64, target: ProgressDrawTarget) -> Self {
        let bar = ProgressBar::with_draw_target(total, target);
        let count = Arc::new(Mutex::new(Count::new(total, already_done)));
        let template = if total.is_some() {
            "{bar:30} {line}"
        } else {
            "{spinner} {line}"
        };
        if let Ok(style) = ProgressStyle::with_template(template) {
            // Written at each draw, so that the times move while one item takes long.
            let shown = count.clone();
            let line = move |_: &ProgressState, out: &mut dyn fmt::Write| {
                let line = locked(&shown).line();
                // A draw that cannot be written does not stop the work.
                let _ = out.write_str(line.trim_start_matches("progress: "));
            };
            bar.set_style(style.with_key("line", line));
        }
        bar.set_position(already_done);
        let progress = Self {
            count,
            shown: Shown::Bar(bar),
        };
        progress.redraw();
        if let Shown::Bar(bar) = &progress.shown {
            bar.enable_steady_tick(Duration::from_millis(500));
        }
        progress
    }

    fn redraw(&self) {
        if let Shown::Bar(bar) = &self.shown {
            // The lock is given back before the bar draws, which takes it again.
            let done = locked(&self.count).done;
            bar.set_position(done);
            bar.tick();
        }
    }

    pub fn begin(&self, item: &str) {
        item.clone_into(&mut locked(&self.count).item);
        self.redraw();
    }

    pub fn advance(&self) {
        locked(&self.count).done += 1;
        self.redraw();
    }

    /// Shows the last state and stops.
    pub fn finish(&self) {
        match &self.shown {
            Shown::Bar(bar) => {
                self.redraw();
                bar.abandon();
            }
            Shown::Lines { out, ticker } => {
                if let Some((stop, thread)) = locked(ticker).take() {
                    drop(stop);
                    // The thread only prints; there is nothing to do if it panicked.
                    let _ = thread.join();
                    let line = locked(&self.count).line();
                    print(out, &line);
                }
            }
        }
    }
}

impl Drop for Progress {
    fn drop(&mut self) {
        if let Shown::Lines { ticker, .. } = &self.shown {
            locked(ticker).take();
        }
    }
}

impl Count {
    fn new(total: Option<u64>, already_done: u64) -> Self {
        Self {
            total,
            done: already_done,
            already_done,
            started: Instant::now(),
            item: String::new(),
        }
    }
}

/// Ctrl+C or Ctrl+Break, so that a run can say where it stopped instead of just dying.
#[derive(Debug, Clone)]
pub struct Interrupt(Arc<watch::Sender<bool>>);

impl Interrupt {
    /// Starts listening. Call it inside a `tokio` runtime, and use a runtime with more than one
    /// thread when the work blocks.
    pub fn listen() -> Self {
        let interrupt = Self(Arc::new(watch::Sender::new(false)));
        let ours = interrupt.clone();
        tokio::spawn(async move {
            if signalled().await {
                ours.trigger();
            }
        });
        interrupt
    }

    pub fn trigger(&self) {
        self.0.send_replace(true);
    }

    pub fn is_set(&self) -> bool {
        *self.0.borrow()
    }

    pub async fn wait(&self) {
        let mut set = self.0.subscribe();
        // The sender lives as long as `self`, so the wait cannot fail.
        let _ = set.wait_for(|set| *set).await;
    }
}

#[cfg(windows)]
async fn signalled() -> bool {
    use tokio::signal::windows::{ctrl_break, ctrl_c};
    let (Ok(mut c), Ok(mut stop)) = (ctrl_c(), ctrl_break()) else {
        return false;
    };
    tokio::select! {
        signal = c.recv() => signal.is_some(),
        signal = stop.recv() => signal.is_some(),
    }
}

#[cfg(not(windows))]
async fn signalled() -> bool {
    tokio::signal::ctrl_c().await.is_ok()
}
