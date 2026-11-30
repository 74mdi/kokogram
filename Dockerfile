# The Kokogram server. It has no runtime dependencies, so the image is Bun plus server/src.
FROM oven/bun:1-slim
WORKDIR /app
COPY server/src ./src
ENV KOKOGRAM_BIND=0.0.0.0:8080 KOKOGRAM_DB=/data/kokogram.db
RUN mkdir /data && chown bun:bun /data
VOLUME /data
EXPOSE 8080
USER bun
CMD ["bun", "src/main.ts"]
