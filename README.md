# PROCESSOR.SampleConversion

> ⚙️ **Sample Conversion** — a small Rust command-line batch converter for the APK.audio Scanalyzer suite. It reads a JSON list of conversion jobs and runs one `ffmpeg` per job, in parallel across every CPU core.

---

## 🧩 Architectural Role
* **Family**: PROCESSOR (data processing and transformations)
* **Category**: Scanalyzer / DSP Core (`display.json` `group` / `subGroup`)
* **Pipeline Stage**: after analysis — turns a library of samples into a delivery format (channel count, sample rate, codec)

---

## ⚙️ Repository Overview
A standalone Git repository, mounted as a submodule at `PODS/POD.THIN/Softapps/PROCESSOR/PROCESSOR.SampleConversion` in the APK.audio monorepo.

The program is `SRC/conversion/src/lib.rs` (the job, its `ffmpeg` arguments, its status line) and `SRC/conversion/src/main.rs` (the batch CLI over it); `SRC/` runs the same library as a worker on the bus. It does no DSP itself: every conversion is delegated to the system `ffmpeg`.

| File | What it is |
|---|---|
| `SRC/conversion/src/lib.rs` | Library `sample_conversion`: `Job`, each job's `ffmpeg` arguments (`ffmpeg_args`), `run_job`, and the JSON status line (built with `serde_json`), plus 4 unit tests |
| `SRC/conversion/src/main.rs` | The binary `Sample_Conversion_rs`: parse the job manifest and run every job under `rayon`, one status line each |
| `SRC/` | The worker crate `apk-worker-sample-conversion`: one job from the bus through `ffmpeg_args`, on `apk-plugin-runner`, with its `config.ini` (section `[sample_conversion]`) |
| `Docker/` | The worker stack: container `Worker-SAMPLE_CONVERSION` (ffmpeg in the image), project `workers`, no port |
| `SRC/conversion/Cargo.toml` | Crate `Sample_Conversion_rs` (edition 2024); depends on `rayon`, `serde`, `serde_json`; a member of the `SRC/` workspace (it sat at the repository root until 2026-10-30) |
| `SRC/check.sh` | Every check in one command: `cargo test --workspace --locked` in `SRC/` |
| `display.json` | The OS shell's display entry (`kind: "rust"`, `autostart: false`, `entry: SRC/Cargo.toml`), describing the CLI and the worker, with `requires: {plugins: [sample_conversion], services: [broker]}` |

### The job manifest
The single argument is a path to a JSON array of jobs:

```json
[
  {
    "source_path": "/library/kick.aif",
    "target_path": "/out/kick.flac",
    "target_format": "FLAC",
    "target_channels": "Mono",
    "target_sample_rate": "48000",
    "target_bit_depth": "24",
    "metadata": { "artist": "APK" }
  }
]
```

| Field | Values the code acts on | `ffmpeg` arguments |
|---|---|---|
| `target_channels` | `"Mono"` / `"Stereo"`; anything else keeps the source layout | `-ac 1` / `-ac 2` |
| `target_sample_rate` | any rate string; `"Preserve"` leaves it alone | `-ar <rate> -af aresample=resampler=soxr` |
| `target_format` | `"FLAC"`; anything else is PCM | `-c:a flac` / `-c:a pcm_…` |
| `target_bit_depth` | optional `"16"` / `"24"` / `"32f"`; absent or `"Preserve"` → 24-bit PCM, source depth for FLAC | PCM: `pcm_s16le` / `pcm_s24le` / `pcm_f32le`; FLAC: `-sample_fmt s16`, or `s32` + `-bits_per_raw_sample 24` (FLAC has no float, so `32f` is 24) |
| `metadata` | optional map; written for every format (Vorbis comments in FLAC, LIST/INFO in WAV) | `-metadata k=v` per entry |

The container of a non-FLAC target is whatever `ffmpeg` infers from the `target_path` extension. There is no BWF chunk writing.

### Output (stdout)
```
{"status":"start","total":<n>}
{"file":"<target_path>","status":"success"}
{"error":"<ffmpeg stderr, one line>","file":"<target_path>","status":"error"}
{"status":"complete"}
```
Every stdout line is a JSON object built with `serde_json` (keys in alphabetical order), so a quote or backslash in a path or an ffmpeg error cannot break it. One status line per job, in completion order, then `complete`. A failed job does not stop the batch. A missing argument or an unreadable/unparseable manifest exits with code 1 before any job runs.

---

### As a worker (`Worker-SAMPLE_CONVERSION`, POD.workers)

The converter answers jobs on the bus (LOOSE-workers-convert-rest). A client subscribes to
`APK.audio/System/Protocols/sample_conversion/incoming/result`, then publishes to
`APK.audio/System/Protocols/sample_conversion/outgoing/job`:

```json
{"job_id": "<yours>",
 "source_url": "/api/files/sample_conversion/<job_id>/kick.aif",
 "result_url": "/api/files/sample_conversion/<job_id>/kick.flac",
 "target_format": "FLAC", "target_channels": "Mono", "target_sample_rate": "48000",
 "target_bit_depth": "16", "metadata": {"artist": "APK"}}
```

**The audio goes by URL, not over the bus** (owner's decision 2026-10-30, `SRC/src/file_store.rs`):
the worker GETs `source_url` from the Storage-Portal file store, converts, PUTs the result to
`result_url` and answers `result: {filename, format, bytes, url}`. A bare path is resolved against
the first `file_store_origins` origin in `SRC/config.ini` (in-network `http://Storage-Portal`), so a
browser names the file it uploaded through its own origin; any URL outside those origins and
`file_store_path` (`/api/files/`) — another host, `..`, a query — is refused before anything is
fetched. **Deprecated for one release:** `filename` + `content_b64` in place of the two URLs still
works; its answer carries the file as `result.content_b64` and says `result.deprecated`. The file
store routes themselves are Storage-Portal's (`DATABASE.server.SQL` `nginx.conf`, `/api/files/`).

The target fields are the manifest's, checked against the values the CLI knows (anything else is
refused, so no field reaches ffmpeg as an option). The job never names a path: the file is staged
in the container's `/tmp` tmpfs and removed before the answer. ffmpeg is run with the CLI's own
`ffmpeg_args`, plus `-protocol_whitelist file -f <demuxer>` in front of `-i`, the demuxer forced
from the file's extension (wav, aiff, flac, mp3, ogg, m4a, caf, w64 — nothing else is read). The
answer carries `schema: 2`, the same `job_id`, `ok`, and `result: {filename, format, bytes, url}`.
Limits are in `SRC/config.ini`: 32 MiB in, 120 s of ffmpeg. Measured 2026-10-30: a 1 s mono WAV
asked for as 48 kHz 24-bit stereo FLAC with an `artist` tag came back as exactly that (ffprobe).

```bash
docker compose -f PODS/POD.workers/Docker/docker-compose.yml up -d --build sample-conversion
bash SRC/check.sh                                # guarded arguments, refused fields, a real conversion, the answer shape
```

## 🚀 Usage & Integration
* **Web Portal Entry**: none — `display.json` registers it as a `rust` execution engine with `autostart: false`; no page is served
* **Remote Repository**: https://github.com/LikeDotAudio/APK.softapp.PROCESSOR.SampleConversion.git
* **Requires**: `ffmpeg` on `PATH` (built with `libsoxr` for the resampler filter)

```bash
cargo build --release
cargo test
<target>/release/Sample_Conversion_rs jobs.json   # <target> = the root target/ inside the monorepo
```

`cargo test -p Sample_Conversion_rs` (in `SRC/`) runs 4 unit tests (argument building and status-line escaping). Nothing in the monorepo calls the CLI binary (no caller writes a job manifest); the worker below is how a bench client reaches the converter, and Scanalyzer's footer ⚙ Convert (`SCANALYZER.Like.audio/Web_Front/src/components/ConvertMenu.tsx`) is its client: the selected sample goes out as one job and comes back playable and downloadable.

---

## 🏛 Philosophy

* **Delegate the codec, own the batch.** The program never touches a sample: channel matrixing, resampling and encoding are all `ffmpeg` arguments (`SRC/conversion/src/lib.rs`, `ffmpeg_args`). What it owns is the fan-out — `jobs.par_iter()` uses every core.
* **One bad file never stops the batch.** Each job reports `success` or `error` on its own line and the loop carries on; only a broken manifest aborts the run (`SRC/conversion/src/lib.rs`, `run_job`).
* **Quality over speed when resampling.** Any rate change goes through the SoX resampler (`aresample=resampler=soxr`), never `ffmpeg`'s default.
* **Machine-readable progress.** Status goes to stdout as one `serde_json`-built object per line so a calling UI can follow along — the same streamed-lines idea the sibling `PROCESSOR.SampleAnalyzer` uses.

---

The wiki — [start here](Documentation/README.md): [PRINCIPLES](Documentation/%F0%9F%8F%9BPhilosophy/PRINCIPLES.md), [ARCHITECTURE](Documentation/%F0%9F%A7%A9Manual%20and%20Artifacts/ARCHITECTURE.md), [DELIVERY](Documentation/%F0%9F%8C%8DPublishing/DELIVERY.md).

---

## 🛣 Plans
Plans for this app live only in the monorepo roadmap: `Documentation/🛣Roadmap/roadmap.htm`.

<!-- wiki:smoke -->
**Smoke test** — ✅ PASS 2/2 since 2026-11-12 00:40 EST — [results](Documentation/%F0%9F%A7%A9Manual%20and%20Artifacts/SMOKE.md)
<!-- /wiki:smoke -->

## Documentation

- [Manual](Documentation/🧩Manual%20and%20Artifacts/MANUAL.md)
- [Contracts](Documentation/🤝Standards%20and%20Protocols/CONTRACTS.md)
- [Character](Documentation/🏛Philosophy/CHARACTER.md)
- [Development ideas](Documentation/💡Notes%20and%20Ideas/DEVELOPMENT-IDEAS.md)
