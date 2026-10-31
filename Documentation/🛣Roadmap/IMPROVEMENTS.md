# 🛣 Improvements — PROCESSOR.SampleConversion (from the 2026-10-30 architecture audit)

What this repo should change to meet the standard, most valuable first. Source: [🔍Audits/ARCHITECTURE-AUDIT.md](../%F0%9F%94%8DAudits/ARCHITECTURE-AUDIT.md).
← [Roadmap](INDEX.md)

| # | Improvement | Category | Effort (S/M/L) | Evidence |
|---|---|---|---|---|
| 1 | Build the image from this repository alone — Needs owner: publish an SDK tag that carries `apk_plugin_runner::jobs` | Coupling & Cohesion | S | `Docker/Dockerfile`; compose `context` |
| 2 | Move audio payloads off the bus (a job names a file in a shared upload store) — Needs owner: choose the store; the caller (SCANALYZER Web_Front ConvertMenu) changes with it | Boundary Integrity | L | `SRC/src/lib.rs` `content_b64`; `SRC/config.ini` `max_job_bytes` |

Delivered items: see [🌍Publishing/DELIVERY.md](../%F0%9F%8C%8DPublishing/DELIVERY.md).
