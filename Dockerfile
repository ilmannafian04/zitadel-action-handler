FROM rust:1.100.1-alpine3.24 AS builder

WORKDIR /build
COPY Cargo.toml Cargo.lock ./
COPY src/ ./src/
RUN cargo build --release --locked --bin zitadel-action-handler

FROM alpine:3.25

RUN apk add --no-cache tzdata

WORKDIR /app
COPY LICENSE /app/LICENSE
COPY --from=builder /build/target/release/zitadel-action-handler /usr/local/bin/zitadel-action-handler

EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/zitadel-action-handler"]
