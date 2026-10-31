//! Sample_Conversion_rs — run a JSON list of conversion jobs through `ffmpeg`, in
//! parallel, and say how each one went as one JSON object per stdout line.
//!
//! OWNS the fan-out; the job, its ffmpeg arguments and its status line are
//! `src/lib.rs`, shared with the worker in `SRC/`.
//!
//! MUST print only valid JSON lines on stdout: they are built with serde_json,
//! never with `format!`, so a path or an ffmpeg error holding a quote or a
//! backslash cannot break a line.
use rayon::prelude::*;
use sample_conversion::{run_job, Job};
use serde_json::json;
use std::env;
use std::fs;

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
