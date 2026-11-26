FROM docker.io/alpine:3.15.4 as builder

ARG ARCH

RUN apk update && apk add curl binutils build-base

RUN if [ $ARCH == "amd64" ]; then curl https://sh.rustup.rs -sSf | sh -s -- --default-toolchain stable-x86_64-unknown-linux-musl -y; fi

RUN if [ $ARCH == "arm64" ]; then curl https://sh.rustup.rs -sSf | sh -s -- --default-toolchain 1.61.0-aarch64-unknown-linux-musl -y; fi

RUN ls -a /root/.cargo/bin

COPY . /app-build

WORKDIR "/app-build"

ENV PATH=/root/.cargo/bin:${PATH}
RUN cargo build --verbose --release

# The previously bundled crictl v1.22.0 only speaks the removed CRI v1alpha2
# API, so it can't query containerd on CRI-v1-only nodes (e.g. AL2023) and
# every capture loses its pod metadata. Keep this close to the clusters'
# Kubernetes minor version.
ARG CRICTL_VERSION=v1.35.0
RUN curl -fL https://github.com/kubernetes-sigs/cri-tools/releases/download/${CRICTL_VERSION}/crictl-${CRICTL_VERSION}-linux-$ARCH.tar.gz --output crictl-${CRICTL_VERSION}-linux-$ARCH.tar.gz
RUN tar zxvf crictl-${CRICTL_VERSION}-linux-$ARCH.tar.gz

FROM docker.io/alpine:3.15.4

RUN apk update && apk add procps

WORKDIR "/app"
COPY --from=builder /app-build/target/release/core-dump-agent ./
WORKDIR "/app/vendor/default"
COPY --from=builder /app-build/target/release/core-dump-composer ./
RUN mv core-dump-composer cdc

WORKDIR "/app"
COPY --from=builder /app-build/crictl ./
CMD ["./core-dump-agent"]