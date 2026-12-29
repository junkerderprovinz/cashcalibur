FROM node:24-slim@sha256:115c0283a4266dd3efe6c0cd3841738842d8fd66fb8b4fd2eebbaee2ff7d27b8 AS web
WORKDIR /src/web
COPY web/package.json web/package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY web/ ./
RUN npx vite build

FROM rust:1-bookworm@sha256:ee8a3230f0354f37138a93947f3e75893448215e160623e125340aa2da114b1d AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY .cargo ./.cargo
COPY server/Cargo.toml ./server/
# The dependencies build on their own, so they stay cached while the server changes.
RUN mkdir -p server/src && echo 'fn main() {}' > server/src/main.rs && touch server/src/lib.rs \
    && cargo build --release --locked && rm -rf server/src
COPY server/ ./server/
COPY --from=web /src/web/dist ./web/dist
RUN touch server/src/main.rs server/src/lib.rs && cargo build --release --locked

FROM debian:stable-slim@sha256:a64d9dbf633e2a2503afac76be521dc25d9b5765150b30d31a3914d4ae969cab
LABEL org.opencontainers.image.title="cashcalibur" \
      org.opencontainers.image.description="A calm, self-hosted finance tracker" \
      org.opencontainers.image.licenses="AGPL-3.0-only"
RUN apt-get update && apt-get -y upgrade && apt-get install -y --no-install-recommends ca-certificates tzdata && rm -rf /var/lib/apt/lists/*
COPY --from=build /src/target/release/cashcalibur /usr/local/bin/cashcalibur
ENV DATA_DIR=/config PORT=4480
VOLUME /config
EXPOSE 4480
HEALTHCHECK --interval=30s --timeout=5s --start-period=20s --retries=3 CMD ["/usr/local/bin/cashcalibur", "healthcheck"]
ENTRYPOINT ["/usr/local/bin/cashcalibur"]
