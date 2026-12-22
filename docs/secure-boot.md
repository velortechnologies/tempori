# Secure Boot

Secure Boot is not supported on ARM64 UEFI. The following steps apply to **amd64 only**.

With UEFI Secure Boot enabled, enroll the [Velor Machine Owner Key (MOK)](https://github.com/velortechnologies/tempori/blob/main/certs/velor-mok.der) **before booting the Tempori X installer**. The installer does not request enrollment automatically. Enrollment trusts EFI binaries signed with this key, not just this ISO. Only proceed if you trust Velor Technologies LLC.

On the target machine, boot Ubuntu (installed or live) in UEFI mode through its signed shim. Install `mokutil` and `curl` if needed. Download and verify the public certificate:

```sh
curl -fL https://raw.githubusercontent.com/velortechnologies/tempori/main/certs/velor-mok.der -o velor-mok.der &&
echo '806fed6be0c94ba006f0c3ed8bbe48b23b084fd9205df7765055d3f45a1e1735  velor-mok.der' | sha256sum -c -
```

Continue only if the result is `velor-mok.der: OK`. Run `sudo mokutil --test-key velor-mok.der`. If already enrolled, skip the import and boot the installer.

Otherwise, run `sudo mokutil --import velor-mok.der` and set a temporary password. Reboot through the same Ubuntu shim. At the blue MokManager screen, press a key when prompted, then choose **Enroll MOK**. Use **View key** to check the certificate (`Velor Tempori X Lab Kernel`, Velor Technologies LLC). Choose **Continue**, **Yes**, enter the temporary password and select **Reboot**.

Boot the Tempori X ISO. Enrollment is normally required only once per machine while the same key remains trusted.
