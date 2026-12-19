Tempori X 0.1 ARM64 | Raspberry Pi 4 Model B | Netinstall preview
Use Raspberry Pi Imager, Use custom, and a spare microSD (8 GB or larger).
After writing, remount TEMPBOOT. Copy your public OpenSSH key as
authorized_keys (no extension) to the top level of TEMPBOOT. No private keys.
The Imager customisation wizard is not used. No default password.
Connect Ethernet with DHCP, DNS and Internet access and power up. Find
the IP in the DHCP leases. Log in using ssh root@IP with your matching key.
Check systemctl status tempori-netinstall and journalctl -u tempori-netinstall.
If offline, reconnect and run systemctl restart tempori-netinstall.
The bootstrap kernel is rt2. Kernel packages, headers and VTI come from APT.
After a kernel upgrade the FAT kernel and DTB require a manual update.
No automatic repartitioning; rootfs is 3 GiB. Keep a backup of your card.
For testing only. No RT latency guarantee. Wi-Fi setup not included.
