mod size;
use anyhow::{ensure, Context, Result};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    fs,
    io::{self, Write},
    path::Path,
    process::Command,
};
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Disk {
    device: String,
    wipe: bool,
    root_size: Option<String>,
}
#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Root {
    password: Option<String>,
    password_hash: Option<String>,
    #[serde(default)]
    authorized_keys: Vec<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    version: u32,
    disk: Disk,
    root: Root,
    hostname: Option<String>,
    timezone: Option<String>,
    network: Option<Value>,
    image: Option<String>,
    #[serde(default)]
    packages: Vec<String>,
    #[serde(default)]
    reboot: bool,
}
fn run(c: &mut Command) -> Result<()> {
    let status = c.status().context("running installer helper")?;
    ensure!(status.success(), "{:?} failed: {}", c.get_program(), status);
    Ok(())
}
fn ask(prompt: &str) -> Result<String> {
    print!("  \x1b[36m›\x1b[0m {prompt}");
    io::stdout().flush()?;
    let mut s = String::new();
    ensure!(io::stdin().read_line(&mut s)? > 0, "end of input");
    Ok(s.trim_end_matches(['\n', '\r']).to_owned())
}
fn fetch(url: &str, out: &str, limit: u64) -> Result<()> {
    if let Some(path) = url.strip_prefix("file:///") {
        let src = format!("/{path}");
        let meta = fs::metadata(&src)?;
        ensure!(meta.is_file() && meta.len() <= limit, "invalid input file");
        if src != out {
            fs::copy(src, out)?;
        }
    } else {
        ensure!(url.starts_with("https://"), "expected https:// or file:///");
        run(Command::new("curl").args([
            "-q",
            "--proto",
            "=https",
            "-fsS",
            "--connect-timeout",
            "10",
            "--max-time",
            "300",
            "--max-filesize",
            &limit.to_string(),
            "-o",
            out,
            "--",
            url,
        ]))?;
    }
    Ok(())
}
fn disks(show: bool) -> Result<Vec<String>> {
    let mut result = vec![];
    for entry in fs::read_dir("/sys/block")? {
        let p = entry?.path();
        let name = p.file_name().unwrap().to_string_lossy();
        if !["sd", "vd", "xvd", "nvme", "mmcblk"]
            .iter()
            .any(|prefix| name.starts_with(prefix))
            || name.contains("boot")
            || name.contains("rpmb")
        {
            continue;
        }
        let info = |n: &str| {
            fs::read_to_string(p.join(n))
                .unwrap_or_default()
                .trim()
                .to_owned()
        };
        let sectors = info("size").parse::<u64>().unwrap_or_default();
        if sectors < 8388608 || info("ro") != "0" {
            continue;
        }
        let dev = format!("/dev/{name}");
        let mounts = Command::new("lsblk")
            .args(["-nr", "-o", "MOUNTPOINTS", &dev])
            .output()?;
        if !mounts.status.success() || !mounts.stdout.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        if fs::read_dir(p.join("holders"))?.next().is_some() {
            continue;
        }
        result.push(dev.clone());
        if !show {
            continue;
        }
        println!(
            "  \x1b[36m[{}]\x1b[0m  {:<16} {:>6.1} GiB   {} {}",
            result.len(),
            dev,
            sectors as f64 / 2097152.,
            info("device/model"),
            info("device/serial")
        );
    }
    Ok(result)
}
fn manual(list: &[String]) -> Result<Manifest> {
    println!();
    let n = ask("Target disk number: ")?.parse::<usize>()?;
    ensure!((1..=list.len()).contains(&n), "invalid selection");
    let max = size::maximum(&list[n - 1])?;
    let root_size = loop {
        let input = ask(&format!("Rootfs size (MiB or G, max {max} MiB) [all]: "))?;
        match size::parse(&input, max) {
            Ok(_) => break Some(input),
            Err(e) => println!("  {e}"),
        }
    };
    let h = ask("Hostname [tempori]: ")?;
    let secret = |prompt: &str| -> Result<String> {
        run(Command::new("stty").arg("-echo"))?;
        let answer = ask(prompt);
        run(Command::new("stty").arg("echo"))?;
        println!();
        answer
    };
    let password = loop {
        let first = secret("Root password: ")?;
        if first.is_empty() {
            println!("  \x1b[33mPassword cannot be empty. Try again.\x1b[0m");
            continue;
        }
        if first.contains(['\n', '\r', '\0', ':']) {
            println!("  \x1b[33mInvalid password character. Try again.\x1b[0m");
            continue;
        }
        if secret("Repeat password: ")? == first {
            break first;
        }
        println!("  \x1b[33mPasswords do not match. Try again.\x1b[0m");
    };
    Ok(Manifest {
        version: 1,
        disk: Disk {
            device: list[n - 1].clone(),
            wipe: true,
            root_size,
        },
        root: Root {
            password: Some(password),
            ..Default::default()
        },
        hostname: (!h.is_empty()).then_some(h),
        timezone: None,
        network: None,
        image: None,
        packages: vec![],
        reboot: false,
    })
}
fn main() -> Result<()> {
    ensure!(
        Path::new("/etc/tempori-installer").exists(),
        "run in Tempori installer initramfs"
    );
    unsafe {
        libc::umask(0o077);
    }
    println!("\n  \x1b[1;36m◇  VELOR\x1b[0m   Tempori X Edition     \x1b[2mInstaller 0.1\x1b[0m");
    println!("  \x1b[2m──────────────────────────────────────────────\x1b[0m\n  Available disks\n");
    let list = disks(true)?;
    ensure!(!list.is_empty(), "no unused writable disk >=4 GiB");
    let args: Vec<_> = std::env::args().skip(1).collect();
    let auto = !args.is_empty();
    let m: Manifest = if auto {
        ensure!(
            args.len() == 2 && args[0] == "--manifest",
            "usage: tempori-install [--manifest URL]"
        );
        fetch(&args[1], "/run/input.json", 1048576)?;
        let data = fs::read("/run/input.json")?;
        fs::remove_file("/run/input.json")?;
        serde_json::from_slice(&data)
            .map_err(|_| anyhow::anyhow!("invalid manifest (check fields and types)"))?
    } else {
        manual(&list)?
    };
    ensure!(
        m.version == 1 && m.disk.wipe,
        "version 1 and wipe:true required"
    );
    let disk = fs::canonicalize(&m.disk.device)?;
    let d = disk.to_str().context("invalid device")?;
    ensure!(list.iter().any(|s| s == d), "not an eligible disk");
    let amount = size::parse(m.disk.root_size.as_deref().unwrap_or(""), size::maximum(d)?)?;
    let label = amount.map_or_else(|| "all remaining space".to_string(), |n| format!("{n} MiB"));
    let host = m.hostname.as_deref().unwrap_or("tempori");
    ensure!(
        !host.is_empty()
            && host.len() <= 63
            && !host.starts_with('-')
            && !host.ends_with('-')
            && host.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-'),
        "invalid hostname"
    );
    let tz = m.timezone.as_deref().unwrap_or("UTC");
    ensure!(
        !tz.starts_with('/')
            && !tz.contains("..")
            && Path::new("/usr/share/zoneinfo").join(tz).is_file(),
        "invalid timezone"
    );
    let hashed = m.root.password_hash.is_some();
    ensure!(
        !(hashed && m.root.password.is_some()),
        "choose one password format"
    );
    let pass = m.root.password.or(m.root.password_hash);
    if let Some(p) = &pass {
        ensure!(
            !p.is_empty() && !p.contains(['\n', '\r', '\0', ':']),
            "invalid password"
        );
        if hashed {
            ensure!(
                (p.starts_with("$6$") || p.starts_with("$y$")) && p.len() > 50,
                "expected SHA512-crypt or yescrypt"
            );
        }
    }
    let mut keys = String::new();
    for key in m.root.authorized_keys {
        let k = if key.starts_with("https://") {
            fetch(&key, "/run/key", 65536)?;
            fs::read_to_string("/run/key")?
        } else {
            key
        };
        for line in k.lines().map(str::trim).filter(|s| !s.is_empty()) {
            ensure!(
                line.starts_with("ssh-") || line.starts_with("ecdsa-") || line.starts_with("sk-"),
                "expected public key"
            );
            fs::write("/run/pub", format!("{line}\n"))?;
            run(Command::new("ssh-keygen")
                .args(["-l", "-f", "/run/pub"])
                .stdout(std::process::Stdio::null()))?;
            keys.push_str(line);
            keys.push('\n');
        }
    }
    ensure!(pass.is_some() || !keys.is_empty(), "no root credentials");
    fs::write("/run/keys", keys)?;
    for p in &m.packages {
        ensure!(
            p.starts_with(|c: char| c.is_ascii_alphanumeric())
                && p.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b".+-".contains(&c))
                && !p.ends_with('-'),
            "invalid package name"
        );
    }
    let net = m
        .network
        .unwrap_or_else(|| json!({"wired":{"match":{"name":"e*"},"dhcp4":true,"optional":true}}));
    ensure!(net.is_object(), "network must map interfaces");
    fs::create_dir_all("/run/check/etc/netplan")?;
    fs::write(
        "/run/check/etc/netplan/01-tempori.yaml",
        serde_json::to_string_pretty(
            &json!({"network":{"version":2,"renderer":"networkd","ethernets":net}}),
        )?,
    )?;
    fs::write(
        "/run/check/etc/netplan/99-check.yaml",
        "network: {version: 2, ethernets: {tcheck0: {dhcp4: true}}}",
    )?;
    run(Command::new("/usr/libexec/netplan/generate")
        .args(["--root-dir=/run/check", "--mapping=tcheck0"])
        .stdout(std::process::Stdio::null()))?;
    let mut image = "/rootfs.tar.zst";
    if let Some(url) = m.image {
        image = "/run/image";
        fetch(&url, image, 2147483648)?;
        fetch(&format!("{url}.sig"), "/run/image.sig", 8192)?;
    }
    println!("\n  \x1b[36m·\x1b[0m Checking image signature …");
    run(Command::new("openssl")
        .stdout(std::process::Stdio::null())
        .args([
            "dgst",
            "-sha256",
            "-verify",
            "/etc/image.pub",
            "-signature",
            &format!("{image}.sig"),
            image,
        ]))?;
    println!("  \x1b[36m✓\x1b[0m Signature verified\n\n  {host}   ·   {d}   ·   ext4   ·   {tz}\n  Rootfs: {label}\n");
    if !auto {
        println!("  \x1b[1;33m!  ERASE ALL DATA on {d}\x1b[0m");
        loop {
            match ask("Type YES to install, Enter to abort: ")?.as_str() {
                "YES" => break,
                "" => {
                    println!("  Installation cancelled. Disk unchanged.");
                    return Ok(());
                }
                _ => continue,
            }
        }
    }
    ensure!(
        fs::canonicalize(&m.disk.device)? == disk && disks(false)?.iter().any(|s| s == d),
        "disk changed"
    );
    let mut child = Command::new("/install-disk")
        .args([d, host, tz, image, if hashed { "hash" } else { "plain" }])
        .arg(amount.map(|n| n.to_string()).unwrap_or_default())
        .args(m.packages)
        .stdin(std::process::Stdio::piped())
        .spawn()?;
    if let Some(password) = pass {
        writeln!(child.stdin.take().unwrap(), "root:{password}")?;
    }
    drop(child.stdin.take());
    ensure!(
        child.wait()?.success(),
        "installation failed; see /run/install.log"
    );
    println!("\n  \x1b[1;36m✓  TEMPORI INSTALL COMPLETE\x1b[0m\n  Boot from {d}  ·  {host}\n");
    if m.reboot {
        run(Command::new("reboot").arg("-f"))?;
    }
    Ok(())
}
