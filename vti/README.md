# vti · Velor Tempori Interface

Build with `cargo build --release --locked`. Run `cargo test --release --locked`.

    vti cpu list
    vti cpu isolate 2,4-7
    vti cpu isolate 4-11 --full
    vti cpu reset

List reads active scheduler isolation from sysfs and cgroup v2, not pending settings.
Model is per CPU, from Device Tree or /proc/cpuinfo, or - if unknown.
Use socket + core to identify physical cores; siblings are logical CPU IDs.
Piped output is automatically uncolored.

As root, isolate replaces the whole profile; reset removes it. Neither
reboots. Leave at least one online CPU shared. The default is isolcpus
(domain); --full combines all three independent flags:

* --managed-irq: add domain,managed_irq (best effort).
* --irqaffinity: default IRQ mask = online CPUs minus the isolated set.
* --rcu-nocbs: offload callbacks for the isolated set.

For 4-11 on a 12-thread system the full profile is:

    isolcpus=domain,managed_irq,4-11 irqaffinity=0-3 rcu_nocbs=4-11

Only /etc/default/grub.d/90-cpu-isolation.cfg is managed. Conflicting
options in other GRUB files must be resolved separately. The generated
Linux entries are checked before replacing /boot/grub/grub.cfg.
After a manual reboot check /proc/cmdline and vti cpu list.

## extlinux and custom bootloaders

    vti cpu isolate 4-7 --full --generate-only

Run on the target as an ordinary user. This validates against online CPUs
and prints only the isolation arguments to stdout, without accessing GRUB
or writing files. Merge them into the existing APPEND line, replacing
previous isolation options and preserving unrelated arguments.

## Debian packages

Tempori Netinstall fetches velor-vti from the signed Velor APT repository.
On an existing system with Velor APT enabled use `apt install velor-vti`.
Installing the package does not change CPU isolation.

Run `./build-deb amd64` or `./build-deb arm64` from this directory.
Cross-builds need the matching Rust GNU target and linker (e.g.
`CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc`).
Packages are written under target/. Publish to Velor stable before
rebuilding the base image.

## CPU 0

Profiles containing CPU 0 include vti.boot_cpu=1. Keep this argument
on custom bootloaders. The Debian package supplies a systemd oneshot.
If the kernel kept CPU 0 online for housekeeping despite isolcpus, the
service creates an isolated cgroup v2 partition for the requested CPUs.
Without systemd run vti cpu reconcile as root after boot.
When this fallback is active place RT processes in the partition before
pinning them, for example:

    sudo sh -c 'echo $$ > /sys/fs/cgroup/vti-isolated/cgroup.procs; exec taskset -c 0 /path/to/app'

Check systemctl status vti-boot-cpu and vti cpu list. This fallback
controls scheduler placement, not local timers or IRQ routing. Check IRQ
effective affinity separately. Removing the profile takes effect at reboot.

## Migration from vti and vtrt

From 0.1.4 the Debian package is velor-vti. Run apt update and then
apt install velor-vti once to replace the old vti package. The command
and systemd service names are unchanged.

The build emits velor-vti and a transitional vtrt package for each architecture.
Only velor-vti is published. Install velor-vti and migrate scripts before removing
legacy vtrt; the transitional package is for local compatibility only. The service and GRUB parser
also accept vtrt.boot_cpu=1. A running legacy partition remains in place
until reboot; update explicit cgroup paths in local scripts to vti-isolated.

On systems where systemd drops the cpuset controller during daemon-reload,
check vti cpu list after reloading. Run vti cpu reconcile as root if the
boot CPU has rejoined the shared set. Verify before starting RT jobs.
