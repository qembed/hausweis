FROM rust:1.100.1-bookworm AS builder
RUN apt-get update && apt-get install -y --no-install-recommends protobuf-compiler libprotobuf-dev pkg-config && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY . .
RUN cargo build --release -p hausweis-construction-project-service

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates gosu && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/hausweis-construction-project-service /usr/local/bin/hausweis-construction-project-service
COPY services/construction-project-service/entrypoint.sh /usr/local/bin/hausweis-construction-project-entrypoint
EXPOSE 8080
ENTRYPOINT ["/bin/sh", "/usr/local/bin/hausweis-construction-project-entrypoint"]
