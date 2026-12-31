//! A Dora node whose work is done by a part.
use crate::shape;
use arrow::{array::ArrayRef, datatypes::DataType};
use dora_node_api::{DoraNode, Event, dora_core::config::DataId};
use eyre::{Result, WrapErr, bail, ensure, eyre};
use rgb_contract::{Base, Contract, Language, Type};
use rusty_goose_blood::{Part, Raw};
use serde_json::{Map, Value, json};
use std::{collections::HashMap, env, path::PathBuf, time::Duration};

/// The folder with `app.rgb`: `RGB_APP`, or the one that the dataflow is in or below.
fn app() -> Result<PathBuf> {
    if let Some(dir) = env::var_os("RGB_APP") {
        return Ok(dir.into());
    }
    let here = env::current_dir()?;
    let found = here.ancestors().find(|d| d.join("app.rgb").is_file());
    Ok(found.ok_or_else(|| eyre!("there is no app.rgb in {} or above. RGB_APP can name its folder", here.display()))?.into())
}

/// `mean=float32,ids=uint8`: outputs that aren't sent in the usual width.
fn widths() -> Result<HashMap<String, DataType>> {
    let text = env::var("RGB_TYPES").unwrap_or_default();
    text.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|one| {
            let (output, name) = one.split_once('=').ok_or_else(|| eyre!("RGB_TYPES is written like `mean=float32`, not `{one}`"))?;
            Ok((output.trim().to_string(), shape::named(name.trim())?))
        })
        .collect()
}

/// An argument that is neither an input nor kept comes from the variable `ARG_…`.
fn fixed(name: &str, ty: &Type) -> Result<Value> {
    let variable = format!("ARG_{}", name.to_uppercase());
    let Ok(text) = env::var(&variable) else {
        if matches!(ty, Type::Maybe(_)) {
            return Ok(Value::Null);
        }
        bail!("nothing says what `{name}` is. Connect an input with this name, or set {variable} under `env`");
    };
    Ok(match ty.base() {
        Base::Text if !matches!(ty, Type::List(_)) => Value::String(text),
        _ => serde_json::from_str(&text).unwrap_or(Value::String(text)),
    })
}

/// Answers messages until all inputs are closed.
///
/// An input that is optional in the contract is only given when it has just come, so a part can tell which one it was. Of
/// the others, the last value is given, and nothing is asked before each has come once. An argument `state` that is also
/// a field of the answer is kept from call to call, because parts keep nothing themselves.
pub fn run(name: &str) -> Result<()> {
    let root = app()?;
    let text = std::fs::read_to_string(root.join("app.rgb")).wrap_err("app.rgb can't be read")?;
    let contract = Contract::read(&text).map_err(|e| eyre!("{e}"))?;
    let (part, call) = name
        .split_once('.')
        .and_then(|(p, c)| contract.parts.iter().find(|x| x.name == p).and_then(|x| Some((x, x.calls.iter().find(|y| y.name == c)?))))
        .ok_or_else(|| eyre!("app.rgb has no call `{name}`"))?;
    let answer = contract.record(&call.answer).ok_or_else(|| eyre!("app.rgb has no record `{}`", call.answer))?;
    let parts = env::var_os("RGB_PARTS").map_or_else(|| root.join("build/parts"), PathBuf::from);
    let program = Part::at(parts.join(&part.name), &part.name, &contract.fingerprint(), 1, Duration::from_secs(10), part.may_read);
    let widths = widths()?;

    let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build()?;
    runtime.block_on(program.check())?;

    let (mut node, mut events) = DoraNode::init_from_env()?;
    let config = node.node_config().clone();
    let wired = |name: &str| config.inputs.keys().any(|k| k.as_str() == name);
    for input in config.inputs.keys() {
        ensure!(call.ask.fields.iter().any(|f| f.name == input.as_str()), "`{name}` isn't given anything called `{input}`");
    }
    for output in &config.outputs {
        ensure!(answer.fields.iter().any(|f| f.name == output.as_str()), "`{name}` doesn't answer with anything called `{output}`");
    }
    let keeps = call.ask.fields.iter().any(|f| f.name == "state") && answer.fields.iter().any(|f| f.name == "state") && !wired("state");
    let mut given = Map::new();
    for f in &call.ask.fields {
        if keeps && f.name == "state" {
            ensure!(matches!(f.ty, Type::Maybe(_)), "`state` must be optional, because there is none at the start");
            given.insert(f.name.clone(), Value::Null);
        } else if !wired(&f.name) {
            given.insert(f.name.clone(), fixed(&f.name, &f.ty)?);
        }
    }

    // Lists of numbers from inputs go to Goose as they are in memory.
    let raw: Vec<_> = call.raw().filter(|f| part.language == Language::Goose && wired(&f.name)).collect();
    let mut blocks: Vec<ArrayRef> = raw.iter().map(|f| shape::none(&contract, &f.ty)).collect();

    while let Some(event) = events.recv() {
        let (id, metadata, data) = match event {
            Event::Input { id, metadata, data } => (id, metadata, data),
            Event::Stop(_) => break,
            Event::Error(why) => bail!("Dora reports: {why}"),
            _ => continue,
        };
        let field = call.ask.fields.iter().find(|f| f.name == id.as_str()).ok_or_else(|| eyre!("an unknown input `{id}`"))?;
        let array: ArrayRef = data.into_inner();
        let value = match raw.iter().position(|f| f.name == field.name) {
            // The place of a block. The numbers themselves never become JSON.
            Some(k) => shape::plain(&contract, &field.ty, &array).map(|a| {
                blocks[k] = a;
                json!({"raw": k})
            }),
            None => shape::from_arrow(&contract, &field.ty, &array),
        };
        given.insert(field.name.clone(), value.wrap_err_with(|| format!("the input `{id}` doesn't fit"))?);
        for f in call.ask.fields.iter().filter(|f| wired(&f.name) && matches!(f.ty, Type::Maybe(_))) {
            given.entry(f.name.clone()).or_insert(Value::Null);
        }
        if given.len() < call.ask.fields.len() {
            continue;
        }
        let mut said: Map<String, Value> = {
            let numbers: Vec<Raw> = blocks.iter().map(shape::numbers).collect();
            runtime.block_on(program.ask(&call.name, &given, &numbers))?
        };
        for f in &answer.fields {
            let value = said.remove(&f.name).unwrap_or(Value::Null);
            if keeps && f.name == "state" {
                given.insert(f.name.clone(), value);
                continue;
            }
            // Nothing in an optional field means that no message is sent.
            if value.is_null() || !config.outputs.iter().any(|o| o.as_str() == f.name) {
                continue;
            }
            let array = shape::to_arrow(&contract, &f.ty, &value, widths.get(&f.name))?;
            node.send_output(DataId::from(f.name.clone()), metadata.parameters.clone(), dora_node_api::DoraArray::from(array))?;
        }
        if matches!(field.ty, Type::Maybe(_)) {
            given.insert(field.name.clone(), Value::Null);
        }
    }
    Ok(())
}
