# Spike: local embeddings

TASK-026 (WI-008). All text is invented. No manual was read.

## Question

Does it run offline after the download? Are the vectors the same on every run? How many passages a second, and how much memory? What do the runtime and model add to the installer? If ONNX Runtime is hard to ship, does `candle` work?

## Result

| Question | Answer |
| :--- | :--- |
| Offline after the download? | **Not shown**: the network was never switched off. The run makes no HTTP client of its own (see Offline). |
| Same vectors on every run? | Yes on this machine, byte for byte, and with 1, 4, 8 and 16 threads. |
| Passages per second | 22.8 to 24.7 with 8 threads, passages of 925 characters on average. 5.3 to 6.0 ms for one question. |
| Memory | 1317 MiB peak working set. |
| Installer | 487 MB of model (275 MB with gzip), ONNX Runtime inside the program, plus the Visual C++ runtime. |
| Is ONNX Runtime hard to ship? | No. `candle` was not tried and `model.safetensors` was not downloaded. |

## Method

```sh
cargo run --release --locked --manifest-path crates/spikes/Cargo.toml -p spike-embeddings -- download
cargo run --release --locked --manifest-path crates/spikes/Cargo.toml -p spike-embeddings
```

- `download` fetches five files into `vendor/multilingual-e5-small/<revision>/`. It continues a partial file, checks each SHA-256 and only then renames the file into place. A second run checks the files and fetches nothing. `status` shows how far it is, and `--restart` starts a new saved run after a changed revision or checksum. It reads no key and sends none.
- Its calls go through `ecta-resilience`. The limit is 30 s without an answer or new bytes, not on the whole download. A request that fails for the moment, or a transfer that breaks or ends short, is asked again from where it stopped, until 4 requests in a row bring nothing new (waits of 1, 2 and 4 s). A body that is too long, or a whole file with the wrong SHA-256, is refused. A whole file sent in answer to a request for the rest is written beside the partial file, and replaces it only once its SHA-256 matches.
- One run at a time uses a model folder, whatever its `--data` folder. A manifest path or revision that would leave the model folder is refused.
- Checking the files, before and after fetching them, shows how far it is. A check that is stopped does not leave the run shown as finished.
- The run loads the files with `fastembed` (`try_new_from_user_defined`), which needs no model hub, and embeds 8 passages of one topic each (4 Spanish, 4 English), 256 longer passages for the timing, and 16 questions (each topic in both languages). Mean pooling, vectors of length one, 512 tokens at most, batches of 32, the prefixes `passage: ` and `query: ` that the model was trained with.
- The vectors, scores and settings go to `data/spike-embeddings/results.json`, which holds no timing. The run measured here: 2,179,390 bytes, SHA-256 `d26f94f73630ea3f1158b588a991d970ba1299f4ac7f8786fec66cb83a82f75b`.

Machine: AMD Ryzen 7 7735HS (16 threads), 31.2 GB, Windows 11. Rust 1.100.1, `fastembed` 8.1.2, `ort` 2.0.0-rc.15, `tokenizers` 1.0.1, `reqwest` 0.13.6 with Windows' own TLS. CPU only.

Building needs the network unless the runtime is cached: the build script of `ort-sys` fetches ONNX Runtime with `ureq`, over Windows' own TLS. `ureq` is used at build time only. `fastembed` is built without its default features, with `ort-download-binaries-native-tls` and `fancy-regex` (the tokenizer's regular expressions in pure Rust).

Model: `intfloat/multilingual-e5-small` (MIT, as its model card says), revision `614241f622f53c4eeff9890bdc4f31cfecc418b3`.

| File | Bytes | SHA-256 |
| :--- | ---: | :--- |
| `onnx/model.onnx` | 470,268,510 | `ca456c06b3a9505ddfd9131408916dd79290368331e7d76bb621f1cba6bc8665` |
| `onnx/tokenizer.json` | 17,082,730 | `0b44a9d7b51c3c62626640cda0e2c2f70fdacdc25bbbd68038369d14ebdf4c39` |
| `onnx/config.json` | 653 | `bbb7c1333fc4b3e27fbc9cd5d2070aabcc1d4dfb99917c3633e772f97545a6b6` |
| `onnx/special_tokens_map.json` | 167 | `d05497f1da52c5e09554c0cd874037a083e1dc1b9cfd48034d1c717f1afc07a7` |
| `onnx/tokenizer_config.json` | 443 | `a1d6bc8734a6f635dc158508bef000f8e2e5a759c7d92f984b2c86e5ff53425b` |

ONNX Runtime 1.31.0 is a prebuilt static library that the build of `ort-sys` takes from `https://cdn.pyke.io/0/pyke:ort-rs/ms@1.31.0/x86_64-pc-windows-msvc+directml.tar.lzma2` (32,457,673 bytes, archive SHA-256 `f99aaef23f12986abb05924c944d8433521263ad756b462df762a5a982c98405`, pinned by `ort-sys`). It was already in this machine's `ort` cache, dated 2026-12-03, so this task did not download it. The cached files:

| File | Bytes | SHA-256 |
| :--- | ---: | :--- |
| `onnxruntime.lib` | 359,948,106 | `62264c006c6071c95d0a2a08e50082015f8da1dfa2de08a8909086c6f76d0a47` |
| `DirectML.dll` | 18,527,776 | `9c9e6d822561c6c41b90e6994b3e8857cf1d66dbfb1e0c4c799c7c89b4e92da1` |

## Offline

- The code of the run makes no HTTP client, and `fastembed` is compiled without its model hub. The program still links one, for `download`.
- The tests run it with `HTTP_PROXY`, `HTTPS_PROXY` and `ALL_PROXY` set to a closed port. That would only stop code that uses those settings.
- While it ran, the process was polled for TCP and UDP sockets and none was seen (2 to 11 polls a run, so a very short connection could be missed).
- **The run with the network of the machine switched off was not done**: the session that built the spike could not switch it off without ending itself. To do it, build first, turn Wi-Fi off and unplug any cable, then run this in PowerShell from the repository root:

```powershell
.\crates\spikes\target\release\spike-embeddings.exe --data data\spike-embeddings-offline
Get-FileHash data\spike-embeddings-offline\results.json -Algorithm SHA256
```

It passes if the program ends without an error and the hash is `D26F94F73630EA3F1158B588A991D970BA1299F4AC7F8786FEC66CB83A82F75B`. The build is `cargo build --release --locked --manifest-path crates/spikes/Cargo.toml -p spike-embeddings`.

## Same vectors

- Two runs from different working folders, one of them reading the manifest from a file with CR and LF line endings, give a byte-identical `results.json`.
- With 1, 4, 8 and 16 threads, all 101,376 components of the 264 passage vectors are equal. The files themselves differ there, because `results.json` records the thread count; the hash above is for 8 threads.
- Another processor was not tried. ONNX Runtime picks its code by the processor, so the same bytes are not promised across machines.

## Speed and memory

| Threads | Passages per second | One question | Whole run |
| ---: | ---: | ---: | ---: |
| 1 | 6.9 | 8.5 ms | 39.5 s |
| 4 | 19.9 | 5.7 ms | 15.1 s |
| 8 | 22.8 to 24.7 | 5.3 to 6.0 ms | 12.7 to 13.5 s |
| 16 | 27.5 | 7.7 ms | 11.5 s |

- Loading takes about 2 s, which includes hashing the 487 MB.
- Peak working set is 1316 to 1318 MiB and peak committed memory 1333 to 1335 MiB, whatever the thread count. The spike reads the whole model into memory and gives `fastembed` the bytes; loading from the file may need less, and was not tried.
- The measured run stays under one minute, so it has no saved state. Ingestion of real manuals will not: it follows the long-process rules.

## Download

Measured on this connection: 7.3 s up to a stop after 150,000,000 bytes, 9.9 s for the rest, and 0.36 s for a run that only checked the files. A partial `model.onnx` of 460,000,000 bytes was continued from the real host.

## Installer

- **Model**: 487,352,503 bytes. With gzip level 9, `model.onnx` is 271,616,672 bytes and `tokenizer.json` 3,842,375.
- **ONNX Runtime**: linked into the program. The spike program is 29,202,432 bytes, the download code included.
- **DirectML**: the prebuilt library is the DirectML build, so the program imports `DirectML.dll` although it only uses the CPU. No copy is put beside the program, so it loads the one of Windows (10,239,288 bytes here). The installer must either rely on that or carry the 18.5 MB one, which has its own licence to check.
- **Processor**: pyke builds its x86-64 libraries for x86-64-v3, which includes AVX2 (its `ort` documentation, page "Prebuilt binaries"). A processor without it was not tried.
- **Visual C++ runtime**: the program imports `MSVCP140.dll`, `MSVCP140_1.dll`, `VCRUNTIME140.dll` and `VCRUNTIME140_1.dll`. The installer must carry them (`adr-011`).

## Retrieval, as a check that the vectors mean something

This does not compare models (WI-012 does), and 16 invented questions prove little.

| Question and passage | Passage ranked first of 8 |
| :--- | :--- |
| Same language | 8 of 8 |
| Different language | 3 of 8 |
| Different language, counting only the passages in the answer's language | 7 of 8, the eighth second |

Across languages the right passage was second or third in four of the five misses and fifth in one (the English question about the spark plug gap, whose passage is Spanish). Among the passages of its own language it was first in 7 of 8, so most misses are the model preferring passages in the language of the question. No reference implementation was run to tell the model's own weakness from a mistake in how it is used.

## What the next Work Items should do

- **WI-012**: measure retrieval from Spanish questions to English passages and back on real material before choosing the model. Catalog manuals in one language and questions in another is where this model did worst here.
- **Product (WI-010 onwards)**: turn off ONNX Runtime's telemetry. `ort` asks for it by default and `fastembed` creates its environment that way. Turning it off needs `ort` as a direct dependency, which this spike did not add. A text search of the cached `onnxruntime.lib` and of the program found the provider name `Microsoft.ML.ONNXRuntime` and Windows event functions, and no collector address or upload library of its own. That is not proof that nothing is sent: no traffic was captured.
- **Product**: a passage longer than 512 tokens loses its end without an error.
- Adopting the model, `fastembed` or ONNX Runtime needs its own ADR (`adr-013`). The spike's code is not reused without its own task.
