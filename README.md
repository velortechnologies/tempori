# Velor Tempori X

<img src="logo.png" width="100" alt="Velor Tempori X" />

Tempori X is a systemd-based real-time Linux distribution for industrial
controllers and robotics. It combines Ubuntu 26.04 LTS with a PREEMPT_RT
kernel and tools for dedicating CPU cores to time-critical work.

You can extend the system at any time by installing packages and services
from the standard Ubuntu repositories with APT.

## Fast boot

On an Intel Core i5-12500T with NVMe storage, Tempori X reached
`multi-user.target` in **3.77 seconds** from kernel start: 1.254 s in the
kernel and 2.511 s in userspace. Including firmware and the bootloader,
`systemd-analyze` reported **19.0 seconds** in total.

## CPU isolation out of the box

The [Velor Tempori Interface](vti/README.md) (VTI) is included. You choose
which CPUs to isolate. On a GRUB system, run `sudo vti cpu isolate 4-7 --full`
to reserve CPUs 4–7, then reboot and check `vti cpu list`.

On the same machine, two FIFO threads on isolated CPUs exchanged messages
with **0.76 µs mean one-way latency** across 2.5 million transfers.
The highest observed latency was 105.8 µs. CPU, memory and network stress
ran on CPUs 0–3. Both measurements used kernel `7.0.14-48-tempori-rt1`;
they are hardware-specific results, not timing guarantees.

## Download Tempori X 0.1

- [amd64 ISO](https://pub.velor.is/tempori/x/0.1/tempori-x-0.1-amd64.iso) · BIOS and UEFI · [Checksums](https://pub.velor.is/tempori/x/0.1/SHA256SUMS) · [Signature](https://pub.velor.is/tempori/x/0.1/SHA256SUMS.sig) · [Secure Boot](docs/secure-boot.md)
- [ARM64 UEFI ISO build](docs/build.md#arm64-uefi-netinstallrescue-iso) · PREEMPT_RT · experimental
- [Raspberry Pi 4 image](https://pub.velor.is/tempori/x/0.1/arm64/tempori-x-0.1-arm64-pi4.img.zst) · ARM64 preview · [Setup](ci/pi/README.md) · [Checksums](https://pub.velor.is/tempori/x/0.1/arm64/SHA256SUMS) · [Signature](https://pub.velor.is/tempori/x/0.1/arm64/SHA256SUMS.sig)

Netinstall needs Internet access. The amd64 ISO also includes an offline
rescue shell: run `tempori-rescue` at the installer prompt.

[Build and test](docs/build.md) · [Kernel profiles](x/README.md) · [Raspberry Pi Imager catalogue](https://pub.velor.is/imager.json)
