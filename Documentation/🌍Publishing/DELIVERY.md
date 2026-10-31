# Delivery — PROCESSOR.SampleConversion

← [Wiki home](../README.md)

## Build and test

```bash
cargo build --release   # → <target>/release/Sample_Conversion_rs
cargo test              # 4 unit tests (argument building, status-line escaping)
```

Inside the APK.audio checkout `<target>` is the root `target/` (`cargo metadata` says where).
Runtime needs `ffmpeg` built with `libsoxr` on `PATH`.

## Where it lands

The CLI binary lands nowhere, automatically: no workflow, image or script builds or runs it. The
library runs in one image, the worker:

| What | Built by | Lands |
|---|---|---|
| `SRC/` + `src/lib.rs` | `Docker/Dockerfile`, context the repo root (it links `contracts/` and `apk-plugin-runner`); `cargo build --release --locked`; the runtime stage installs Debian's `ffmpeg` | the **Worker-SAMPLE_CONVERSION** container (`worker-sample-conversion:local`, project `workers`, no port); after an edit, `docker compose -f PODS/POD.workers/Docker/docker-compose.yml up -d --build sample-conversion` |

The files themselves:

- The repo is a submodule at `PODS/POD.THIN/Softapps/PROCESSOR/PROCESSOR.SampleConversion`,
  also reachable as Scanalyzer's `Sample_Conversion_rs` symlink.
- The web-static image (`PODS/POD.THIN/WEB.Frontend-Assets/Docker/Dockerfile`) copies the
  Softapps tree, so `display.json` reaches the launcher and the `.rs` source sits in the image
  unserved; the monorepo's FTPS upload to https://apk.audio/APK:Softapps/ carries the same
  files (minus `.md`). Neither builds the crate.

## Not automated

- Building, testing and installing the binary.
- Any caller of the CLI: nothing writes a job manifest. (The worker's caller is Scanalyzer's footer ⚙ Convert, `Web_Front/src/components/ConvertMenu.tsx`; it needs `Worker-SAMPLE_CONVERSION` up and the broker's WebSocket on :9001.)
