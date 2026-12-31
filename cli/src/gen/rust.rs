//! The Rust side: the types, and a client for each part.
use super::*;

fn base(b: &Base) -> String {
    match b {
        Base::Bool => "bool".into(),
        Base::Int => "i64".into(),
        Base::Float => "f64".into(),
        Base::Text => "String".into(),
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

pub fn contract(c: &Contract) -> String {
    let mut out = format!(
        "{NOTE}#![allow(dead_code)]\nuse rusty_goose_blood::{{Part, Raw, Stats, Trouble}};\nuse serde::{{Deserialize, Serialize}};\n"
    );
    for choice in &c.choices {
        out += &format!(
            "\n{}#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]\npub enum {} {{\n",
            docs(&choice.docs, ""),
            choice.name
        );
        for v in &choice.values {
            out += &format!("    #[serde(rename = \"{v}\")]\n    {},\n", pascal(v));
        }
        out += "}\n";
    }
    for r in c.records.iter().chain(c.parts.iter().flat_map(|p| &p.calls).map(|call| &call.ask)) {
        out += &format!("\n{}#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]\npub struct {} {{\n", docs(&r.docs, ""), r.name);
        for f in &r.fields {
            out += &format!("{}    pub {}: {},\n", docs(&f.docs, "    "), f.name, ty(&f.ty));
        }
        out += "}\n";
    }
    for p in &c.parts {
        let name = pascal(&p.name);
        out += &format!(
            "\n{}#[derive(Clone)]\npub struct {name}(Part);\n\nimpl {name} {{\n    /// Starts the part, and fails if it was built from another contract.\n    \
             pub async fn start() -> Result<Self, Trouble> {{\n        let part = Part::new(\"{}\", \"{}\", {});\n        part.check().await?;\n        Ok(Self(part))\n    }}\n\n    /// What the part has done so far, for monitoring.\n    \
             pub fn stats(&self) -> Stats {{\n        self.0.stats()\n    }}\n",
            docs(&p.docs, ""),
            p.name,
            c.fingerprint(),
            p.may_read
        );
        for call in &p.calls {
            let raw: Vec<_> = call.raw().filter(|_| p.language == Language::Goose).collect();
            let body = if raw.is_empty() {
                format!("        self.0.ask(\"{}\", ask, &[]).await\n", call.name)
            } else {
                // Long lists of numbers go as they are in memory, which is many times faster than JSON.
                let (mut types, mut values, mut blocks) = (String::new(), String::new(), String::new());
                for f in &call.ask.fields {
                    match raw.iter().position(|r| r.name == f.name) {
                        Some(k) => {
                            types += &format!("            {}: Block,\n", f.name);
                            values += &format!("{}: Block {{ raw: {k} }}, ", f.name);
                            let kind = if f.ty == Type::List(Base::Float) { "Floats" } else { "Ints" };
                            blocks += &format!("Raw::{kind}(&ask.{}), ", f.name);
                        }
                        None => {
                            types += &format!("            {}: &'a {},\n", f.name, ty(&f.ty));
                            values += &format!("{0}: &ask.{0}, ", f.name);
                        }
                    }
                }
                let life = if raw.len() == call.ask.fields.len() { "" } else { "<'a>" };
                format!(
                    "        #[derive(Serialize)]\n        struct Block {{\n            raw: usize,\n        }}\n        #[derive(Serialize)]\n        \
                     struct Short{life} {{\n{types}        }}\n        let short = Short {{ {}}};\n        self.0.ask(\"{}\", &short, &[{}]).await\n",
                    values.trim_end_matches(", ").to_string() + " ",
                    call.name,
                    blocks.trim_end_matches(", ")
                )
            };
            out += &format!(
                "\n{}    pub async fn {}(&self, ask: &{}) -> Result<{}, Trouble> {{\n{body}    }}\n",
                docs(&call.docs, "    "),
                call.name,
                call.ask.name,
                call.answer
            );
        }
        out += "}\n";
    }
    out
}
