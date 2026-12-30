//! Interruption while the download waits, which no option of the program can produce.

mod server;

use std::fs;
use std::time::{Duration, Instant};

use ecta_progress::{Bars, Interrupt, status};
use server::{Fault, Server, bytes, sha256};
use spike_embeddings::Stop;
use spike_embeddings::download::{Config, download};
use spike_embeddings::manifest::{Manifest, ModelFile};
use tempfile::{TempDir, tempdir};

const MIB: usize = 1024 * 1024;
const BIG: &str = "model.bin";

fn fixture() -> (TempDir, Server, Config) {
    let content = bytes(1, 2 * MIB);
    let server = Server::start("r1", vec![(BIG, content.clone())]);
    let folder = tempdir().expect("a folder");
    let config = Config {
        manifest: Manifest {
            base_url: server.url(),
            revision: "r1".to_owned(),
            files: vec![ModelFile {
                path: BIG.to_owned(),
                size: content.len() as u64,
                sha256: sha256(&content),
            }],
        },
        model: folder.path().join("model"),
        state: folder.path().join("state"),
        idle_timeout: Duration::from_secs(30),
        retry_wait: Duration::from_secs(30),
        restart: false,
        bars: Bars::Off,
        progress_interval: Duration::from_secs(5),
        stop_after_bytes: None,
    };
    (folder, server, config)
}

/// Asks to stop after a moment and returns what the download says and how long it took.
async fn interrupted(config: &Config) -> (String, Duration) {
    let interrupt = Interrupt::listen();
    let later = interrupt.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(500)).await;
        later.trigger();
    });
    let started = Instant::now();
    let Err(Stop::Interrupted(message)) = download(config, &interrupt).await else {
        panic!("not interrupted");
    };
    (message, started.elapsed())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_stop_is_seen_in_every_wait_of_the_download() {
    let waits = [
        // Waiting for the next bytes.
        vec![Fault::Stall(MIB)],
        // Waiting for the answer to a request.
        vec![Fault::Silent],
        // Waiting before the next attempt.
        vec![Fault::Status(503)],
        vec![Fault::Cut(MIB)],
    ];
    for faults in waits {
        let (_folder, server, config) = fixture();
        for fault in faults {
            server.fault(BIG, fault);
        }
        let (message, waited) = interrupted(&config).await;
        assert!(
            message.contains("stopped while fetching model.bin"),
            "{message}"
        );
        assert!(waited < Duration::from_secs(8), "waited {waited:?}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_stop_is_seen_while_a_file_is_checked() {
    let (_folder, server, config) = fixture();
    download(&config, &Interrupt::listen())
        .await
        .unwrap_or_else(|_| panic!("downloads"));
    let interrupt = Interrupt::listen();
    interrupt.trigger();
    let Err(Stop::Interrupted(message)) = download(&config, &interrupt).await else {
        panic!("not interrupted");
    };
    assert!(
        message.contains("stopped while checking model.bin"),
        "{message}"
    );
    // The earlier run had finished: its check had not.
    let status = status(&config.state);
    assert!(status.contains("run 1: stopped before the end"), "{status}");
    assert_eq!(server.requests().len(), 1);
    assert!(fs::metadata(config.model.join("r1").join(BIG)).is_ok());
}
