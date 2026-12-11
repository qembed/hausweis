FROM rust:1.100.1-bookworm AS builder
RUN apt-get update && apt-get install -y --no-install-recommends protobuf-compiler libprotobuf-dev pkg-config && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY . .
RUN cargo build --release -p hausweis-house-passport-service

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates gosu && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/hausweis-house-passport-service /usr/local/bin/hausweis-house-passport-service
COPY services/house-passport-service/entrypoint.sh /usr/local/bin/hausweis-house-passport-entrypoint
EXPOSE 8080
ENTRYPOINT ["/bin/sh", "/usr/local/bin/hausweis-house-passport-entrypoint"]
