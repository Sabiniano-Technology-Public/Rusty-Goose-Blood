//! Proves that a replaced node sends the same as the old one did.
//!
//! For each node that changed, Dora replays what its neighbours sent in the recording, the new node works on it, and Dora
//! records what it sends. Then the messages are compared one by one.
use arrow::{
    array::{Array, ArrayRef, AsArray},
    compute::cast,
    datatypes::{DataType, Float64Type},
    ipc::reader::StreamReader,
};
use dora_message::{common::Timestamped, daemon_to_daemon::InterDaemonEvent};
use dora_recording::RecordingReader;
use eyre::{Result, WrapErr, bail, ensure, eyre};
use serde_yaml_ng::{Mapping, Value, from_str, to_string};
use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    fs::{self, File},
    path::{Path, PathBuf},
    process::Command,
};

pub struct Options {
    node: Option<String>,
    /// How far two floats may be apart, compared to their size.
    tolerance: f64,
    speed: Option<String>,
}

impl Options {
    pub fn read(words: &[&str]) -> Result<Self> {
        let mut out = Self { node: None, tolerance: 0.0, speed: None };
        for pair in words.chunks(2) {
            match pair {
                ["--node", id] => out.node = Some((*id).into()),
                ["--tolerance", n] => out.tolerance = n.parse().wrap_err("--tolerance is a number, such as 1e-12")?,
                ["--speed", n] => out.speed = Some((*n).into()),
                _ => bail!("`{}` isn't an option", pair.join(" ")),
            }
        }
        ensure!(out.tolerance >= 0.0 && out.tolerance.is_finite(), "--tolerance can't be negative");
        Ok(out)
    }
}

/// The messages of each output, in their order. A message without data is `None`.
type Sent = BTreeMap<(String, String), Vec<Option<Vec<u8>>>>;

fn read(path: &Path) -> Result<(Value, Sent)> {
    let file = File::open(path).wrap_err_with(|| format!("{} can't be opened", path.display()))?;
    let mut reader = RecordingReader::open(file).wrap_err_with(|| format!("{} isn't a recording of Dora 1.2", path.display()))?;
    let dataflow = from_str(std::str::from_utf8(&reader.header().descriptor_yaml)?)?;
    let mut sent = Sent::new();
    while let Some(entry) = reader.next_entry()? {
        if let InterDaemonEvent::Output { data, .. } = Timestamped::deserialize_inter_daemon_event(&entry.event_bytes)?.inner {
            sent.entry((entry.node_id, entry.output_id)).or_default().push(data.map(|d| d.as_slice().to_vec()));
        }
    }
    Ok((dataflow, sent))
}

fn nodes(dataflow: &Value) -> Result<Vec<Mapping>> {
    let list = dataflow.get("nodes").and_then(Value::as_sequence).ok_or_else(|| eyre!("the dataflow has no nodes"))?;
    list.iter().map(|n| n.as_mapping().cloned().ok_or_else(|| eyre!("a node of the dataflow isn't written as one"))).collect()
}

fn id(node: &Mapping) -> &str {
    node.get("id").and_then(Value::as_str).unwrap_or_default()
}

/// What decides on the work of a node. How it is connected and described may change.
fn work(node: &Mapping) -> Vec<Option<&Value>> {
    ["path", "args", "env", "operator", "operators", "custom", "git", "hub", "module"].iter().map(|k| node.get(*k)).collect()
}

/// The inputs of a node, with the node and the output that each comes from.
fn inputs(node: &Mapping) -> Vec<(String, String, String)> {
    let inputs = node.get("inputs").and_then(Value::as_mapping);
    let read = |(name, from): (&Value, &Value)| {
        let from = from.as_str().or_else(|| from.get("source")?.as_str())?;
        let (node, output) = from.split_once('/')?;
        Some((name.as_str()?.to_string(), node.to_string(), output.to_string()))
    };
    inputs.into_iter().flatten().filter_map(read).collect()
}

/// Runs `dora`, shows what it said only if it fails, and returns that.
fn dora(folder: &Path, args: &[&str]) -> Result<String> {
    // Where `rgb setup --dora` puts it.
    let ours = PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".rgb/dora/dora");
    let program = env::var_os("RGB_DORA").unwrap_or_else(|| if ours.is_file() { ours.into() } else { "dora".into() });
    let out = Command::new(&program).args(args).current_dir(folder).output().wrap_err("`dora` can't start. Is Dora 1.2 installed?")?;
    let text = String::from_utf8_lossy(&[out.stdout, out.stderr].concat()).into_owned();
    if !out.status.success() {
        let last: Vec<&str> = text.lines().rev().take(25).collect();
        bail!("dora {} failed:\n{}", args[0], last.into_iter().rev().collect::<Vec<_>>().join("\n"));
    }
    Ok(text)
}

/// Records everything, or fails.
///
/// `dora record` alone isn't enough for a proof. Between a node and the recorder, Dora drops messages when much comes at
/// once, and nobody counts these, so a recording can be called complete and still lack some. That happened in about one of
/// twenty runs. So Dora only plans the recording here, and before it runs, the recorder's inputs get `backpressure`, which
/// takes the way through Dora's daemon, where nothing is dropped silently.
fn record_all(folder: &Path, dataflow: &str, to: &Path, more: &[&str]) -> Result<()> {
    let plan = Passing(folder.join(format!(".rgb-record-{}.yml", std::process::id())));
    let plan_path = plan.0.to_string_lossy();
    let to = to.to_string_lossy();
    let mut args = vec!["record", dataflow, "-o", &to, "--output-yaml", &plan_path];
    args.extend(more);
    if !more.contains(&"--queue-size") {
        args.extend(["--queue-size", "100000"]);
    }
    dora(folder, &args)?;

    let mut planned: Value = from_str(&fs::read_to_string(&plan.0)?)?;
    let list = planned.get_mut("nodes").and_then(Value::as_sequence_mut).ok_or_else(|| eyre!("Dora's plan has no nodes"))?;
    let recorder = list.iter_mut().find(|n| n.get("id").and_then(Value::as_str) == Some("__dora_record__"));
    let inputs = recorder.and_then(|n| n.get_mut("inputs")).and_then(Value::as_mapping_mut);
    for (_, input) in inputs.ok_or_else(|| eyre!("Dora's plan has no recorder. Is this Dora 1.2.0?"))?.iter_mut() {
        if let Some(source) = input.as_str().map(String::from) {
            *input = from_str(&format!("source: {source}"))?;
        }
        input["queue_policy"] = "backpressure".into();
    }
    fs::write(&plan.0, to_string(&planned)?)?;

    let said = dora(folder, &["run", &plan_path])?;
    // Said by Dora's recorder at the end, in 1.2.0. If it says neither, something else is wrong.
    if said.contains("recording finished, no dropped messages detected") {
        return Ok(());
    }
    let why: Vec<&str> = said.lines().filter(|l| l.contains("__dora_record__") && l.contains("stdout")).collect();
    bail!("the recording isn't complete. --queue-size can be more than 100000.\n{}", why.join("\n"))
}

/// `rgb-dora record`: like `dora record`, but an incomplete recording never gets the name that was asked for.
pub fn record(dataflow: &str, to: &str, more: &[&str]) -> Result<()> {
    let here = env::current_dir()?;
    let part = here.join(format!("{to}.incomplete"));
    // Dora finds the files of a dataflow from where the dataflow is.
    let dataflow = fs::canonicalize(dataflow).wrap_err_with(|| format!("{dataflow} can't be found"))?;
    let folder = dataflow.parent().ok_or_else(|| eyre!("the dataflow has no folder"))?;
    record_all(folder, &dataflow.to_string_lossy(), &part, more)?;
    fs::rename(&part, to).wrap_err_with(|| format!("{to} can't be written"))?;
    let messages: usize = read(Path::new(to))?.1.values().map(Vec::len).sum();
    println!("recorded all {messages} messages in {to}");
    Ok(())
}

/// A file that is gone when this is.
struct Passing(PathBuf);

impl Drop for Passing {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// Lets the new node work on what was recorded, and returns what it sends.
fn again(golden: &Path, folder: &Path, node: &Mapping, sent: &Sent, options: &Options) -> Result<Sent> {
    let name = id(node);
    let from = inputs(node);
    let timers: Vec<&str> = from.iter().filter(|(_, n, _)| n == "dora").map(|(i, ..)| i.as_str()).collect();
    ensure!(timers.is_empty(), "its input `{}` is a timer, which isn't recorded", timers.join("`, `"));
    ensure!(!from.is_empty(), "it has no inputs, so there is nothing to replay");
    let before: BTreeSet<&str> = from.iter().map(|(_, n, _)| n.as_str()).collect();
    ensure!(!before.contains(name), "it sends to itself, which can't be replayed");
    for (input, n, o) in &from {
        ensure!(sent.contains_key(&(n.clone(), o.clone())), "its input `{input}` comes from {n}/{o}, which isn't in the recording");
    }
    // Between inputs, only the recorded times say what came first. A single one can go as fast as possible.
    let speed = options.speed.clone().unwrap_or_else(|| if from.len() > 1 { "1" } else { "0" }.into());

    let own = std::process::id();
    let plan = Passing(folder.join(format!(".rgb-parity-{own}.yml")));
    let fresh = Passing(folder.join(format!(".rgb-parity-{own}.drec")));
    let plan_path = plan.0.to_string_lossy();
    let list = before.iter().copied().collect::<Vec<_>>().join(",");
    dora(folder, &["replay", &golden.to_string_lossy(), "--replace", &list, "--speed", &speed, "--output-yaml", &plan_path])?;

    // From Dora's plan come the nodes that replay. The rest would only be in the way, or act on the outside.
    let mut plan_text: Value = from_str(&fs::read_to_string(&plan.0)?)?;
    let mut keep: Vec<Value> = nodes(&plan_text)?.into_iter().filter(|n| before.contains(id(n))).map(Value::Mapping).collect();
    let mut node = node.clone();
    node.remove("build");
    let most = sent.values().map(Vec::len).max().unwrap_or(1).max(1);
    let mut wired = Mapping::new();
    for (input, n, o) in &from {
        // Nothing may be dropped, however slow the node is.
        let text = format!("source: {n}/{o}\nqueue_size: {most}\nqueue_policy: backpressure\n");
        wired.insert(input.clone().into(), from_str(&text)?);
    }
    node.insert("inputs".into(), Value::Mapping(wired));
    keep.push(Value::Mapping(node));
    plan_text["nodes"] = Value::Sequence(keep);
    fs::write(&plan.0, to_string(&plan_text)?)?;

    record_all(folder, &plan_path, &fresh.0, &[])?;
    let fresh = read(&fresh.0)?.1;
    for (_, n, o) in &from {
        let key = (n.clone(), o.clone());
        let (then, now) = (sent[&key].len(), fresh.get(&key).map_or(0, Vec::len));
        ensure!(then == now, "Dora replayed only {now} of the {then} messages of {n}/{o}. Try --speed 1");
    }
    Ok(fresh)
}

fn arrays(message: &[u8]) -> Result<Vec<ArrayRef>> {
    let mut out = Vec::new();
    for batch in StreamReader::try_new(message, None)? {
        out.extend(batch?.columns().iter().cloned());
    }
    Ok(out)
}

/// How two messages differ, or nothing.
fn difference(old: Option<&[u8]>, new: Option<&[u8]>, tolerance: f64) -> Result<Option<String>> {
    if old == new {
        return Ok(None);
    }
    let (Some(old), Some(new)) = (old, new) else { return Ok(Some("only one of them has data".into())) };
    let (old, new) = (arrays(old)?, arrays(new)?);
    if old.len() != new.len() {
        return Ok(Some(format!("{} columns became {}", old.len(), new.len())));
    }
    for (a, b) in old.iter().zip(&new) {
        if a.data_type() != b.data_type() {
            return Ok(Some(format!("{} became {}", a.data_type(), b.data_type())));
        }
        if a.len() != b.len() {
            return Ok(Some(format!("{} values became {}", a.len(), b.len())));
        }
        if let Some(why) = compare(a, b, tolerance)? {
            return Ok(Some(why));
        }
    }
    Ok(None)
}

fn compare(a: &ArrayRef, b: &ArrayRef, tolerance: f64) -> Result<Option<String>> {
    // The same values can be written with other bytes, for example with unused space behind them.
    if a == b {
        return Ok(None);
    }
    if a.data_type().is_floating() {
        let (a, b) = (cast(a, &DataType::Float64)?, cast(b, &DataType::Float64)?);
        let (a, b) = (a.as_primitive::<Float64Type>(), b.as_primitive::<Float64Type>());
        for (i, (x, y)) in a.iter().zip(b).enumerate() {
            let same = match (x, y) {
                (Some(x), Some(y)) => x == y || (x.is_nan() && y.is_nan()) || (x - y).abs() <= tolerance * x.abs().max(y.abs()),
                (x, y) => x == y,
            };
            if !same {
                let far = match (x, y) {
                    (Some(x), Some(y)) => format!(", {:.1e} apart for their size", (x - y).abs() / x.abs().max(y.abs())),
                    _ => String::new(),
                };
                return Ok(Some(format!("value {} was {x:?} and is {y:?}{far}", i + 1).replace("Some(", "").replace(')', "")));
            }
        }
        return Ok(None);
    }
    if let Some((a, b)) = a.as_struct_opt().zip(b.as_struct_opt()) {
        for (name, (x, y)) in a.column_names().into_iter().zip(a.columns().iter().zip(b.columns())) {
            if let Some(why) = compare(x, y, tolerance)? {
                return Ok(Some(format!("in `{name}`, {why}")));
            }
        }
        return Ok((a.nulls() != b.nulls()).then(|| "other records are empty".into()));
    }
    if let Some((a, b)) = a.as_list_opt::<i32>().zip(b.as_list_opt::<i32>())
        && a.offsets() == b.offsets()
        && a.nulls() == b.nulls()
    {
        return compare(a.values(), b.values(), tolerance);
    }
    let at = (0..a.len()).find(|i| a.slice(*i, 1) != b.slice(*i, 1)).unwrap_or(0);
    Ok(Some(format!("value {} is another one", at + 1)))
}

/// Says for each replaced node whether it sends the same, and returns whether all do.
pub fn check(golden: &str, dataflow: &str, options: &Options) -> Result<bool> {
    let golden = fs::canonicalize(golden).wrap_err_with(|| format!("{golden} can't be found"))?;
    let dataflow = fs::canonicalize(dataflow).wrap_err_with(|| format!("{dataflow} can't be found"))?;
    let folder = dataflow.parent().ok_or_else(|| eyre!("the dataflow has no folder"))?;
    let (old, sent) = read(&golden)?;
    let old = nodes(&old)?;
    let new = nodes(&from_str(&fs::read_to_string(&dataflow)?)?)?;

    let (mut fine, mut checked) = (true, 0);
    for node in &new {
        let name = id(node);
        let before = old.iter().find(|n| id(n) == name);
        let asked = options.node.as_deref().map_or_else(|| before.is_none_or(|b| work(b) != work(node)), |only| only == name);
        if !asked {
            continue;
        }
        checked += 1;
        let outputs: Vec<_> = sent.keys().filter(|(n, _)| n == name).cloned().collect();
        if outputs.is_empty() {
            fine = false;
            println!("✗ {name}: can't be checked, because the recording has nothing from it");
            continue;
        }
        let fresh = match again(&golden, folder, node, &sent, options) {
            Ok(fresh) => fresh,
            Err(why) => {
                fine = false;
                println!("✗ {name}: can't be checked. {why:#}");
                continue;
            }
        };
        let mut wrong = Vec::new();
        let mut messages = 0;
        for key in &outputs {
            let none = Vec::new();
            let (a, b) = (&sent[key], fresh.get(key).unwrap_or(&none));
            messages += a.len();
            if a.len() != b.len() {
                wrong.push(format!("{}: {} messages became {}", key.1, a.len(), b.len()));
            }
            let mut other = 0;
            let mut first = None;
            for (i, (x, y)) in a.iter().zip(b).enumerate() {
                if let Some(why) = difference(x.as_deref(), y.as_deref(), options.tolerance)? {
                    other += 1;
                    first.get_or_insert_with(|| format!("message {}: {why}", i + 1));
                }
            }
            if let Some(first) = first {
                wrong.push(format!("{}: {other} of {} messages differ. The first is {first}", key.1, a.len().min(b.len())));
            }
        }
        if wrong.is_empty() {
            let how = if options.tolerance > 0.0 { format!(", within {:e}", options.tolerance) } else { String::new() };
            println!("✓ {name}: the same {messages} messages{how}");
        } else {
            fine = false;
            println!("✗ {name}:");
            wrong.iter().for_each(|w| println!("    {w}"));
        }
    }
    if checked == 0 {
        match &options.node {
            Some(only) => bail!("the dataflow has no node `{only}`"),
            None => println!("No node differs from the recorded dataflow, so there is nothing to check. --node checks one anyway."),
        }
    }
    Ok(fine)
}
