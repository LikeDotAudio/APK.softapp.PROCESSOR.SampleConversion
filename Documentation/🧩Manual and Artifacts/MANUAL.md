# Sample Conversion user manual

## Purpose
This tool converts sound files with `ffmpeg`. It changes format, channels, sample rate, bit depth and tags.
It runs as a command for a batch, or as a worker that the Scanalyzer calls.

## Before you start
- For the command, you need `ffmpeg` with the SoX resampler (`libsoxr`) on your PATH.
- For the worker, you need the workers stack and the Storage-Portal file store.

## Convert from the Scanalyzer
1. Select a sample in the Scanalyzer.
2. Select **Convert** in the footer.
3. Choose format, channels, sample rate and bit depth.
4. Start the conversion.
5. Play or download the answer.

## Convert a batch from the command line
1. Build the program: `cargo build --release -p Sample_Conversion_rs` in `SRC/`.
2. Write a job file, a JSON array.
3. Run `Sample_Conversion_rs jobs.json`.
4. Read the status lines. Each line is one JSON object.

CAUTION: The job file names the target path. The converter overwrites an existing target file.

## The screen
![Convert card in the Scanalyzer](../📸Shots/convert-card.png)

| Field | Values |
|---|---|
| Format | WAV or FLAC |
| Channels | Preserve, Mono or Stereo |
| Sample rate | Preserve or a rate in hertz |
| Bit depth | Preserve, 16, 24 or 32f |

## Troubleshooting
| Problem | Cause | Action |
|---|---|---|
| Answer says busy | Four jobs already wait | Send the job again later. |
| Answer says the audio is too large | The source is more than 32 MiB | Convert it on the command line. |
| Answer says no audio extension | The file name has an unsupported extension | Use wav, aiff, flac, mp3, ogg, m4a, caf or w64. |
| The command stops with exit code 1 | The job file is missing or wrong | Correct the JSON file. |

## Limits
- The worker takes at most 32 MiB for each job and gives `ffmpeg` 120 seconds.
- The worker has no published port.
