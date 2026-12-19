use anyhow::{ensure, Context, Result};
use std::{
    fs,
    io::{ErrorKind, Write},
    path::Path,
    process::Command,
};
use tempfile::NamedTempFile;

const DIR: &str = "/etc/default/grub.d";
const MKCONFIG: &str = "/usr/sbin/grub-mkconfig";
const BOOT: &str = "/boot/grub";
const PREFIX: &str = "GRUB_CMDLINE_LINUX=\"$GRUB_CMDLINE_LINUX ";

fn managed(arg: &str) -> bool {
    matches!(
        arg.split('=').next(),
        Some("vtrt.boot_cpu" | "vti.boot_cpu" | "isolcpus" | "irqaffinity" | "rcu_nocbs")
    )
}

// Accept only the dedicated Tempori line, including pre-vti installs.
pub(crate) fn profile(contents: &str) -> Result<&str> {
    if contents.is_empty() {
        return Ok("");
    }
    let args = contents
        .trim_end()
        .strip_prefix(PREFIX)
        .and_then(|s| s.strip_suffix('"'))
        .context("not a Tempori isolation profile")?;
    let ids = args.strip_prefix("isolcpus=").context("missing isolcpus")?;
    let ids = ids.strip_prefix("domain,managed_irq,").unwrap_or(ids);
    super::parse(ids.split(' ').next().unwrap())?;
    for arg in args.split(' ').skip(1) {
        if arg == super::isolation::MARK || arg == "vtrt.boot_cpu=1" {
            continue;
        }
        super::parse(
            arg.strip_prefix("irqaffinity=")
                .or_else(|| arg.strip_prefix("rcu_nocbs="))
                .context("unmanaged GRUB option")?,
        )?;
    }
    Ok(args)
}

pub(crate) fn verify(cfg: &str, args: &str) -> Result<()> {
    let mut found = false;
    for line in cfg.lines() {
        let mut words = line.split_ascii_whitespace();
        if !matches!(words.next(), Some("linux" | "linuxefi")) {
            continue;
        }
        found = true;
        let actual = words.take_while(|s| *s != "--").filter(|s| managed(s));
        ensure!(
            actual.eq(args.split_ascii_whitespace()),
            "unexpected CPU options in GRUB; check other GRUB settings for conflicts"
        );
    }
    ensure!(found, "no Linux boot entries found");
    Ok(())
}

fn write(path: &Path, data: &str) -> Result<()> {
    if data.is_empty() {
        fs::remove_file(path)?;
    } else {
        let mut tmp = NamedTempFile::new_in(DIR)?;
        tmp.write_all(data.as_bytes())?;
        tmp.as_file().sync_all()?;
        tmp.persist(path)?;
    }
    Ok(())
}

fn regenerate(args: &str) -> Result<()> {
    // Never replace the active menu until the generated menu passes validation.
    let tmp = NamedTempFile::new_in(BOOT)?.into_temp_path();
    let result = Command::new(MKCONFIG).arg("-o").arg(&tmp).output()?;
    ensure!(
        result.status.success(),
        "grub-mkconfig: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    verify(&fs::read_to_string(&tmp)?, args)?;
    fs::File::open(&tmp)?.sync_all()?;
    tmp.persist(Path::new(BOOT).join("grub.cfg"))?;
    Ok(())
}

fn preflight(dir: &Path, boot: &Path, mkconfig: &Path, reset: bool) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let executable = mkconfig
        .metadata()
        .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0);
    if !dir.is_dir() || !boot.is_dir() || !executable {
        if reset {
            anyhow::bail!("GRUB not detected. Remove isolation options manually from your bootloader configuration.");
        }
        anyhow::bail!("GRUB not detected. Use --generate-only for custom bootloaders.");
    }
    Ok(())
}

#[test]
fn grub_dropins_alone_are_not_enough() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    for reset in [false, true] {
        let err = preflight(dir, &dir.join("grub"), &dir.join("grub-mkconfig"), reset).unwrap_err();
        assert_eq!(err.to_string().contains("--generate-only"), !reset);
    }
    assert_eq!(dir.read_dir().unwrap().count(), 0);
}

pub fn apply(args: &str) -> Result<()> {
    preflight(
        Path::new(DIR),
        Path::new(BOOT),
        Path::new(MKCONFIG),
        args.is_empty(),
    )?;
    let dir = fs::File::open(DIR)?;
    dir.try_lock().context("cannot lock GRUB settings")?;
    let path = Path::new(DIR).join("90-cpu-isolation.cfg");
    let old = match fs::symlink_metadata(&path) {
        Ok(meta) => {
            ensure!(
                meta.is_file() && meta.len() > 0,
                "unexpected file: {}",
                path.display()
            );
            fs::read_to_string(&path)?
        }
        Err(e) if e.kind() == ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e.into()),
    };
    if profile(&old).with_context(|| format!("refusing to overwrite {}", path.display()))? == args {
        verify(&fs::read_to_string(Path::new(BOOT).join("grub.cfg"))?, args)?;
        println!("No changes.");
        return Ok(());
    }
    let new = if args.is_empty() {
        String::new()
    } else {
        format!("{PREFIX}{args}\"\n")
    };
    write(&path, &new)?;
    if let Err(e) = regenerate(args) {
        write(&path, &old)
            .with_context(|| format!("failed to restore {} after {e}", path.display()))?;
        return Err(e.context("GRUB update failed; profile restored"));
    }
    if !args.is_empty() {
        println!("{args}");
    }
    println!("GRUB updated. Reboot required to apply changes.");
    Ok(())
}
