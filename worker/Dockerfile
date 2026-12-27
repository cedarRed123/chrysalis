FROM rust:1-slim-trixie AS builder
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --release --locked

FROM debian:trixie-slim
RUN apt-get update && \
	apt-get install -y --no-install-recommends ffmpeg poppler-utils \
		libreoffice-writer libreoffice-calc libreoffice-impress \
		fonts-liberation fonts-dejavu-core fonts-noto-cjk && \
	rm -rf /var/lib/apt/lists/*
COPY --from=builder /src/target/release/vert-worker /usr/local/bin/
RUN useradd --create-home worker
USER worker
EXPOSE 8080/tcp
CMD ["vert-worker", "serve", "--bind", "0.0.0.0:8080"]
