// Part of the APK.audio project — http://APK.audio — made by Anthony Kuzub
// MIT Licence. Free, for everyone, for ever. Full text in LICENSE at the root.
//! Audio by URL: the file store on Storage-Portal (owner's decision 2026-10-30).
//!
//! ```text
//!   job     {"job_id", "source_url": "<store>/api/files/<…>/kick.aif",
//!            "result_url": "<store>/api/files/<…>/kick.flac", <target fields>}
//!   worker  GET source_url  →  ffmpeg  →  PUT result_url
//!   result  {"filename", "format", "bytes", "url": result_url}
//! ```
//!
//! The bus carries the job and the answer only — never the audio. A 32 MiB
//! file used to cross the broker twice as ~43 MiB of base64.
//!
//! A PATH IS ENOUGH, AND PREFERRED: `"source_url": "/api/files/…"` is resolved
//! against the first configured origin (in-network Storage-Portal), so a
//! browser can name the file it uploaded through its own origin (the gateway,
//! :8080) and the worker reaches the same file in-network. The answer's `url`
//! is the job's `result_url` as given.
//!
//! WHICH URLS: only those under an origin and path prefix this worker's
//! `config.ini` names (`file_store_origins`, `file_store_path`). A job cannot
//! make the worker fetch from, or write to, anywhere else — no other host, no
//! `..`, no query string. Origins are configuration, not code (the house rule:
//! tunables in config.ini).

use std::io::Read;
use std::time::Duration;

/// Where the worker may read and write, from `config.ini`.
#[derive(Debug, Clone, PartialEq)]
pub struct FileStore {
    /// e.g. `http://Storage-Portal` (in-network, port 80) or `http://127.0.0.1:8080`.
    pub origins: Vec<String>,
    /// The path every URL must start with, e.g. `/api/files/`.
    pub path: String,
    pub timeout: Duration,
}

pub const DEFAULT_ORIGINS: &str = "http://Storage-Portal";
pub const DEFAULT_PATH: &str = "/api/files/";

impl FileStore {
    pub fn from_ini(config_ini: &str, module: &str, timeout: Duration) -> Self {
        let ini = apk_plugin_runner::ini_to_json(config_ini);
        let key = |k: &str| {
            ini.get(module).and_then(|s| s.get(k)).and_then(serde_json::Value::as_str).map(|v| v.trim().to_string())
        };
        let origins = key("file_store_origins").unwrap_or_else(|| DEFAULT_ORIGINS.into());
        FileStore {
            origins: origins
                .split(',')
                .map(|o| o.trim().trim_end_matches('/').to_string())
                .filter(|o| !o.is_empty())
                .collect(),
            path: key("file_store_path").unwrap_or_else(|| DEFAULT_PATH.into()),
            timeout,
        }
    }

    /// A bare path (`/api/files/…`) against the first origin; a full URL as is.
    pub fn resolve(&self, url: &str) -> String {
        match (url.starts_with('/'), self.origins.first()) {
            (true, Some(origin)) => format!("{origin}{url}"),
            _ => url.to_string(),
        }
    }

    /// `Ok(())` when `url` is inside the store; the refusal says why otherwise.
    pub fn check(&self, url: &str) -> Result<(), String> {
        let url = &self.resolve(url);
        let origin = self
            .origins
            .iter()
            .find(|o| url.len() > o.len() && url.starts_with(o.as_str()) && url[o.len()..].starts_with('/'))
            .ok_or_else(|| format!("{url:?} is not on the file store ({})", self.origins.join(", ")))?;
        let path = &url[origin.len()..];
        if !path.starts_with(&self.path) {
            return Err(format!("{url:?} is not under the file store path {}", self.path));
        }
        if path.contains("..") || path.contains('?') || path.contains('#') || path.contains('\\') {
            return Err(format!("{url:?}: no '..', query, fragment or backslash in a file-store path"));
        }
        Ok(())
    }

    fn agent(&self) -> ureq::Agent {
        ureq::AgentBuilder::new().timeout(self.timeout).redirects(0).build()
    }

    /// GET the file, refusing one over `max_bytes`.
    pub fn fetch(&self, url: &str, max_bytes: usize) -> Result<Vec<u8>, String> {
        self.check(url)?;
        let url = &self.resolve(url);
        let response = self.agent().get(url).call().map_err(|e| format!("GET {url}: {e}"))?;
        let mut bytes = Vec::new();
        response
            .into_reader()
            .take(max_bytes as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| format!("GET {url}: {e}"))?;
        if bytes.len() > max_bytes {
            return Err(format!("{url} is over {max_bytes} bytes; this worker takes at most {max_bytes}"));
        }
        Ok(bytes)
    }

    /// PUT the converted file.
    pub fn put(&self, url: &str, bytes: &[u8], content_type: &str) -> Result<(), String> {
        self.check(url)?;
        let url = &self.resolve(url);
        self.agent()
            .put(url)
            .set("Content-Type", content_type)
            .send_bytes(bytes)
            .map(|_| ())
            .map_err(|e| format!("PUT {url}: {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> FileStore {
        FileStore {
            origins: vec!["http://Storage-Portal".into(), "http://127.0.0.1:8080".into()],
            path: "/api/files/".into(),
            timeout: Duration::from_secs(5),
        }
    }

    #[test]
    fn only_the_store_is_reachable() {
        let s = store();
        assert!(s.check("http://Storage-Portal/api/files/sc/j1/kick.aif").is_ok());
        assert!(s.check("http://127.0.0.1:8080/api/files/kick.wav").is_ok());
        // a bare path resolves against the first origin
        assert_eq!(s.resolve("/api/files/k.wav"), "http://Storage-Portal/api/files/k.wav");
        assert!(s.check("/api/files/sc/k.wav").is_ok());
        assert!(s.check("/api/db/query").is_err());
        for bad in [
            "http://evil.example/api/files/kick.aif",
            "http://Storage-Portal.evil.example/api/files/x.wav",
            "http://Storage-Portal:9999/api/files/x.wav",
            "http://Storage-Portal/api/db/query",
            "http://Storage-Portal/api/files/../db/query",
            "http://Storage-Portal/api/files/x.wav?redirect=1",
            "file:///etc/passwd",
            "http://Storage-Portal",
        ] {
            assert!(s.check(bad).is_err(), "{bad} should be refused");
        }
    }

    #[test]
    fn the_origins_come_from_config_ini() {
        let s = FileStore::from_ini(
            "[m]\nfile_store_origins = http://a:1/, http://b\nfile_store_path = /files/\n",
            "m",
            Duration::from_secs(1),
        );
        assert_eq!(s.origins, ["http://a:1", "http://b"]);
        assert_eq!(s.path, "/files/");
        let d = FileStore::from_ini("[m]\n", "m", Duration::from_secs(1));
        assert_eq!(d.origins, [DEFAULT_ORIGINS]);
        assert_eq!(d.path, DEFAULT_PATH);
    }
}
