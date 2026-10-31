# Worker-SAMPLE_CONVERSION — the sample converter as a worker on the bus (LOOSE-workers-convert-rest).
#   docker compose -f 'PODS/POD.workers/Docker/docker-compose.yml' up -d --build sample-conversion
#   docker build -f Docker/Dockerfile -t worker-sample-conversion:local SRC        # from this repository's root
#
# THE BUILD CONTEXT IS THIS REPOSITORY'S `SRC/` (`context: ../SRC` in the
#    compose file beside this one). Every dependency outside it — runner and
#    contracts from APK.plugin.SDK by tag — is a public git source pinned in
#    Cargo.lock, so `cargo build --locked` fetches exactly those and the image
#    needs nothing else from the monorepo (2026-10-30 audit).

# ---------- build ----------
FROM rust:1.94-bookworm AS build
WORKDIR /src
ENV CARGO_TARGET_DIR=/src/target
COPY . ./SRC

RUN cargo build --release --locked --manifest-path SRC/Cargo.toml -p apk-worker-sample-conversion --bins \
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
