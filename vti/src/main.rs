use anyhow::{ensure, Context, Result};
use clap::{Args, Parser, Subcommand};
use prettytable::{format::FormatBuilder, row, Table};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{self, IsTerminal},
};
mod grub;
mod isolation;

#[derive(Parser)]
#[command(version, about = "Velor Tempori Interface")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}
#[derive(Subcommand)]
enum Command {
    /// Inspect or configure logical CPUs
    Cpu {
        #[command(subcommand)]
        action: Cpu,
    },
}
#[derive(Subcommand)]
enum Cpu {
    /// Show active scheduler isolation and physical topology
    List,
    /// Set boot-time isolation (e.g. 2,4-7,9)
    Isolate {
        cpus: String,
        /// Print only kernel arguments; do not read or update GRUB
        #[arg(long)]
        generate_only: bool,
        #[command(flatten)]
        options: Options,
    },
    /// Remove the Tempori isolation profile
    Reset,
    /// Complete boot CPU isolation from the running kernel command line
    Reconcile,
}
#[derive(Args, Default)]
struct Options {
    /// Enable all three options below
    #[arg(long)]
    full: bool,
    /// Ask the kernel to avoid isolated CPUs for managed IRQs
    #[arg(long)]
    managed_irq: bool,
    /// Default IRQ affinity to the shared CPUs
    #[arg(long)]
    irqaffinity: bool,
    /// Offload RCU callbacks for isolated CPUs
    #[arg(long)]
    rcu_nocbs: bool,
}

type Mask = BTreeSet<u16>;
fn parse(s: &str) -> Result<Mask> {
    fn id(s: &str) -> Result<u16> {
        ensure!(
            s.bytes().all(|b| b.is_ascii_digit()),
            "invalid CPU ID: {s:?}"
        );
        s.parse().context("missing or out-of-range CPU ID")
    }
    let mut mask = Mask::new();
    for part in s.split(',') {
        let (a, b) = part.split_once('-').unwrap_or((part, part));
        let (a, b) = (id(a)?, id(b)?);
        ensure!(a <= b, "reversed CPU range: {part}");
        mask.extend(a..=b);
    }
    Ok(mask)
}
fn ranges(mask: &Mask) -> String {
    let mut parts = Vec::new();
    let mut it = mask.iter().copied().peekable();
    while let Some(a) = it.next() {
        let mut b = a;
        while it.next_if(|&n| n - b == 1).is_some() {
            b += 1;
        }
        parts.push(if a == b {
            a.to_string()
        } else {
            format!("{a}-{b}")
        });
    }
    parts.join(",")
}
fn validate(set: &Mask, online: &Mask) -> Result<()> {
    if let Some(cpu) = set.difference(online).next() {
        anyhow::bail!("CPU {cpu} is not online")
    }
    ensure!(
        set != online,
        "cannot isolate all online CPUs; leave at least one shared CPU"
    );
    Ok(())
}
fn cmdline(input: &str, online: &Mask, opts: &Options) -> Result<String> {
    let set = parse(input)?;
    validate(&set, online)?;
    let shared = online - &set;
    let ids = ranges(&set);
    let flags = if opts.full || opts.managed_irq {
        "domain,managed_irq,"
    } else {
        ""
    };
    let mut args = format!("isolcpus={flags}{ids}");
    if opts.full || opts.irqaffinity {
        args += &format!(" irqaffinity={}", ranges(&shared));
    }
    if opts.full || opts.rcu_nocbs {
        args += &format!(" rcu_nocbs={ids}");
    }
    if set.contains(&0) {
        args.push(' ');
        args.push_str(isolation::MARK);
    }
    Ok(args)
}
fn sys(path: &str) -> Result<String> {
    Ok(
        fs::read_to_string(format!("/sys/devices/system/cpu/{path}"))
            .with_context(|| format!("reading CPU {path}"))?
            .trim()
            .to_owned(),
    )
}
fn cpu_models(info: &str) -> BTreeMap<u16, &str> {
    let mut models = BTreeMap::new();
    let mut id = None;
    for line in info.lines() {
        if line.trim().is_empty() {
            id = None;
        }
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        match key.trim() {
            "processor" => id = value.trim().parse().ok(),
            "model name" if !value.trim().is_empty() => {
                if let Some(cpu) = id {
                    models.insert(cpu, value.trim());
                }
            }
            _ => {}
        }
    }
    models
}

fn dt_model(compatible: &str) -> Option<String> {
    let name = compatible.split('\0').next()?.trim();
    if let Some(suffix) = name.strip_prefix("arm,cortex-") {
        return Some(format!("Cortex-{}", suffix.to_ascii_uppercase()));
    }
    (!name.is_empty()).then(|| name.to_owned())
}

fn list(online: &Mask) -> Result<()> {
    let isolated = isolation::active()?;
    let info = fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
    let models = cpu_models(&info);
    let mut t = Table::new();
    t.set_format(FormatBuilder::new().padding(0, 2).build());
    t.add_row(row!["cpu", "model", "socket", "core", "siblings", "status"]);
    for cpu in online {
        let model = sys(&format!("cpu{cpu}/of_node/compatible"))
            .ok()
            .and_then(|s| dt_model(&s))
            .unwrap_or_else(|| models.get(cpu).copied().unwrap_or("-").to_owned());
        let field = |name: &str| sys(&format!("cpu{cpu}/topology/{name}"));
        let status = if isolated.contains(cpu) {
            "isolated"
        } else {
            "shared"
        };
        t.add_row(row![
            cpu,
            model,
            field("physical_package_id")?,
            field("core_id")?,
            field("thread_siblings_list")?,
            status
        ]);
    }
    let color = io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none();
    let table = t.to_string();
    let width = table
        .lines()
        .map(|l| l.trim_end().len())
        .max()
        .unwrap_or_default();
    let mut lines = table.lines().map(str::trim_end);
    let header = lines.next().unwrap();
    let rule = "-".repeat(width);
    if color {
        println!("\x1b[34m{header}\x1b[0m\n\x1b[90m{rule}\x1b[0m")
    } else {
        println!("{header}\n{rule}")
    }
    for line in lines {
        println!("{line}")
    }
    Ok(())
}
fn main() -> Result<()> {
    let cli = Cli::parse();
    let Command::Cpu { action } = cli.command;
    let online = parse(&sys("online")?)?;
    match action {
        Cpu::List => list(&online),
        Cpu::Isolate {
            cpus,
            options,
            generate_only,
        } => {
            let args = cmdline(&cpus, &online, &options)?;
            if generate_only {
                println!("{args}");
                Ok(())
            } else {
                grub::apply(&args)
            }
        }
        Cpu::Reconcile => isolation::reconcile(&online),
        Cpu::Reset => grub::apply(""),
    }
}
#[cfg(test)]
mod tests;
