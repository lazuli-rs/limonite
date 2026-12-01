# The image survey/linux.sh runs the survey in: Linux with Node and rustup. The toolchains, cargo's downloads and the
# builds live in volumes (linux.sh), so the image stays small and a second run is incremental.
FROM node:22-bookworm
RUN apt-get update && apt-get install -y --no-install-recommends build-essential python3 rsync git curl ca-certificates \
    && rm -rf /var/lib/apt/lists/*
ENV RUSTUP_HOME=/opt/rustup CARGO_HOME=/opt/cargo PATH=/opt/cargo/bin:$PATH
