# Rust rewrite of the API (api-rs/), built with Laravel for Rust.
FROM rust:1-alpine AS build

# libwebp is compiled from source by the `webp` crate.
RUN apk add --no-cache musl-dev build-base cmake perl

WORKDIR /app/api-rs

# Build the dependencies first, so source changes reuse this layer.
COPY api-rs/Cargo.toml api-rs/Cargo.lock api-rs/build.rs ./
RUN mkdir -p src database/migrations \
    && echo 'fn main() {}' > src/main.rs \
    && echo '' > src/lib.rs \
    && cargo build --release || true

COPY api-rs ./
RUN touch src/main.rs src/lib.rs && cargo build --release

FROM alpine:3

RUN apk add --no-cache libgcc ca-certificates sqlite

WORKDIR /app/api

COPY --from=build /app/api-rs/target/release/killer-game-api-rs /usr/local/bin/killer-game-api-rs

ENV APP_ENV=production \
    DATABASE_URL=sqlite:///app/api/db/prod.sqlite3?mode=rwc \
    SERVER_HOST=0.0.0.0 \
    SERVER_PORT=3001

EXPOSE 3001

# Migrations are compiled into the binary; the baseline is a no-op on a database Knex already built.
CMD ["sh", "-c", "killer-game-api-rs migrate --force && exec killer-game-api-rs"]
