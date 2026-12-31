//! Reads numbers from the command line and says how they look.
#[rustfmt::skip]
mod contract;

use contract::*;
use rusty_goose_blood::{Entry, Ledger, State};
use serde::{Deserialize, Serialize};
use std::error::Error;

/// What the app remembers: how often it found the numbers busy.
#[derive(Default, Serialize, Deserialize)]
struct Memory {
    busy: u32,
}

impl State for Memory {
    type Event = Opinion;

    fn apply(&mut self, entry: &Entry<Opinion>) {
        if entry.event.mood == Mood::Busy {
            self.busy += 1;
        }
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let values = std::env::args()
        .skip(1)
        .map(|a| a.parse())
        .collect::<Result<Vec<f64>, _>>()?;
    let (crunch, rules) = (Crunch::start().await?, Rules::start().await?);
    std::fs::create_dir_all("data")?;
    let mut ledger = Ledger::<Memory>::open("data/ledger")?;

    let summary = crunch.summarise(&SummariseAsk { values }).await?;
    let opinion = rules
        .judge(&JudgeAsk {
            summary,
            limit: 50.0,
        })
        .await?;
    println!("{:?}: {}", opinion.mood, opinion.why);

    let runs = ledger.record(opinion)?;
    println!(
        "That was run {runs}, and {} of them were busy.",
        ledger.state().busy
    );
    Ok(())
}
