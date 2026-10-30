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

Nowhere, automatically. No workflow, image or script builds or runs this binary:

- The repo is a submodule at `PODS/POD.THIN/Softapps/PROCESSOR/PROCESSOR.SampleConversion`,
  also reachable as Scanalyzer's `Sample_Conversion_rs` symlink.
- The web-static image (`PODS/POD.THIN/WEB.Frontend-Assets/Docker/Dockerfile`) copies the
  Softapps tree, so `display.json` reaches the launcher and the `.rs` source sits in the image
  unserved; the monorepo's FTPS upload to https://apk.audio/APK:Softapps/ carries the same
  files (minus `.md`). Neither builds the crate.

## Not automated

- Building, testing and installing the binary.
- Any caller: nothing writes a job manifest.
