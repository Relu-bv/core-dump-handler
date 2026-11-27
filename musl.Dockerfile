# The released image: static (musl) builds of the agent and composer for
# linux/amd64 and linux/arm64. The agent copies the composer to the host, where
# the kernel runs it, so a static binary works whatever the host's libc is.
ARG RUST_VERSION=1.100.0
ARG ALPINE_VERSION=3.24

FROM docker.io/library/rust:${RUST_VERSION}-alpine${ALPINE_VERSION} AS builder

# The agent's S3 client uses OpenSSL; link it statically so the binaries stay
# static. At runtime it uses the CA bundle in the Alpine image. Upgrade first
# so the static OpenSSL has Alpine's latest fixes.
RUN apk upgrade --no-cache \
    && apk add --no-cache curl musl-dev openssl-dev openssl-libs-static pkgconf
ENV OPENSSL_STATIC=1

WORKDIR /app-build
COPY . .
RUN cargo build --release --locked

# The previously bundled crictl v1.22.0 only speaks the removed CRI v1alpha2
# API, so it can't query containerd on CRI-v1-only nodes (e.g. AL2023) and
# every capture loses its pod metadata. Keep this close to the clusters'
# Kubernetes minor version.
ARG CRICTL_VERSION=v1.37.0
ARG TARGETARCH
RUN tarball=crictl-${CRICTL_VERSION}-linux-${TARGETARCH}.tar.gz \
    && curl -fsSLO https://github.com/kubernetes-sigs/cri-tools/releases/download/${CRICTL_VERSION}/${tarball} \
    && curl -fsSLO https://github.com/kubernetes-sigs/cri-tools/releases/download/${CRICTL_VERSION}/${tarball}.sha256 \
    && echo "$(cat ${tarball}.sha256)  ${tarball}" | sha256sum -c - \
    && tar zxf ${tarball}

FROM docker.io/library/alpine:${ALPINE_VERSION}

LABEL org.opencontainers.image.source="https://github.com/Relu-bv/core-dump-handler" \
      org.opencontainers.image.description="Saves core dumps from Kubernetes nodes to S3 compatible storage" \
      org.opencontainers.image.licenses="MIT" \
      org.opencontainers.image.vendor="Relu"

# The base image's own packages (e.g. zlib, OpenSSL) can lag behind Alpine's
# security fixes, so upgrade them at build time.
RUN apk upgrade --no-cache \
    && apk add --no-cache procps

WORKDIR "/app"
COPY --from=builder /app-build/target/release/core-dump-agent ./
COPY --from=builder /app-build/crictl ./
# The chart's daemonset.vendor selects one of these. The static composer
# works for both, so the same binary is installed twice.
COPY --from=builder /app-build/target/release/core-dump-composer ./vendor/default/cdc
COPY --from=builder /app-build/target/release/core-dump-composer ./vendor/rhel7/cdc
CMD ["./core-dump-agent"]
