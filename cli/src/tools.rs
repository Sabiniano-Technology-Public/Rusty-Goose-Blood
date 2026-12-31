//! Finds the compilers and runs them.
use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

/// The versions that this version of the framework was tested with. Both languages still change often.
pub const BLOOD: &str = "0.0.28";
pub const GOOSE: &str = "v2026.8";
pub const DORA: &str = "1.2.0";
/// Of Dora's archive for Linux on x86-64.
pub const DORA_SHA256: &str = "ba28decf95f0de9d0d242e1e3630e499afc6b59c1c31f00343b94240a7a60fb6";
/// Installs exactly these versions.
pub const SETUP: &str = include_str!("setup.sh");

pub type Result<T> = std::result::Result<T, String>;

fn home(rest: &str) -> PathBuf {
    PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(rest)
}

fn first_line(program: &Path, arg: &str) -> Option<String> {
    let out = Command::new(program).arg(arg).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).lines().next()?.to_string())
}

/// The program and its version. Other tools are called goose, too, so the version decides whether it is the right one.
fn find(name: &str, variable: &str, usual: &str, version: impl Fn(&Path) -> Option<String>) -> Result<(PathBuf, String)> {
    if let Some(path) = env::var_os(variable).map(PathBuf::from) {
        return match version(&path) {
            Some(v) => Ok((path, v)),
            None => Err(format!("{variable} is {}, which isn't the {name} compiler.", path.display())),
        };
    }
    for path in [home(usual), name.into()] {
        if let Some(v) = version(&path) {
            return Ok((path, v));
        }
    }
    Err(format!("The {name} compiler isn't there. `rgb setup` installs it, or set {variable} to its path."))
}

pub fn blood() -> Result<(PathBuf, String)> {
    find("blood", "RGB_BLOOD", ".blood/bin/blood", |p| {
        first_line(p, "--version")?.strip_prefix("blood ")?.split_whitespace().next().map(String::from)
    })
}

pub fn goose() -> Result<(PathBuf, String)> {
    find("goose", "RGB_GOOSE", ".rgb/goose/build/goose", |p| {
        // "goose v2026.8 (runtime 1e2d8f3cff4f)". The Goose agent and the Goose migration tool answer differently.
        let line = first_line(p, "version")?;
        line.contains("(runtime ").then(|| line.split_whitespace().nth(1).map(String::from))?
    })
}

/// Runs a command that shows its own output.
pub fn run(command: &mut Command) -> Result<()> {
    let name = Path::new(command.get_program()).file_name().unwrap_or_default().to_string_lossy().into_owned();
    match command.status() {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(format!("{name} failed ({status}).")),
        Err(e) => Err(format!("{name} can't start: {e}")),
    }
}

/// Writes a file as a whole, with its folders.
pub fn write(path: &Path, text: &str) -> Result<()> {
    let put = || {
        fs::create_dir_all(path.parent().unwrap_or(Path::new(".")))?;
        fs::write(path, text)
    };
    put().map_err(|e: io::Error| format!("{} can't be written: {e}", path.display()))
}
