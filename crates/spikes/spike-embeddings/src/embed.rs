//! Embeds the invented passages and questions with the downloaded model. It makes no HTTP client of its own.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::time::Instant;

use ecta_progress::write_atomic;
use fastembed::{
    InitOptionsUserDefined, Pooling, TextEmbedding, TokenizerFiles, UserDefinedEmbeddingModel,
};
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::invented::{self, Text};
use crate::manifest::Manifest;
use crate::{Stop, hex};

/// The longest input the model takes, in tokens.
const MAX_LENGTH: usize = 512;
const BATCH: usize = 32;
/// The model was trained with these before each text.
const PASSAGE_PREFIX: &str = "passage: ";
const QUERY_PREFIX: &str = "query: ";

pub struct Config {
    pub manifest: Manifest,
    pub model: PathBuf,
    pub data: PathBuf,
    pub threads: usize,
}

#[derive(Serialize)]
struct Passage {
    id: String,
    language: &'static str,
    vector: Vec<f32>,
}

#[derive(Serialize)]
struct Ranked {
    id: String,
    score: f32,
}

#[derive(Serialize)]
struct Query {
    id: String,
    expects: &'static str,
    ranked: Vec<Ranked>,
}

/// The result file: nothing in it depends on the time or the place of the run.
#[derive(Serialize)]
struct Results {
    revision: String,
    files: BTreeMap<String, String>,
    runtime: &'static str,
    max_length: usize,
    batch: usize,
    threads: usize,
    dimensions: usize,
    topics: Vec<Passage>,
    bulk: Vec<Passage>,
    queries: Vec<Query>,
}

/// The files of the model, each only if it is the pinned one.
fn read_model(config: &Config) -> Result<BTreeMap<&str, Vec<u8>>, Stop> {
    let folder = config.manifest.folder(&config.model);
    let mut files = BTreeMap::new();
    for file in &config.manifest.files {
        let path = &file.path;
        let bytes = fs::read(folder.join(path)).map_err(|e| {
            Stop::Failed(format!(
                "reading {path} ({}); run `spike-embeddings download` first",
                e.kind()
            ))
        })?;
        let mut digest = Sha256::new();
        digest.update(&bytes);
        if hex(digest) != file.sha256 {
            return Err(Stop::Failed(format!(
                "{path} is not the pinned file; run `spike-embeddings download` again"
            )));
        }
        files.insert(path.as_str(), bytes);
    }
    Ok(files)
}

fn load(config: &Config) -> Result<TextEmbedding, Stop> {
    let mut files = read_model(config)?;
    let mut take = |path: &str| {
        files
            .remove(path)
            .ok_or_else(|| Stop::Failed(format!("the manifest has no {path}")))
    };
    let tokenizer = TokenizerFiles {
        tokenizer_file: take("onnx/tokenizer.json")?,
        config_file: take("onnx/config.json")?,
        special_tokens_map_file: take("onnx/special_tokens_map.json")?,
        tokenizer_config_file: take("onnx/tokenizer_config.json")?,
    };
    let model = UserDefinedEmbeddingModel::new(take("onnx/model.onnx")?, tokenizer)
        .with_pooling(Pooling::Mean);
    let options = InitOptionsUserDefined::new()
        .with_max_length(MAX_LENGTH)
        .with_intra_threads(config.threads);
    TextEmbedding::try_new_from_user_defined(model, options)
        .map_err(|_| Stop::Failed("loading the model (onnx.load)".to_owned()))
}

fn embed(model: &mut TextEmbedding, prefix: &str, texts: &[&Text]) -> Result<Vec<Vec<f32>>, Stop> {
    let inputs: Vec<String> = texts
        .iter()
        .map(|text| format!("{prefix}{}", text.text))
        .collect();
    model
        .embed(inputs, Some(BATCH))
        .map_err(|_| Stop::Failed("embedding (onnx.run)".to_owned()))
}

fn passages(texts: Vec<Text>, vectors: Vec<Vec<f32>>) -> Vec<Passage> {
    texts
        .into_iter()
        .zip(vectors)
        .map(|(text, vector)| Passage {
            id: text.id,
            language: text.language,
            vector,
        })
        .collect()
}

/// The passages by their cosine with the query, highest first. The vectors have length one.
fn rank(query: &[f32], passages: &[Passage]) -> Vec<Ranked> {
    let mut ranked: Vec<Ranked> = passages
        .iter()
        .map(|passage| Ranked {
            id: passage.id.clone(),
            score: query.iter().zip(&passage.vector).map(|(a, b)| a * b).sum(),
        })
        .collect();
    ranked.sort_by(|a, b| b.score.total_cmp(&a.score).then_with(|| a.id.cmp(&b.id)));
    ranked
}

/// Embeds the invented texts, writes `results.json` and returns what to print.
pub fn run(config: &Config) -> Result<String, Stop> {
    let started = Instant::now();
    let mut model = load(config)?;
    let load_s = started.elapsed().as_secs_f64();

    let topics = invented::topics();
    let topic_vectors = embed(
        &mut model,
        PASSAGE_PREFIX,
        &topics.iter().collect::<Vec<_>>(),
    )?;
    let topics = passages(topics, topic_vectors);

    let bulk = invented::bulk();
    let chars: usize = bulk.iter().map(|text| text.text.chars().count()).sum();
    let timed = Instant::now();
    let bulk_vectors = embed(&mut model, PASSAGE_PREFIX, &bulk.iter().collect::<Vec<_>>())?;
    let bulk_s = timed.elapsed().as_secs_f64();
    let bulk = passages(bulk, bulk_vectors);

    let asked = invented::queries();
    let timed = Instant::now();
    let mut queries = Vec::new();
    let mut found = 0;
    for (query, expects) in &asked {
        // One at a time, as a question arrives.
        let vector = embed(&mut model, QUERY_PREFIX, &[query])?;
        let ranked = rank(vector.first().map_or(&[], Vec::as_slice), &topics);
        found += u32::from(ranked.first().is_some_and(|first| first.id == *expects));
        queries.push(Query {
            id: query.id.clone(),
            expects,
            ranked,
        });
    }
    let query_ms = timed.elapsed().as_secs_f64() * 1000.0 / asked.len() as f64;

    let results = Results {
        revision: config.manifest.revision.clone(),
        files: config
            .manifest
            .files
            .iter()
            .map(|file| (file.path.clone(), file.sha256.clone()))
            .collect(),
        runtime: "fastembed 8.1.2, ort 2.0.0-rc.15, ONNX Runtime 1.31.0, CPU",
        max_length: MAX_LENGTH,
        batch: BATCH,
        threads: config.threads,
        dimensions: topics.first().map_or(0, |passage| passage.vector.len()),
        topics,
        bulk,
        queries,
    };
    let bytes = serde_json::to_vec_pretty(&results)
        .map_err(|_| Stop::Failed("encoding the results".to_owned()))?;
    fs::create_dir_all(&config.data)
        .and_then(|()| write_atomic(&config.data.join("results.json"), &bytes))
        .map_err(|e| Stop::Failed(format!("saving the results ({})", e.kind())))?;
    Ok(format!(
        "model loaded in {load_s:.2} s\n\
         {} passages of {} characters on average in {bulk_s:.2} s: {:.1} passages per second\n\
         {query_ms:.1} ms for each of {} questions; {found} found their passage first\n\
         threads {}, results in results.json, this run took {:.1} s",
        results.bulk.len(),
        chars / results.bulk.len(),
        results.bulk.len() as f64 / bulk_s,
        results.queries.len(),
        config.threads,
        started.elapsed().as_secs_f64()
    ))
}
