//! Run the selected, trusted local examples from this version of RGB.
use crate::{app, tools};
use std::{env, fs, path::Path, process::Command};

fn checkout() -> tools::Result<Command> {
    let manifest = fs::read_to_string("Cargo.toml").unwrap_or_default();
    let pin = format!("version = \"{}\"", env!("CARGO_PKG_VERSION"));
    if !manifest.contains("[workspace.package]")
        || !manifest.lines().any(|s| s == pin)
        || !Path::new("examples/agent/app.rgb").is_file()
        || !Path::new("examples/bench/app.rgb").is_file()
    {
        return Err(format!("Run this from the root of a trusted RGB {} checkout.", env!("CARGO_PKG_VERSION")));
    }
    app::doctor(true)?;
    let mut sh = Command::new("sh");
    sh.env("RGB_CLI", env::current_exe().map_err(|e| e.to_string())?).env_remove("RGB_PARTS").env("PYTHONDONTWRITEBYTECODE", "1");
    for (key, path) in [("RGB_BLOOD", tools::blood()?.0), ("RGB_GOOSE", tools::goose()?.0)] {
        // A bare executable is resolved by PATH. Resolve relative overrides before changing directories.
        if path.components().count() > 1 {
            sh.env(key, fs::canonicalize(path).map_err(|e| e.to_string())?);
        }
    }
    Ok(sh)
}

pub fn bench() -> tools::Result<()> {
    tools::run(checkout()?.arg("examples/bench/run.sh"))
}

pub fn demo(args: &[&str]) -> tools::Result<()> {
    let (which, rest) = match args {
        [name @ ("agent" | "accelerate" | "migrate" | "all"), rest @ ..] => (*name, rest),
        _ => ("all", args),
    };
    let repeats = match rest {
        [] => 1,
        ["--repeat", n] => n.parse::<u8>().ok().filter(|n| (1..=100).contains(n)).ok_or("Use --repeat 1 to 100.")?,
        _ => return Err("Use rgb demo [all|agent|accelerate|migrate] [--repeat 1..100].".into()),
    };
    tools::run(checkout()?.args(["examples/demo.sh", which, &repeats.to_string()]))
}
