// Part of the APK.audio project — http://APK.audio — made by Anthony Kuzub
// MIT Licence. Free, for everyone, for ever. Full text in LICENSE at the root.
//! The sample converter as a worker (LOOSE-workers-convert-rest).
//!
//! ```text
//!   client ── APK.audio/System/Protocols/sample_conversion/outgoing/job ──▶ worker
//!   worker ── APK.audio/System/Protocols/sample_conversion/incoming/result ─▶ client
//! ```
//!
//! ONE JOB IN, ONE RESULT OUT, MATCHED BY `job_id`. Neither leaf retains (see
//! `contracts/rust/src/baremetal_io.rs`). The job names one audio file and
//! the CLI's target fields; the result names the converted file.
//!
//! THE AUDIO TRAVELS BY URL, NOT OVER THE BUS (owner's decision 2026-10-30):
//! the job gives `source_url` and `result_url` on the Storage-Portal file
//! store; the worker GETs the one, converts, PUTs the other and answers with
//! `result.url` ([`file_store`]). The inline `content_b64` in and out is kept
//! for ONE RELEASE as a deprecated fallback: it still works, and its answer
//! says `result.deprecated`.
//!
//! THE JOB NEVER NAMES A PATH. The CLI's manifest names `source_path` and
//! `target_path` on the operator's own disk; here both are made up inside a
//! directory of the job's own in the container's tmpfs, and the directory is
//! removed before the answer goes out. The arguments come from the same
//! `sample_conversion::ffmpeg_args` the CLI runs, with two things in front of
//! `-i`: the demuxer, forced by the file's extension, and a file-only protocol
//! list — so a posted playlist or concat script cannot make ffmpeg open a URL
//! or another file.

pub mod file_store;
pub mod self_test;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use base64::Engine as _;
use file_store::FileStore;
use sample_conversion::{Job, ffmpeg_args};
use serde_json::{Value, json};

/// The token the bus knows this worker by. The same word as `[sample_conversion]`.
pub const MODULE: &str = "sample_conversion";

/// The tool the result came from, for a reader that listens to several.
pub const TOOL: &str = "PROCESSOR.SampleConversion";

/// The version of the job/result documents: `{schema, job_id, tool, ok,
/// result: {filename, format, bytes, url}, error, elapsed_ms}` — or, for the
/// deprecated inline job, `result: {filename, format, bytes, content_b64,
/// deprecated}`. 2 since the file store (1 had only the inline form). It rises
/// with any key a caller relies on; `the_answer_shape_is_pinned` holds it.
/// (The runner's `busy` answer, sent when four jobs already wait, is the
/// shared shape without `schema`.)
pub const SCHEMA: u64 = 2;

/// What a deprecated inline answer says, so a caller's log names the change.
pub const INLINE_DEPRECATED: &str = "content_b64 in a job is deprecated and goes in the next release: post source_url + result_url on the Storage-Portal file store";

/// The compiled-in config, the same text the runner publishes at `/config`.
pub const CONFIG_INI: &str = include_str!("../config.ini");

const DEFAULT_MAX_JOB_BYTES: usize = 32 * 1024 * 1024;
const DEFAULT_TIMEOUT_S: u64 = 120;

/// The limits a job runs under, read from `config.ini`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Limits {
    pub max_job_bytes: usize,
    pub timeout: Duration,
}

impl Limits {
    pub fn from_ini(config_ini: &str) -> Self {
        let ini = apk_plugin_runner::ini_to_json(config_ini);
        let key = |k: &str| ini.get(MODULE).and_then(|s| s.get(k)).and_then(Value::as_str).map(|v| v.trim().to_string());
        Limits {
            max_job_bytes: key("max_job_bytes").and_then(|v| v.parse().ok()).unwrap_or(DEFAULT_MAX_JOB_BYTES),
            timeout: Duration::from_secs(key("timeout_s").and_then(|v| v.parse().ok()).unwrap_or(DEFAULT_TIMEOUT_S)),
        }
    }
}

/// The ffmpeg demuxer for an input extension. Only plain audio containers: no
/// playlist, concat or image demuxer is reachable from a job.
fn demuxer_for(ext: &str) -> Option<&'static str> {
    Some(match ext {
        "wav" | "wave" => "wav",
        "w64" => "w64",
        "aif" | "aiff" | "aifc" => "aiff",
        "flac" => "flac",
        "mp3" => "mp3",
        "ogg" | "oga" | "opus" => "ogg",
        "m4a" | "mp4" | "mov" | "alac" => "mov",
        "caf" => "caf",
        _ => return None,
    })
}

/// A field the CLI would pass to ffmpeg, checked against the values the CLI
/// knows, so a job cannot smuggle an option in through it.
fn field<'a>(job: &'a Value, key: &str, default: &'a str, allowed: impl Fn(&str) -> bool) -> Result<String, String> {
    let v = job.get(key).and_then(Value::as_str).unwrap_or(default);
    if allowed(v) { Ok(v.to_string()) } else { Err(format!("{key} {v:?} is not one this worker takes")) }
}

/// A directory of this job's own, removed when dropped.
struct JobDir(PathBuf);

impl JobDir {
    fn new() -> std::io::Result<Self> {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "apk-{MODULE}-{}-{}",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir)?;
        Ok(JobDir(dir))
    }
}

impl Drop for JobDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Answer one job. Always returns a result document, never panics on input:
/// a malformed job gets `ok: false` and an `error`, with its `job_id` when it
/// had one, so the caller waiting on that id is not left waiting forever.
pub fn handle_job(payload: &[u8], limits: Limits) -> Value {
    handle_job_with(payload, limits, &FileStore::from_ini(CONFIG_INI, MODULE, limits.timeout))
}

/// [`handle_job`] against a given file store (the tests point it at a local server).
pub fn handle_job_with(payload: &[u8], limits: Limits, store: &FileStore) -> Value {
    let started = Instant::now();
    let job: Value = match serde_json::from_slice(payload) {
        Ok(v @ Value::Object(_)) => v,
        Ok(_) => return failure(Value::Null, "a job is a JSON object", started),
        Err(e) => return failure(Value::Null, &format!("the job is not JSON: {e}"), started),
    };
    let job_id = match job.get("job_id") {
        Some(Value::String(s)) if !s.is_empty() => Value::String(s.clone()),
        _ => return failure(Value::Null, "the job has no job_id", started),
    };
    match convert(&job, limits, store) {
        Ok(result) => json!({
            "schema": SCHEMA,
            "job_id": job_id,
            "tool": TOOL,
            "ok": true,
            "result": result,
            "error": null,
            "elapsed_ms": started.elapsed().as_millis() as u64,
        }),
        Err(e) => failure(job_id, &e, started),
    }
}

fn convert(job: &Value, limits: Limits, store: &FileStore) -> Result<Value, String> {
    let source_url = job.get("source_url").and_then(Value::as_str);
    let result_url = job.get("result_url").and_then(Value::as_str);
    // The filename (it picks the demuxer) is the job's, or the source URL's last segment.
    let filename = job
        .get("filename")
        .and_then(Value::as_str)
        .or_else(|| source_url.and_then(|u| u.rsplit('/').next()))
        .unwrap_or("");
    let ext = filename.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    let demuxer = demuxer_for(&ext)
        .ok_or_else(|| format!("filename {filename:?} has no audio extension this worker reads (wav, aiff, flac, mp3, ogg, m4a, caf, w64)"))?;

    let target_format = field(job, "target_format", "WAV", |v| v == "WAV" || v == "FLAC")?;
    let target_channels = field(job, "target_channels", "Preserve", |v| ["Mono", "Stereo", "Preserve"].contains(&v))?;
    let target_sample_rate = field(job, "target_sample_rate", "Preserve", |v| {
        v == "Preserve" || v.parse::<u32>().is_ok_and(|hz| (8_000..=384_000).contains(&hz))
    })?;
    let target_bit_depth = field(job, "target_bit_depth", "Preserve", |v| ["16", "24", "32f", "Preserve"].contains(&v))?;
    let mut metadata = BTreeMap::new();
    if let Some(map) = job.get("metadata").and_then(Value::as_object) {
        for (k, v) in map {
            if k.is_empty() || !k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                return Err(format!("metadata key {k:?} is not a plain tag name"));
            }
            let v = v.as_str().ok_or_else(|| format!("metadata {k} is not a string"))?;
            metadata.insert(k.clone(), v.to_string());
        }
    }

    let bytes = match (source_url, job.get("content_b64")) {
        (Some(src), _) => {
            let dst = result_url.ok_or("a job with source_url names result_url too (where the converted file goes)")?;
            // Both checked before anything is fetched: a job that could not be answered is not started.
            store.check(src)?;
            store.check(dst)?;
            store.fetch(src, limits.max_job_bytes)?
        }
        (None, Some(Value::String(b))) => {
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(b.trim())
                .map_err(|e| format!("content_b64 does not decode: {e}"))?;
            if bytes.len() > limits.max_job_bytes {
                return Err(format!("the audio is {} bytes; this worker takes at most {}", bytes.len(), limits.max_job_bytes));
            }
            bytes
        }
        _ => return Err("the job names no source_url (with result_url) — nor the deprecated content_b64".into()),
    };

    let dir = JobDir::new().map_err(|e| format!("no scratch directory for the job: {e}"))?;
    let source = dir.0.join(format!("in.{ext}"));
    let out_ext = if target_format == "FLAC" { "flac" } else { "wav" };
    let target = dir.0.join(format!("out.{out_ext}"));
    std::fs::write(&source, &bytes).map_err(|e| format!("could not stage the audio: {e}"))?;

    let spec = Job {
        source_path: source.to_string_lossy().into_owned(),
        target_path: target.to_string_lossy().into_owned(),
        target_format: target_format.clone(),
        target_channels,
        target_sample_rate,
        target_bit_depth: Some(target_bit_depth),
        metadata,
    };
    let args = guarded_args(&spec, demuxer);
    run_ffmpeg(&args, limits.timeout)?;

    let out = std::fs::read(&target).map_err(|e| format!("ffmpeg wrote no output: {e}"))?;
    let stem = filename.rsplit(['/', '\\']).next().unwrap_or("").rsplit_once('.').map_or("converted", |(s, _)| s);
    let name = format!("{stem}.{out_ext}");
    if let (Some(_), Some(dst)) = (source_url, result_url) {
        let mime = if out_ext == "flac" { "audio/flac" } else { "audio/wav" };
        store.put(dst, &out, mime)?;
        return Ok(json!({"filename": name, "format": target_format, "bytes": out.len(), "url": dst}));
    }
    Ok(json!({
        "filename": name,
        "format": target_format,
        "bytes": out.len(),
        "content_b64": base64::engine::general_purpose::STANDARD.encode(&out),
        "deprecated": INLINE_DEPRECATED,
    }))
}

/// The CLI's argument list with the input pinned: `-protocol_whitelist file`
/// and `-f <demuxer>` go in front of `-i`.
pub fn guarded_args(spec: &Job, demuxer: &str) -> Vec<String> {
    let mut args = ffmpeg_args(spec);
    let at = args.iter().position(|a| a == "-i").unwrap_or(0);
    for (i, a) in ["-protocol_whitelist", "file", "-f", demuxer].iter().enumerate() {
        args.insert(at + i, a.to_string());
    }
    args
}

/// ffmpeg with a deadline: polled, and killed when it runs past `timeout`.
fn run_ffmpeg(args: &[String], timeout: Duration) -> Result<(), String> {
    let mut child = Command::new("ffmpeg")
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to launch ffmpeg: {e}"))?;
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < deadline => {
                apk_plugin_runner::tick();
                std::thread::sleep(Duration::from_millis(50));
            }
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("ffmpeg ran past {} s and was stopped", timeout.as_secs()));
            }
            Err(e) => return Err(format!("ffmpeg could not be waited on: {e}")),
        }
    }
    let out = child.wait_with_output().map_err(|e| format!("ffmpeg could not be read: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().replace('\n', " "))
    }
}

fn failure(job_id: Value, error: &str, started: Instant) -> Value {
    json!({
        "schema": SCHEMA,
        "job_id": job_id,
        "tool": TOOL,
        "ok": false,
        "result": null,
        "error": error,
        "elapsed_ms": started.elapsed().as_millis() as u64,
    })
}

/// A quarter second of a 440 Hz sine as a 16-bit stereo 44.1 kHz WAV, built
/// by hand so the self test needs no file.
pub fn probe_wav() -> Vec<u8> {
    let sr: u32 = 44_100;
    let frames = sr / 4;
    let data_len = frames * 4;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&sr.to_le_bytes());
    out.extend_from_slice(&(sr * 4).to_le_bytes());
    out.extend_from_slice(&4u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for n in 0..frames {
        let s = ((2.0 * std::f64::consts::PI * 440.0 * n as f64 / sr as f64).sin() * 12_000.0) as i16;
        out.extend_from_slice(&s.to_le_bytes());
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

/// The job loop: the runner's (`apk_plugin_runner::jobs::JobWorker`) — its
/// own session, subscribed on every ConnAck, the job on a lane thread off the
/// session thread so pings keep coming however long ffmpeg runs
/// (LOOSE-worker-keepalive-long-job), `busy` past four waiting jobs. Blocking;
/// returns only when the job thread dies, and the runner then exits so Docker
/// restarts the container.
pub fn run_job_agent(host: &str, port: u16) {
    let limits = Limits::from_ini(CONFIG_INI);
    let store = FileStore::from_ini(CONFIG_INI, MODULE, limits.timeout);
    // In: base64 audio, a third larger than the file. Out: the converted file,
    // which 32-bit float can make twice the input — so the ceiling is sized for that.
    let ceiling = limits.max_job_bytes * 2 / 3 * 4 + 64 * 1024;
    apk_plugin_runner::jobs::JobWorker::new(MODULE, TOOL, move |payload: &[u8]| {
        // One job taken off outgoing/job and run: this worker's packet (ROAD-3472).
        apk_plugin_runner::loopback::packet_received();
        handle_job_with(payload, limits, &store)
    })
        .max_packet(ceiling)
        .describe(|a| format!("ok={} {} bytes ({} ms) {}", a["ok"], a["result"]["bytes"], a["elapsed_ms"], a["error"]))
        .run(host, port);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The manifest the binary compiles in parses, declares the loopback port
    /// and lists every key of config.ini's [sample_conversion] that code reads (ROAD-3472).
    #[test]
    fn the_compiled_in_manifest_parses_and_reads_every_config_key() {
        let manifest = apkaudio_contracts::embedded_manifest!().expect("agent.toml parses");
        assert_eq!(manifest.name, MODULE);
        assert_eq!(manifest.kind, "worker");
        assert_eq!(manifest.telemetry_port, 8230);
        let config = apk_plugin_runner::ini_to_json(CONFIG_INI);
        let keys: Vec<&str> = config[MODULE].as_object().unwrap().keys().map(String::as_str).collect();
        assert_eq!(manifest.unread_config_keys(keys), Some(0), "a [sample_conversion] key nothing reads");
    }
    use apkaudio_contracts::baremetal_io;

    const LIMITS: Limits = Limits { max_job_bytes: 1 << 22, timeout: Duration::from_secs(60) };

    fn job(body: Value) -> Vec<u8> {
        body.to_string().into_bytes()
    }

    fn b64(bytes: &[u8]) -> String {
        base64::engine::general_purpose::STANDARD.encode(bytes)
    }

    fn has(a: &[String], pair: [&str; 2]) -> bool {
        a.windows(2).any(|w| w[0] == pair[0] && w[1] == pair[1])
    }

    fn ffmpeg_present() -> bool {
        Command::new("ffmpeg").arg("-version").stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok()
    }

    #[test]
    fn the_input_is_pinned_in_front_of_dash_i() {
        let spec = Job {
            source_path: "in.wav".into(),
            target_path: "out.flac".into(),
            target_format: "FLAC".into(),
            target_channels: "Mono".into(),
            target_sample_rate: "48000".into(),
            target_bit_depth: Some("16".into()),
            metadata: BTreeMap::new(),
        };
        let a = guarded_args(&spec, "wav");
        let i = a.iter().position(|x| x == "-i").unwrap();
        assert_eq!(&a[i - 4..=i + 1], ["-protocol_whitelist", "file", "-f", "wav", "-i", "in.wav"]);
        assert!(has(&a, ["-c:a", "flac"]) && has(&a, ["-ar", "48000"]), "the CLI's own arguments follow");
    }

    #[test]
    fn a_wav_job_comes_back_converted_under_its_id() {
        if !ffmpeg_present() {
            eprintln!("ffmpeg not installed here; the image carries it");
            return;
        }
        let out = handle_job(
            &job(json!({"job_id": "c1", "filename": "dir/tone.wav", "content_b64": b64(&probe_wav()),
                        "target_format": "FLAC", "target_channels": "Mono", "target_sample_rate": "48000",
                        "target_bit_depth": "16", "metadata": {"artist": "APK"}})),
            LIMITS,
        );
        assert_eq!(out["job_id"], "c1");
        assert_eq!(out["ok"], true, "{}", out["error"]);
        assert_eq!(out["result"]["filename"], "tone.flac");
        let flac = base64::engine::general_purpose::STANDARD.decode(out["result"]["content_b64"].as_str().unwrap()).unwrap();
        assert!(flac.starts_with(b"fLaC"), "a FLAC stream comes back");
        assert_eq!(out["result"]["bytes"], flac.len());
    }

    #[test]
    fn a_job_cannot_reach_ffmpeg_options_through_its_fields() {
        let base = json!({"job_id": "x", "filename": "a.wav", "content_b64": b64(&probe_wav())});
        for (k, v) in [
            ("target_format", json!("MP3")),
            ("target_channels", json!("-filter_complex")),
            ("target_sample_rate", json!("48000 -f null")),
            ("target_sample_rate", json!("1")),
            ("target_bit_depth", json!("8")),
            ("metadata", json!({"a=b -y": "c"})),
        ] {
            let mut j = base.clone();
            j[k] = v.clone();
            let out = handle_job(&job(j), LIMITS);
            assert_eq!(out["ok"], false, "{k}={v} was accepted");
        }
    }

    #[test]
    fn only_plain_audio_containers_are_read() {
        for name in ["list.m3u8", "x.concat", "a.txt", "noext", "img.png"] {
            let out = handle_job(&job(json!({"job_id": "e", "filename": name, "content_b64": b64(b"#EXTM3U")})), LIMITS);
            assert_eq!(out["ok"], false, "{name}");
            assert!(out["error"].as_str().unwrap().contains("no audio extension"), "{name}: {}", out["error"]);
        }
    }

    #[test]
    fn a_bad_job_is_answered_not_dropped() {
        let out = handle_job(b"not json", LIMITS);
        assert_eq!(out["ok"], false);
        assert!(out["job_id"].is_null());
        let out = handle_job(&job(json!({"filename": "a.wav", "content_b64": b64(&probe_wav())})), LIMITS);
        assert_eq!(out["ok"], false, "no job_id");
        let out = handle_job(&job(json!({"job_id": "b1", "filename": "a.wav"})), LIMITS);
        assert_eq!((out["job_id"].as_str(), out["ok"].as_bool()), (Some("b1"), Some(false)), "no content");
        let out = handle_job(&job(json!({"job_id": "b2", "filename": "a.wav", "content_b64": "%%%"})), LIMITS);
        assert_eq!(out["ok"], false, "bad base64");
    }

    #[test]
    fn an_oversized_job_is_refused_by_size() {
        let small = Limits { max_job_bytes: 100, timeout: Duration::from_secs(5) };
        let out = handle_job(&job(json!({"job_id": "s", "filename": "a.wav", "content_b64": b64(&probe_wav())})), small);
        assert_eq!(out["ok"], false);
        assert!(out["error"].as_str().unwrap().contains("at most 100"));
    }

    #[test]
    fn the_limits_come_from_config_ini() {
        assert_eq!(Limits::from_ini(CONFIG_INI), Limits { max_job_bytes: 33_554_432, timeout: Duration::from_secs(120) });
        assert_eq!(
            Limits::from_ini("[sample_conversion]\n"),
            Limits { max_job_bytes: DEFAULT_MAX_JOB_BYTES, timeout: Duration::from_secs(DEFAULT_TIMEOUT_S) }
        );
    }

    #[test]
    fn job_and_result_topics_are_this_modules() {
        let (job, retain) = baremetal_io::module_job(MODULE).unwrap();
        assert_eq!(job, "APK.audio/System/Protocols/sample_conversion/outgoing/job");
        assert!(!retain);
        let (result, retain) = baremetal_io::module_result(MODULE).unwrap();
        assert_eq!(result, "APK.audio/System/Protocols/sample_conversion/incoming/result");
        assert!(!retain);
    }

    /// The answer's shape, for callers (Scanalyzer's ⚙ Convert). Change it on
    /// purpose, together with [`SCHEMA`].
    #[test]
    fn the_answer_shape_is_pinned() {
        let keys = |v: &Value| {
            let mut k: Vec<String> = v.as_object().unwrap().keys().cloned().collect();
            k.sort();
            k
        };
        let bad = handle_job(b"{}", LIMITS);
        assert_eq!(keys(&bad), ["elapsed_ms", "error", "job_id", "ok", "result", "schema", "tool"]);
        assert_eq!(bad["schema"], SCHEMA);
        assert_eq!(SCHEMA, 2);
        if !ffmpeg_present() {
            return;
        }
        // The deprecated inline form: still answered, and it says so.
        let out = handle_job(&job(json!({"job_id": "s", "filename": "t.wav", "content_b64": b64(&probe_wav())})), LIMITS);
        assert_eq!(out["ok"], true, "{out}");
        assert_eq!(keys(&out), ["elapsed_ms", "error", "job_id", "ok", "result", "schema", "tool"]);
        assert_eq!(keys(&out["result"]), ["bytes", "content_b64", "deprecated", "filename", "format"]);
        assert_eq!(out["result"]["deprecated"], INLINE_DEPRECATED);
        // The file-store form.
        let srv = Store::start(vec![("/api/files/sc/in.wav".into(), probe_wav())]);
        let out = handle_job_with(&job(json!({"job_id": "u", "source_url": srv.url("/api/files/sc/in.wav"),
            "result_url": srv.url("/api/files/sc/out.wav")})), LIMITS, &srv.store());
        assert_eq!(out["ok"], true, "{out}");
        assert_eq!(keys(&out["result"]), ["bytes", "filename", "format", "url"]);
        // Paths, the preferred form: resolved against the store's origin, echoed as given.
        let out = handle_job_with(&job(json!({"job_id": "p", "source_url": "/api/files/sc/in.wav",
            "result_url": "/api/files/sc/p.flac", "target_format": "FLAC"})), LIMITS, &srv.store());
        assert_eq!(out["ok"], true, "{out}");
        assert_eq!(out["result"]["url"], "/api/files/sc/p.flac");
        assert!(srv.put.lock().unwrap().iter().any(|(p, b)| p == "/api/files/sc/p.flac" && b.starts_with(b"fLaC")));
    }

    /// A one-thread HTTP/1.1 file store: GET serves `files`, PUT records into
    /// `put`. Enough of Storage-Portal's file routes for the worker's side.
    struct Store {
        base: String,
        put: std::sync::Arc<std::sync::Mutex<Vec<(String, Vec<u8>)>>>,
    }

    impl Store {
        fn start(files: Vec<(String, Vec<u8>)>) -> Self {
            use std::io::{BufRead, BufReader, Read, Write};
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let base = format!("http://{}", listener.local_addr().unwrap());
            let put = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
            let sink = put.clone();
            std::thread::spawn(move || {
                for conn in listener.incoming().flatten() {
                    let mut reader = BufReader::new(conn.try_clone().unwrap());
                    let mut line = String::new();
                    if reader.read_line(&mut line).is_err() {
                        continue;
                    }
                    let mut parts = line.split_whitespace();
                    let (method, path) = (parts.next().unwrap_or("").to_string(), parts.next().unwrap_or("").to_string());
                    let mut length = 0usize;
                    loop {
                        let mut h = String::new();
                        if reader.read_line(&mut h).unwrap_or(0) == 0 || h == "\r\n" {
                            break;
                        }
                        if let Some(v) = h.to_ascii_lowercase().strip_prefix("content-length:") {
                            length = v.trim().parse().unwrap_or(0);
                        }
                    }
                    let mut conn = conn;
                    let reply = |conn: &mut std::net::TcpStream, code: &str, body: &[u8]| {
                        let _ = write!(conn, "HTTP/1.1 {code}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                        let _ = conn.write_all(body);
                    };
                    match method.as_str() {
                        "GET" => match files.iter().find(|(p, _)| *p == path) {
                            Some((_, body)) => reply(&mut conn, "200 OK", body),
                            None => reply(&mut conn, "404 Not Found", b""),
                        },
                        "PUT" => {
                            let mut body = vec![0; length];
                            let _ = reader.read_exact(&mut body);
                            sink.lock().unwrap().push((path, body));
                            reply(&mut conn, "201 Created", b"");
                        }
                        _ => reply(&mut conn, "405 Method Not Allowed", b""),
                    }
                }
            });
            Store { base, put }
        }
        fn url(&self, path: &str) -> String {
            format!("{}{path}", self.base)
        }
        fn store(&self) -> file_store::FileStore {
            file_store::FileStore { origins: vec![self.base.clone()], path: "/api/files/".into(), timeout: Duration::from_secs(10) }
        }
    }

    #[test]
    fn a_url_job_fetches_converts_and_puts_the_result() {
        if !ffmpeg_present() {
            return;
        }
        let srv = Store::start(vec![("/api/files/sc/j1/tone.wav".into(), probe_wav())]);
        let out = handle_job_with(
            &job(json!({"job_id": "j1", "source_url": srv.url("/api/files/sc/j1/tone.wav"),
                "result_url": srv.url("/api/files/sc/j1/tone.flac"), "target_format": "FLAC"})),
            LIMITS,
            &srv.store(),
        );
        assert_eq!(out["ok"], true, "{out}");
        assert_eq!(out["result"]["url"], srv.url("/api/files/sc/j1/tone.flac"));
        assert_eq!(out["result"]["filename"], "tone.flac");
        assert!(out["result"].get("content_b64").is_none(), "no audio on the bus");
        let put = srv.put.lock().unwrap();
        assert_eq!(put.len(), 1);
        assert_eq!(put[0].0, "/api/files/sc/j1/tone.flac");
        assert!(put[0].1.starts_with(b"fLaC"));
        assert_eq!(out["result"]["bytes"].as_u64(), Some(put[0].1.len() as u64));
    }

    #[test]
    fn a_url_off_the_store_is_refused_before_any_fetch() {
        let srv = Store::start(vec![("/api/files/a.wav".into(), probe_wav())]);
        for (src, dst) in [
            ("http://evil.example/api/files/a.wav".to_string(), srv.url("/api/files/b.wav")),
            (srv.url("/api/files/a.wav"), "http://evil.example/api/files/b.wav".to_string()),
            (srv.url("/api/db/query"), srv.url("/api/files/b.wav")),
            (srv.url("/api/files/../db/x.wav"), srv.url("/api/files/b.wav")),
        ] {
            let out = handle_job_with(&job(json!({"job_id": "r", "source_url": src, "result_url": dst})), LIMITS, &srv.store());
            assert_eq!(out["ok"], false, "{out}");
        }
        assert!(srv.put.lock().unwrap().is_empty());
        let out = handle_job_with(&job(json!({"job_id": "r", "source_url": srv.url("/api/files/a.wav")})), LIMITS, &srv.store());
        assert_eq!(out["ok"], false, "no result_url");
        assert!(out["error"].as_str().unwrap().contains("result_url"));
    }

    #[test]
    fn a_missing_or_oversized_source_is_an_error_answer() {
        let srv = Store::start(vec![("/api/files/big.wav".into(), vec![0u8; 4096])]);
        let small = Limits { max_job_bytes: 1024, timeout: Duration::from_secs(10) };
        let out = handle_job_with(&job(json!({"job_id": "m", "source_url": srv.url("/api/files/none.wav"),
            "result_url": srv.url("/api/files/o.wav")})), small, &srv.store());
        assert_eq!(out["ok"], false);
        assert!(out["error"].as_str().unwrap().contains("404"), "{out}");
        let out = handle_job_with(&job(json!({"job_id": "b", "source_url": srv.url("/api/files/big.wav"),
            "result_url": srv.url("/api/files/o.wav")})), small, &srv.store());
        assert_eq!(out["ok"], false);
        assert!(out["error"].as_str().unwrap().contains("at most 1024"), "{out}");
    }
}
