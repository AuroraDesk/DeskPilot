# syntax=docker/dockerfile:1
FROM rust:1-bookworm AS builder
WORKDIR /build
COPY store/ ./store/
RUN cd store && cargo build --release

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY --from=builder /build/store/target/release/aurora-store /app/aurora-store
COPY store/web /app/web
COPY store/products.json /app/products.json
COPY LICENSE /app/LICENSE
COPY store/downloads /app/downloads
ENV STORE_BIND=0.0.0.0:8080 \
    STORE_DATA_DIR=/data \
    STORE_WEB_DIR=/app/web \
    STORE_PRODUCTS_FILE=/app/products.json \
    STORE_DOWNLOADS_DIR=/app/downloads \
    STORE_EULA_FILE=/app/LICENSE
EXPOSE 8080
CMD ["/app/aurora-store"]
