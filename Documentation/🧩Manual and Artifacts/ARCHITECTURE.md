# Architecture — PROCESSOR.SampleConversion

← [Wiki home](../README.md)

## Using it

```bash
cargo build --release
<target>/release/Sample_Conversion_rs jobs.json
```

`jobs.json` is a JSON array of jobs (`source_path`, `target_path`, `target_format`,
`target_channels`, `target_sample_rate`, optional `target_bit_depth` and `metadata`); the
field-to-argument table is in the repo [README](../../README.md#the-job-manifest).

## How it works — `src/main.rs`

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

There is no library target: `display.json` (`kind: "rust"`) points at `src/main.rs`.
