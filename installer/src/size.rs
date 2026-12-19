use anyhow::{ensure, Context, Result};
use std::fs;

pub fn maximum(device: &str) -> Result<u64> {
    let name = device.strip_prefix("/dev/").context("expected disk path")?;
    let sectors = fs::read_to_string(format!("/sys/block/{name}/size"))?
        .trim()
        .parse::<u64>()?;
    // sysfs reports 512-byte sectors. Reserve 1 MiB alignment, BIOS, ESP and GPT tail.
    Ok((sectors / 2048).saturating_sub(515))
}
pub fn parse(input: &str, max: u64) -> Result<Option<u64>> {
    let s = input.trim();
    if s.is_empty() {
        return Ok(None);
    }
    let end = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
    let factor = match s[end..].trim().to_ascii_uppercase().as_str() {
        "" | "M" | "MB" | "MIB" => 1,
        "G" | "GB" | "GIB" => 1024,
        _ => anyhow::bail!("Use M, MB, G or GB"),
    };
    let n = s[..end]
        .parse::<u64>()
        .ok()
        .and_then(|v| v.checked_mul(factor))
        .context("Enter a whole number")?;
    ensure!(
        (1024..=max).contains(&n),
        "Choose 1024 to {max} MiB or press Enter for all"
    );
    Ok(Some(n))
}
#[test]
fn formats() {
    assert_eq!(parse("", 7677).unwrap(), None);
    for s in [
        "4096", "4096M", "4096m", "4096MB", "4096mb", "4g", "4G", "4GB", "4gb", "4 Gb",
    ] {
        assert_eq!(parse(s, 7677).unwrap(), Some(4096))
    }
    for s in [
        "0",
        "-1",
        "1M",
        "4.1G",
        "8G",
        "4TB",
        "G",
        "18446744073709551615G",
    ] {
        assert!(parse(s, 7677).is_err())
    }
}
