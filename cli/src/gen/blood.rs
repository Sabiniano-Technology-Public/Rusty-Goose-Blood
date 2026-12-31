//! A part in Blood: the types, and the loop that answers.
use super::*;
use crate::contract::Part;

/// The package's name and namespace. The app's name keeps it apart from Blood's own packages.
pub fn package_name(c: &Contract, p: &Part) -> String {
    format!("{}_{}", c.app, p.name)
}

fn base(b: &Base) -> String {
    match b {
        Base::Bool => "bool".into(),
        Base::Int => "i64".into(),
        Base::Float => "f64".into(),
        Base::Text => "str".into(),
        Base::Named(n) => n.clone(),
    }
}

fn ty(t: &Type) -> String {
    match t {
        Type::One(b) => base(b),
        Type::Maybe(b) => format!("Option<{}>", base(b)),
        Type::List(b) => format!("Vec<{}>", base(b)),
    }
}

pub fn package(c: &Contract, p: &Part) -> String {
    let name = package_name(c, p);
    format!(
        "/// `caps` is what this package may use of the computer. Rules need nothing but their input and output.\nPackage {{\n    name: \"{name}\"\n    src: \".\"\n    \
         entry: \"{name}.serve.main\"\n    caps: [.Stdio]\n}}\n"
    )
}

pub fn contract(c: &Contract, p: &Part) -> String {
    let answers: Vec<Type> = p.calls.iter().map(|call| Type::One(Base::Named(call.answer.clone()))).collect();
    let needed = c.reach(p.calls.iter().flat_map(|call| call.ask.fields.iter().map(|f| &f.ty)).chain(&answers));
    let mut out = format!("{NOTE}namespace {}\n", package_name(c, p));
    for choice in c.choices.iter().filter(|x| needed.contains(&x.name)) {
        out += &format!("\n{}@derive(Copy, std.Eq, std.Json)\npub enum {} {{\n", docs(&choice.docs, ""), choice.name);
        for v in &choice.values {
            out += &format!("    @std.Json(rename: \"{v}\")\n    {},\n", pascal(v));
        }
        out += "}\n";
    }
    for r in c.records.iter().filter(|r| needed.contains(&r.name)).chain(p.calls.iter().map(|call| &call.ask)) {
        out += &format!("\n{}@derive(std.Eq, std.Json)\npub struct {} {{\n", docs(&r.docs, ""), r.name);
        for f in &r.fields {
            out += &format!("{}    pub {}: {}\n", docs(&f.docs, "    "), f.name, ty(&f.ty));
        }
        out += "}\n";
    }
    out
}

pub fn serve(c: &Contract, p: &Part) -> String {
    let name = package_name(c, p);
    let mut wrappers = String::new();
    let mut arms = String::new();
    for call in &p.calls {
        let big = pascal(&call.name);
        wrappers += &format!(
            "\n@derive(std.Json)\nstruct {big}Request {{ pub ask: {name}.{big}Ask }}\n\n@derive(std.Json)\nstruct {big}Reply {{ pub id: i64, pub ok: {name}.{} }}\n",
            call.answer
        );
        arms += &format!(
            "        \"{0}\" => {{\n            let request = std.json.decode<{big}Request>(line) catch {{ bad => return refuse(head.id, bad.format()) }}\n            \
             std.json.encode({big}Reply {{ id: head.id, ok: {name}.{0}(request.ask) }})\n        }}\n",
            call.name
        );
    }
    format!(
        r#"{NOTE}/// Answers one JSON request per line, and keeps nothing between them.
namespace {name}.serve

@derive(std.Json)
struct Head {{ pub id: i64, pub call: str }}

@derive(std.Json)
struct Refusal {{ pub id: i64, pub why: str }}

@derive(std.Json)
struct Fingerprint {{ pub id: i64, pub ok: str }}
{wrappers}
priv fn refuse(id: i64, why: str) -> str {{ std.json.encode(Refusal {{ id: id, why: why.clone() }}) }}

pub fn answer(line: str) -> str {{
    let head = std.json.decode<Head>(line) catch {{ bad => return refuse(0, bad.format()) }}
    match head.call {{
        "contract" => std.json.encode(Fingerprint {{ id: head.id, ok: "{}" }}),
{arms}        _ => refuse(head.id, "There is no such call."),
    }}
}}

pub fn main() -> u8 needs {{ std.sys.Stdio }} {{
    let held = std.bytes.Bytes.new()
    let looked: u64 = 0
    loop {{
        let end = std.bytes.find_byte(held, looked, held.len(), '\n')
        if end >= held.len() {{
            looked = held.len()
            if (std.sys.Stdio.read_in(mut held) ?? 0) == 0 {{ return 0 }}
            continue
        }}
        let line = std.text.from_utf8_lossy(held.view_of()[0..end])
        let rest = held.view_of()[end + 1..].to_vec()
        held.clear()
        held.push_bytes(rest)
        looked = 0
        if (try std.sys.Stdio.write_out("${{answer(line)}}\n")) is .Err(_) {{ return 1 }}
    }}
}}
"#,
        c.fingerprint()
    )
}

/// The simplest value of a type, so that a new part compiles before it does anything.
fn blank(c: &Contract, t: &Type) -> String {
    match t {
        Type::Maybe(_) => ".None".into(),
        Type::List(_) => "[]".into(),
        Type::One(Base::Bool) => "false".into(),
        Type::One(Base::Int) => "0".into(),
        Type::One(Base::Float) => "0.0".into(),
        Type::One(Base::Text) => "\"\"".into(),
        Type::One(Base::Named(n)) => match (c.choice(n), c.record(n)) {
            (Some(choice), _) => format!(".{}", pascal(&choice.values[0])),
            (_, Some(r)) => {
                let fields: Vec<String> = r.fields.iter().map(|f| format!("{}: {}", f.name, blank(c, &f.ty))).collect();
                format!("{n} {{ {} }}", fields.join(", "))
            }
            _ => String::new(),
        },
    }
}

pub fn starter(c: &Contract, p: &Part) -> String {
    let mut out =
        format!("/// The rules of `{}`. They only see what they are given, and only answer.\nnamespace {}\n", c.app, package_name(c, p));
    for call in &p.calls {
        let answer = blank(c, &Type::One(Base::Named(call.answer.clone())));
        out += &format!("\n{}pub fn {}(ask: {}) -> {} {{\n    {answer}\n}}\n", docs(&call.docs, ""), call.name, call.ask.name, call.answer);
    }
    out
}

pub fn tests(c: &Contract, p: &Part) -> String {
    let mut out = format!("namespace {}\n", package_name(c, p));
    for call in &p.calls {
        let fields: Vec<String> = call.ask.fields.iter().map(|f| format!("{}: {}", f.name, blank(c, &f.ty))).collect();
        let answer = blank(c, &Type::One(Base::Named(call.answer.clone())));
        out += &format!(
            "\ntest \"{} answers\" {{\n    assert {}({} {{ {} }}) == {answer}\n}}\n",
            call.name,
            call.name,
            call.ask.name,
            fields.join(", ")
        );
    }
    out
}
