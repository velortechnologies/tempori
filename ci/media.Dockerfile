FROM ubuntu:26.04
ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update -qq && apt-get install -y --no-install-recommends debootstrap grub-pc-bin grub-efi-amd64-bin xorriso mtools gpg curl ca-certificates zstd cpio kmod dosfstools e2fsprogs util-linux fdisk netplan.io udev openssh-client openssl tar xz-utils
