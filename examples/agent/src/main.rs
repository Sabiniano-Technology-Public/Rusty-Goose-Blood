#[rustfmt::skip]
mod contract;

use contract::{Crunch, JudgeAsk, Route, Rules, SummariseAsk, Summary};
use rusty_goose_blood::{Entry, Ledger, State};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    env,
    error::Error,
    io::{self, Read, Write},
};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Job {
    id: String,
    results: Vec<i64>,
}

#[derive(Clone, Serialize, Deserialize)]
struct Answer {
    id: String,
    route: Route,
    #[serde(flatten)]
    counts: Summary,
}

#[derive(Clone, Serialize, Deserialize)]
struct Record {
    results: Vec<i64>,
    answer: Answer,
}

#[derive(Default, Serialize, Deserialize)]
struct History(BTreeMap<String, Record>);

impl State for History {
    type Event = Record;

    fn apply(&mut self, entry: &Entry<Record>) {
        self.0.insert(entry.event.answer.id.clone(), entry.event.clone());
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    let path = env::args_os().nth(1).ok_or("usage: agent LEDGER < job.json")?;
    let mut bytes = Vec::new();
    io::stdin().take(8193).read_to_end(&mut bytes)?;
    if bytes.len() > 8192 {
        return Err("job exceeds 8192 bytes".into());
    }
    if !bytes.trim_ascii_start().starts_with(b"{") {
        return Err("expected a JSON object".into());
    }
    let Job { id, results } = serde_json::from_slice(&bytes)?;
    if !(1..=64).contains(&id.len()) || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b)) {
        return Err("invalid job id".into());
    }
    if !(1..=256).contains(&results.len()) || !results.iter().all(|r| (0..=2).contains(r)) {
        return Err("expected 1 to 256 results, each 0, 1 or 2".into());
    }

    let mut ledger = Ledger::<History>::open(path)?;
    let answer = if let Some(old) = ledger.state().0.get(&id) {
        if old.results != results {
            return Err("job id already used with different results".into());
        }
        old.answer.clone()
    } else {
        let ask = SummariseAsk { results };
        let counts = Crunch::start().await?.summarise(&ask).await?;
        let decision = Rules::start().await?.judge(&JudgeAsk { summary: counts.clone() }).await?;
        let answer = Answer { id, route: decision.route, counts };
        ledger.record(Record { results: ask.results, answer: answer.clone() })?;
        answer
    };
    writeln!(io::stdout().lock(), "{}", serde_json::to_string(&answer)?)?;
    Ok(())
}

#[tokio::test]
async fn a_blocker_wins_over_a_failed_check() {
    let crunch = Crunch::start().await.unwrap();
    let summary = crunch.summarise(&SummariseAsk { results: vec![2, 1, 0] }).await.unwrap();
    assert_eq!(summary, Summary { total: 3, failed: 1, blocked: 1 });
    let rules = Rules::start().await.unwrap();
    assert_eq!(rules.judge(&JudgeAsk { summary }).await.unwrap().route, Route::Stop);
}
