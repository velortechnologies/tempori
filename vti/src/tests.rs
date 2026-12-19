use super::*;

fn generate(input: &str, flags: &str) -> Result<String> {
    let cli = Cli::try_parse_from(
        ["vti", "cpu", "isolate", input]
            .into_iter()
            .chain(flags.split_whitespace()),
    )?;
    let Command::Cpu {
        action: Cpu::Isolate { cpus, options, .. },
    } = cli.command
    else {
        unreachable!()
    };
    cmdline(&cpus, &parse("0-11")?, &options)
}

#[test]
fn normalizes() {
    for (input, expected) in [
        ("5", "5"),
        ("4-11", "4-11"),
        ("6,4,5,4,10-11,7-8", "4-8,10-11"),
        ("2-2,02,7", "2,7"),
    ] {
        assert_eq!(generate(input, "").unwrap(), format!("isolcpus={expected}"));
    }
}
#[test]
fn full() {
    for flags in [
        "--full",
        "--managed-irq --irqaffinity --rcu-nocbs",
        "--full --managed-irq",
    ] {
        assert_eq!(
            generate("4-11", flags).unwrap(),
            "isolcpus=domain,managed_irq,4-11 irqaffinity=0-3 rcu_nocbs=4-11"
        );
    }
}
#[test]
fn individual_flags() {
    assert_eq!(
        generate("2,5-7", "--irqaffinity").unwrap(),
        "isolcpus=2,5-7 irqaffinity=0-1,3-4,8-11"
    );
    assert_eq!(
        generate("3", "--managed-irq").unwrap(),
        "isolcpus=domain,managed_irq,3"
    );
    assert_eq!(
        generate("3", "--rcu-nocbs").unwrap(),
        "isolcpus=3 rcu_nocbs=3"
    );
}
#[test]
fn sparse() {
    let opts = Options {
        irqaffinity: true,
        ..Default::default()
    };
    let online = parse("0,2,6-7").unwrap();
    assert_eq!(
        cmdline("2,7", &online, &opts).unwrap(),
        "isolcpus=2,7 irqaffinity=0,6"
    );
    assert!(cmdline("1-2", &online, &opts).is_err());
}
#[test]
fn invalid() {
    for s in [
        "", "-1", "1-", "1--2", "1-2-3", "4-2", "12", "11-12", "65536", "1,,3", ",3", "1,", "1, 2",
        "1 quiet", "1;echo", "1\n", "all", "+2", "0-11", "0-10,11",
    ] {
        assert!(generate(s, "--full").is_err(), "{s:?}");
    }
}
#[test]
fn existing_profile() {
    assert_eq!(
        grub::profile("GRUB_CMDLINE_LINUX=\"$GRUB_CMDLINE_LINUX isolcpus=4-11\"\n").unwrap(),
        "isolcpus=4-11"
    );
    assert!(
        grub::profile("GRUB_CMDLINE_LINUX=\"$GRUB_CMDLINE_LINUX isolcpus=4-11 quiet\"").is_err()
    );
}
#[test]
fn generated_menu() {
    let line = "linux /vmlinuz root=UUID=a console=tty0 isolcpus=4-11 quiet";
    assert!(grub::verify(line, "isolcpus=4-11").is_ok());
    assert!(grub::verify(line, "").is_err());
    assert!(grub::verify("linux /kernel quiet", "").is_ok());
    for bad in [
        "",
        "linux /kernel -- isolcpus=4-11",
        "linux /kernel isolcpus=4-11 isolcpus=5",
        "linux /kernel isolcpus=4-11 irqaffinity=0",
        "linux /kernel isolcpus=4-11\nlinux /kernel",
    ] {
        assert!(grub::verify(bad, "isolcpus=4-11").is_err());
    }
}

#[test]
fn generate_only() {
    let cli = Cli::try_parse_from(["vti", "cpu", "isolate", "--full", "4-7", "--generate-only"])
        .unwrap();
    let Command::Cpu {
        action:
            Cpu::Isolate {
                cpus,
                options,
                generate_only: true,
            },
    } = cli.command
    else {
        panic!("expected preview mode")
    };
    assert_eq!(
        cmdline(&cpus, &parse("0-7").unwrap(), &options).unwrap(),
        "isolcpus=domain,managed_irq,4-7 irqaffinity=0-3 rcu_nocbs=4-7"
    );
    assert!(generate("0-11", "--generate-only").is_err());
}

#[test]
fn models_by_processor_id() {
    let models =
        cpu_models("processor : 7\nmodel name : AMD Ryzen\n\nprocessor: 0\nmodel name: Intel\n");
    assert_eq!(models[&7], "AMD Ryzen");
    assert_eq!(models[&0], "Intel");
    assert!(cpu_models("").is_empty());
}

#[test]
fn heterogeneous_arm_models() {
    assert_eq!(
        dt_model("arm,cortex-a53\0arm,armv8\0").unwrap(),
        "Cortex-A53"
    );
    assert_eq!(dt_model("arm,cortex-a73\0").unwrap(), "Cortex-A73");
    assert_eq!(dt_model(""), None);
}

#[test]
fn zero_and_all() {
    let args = generate("0-10", "--full").unwrap();
    assert_eq!(
        args,
        "isolcpus=domain,managed_irq,0-10 irqaffinity=11 rcu_nocbs=0-10 vti.boot_cpu=1"
    );
    assert_eq!(
        generate("0,3,5", "").unwrap(),
        "isolcpus=0,3,5 vti.boot_cpu=1"
    );
    grub::verify(&format!("linux /Image {args}"), &args).unwrap();
    for flags in ["", "--full", "--generate-only"] {
        for input in ["0-11", "11,0-10", "0-6,5-11"] {
            assert!(generate(input, flags)
                .unwrap_err()
                .to_string()
                .contains("cannot isolate all"));
        }
    }
}

#[test]
fn legacy_cpu_zero_profile() {
    let args = "isolcpus=0-4 vtrt.boot_cpu=1";
    let line = format!("GRUB_CMDLINE_LINUX=\"$GRUB_CMDLINE_LINUX {args}\"\n");
    assert_eq!(grub::profile(&line).unwrap(), args);
    let menu = format!("linux /Image {args}");
    grub::verify(&menu, args).unwrap();
    assert!(grub::verify(&menu, "isolcpus=0-4").is_err());
}
