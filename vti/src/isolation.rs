use super::{parse, ranges, sys, Mask};
use anyhow::{ensure, Context, Result};
use std::{fs, io::ErrorKind, path::Path};

const ROOT: &str = "/sys/fs/cgroup";
pub const MARK: &str = "vti.boot_cpu=1";

fn mask(value: &str) -> Result<Mask> {
    if value.trim().is_empty() {
        Ok(Mask::new())
    } else {
        parse(value.trim())
    }
}

pub fn active() -> Result<Mask> {
    let mut cpus = mask(&sys("isolated")?)?;
    match fs::read_to_string(Path::new(ROOT).join("cpuset.cpus.isolated")) {
        Ok(s) => cpus.extend(mask(&s)?),
        Err(e) if e.kind() == ErrorKind::NotFound => (),
        Err(e) => return Err(e.into()),
    }
    Ok(cpus)
}

fn requested(cmd: &str, online: &Mask) -> Result<Mask> {
    let mut items = cmd
        .split_ascii_whitespace()
        .take_while(|s| *s != "--")
        .filter_map(|s| s.strip_prefix("isolcpus="));
    let raw = items.next().context("missing isolcpus")?;
    ensure!(items.next().is_none(), "multiple isolcpus arguments");
    let cpus = parse(raw.strip_prefix("domain,managed_irq,").unwrap_or(raw))?;
    super::validate(&cpus, online)?;
    ensure!(cpus.contains(&0), "CPU 0 not requested");
    Ok(cpus)
}

pub fn reconcile(online: &Mask) -> Result<()> {
    let cpus = requested(&fs::read_to_string("/proc/cmdline")?, online)?;
    let missing = &cpus - &active()?;
    if missing.is_empty() {
        return Ok(());
    }
    ensure!(
        missing == Mask::from([0]),
        "kernel did not isolate CPUs: {}",
        ranges(&missing)
    );
    let root = Path::new(ROOT);
    let control = root.join("cgroup.subtree_control");
    if !fs::read_to_string(&control)?
        .split_whitespace()
        .any(|s| s == "cpuset")
    {
        fs::write(&control, "+cpuset")?;
    }
    let available = || mask(&fs::read_to_string(root.join("cpuset.cpus.effective"))?);
    let before = available()?;
    ensure!(
        cpus.is_subset(&before) && cpus != before,
        "conflicting cpuset or no shared CPU left"
    );
    let group = root.join("vti-isolated");
    fs::create_dir(&group).context("cannot create dedicated vti-isolated partition")?;
    let result = (|| -> Result<()> {
        fs::write(group.join("cpuset.cpus"), ranges(&cpus))?;
        fs::write(group.join("cpuset.cpus.partition"), "isolated")?;
        let state = fs::read_to_string(group.join("cpuset.cpus.partition"))?;
        ensure!(state.trim() == "isolated", "partition: {state}");
        ensure!(
            available()? == &before - &cpus && cpus.is_subset(&active()?),
            "CPU isolation verification failed"
        );
        Ok(())
    })();
    if result.is_err() {
        fs::remove_dir(&group).context("cannot roll back vti-isolated")?;
    }
    result
}

#[test]
fn boot_cpu_profiles() {
    let online = parse("0-5").unwrap();
    for bad in [
        "isolcpus=0-5",
        "isolcpus=0-4,5",
        "isolcpus=0,6",
        "isolcpus=1-4",
        "isolcpus=0 isolcpus=2",
        "-- isolcpus=0",
    ] {
        assert!(requested(bad, &online).is_err());
    }
    assert_eq!(
        requested("isolcpus=domain,managed_irq,0-4 irqaffinity=5", &online).unwrap(),
        parse("0-4").unwrap()
    );
}
