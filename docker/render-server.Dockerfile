# SPDX-License-Identifier: GPL-3.0-or-later
# PhotoArt Render-Server: Rust-Kern (photoart-cli, Stufe 1) + Diffusion (Stufe 3).
# Bauen im Repo-Wurzelordner:
#   docker build -f docker/render-server.Dockerfile -t photoart-render .

# ---------- Rust-Kern ----------
FROM rust:1-bookworm AS rust
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates crates
# src-tauri gehört zum Workspace, wird hier aber nicht gebaut
COPY src-tauri/Cargo.toml src-tauri/Cargo.toml
RUN mkdir -p src-tauri/src && echo "fn main() {}" > src-tauri/src/main.rs && \
    cargo build --release -p photoart-cli --locked

# ---------- Laufzeit ----------
FROM pytorch/pytorch:2.5.1-cuda12.4-cudnn9-runtime
ENV PYTHONUNBUFFERED=1 \
    PIP_NO_CACHE_DIR=1 \
    HF_HOME=/models \
    PHOTOART_HOST=0.0.0.0 \
    PHOTOART_PORT=8765 \
    PHOTOART_CLI=/usr/local/bin/photoart-cli
RUN apt-get update && apt-get install -y --no-install-recommends libgl1 libglib2.0-0 && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY server/pyproject.toml server/
COPY server/photoart_ki server/photoart_ki
RUN pip install "./server[diffusion]"
COPY --from=rust /src/target/release/photoart-cli /usr/local/bin/photoart-cli
COPY LICENSE /app/LICENSE
VOLUME /models
EXPOSE 8765
CMD ["photoart-ki", "--preload"]
