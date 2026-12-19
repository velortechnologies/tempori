# Tempori X kernel profiles (amd64 and arm64)

Build on Ubuntu 26.04 amd64 in this directory (fresh checkout):
./prepare && ./configure && ./build && ./smoke modules
Use GCC 15, make, binutils, flex, bison, libelf-dev, libssl-dev, bc,
cpio, kmod, xz-utils, zstd, bzip2, QEMU system x86. No host install.
Save the input debs: old versions can rotate out of the Ubuntu mirrors.
Pin based on resolute-security/main as of 2026-12-11.
When upstream security changes, refresh both pins and hashes, change
the local release, use a fresh tree, review delta and retest.
Ubuntu apt upgrades do NOT update this custom kernel.

out/arch/x86/boot/bzImage, out/.config, stage/lib/modules.
Start from Ubuntu generic hardware coverage; modularize common storage,
input, USB and filesystems; no DWARF/BTF or Rust in this build.
Not a mathematically minimal config. Initramfs required for modular root
paths: include matching filesystem, storage, encryption and dependencies.
Keep firmware outside the kernel. Do not copy the build tree into images.
Only stage matching modules, omit the build symlink for runtime.
Build key under out/certs is private, ephemeral, NOT a release identity.
No Canonical packaging cert files in linux-source; additional distro trust
and revocation PEMs unset. No EFI signing. Production needs release keys,
revocation policy and boot-chain verification. Smoke enforces module
signatures at boot, not by default in .config. No physical latency claims.

Use only stage/ for the installed modules.
Ubuntu's Makefile.modinst gates actual signing on debian/scripts/sign-module,
missing from this tarball. build supplies a yes-for-all selector so that
scripts/sign-file signs every module before compression. Verify with smoke.

## Runtime tracing (amd64 and ARM64 N2+ and Raspberry Pi)

Both profiles require dynamic function tracing, event tracing, osnoise and
timerlat. Run ./tracing-config check PATH_TO_CONFIG to audit a resolved
config. These options provide tracepoints and tracers; no tracing session
is started by the build. Check current_tracer (nop) and events/enable (0)
in tracefs before using a boot as the uninstrumented baseline.

For the experimental N2+ Image and DTB only, use the same prepared Linux
source and the aarch64-linux-gnu cross toolchain. From x/ run:
    ./configure-arm64-n2 && ./build-arm64-n2
Outputs are in ../work/arm-n2-tracing/arch/arm64/boot/. Build matching
modules separately before deployment. Do not mix with older modules.

## Local kernel debs

From x/, prepare an object tree with matching modules and modules_install
stage (lib/modules/<release>). Use a fresh header destination. Example
from inside the kernel object directory, with absolute SRC and HDR paths:

    srctree="$SRC" SRCARCH=x86 CC=gcc HOSTCC=gcc "$SRC/scripts/package/install-extmod-build" "$HDR"
    cp .config "$HDR/"

Use SRCARCH=arm64 for ARM64. From x/, run ./arm64-header-tools "$HDR" "$SYSROOT"
for cross builds; SYSROOT contains ARM64 libssl-dev, libssl3t64, libzstd1
and zlib1g under usr/. Match the target distro and kernel source.
Then from x/ run one of:

    ./kernel-debs amd64 "$OBJ" "$STAGE" "$HDR" "$SIGNED_BZIMAGE" "$DEST" "$CERT_PEM"
    ./kernel-debs arm64 "$OBJ" "$STAGE" "$HDR" "$OBJ/arch/arm64/boot/Image" "$DEST"

Use the signed copy of this exact amd64 kernel; never package signing keys.
Use a new kernel release for ABI changes. Do not mix in-place upgrades with
unmanaged files of the same release. The linux-tempori meta pins image
and headers together. The ARM64 package ships the DTBs from arm64-dtbs in /usr/lib/linux-image-<release>/
amlogic and broadcom. Raspberry Pi 4 B, 5 B (both DTBs) and Zero 2 W share the N2+ Image.
Board firmware and Wi-Fi firmware are separate; selecting the kernel and DTB on separate boot media is manual.
Before publishing, test APT upgrades, boot and recovery on disposable
systems; a package build does not update the installer or the boot media.

ARM64 rt2 hardware smoke test (2026-12-19): Raspberry Pi 4 B Rev 1.5,
firmware boot with the packaged Image, upstream Pi 4 DTB with a bench-only
PL011 GPIO14/15 console override, and a RAM-only test init. CPUs 0-3 online,
sysfs realtime=1 and SCHED_FIFO succeeded. This is not an installer,
latency or Wi-Fi test. Pi 5 and Zero 2 W DTBs are build-tested only.
