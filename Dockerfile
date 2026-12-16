# syntax=docker/dockerfile:1
#
# fita in a distroless image: a static (musl) binary and nothing else.
#
#   docker build -t fita .
#   docker run --rm -v "$PWD:/project" --user "$(id -u):$(id -g)" fita run customers
#
# To build against a local fita-packs checkout before its crates are
# published, give it as a build context; .cargo/config.toml (not versioned)
# already points at ../fita-packs:
#   docker build --build-context fita-packs=../fita-packs -t fita .

ARG RUST_VERSION=1.100.1

# Empty unless --build-context fita-packs=… is given.
FROM scratch AS fita-packs

FROM rust:${RUST_VERSION}-slim-bookworm AS build
ARG TARGETARCH
# The image's own toolchain, not the `stable` of rust-toolchain.toml.
ENV RUSTUP_TOOLCHAIN=${RUST_VERSION}
RUN apt-get update \
 && apt-get install -y --no-install-recommends musl-tools \
 && rm -rf /var/lib/apt/lists/*
RUN case "$TARGETARCH" in \
      amd64) echo x86_64-unknown-linux-musl > /target ;; \
      arm64) echo aarch64-unknown-linux-musl > /target ;; \
      *) echo "unsupported architecture $TARGETARCH" >&2; exit 1 ;; \
    esac \
 && rustup target add "$(cat /target)"
# What `fita --version` prints; docker.yml passes them.
ARG FITA_BUILD_COMMIT=
ARG FITA_BUILD_DATE=
COPY --from=fita-packs / /src/fita-packs/
WORKDIR /src/fita
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/fita/target \
    cargo build --profile dist --locked -p fita --target "$(cat /target)" \
 && cp "target/$(cat /target)/dist/fita" /fita

FROM gcr.io/distroless/static-debian12:nonroot
ARG VERSION=0.1.0
LABEL org.opencontainers.image.title="fita" \
      org.opencontainers.image.description="Golden records from scattered business data, with rules you can read" \
      org.opencontainers.image.source="https://github.com/Fita-data/fita" \
      org.opencontainers.image.licenses="Apache-2.0" \
      org.opencontainers.image.version="${VERSION}"
COPY --from=build /fita /usr/local/bin/fita
WORKDIR /project
ENTRYPOINT ["fita"]
CMD ["--help"]
