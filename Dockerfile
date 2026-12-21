# 上游 manifest 在 2026-12-21 核验；更新时同步 ADR 与部署记录。
FROM rust:1.100.1-bookworm@sha256:ee8a3230f0354f37138a93947f3e75893448215e160623e125340aa2da114b1d AS build
WORKDIR /build
COPY Cargo.toml Cargo.lock rust-toolchain.toml ./
COPY crates ./crates
RUN cargo build --release --locked -p yunova-server

FROM debian:bookworm-slim@sha256:8fc23199a66929a35c183c2592c022cd5a99f07fd512fc0e1b9cee4b7329fe2c
COPY --from=build /build/target/release/yunova-server /usr/local/bin/yunova-server
USER 10001:10001
ENV YUNOVA_BIND=0.0.0.0:8096
EXPOSE 8096
ENTRYPOINT ["/usr/local/bin/yunova-server"]
