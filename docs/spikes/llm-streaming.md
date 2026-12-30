# Spike: LLM streaming

TASK-027 (WI-008). The motorcycle, the questions and the passages are invented. No manual was read.

## Question

How long to the first text and to the full answer? Does JSON output that we validate work while streaming (`adr-001`)? Can a request be cancelled? Can we tell a rejected key from no internet (`AC-FR023-02`, `-03`)? Are tokens and cost reported?

## Result

| Question | Answer |
| :--- | :--- |
| Time to first text and to the full answer | Thinking off: median 0.52 s and 0.65 s. Thinking on: 0.82 s and 0.87 s. Six short answers each, one run. |
| JSON while streaming | Yes: 6 of 6 answers passed our validation. No blank answer was seen; DeepSeek says one can happen. |
| Cancel a request? | The program drops the stream at the first text (0.51 s) and goes on. **Not shown**: that the provider then stops generating or billing. |
| Rejected key or no internet? | Yes against a local server and a closed port. No real 401 and no machine without network was tried. |
| Tokens and cost | Tokens: yes, in the last chunk of the stream. Cost: not reported; the program works it out. |

## Method

```sh
cargo run --locked --manifest-path crates/spikes/Cargo.toml -p spike-llm              # run or resume
cargo run --locked --manifest-path crates/spikes/Cargo.toml -p spike-llm -- status    # done, left, calls and cost
```

- It is a debug build: `ecta-dev-env`, which reads `LLM_API_KEY` from the environment or `.env`, fails a release build.
- 19 planned calls: each of 3 questions twice with thinking off and on, in turns; each once with JSON output, off and on; and one that is cancelled. Each request holds the two passages of its question, `max_tokens` (800, or 4000 with thinking) and `"thinking": {"type": "enabled" or "disabled"}`. No effort is set, so thinking uses the provider's default. It holds no `user_id`.
- One call with its retries is a unit of work, saved in `data/spike-llm/runs/`. The same command resumes; changed questions, address, model, request templates (the prompts and the shape of the request), either `max_tokens` limit or program version stop it, and `--restart` begins a new folder. A saved result that is lost or damaged is asked again.
- `data/spike-llm/ledger.json` records each attempt with its worst cost before it is sent, and its real cost afterwards. It allows 30 calls and 1 USD. No restart or setting resets it, `--data` does not move it, a second run cannot use it at the same time, and a damaged ledger stops the run. So does a removed one: it leaves a mark beside itself (`ledger.used`) and is also known by the results saved beside it, whatever `--data` says. The count can be reset by hand, which no local file can prevent. The ledger of the real run has no `ledger.used` mark yet (it gets one at its next call), so until then deleting `ledger.json` and `runs/` resets it; afterwards the mark has to go too, as with the whole `data/spike-llm/` folder. Each checkout of the repository has its own ledger, so the limit is per checkout.
- Retries: at most 3 attempts a unit, all made by `ecta-resilience`, with waits of 1 and 2 s, for too many requests, a server error, no connection, a time limit or a broken stream. A rejected key, no balance or any other refusal stops the run at once. The limits are 60 s without new bytes (keep-alive comments are bytes) and 300 s for a unit.
- Two things are assumed, not checked against a bill: that a request DeepSeek turns down with a 4xx costs nothing, and that the published prices below are the ones charged.
- An `HTTPS_PROXY` or `ALL_PROXY` environment variable applies to the provider: the request then goes through that proxy in an HTTPS tunnel, which shows it the host name but not the key or the text, unless it intercepts TLS. The Windows proxy settings are not read. No proxy is used for a test server.
- The event stream is read by our own parser (`eventsource-stream` is excluded, `adr-013`).
- A blank answer, invalid JSON, JSON of another shape, or an answer cut off at `max_tokens` is saved as a result, and the run goes on.

Machine: AMD Ryzen 7 7735HS, Windows 11. Rust 1.100.1, `reqwest` 0.13.6 with Windows' own TLS. Address `https://api.deepseek.com`, model name `deepseek-flash`, which DeepSeek's pricing page says is served by DeepSeek-V4.1-Flash-1214 (the program does not record the model the answers name).

## The real run

**The figures below come from the code at commit `e255c29`, and the run was not repeated.** After it, the saved identity gained the request templates and both token limits, and the ledger guard was tightened, so the command now refuses to resume that saved run (the requests themselves did not change). The questions of the run are those whose hash its `state.json` records: `f5cc9e6c03672cd60eaf8b4fbd33fa6c42729a52119ae9ad06851e4feb57b741` (SHA-256 of the questions as compact JSON).

**Another full run needs 19 calls and only 11 of the 30 remain**, so it would stop partway and needs a new approval.

One run, on Wednesday 2026-12-30 at 07:22 UTC, finished in about 15 s: 19 units, 19 calls, no retry. The same command run again sent nothing. Its result files are in the Git-ignored `data/` of the machine that ran it. A new run would give other answers, times and counts (the plan's rerun exception).

### Times

Milliseconds from sending the request. "First text" is the first piece of the answer, not of the reasoning.

| Calls | Thinking | First text: median (lowest to highest) | Full answer: median (lowest to highest) |
| :--- | :--- | :--- | :--- |
| 6 text | off | 518 (466 to 977) | 653 (579 to 1085) |
| 6 text | on | 819 (690 to 1013) | 875 (702 to 1058) |
| 3 JSON | off | 542 (490 to 809) | 743 (713 to 936) |
| 3 JSON | on | 959 (803 to 1015) | 1022 (880 to 1056) |

With thinking on, the first reasoning arrived after a median 502 ms (451 to 603). The highest time with thinking off (977 ms) was the first call of the run, which also opens the connection.

These are small requests (112 to 208 input tokens) with short answers, from one place at one hour. They say which mode is faster here, not how long a real question with real passages will take. Whether thinking gives better answers was not measured: every answer of both modes matched its passage.

### Tokens and cost

- The last chunk carries `prompt_tokens`, `completion_tokens`, cache hits and misses and `reasoning_tokens` (`stream_options.include_usage`).
- Output tokens: 4 to 36 with thinking off, 25 to 67 with thinking on, of which 19 to 40 were reasoning. No input token was served from the cache.
- Cost, at most: **0.002769 USD** for the 19 calls. 0.001472 USD is from the usage of the 18 whole answers. The rest, 0.001298 USD, is the worst cost of the cancelled call, which reports no usage.
- Prices are those of [DeepSeek's pricing page](https://api-docs.deepseek.com/quick_start/pricing) read on 2026-12-30, peak rates: 0.30 USD per million input tokens not in the cache, 0.006 cached, 1.20 output. The run fell in the peak hours the page gives (06:00 to 10:00 UTC on weekdays). The account's balance was not read, so the amount billed was not checked.

## JSON output while streaming

`response_format` `{"type": "json_object"}` streams like plain text: the pieces joined are the JSON. It needs the word "json" and an example in the prompt. DeepSeek takes no schema, so the program checks itself: an object with a text `answer` and a list `passages`. The content can only be checked once the stream ends. DeepSeek's [JSON page](https://api-docs.deepseek.com/guides/json_mode) says the content may be only spaces; that is saved as `blank`.

## Telling failures apart

| Failure | Code | Tried against | Attempts | Counted cost |
| :--- | :--- | :--- | ---: | :--- |
| Rejected key (401) | `llm.key_rejected` | local server | 1 | none |
| No balance (402) | `llm.no_balance` | local server | 1 | none |
| Too many requests (429) | `llm.rate_limited` | local server | 3 | none |
| Server error (500, 503) | `llm.server` | local server | 3 | worst |
| No connection | `llm.offline` | closed local port | 3 | none |
| No answer in time | `llm.timed_out` | local server | 3, or 1 at the limit of the unit | worst |
| Stream ends before `[DONE]` | `llm.stream.stopped_early` | local server | 3 | worst |

The codes of the refusals are those of [DeepSeek's error page](https://api-docs.deepseek.com/quick_start/error_codes). `llm.offline` means no connection could be made, which also covers a name that does not resolve or a failed TLS handshake; neither was tried. A `Retry-After` header is not read.

## Interruption

On Ctrl+C or Ctrl+Break the run names the unit it was asking, says to run the same command again and ends with code 130. The tests interrupt it with a timer (`--interrupt-after-ms`, kept because a test cannot send a console Ctrl+C on Windows without unsafe calls or another library) while it waits for an answer, reads one, or waits before a retry. **A real Ctrl+C was not tried.** An interrupted call stays counted at its worst cost. At the call or cost limit the run does not say to run it again: it says that doing so sends nothing more. `status` still words such a run as one to resume.

## What the next Work Items should do

- **WI-017**: start with thinking off, and turn it on only if the evaluation shows better answers for the added delay.
- **WI-017**: retry a stream only while nothing of it has been shown. This spike retries a broken stream from the start, which in a chat would write the answer twice.
- **WI-017**: validate the JSON after the stream ends, and decide what the mechanic sees for a blank or invalid answer. An answer that must be validated before it is shown loses the benefit of the first text.
- **WI-017, WI-018**: keep a rejected key, no balance and no connection as separate messages, and end none of them with an automatic retry.
- **WI-018**: cancelling closes the connection; do not tell the user that it stops the cost.
- Using `reqwest` in the product needs its own ADR: `adr-013` lists it only for spikes. The spike's code is not reused without its own task.
