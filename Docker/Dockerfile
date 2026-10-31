# Worker-SAMPLE_CONVERSION — the sample converter as a worker on the bus (LOOSE-workers-convert-rest).
#   docker compose -f 'PODS/POD.workers/Docker/docker-compose.yml' up -d --build sample-conversion
#   docker build -f 'PODS/POD.THIN/Softapps/PROCESSOR/PROCESSOR.SampleConversion/Docker/Dockerfile' -t worker-sample-conversion:local .
#
# ⚠️ THE BUILD CONTEXT IS THE REPO ROOT (`context: ../../../../../..` in the
#    compose file beside this one), because the worker links apkaudio-contracts
#    and apk-plugin-runner, which live outside this repository. Every COPY
#    source below is a REAL repo-root path (PODS/README.md rule 1). Same recipe
#    as DATATYPE.wireless.CSV's worker, plus ffmpeg in the runtime stage: the
#    converter delegates every sample to it.

# ---------- build ----------
FROM rust:1.94-bookworm AS build
WORKDIR /src
ENV CARGO_TARGET_DIR=/src/target
COPY rust-toolchain.toml ./

# THE DESTINATION MIRRORS THE CHECKOUT. NODE.BareMetal/SRC/contracts is a
# SYMLINK to <repo>/contracts in a checkout; the real directories land there.
COPY ["contracts/rust",   "./PODS/POD.THICK/NODE.BareMetal/SRC/contracts/rust"]
COPY ["contracts/tokens", "./PODS/POD.THICK/NODE.BareMetal/SRC/contracts/tokens"]
COPY ["PODS/POD.THICK/DISCOVERY.Engine/SRC/Cargo.toml", "./PODS/POD.THICK/DISCOVERY.Engine/SRC/Cargo.toml"]
COPY ["PODS/POD.THICK/DISCOVERY.Engine/SRC/RUNNER",     "./PODS/POD.THICK/DISCOVERY.Engine/SRC/RUNNER"]
# The tool: the converter crate (its library is the job and its ffmpeg
# arguments) and the worker crate in its SRC/.
ARG TOOL=PODS/POD.THIN/Softapps/PROCESSOR/PROCESSOR.SampleConversion
COPY ["PODS/POD.THIN/Softapps/PROCESSOR/PROCESSOR.SampleConversion/Cargo.toml", "./PODS/POD.THIN/Softapps/PROCESSOR/PROCESSOR.SampleConversion/Cargo.toml"]
COPY ["PODS/POD.THIN/Softapps/PROCESSOR/PROCESSOR.SampleConversion/src",        "./PODS/POD.THIN/Softapps/PROCESSOR/PROCESSOR.SampleConversion/src"]
COPY ["PODS/POD.THIN/Softapps/PROCESSOR/PROCESSOR.SampleConversion/SRC",        "./PODS/POD.THIN/Softapps/PROCESSOR/PROCESSOR.SampleConversion/SRC"]

RUN cargo build --release --locked --manifest-path "$TOOL/SRC/Cargo.toml" --bins \
 && mkdir -p /out \
 && cp target/release/apk-worker-sample-conversion target/release/apk-plugin-health /out/

# ---------- runtime ----------
FROM debian:bookworm-slim
# ffmpeg does every conversion. Not root: the worker opens no port and
# touches no device.
RUN apt-get update && apt-get install -y --no-install-recommends ffmpeg \
 && rm -rf /var/lib/apt/lists/* \
 && useradd --uid 10001 --no-create-home --shell /usr/sbin/nologin worker
COPY --from=build /out/ /usr/local/bin/
USER worker
ENTRYPOINT ["apk-worker-sample-conversion"]
