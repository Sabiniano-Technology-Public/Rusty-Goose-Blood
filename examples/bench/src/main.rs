//! Measures the parts, and the same work in Python. `./run.sh` does everything and writes `results/`.
#[rustfmt::skip]
mod contract;
mod migrate;

use contract::*;
use rusty_goose_blood::{Entry, Ledger, Part, State};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    env,
    error::Error,
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};

const SIZES: [usize; 5] = [100, 1_000, 10_000, 100_000, 1_000_000];
const LOG_LINES: usize = 1_000_000;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

#[derive(Serialize, Deserialize)]
struct Paid {
    order: u64,
    cents: i64,
}

/// The simplest state, so that the ledger itself is measured.
#[derive(Default, Serialize, Deserialize)]
struct Sum(i64);

impl State for Sum {
    type Event = Paid;
    fn apply(&mut self, entry: &Entry<Paid>) {
        self.0 += entry.event.cents;
    }
}

fn micros(since: Instant) -> f64 {
    since.elapsed().as_nanos() as f64 / 1000.0
}

/// Which value so many of 100 are below.
fn at(sorted: &[f64], hundredths: usize) -> f64 {
    sorted[(sorted.len() - 1) * hundredths / 100]
}

fn spread(mut took: Vec<f64>) -> Value {
    took.sort_by(f64::total_cmp);
    // Match statistics.median in the Python harness for even sample counts.
    let middle = took.len() / 2;
    let p50 = (took[(took.len() - 1) / 2] + took[middle]) / 2.0;
    json!({ "p50": p50, "p95": at(&took, 95), "p99": at(&took, 99) })
}

/// The most memory that a running program with this path or script used, in KiB.
fn memory(program: &Path) -> Option<u64> {
    let path = program.to_str()?;
    let parent = std::process::id().to_string();
    fs::read_dir("/proc").ok()?.flatten().find_map(|dir| {
        let line = fs::read_to_string(dir.path().join("cmdline")).ok()?;
        line.split('\0').take(3).any(|word| word == path).then_some(())?;
        let status = fs::read_to_string(dir.path().join("status")).ok()?;
        if !status.lines().any(|l| l.strip_prefix("PPid:").is_some_and(|x| x.trim() == parent)) {
            return None;
        }
        status.lines().find_map(|l| l.strip_prefix("VmHWM:")?.split_whitespace().next()?.parse().ok())
    })
}

/// Shuffled, because Python's sort is much faster with numbers that are partly in order. The same as in python/crunch.py.
fn numbers(n: usize) -> Vec<f64> {
    let mut x: u64 = 1;
    let mut next = || {
        x = (x * 1_103_515_245 + 12_345) % (1 << 31);
        x as f64 / 7.0
    };
    (0..n).map(|_| next()).collect()
}

fn metric(i: usize) -> JudgeAsk {
    let metric = Metric { value: (i % 100) as f64 + 0.5, limit: 80.0, failures: (i % 5) as i64, incident_open: i.is_multiple_of(7) };
    JudgeAsk { metric }
}

/// One rule through the same client. Only the program behind it differs.
async fn rule(program: &Path, contract: &str) -> Result<(Value, Vec<String>)> {
    let part = |workers| Part::at(program, "rules", contract, workers, Duration::from_secs(10), false);
    let mut first = vec![];
    for _ in 0..30 {
        let (part, start) = (part(1), Instant::now());
        part.ask::<_, Decision>("judge", &metric(1), &[]).await?;
        first.push(micros(start) / 1000.0);
    }
    let one = part(1);
    let mut answers = vec![];
    let mut took = vec![];
    for i in 0..22_000 {
        let start = Instant::now();
        let answer: Decision = one.ask("judge", &metric(i), &[]).await?;
        if i >= 2_000 {
            took.push(micros(start));
        }
        if i < 700 {
            answers.push(serde_json::to_string(&answer)?);
        }
    }
    let memory = memory(program);
    drop(one);
    let (many, start) = (part(2), Instant::now());
    let clients = (0..8).map(|_| {
        let many = many.clone();
        tokio::spawn(async move {
            for i in 0..5_000 {
                many.ask::<_, Decision>("judge", &metric(i), &[]).await.map_err(|e| e.to_string())?;
            }
            Ok::<_, String>(())
        })
    });
    for client in clients.collect::<Vec<_>>() {
        client.await??;
    }
    let per_second = 40_000.0 / start.elapsed().as_secs_f64();
    let result = json!({ "call_us": spread(took), "first_answer_ms": spread(first), "calls_per_second": per_second, "memory_kib": memory });
    Ok((result, answers))
}

fn write_log(path: &Path) -> Result<()> {
    let mut text = String::new();
    for i in 0..LOG_LINES {
        let mixed = i.wrapping_mul(2_654_435_761) >> 7;
        let status = if mixed % 50 == 0 { 503 } else { 200 };
        writeln!(text, "10.0.{}.{} GET /item/{} {status} {} {}", mixed % 256, i % 256, mixed % 100_000, mixed % 9_000, mixed % 1_900)?;
    }
    Ok(fs::write(path, text)?)
}

fn ledger(dir: &Path) -> Result<Value> {
    let path = dir.join("ledger");
    let mut ledger = Ledger::<Sum>::open(&path)?;
    let mut took = vec![];
    for order in 0..5_000 {
        let start = Instant::now();
        ledger.record(Paid { order, cents: 1_250 })?;
        took.push(micros(start));
    }
    drop(ledger);
    let start = Instant::now();
    let ledger = Ledger::<Sum>::open(&path)?;
    let open_ms = micros(start) / 1000.0;
    if ledger.state().0 != 5_000 * 1_250 {
        return Err("The ledger lost events.".into());
    }
    Ok(json!({ "record_us": spread(took), "open_5000_ms": open_ms }))
}

fn first_line(command: &str, args: &[&str]) -> String {
    let out = Command::new(command).args(args).output();
    out.ok().and_then(|o| String::from_utf8(o.stdout).ok()?.lines().next().map(str::to_string)).unwrap_or_default()
}

fn compiler_line(variable: &str, installed: &str, fallback: &str, arg: &str) -> String {
    let path = env::var_os(variable)
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(installed)).filter(|p| p.is_file()))
        .unwrap_or_else(|| fallback.into());
    first_line(&path.to_string_lossy(), &[arg])
}

fn computer() -> Value {
    let info = fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
    let model = info.lines().find_map(|l| l.strip_prefix("model name")?.split_once(": ").map(|(_, m)| m.to_string()));
    json!({
        "processor": model,
        "processors": std::thread::available_parallelism().map_or(1, |n| n.get()),
        "system": first_line("uname", &["-srm"]),
        "rust": first_line("rustc", &["--version"]),
        "commit": first_line("git", &["rev-parse", "HEAD"]),
        "tree": first_line("git", &["rev-parse", "HEAD^{tree}"]),
        "dirty": !first_line("git", &["status", "--porcelain", "--untracked-files=normal"]).is_empty(),
        "sandbox": rusty_goose_blood::sandbox_available(),
        "blood": compiler_line("RGB_BLOOD", ".blood/bin/blood", "blood", "--version"),
        "goose": compiler_line("RGB_GOOSE", ".rgb/goose/build/goose", "goose", "version"),
        "rule_python": first_line("env", &["-i", "python3", "--version"]),
        "date": first_line("date", &["-u", "+%F"]),
    })
}

#[tokio::main]
async fn main() -> Result<()> {
    if env::args().nth(1).as_deref() == Some("migrate") {
        return migrate::run().await;
    }
    let parts = PathBuf::from(env::var_os("RGB_PARTS").ok_or("Start it with ./run.sh.")?);
    let fingerprint = rgb_contract::Contract::read(include_str!("../app.rgb")).map_err(|e| e.to_string())?.fingerprint();
    let blood = parts.join("rules");
    let python = fs::canonicalize("python/judge.py")?;
    eprintln!("The rule, in Blood and in Python");
    // Alternate which program runs first. Both must complete the typed handshake.
    let ((mut in_blood, a), (in_python, b)) = if env::var_os("RGB_PYTHON_FIRST").is_some() {
        let first = rule(&python, "python").await?;
        (rule(&blood, &fingerprint).await?, first)
    } else {
        (rule(&blood, &fingerprint).await?, rule(&python, "python").await?)
    };
    if a != b {
        return Err("Blood and Python decide differently, so comparing their speed means nothing.".into());
    }

    if env::args().nth(1).as_deref() == Some("call") {
        println!("{}", json!({ "blood": in_blood["call_us"], "python": in_python["call_us"] }));
        return Ok(());
    }
    in_blood["program_kib"] = json!(fs::metadata(&blood)?.len() / 1024);
    // Only write inside a newly created directory. Never clear a caller's data.
    let data = PathBuf::from(env::var_os("RGB_BENCH_DIR").ok_or("Start it with ./run.sh.")?).join("data");
    fs::create_dir(&data)?;
    eprintln!("The report, in Goose and in Python");
    let log = data.join("access.log");
    write_log(&log)?;
    let sizes = SIZES.map(|n| n.to_string());
    let out = Command::new("python3").arg("python/crunch.py").arg(&log).args(&sizes).output()?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).into_owned().into());
    }
    let python: Value = serde_json::from_slice(&out.stdout)?;
    const LIMIT: f64 = 2e8;
    let crunch = Crunch::start().await?;
    let (mut reports, mut loops) = (vec![], vec![]);
    for n in SIZES {
        let ask = ReportAsk { values: numbers(n) };
        let mut took = vec![];
        let mut answer = None;
        for _ in 0..(2_000_000 / n).clamp(5, 200) {
            let start = Instant::now();
            let result = crunch.report(&ask).await?;
            took.push(micros(start));
            if let Some(previous) = &answer
                && previous != &result
            {
                return Err(format!("Inconsistent reports for {n} numbers").into());
            }
            answer = Some(result);
        }
        let r = answer.ok_or("No answer")?;
        let theirs = &python["report"][n.to_string()];
        let ours = [r.count as f64, r.mean, r.p50, r.p95, r.p99, r.highest];
        let same = ours
            .iter()
            .enumerate()
            .all(|(i, x)| theirs["result"][i].as_f64().is_some_and(|y| if i == 1 { (x - y).abs() <= y.abs() * 1e-12 } else { *x == y }));
        if !same {
            return Err(format!("Goose and Python disagree about {n} numbers: {ours:?} and {}", theirs["result"]).into());
        }
        let partition = theirs["partition"].as_f64().ok_or("Missing NumPy partition timing")?;
        reports.push(json!({
            "numbers": n, "goose_us": spread(took)["p50"], "python_us": theirs["plain"],
            "numpy_us": theirs["numpy"], "numpy_partition_us": partition, "rust_us": theirs["rust"]
        }));
        let ask = IncidentsAsk { values: ask.values, limit: LIMIT };
        let mut took = vec![];
        let theirs = &python["incidents"][n.to_string()];
        for _ in 0..(2_000_000 / n).clamp(5, 200) {
            let start = Instant::now();
            let found = crunch.incidents(&ask).await?;
            took.push(micros(start));
            if theirs["result"] != found.count {
                return Err(format!("Goose and Python disagree about the incidents: {found:?} and {}", theirs["result"]).into());
            }
        }
        let vector = theirs["vector"].as_f64().ok_or("Missing vectorized NumPy timing")?;
        loops.push(json!({
            "numbers": n, "goose_us": spread(took)["p50"], "python_us": theirs["plain"],
            "numpy_vector_us": vector, "rust_us": theirs["rust"]
        }));
    }

    eprintln!("The log");
    let ask = ScanAsk { path: fs::canonicalize(&log)?.to_string_lossy().into_owned() };
    let logs = Logs::start().await?;
    let mut took = vec![];
    for _ in 0..5 {
        let start = Instant::now();
        let r = logs.scan(&ask).await?;
        took.push(micros(start) / 1000.0);
        if json!([r.lines, r.errors, r.bytes, r.slowest_ms, r.p95_ms]) != python["scan_result"] {
            return Err(format!("Goose and Python disagree about the log: {r:?} and {}", python["scan_result"]).into());
        }
    }
    let scan = json!({
        "lines": LOG_LINES,
        "mib": fs::metadata(&log)?.len() / 1_048_576,
        "goose_ms": spread(took)["p50"],
        "python_ms": python["scan"].as_f64().map(|us| us / 1000.0),
    });

    eprintln!("The ledger");
    let result = json!({
        "computer": computer(),
        "python_first": env::var_os("RGB_PYTHON_FIRST").is_some(),
        "round": env::var("RGB_ROUND").ok().and_then(|v| v.parse::<u32>().ok()),
        "python": python["python"], "numpy": python["numpy"],
        "rule": { "blood": in_blood, "python": in_python },
        "report": reports,
        "incidents": loops,
        "scan": scan,
        "ledger": ledger(&data)?,
    });
    println!("{}", serde_json::to_string_pretty(&result)?);
    Ok(())
}
