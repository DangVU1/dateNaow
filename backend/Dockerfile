# syntax=docker/dockerfile:1
# Multi-stage build for the dateNaow backend. Build from backend/:
#   docker build -t datenaow-backend .
# Queries are checked against the committed .sqlx/ data (SQLX_OFFLINE), so the
# build needs no database. Migrations are embedded by `sqlx::migrate!()`.

FROM rust:1.100.0-slim-trixie AS build
WORKDIR /app
ENV SQLX_OFFLINE=true

# Build the dependencies first against stub sources, so this layer is reused
# until Cargo.toml or Cargo.lock change.
COPY Cargo.toml Cargo.lock ./
RUN mkdir -p src/bin \
    && echo 'fn main() {}' > src/main.rs \
    && echo 'fn main() {}' > src/bin/make_admin.rs \
    && touch src/lib.rs \
    && cargo build --release --locked --bin datenaow --bin make_admin \
    && rm -rf src

COPY .sqlx ./.sqlx
COPY migrations ./migrations
COPY src ./src
# The server, and make_admin: the only way to create an admin (P75). Run it with
# `docker compose exec backend make_admin <email>`.
# COPY keeps the source mtimes, which can be older than the stubs above: without
# the touch, Cargo could keep the empty stub binaries.
RUN touch src/main.rs src/lib.rs src/bin/make_admin.rs \
    && cargo build --release --locked --bin datenaow --bin make_admin

FROM debian:trixie-20261123-slim AS runtime
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --no-create-home --shell /usr/sbin/nologin datenaow
COPY --from=build /app/target/release/datenaow /app/target/release/make_admin /usr/local/bin/
# Uploaded place photos (UPLOAD_DIR). Created and owned here so a new named
# volume mounted on /app/uploads inherits the owner and stays writable.
RUN mkdir -p /app/uploads/places && chown -R datenaow /app/uploads
USER datenaow
ENV BIND_ADDR=0.0.0.0:8080
ENV UPLOAD_DIR=/app/uploads
EXPOSE 8080
CMD ["datenaow"]
