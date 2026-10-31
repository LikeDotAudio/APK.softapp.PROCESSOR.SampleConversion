# 🔍 Architecture audit — PROCESSOR.SampleConversion (2026-10-30)

Audited against the APK.audio multi-repo architecture standard: coupling, boundaries, duplication, contracts.
← [Audits](INDEX.md) · Improvements: [🛣Roadmap/IMPROVEMENTS.md](../%F0%9F%9B%A3Roadmap/IMPROVEMENTS.md)

## Bounded context
Audio file conversion via ffmpeg (channels, soxr resampling, FLAC / PCM, tags). Two Rust crates: the library + batch CLI at the root (`Sample_Conversion_rs`, `src/`, 202 lines) and the bus worker in `SRC/` (`apk-worker-sample-conversion`, 665 lines) answering `outgoing/job` with `incoming/result`, plus `Docker/` (container `Worker-SAMPLE_CONVERSION`). Everything tracked was read except the bodies of `SRC/src/lib.rs` tests.

## Context map
| Talks to | How (topic / endpoint / file / import) | Relationship |
|---|---|---|
| APK.plugin.SDK (`apk-plugin-runner`, `apkaudio-contracts`) | Cargo `tag = "sdk-v0.5"`, patched to the checkout locally and in the Dockerfile; job loop `apk_plugin_runner::jobs::JobWorker` | Conformist, by version |
| Monorepo root | compose `build.context: "../../../../../.."` (the SDK patch needs the checkout's runner/contracts) | build coupling, until the next SDK tag |
| Broker network | `networks.bus: external, name: apk-audio_default` | house pattern (broker brought up first, protected) |
| MQTT clients (Scanalyzer ⚙ Convert) | `…/sample_conversion/outgoing/job` → `…/incoming/result` (`schema: 1`), base64 audio in and out | Published Language (versioned JSON) |
| ffmpeg | `Command::new("ffmpeg")` with `guarded_args` | Anti-Corruption Layer |
| WEB.OsApi walker | `display.json` (`kind: rust`, `entry: SRC/Cargo.toml`, `requires`) | Customer–Supplier |

## Scorecard
| Category | Score (0–3) | Finding |
|---|---|---|
| Coupling & Cohesion | 2 | SDK by tag, one workspace under `SRC/`; the health bin still compiles the runner's source file and the image context is the repo root until an SDK tag carries `jobs` |
| Boundary Integrity | 2 | ffmpeg behind `guarded_args`; whole audio files still travel over MQTT as base64 |
| Duplication Control | 3 | One library for CLI and worker; one lock; the job loop is the runner's |
| Testing & Contracts | 3 | `SRC/check.sh`; answer shape pinned with `schema` |
| Change management | 2 | Worker 0.2.0, `schema: 1`; nothing tagged (tags are the owner's) |
Score key: 3 meets the standard · 2 minor gaps · 1 significant gaps · 0 absent / violated.

## Findings
1. **Health probe compiled from the runner's source file.** `SRC/Cargo.toml` `[[bin]] apk-plugin-health`. Waiting on DISCOVERY.Engine (handoff filed: `apk_plugin_runner::health_check()`).
2. **Image builds from the monorepo root.** Needs owner: publish an SDK tag carrying `apk_plugin_runner::jobs`; the COPYs of contracts/runner and the `--config` patches then go.
3. **Good — hardened worker.** `cap_drop: [ALL]`, `no-new-privileges`, `read_only`, tmpfs `/tmp`, non-root user, healthcheck via `apk-plugin-health`.
4. **Good — bad jobs are answered.** `handle_job` returns a failure document instead of dropping; limits come from `config.ini`.
5. **Bulk data on the bus.** `content_b64` in and out; a 32 MiB job is ~43 MiB of base64 through the broker each way. Needs owner: a file store both the caller (SCANALYZER Web_Front, not this repo) and the worker can reach; the job would then carry a reference.
