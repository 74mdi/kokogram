# The Kokogram server. It has no runtime dependencies, so the image is Bun plus server/src.
FROM oven/bun:1-slim
WORKDIR /app
ARG VERSION=dev
LABEL org.opencontainers.image.title="Kokogram server" \
      org.opencontainers.image.source="https://github.com/74mdi/kokogram" \
      org.opencontainers.image.version="$VERSION"
COPY server/src ./src
ENV KOKOGRAM_BIND=0.0.0.0:8080 KOKOGRAM_DB=/data/kokogram.db
RUN mkdir /data && chown bun:bun /data
VOLUME /data
EXPOSE 8080
HEALTHCHECK --interval=30s --timeout=5s --start-period=5s --retries=3 CMD ["bun", "-e", "fetch('http://127.0.0.1:8080/healthz').then(r => { if (!r.ok) process.exit(1) }).catch(() => process.exit(1))"]
STOPSIGNAL SIGTERM
USER bun
CMD ["bun", "src/main.ts"]
