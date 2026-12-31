//! `rgb-dora run` is a Dora node that answers with a part in Blood or Goose. `rgb-dora parity` replays a recording to
//! prove that replaced nodes send the same as before.
mod node;
mod parity;
mod shape;

use std::process::ExitCode;

const HELP: &str = "rgb-dora: Rusty Goose Blood for Dora 1.2

  rgb-dora run <part>.<call>            A Dora node. Written as `path: rgb-dora` and `args: run <part>.<call>`
  rgb-dora record <dataflow.yml> <golden.drec> [<options of dora record>]
                                        Like `dora record`, but complete or not at all
  rgb-dora parity <golden.drec> <dataflow.yml> [--node <id>] [--tolerance <n>] [--speed <n>]
                                        Prove that replaced nodes send the same as in the recording
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = match words.as_slice() {
        [] | ["help" | "--help" | "-h"] => {
            print!("{HELP}");
            Ok(true)
        }
        ["run", call] => node::run(call).map(|()| true),
        ["record", dataflow, to, more @ ..] => parity::record(dataflow, to, more).map(|()| true),
        ["parity", golden, dataflow, options @ ..] => parity::Options::read(options).and_then(|o| parity::check(golden, dataflow, &o)),
        _ => Err(eyre::eyre!("this isn't a command. `rgb-dora help` lists them")),
    };
    match done {
        Ok(true) => ExitCode::SUCCESS,
        // As with `dora recording diff`: 1 means different, and 2 that it couldn't be found out.
        Ok(false) => ExitCode::from(1),
        Err(why) => {
            eprintln!("rgb-dora: {why:#}");
            ExitCode::from(2)
        }
    }
}
