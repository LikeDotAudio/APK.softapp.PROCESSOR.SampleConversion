# Principles — PROCESSOR.SampleConversion

The rules the converter keeps, each with the code that keeps it (in `src/lib.rs`, and the fan-out in `src/main.rs`). Ecosystem rules are cited, not copied: [Data handoff](../../../../../../../Documentation/%F0%9F%8F%9BPhilosophy/DATA%20HANDOFF%20PHILOSOPHY.md).

← [Wiki home](../README.md)

| Principle | Kept by | Where it breaks |
|---|---|---|
| **Delegate the codec, own the batch.** The program never touches a sample: channels, resampling, encoding and tags are all `ffmpeg` arguments. What it owns is the fan-out across every core. | `ffmpeg_args` (`src/lib.rs:34`); `jobs.par_iter()` (`src/main.rs:42`) | Needs `ffmpeg` with `libsoxr` on `PATH`; nothing checks for it before the first job. |
| **One bad file never stops the batch.** Each job reports `success` or `error` on its own line; only a broken manifest aborts the run. | `run_job` (`src/lib.rs:89`); `exit(1)` only on read/parse failure in `main` | — |
| **Machine-readable progress, always valid.** Every stdout line is a JSON object built by `serde_json`, never `format!`. | `status` (`src/lib.rs:82`); `main` (`src/main.rs:39–44`); test `a_status_line_survives_quotes_and_backslashes` | — |
| **Quality over speed when resampling.** Any rate change goes through the SoX resampler, never ffmpeg's default. | `aresample=resampler=soxr` in `ffmpeg_args`; test `resampling_goes_through_soxr` | — |
| **Ask, don't assume.** Bit depth and tags apply to every format; the defaults are stated (24-bit PCM, source depth for FLAC). | `target_bit_depth` and `metadata` in `Job` (`src/lib.rs:17–31`); tests `pcm_depth_is_chosen_not_fixed`, `metadata_reaches_every_format` | — |
| **Exist for a caller.** | `SRC/` + Scanalyzer `Web_Front/src/components/ConvertMenu.tsx` | The worker (`SRC/`) is the converter's caller-facing door: Scanalyzer's footer ⚙ Convert posts the selected sample to `sample_conversion` and plays/downloads the answer (owner's choice 2026-10-30: wire a UI, not retire). Nothing writes a job manifest for the CLI binary itself. |
