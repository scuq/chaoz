# The image of chaoz-server: one static binary and nothing else.
# Build from the root of the repository: docker build -f server/Dockerfile -t chaoz-server .

FROM rust:1-alpine AS build
# perl and make build the OpenSSL that SQLCipher uses for the encryption of the database.
RUN apk add --no-cache musl-dev perl make linux-headers
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY core core
COPY ffi ffi
COPY cli cli
COPY bench bench
COPY server server
COPY sync sync
COPY mcp mcp
RUN cargo build --release --locked -p chaoz-server \
    && mkdir /data

FROM scratch
COPY --from=build /src/target/release/chaoz-server /chaoz-server
# The data directory belongs to the user of the server.
COPY --from=build --chown=65532:65532 /data /data
ENV CHAOZ_SERVER_DATA_DIR=/data \
    CHAOZ_SERVER_LISTEN=0.0.0.0:8443
VOLUME /data
EXPOSE 8443/tcp 8443/udp
USER 65532:65532
ENTRYPOINT ["/chaoz-server"]
