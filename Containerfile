FROM docker.io/library/node:24-trixie-slim AS node

FROM docker.io/library/rust:1.100.1-slim-trixie

ARG WASM_BINDGEN_VERSION=0.2.130
ARG BINARYEN_VERSION=133
ARG PNPM_VERSION=12.26.0

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl git jq \
    && rm -rf /var/lib/apt/lists/*

COPY --from=node /usr/local/bin/node /usr/local/bin/node
RUN case "$(uname -m)" in x86_64) pnpm_arch=x64 ;; aarch64) pnpm_arch=arm64 ;; esac \
    && mkdir -p /opt/pnpm \
    && curl -fsSL "https://github.com/pnpm/pnpm/releases/download/v${PNPM_VERSION}/pnpm-linux-${pnpm_arch}.tar.gz" \
       | tar -xz -C /opt/pnpm \
    && ln -s /opt/pnpm/pnpm /usr/local/bin/pnpm

RUN arch="$(uname -m)" \
    && curl -fsSL "https://github.com/wasm-bindgen/wasm-bindgen/releases/download/${WASM_BINDGEN_VERSION}/wasm-bindgen-${WASM_BINDGEN_VERSION}-${arch}-unknown-linux-musl.tar.gz" \
       | tar -xz --strip-components=1 -C /usr/local/bin "wasm-bindgen-${WASM_BINDGEN_VERSION}-${arch}-unknown-linux-musl/wasm-bindgen" \
    && curl -fsSL "https://github.com/WebAssembly/binaryen/releases/download/version_${BINARYEN_VERSION}/binaryen-version_${BINARYEN_VERSION}-${arch}-linux.tar.gz" \
       | tar -xz --strip-components=1 -C /usr/local "binaryen-version_${BINARYEN_VERSION}/bin/wasm-opt" "binaryen-version_${BINARYEN_VERSION}/lib"

COPY rust-toolchain.toml /tmp/toolchain/rust-toolchain.toml
RUN cd /tmp/toolchain && rustup toolchain install && rustc --version \
    && chmod -R a+rwX "$RUSTUP_HOME" \
    && rm -rf /tmp/toolchain

# Caches live in the bind-mounted repo so they survive container restarts and stay user-owned.
ENV CARGO_HOME=/work/.cache/cargo \
    PATH=/usr/local/cargo/bin:$PATH

WORKDIR /work
