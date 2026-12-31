//! A part in Goose. What is given is read as views into the request, so that nothing is copied, and lists can be
//! indexed. Answers own their text and lists, because they are built up: `NewReading` is a `Reading` to be answered.
use super::*;
use rgb_contract::{Field, Part, Record};
use std::collections::BTreeSet;

fn is_record(c: &Contract, b: &Base) -> bool {
    matches!(b, Base::Named(n) if c.record(n).is_some())
}

/// A type as it is given.
fn given(b: &Base) -> String {
    match b {
        Base::Bool => "bool".into(),
        Base::Int => "i64".into(),
        Base::Float => "f64".into(),
        Base::Text => "(const u8[:])".into(),
        Base::Named(n) => n.clone(),
    }
}

fn given_type(t: &Type) -> String {
    match t {
        Type::One(Base::Text) => "const u8[:]".into(),
        Type::One(b) => given(b),
        Type::Maybe(b) => format!("{}?", given(b)),
        Type::List(b) => format!("const {}[:]", given(b)),
    }
}

/// A type as it is answered, inside of another record.
fn made(c: &Contract, b: &Base) -> String {
    match b {
        Base::Text => "u8[]".into(),
        Base::Named(n) if is_record(c, b) => format!("New{n}"),
        _ => given(b),
    }
}

/// How the parts of names are called: `take_float`, `take_list_Reading`.
fn word(b: &Base) -> &str {
    match b {
        Base::Bool => "bool",
        Base::Int => "int",
        Base::Float => "float",
        Base::Text => "text",
        Base::Named(n) => n,
    }
}

fn taker(t: &Type) -> String {
    match t {
        Type::One(b) => format!("take_{}", word(b)),
        Type::Maybe(b) => format!("take_maybe_{}", word(b)),
        Type::List(b) => format!("take_list_{}", word(b)),
    }
}

fn field_docs(f: &Field) -> String {
    f.docs.iter().map(|d| format!("    // {d}\n")).collect()
}

fn record_docs(r: &Record) -> String {
    r.docs.iter().map(|d| format!("// {d}\n")).collect()
}

/// Writes one field of an answer. What is empty in an optional field becomes null.
fn put_field(f: &Field) -> String {
    let n = &f.name;
    let value = match &f.ty {
        Type::One(_) => format!("put(w, v.{n});"),
        Type::List(_) => format!("json::write_array(w) {{ for x in v.{n} {{ put(w, x); }} }};"),
        Type::Maybe(_) => format!("one(w, v.{n}.len); for x in v.{n} {{ put(w, x); }}"),
    };
    format!("        json::write_key(w, \"{n}\"); {value}\n")
}

pub fn contract(c: &Contract, p: &Part) -> String {
    let asked = c.reach(p.calls.iter().flat_map(|call| call.ask.fields.iter().map(|f| &f.ty)));
    let answers: Vec<&Record> = p.calls.iter().filter_map(|call| c.record(&call.answer)).collect();
    let answered = c.reach(answers.iter().flat_map(|r| r.fields.iter().map(|f| &f.ty)));

    let mut out =
        format!("{NOTE}import std;\nimport json;\nimport os;\n\nnamespace contract;\n\nlet FINGERPRINT = \"{}\";\n", c.fingerprint());
    for x in c.choices.iter().filter(|x| asked.contains(&x.name) || answered.contains(&x.name)) {
        let values: Vec<String> = x.values.iter().map(|v| pascal(v)).collect();
        out +=
            &format!("\n{}enum {} {{ {} }}\n", x.docs.iter().map(|d| format!("// {d}\n")).collect::<String>(), x.name, values.join(", "));
    }

    out += "\n// --- What is given: views into the request, which are gone after the call.\n";
    let inputs: Vec<&Record> = c.records.iter().filter(|r| asked.contains(&r.name)).chain(p.calls.iter().map(|call| &call.ask)).collect();
    // Every type that is taken, with what it is made of.
    let mut taken: Vec<Type> = Vec::new();
    for r in &inputs {
        out += &format!("\n{}struct {} {{\n", record_docs(r), r.name);
        for f in &r.fields {
            out += &format!("{}    {}: {},\n", field_docs(f), f.name, given_type(&f.ty));
            for t in [Type::One(f.ty.base().clone()), f.ty.clone()] {
                if !taken.contains(&t) {
                    taken.push(t);
                }
            }
        }
        if r.fields.is_empty() {
            out += "    nothing: bool,\n";
        }
        out += "}\n";
    }

    out += "\n// --- What is answered. Push the value of an optional field, or leave it empty.\n";
    for r in c.records.iter().filter(|r| answered.contains(&r.name)) {
        out += &format!("\n{}struct New{} {{\n", record_docs(r), r.name);
        for f in &r.fields {
            let ty = match &f.ty {
                Type::One(b) => made(c, b),
                Type::Maybe(b) | Type::List(b) => made(c, b) + "[]",
            };
            out += &format!("{}    {}: {ty},\n", field_docs(f), f.name);
        }
        out += "}\n";
    }
    for call in &p.calls {
        let Some(r) = c.record(&call.answer) else { continue };
        out += &format!("\n{}root struct {}Out {{\n", record_docs(r), pascal(&call.name));
        for f in &r.fields {
            let ty = match &f.ty {
                Type::One(Base::Bool) => "bool = false".into(),
                Type::One(Base::Int) => "i64 = 0".into(),
                Type::One(Base::Float) => "f64 = 0.0".into(),
                Type::One(Base::Text) => "u8[>..] = []".into(),
                Type::One(b @ Base::Named(n)) => match c.choice(n) {
                    Some(x) => format!("{n} = {n}.{}", pascal(&x.values[0])),
                    // Push exactly one: a record can't be changed once it holds text of its own length.
                    None => format!("{}[>..] = []", made(c, b)),
                },
                Type::Maybe(b) | Type::List(b) => format!("{}[>..] = []", made(c, b)),
            };
            out += &format!("{}    {}: {ty},\n", field_docs(f), f.name);
        }
        if r.fields.is_empty() {
            out += "    nothing: bool = false,\n";
        }
        out += "}\n";
    }

    out += "\n// --- Reading a request.\n\n// Holds what the views point to. `bad` says what doesn't fit the contract.\nroot struct Room {\n    \
            doc: json::Node[>..] = [],\n    decoded: u8[>..] = [],\n    bad: u8[>..] = [],\n";
    let stored: BTreeSet<&str> = taken.iter().filter(|t| !matches!(t, Type::One(_))).map(|t| word(t.base())).collect();
    for name in &stored {
        let ty = taken.iter().find(|t| word(t.base()) == *name).map_or(String::new(), |t| given(t.base()));
        out += &format!("    all_{name}: {ty}[>..] = [],\n");
    }
    out += "    raw_float: f64[>..] = [],\n    raw_int: i64[>..] = [],\n    raw: Block[>..] = [],\n";
    out += "}\n\n// Numbers that came behind the request, as a part of raw_float or raw_int.\nstruct Block { float: bool, from: i64, to: i64 }\n";
    out += RAW;
    out += "\nfn refuse(room: Room&, field: const u8[:], what: const u8[:]) {\n    \
            if room.bad.len == 0 { format(room.bad, field, \" must be \", what); }\n}\n";
    for t in &taken {
        let (name, base) = (taker(t), t.base());
        let one = format!("take_{}", word(base));
        out += &match t {
            Type::One(Base::Bool) => format!(
                "\nfn {name}(n: json::Node?, field: const u8[:], room: Room&) -> bool {{\n    let v, ok = json::as_bool(n);\n    if !ok {{ refuse(room, field, \"a bool\"); }}\n    return v;\n}}\n"
            ),
            Type::One(Base::Int) => format!(
                "\nfn {name}(n: json::Node?, field: const u8[:], room: Room&) -> i64 {{\n    let v, ok = json::as_i64(n);\n    if !ok {{ refuse(room, field, \"an int\"); }}\n    return v;\n}}\n"
            ),
            Type::One(Base::Float) => format!(
                "\nfn {name}(n: json::Node?, field: const u8[:], room: Room&) -> f64 {{\n    let v, ok = json::as_f64(n);\n    if !ok {{ refuse(room, field, \"a float\"); }}\n    return v;\n}}\n"
            ),
            Type::One(Base::Text) => format!(
                "\nfn {name}(n: json::Node?, field: const u8[:], room: Room&) -> const u8[:] {{\n    let v, ok = json::as_string(n);\n    if !ok {{ refuse(room, field, \"a text\"); }}\n    return v;\n}}\n"
            ),
            Type::One(Base::Named(n)) => match (c.choice(n), c.record(n)) {
                (Some(x), _) => {
                    let mut body = String::new();
                    for v in &x.values {
                        body += &format!("    if v == \"{v}\" {{ return {n}.{}; }}\n", pascal(v));
                    }
                    format!(
                        "\nfn {name}(n: json::Node?, field: const u8[:], room: Room&) -> {n} {{\n    let v, _ = json::as_string(n);\n{body}    refuse(room, field, \"a {n}\");\n    return {n}.{};\n}}\n",
                        pascal(&x.values[0])
                    )
                }
                (_, Some(r)) => take_record(r),
                _ => String::new(),
            },
            Type::Maybe(b) => format!(
                "\nfn {name}(n: json::Node?, field: const u8[:], room: Room&) -> {}? {{\n    guard n else {{ return null; }}\n    match n.val {{ Null => {{ return null; }}, _ => {{}}, }}\n    let one = {one}(n, field, room);\n    return room.all_{}.push(one);\n}}\n",
                given(b),
                word(b)
            ),
            Type::List(b @ (Base::Float | Base::Int)) => format!(
                "\nfn {name}(n: json::Node?, field: const u8[:], room: Room&) -> const {0}[:] {{\n    let from = room.all_{1}.len;\n    var ok = false;\n    if n {{\n        \
                 let k, sent = json::as_i64(json::member(n, \"raw\"));\n        \
                 if sent && k >= 0 && k < room.raw.len && room.raw[k].float == {2} {{ return room.raw_{1}[room.raw[k].from..room.raw[k].to]; }}\n        \
                 match n.val {{ Arr => {{ ok = true; }}, _ => {{}}, }}\n        if ok {{ json::each(n) {{ x => let one = {one}(x, field, room); room.all_{1}.push(one); }}; }}\n    }}\n    \
                 if !ok {{ refuse(room, field, \"a list\"); }}\n    return room.all_{1}[from..];\n}}\n",
                given(b),
                word(b),
                *b == Base::Float
            ),
            Type::List(b) => format!(
                "\nfn {name}(n: json::Node?, field: const u8[:], room: Room&) -> const {}[:] {{\n    let from = room.all_{1}.len;\n    var ok = false;\n    if n {{\n        match n.val {{ Arr => {{ ok = true; }}, _ => {{}}, }}\n        if ok {{ json::each(n) {{ x => let one = {one}(x, field, room); room.all_{1}.push(one); }}; }}\n    }}\n    if !ok {{ refuse(room, field, \"a list\"); }}\n    return room.all_{1}[from..];\n}}\n",
                given(b),
                word(b)
            ),
        };
    }
    for call in &p.calls {
        out += &take_record(&call.ask);
    }

    out += "\n// --- Writing an answer.\n\nfn put(w: json::Writer&, v: bool) { json::write_bool(w, v); }\nfn put(w: json::Writer&, v: i64) { json::write_int(w, v); }\n\
            fn put(w: json::Writer&, v: f64) { json::write_number(w, v); }\nfn put(w: json::Writer&, v: const u8[:]) { json::write_string(w, v); }\n\n\
            // An optional field holds nothing or one value.\nfn one(w: json::Writer&, len: i64) {\n    assert(len <= 1);\n    if len == 0 { json::write_null(w); }\n}\n";
    for x in c.choices.iter().filter(|x| answered.contains(&x.name)) {
        let arms: Vec<String> = x.values.iter().map(|v| format!("{} => \"{v}\"", pascal(v))).collect();
        out += &format!("\nfn put(w: json::Writer&, v: {}) {{ json::write_string(w, match v {{ {} }}); }}\n", x.name, arms.join(", "));
    }
    for r in c.records.iter().filter(|r| answered.contains(&r.name)) {
        let body: String = r.fields.iter().map(put_field).collect();
        out += &format!("\nfn put(w: json::Writer&, v: const New{}&) {{\n    json::write_object(w) {{\n{body}    }};\n}}\n", r.name);
    }
    for (call, r) in p.calls.iter().zip(&answers) {
        let mut body = String::new();
        for f in &r.fields {
            match &f.ty {
                Type::One(b) if is_record(c, b) => {
                    body += &format!(
                        "        assert(v.{0}.len == 1);\n        json::write_key(w, \"{0}\"); for x in v.{0} {{ put(w, x); }}\n",
                        f.name
                    );
                }
                _ => body += &put_field(f),
            }
        }
        out += &format!(
            "\nfn put(w: json::Writer&, v: const {}Out&) {{\n    json::write_object(w) {{\n{body}    }};\n}}\n",
            pascal(&call.name)
        );
    }
    out
}

/// Reads what comes behind a request. It must be read in any case, because the next request follows it.
const RAW: &str = r#"
fn read_raw(list: json::Node?, room: Room&) {
    guard list else { return; }
    json::each(list) { item =>
        var float = false;
        var size = -1;
        json::each(item) { x =>
            let kind, named = json::as_string(x);
            if named { float = kind == "float"; }
            let n, counted = json::as_i64(x);
            if counted { size = n; }
        };
        var bytes: u8[>..] = [];
        if size > 0 { read_stdin(bytes, size); }
        if float {
            let from = room.raw_float.len;
            let numbers, ok = from_bytes<f64[>..]>(bytes);
            if ok { room.raw_float.append(numbers); } else { refuse(room, "the block", "readable"); }
            room.raw.push(Block { float: true, from: from, to: room.raw_float.len });
        } else {
            let from = room.raw_int.len;
            let numbers, ok = from_bytes<i64[>..]>(bytes);
            if ok { room.raw_int.append(numbers); } else { refuse(room, "the block", "readable"); }
            room.raw.push(Block { float: false, from: from, to: room.raw_int.len });
        }
    };
}
"#;

/// Lists and optional values are taken first, so that their elements lie side by side.
fn take_record(r: &Record) -> String {
    let mut lines = String::new();
    let mut fields = Vec::new();
    for f in &r.fields {
        lines += &format!("    let the_{0} = {1}(json::member(n, \"{0}\"), \"{2}.{0}\", room);\n", f.name, taker(&f.ty), r.name);
        fields.push(format!("{0}: the_{0}", f.name));
    }
    if fields.is_empty() {
        fields.push("nothing: true".into());
    }
    format!(
        "\nfn take_{0}(n: json::Node?, field: const u8[:], room: Room&) -> {0} {{\n{lines}    return {0} {{ {1} }};\n}}\n",
        r.name,
        fields.join(", ")
    )
}

pub fn serve(c: &Contract, p: &Part) -> String {
    let _ = c;
    let mut calls = String::new();
    for call in &p.calls {
        let big = pascal(&call.name);
        calls += &format!(
            r#"    if call == "{0}" {{
        let given = contract::take_{big}Ask(ask, "ask", room);
        if room.bad.len > 0 {{ refuse(out, id, room.bad); return; }}
        var gives = contract::{big}Out {{ .. }};
        {0}(given, gives);
        json::write_object(w) {{
            json::write_key(w, "id"); json::write_int(w, id);
            json::write_key(w, "ok"); contract::put(w, gives);
        }};
        return;
    }}
"#,
            call.name
        );
    }
    format!(
        r#"{NOTE}// Answers one JSON request per line, and keeps nothing between them.
import std;
import json;
import os;
import contract;
import {0};

fn refuse(out: u8[>..]&, id: i64, why: const u8[:]) {{
    var w = json::Writer {{ out: out, .. }};
    json::write_object(w) {{
        json::write_key(w, "id"); json::write_int(w, id);
        json::write_key(w, "why"); json::write_string(w, why);
    }};
}}

fn answer(line: const u8[:], out: u8[>..]&) {{
    var room = contract::Room {{ .. }};
    let root, err = json::parse(line, room.doc, room.decoded);
    guard root else {{ refuse(out, 0, err); return; }}
    contract::read_raw(json::member(root, "raw"), room);
    let id, _ = json::as_i64(json::member(root, "id"));
    let call, _ = json::as_string(json::member(root, "call"));
    let ask = json::member(root, "ask");
    var w = json::Writer {{ out: out, .. }};
    if call == "contract" {{
        json::write_object(w) {{
            json::write_key(w, "id"); json::write_int(w, id);
            json::write_key(w, "ok"); json::write_string(w, contract::FINGERPRINT);
        }};
        return;
    }}
{calls}    refuse(out, id, "There is no such call.");
}}

fn main() {{
    loop {{
        var line: u8[>..] = [];
        guard read_line(line) else {{ return; }}
        var out: u8[>..] = [];
        answer(line, out);
        out.push('\n');
        write_stdout(out);
        flush_stdout();
        trim_memory();
    }}
}}
"#,
        p.name
    )
}

pub fn starter(p: &Part) -> String {
    let mut out = "import std;\nimport contract;\n".to_string();
    for call in &p.calls {
        let big = pascal(&call.name);
        let docs: String = call.docs.iter().map(|d| format!("// {d}\n")).collect();
        out += &format!("\n{docs}fn {}(ask: const contract::{big}Ask&, out: contract::{big}Out&) {{\n}}\n", call.name);
    }
    out
}

pub fn tests(p: &Part) -> String {
    format!(
        "// `rgb test` runs this. An assert that fails names its line.\nimport std;\nimport contract;\nimport {};\n\nfn main() {{\n    print(\"no tests yet\");\n}}\n",
        p.name
    )
}
