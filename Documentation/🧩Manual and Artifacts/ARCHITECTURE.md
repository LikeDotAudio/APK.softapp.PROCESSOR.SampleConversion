# Architecture — PROCESSOR.SampleConversion

← [Wiki home](../README.md)

## Using it

```bash
cd SRC && cargo build --release -p Sample_Conversion_rs
<target>/release/Sample_Conversion_rs jobs.json
```

`jobs.json` is a JSON array of jobs (`source_path`, `target_path`, `target_format`,
`target_channels`, `target_sample_rate`, optional `target_bit_depth` and `metadata`); the
field-to-argument table is in the repo [README](../../README.md#the-job-manifest).

## How it works — `SRC/conversion/src/main.rs` over `SRC/conversion/src/lib.rs`

1. **`main`** reads the one argument, parses it into `Vec<Job>` (`serde`), and exits 1 with a
   message on stderr if either step fails. It prints `{"status":"start","total":n}`.
2. **`jobs.par_iter()`** (Rayon, one thread per core) calls **`run_job`** for each job.
3. **`ffmpeg_args`** turns a `Job` into arguments: `-ac 1|2` for `Mono`/`Stereo`;
   `-ar <rate> -af aresample=resampler=soxr` unless `Preserve`; `-c:a flac` (with
   `-sample_fmt` for a requested depth) or `pcm_s16le`/`pcm_s24le`/`pcm_f32le`; one
   `-metadata k=v` per tag; then the target path. The container comes from the target
   extension.
4. **`run_job`** runs `ffmpeg` and turns the result into a `status` value: success, ffmpeg's
   stderr flattened to one line, or the launch error. `main` prints it whole, so lines from
   parallel jobs never interleave.
5. `{"status":"complete"}` closes the stream.

`ffmpeg_args`, `run_job` and `status` are the library `sample_conversion` (`SRC/conversion/src/lib.rs`);
`main` is the CLI over it, and `display.json` (`kind: "rust"`) points at `SRC/Cargo.toml`, the workspace of both.

## As a worker — `SRC/`

`SRC/src/lib.rs` `handle_job` takes one job from `APK.audio/System/Protocols/sample_conversion/outgoing/job`:
it checks the target fields against the values the CLI knows, GETs `source_url` from the
Storage-Portal file store (`file_store::FileStore`: only `file_store_origins` + `file_store_path`,
a bare path resolved in-network; 32 MiB at most) — or, deprecated for one release, decodes
`content_b64` — stages it as `in.<ext>` in a directory of the job's own in the temp dir, builds the CLI's
`ffmpeg_args` with `-protocol_whitelist file -f <demuxer>` in front of `-i` (the demuxer forced by
extension, so no playlist or concat demuxer is reachable), runs ffmpeg with a 120 s deadline,
PUTs the result to `result_url` and answers on `…/incoming/result` with `{filename, format, bytes,
url}` (`schema: 2`; the deprecated inline job gets `{…, content_b64, deprecated}`). The directory
is removed before the answer. The job runs on the runner's job lane (`apk_plugin_runner::jobs::JobWorker`), so the MQTT event loop keeps
pinging through a long job and the broker never drops the session mid-job; up to `JOB_QUEUE` (4)
jobs wait behind the running one, and a job past that is answered at once with `ok: false`
(busy) under its own `job_id`. `apk-plugin-runner` adds the retained `incoming/api` description,
the config, the will and the self test (`SRC/src/self_test.rs`: an in-memory WAV must come back
as a FLAC stream). The pod is `PODS/POD.workers`.
