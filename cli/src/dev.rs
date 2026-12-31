//! `rgb dev`: builds and starts the app again when a file changes.
use crate::{app::App, tools::Result};
use std::{
    fs,
    path::Path,
    process::Child,
    thread::sleep,
    time::{Duration, SystemTime},
};

/// Every file below these places, with its time and size.
type Look = Vec<(String, Option<SystemTime>, u64)>;

fn look(path: &Path, into: &mut Look) {
    let Ok(about) = fs::metadata(path) else { return };
    if about.is_dir() {
        for entry in fs::read_dir(path).into_iter().flatten().flatten() {
            // Editors write hidden files all the time.
            if !entry.file_name().to_string_lossy().starts_with('.') {
                look(&entry.path(), into);
            }
        }
    } else {
        into.push((path.to_string_lossy().into_owned(), about.modified().ok(), about.len()));
    }
}

/// The contract, Cargo.toml, `src`, and the folders of the parts, which are those with Blood or Goose files. Not the
/// rest, because an app that writes files into its folder would be started again and again.
fn now(root: &Path) -> Look {
    let mut found = Look::new();
    ["app.rgb", "Cargo.toml", "src"].iter().for_each(|p| look(&root.join(p), &mut found));
    for entry in fs::read_dir(root).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let part = |end| root.join(&name).join(format!("contract.{end}")).is_file();
        if part("blood") || part("goose") {
            look(&entry.path(), &mut found);
        }
    }
    found.sort();
    found
}

fn stop(running: &mut Option<Child>) {
    if let Some(mut child) = running.take() {
        // An app must survive this anyway, so there is no gentler way.
        let _ = child.kill();
        let _ = child.wait();
    }
}

/// Runs until it is interrupted. A version that doesn't build leaves the one before running.
pub fn dev(args: &[String]) -> Result<()> {
    let root = App::root()?;
    let mut running: Option<Child> = None;
    loop {
        // Read again each time, because the contract may have changed. Files that `gen` writes don't count as changes.
        let built = App::here().and_then(|app| app.generate(false).map(|()| app));
        let seen = now(&root);
        match built.and_then(|app| app.build_for_dev().map(|program| (app, program))) {
            Ok((app, program)) => {
                stop(&mut running);
                println!("rgb: started, and waiting for changes");
                running = Some(app.start(&program, args)?);
            }
            Err(why) => eprintln!("rgb: {why}\nrgb: waiting for changes"),
        }
        while now(&root) == seen {
            sleep(Duration::from_millis(300));
            if let Some(status) = running.as_mut().and_then(|c| c.try_wait().ok().flatten()) {
                println!("rgb: the app ended ({status}). Waiting for changes");
                running = None;
            }
        }
        // Editors often save several files at once.
        sleep(Duration::from_millis(100));
    }
}
