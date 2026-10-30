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

The whole program is `src/main.rs` (one binary, ~100 lines). It does no DSP itself: every conversion is delegated to the system `ffmpeg`.

| File | What it is |
|---|---|
| `src/main.rs` | The binary: parse the job manifest, run `ffmpeg` per job under `rayon`, print one JSON status line per job |
| `Cargo.toml` | Crate `Sample_Conversion_rs` (edition 2024); depends on `rayon`, `serde`, `serde_json` |
| `display.json` | The OS shell's display entry (`kind: "rust"`, `autostart: false`) |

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
    "metadata": { "artist": "APK" }
  }
]
```

| Field | Values the code acts on | `ffmpeg` arguments |
|---|---|---|
| `target_channels` | `"Mono"` / `"Stereo"`; anything else keeps the source layout | `-ac 1` / `-ac 2` |
| `target_sample_rate` | any rate string; `"Preserve"` leaves it alone | `-ar <rate> -af aresample=resampler=soxr` |
| `target_format` | `"FLAC"`; anything else becomes 24-bit PCM | `-c:a flac` / `-c:a pcm_s24le` |
| `metadata` | optional map; written **only** for FLAC targets | `-metadata k=v` per entry |

The container of a non-FLAC target is whatever `ffmpeg` infers from the `target_path` extension. There is no bit-depth choice (non-FLAC output is always 24-bit) and no BWF chunk writing.

### Output (stdout)
```
Starting <n> conversion jobs...
{"status": "success", "file": "<target_path>"}
{"status": "error", "file": "<target_path>", "error": "<ffmpeg stderr>"}
{"status": "complete"}
```
One status line per job, in completion order, then `complete`. A failed job does not stop the batch. A missing argument or an unreadable/unparseable manifest exits with code 1 before any job runs.

---

## 🚀 Usage & Integration
* **Web Portal Entry**: none — `display.json` registers it as a `rust` execution engine with `autostart: false`; no page is served
* **Remote Repository**: https://github.com/LikeDotAudio/APK.softapp.PROCESSOR.SampleConversion.git
* **Requires**: `ffmpeg` on `PATH` (built with `libsoxr` for the resampler filter)

```bash
cargo build --release
./target/release/Sample_Conversion_rs jobs.json
```

There are no tests. Nothing in the monorepo currently calls this binary (no caller writes a job manifest); it is a standalone tool.

---

## 🏛 Philosophy

* **Delegate the codec, own the batch.** The program never touches a sample: channel matrixing, resampling and encoding are all `ffmpeg` arguments (`src/main.rs`, the `Command::new("ffmpeg")` block). What it owns is the fan-out — `jobs.par_iter()` uses every core.
* **One bad file never stops the batch.** Each job reports `success` or `error` on its own line and the loop carries on; only a broken manifest aborts the run (`src/main.rs`, `match cmd.output()`).
* **Quality over speed when resampling.** Any rate change goes through the SoX resampler (`aresample=resampler=soxr`), never `ffmpeg`'s default.
* **Machine-readable progress.** Status goes to stdout as one JSON object per line so a calling UI can follow along — the same streamed-lines idea the sibling `PROCESSOR.SampleAnalyzer` uses.

---

## 🛣 Plans
Plans for this app live only in the monorepo roadmap: `Documentation/🛣Roadmap/roadmap.htm`.

<!-- wiki:smoke -->
**Smoke test** — ✅ PASS 1/1 since 2026-10-30 12:51 EDT — [results](Documentation/%F0%9F%A7%A9Manual%20and%20Artifacts/SMOKE.md)
<!-- /wiki:smoke -->
