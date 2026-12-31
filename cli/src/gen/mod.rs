//! Writes the code between the languages. Each function returns a file as text and touches nothing.
pub mod blood;
pub mod goose;
pub mod rust;

use crate::contract::{Base, Contract, Language, Type, pascal};
use std::path::PathBuf;

/// A file of an app, with its place below the app's folder.
#[derive(Debug, PartialEq)]
pub struct File {
    pub path: PathBuf,
    pub text: String,
}

/// The first line of every generated file.
const NOTE: &str = "// Written by `rgb gen` from app.rgb. Changes here are lost.\n";

fn file(path: impl Into<PathBuf>, text: String) -> File {
    File { path: path.into(), text }
}

fn docs(lines: &[String], indent: &str) -> String {
    lines.iter().map(|l| format!("{indent}/// {l}").trim_end().to_string() + "\n").collect()
}

/// The files that belong to the contract, and are written again whenever it changes.
pub fn generated(c: &Contract) -> Vec<File> {
    let mut out = vec![file("src/contract.rs", rust::contract(c))];
    for p in &c.parts {
        match p.language {
            Language::Blood => {
                out.push(file(format!("{}/contract.blood", p.name), blood::contract(c, p)));
                out.push(file(format!("{}/serve.blood", p.name), blood::serve(c, p)));
            }
            Language::Goose => {
                out.push(file(format!("{}/contract.goose", p.name), goose::contract(c, p)));
                out.push(file(format!("{}/serve.goose", p.name), goose::serve(c, p)));
            }
        }
    }
    out
}

/// The files that a new part starts with. They are the person's own, and never written again.
pub fn starters(c: &Contract) -> Vec<File> {
    let mut out = Vec::new();
    for p in &c.parts {
        match p.language {
            Language::Blood => {
                out.push(file(format!("{}/package.blood", p.name), blood::package(c, p)));
                out.push(file(format!("{0}/{0}.blood", p.name), blood::starter(c, p)));
                out.push(file(format!("{0}/{0}_tests.blood", p.name), blood::tests(c, p)));
            }
            Language::Goose => {
                out.push(file(format!("{0}/{0}.goose", p.name), goose::starter(p)));
                out.push(file(format!("{0}/tests.goose", p.name), goose::tests(p)));
            }
        }
    }
    out
}
