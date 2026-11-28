# 依赖只需 C 编译器（ring、内置 SQLite），rust slim 镜像自带 gcc。
# 默认走官方源；国内构建可以用 --build-arg 把镜像和 crates.io 都换成国内镜像源。
ARG RUST_IMAGE=rust:1-slim-trixie
ARG RUNTIME_IMAGE=debian:trixie-slim

FROM ${RUST_IMAGE} AS builder
# crates.io 的镜像源，如 sparse+https://rsproxy.cn/index/；留空直连。
ARG CRATES_MIRROR=
RUN if [ -n "$CRATES_MIRROR" ]; then \
        printf '[source.crates-io]\nreplace-with = "mirror"\n[source.mirror]\nregistry = "%s"\n' "$CRATES_MIRROR" \
            > /usr/local/cargo/config.toml; \
    fi
WORKDIR /app
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,target=/usr/local/cargo/git,sharing=locked \
    --mount=type=cache,target=/app/target,sharing=locked \
    cargo build --release --locked && cp /app/target/release/todo-notify /todo-notify

# 根证书与时区数据都已编进二进制，运行镜像不用装 ca-certificates、tzdata。
FROM ${RUNTIME_IMAGE}
COPY --from=builder /todo-notify /usr/local/bin/todo-notify
ENV DATA_DIR=/data
EXPOSE 8080
ENTRYPOINT ["todo-notify"]
