# 🛣 Improvements — PROCESSOR.SampleConversion (from the 2026-10-30 architecture audit)

What this repo should change to meet the standard, most valuable first. Source: [🔍Audits/ARCHITECTURE-AUDIT.md](../%F0%9F%94%8DAudits/ARCHITECTURE-AUDIT.md).
← [Roadmap](INDEX.md)

| # | Improvement | Category | Effort (S/M/L) | Evidence |
|---|---|---|---|---|
| 1 | Move audio payloads off the bus — worker side delivered (`source_url`/`result_url`, schema 2, inline deprecated). Waiting on PODS/POD.database/DATABASE.server.SQL (Storage-Portal `GET`/`PUT /api/files/…` routes) and SCANALYZER.Like.audio (ConvertMenu posts paths) — handoffs filed; then drop the inline `content_b64` path and its packet ceiling | Boundary Integrity | S | `SRC/src/lib.rs` `convert` inline branch; `run_job_agent` ceiling |

Delivered items: see [🌍Publishing/DELIVERY.md](../%F0%9F%8C%8DPublishing/DELIVERY.md).
