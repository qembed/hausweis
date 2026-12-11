FROM rust:1.100.1-bookworm AS builder
RUN apt-get update && apt-get install -y --no-install-recommends protobuf-compiler libprotobuf-dev pkg-config && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY . .
RUN cargo build --release -p hausweis-identity-service

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates gosu && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/hausweis-identity-service /usr/local/bin/hausweis-identity-service
COPY services/identity-service/entrypoint.sh /usr/local/bin/hausweis-identity-entrypoint
EXPOSE 8080
ENTRYPOINT ["/bin/sh", "/usr/local/bin/hausweis-identity-entrypoint"]
