# 🔍 Architecture audit — PROCESSOR.SampleConversion (2026-10-30)

Audited against the APK.audio multi-repo architecture standard: coupling, boundaries, duplication, contracts.
← [Audits](INDEX.md) · Improvements: [🛣Roadmap/IMPROVEMENTS.md](../%F0%9F%9B%A3Roadmap/IMPROVEMENTS.md)

## Bounded context
Audio file conversion via ffmpeg (channels, soxr resampling, FLAC / PCM, tags). Two Rust crates: the library + batch CLI at the root (`Sample_Conversion_rs`, `src/`, 202 lines) and the bus worker in `SRC/` (`apk-worker-sample-conversion`, 665 lines) answering `outgoing/job` with `incoming/result`, plus `Docker/` (container `Worker-SAMPLE_CONVERSION`). Everything tracked was read except the bodies of `SRC/src/lib.rs` tests.

## Context map
| Talks to | How (topic / endpoint / file / import) | Relationship |
|---|---|---|
| APK.plugin.SDK (`apk-plugin-runner`, `apkaudio-contracts`) | Cargo `tag = "sdk-v0.7"`, pinned in Cargo.lock; job loop `apk_plugin_runner::jobs::JobWorker` | Conformist, by version |
| Broker network | `networks.bus: external, name: apk-audio_default` | house pattern (broker brought up first, protected) |
| MQTT clients (Scanalyzer ⚙ Convert) | `…/sample_conversion/outgoing/job` → `…/incoming/result` (`schema: 2`), file-store URLs in and out (base64 inline deprecated) | Published Language (versioned JSON) |
| Storage-Portal file store (DATABASE.server.SQL) | HTTP `GET source_url`, `PUT result_url` under `file_store_origins` + `/api/files/` | Customer (routes pending, handoff) |
| ffmpeg | `Command::new("ffmpeg")` with `guarded_args` | Anti-Corruption Layer |
| WEB.OsApi walker | `display.json` (`kind: rust`, `entry: SRC/Cargo.toml`, `requires`) | Customer–Supplier |

## Scorecard
| Category | Score (0–3) | Finding |
|---|---|---|
| Coupling & Cohesion | 3 | Builds from its own repository: SDK by tag and pinned git revs in Cargo.lock, image context `SRC/`; no other repository's file compiled or copied |
| Boundary Integrity | 2 | ffmpeg behind `guarded_args`; audio by file-store URL (the inline base64 path remains, deprecated, until the caller switches) |
| Duplication Control | 3 | One library for CLI and worker; one lock; the job loop is the runner's |
| Testing & Contracts | 3 | `SRC/check.sh`; answer shape pinned with `schema` |
| Change management | 2 | Worker 0.2.0, `schema: 1`; nothing tagged (tags are the owner's) |
Score key: 3 meets the standard · 2 minor gaps · 1 significant gaps · 0 absent / violated.

## Findings
1. **Good — hardened worker.** `cap_drop: [ALL]`, `no-new-privileges`, `read_only`, tmpfs `/tmp`, non-root user, healthcheck via `apk-plugin-health`.
2. **Good — bad jobs are answered.** `handle_job` returns a failure document instead of dropping; limits come from `config.ini`.
3. **Bulk data on the bus — worker side moved to URLs.** The worker takes `source_url`/`result_url` on the Storage-Portal file store and answers `result.url`; the inline `content_b64` remains for one release. Waiting on Storage-Portal's file-store routes (DATABASE.server.SQL) and the caller (SCANALYZER Web_Front) — handoffs filed.
