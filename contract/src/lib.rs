//! Reads `app.rgb`: the types and calls that all three languages share.
#![allow(missing_docs, reason = "the fields are named like the words in the contract")]
use std::{collections::HashSet, fmt};

/// Everything the contract says, in its order.
#[derive(Debug, Default)]
pub struct Contract {
    /// The name of the app.
    pub app: String,
    /// Its choices.
    pub choices: Vec<Choice>,
    /// Its records, without those that hold what a call is given.
    pub records: Vec<Record>,
    /// Its parts.
    pub parts: Vec<Part>,
}

#[derive(Debug)]
pub struct Choice {
    pub docs: Vec<String>,
    pub name: String,
    pub values: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Record {
    pub docs: Vec<String>,
    pub name: String,
    pub fields: Vec<Field>,
}

#[derive(Clone, Debug)]
pub struct Field {
    pub docs: Vec<String>,
    pub name: String,
    pub ty: Type,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Type {
    One(Base),
    Maybe(Base),
    List(Base),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Base {
    Bool,
    Int,
    Float,
    Text,
    /// A choice or a record.
    Named(String),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Language {
    Blood,
    Goose,
}

#[derive(Debug)]
pub struct Part {
    pub docs: Vec<String>,
    pub name: String,
    pub language: Language,
    /// `may read files`: the sandbox lets it open files for reading.
    pub may_read: bool,
    pub calls: Vec<Call>,
}

#[derive(Debug)]
pub struct Call {
    pub docs: Vec<String>,
    pub name: String,
    /// What is given, as a record named after the call: `judge` gets a `JudgeAsk`.
    pub ask: Record,
    /// The record that comes back.
    pub answer: String,
}

/// What is wrong, and where.
#[derive(Debug, PartialEq)]
pub struct Wrong {
    pub line: usize,
    pub why: String,
}

impl fmt::Display for Wrong {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "app.rgb:{}: {}", self.line, self.why)
    }
}

type Result<T> = std::result::Result<T, Wrong>;

/// `stand_down` as `StandDown`.
pub fn pascal(name: &str) -> String {
    name.split('_').filter_map(|w| w.split_at_checked(1)).map(|(a, b)| a.to_uppercase() + b).collect()
}

/// Names that at least one of the three compilers refuses for a field or a function. Those of Blood 0.0.28 and
/// Goose v2026.8 were found by trying, those of Rust are from its reference.
const RESERVED: &str = " abstract as async await become block bool box break const continue crate defer do dyn else ensures enum export \
    extern f32 f64 false final fn for gen guard i8 i16 i32 i64 if impl import in let loop macro main match mod move mut namespace null \
    override pad priv pub recur recursive ref region requires return reusable self simd static struct super test thread_fn trait true \
    try type typeof u8 u16 u32 u64 unsafe unsized use var varint virtual where while yield ";
/// Names of types that the generated code uses itself.
const TAKEN: &str = " Box Err Map None Ok Option Part Result Room Self Set Some String Trouble Vec ";
/// Names of files in a part's folder, of Goose's own modules, and of folders in an app.
const FILES: &str = " base64 binary build contract csv data dictionary exception ffi host json mat math os path quat regex serve \
    slice_pool slot_pool src std target tests time vec ";

fn listed(list: &str, name: &str) -> bool {
    list.contains(&format!(" {name} "))
}

#[derive(Clone, Debug, PartialEq)]
enum Token {
    Word(String),
    Sign(&'static str),
    Doc(String),
    End,
}

impl fmt::Display for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Word(w) => write!(f, "`{w}`"),
            Self::Sign(s) => write!(f, "`{s}`"),
            Self::Doc(_) => f.write_str("a description"),
            Self::End => f.write_str("the end"),
        }
    }
}

fn tokens(text: &str) -> Result<Vec<(usize, Token)>> {
    let mut out = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let line_number = i + 1;
        let mut rest = line.trim_start();
        while !rest.is_empty() {
            if let Some(doc) = rest.strip_prefix("///") {
                out.push((line_number, Token::Doc(doc.trim().into())));
                break;
            }
            if rest.starts_with("//") {
                break;
            }
            let word = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_alphanumeric() || c == '_').len();
            let used = if word > 0 {
                out.push((line_number, Token::Word(rest[..word].into())));
                word
            } else if let Some(sign) = ["->", "{", "}", "(", ")", "[", "]", ",", ":", "?"].into_iter().find(|s| rest.starts_with(s)) {
                out.push((line_number, Token::Sign(sign)));
                sign.len()
            } else {
                let c = rest.chars().next().unwrap_or(' ');
                return Err(Wrong { line: line_number, why: format!("`{c}` has no meaning here") });
            };
            rest = rest[used..].trim_start();
        }
    }
    out.push((text.lines().count().max(1), Token::End));
    Ok(out)
}

struct Reader {
    tokens: Vec<(usize, Token)>,
    at: usize,
    /// Where each name was declared, for messages about what is only known at the end.
    lines: Vec<(String, usize)>,
}

impl Reader {
    fn peek(&self) -> &Token {
        &self.tokens[self.at].1
    }

    fn next(&mut self) -> Token {
        let token = self.tokens[self.at].1.clone();
        self.at = (self.at + 1).min(self.tokens.len() - 1);
        token
    }

    /// An error at the token that was read last.
    fn wrong<T>(&self, why: impl Into<String>) -> Result<T> {
        Err(Wrong { line: self.tokens[self.at.saturating_sub(1)].0, why: why.into() })
    }

    fn eat(&mut self, sign: &'static str) -> bool {
        let there = *self.peek() == Token::Sign(sign);
        if there {
            self.next();
        }
        there
    }

    fn expect(&mut self, sign: &'static str) -> Result<()> {
        match self.next() {
            Token::Sign(s) if s == sign => Ok(()),
            other => self.wrong(format!("expected `{sign}`, found {other}")),
        }
    }

    fn word(&mut self, what: &str) -> Result<String> {
        match self.next() {
            Token::Word(w) => Ok(w),
            other => self.wrong(format!("expected {what}, found {other}")),
        }
    }

    fn docs(&mut self) -> Vec<String> {
        let mut out = Vec::new();
        while let Token::Doc(_) = self.peek() {
            if let Token::Doc(line) = self.next() {
                out.push(line);
            }
        }
        out
    }

    /// A name such as `stand_down`.
    fn small(&mut self, what: &str) -> Result<String> {
        let name = self.word(what)?;
        let plain = name.starts_with(|c: char| c.is_ascii_lowercase())
            && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
            && !name.ends_with('_')
            && !name.contains("__");
        if !plain {
            return self.wrong(format!("{what} is written like `stand_down`, not `{name}`"));
        }
        if listed(RESERVED, &name) {
            return self.wrong(format!("`{name}` is a reserved word in Rust, Goose or Blood"));
        }
        Ok(name)
    }

    /// A name such as `StandDown`.
    fn big(&mut self, what: &str) -> Result<String> {
        let name = self.word(what)?;
        if !name.starts_with(|c: char| c.is_ascii_uppercase()) || name.contains('_') {
            return self.wrong(format!("{what} is written like `StandDown`, not `{name}`"));
        }
        if listed(TAKEN, &name)
            || name.ends_with("Ask")
            || name.ends_with("Out")
            || name.strip_prefix("New").is_some_and(|n| n.starts_with(char::is_uppercase))
        {
            return self.wrong(format!("the name `{name}` is needed for the generated code"));
        }
        Ok(name)
    }

    fn base(&mut self) -> Result<Base> {
        let name = self.word("a type")?;
        Ok(match name.as_str() {
            "bool" => Base::Bool,
            "int" => Base::Int,
            "float" => Base::Float,
            "text" => Base::Text,
            _ if name.starts_with(|c: char| c.is_ascii_uppercase()) => Base::Named(name),
            _ => return self.wrong(format!("there is no type `{name}`. There are bool, int, float, text, and your own")),
        })
    }

    fn ty(&mut self) -> Result<Type> {
        if self.eat("[") {
            if *self.peek() == Token::Sign("[") {
                self.next();
                return self.wrong("a list can't hold lists. Put the inner one into a record");
            }
            let base = self.base()?;
            if self.eat("?") {
                return self.wrong("a list can't hold optional values. Put them into a record");
            }
            self.expect("]")?;
            if self.eat("?") {
                return self.wrong("a list can't be optional. Use an empty one");
            }
            return Ok(Type::List(base));
        }
        let base = self.base()?;
        Ok(if self.eat("?") { Type::Maybe(base) } else { Type::One(base) })
    }

    /// `name: type` until `end`, with commas between them or not.
    fn fields(&mut self, end: &'static str) -> Result<Vec<Field>> {
        let mut fields: Vec<Field> = Vec::new();
        loop {
            let docs = self.docs();
            if self.eat(end) {
                return Ok(fields);
            }
            let name = self.small("a field")?;
            if fields.iter().any(|f| f.name == name) {
                return self.wrong(format!("`{name}` is there twice"));
            }
            self.expect(":")?;
            fields.push(Field { docs, name, ty: self.ty()? });
            self.eat(",");
        }
    }

    fn declare(&mut self, name: &str) -> Result<()> {
        if let Some((_, line)) = self.lines.iter().find(|(n, _)| n == name) {
            return self.wrong(format!("`{name}` is already the name of something in line {line}"));
        }
        self.lines.push((name.into(), self.tokens[self.at.saturating_sub(1)].0));
        Ok(())
    }

    fn choice(&mut self, docs: Vec<String>) -> Result<Choice> {
        let name = self.big("a choice")?;
        self.declare(&name)?;
        self.expect("{")?;
        let mut values: Vec<String> = Vec::new();
        loop {
            self.docs();
            if self.eat("}") {
                break;
            }
            let value = self.small("a value")?;
            if values.iter().any(|v| pascal(v) == pascal(&value)) {
                return self.wrong(format!("`{value}` is there twice"));
            }
            values.push(value);
            self.eat(",");
        }
        if values.is_empty() {
            return self.wrong(format!("`{name}` needs a value"));
        }
        Ok(Choice { docs, name, values })
    }

    fn part(&mut self, docs: Vec<String>) -> Result<Part> {
        let name = self.small("a part")?;
        if listed(FILES, &name) {
            return self.wrong(format!("a part can't be called `{name}`, because a file, folder or module has this name"));
        }
        self.declare(&pascal(&name))?;
        let language = match (self.word("`in`")?.as_str(), self.word("`blood` or `goose`")?.as_str()) {
            ("in", "blood") => Language::Blood,
            ("in", "goose") => Language::Goose,
            _ => return self.wrong("a part is written `in blood` or `in goose`. Rust is the app itself"),
        };
        let may_read = matches!(self.peek(), Token::Word(w) if w == "may");
        if may_read {
            for expected in ["may", "read", "files"] {
                if self.word("`may read files`")? != expected {
                    return self.wrong("the only thing that a part can be allowed is `may read files`");
                }
            }
            if language == Language::Blood {
                return self.wrong("rules in Blood only see what they are given, so they can't be allowed to read files");
            }
        }
        self.expect("{")?;
        let mut calls = Vec::new();
        loop {
            let docs = self.docs();
            if self.eat("}") {
                break;
            }
            let call = self.small("a call")?;
            if call == name || call == "contract" || call == "check" || call == "stats" || call == "start" {
                return self.wrong(format!("a call can't be named `{call}` here"));
            }
            let given = pascal(&call);
            // Calls share their names across parts, because each gives its name to a record.
            self.declare(&format!("{given}Ask"))?;
            self.expect("(")?;
            let fields = self.fields(")")?;
            self.expect("->")?;
            let Base::Named(answer) = self.base()? else { return self.wrong("a call answers with a record, so that it can grow") };
            calls.push(Call { docs, name: call, ask: Record { docs: Vec::new(), name: format!("{given}Ask"), fields }, answer });
        }
        if calls.is_empty() {
            return self.wrong(format!("`{name}` needs a call"));
        }
        Ok(Part { docs, name, language, may_read, calls })
    }
}

impl Contract {
    /// Reads and checks a contract.
    pub fn read(text: &str) -> Result<Self> {
        let mut r = Reader { tokens: tokens(text)?, at: 0, lines: Vec::new() };
        r.docs();
        if r.word("`app` and its name")? != "app" {
            return r.wrong("a contract begins with `app` and its name");
        }
        let mut c = Self { app: r.small("an app")?, ..Self::default() };
        loop {
            let docs = r.docs();
            match r.next() {
                Token::End => break,
                Token::Word(w) if w == "choice" => c.choices.push(r.choice(docs)?),
                Token::Word(w) if w == "record" => {
                    let name = r.big("a record")?;
                    r.declare(&name)?;
                    r.expect("{")?;
                    c.records.push(Record { docs, name, fields: r.fields("}")? });
                }
                Token::Word(w) if w == "part" => c.parts.push(r.part(docs)?),
                other => return r.wrong(format!("expected `choice`, `record` or `part`, found {other}")),
            }
        }
        c.check(&r.lines)?;
        Ok(c)
    }

    fn check(&self, lines: &[(String, usize)]) -> Result<()> {
        let line = |name: &str| lines.iter().find(|(n, _)| n == name).map_or(1, |(_, l)| *l);
        let known = |ty: &Type, owner: &str| match ty.base() {
            Base::Named(n) if self.record(n).is_none() && self.choice(n).is_none() => {
                Err(Wrong { line: line(owner), why: format!("`{owner}` uses `{n}`, which is no choice or record") })
            }
            _ => Ok(()),
        };
        for r in &self.records {
            for f in &r.fields {
                known(&f.ty, &r.name)?;
            }
        }
        for call in self.parts.iter().flat_map(|p| &p.calls) {
            let owner = call.ask.name.clone();
            for f in &call.ask.fields {
                known(&f.ty, &owner)?;
            }
            if self.record(&call.answer).is_none() {
                return Err(Wrong {
                    line: line(&owner),
                    why: format!("`{}` answers with `{}`, which is no record", call.name, call.answer),
                });
            }
        }
        for r in &self.records {
            // What the record holds, without the record itself, must not lead back to it.
            if r.fields.iter().any(|f| self.reach([&f.ty]).contains(&r.name)) {
                return Err(Wrong { line: line(&r.name), why: format!("`{}` contains itself", r.name) });
            }
        }
        Ok(())
    }

    pub fn record(&self, name: &str) -> Option<&Record> {
        self.records.iter().find(|r| r.name == name)
    }

    pub fn choice(&self, name: &str) -> Option<&Choice> {
        self.choices.iter().find(|c| c.name == name)
    }

    /// The names of the choices and records that are needed for these types.
    pub fn reach<'a>(&'a self, types: impl IntoIterator<Item = &'a Type>) -> HashSet<String> {
        let mut found = HashSet::new();
        let mut open: Vec<&Type> = types.into_iter().collect();
        while let Some(ty) = open.pop() {
            if let Base::Named(name) = ty.base()
                && found.insert(name.clone())
                && let Some(record) = self.record(name)
            {
                open.extend(record.fields.iter().map(|f| &f.ty));
            }
        }
        found
    }

    /// Changes whenever programs built from the contract would no longer understand each other.
    pub fn fingerprint(&self) -> String {
        // The number is that of the protocol between app and parts.
        let mut text = String::from("protocol 2\n");
        let fields = |fields: &[Field]| fields.iter().map(|f| format!("{}:{:?},", f.name, f.ty)).collect::<String>();
        for c in &self.choices {
            text += &format!("choice {}{:?}\n", c.name, c.values);
        }
        for r in &self.records {
            text += &format!("record {}({})\n", r.name, fields(&r.fields));
        }
        for p in &self.parts {
            for c in &p.calls {
                text += &format!("call {}.{}({}){}\n", p.name, c.name, fields(&c.ask.fields), c.answer);
            }
        }
        // FNV-1a. It guards against old builds, not against attackers.
        format!("{:016x}", text.bytes().fold(0xcbf29ce484222325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100000001b3)))
    }
}

impl Call {
    /// The arguments that travel as bytes instead of JSON, if the part is in Goose: long lists of numbers.
    pub fn raw(&self) -> impl Iterator<Item = &Field> {
        self.ask.fields.iter().filter(|f| matches!(f.ty, Type::List(Base::Float | Base::Int)))
    }
}

impl Type {
    pub fn base(&self) -> &Base {
        let (Self::One(base) | Self::Maybe(base) | Self::List(base)) = self;
        base
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = "/// Watches.\napp watch\nchoice Verdict { page, stand_down }\n/// One.\nrecord Reading {\n  /// Time.\n  ms: float // here\n  note: text?\n}\n\
        record Answer { verdict: Verdict, list: [Reading] }\npart rules in blood { judge(readings: [Reading], limit: float) -> Answer }";

    fn why(text: &str) -> String {
        Contract::read(text).unwrap_err().to_string()
    }

    #[test]
    fn a_good_contract_is_read() {
        let c = Contract::read(GOOD).unwrap();
        assert_eq!((c.app.as_str(), c.records.len(), c.parts[0].language), ("watch", 2, Language::Blood));
        assert_eq!(c.records[0].fields[0].docs, ["Time."]);
        assert_eq!(c.records[0].fields[1].ty, Type::Maybe(Base::Text));
        assert_eq!(c.parts[0].calls[0].ask.name, "JudgeAsk");
        assert_eq!(pascal("stand_down"), "StandDown");
    }

    #[test]
    fn the_fingerprint_changes_with_the_meaning_only() {
        let print = |text: &str| Contract::read(text).unwrap().fingerprint();
        let one = print(GOOD);
        assert_eq!(one, print(&GOOD.replace("/// Time.", "// Now.").replace("app watch", "\n\napp other")));
        for (from, to) in
            [("ms: float", "ms: int"), ("text?", "text"), ("page, stand_down", "stand_down, page"), ("limit", "most"), ("judge", "look")]
        {
            assert_ne!(one, print(&GOOD.replace(from, to)), "{from}");
        }
    }

    #[test]
    fn mistakes_are_named_with_their_line() {
        assert_eq!(
            why("app a\nrecord R { x: flaot }"),
            "app.rgb:2: there is no type `flaot`. There are bool, int, float, text, and your own"
        );
        assert_eq!(why("app a\nrecord R {\n type: int }"), "app.rgb:3: `type` is a reserved word in Rust, Goose or Blood");
        assert_eq!(why("app a\nrecord R { x: Q }"), "app.rgb:2: `R` uses `Q`, which is no choice or record");
        assert_eq!(why("app a\nrecord R { x: int }\nrecord R { x: int }"), "app.rgb:3: `R` is already the name of something in line 2");
        assert_eq!(why("app a\nrecord A { b: [B] }\nrecord B { a: A? }"), "app.rgb:2: `A` contains itself");
        assert_eq!(why("app a\nrecord R { x: [[int]] }"), "app.rgb:2: a list can't hold lists. Put the inner one into a record");
        assert_eq!(why("app a\nchoice C { a_1, a1 }"), "app.rgb:2: `a1` is there twice");
        assert_eq!(why("record R {}"), "app.rgb:1: a contract begins with `app` and its name");
        assert_eq!(why("app a\nrecord R { x: int"), "app.rgb:2: expected a field, found the end");
        assert_eq!(
            why("app a\npart p in rust { f() -> R }"),
            "app.rgb:2: a part is written `in blood` or `in goose`. Rust is the app itself"
        );
        assert_eq!(why("app a\npart p in goose { f() -> int }"), "app.rgb:2: a call answers with a record, so that it can grow");
        let part = |allowed: &str| format!("app a\nrecord R {{}}\npart p in {allowed} {{ f() -> R }}");
        assert_eq!(why(&part("goose may write files")), "app.rgb:3: the only thing that a part can be allowed is `may read files`");
        assert!(why(&part("blood may read files")).contains("only see what they are given"));
        assert!(Contract::read(&part("goose may read files")).unwrap().parts[0].may_read);
        assert_eq!(why("app a\n@"), "app.rgb:2: `@` has no meaning here");
        assert_eq!(why(""), "app.rgb:1: expected `app` and its name, found the end");
    }
}
