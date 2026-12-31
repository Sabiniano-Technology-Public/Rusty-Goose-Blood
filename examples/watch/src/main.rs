//! The part of `watch` that touches the world: HTTP, the clock and the disk.
#[rustfmt::skip]
mod contract;

use axum::{
    Json, Router,
    extract::State as Shared,
    http::StatusCode,
    routing::{get, post},
};
use contract::*;
use rusty_goose_blood::{Entry, Ledger, State, Stats};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, VecDeque},
    env,
    error::Error,
    io::Write,
    path::PathBuf,
    sync::Arc,
};
use tokio::sync::Mutex;

/// How many readings of a service count.
const KEPT: usize = 20;
/// Slower than this is a problem.
const SLOW_MS: f64 = 1000.0;
/// More events than this make the start slow, so the ledger is shortened.
const MANY: u64 = 100_000;

#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Event {
    Read { service: String, reading: Reading },
    Opened { service: String, why: String },
    Closed { service: String, why: String },
}

#[derive(Clone, Default, Serialize, Deserialize)]
struct Service {
    /// Since when and why there is an incident.
    incident: Option<Incident>,
    incidents_so_far: u32,
    readings: VecDeque<Reading>,
}

#[derive(Clone, Serialize, Deserialize)]
struct Incident {
    since: i64,
    why: String,
}

#[derive(Default, Serialize, Deserialize)]
struct Services(BTreeMap<String, Service>);

impl State for Services {
    type Event = Event;

    fn apply(&mut self, entry: &Entry<Event>) {
        match &entry.event {
            Event::Read { service, reading } => {
                let readings = &mut self.0.entry(service.clone()).or_default().readings;
                readings.push_back(reading.clone());
                if readings.len() > KEPT {
                    readings.pop_front();
                }
            }
            Event::Opened { service, why } => {
                let service = self.0.entry(service.clone()).or_default();
                service.incident = Some(Incident { since: entry.at, why: why.clone() });
                service.incidents_so_far += 1;
            }
            Event::Closed { service, .. } => self.0.entry(service.clone()).or_default().incident = None,
        }
    }
}

struct Watch {
    crunch: Crunch,
    rules: Rules,
    ledger: Mutex<Ledger<Services>>,
}

/// Unlike `println!`, this doesn't end the app when nobody reads its output any more.
fn say(line: &str) {
    let _ = writeln!(std::io::stdout(), "{line}");
}

type Failure = Box<dyn Error + Send + Sync>;

impl Watch {
    /// Looks at what is known of a service, and records what follows from it. If the app is killed before
    /// this is done, it is done at the next start, with the same result.
    async fn settle(&self, ledger: &mut Ledger<Services>, name: &str) -> Result<(), Failure> {
        let Some(service) = ledger.state().0.get(name) else { return Ok(()) };
        let incident_open = service.incident.is_some();
        let summary = self.crunch.summarise(&SummariseAsk { readings: service.readings.iter().cloned().collect() }).await?;
        let Decision { step, why } = self.rules.judge(&JudgeAsk { summary, incident_open, slow_ms: SLOW_MS }).await?;
        let service = name.to_string();
        let event = match step {
            Step::Nothing => return Ok(()),
            Step::Open => Event::Opened { service, why: why.clone() },
            Step::Close => Event::Closed { service, why: why.clone() },
        };
        tokio::task::block_in_place(|| ledger.record(event))?;
        say(&format!("{step:?} {name}: {why}"));
        Ok(())
    }
}

#[derive(Deserialize)]
struct NewReading {
    service: String,
    #[serde(flatten)]
    reading: Reading,
}

type Refusal = (StatusCode, String);

async fn read(Shared(watch): Shared<Arc<Watch>>, Json(new): Json<NewReading>) -> Result<Json<Service>, Refusal> {
    if new.service.is_empty() || new.service.len() > 100 {
        return Err((StatusCode::BAD_REQUEST, "The service needs a name of 1 to 100 bytes.".into()));
    }
    let failed = |e: Failure| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string());
    let mut ledger = watch.ledger.lock().await;
    let event = Event::Read { service: new.service.clone(), reading: new.reading };
    tokio::task::block_in_place(|| ledger.record(event)).map_err(|e| failed(e.into()))?;
    watch.settle(&mut ledger, &new.service).await.map_err(failed)?;
    Ok(Json(ledger.state().0[&new.service].clone()))
}

async fn services(Shared(watch): Shared<Arc<Watch>>) -> Json<BTreeMap<String, Service>> {
    Json(watch.ledger.lock().await.state().0.clone())
}

/// For monitoring: how the parts are doing, and the last checksum of the ledger, which is worth keeping elsewhere.
async fn health(Shared(watch): Shared<Arc<Watch>>) -> Json<Health> {
    let ledger = watch.ledger.lock().await;
    Json(Health { events: ledger.last(), check: ledger.check().into(), crunch: watch.crunch.stats(), rules: watch.rules.stats() })
}

#[derive(Serialize)]
struct Health {
    events: u64,
    check: String,
    crunch: Stats,
    rules: Stats,
}

#[tokio::main]
async fn main() -> Result<(), Failure> {
    let data = PathBuf::from(env::var_os("WATCH_DATA").unwrap_or_else(|| "data".into()));
    std::fs::create_dir_all(&data)?;
    let mut ledger = Ledger::<Services>::open(data.join("ledger"))?;
    let many = env::var("WATCH_MANY").ok().and_then(|n| n.parse().ok()).unwrap_or(MANY);
    if ledger.events() > many
        && let Some(old) = ledger.shorten()?
    {
        say(&format!("shortened the ledger. The old one is {}", old.display()));
    }
    let watch = Watch { crunch: Crunch::start().await?, rules: Rules::start().await?, ledger: Mutex::new(ledger) };
    {
        let mut ledger = watch.ledger.lock().await;
        let names: Vec<String> = ledger.state().0.keys().cloned().collect();
        for name in names {
            watch.settle(&mut ledger, &name).await?;
        }
    }

    let address = env::var("WATCH_ADDRESS").unwrap_or_else(|_| "127.0.0.1:7878".into());
    let listener = tokio::net::TcpListener::bind(&address).await?;
    say(&format!("listening on {}", listener.local_addr()?));
    let app = Router::new()
        .route("/readings", post(read))
        .route("/services", get(services))
        .route("/health", get(health))
        .with_state(Arc::new(watch));
    axum::serve(listener, app).await?;
    Ok(())
}
