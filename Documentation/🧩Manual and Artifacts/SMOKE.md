# Smoke test — PROCESSOR.SampleConversion

Is `PROCESSOR.SampleConversion` deployed? Written by `.apk.scripts/smoke.py` from the module's own shape; what each check means is in that script's header.

← [Wiki home](../README.md)

**❌ FAIL** — 2/3 checks, since 2026-11-12 00:16 EST

| Check | Target | Result | Detail |
|---|---|---|---|
| pushed | [APK.softapp.PROCESSOR.SampleConversion](https://github.com/LikeDotAudio/APK.softapp.PROCESSOR.SampleConversion.git) | ❌ | 1 commit(s) not pushed |
| container | `Worker-SAMPLE_CONVERSION` | ✅ | running, healthy |
| web | [SRC/Cargo.toml](https://apk.audio/APK%3ASoftapps/PROCESSOR/PROCESSOR.SampleConversion/SRC/Cargo.toml) | ✅ | HTTP 200 |

Re-run: `python3 .apk.scripts/smoke.py PODS/POD.THIN/Softapps/PROCESSOR/PROCESSOR.SampleConversion`

<!-- smoke:sig 8440602cb138 since 2026-11-12 00:16 EST -->
