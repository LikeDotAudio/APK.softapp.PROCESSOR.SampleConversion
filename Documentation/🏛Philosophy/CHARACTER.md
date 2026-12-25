# Character: PROCESSOR.SampleConversion

A converter that trusts nothing it is handed.

## What it cares about
- **The job never names a path.** `SRC/src/lib.rs`: "THE JOB NEVER NAMES A PATH".
- **The audio travels by URL, not over the bus** (owner's decision of 2026-10-30, `SRC/src/lib.rs`).
- **A hostile playlist gets nowhere.** A demuxer is forced and only the `file` protocol is allowed, "so a posted playlist or concat script cannot make ffmpeg open a URL or another file".
- **Delegate the codec.** It never touches a sample itself.

## Its voice
Comments explain reasons in capitals first, then in detail. Deprecation answers name the change:
"content_b64 in a job is deprecated and goes in the next release".

## Odd choices
The worker answers with a self test: an in-memory WAV must come back as a FLAC stream.

## Scar
Earlier audio crossed the bus as base64. The broker is not a file transfer.
