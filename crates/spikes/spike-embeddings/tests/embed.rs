//! The embedding run. The tests with the real model need it in `vendor/`: run
//! `spike-embeddings download` first.

mod server;

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use serde_json::{Value, json};
use server::sha256;
use spike_embeddings::manifest::Manifest;
use tempfile::tempdir;

fn program(folder: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_spike-embeddings"));
    command.arg("--data").arg(folder);
    command
}

fn text(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned() + &String::from_utf8_lossy(&output.stderr)
}

fn succeed(command: &mut Command) -> String {
    let output = command.output().expect("runs");
    let text = text(&output);
    assert!(output.status.success(), "{text}");
    text
}

fn refused(command: &mut Command) -> String {
    let output = command.output().expect("runs");
    let text = text(&output);
    assert!(!output.status.success(), "{text}");
    text
}

#[test]
fn without_the_model_the_run_asks_for_the_download() {
    let folder = tempdir().expect("a folder");
    let message = refused(
        program(folder.path())
            .arg("--model")
            .arg(folder.path().join("none")),
    );
    assert!(message.contains("spike-embeddings download"), "{message}");
    assert!(!folder.path().join("results.json").exists());
}

#[test]
fn a_model_file_that_is_not_the_pinned_one_is_not_used() {
    let folder = tempdir().expect("a folder");
    let manifest = json!({"base_url": "http://127.0.0.1:1", "revision": "r1", "files": [
        {"path": "onnx/model.onnx", "size": 6, "sha256": sha256(b"pinned")},
    ]});
    let manifest_file = folder.path().join("manifest.json");
    fs::write(&manifest_file, manifest.to_string()).expect("writes");
    fs::create_dir_all(folder.path().join("model/r1/onnx")).expect("creates");
    fs::write(folder.path().join("model/r1/onnx/model.onnx"), b"another").expect("writes");
    let mut command = program(folder.path());
    command
        .arg("--model")
        .arg(folder.path().join("model"))
        .arg("--manifest")
        .arg(&manifest_file);
    let message = refused(&mut command);
    assert!(
        message.contains("onnx/model.onnx is not the pinned file"),
        "{message}"
    );
    // Of the pinned size and still another content.
    fs::write(folder.path().join("model/r1/onnx/model.onnx"), b"other!").expect("writes");
    let message = refused(&mut command);
    assert!(
        message.contains("onnx/model.onnx is not the pinned file"),
        "{message}"
    );
}

#[test]
fn a_result_file_that_cannot_be_replaced_keeps_the_earlier_one() {
    let folder = tempdir().expect("a folder");
    fs::write(folder.path().join("results.json"), "earlier").expect("writes");
    // The temporary file of the atomic write cannot be made.
    fs::create_dir(folder.path().join("results.json.tmp")).expect("creates");
    let message = refused(&mut program(folder.path()));
    assert!(message.contains("saving the results"), "{message}");
    let kept = fs::read_to_string(folder.path().join("results.json")).expect("there");
    assert_eq!(kept, "earlier");
}

fn vector(value: &Value) -> Vec<f64> {
    value["vector"]
        .as_array()
        .expect("a vector")
        .iter()
        .map(|x| x.as_f64().expect("a number"))
        .collect()
}

#[test]
fn two_runs_give_the_same_bytes_and_the_vectors_find_their_passages() {
    let first = tempdir().expect("a folder");
    let second = tempdir().expect("a folder");
    // Dead proxies: a part of the run that tried the network through them would fail.
    let offline = |command: &mut Command| {
        for name in ["HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY"] {
            command.env(name, "http://127.0.0.1:1");
        }
    };
    let mut command = program(first.path());
    offline(&mut command);
    let said = succeed(&mut command);
    assert!(said.contains("passages per second"), "{said}");
    // The second run is from another folder and reads the same manifest from a file that ends
    // its lines with CR and LF.
    let manifest = second.path().join("manifest.json");
    let pinned = serde_json::to_string_pretty(&Manifest::pinned()).expect("json");
    fs::write(&manifest, pinned.replace('\n', "\r\n")).expect("writes");
    let mut command = program(second.path());
    offline(&mut command);
    command
        .current_dir(second.path())
        .args(["--manifest", "manifest.json"]);
    succeed(&mut command);

    let bytes = fs::read(first.path().join("results.json")).expect("results");
    assert_eq!(
        bytes,
        fs::read(second.path().join("results.json")).expect("results"),
        "the vectors changed between runs"
    );

    let text = String::from_utf8(bytes).expect("text");
    for timing in ["_ms", "seconds", "elapsed", "per_second"] {
        assert!(!text.contains(timing), "a timing in the result: {timing}");
    }
    let results: Value = serde_json::from_str(&text).expect("results");
    assert_eq!(results["dimensions"], 384);
    assert_eq!(
        results["revision"],
        "614241f622f53c4eeff9890bdc4f31cfecc418b3"
    );
    let topics = results["topics"].as_array().expect("topics");
    let bulk = results["bulk"].as_array().expect("bulk");
    let queries = results["queries"].as_array().expect("queries");
    assert_eq!((topics.len(), bulk.len(), queries.len()), (8, 256, 16));
    for passage in topics.iter().chain(bulk) {
        let vector = vector(passage);
        assert_eq!(vector.len(), 384);
        let norm = vector.iter().map(|x| x * x).sum::<f64>().sqrt();
        assert!((norm - 1.0).abs() < 1e-3, "{norm}");
    }
    // Vectors that mean something: a question finds the passage written in its own language.
    // Across languages the model does less well, which the report records and WI-012 measures.
    let mut same_language = 0;
    for query in queries {
        let id = query["id"].as_str().expect("an id");
        let expects = query["expects"].as_str().expect("a topic");
        let passage = topics.iter().find(|p| p["id"] == expects).expect("there");
        if id.ends_with(passage["language"].as_str().expect("a language")) {
            same_language += 1;
            assert_eq!(query["ranked"][0]["id"], expects, "{id}");
        }
    }
    assert_eq!(same_language, 8);
    // The start of one vector as measured: it moves if the pooling or the prefixes change.
    let measured = [0.069_11, -0.060_27, -0.027_04, -0.084_38];
    for (found, measured) in vector(&topics[0]).iter().zip(measured) {
        assert!((found - measured).abs() < 0.000_5, "{found} {measured}");
    }
    // And of one long passage, which a shorter token limit would cut.
    let measured = [0.026_878, -0.062_453, -0.066_712, -0.029_669];
    for (found, measured) in vector(&bulk[0]).iter().zip(measured) {
        assert!((found - measured).abs() < 0.000_5, "{found} {measured}");
    }
    // The score of one question with its passage: it moves if a question loses its own prefix.
    let score = queries[0]["ranked"][0]["score"].as_f64().expect("a score");
    assert!((score - 0.892_82).abs() < 0.000_5, "{score}");
}
