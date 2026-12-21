# Builds the files of a release on your own computer, for Windows and Linux (docs/releasing.md):
#   docker build -f docker/release.Dockerfile --output dist .
FROM rust:1.100.1-bookworm AS build
RUN apt-get update && apt-get install -y --no-install-recommends mingw-w64 musl-tools \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /project
COPY . .
RUN bash scripts/package.sh windows-x64 && \
    bash scripts/package.sh "linux-$(uname -m | sed 's/x86_64/x64/; s/aarch64/arm64/')" && \
    cd dist && sha256sum -- * > SHA256SUMS

FROM scratch
COPY --from=build /project/dist/ /
