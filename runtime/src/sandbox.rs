//! Keeps parts from what they don't need, with Landlock, which is part of Linux.
use std::{io, path::Path, process::Command as Std};
use tokio::{
    process::{Child, Command},
    runtime::Handle,
};

/// Where programs and their libraries are. Parts may read these, because they can't start otherwise.
#[cfg(target_os = "linux")]
const SYSTEM: [&str; 11] = [
    "/usr",
    "/lib",
    "/lib64",
    "/bin",
    "/nix/store",
    "/gnu/store",
    "/etc/ld.so.cache",
    "/etc/ld.so.preload",
    "/proc/self/maps",
    "/dev/zero",
    "/dev/urandom",
];

/// Whether this computer can keep parts in a sandbox.
pub fn available() -> bool {
    // Only the thread is restricted, and it ends here.
    std::thread::spawn(|| restrict(Path::new("/"), false).unwrap_or(false)).join().unwrap_or(false)
}

/// Starts a program in the sandbox. A thread restricts itself first, and the program inherits that.
pub async fn spawn(mut command: Command, may_read: bool) -> io::Result<Child> {
    let runtime = Handle::current();
    let (tell, told) = tokio::sync::oneshot::channel();
    std::thread::Builder::new().name("rgb-start".into()).spawn(move || {
        let _inside = runtime.enter();
        let std: &Std = command.as_std();
        let program = Path::new(std.get_program()).to_path_buf();
        // If nobody waits any more, the child is dropped with the message, and that ends it.
        let _ = tell.send(restrict(&program, may_read).and_then(|_| command.spawn()));
    })?;
    told.await.map_err(|_| io::Error::other("the thread that starts it ended"))?
}

/// Restricts this thread and what it starts, and says whether that worked. Old kernels know only some of
/// the restrictions, or none.
#[cfg(target_os = "linux")]
fn restrict(program: &Path, may_read: bool) -> io::Result<bool> {
    use landlock::{ABI, Access, AccessFs, AccessNet, PathBeneath, PathFd, Ruleset, RulesetAttr, RulesetCreatedAttr, RulesetStatus, Scope};
    let abi = ABI::V6;
    let build = || -> Result<RulesetStatus, Box<dyn std::error::Error>> {
        let mut rules = Ruleset::default()
            .handle_access(AccessFs::from_all(abi))?
            .handle_access(AccessNet::from_all(abi))?
            .scope(Scope::from_all(abi))?
            .create()?;
        for path in SYSTEM.iter().map(Path::new).chain([program]).chain(may_read.then_some(Path::new("/"))) {
            // Not every system has all of them.
            let Ok(place) = PathFd::new(path) else { continue };
            // A folder can be listed, a file can't, and Landlock is strict about it.
            let access = if path.is_dir() { AccessFs::from_read(abi) } else { AccessFs::ReadFile | AccessFs::Execute };
            rules = rules.add_rule(PathBeneath::new(place, access))?;
        }
        if let Ok(null) = PathFd::new("/dev/null") {
            rules = rules.add_rule(PathBeneath::new(null, AccessFs::ReadFile | AccessFs::WriteFile))?;
        }
        Ok(rules.restrict_self()?.ruleset)
    };
    match build() {
        Ok(status) => Ok(status != RulesetStatus::NotEnforced),
        Err(e) => Err(io::Error::other(format!("the sandbox failed: {e}"))),
    }
}

#[cfg(not(target_os = "linux"))]
fn restrict(_: &Path, _: bool) -> io::Result<bool> {
    Ok(false)
}
