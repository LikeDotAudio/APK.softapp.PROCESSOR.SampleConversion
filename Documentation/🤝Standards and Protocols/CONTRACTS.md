# Contracts: PROCESSOR.SampleConversion

## CLI
`Sample_Conversion_rs <manifest.json>`: a JSON array of `Job`. Exit 1 when the manifest is missing or invalid.
Standard output is JSON lines: `start` (with `total`), one per job, `complete`.

`Job` (`SRC/conversion/src/lib.rs:17`): `source_path`, `target_path`, `target_format`, `target_channels`,
`target_sample_rate`, optional `target_bit_depth`, `metadata` map.
`ffmpeg_args(job)` (line 34): FLAC or PCM codec; `aresample=resampler=soxr` when the rate changes; default 24-bit PCM.

## Bus
| Direction | Topic | Retained |
|---|---|---|
| In | `APK.audio/System/Protocols/sample_conversion/outgoing/job` | no |
| Out | `APK.audio/System/Protocols/sample_conversion/incoming/result` | no |
| Out | `…/incoming/api`, config, state, will (`apk-plugin-runner`) | as the runner sets them |

Job: `{job_id, source_url, result_url, filename?, target_format, target_channels, target_sample_rate, target_bit_depth, metadata}`.
Deprecated for one release: `filename` + `content_b64`.
Answer: `{schema: 2, job_id, tool: "PROCESSOR.SampleConversion", ok, result: {filename, format, bytes, url}, error, elapsed_ms}`
(`SRC/src/lib.rs:45-57`).

## Accepted values
Format `WAV|FLAC`; channels `Mono|Stereo|Preserve`; rate 8000..384000 or `Preserve`; depth `16|24|32f|Preserve`;
metadata keys letters, digits and `_` (`SRC/src/lib.rs:104`, `handle_job_with` at 139).

## File store
`SRC/src/file_store.rs`: allowed origins `http://Storage-Portal`, path `/api/files/`; no redirects (line 88);
any other host, `..` or query is refused. Route `/api/files/` is served by `DATABASE.server.SQL` `nginx.conf`.

## Safety
`guarded_args` puts `-protocol_whitelist file -f <demuxer>` before `-i` (`SRC/src/lib.rs:251`).

## Config and deploy
`SRC/config.ini` `[sample_conversion]`: `raise`, `enabled`, `max_job_bytes` (33554432), `timeout_s` (120),
`file_store_origins`, `file_store_path`. `SRC/agent.toml`: telemetry on 127.0.0.1:8230, `APK_TELEMETRY_PORT`.
Container `Worker-SAMPLE_CONVERSION`: no port, read-only root, all capabilities dropped, `/tmp` tmpfs 96 MB.
Environment: `MQTT_HOST`, `MQTT_PORT`, `APK_MQTT_USERNAME`, `APK_MQTT_PASSWORD`, `APK_NODE`, `APK_IMAGE_REV`, `APK_POD`.

## Dependencies
`apk-plugin-runner` and `apkaudio-contracts` by tag `sdk-v2.5` (`SRC/Cargo.toml:35-36`).

## File store calls
| Call | Use | Kept at |
|---|---|---|
| `GET <source_url>` | fetch the source; refused above `max_job_bytes` | `SRC/src/file_store.rs:92` |
| `PUT <result_url>` | store the result with its content type | `SRC/src/file_store.rs:109` |

## Manifest, health and check
`display.json`: `id` `SampleConversion_Engine`, `kind` `rust`, `entry` `SRC/Cargo.toml`, `topic` `APK.audio/Gui/Display/SampleConversion_Engine`, `requires` plugin `sample_conversion` and service `broker`.

The container health check is `apk-plugin-health` (`Docker/docker-compose.yml`). The container joins the networks `workers` and `apk-audio_default`. `APK_WORKER_MQTT_HOST` and `APK_WORKER_MQTT_PORT` set the broker that compose gives to the worker.

`bash SRC/check.sh` runs `cargo test --workspace --locked`. It is the check before a push.

The worker also sends `APK.audio/System/Log/sample_conversion/{level}` and retained `APK.audio/System/Problems/sample_conversion/{key}` through `apk-plugin-runner`.

## Names in the source that are not contracts

The source holds these names. Each one is not a contract, for the reason given.

| Name | File and line | Why |
|---|---|---|
| `/api/files/sc/j1/tone` | `SRC/src/lib.rs:598` | test value: a file of the unit test store (`tone.wav`); instance of the path `/api/files/…` |
| `/api/files/big` | `SRC/src/lib.rs:636` | test value: a file of the unit test store; instance of the path `/api/files/…` (the source adds `.wav`) |
| `/api/files/none` | `SRC/src/lib.rs:638` | test value: a file of the unit test store; instance of the path `/api/files/…` (the source adds `.wav`) |

## Job rules
| Contract | Value | Kept at |
|---|---|---|
| `job_id` | A non-empty string; else the answer has `job_id: null` and `ok: false` | `SRC/src/lib.rs:146-149` |
| `filename` | From the job, else the last segment of `source_url`; its extension picks the demuxer | `SRC/src/lib.rs:167-175` |
| Input extensions | `wav`, `wave`, `w64`, `aif`, `aiff`, `aifc`, `flac`, `mp3`, `ogg`, `oga`, `opus`, `m4a`, `mp4`, `mov`, `alac`, `caf` | `SRC/src/lib.rs:88-100` |
| Field defaults | `WAV`, `Preserve`, `Preserve`, `Preserve` | `SRC/src/lib.rs:177-182` |
| Result name | The source stem plus `.wav` or `.flac` | `SRC/src/lib.rs:233-234` |
| Store PUT type | `audio/flac` or `audio/wav` | `SRC/src/lib.rs:236` |
| Deprecated answer | `result: {filename, format, bytes, content_b64, deprecated}` | `SRC/src/lib.rs:240-246` |
| Packet ceiling | `max_job_bytes * 2/3 * 4 + 65536` bytes | `SRC/src/lib.rs:343,349` |
| Queue | The runner answers `busy` (without `schema`) past four waiting jobs | `SRC/src/lib.rs:55-56,334-336` |
| Bare path | A URL that starts with `/` is resolved against the first origin | `SRC/src/file_store.rs:62-67` |
| Refused URL forms | Path with `..`, `?`, `#` or a backslash | `SRC/src/file_store.rs:81-83` |

## Self test and telemetry
| Contract | Value | Kept at |
|---|---|---|
| Self test | The runner answers `outgoing/selftest_run`; checks `landing_spots_build`, `config_section_still_names_this_module`, `a_job_round_trips_through_ffmpeg`, all `Depth::Own` | `SRC/src/self_test.rs:12,182-203` |
| Telemetry | `GET /status`, `GET /telemetry` on `127.0.0.1:8230`; `APK_TELEMETRY_PORT` moves it, `0` turns it off | `SRC/agent.toml:15-21` |

## Library API
| Crate | Public items | Kept at |
|---|---|---|
| `sample_conversion` | `Job`, `ffmpeg_args`, `status`, `run_job` | `SRC/conversion/src/lib.rs:17,34,82,89` |
| `apk_worker_sample_conversion` | `MODULE`, `TOOL`, `SCHEMA`, `Limits`, `handle_job`, `handle_job_with`, `guarded_args`, `probe_wav`, `run_job_agent`, `file_store::FileStore`, `self_test::{self_test, self_test_json}` | `SRC/src/lib.rs:45-338`, `SRC/src/file_store.rs:32`, `SRC/src/self_test.rs:182,235` |

## Audit coverage
Read in full: `README.md`, `display.json`, `Docker/Dockerfile`, `Docker/docker-compose.yml`, `SRC/Cargo.toml`, `SRC/agent.toml`, `SRC/check.sh`, `SRC/config.ini`, `SRC/conversion/Cargo.toml`, `SRC/conversion/src/lib.rs`, `SRC/conversion/src/main.rs`, `SRC/src/lib.rs`, `SRC/src/file_store.rs`, `SRC/src/self_test.rs`, `SRC/src/bin/apk-worker-sample-conversion.rs`, `SRC/src/bin/apk-plugin-health.rs`.
Not read: `SRC/Cargo.lock` (lock file), `Documentation/` other than this file. The `apk-plugin-runner` crate is outside this repo and was not read; topics it owns are stated from this repo's own comments.
