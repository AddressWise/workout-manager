FROM rust:1.95-bookworm AS build
WORKDIR /app
COPY . .
RUN cargo build --release

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y ca-certificates && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY --from=build /app/target/release/workout-manager /usr/local/bin/workout-manager
COPY static /app/static
ENV PORT=3000
ENV STATIC_DIR=/app/static
CMD ["workout-manager"]
