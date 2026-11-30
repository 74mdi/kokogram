# Build: docker build -t koko-server .   Run: docker run -p 8080:8080 -v koko-data:/data koko-server
FROM rust:1-slim-bookworm AS build
RUN apt-get update && apt-get install -y --no-install-recommends build-essential && rm -rf /var/lib/apt/lists/*
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY koko-protocol koko-protocol
COPY koko-core koko-core
COPY koko-db koko-db
COPY koko-server koko-server
COPY vendor vendor
# The workspace lists every member; the server image only needs these four, so trim the list.
RUN sed -i 's/^members = .*/members = ["koko-protocol", "koko-core", "koko-db", "koko-server"]/' Cargo.toml \
 && cargo build --release -p koko-server

FROM gcr.io/distroless/cc-debian12
COPY --from=build /src/target/release/koko-server /koko-server
ENV KOKO_BIND=0.0.0.0:8080 KOKO_DB=/data/koko.db
VOLUME /data
EXPOSE 8080
USER 65532:65532
ENTRYPOINT ["/koko-server"]
