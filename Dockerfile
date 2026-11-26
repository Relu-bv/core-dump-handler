FROM registry.access.redhat.com/ubi7/ubi as rhel7builder

RUN yum install -y gcc openssl-devel && \
    rm -rf /var/cache/dnf && \
    curl https://sh.rustup.rs -sSf | sh -s -- -y

COPY . /app-build

WORKDIR "/app-build"

ENV PATH=/root/.cargo/bin:${PATH}

RUN cargo build --release -p core-dump-composer

FROM registry.access.redhat.com/ubi8/ubi as rhel8builder

RUN yum install -y gcc openssl-devel && \
    rm -rf /var/cache/dnf && \
    curl https://sh.rustup.rs -sSf | sh -s -- -y

COPY . /app-build

WORKDIR "/app-build"

ENV PATH=/root/.cargo/bin:${PATH}

RUN cargo build --release

# The previously bundled crictl v1.22.0 only speaks the removed CRI v1alpha2
# API, so it can't query containerd on CRI-v1-only nodes (e.g. AL2023) and
# every capture loses its pod metadata. Keep this close to the clusters'
# Kubernetes minor version.
ARG CRICTL_VERSION=v1.37.0
RUN curl -fL https://github.com/kubernetes-sigs/cri-tools/releases/download/${CRICTL_VERSION}/crictl-${CRICTL_VERSION}-linux-amd64.tar.gz --output crictl-${CRICTL_VERSION}-linux-amd64.tar.gz
RUN tar zxvf crictl-${CRICTL_VERSION}-linux-amd64.tar.gz

FROM registry.access.redhat.com/ubi8/ubi-minimal

RUN  microdnf update && microdnf install -y procps-ng

WORKDIR "/app"
COPY --from=rhel8builder /app-build/target/release/core-dump-agent ./
WORKDIR "/app/vendor/default"
COPY --from=rhel8builder /app-build/target/release/core-dump-composer ./
RUN mv core-dump-composer cdc
WORKDIR "/app/vendor/rhel7"
COPY --from=rhel7builder /app-build/target/release/core-dump-composer ./
RUN mv core-dump-composer cdc
WORKDIR "/app"
COPY --from=rhel8builder /app-build/crictl ./
CMD ["./core-dump-agent"]