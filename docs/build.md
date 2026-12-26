# Building and testing Tempori X

## KVM tests
Run from the repository root with access to /dev/kvm. No sudo required.

    ./tests/run
    ./tests/run --online
    ./tests/run --cold 36

Python 3.11+, qemu-system-x86, qemu-utils, cpio, openssh-client and OVMF
required. CPUs 4-8, four vCPUs, 2 GiB (3 GiB for generic installation). See work/results-*/report.json.
Tests use fresh sparse disks and synthetic credentials. Only accept exit 0
with a complete report. Both profiles need Ubuntu and Velor APT. --online adds the generic profile.

Manual KVM, persistent disks in work/ (not shared with tests):

    kvm/launch install
    # In guest: tempori-install; exit after installation
    kvm/launch boot
    kvm/launch uefi
    kvm/launch install-manifest /absolute/path/to/private-directory
    kvm/launch boot-manifest

The directory must contain manifest.json. Default work/manifest/.
The installer erases the entire selected disk, even with a smaller root.
Use the separate manifest-demo disk only for disposable installs.
Do not rerun auto-install to boot a provisioned system.

## Fresh Ubuntu 26.04 build
The amd64 installer consumes signed Velor APT, not a local kernel build.
Publish the matching linux-tempori (image + headers) and velor-vti first.
make-base keeps the boot-only kernel deb outside the target rootfs.
pack extracts the installer kernel and early drivers from work/boot-kernel.deb.
The medium contains the Ubuntu base, not an offline kernel or VTI package set.
Both profiles require working installer networking (DHCP by default), DNS
and repository access. Target netplan settings apply only after installation.
Before partitioning, APT refreshes signed indexes and downloads velor-vti,
linux-tempori (unless linux-generic or linux-image-generic is requested),
and manifest extras with dependencies into RAM. Installation then reuses
those indexes and archives with --no-download. Plan for 3 GiB RAM for linux-generic installation (firmware archives can exhaust staging at 2 GiB). Allow extra RAM for large
package lists. A failed fetch leaves the selected disk untouched.
Use x/README.md only when producing a new kernel package. Ensure the
static BusyBox from the installer prerequisites is in x/pkgs/usr/bin/.
From repository root:

    (cd installer && cargo check --locked && cargo test --release --locked && cargo build --release --locked)
    mkdir -p work
    sudo debootstrap --variant=minbase resolute work/base http://archive.ubuntu.com/ubuntu
    bash start-base
    bash pack
    ./kvm/prepare

Build tools include debootstrap, gcc, gpg, curl, openssl, zstd, cpio, kmod,
Rust, dosfstools, e2fsprogs, util-linux, netplan.io, udev and QEMU.
Use a fresh staging directory; never reuse an active chroot. Preserve the
private work/image.key securely. Boot small boot.zst with separate read-only
TEMPORI_MEDIA, not the combined archive. Preview only: x/preview/pack then
kvm/launch preview. Physical hardware and arm64 are separate qualifications.

## Rescue shell (amd64)
At the BusyBox prompt run `tempori-rescue`. It verifies the local base
signature, unpacks Ubuntu into tmpfs and opens Bash as root with the live
device, proc and sys views. No target partitions are mounted by the command.
Changes to the RAM filesystem are temporary; writes to devices are real.
Unmount any filesystems you mounted and stop your processes before exit.

The installer tries DHCP on startup. To request a lease manually in rescue:

    ip -br link
    ip link set enp0s3 up
    udhcpc -n -q -i enp0s3 -s /run/dhcp-hook
    ip route
    cat /etc/resolv.conf

Substitute the actual interface. The hook replaces the default route and
resolver list when supplied by DHCP. No network is needed for local rescue.
See installer/rescue-packages for tools included in the shared base (also
present after installation). No XFS or Btrfs tools are requested.

## Hybrid ISO (amd64)

The tempori-media job builds the ISO and SHA256SUMS. Test the actual
release image with BIOS and UEFI before signing the checksum file:

    ./tests/run --iso /path/to/tempori-x-0.1-amd64.iso

Check for a complete report, five passing cases and the expected ISO digest.
Select Serial console in GRUB for headless use.

## RCI templates

Render a job with the HTTPS clone URL of your repository. Review the
result before deploying it. Release jobs require separate signing and
publishing infrastructure. Never embed credentials in the URL.

    python3 ci/render-job tempori-kernel-check https://example.org/org/tempori.git

The kernel check uses temporary keys and does not publish packages.
Kernel releases require matching amd64 and arm64 versions. For VTI,
update Cargo.toml and Cargo.lock together. The Raspberry Pi pipeline
builds the base, tests the card image and publishes in separate jobs.

## ARM64 UEFI netinstall/rescue ISO

For AArch64 machines with standard UEFI (not the Raspberry Pi SD image).
Use an Ubuntu 26.04 build host with Rust including the
`aarch64-unknown-linux-gnu` target, gcc-aarch64-linux-gnu, curl, dpkg,
e2fsprogs, Python 3, qemu-system-arm and qemu-efi-aarch64. Run as an
ordinary user from the checkout root:

    mkdir -p work
    ARM64_DEBS=/path/to/verified/arm64/debs bash ci/arm64/build
    bash ci/arm64/check work/uefi-arm64.RUNID/out/tempori-x-0.1-arm64.iso

Replace RUNID with the suffix printed by the build. SHA256SUMS and
boot.txt accompany the ISO. Set AAVMF_DIR if firmware is not under
/usr/share/AAVMF. The test uses an emulated UEFI CD drive, selects the
PL011 serial entry and checks the live environment without a target disk.
No legacy BIOS or Secure Boot support is assumed.

The disposable build VM uses a pinned bootstrap kernel. Both media jobs
require a trusted RT4 kernel package directory (`ARM64_DEBS`, default
`/work/tempori-arm64-debs`) containing matching image, headers and
linux-tempori packages. The ISO and Pi 4 card boot PREEMPT_RT and include
these packages for installation. VTI and dependencies still need network
access. An explicit linux-generic or linux-image-generic manifest entry
selects Ubuntu generic instead on UEFI. The Pi uses the firmware partition
and boots without an initramfs. UEFI machines need standard firmware;
use PL011 for ttyAMA0.

On ARM64 UEFI, the installer and installed GRUB entry use `efi=runtime`
for firmware-backed clocks on machines without a separate RTC. Firmware
calls can affect worst-case RT latency. Before disabling runtime services,
verify that another clock source provides valid wall time at boot.

### USB keyboard regression check

Before release, run these checks on the final UEFI images with Python 3,
QEMU (x86 and ARM system emulators), OVMF (4M) and AAVMF installed:

    python3 ci/check-usb-hid amd64 /path/to/amd64.iso --release 7.0.14-56-tempori-rt4
    python3 ci/check-usb-hid arm64 /path/to/arm64.iso --release 7.0.14-56-tempori-rt4

Override OVMF_DIR or AAVMF_DIR for nonstandard firmware locations.
The VM has no target disk or network. The serial console starts a probe
that checks the running kernel release and realtime flag, then reads
KEY_A press and release events from a USB keyboard on an xHCI controller.
A working serial or PS/2 console alone is not a pass.
