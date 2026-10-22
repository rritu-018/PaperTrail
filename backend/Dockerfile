# syntax=docker/dockerfile:1
FROM rust:1-bookworm AS builder
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY migrations ./migrations
RUN cargo build --release --locked -p papertrail-server --bins

FROM debian:bookworm-slim AS runtime
# OCR dependencies used by the worker at runtime.
RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        ca-certificates \
        curl \
        poppler-utils \
        tesseract-ocr \
    && rm -rf /var/lib/apt/lists/*

RUN groupadd --system --gid 1001 papertrail \
    && useradd --system --uid 1001 --gid papertrail --home-dir /app papertrail \
    && mkdir -p /data/documents \
    && chown -R papertrail:papertrail /data

WORKDIR /app
COPY --from=builder /src/target/release/api /usr/local/bin/api
COPY --from=builder /src/target/release/worker /usr/local/bin/worker
COPY --from=builder /src/target/release/seed /usr/local/bin/seed

ENV PAPERTRAIL_BIND=0.0.0.0:8080 \
    PAPERTRAIL_STORAGE_ROOT=/data/documents \
    PAPERTRAIL_ENV=development

USER papertrail
EXPOSE 8080
HEALTHCHECK --interval=15s --timeout=5s --start-period=20s --retries=5 \
    CMD curl -fsS http://127.0.0.1:8080/health/ready || exit 1
CMD ["/usr/local/bin/api"]
