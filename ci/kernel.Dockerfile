FROM ubuntu:26.04@sha256:a8417def3fc37c2d8cf513fe69ef871d415a45a27847779fae461c5047710edd
ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update && apt-get install -y --no-install-recommends build-essential gcc-aarch64-linux-gnu libc6-dev-arm64-cross bison flex bc libelf-dev libssl-dev kmod cpio zstd xz-utils bzip2 python3 openssl sbsigntool qemu-system-x86 qemu-system-arm ca-certificates rsync file perl dwarves linux-tools-common && mkdir /arm /inputs
RUN sed -i '/^Types:/a Architectures: amd64' /etc/apt/sources.list.d/ubuntu.sources && dpkg --add-architecture arm64 && echo 'deb [arch=arm64] http://ports.ubuntu.com/ubuntu-ports resolute main universe' >/etc/apt/sources.list.d/arm.list && apt-get update && cd /arm && apt-get download libssl-dev:arm64 libssl3t64:arm64 libzstd1:arm64 zlib1g:arm64 busybox-static:arm64 && for f in *.deb; do dpkg-deb -x "$f" .; done
RUN apt-get install -y --no-install-recommends gawk && command -v gawk
