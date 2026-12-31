FROM mcr.microsoft.com/devcontainers/base:bookworm
RUN mkdir -p /etc/docker && echo '{"storage-driver":"vfs"}' > /etc/docker/daemon.json
# just rust-test requires strace (vnc-051)
RUN apt-get update && apt-get install -y --no-install-recommends strace && rm -rf /var/lib/apt/lists/*
