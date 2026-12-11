FROM rust:1.100.1-bookworm AS builder
RUN apt-get update \
    && apt-get install -y --no-install-recommends build-essential cmake protobuf-compiler libprotobuf-dev pkg-config \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /workspace
COPY . .
RUN cargo build --locked --release --bins -p hausweis-workflow-worker

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*
COPY --from=builder /workspace/target/release/hausweis-workflow-worker /usr/local/bin/hausweis-workflow-worker
COPY --from=builder /workspace/target/release/start-probe /usr/local/bin/hausweis-workflow-probe
USER 10001:10001
ENTRYPOINT ["/usr/local/bin/hausweis-workflow-worker"]
