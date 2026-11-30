# Build: docker build -t kokogram-server .   Run: docker run -p 8080:8080 -v kokogram-data:/data kokogram-server
FROM rust:1-slim-bookworm AS build
RUN apt-get update && apt-get install -y --no-install-recommends build-essential && rm -rf /var/lib/apt/lists/*
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY kokogram-protocol kokogram-protocol
COPY kokogram-core kokogram-core
COPY kokogram-db kokogram-db
COPY kokogram-server kokogram-server
COPY vendor vendor
# The workspace lists every member; the server image only needs these four, so trim the list.
RUN sed -i 's/^members = .*/members = ["kokogram-protocol", "kokogram-core", "kokogram-db", "kokogram-server"]/' Cargo.toml \
 && cargo build --release -p kokogram-server

FROM gcr.io/distroless/cc-debian12
COPY --from=build /src/target/release/kokogram-server /kokogram-server
ENV KOKOGRAM_BIND=0.0.0.0:8080 KOKOGRAM_DB=/data/kokogram.db
VOLUME /data
EXPOSE 8080
USER 65532:65532
ENTRYPOINT ["/kokogram-server"]
