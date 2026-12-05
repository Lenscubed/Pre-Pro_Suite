# The Pre-Pro Suite sync server in a container. Build from the repository root:
#   docker build -f server/Dockerfile -t prepro-server .
FROM rust:1-bookworm AS build
WORKDIR /src
COPY . .
RUN cargo build --release --locked -p prepro-sync --bin prepro-server

FROM debian:bookworm-slim
RUN useradd --system --uid 10001 --home /data prepro && mkdir -p /data && chown prepro /data
COPY --from=build /src/target/release/prepro-server /usr/local/bin/prepro-server
USER prepro
ENV PREPRO_DATA=/data PREPRO_PORT=7878
VOLUME /data
EXPOSE 7878
CMD ["prepro-server"]
