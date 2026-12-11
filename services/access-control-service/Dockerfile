FROM rust:1.100.1-bookworm AS builder
RUN apt-get update && apt-get install -y --no-install-recommends protobuf-compiler libprotobuf-dev pkg-config && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY . .
RUN cargo build --locked --release -p hausweis-access-control-service
FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/hausweis-access-control-service /usr/local/bin/hausweis-access-control-service
USER 10001:10001
EXPOSE 8080 9090
ENTRYPOINT ["/usr/local/bin/hausweis-access-control-service"]
