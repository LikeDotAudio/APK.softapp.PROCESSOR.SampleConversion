//! Sample_Conversion_rs — run a JSON list of conversion jobs through `ffmpeg`, in
//! parallel, and say how each one went as one JSON object per stdout line.
//!
//! OWNS the fan-out and the reporting; DELEGATES every sample to `ffmpeg`.
//! MUST print only valid JSON lines on stdout: they are built with serde_json,
//! never with `format!`, so a path or an ffmpeg error holding a quote or a
//! backslash cannot break a line.
use rayon::prelude::*;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::process::Command;

#[derive(Deserialize, Debug)]
struct Job {
    source_path: String,
    target_path: String,
    target_format: String,
    target_channels: String,
    target_sample_rate: String,
    /// "16", "24" or "32f"; "Preserve" (or absent) keeps the default: 24-bit for
    /// PCM, the source's depth for FLAC. FLAC has no float, so "32f" means 24 there.
    #[serde(default)]
    target_bit_depth: Option<String>,
    /// Written as tags on every target; ffmpeg maps them to Vorbis comments in
    /// FLAC and to a LIST/INFO chunk in WAV.
    #[serde(default)]
    metadata: BTreeMap<String, String>,
}

/// The ffmpeg arguments for one job, after `ffmpeg`.
fn ffmpeg_args(job: &Job) -> Vec<String> {
    let mut a: Vec<String> = ["-y", "-hide_banner", "-loglevel", "error", "-i"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    a.push(job.source_path.clone());

    match job.target_channels.as_str() {
        "Mono" => a.extend(["-ac".into(), "1".into()]),
        "Stereo" => a.extend(["-ac".into(), "2".into()]),
        _ => {}
    }

    if job.target_sample_rate != "Preserve" {
        a.extend(["-ar".into(), job.target_sample_rate.clone()]);
        a.extend(["-af".into(), "aresample=resampler=soxr".into()]);
    }

    let depth = job.target_bit_depth.as_deref().unwrap_or("Preserve");
    if job.target_format == "FLAC" {
        a.extend(["-c:a".into(), "flac".into()]);
        match depth {
            "16" => a.extend(["-sample_fmt".into(), "s16".into()]),
            "24" | "32f" => a.extend([
                "-sample_fmt".into(),
                "s32".into(),
                "-bits_per_raw_sample".into(),
                "24".into(),
            ]),
            _ => {}
        }
    } else {
        let codec = match depth {
            "16" => "pcm_s16le",
            "32f" => "pcm_f32le",
            _ => "pcm_s24le",
        };
        a.extend(["-c:a".into(), codec.into()]);
    }

    for (k, v) in &job.metadata {
        a.extend(["-metadata".into(), format!("{k}={v}")]);
    }

    a.push(job.target_path.clone());
    a
}

fn status(status: &str, file: &str, error: Option<String>) -> Value {
    match error {
        Some(e) => json!({ "status": status, "file": file, "error": e }),
        None => json!({ "status": status, "file": file }),
    }
}

fn run_job(job: &Job) -> Value {
    match Command::new("ffmpeg").args(ffmpeg_args(job)).output() {
        Ok(out) if out.status.success() => status("success", &job.target_path, None),
        Ok(out) => {
            let err = String::from_utf8_lossy(&out.stderr).trim().replace('\n', " ");
            status("error", &job.target_path, Some(err))
        }
        Err(e) => status("error", &job.target_path, Some(format!("Failed to launch ffmpeg: {e}"))),
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: Sample_Conversion_rs <manifest.json>");
        std::process::exit(1);
    }

    let manifest_data = match fs::read_to_string(&args[1]) {
        Ok(data) => data,
        Err(e) => {
            eprintln!("Failed to read manifest: {e}");
            std::process::exit(1);
        }
    };

    let jobs: Vec<Job> = match serde_json::from_str(&manifest_data) {
        Ok(j) => j,
        Err(e) => {
            eprintln!("Failed to parse JSON: {e}");
            std::process::exit(1);
        }
    };

    println!("{}", json!({ "status": "start", "total": jobs.len() }));

    // One job per core; each line is printed whole, so lines never interleave.
    jobs.par_iter().for_each(|job| println!("{}", run_job(job)));

    println!("{}", json!({ "status": "complete" }));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(format: &str, depth: Option<&str>) -> Job {
        Job {
            source_path: "in.aif".into(),
            target_path: "out".into(),
            target_format: format.into(),
            target_channels: "Mono".into(),
            target_sample_rate: "48000".into(),
            target_bit_depth: depth.map(str::to_string),
            metadata: BTreeMap::from([("artist".into(), "APK".into())]),
        }
    }

    fn has(a: &[String], pair: [&str; 2]) -> bool {
        a.windows(2).any(|w| w[0] == pair[0] && w[1] == pair[1])
    }

    #[test]
    fn a_status_line_survives_quotes_and_backslashes() {
        let line = status(
            "error",
            r#"C:\out\"kick".wav"#,
            Some("Invalid data \\ found \"here\"".into()),
        )
        .to_string();
        let back: Value = serde_json::from_str(&line).expect("valid JSON");
        assert_eq!(back["file"], r#"C:\out\"kick".wav"#);
        assert_eq!(back["error"], "Invalid data \\ found \"here\"");
    }

    #[test]
    fn metadata_reaches_every_format() {
        for f in ["FLAC", "WAV"] {
            assert!(has(&ffmpeg_args(&job(f, None)), ["-metadata", "artist=APK"]), "{f}");
        }
    }

    #[test]
    fn pcm_depth_is_chosen_not_fixed() {
        assert!(has(&ffmpeg_args(&job("WAV", None)), ["-c:a", "pcm_s24le"]));
        assert!(has(&ffmpeg_args(&job("WAV", Some("16"))), ["-c:a", "pcm_s16le"]));
        assert!(has(&ffmpeg_args(&job("WAV", Some("32f"))), ["-c:a", "pcm_f32le"]));
        assert!(has(&ffmpeg_args(&job("FLAC", Some("16"))), ["-sample_fmt", "s16"]));
        assert!(!ffmpeg_args(&job("FLAC", None)).iter().any(|a| a == "-sample_fmt"));
    }

    #[test]
    fn resampling_goes_through_soxr() {
        let a = ffmpeg_args(&job("WAV", None));
        assert!(has(&a, ["-ar", "48000"]) && has(&a, ["-af", "aresample=resampler=soxr"]));
        let mut keep = job("WAV", None);
        keep.target_sample_rate = "Preserve".into();
        assert!(!ffmpeg_args(&keep).iter().any(|a| a == "-ar"));
    }
}
