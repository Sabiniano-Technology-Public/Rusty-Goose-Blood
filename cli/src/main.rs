//! The command `rgb`: writes the code between Rust, Goose and Blood, and builds the app.
mod app;
mod demo;
mod dev;
mod r#gen;
mod tools;

use app::App;
use std::process::ExitCode;

const HELP: &str = "rgb: apps in Rust, Goose and Blood

  rgb new <name>                 Start an app. --runtime <path> uses a copy of the framework on this computer.
  rgb gen [--check]              Write the code that follows from app.rgb, or only look whether it is current
  rgb check                      Check all the code
  rgb test                       Test each part, then the app
  rgb run [-- <args>]            Build the parts and start the app
  rgb dev [-- <args>]            The same, and again whenever a file changes
  rgb build                      Build the app for release, into build/
  rgb ask <part> <call> <json>   Ask one part
  rgb ledger <file>              Check that nobody changed a ledger, and print its last checksum
  rgb demo [name] [--repeat N]   Run all, agent, accelerate or migrate from a trusted checkout
  rgb bench                      Measure five rounds in the current checkout (ROUNDS overrides)
  rgb verify                     Check pinned compilers and requested sandbox policy
  rgb doctor                     Look for the compilers
  rgb setup [--dora]             Install the Blood and Goose compilers below your home folder, and Dora
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = match words.as_slice() {
        [] | ["help" | "--help" | "-h"] => {
            print!("{HELP}");
            Ok(())
        }
        ["--version" | "-V"] => {
            println!("rgb {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        ["new", name] => app::new(name, None),
        ["new", name, "--runtime", path] => app::new(name, Some(path)),
        ["gen"] => App::here().and_then(|a| a.generate(false)),
        ["gen", "--check"] => App::here().and_then(|a| a.generate(true)),
        ["check"] => App::here().and_then(|a| a.check()),
        ["test"] => App::here().and_then(|a| a.test()),
        ["build"] => App::here().and_then(|a| a.build()),
        ["run"] => App::here().and_then(|a| a.run(&[])),
        ["run", "--", ..] => App::here().and_then(|a| a.run(&args[2..])),
        ["dev"] => dev::dev(&[]),
        ["dev", "--", ..] => dev::dev(&args[2..]),
        ["ask", part, call, json] => App::here().and_then(|a| a.ask(part, call, json)),
        ["ledger", file] => app::ledger(file),
        ["doctor"] => app::doctor(false),
        ["demo", rest @ ..] => demo::demo(rest),
        ["bench"] => demo::bench(),
        ["verify"] => app::doctor(true),
        ["setup"] => app::setup(false),
        ["setup", "--dora"] => app::setup(true),
        _ => Err(format!("`rgb {}` isn't a command. `rgb help` lists them.", words.join(" "))),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("rgb: {why}");
            ExitCode::FAILURE
        }
    }
}
