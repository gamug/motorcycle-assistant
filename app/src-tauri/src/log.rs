//! The log file of the app (`adr-016`): `ecta.log` in the folder it is given. Before a line would
//! take the file past its limit, the file becomes `ecta.log.1`, replacing the older one, so the
//! two never hold more than twice the limit.
//!
//! A failure to write or rename never stops the app. The line is left out, so the limit holds,
//! and the first failure is reported on the error stream, which an installed window app does not
//! show. Only events of `ecta` crates are written.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use tracing::Subscriber;
use tracing_subscriber::Layer;
use tracing_subscriber::filter::filter_fn;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

/// The size a log file does not pass: 5 MB.
const LIMIT: u64 = 5 * 1024 * 1024;

const NAME: &str = "ecta.log";
const OLDER_NAME: &str = "ecta.log.1";

/// The log file and the one before it.
pub struct LogFile {
    folder: PathBuf,
    limit: u64,
    /// The file and its size, once it has been opened.
    open: Option<(File, u64)>,
    /// Where the first failure is reported.
    errors: Box<dyn Write + Send>,
    reported: bool,
}

impl LogFile {
    fn append(&mut self, line: &[u8]) -> io::Result<()> {
        let (file, size) = match self.open.take() {
            Some(open) => open,
            None => self.open_file()?,
        };
        let length = line.len() as u64;
        // An empty file takes any line, so that a long one is not lost.
        let (mut file, size) = if size > 0 && size.saturating_add(length) > self.limit {
            drop(file);
            fs::rename(self.folder.join(NAME), self.folder.join(OLDER_NAME))?;
            self.open_file()?
        } else {
            (file, size)
        };
        // After a failure the file is opened again, and its size read again.
        file.write_all(line)?;
        self.open = Some((file, size.saturating_add(length)));
        Ok(())
    }

    /// The file of this run or of an earlier one, with its size.
    fn open_file(&self) -> io::Result<(File, u64)> {
        fs::create_dir_all(&self.folder)?;
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.folder.join(NAME))?;
        let size = file.metadata()?.len();
        Ok((file, size))
    }

    fn new(folder: &Path, limit: u64, errors: Box<dyn Write + Send>) -> Self {
        Self {
            folder: folder.to_owned(),
            limit,
            open: None,
            errors,
            reported: false,
        }
    }
}

impl Write for LogFile {
    /// Takes one whole line, as the subscriber gives it. It never fails.
    fn write(&mut self, line: &[u8]) -> io::Result<usize> {
        if let Err(error) = self.append(line)
            && !self.reported
        {
            self.reported = true;
            // Only the kind: the text of the error may hold the path, with the user's name.
            // If the error stream fails too, there is nowhere left to say it.
            let _ = writeln!(
                self.errors,
                "Ecta: the log cannot be written ({})",
                error.kind()
            );
        }
        Ok(line.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// What writes the events of `ecta` crates to the file.
fn subscriber(file: LogFile) -> impl Subscriber + Send + Sync {
    let written = filter_fn(|metadata| is_ours(metadata.target()));
    let lines = tracing_subscriber::fmt::layer()
        .with_ansi(false)
        .with_writer(Mutex::new(file))
        .with_filter(written);
    tracing_subscriber::registry().with(lines)
}

/// Whether an event's target is in an `ecta` crate.
fn is_ours(target: &str) -> bool {
    let name = target.split("::").next().unwrap_or_default();
    name.starts_with("ecta_")
}

/// Writes the program's events to the log file in the folder from now on.
pub fn start(folder: &Path) {
    let file = LogFile::new(folder, LIMIT, Box::new(io::stderr()));
    if subscriber(file).try_init().is_err() {
        // The app runs without a log rather than not at all.
        let _ = writeln!(io::stderr(), "Ecta: the log was already started");
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use tempfile::TempDir;

    use super::*;

    /// Holds what was written to the error stream.
    #[derive(Clone, Default)]
    struct Errors(Arc<Mutex<Vec<u8>>>);

    impl Errors {
        fn lines(&self) -> usize {
            let bytes = self.0.lock().expect("the lines");
            bytes.iter().filter(|byte| **byte == b'\n').count()
        }
    }

    impl Write for Errors {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0.lock().expect("the lines").extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    /// A log with a limit of 20 bytes, so that two lines of 9 fit and a third does not.
    fn log(folder: &Path, errors: &Errors) -> LogFile {
        LogFile::new(folder, 20, Box::new(errors.clone()))
    }

    fn write(log: &mut LogFile, line: &str) {
        log.write_all(line.as_bytes()).expect("a log never fails");
    }

    fn read(folder: &Path, name: &str) -> String {
        fs::read_to_string(folder.join(name)).unwrap_or_default()
    }

    #[test]
    fn a_full_file_is_renamed_and_replaces_the_older_one() {
        let folder = TempDir::new().expect("a folder");
        let errors = Errors::default();
        // The folder itself does not exist yet.
        let logs = folder.path().join("logs");
        let mut log = log(&logs, &errors);
        for number in 1..=2 {
            write(&mut log, &format!("line {number}..\n"));
        }
        assert_eq!(read(&logs, NAME), "line 1..\nline 2..\n");
        assert!(!logs.join(OLDER_NAME).exists());

        write(&mut log, "line 3..\n");
        assert_eq!(read(&logs, NAME), "line 3..\n");
        assert_eq!(read(&logs, OLDER_NAME), "line 1..\nline 2..\n");

        for number in 4..=5 {
            write(&mut log, &format!("line {number}..\n"));
        }
        assert_eq!(read(&logs, NAME), "line 5..\n");
        assert_eq!(read(&logs, OLDER_NAME), "line 3..\nline 4..\n");
        assert_eq!(fs::read_dir(&logs).expect("the folder").count(), 2);
        assert_eq!(errors.lines(), 0);
    }

    #[test]
    fn a_file_may_reach_its_limit() {
        let folder = TempDir::new().expect("a folder");
        let mut log = log(folder.path(), &Errors::default());
        write(&mut log, "123456789\n");
        write(&mut log, "123456789\n");
        assert_eq!(read(folder.path(), NAME).len(), 20);
        assert!(!folder.path().join(OLDER_NAME).exists());
    }

    #[test]
    fn a_line_longer_than_the_limit_has_a_file_of_its_own() {
        let folder = TempDir::new().expect("a folder");
        let mut log = log(folder.path(), &Errors::default());
        let long = "a line much longer than the limit\n";
        write(&mut log, long);
        assert_eq!(read(folder.path(), NAME), long);
        assert!(!folder.path().join(OLDER_NAME).exists());
    }

    #[test]
    fn a_restart_continues_the_same_file() {
        let folder = TempDir::new().expect("a folder");
        let errors = Errors::default();
        write(&mut log(folder.path(), &errors), "line 1..\n");
        let mut restarted = log(folder.path(), &errors);
        write(&mut restarted, "line 2..\n");
        assert_eq!(read(folder.path(), NAME), "line 1..\nline 2..\n");
        // It counts what was there before.
        write(&mut restarted, "line 3..\n");
        assert_eq!(read(folder.path(), NAME), "line 3..\n");
    }

    #[test]
    fn a_folder_that_cannot_be_written_is_reported_once() {
        let folder = TempDir::new().expect("a folder");
        // A file where the folder should be.
        let blocked = folder.path().join("logs");
        fs::write(&blocked, "").expect("written");
        let errors = Errors::default();
        let mut log = log(&blocked, &errors);
        for _ in 0..3 {
            write(&mut log, "line....\n");
        }
        assert_eq!(errors.lines(), 1);

        // It writes again as soon as it can.
        fs::remove_file(&blocked).expect("removed");
        write(&mut log, "line....\n");
        assert_eq!(read(&blocked, NAME), "line....\n");
    }

    #[test]
    fn a_rename_that_fails_is_reported_once_and_the_limit_holds() {
        let folder = TempDir::new().expect("a folder");
        // A folder with something in it cannot be replaced by a file.
        let older = folder.path().join(OLDER_NAME);
        fs::create_dir_all(older.join("in the way")).expect("created");
        let errors = Errors::default();
        let mut log = log(folder.path(), &errors);
        for number in 1..=4 {
            write(&mut log, &format!("line {number}..\n"));
        }
        assert_eq!(read(folder.path(), NAME), "line 1..\nline 2..\n");
        assert_eq!(errors.lines(), 1);

        fs::remove_dir_all(&older).expect("removed");
        write(&mut log, "line 5..\n");
        assert_eq!(read(folder.path(), NAME), "line 5..\n");
        assert_eq!(read(folder.path(), OLDER_NAME), "line 1..\nline 2..\n");
    }

    #[test]
    fn only_events_of_ecta_crates_are_written() {
        let folder = TempDir::new().expect("a folder");
        let file = LogFile::new(folder.path(), LIMIT, Box::new(Errors::default()));
        tracing::subscriber::with_default(subscriber(file), || {
            tracing::info!("from the app");
            tracing::warn!(target: "ecta_resilience", code = "invented.code", "from a library");
            tracing::error!(target: "sqlx::pool::inner", "zebrawood");
            tracing::error!(target: "tauri", "zebrawood");
            tracing::error!(target: "ectasia::ecta_core", "zebrawood");
        });
        let written = read(folder.path(), NAME);
        assert!(written.contains("from the app"), "{written}");
        assert!(written.contains("code=\"invented.code\""), "{written}");
        assert!(!written.contains("zebrawood"), "{written}");
        assert_eq!(written.lines().count(), 2, "{written}");
    }
}
