# Delivery — PROCESSOR.SampleConversion

← [Wiki home](../README.md)

## Build and test

```bash
cd SRC && cargo build --release -p Sample_Conversion_rs   # → <target>/release/Sample_Conversion_rs
bash SRC/check.sh                                        # worker 15 + library 4 (2026-10-31, `git archive HEAD` alone)
```

Inside the APK.audio checkout `<target>` is the root `target/` (`cargo metadata` says where).
Runtime needs `ffmpeg` built with `libsoxr` on `PATH`.

## Where it lands

The CLI binary lands nowhere, automatically: no workflow, image or script builds or runs it. The
library runs in one image, the worker:

| What | Built by | Lands |
|---|---|---|
| `SRC/` (worker + `conversion/`) | `Docker/Dockerfile`, context this repository's `SRC/` (SDK tag and pinned git sources in Cargo.lock; nothing from the monorepo); `cargo build --release --locked`; the runtime stage installs Debian's `ffmpeg` | the **Worker-SAMPLE_CONVERSION** container (`worker-sample-conversion:local`, project `workers`, no port); after an edit, `docker compose -f PODS/POD.workers/Docker/docker-compose.yml up -d --build sample-conversion` |

The files themselves:

- The repo is a submodule at `PODS/POD.THIN/Softapps/PROCESSOR/PROCESSOR.SampleConversion`,
  also reachable as Scanalyzer's `Sample_Conversion_rs` symlink.
- The web-static image (`PODS/POD.THIN/WEB.Frontend-Assets/Docker/Dockerfile`) copies the
  Softapps tree, so `display.json` reaches the launcher and the `.rs` source sits in the image
  unserved; the monorepo's FTPS upload to https://apk.audio/APK:Softapps/ carries the same
  files (minus `.md`). Neither builds the crate.

## Not automated

- Building, testing and installing the binary.
- Any caller of the CLI: nothing writes a job manifest. (The worker's caller is Scanalyzer's footer ⚙ Convert, `Web_Front/src/components/ConvertMenu.tsx`; it needs `Worker-SAMPLE_CONVERSION` up and the broker's WebSocket on :9001.)

## Delivered from the 2026-10-30 audit
- **Audio off the bus** — Storage-Portal now serves `GET/PUT /api/files/sample_conversion/…` (DATABASE.server.SQL 9517184, retention 5490abf) and the Scanalyzer caller uses it (3567a51); the inline `content_b64` path stays deprecated for one release.

- **Root crate into SRC/ (CC-03, from the SDK/contracts audit)** — `Cargo.toml`, `src/` moved to `SRC/conversion/`, a member of the `SRC/` workspace; the root `Cargo.lock` is gone (one lock). Dockerfile COPYs only `SRC/`. Verified by `cargo test --workspace` and `docker build` of the worker image.
- **display.json requires + describes the worker (WK-07, item 5)** — `requires: {plugins: [sample_conversion], services: [broker]}`; the description names the CLI and Worker-SAMPLE_CONVERSION; `entry: SRC/Cargo.toml`.
- **SDK by tag** — `apk-plugin-runner` / `apkaudio-contracts` from APK.plugin.SDK `tag = "sdk-v0.5"` at the time; git-excluded `SRC/.cargo/config.toml` and the Dockerfile's `--config` patch them to the checkout (the lexical-path workaround comment is gone); Cargo.lock refreshed (contracts 0.2.0, W01 handoff). Standalone needed the next SDK tag — since done: `sdk-v0.7`, no local patch ("The image builds from this repository alone", below).
- **Job loop from the runner** — `run_job_agent` is `apk_plugin_runner::jobs::JobWorker`; the local `JobLane` / `Refused` / `busy` / `JOB_QUEUE` and the hand-built rumqttc session are deleted (their tests live in the runner now).
- **Versioned answer + contract test (item 3)** — every answer carries `schema: 1` (`SCHEMA`); `the_answer_shape_is_pinned` holds the document and `result` keys.
- **One local check (item 2)** — `SRC/check.sh` runs `cargo test --workspace --locked` (worker 10, library 4 then; 15 + 4 on 2026-10-31); the root CI verifies nothing on purpose.
- **Health probe from the runner, not its source file** — `SRC/src/bin/apk-plugin-health.rs` is one line over `apk_plugin_runner::health_check()` (W02 foundation); the `[[bin]]` that compiled DISCOVERY.Engine's `RUNNER/src/bin/apk-plugin-health.rs` by path is gone. Verified by `bash SRC/check.sh` and `docker build`.
- **The image builds from this repository alone** — `Docker/Dockerfile` copies only `SRC/` (compose `context: ../SRC`); the COPYs of `contracts/` and DISCOVERY.Engine's runner and every `--config patch` are gone. `SRC/Cargo.toml` takes runner and contracts by SDK tag (`sdk-v0.7` after the coordinator's repin; jobs arrived in `sdk-v0.6`); Cargo.lock now records those GitHub sources (no local patch). Verified by a compose build of `Docker/Dockerfile` with context `SRC/` and `cargo test --workspace` against GitHub.
- **Audio by URL, worker side (owner's decision)** — `SRC/src/file_store.rs`: a job names `source_url` + `result_url` on the Storage-Portal file store (paths preferred, resolved against `file_store_origins` = `http://Storage-Portal`, under `file_store_path` = `/api/files/`, both in `SRC/config.ini`); the worker GETs, converts, PUTs and answers `result.url` — no audio on the bus. Any other host, `..`, query or missing `result_url` is refused before a fetch; a source over `max_job_bytes` is refused while reading. Inline `content_b64` stays for one release as a deprecated fallback (`result.deprecated`). `schema` 1 → 2. HTTP by `ureq` 2.12 (rustls, no redirects). 15 worker tests (a local HTTP store: fetch→convert→PUT, path form, refusals, 404, oversize). The Storage-Portal routes and the caller's switch are handoffs (DATABASE.server.SQL, SCANALYZER.Like.audio).
- **SDK `sdk-v0.9`** (PLAN-3432.01) — `SRC/Cargo.toml` takes the SDK at `tag = "sdk-v0.9"`; `SRC/Cargo.lock` re-resolved minimally against GitHub. Verified 2026-10-31: the tree alone (`git archive`, no `.cargo` patch) against GitHub, `cargo test --workspace --locked` in `SRC` — 19 pass; one `apkaudio-contracts` in the lock.

## Delivered 2026-11-11 – 2026-11-12

From this repository's own commits (the commit message is the record):

- pin sdk-v2.4 (ROAD-3731: contracts 2.4.0 published) (`c95c08b`)
- wiki: lanes, README and smoke result refreshed (wiki.py + smoke.py) (`220e715`)
- docs(smoke): pass — results in the wiki (`e89b806`)

## Releases
- **Released `2.0.0`, tag `v2.0.0`** (2026-11-01, ROAD-3452, the owner's V2) — on `sdk-v2.0` (contracts 2.0.0); every manifest says 2.0.0; GitHub release `v2.0.0`.
