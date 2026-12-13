FROM rust:1.100.1-bookworm AS builder
RUN apt-get update \
    && apt-get install -y --no-install-recommends build-essential cmake pkg-config \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /workspace
COPY . .
# The worker enables the optional native Unisender HTTP adapter. CI checks the
# resolved feature graph before building this image.
RUN cargo build --release -p hausweis-notification-worker

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*
COPY --from=builder /workspace/target/release/hausweis-notification-worker /usr/local/bin/hausweis-notification-worker
USER 10001:10001
ENTRYPOINT ["/usr/local/bin/hausweis-notification-worker"]
