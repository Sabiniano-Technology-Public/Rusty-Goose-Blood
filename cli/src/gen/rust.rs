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
    let mut out =
        format!("{NOTE}#![allow(dead_code)]\nuse rusty_goose_blood::{{Part, Trouble}};\nuse serde::{{Deserialize, Serialize}};\n");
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
             pub async fn start() -> Result<Self, Trouble> {{\n        let part = Part::new(\"{}\", \"{}\", {});\n        part.check().await?;\n        Ok(Self(part))\n    }}\n",
            docs(&p.docs, ""),
            p.name,
            c.fingerprint(),
            p.may_read
        );
        for call in &p.calls {
            out += &format!(
                "\n{}    pub async fn {}(&self, ask: &{}) -> Result<{}, Trouble> {{\n        self.0.ask(\"{}\", ask).await\n    }}\n",
                docs(&call.docs, "    "),
                call.name,
                call.ask.name,
                call.answer,
                call.name
            );
        }
        out += "}\n";
    }
    out
}
