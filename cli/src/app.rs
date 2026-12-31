//! What `rgb` does with an app.
use crate::{
    r#gen,
    tools::{self, Result},
};
use rgb_contract::{Contract, Language, Part};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Child, Command},
};

pub struct App {
    root: PathBuf,
    contract: Contract,
}

const REPOSITORY: &str = "https://github.com/Sabiniano-Technology-Public/Rusty-goose-blood";
/// The app that `rgb new` writes. `hello` becomes the new app's name.
const TEMPLATE: [(&str, &str); 10] = [
    ("app.rgb", include_str!("../template/app.rgb")),
    ("Cargo.toml", include_str!("../template/Cargo.toml.txt")),
    ("README.md", include_str!("../template/README.md")),
    ("AGENTS.md", include_str!("../template/AGENTS.md")),
    (".gitignore", "/build/\n/data/\n/target/\n"),
    ("src/main.rs", include_str!("../template/src/main.rs")),
    ("rules/rules.blood", include_str!("../template/rules/rules.blood")),
    ("rules/rules_tests.blood", include_str!("../template/rules/rules_tests.blood")),
    ("crunch/crunch.goose", include_str!("../template/crunch/crunch.goose")),
    ("crunch/tests.goose", include_str!("../template/crunch/tests.goose")),
];

/// Writes a new app that already does something.
pub fn new(name: &str, runtime: Option<&str>) -> Result<()> {
    let root = PathBuf::from(name);
    let app = root.file_name().and_then(|n| n.to_str()).ok_or("The app needs a name.")?.to_string();
    Contract::read(&format!("app {app}")).map_err(|e| e.why)?;
    if root.exists() {
        return Err(format!("{name} is already there."));
    }
    let runtime = match runtime {
        Some(path) => {
            let path = fs::canonicalize(path).map_err(|e| format!("{path}: {e}"))?;
            format!("{{ path = {:?} }}", path.to_string_lossy())
        }
        // The version that belongs to this command, not whatever is newest.
        None => format!("{{ git = {REPOSITORY:?}, tag = \"v{}\" }}", env!("CARGO_PKG_VERSION")),
    };
    for (path, text) in TEMPLATE {
        tools::write(&root.join(path), &text.replace("hello", &app).replace("\"RUNTIME\"", &runtime))?;
    }
    App::at(root)?.generate(false)?;
    println!("\nNext:\n  cd {name}\n  rgb test\n  rgb run -- 12 15 11 90");
    Ok(())
}

impl App {
    /// The app that the current folder belongs to.
    pub fn here() -> Result<Self> {
        Self::at(Self::root()?)
    }

    /// The folder of the app, even if its contract can't be read.
    pub fn root() -> Result<PathBuf> {
        let start = env::current_dir().map_err(|e| e.to_string())?;
        let root = start.ancestors().find(|d| d.join("app.rgb").is_file());
        Ok(root.ok_or("There is no app.rgb here or above. `rgb new <name>` starts an app.")?.into())
    }

    fn at(root: PathBuf) -> Result<Self> {
        let text = fs::read_to_string(root.join("app.rgb")).map_err(|e| format!("app.rgb: {e}"))?;
        Ok(Self { contract: Contract::read(&text).map_err(|e| e.to_string())?, root })
    }

    /// Writes the generated files, and the first files of new parts. With `check`, it only looks whether they are current.
    pub fn generate(&self, check: bool) -> Result<()> {
        let mut old = Vec::new();
        for f in r#gen::generated(&self.contract) {
            let path = self.root.join(&f.path);
            if fs::read_to_string(&path).is_ok_and(|text| text == f.text) {
                continue;
            }
            if check {
                old.push(f.path.display().to_string());
            } else {
                tools::write(&path, &f.text)?;
                println!("wrote {}", f.path.display());
            }
        }
        if !old.is_empty() {
            return Err(format!("These files don't match app.rgb: {}. Run `rgb gen`.", old.join(", ")));
        }
        for f in r#gen::starters(&self.contract) {
            let path = self.root.join(&f.path);
            if !check && !path.exists() {
                tools::write(&path, &f.text)?;
                println!("wrote {}, which is yours to change", f.path.display());
            }
        }
        Ok(())
    }

    fn compiler(&self, part: &Part) -> Result<Command> {
        let (program, _) = match part.language {
            Language::Blood => tools::blood()?,
            Language::Goose => tools::goose()?,
        };
        let mut command = Command::new(program);
        command.current_dir(self.root.join(&part.name));
        Ok(command)
    }

    fn cargo(&self, verb: &str) -> Command {
        let mut command = Command::new(env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
        command.arg(verb).current_dir(&self.root).env("RGB_PARTS", self.parts());
        command
    }

    fn parts(&self) -> PathBuf {
        self.root.join("build/parts")
    }

    /// Checks all the code without building it.
    pub fn check(&self) -> Result<()> {
        self.generate(true)?;
        for p in &self.contract.parts {
            println!("── {}", p.name);
            let mut command = self.compiler(p)?;
            tools::run(match p.language {
                Language::Blood => command.arg("check"),
                Language::Goose => command.args(["check", "serve.goose"]),
            })?;
        }
        println!("── {}", self.contract.app);
        tools::run(&mut self.cargo("check"))
    }

    fn build_part(&self, p: &Part) -> Result<()> {
        let done = self.parts().join(&p.name);
        fs::create_dir_all(self.parts()).map_err(|e| format!("build/parts: {e}"))?;
        // Built beside and then swapped in, because a running program can't be written over.
        let fresh = self.parts().join(format!(".{}", p.name));
        let mut command = self.compiler(p)?;
        match p.language {
            Language::Blood => command.arg("build"),
            Language::Goose => command.args(["build", "serve.goose"]),
        };
        tools::run(command.arg("-o").arg(&fresh))?;
        fs::rename(&fresh, &done).map_err(|e| format!("{}: {e}", done.display()))
    }

    fn build_parts(&self) -> Result<()> {
        self.generate(true)?;
        self.contract.parts.iter().try_for_each(|p| self.build_part(p))
    }

    /// Tests each part by itself, and then the app with the real parts.
    pub fn test(&self) -> Result<()> {
        self.generate(true)?;
        for p in &self.contract.parts {
            println!("── {}", p.name);
            let mut command = self.compiler(p)?;
            tools::run(match p.language {
                Language::Blood => command.arg("test"),
                Language::Goose => command.args(["run", "tests.goose", "--debug"]),
            })?;
        }
        self.build_parts()?;
        println!("── {}", self.contract.app);
        tools::run(&mut self.cargo("test"))
    }

    /// Builds what is needed to run the app elsewhere: `build/<app>` and `build/parts/`.
    pub fn build(&self) -> Result<()> {
        self.build_parts()?;
        let target = self.root.join("target");
        tools::run(self.cargo("build").arg("--release").arg("--target-dir").arg(&target))?;
        let app = &self.contract.app;
        let (fresh, done) = (self.root.join(format!("build/.{app}")), self.root.join("build").join(app));
        fs::copy(target.join("release").join(app), &fresh)
            .and_then(|_| fs::rename(&fresh, &done))
            .map_err(|e| format!("{}: {e}", done.display()))?;
        println!("built build/{app} and build/parts/. They belong together.");
        Ok(())
    }

    /// Builds and starts the app.
    pub fn run(&self, args: &[String]) -> Result<()> {
        self.build_parts()?;
        tools::run(self.cargo("run").arg("--quiet").arg("--").args(args))
    }

    /// Builds quickly instead of well, and says where the program is.
    pub fn build_for_dev(&self) -> Result<PathBuf> {
        self.build_parts()?;
        let target = self.root.join("target");
        tools::run(self.cargo("build").arg("--quiet").arg("--target-dir").arg(&target))?;
        Ok(target.join("debug").join(&self.contract.app))
    }

    /// Starts the app without waiting for it.
    pub fn start(&self, program: &Path, args: &[String]) -> Result<Child> {
        let mut command = Command::new(program);
        command.args(args).current_dir(&self.root).env("RGB_PARTS", self.parts());
        command.spawn().map_err(|e| format!("{} can't start: {e}", self.contract.app))
    }

    /// Asks one part from the terminal.
    pub fn ask(&self, part: &str, call: &str, ask: &str) -> Result<()> {
        let p = self.contract.parts.iter().find(|p| p.name == part).ok_or_else(|| format!("There is no part `{part}`."))?;
        self.generate(true)?;
        self.build_part(p)?;
        let ms = env::var("RGB_LIMIT_MS").ok().and_then(|v| v.parse().ok()).unwrap_or(10_000);
        let client = rusty_goose_blood::Part::at(
            self.parts().join(part),
            part,
            &self.contract.fingerprint(),
            1,
            std::time::Duration::from_millis(ms),
            p.may_read,
        );
        println!("{}", client.ask_json(call, ask).map_err(|e| e.to_string())?);
        Ok(())
    }
}

/// Checks a ledger, also while an app has it open.
pub fn ledger(file: &str) -> Result<()> {
    let found = rusty_goose_blood::verify(file).map_err(|e| e.to_string())?;
    println!("events     {} to {}", found.first, found.last);
    println!("checksum   {}", if found.check.is_empty() { "none" } else { &found.check });
    if found.unchecked > 0 {
        println!("note       {} lines are from before 0.4 and have no checksum", found.unchecked);
    }
    if found.cut_off {
        println!("note       the last line is cut off, which a crash can do. Opening the ledger removes it");
    }
    println!("ok");
    Ok(())
}

/// Says which compilers are there, and whether they are the tested ones.
pub fn doctor(verify: bool) -> Result<()> {
    let mut fine = true;
    println!("ok       rgb {}, {} {}", env!("CARGO_PKG_VERSION"), env::consts::OS, env::consts::ARCH);
    for (name, found, tested) in [("Blood", tools::blood(), tools::BLOOD), ("Goose", tools::goose(), tools::GOOSE)] {
        match found {
            Ok((path, version)) if version == tested => println!("ok       {name} {version}, {}", path.display()),
            Ok((path, version)) => {
                println!("untested {name} {version}, {}. Tested with {tested}.", path.display());
                fine &= !verify;
            }
            Err(why) => {
                fine = false;
                println!("missing  {why}");
            }
        }
    }
    for (program, arg) in [("cargo", "--version"), ("clang", "--version")] {
        match Command::new(program).arg(arg).output() {
            Ok(out) if out.status.success() => {
                println!("ok       {}", String::from_utf8_lossy(&out.stdout).lines().next().unwrap_or(program))
            }
            _ => {
                fine = false;
                println!("missing  {program}");
            }
        }
    }
    if rusty_goose_blood::sandbox_available() {
        println!("ok       parts run in a sandbox");
    } else {
        println!("note     complete sandbox unavailable here (requires Landlock ABI 6 and seccomp)");
        if verify && env::var_os("RGB_SANDBOX").is_some_and(|s| s == "required") {
            return Err("Required worker sandbox unavailable.".into());
        }
    }
    if fine { Ok(()) } else { Err("Toolchain check failed. Run rgb setup and check compiler overrides.".into()) }
}

/// Installs the compilers.
pub fn setup(with_dora: bool) -> Result<()> {
    let mut command = Command::new("sh");
    command.args(["-c", tools::SETUP]).env("BLOOD_VERSION", tools::BLOOD).env("GOOSE_VERSION", tools::GOOSE);
    command.env("DORA_VERSION", tools::DORA).env("DORA_SHA256", tools::DORA_SHA256);
    command.env_remove("WITH_DORA");
    if with_dora {
        command.env("WITH_DORA", "1");
    }
    tools::run(&mut command)
}
