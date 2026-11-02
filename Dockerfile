# syntax=docker/dockerfile:1

ARG RUST_VERSION=1.99
ARG ALPINE_VERSION=3.24

FROM rust:${RUST_VERSION}-alpine AS build
RUN apk add --no-cache musl-dev
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src src
COPY themes themes
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked \
    && cp target/release/dkt /dkt

FROM alpine:${ALPINE_VERSION}
COPY --from=build /dkt /usr/local/bin/dkt
COPY LICENSE-MIT LICENSE-APACHE NOTICE /usr/share/licenses/dkt/
WORKDIR /work
ENTRYPOINT ["dkt"]
CMD ["--help"]
