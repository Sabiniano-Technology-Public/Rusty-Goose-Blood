//! The checksums of a ledger. Each covers its line and the checksum before, so a line can't be changed, left out or
//! moved without all that follow no longer fitting.
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{self, BufRead, BufReader},
    path::Path,
};

/// `,"check":"` and 32 digits and `"}`, at the end of a line.
const KEY: &[u8] = b",\"check\":\"";
const DIGITS: usize = 32;
const TAIL: usize = KEY.len() + DIGITS + 2;

// A damaged checksum key or trailer must never silently downgrade a new line to legacy.
fn legacy(line: &[u8]) -> bool {
    use serde::de::IgnoredAny;
    #[derive(Deserialize)]
    #[serde(untagged, deny_unknown_fields)]
    #[allow(dead_code)]
    enum Legacy {
        Event { seq: u64, at: i64, event: IgnoredAny },
        Snapshot { snapshot: bool, seq: u64, at: i64, state: IgnoredAny },
    }
    matches!(serde_json::from_slice(line), Ok(Legacy::Event { .. } | Legacy::Snapshot { snapshot: true, .. }))
}

pub(crate) fn next_seq(last: u64) -> io::Result<u64> {
    last.checked_add(1).ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "ledger sequence exhausted"))
}

/// Follows the checksums from line to line.
#[derive(Clone, Default)]
pub(crate) struct Chain {
    last: String,
}

impl Chain {
    fn sum(&self, body: &[u8]) -> String {
        let sum = Sha256::new().chain_update(self.last.as_bytes()).chain_update(body).finalize();
        sum.iter().take(DIGITS / 2).map(|b| format!("{b:02x}")).collect()
    }

    /// Adds the checksum to an object in JSON, and the end of the line. It only counts after `commit`.
    pub fn seal(&self, mut body: Vec<u8>) -> (Vec<u8>, Self) {
        let last = self.sum(&body);
        body.pop();
        body.extend_from_slice(KEY);
        body.extend_from_slice(last.as_bytes());
        body.extend_from_slice(b"\"}\n");
        (body, Self { last })
    }

    /// Checks a line without its end. Lines from before 0.4 have no checksum, but none may follow one that has.
    pub fn follow(&mut self, line: &[u8]) -> Result<(), &'static str> {
        let Some((body, tail)) = line.len().checked_sub(TAIL).map(|at| line.split_at(at)).filter(|(_, t)| t.starts_with(KEY)) else {
            return if self.last.is_empty() && legacy(line) { Ok(()) } else { Err("its checksum is missing") };
        };
        let sum = self.sum(&[body, b"}"].concat());
        if !tail.ends_with(b"\"}") || &tail[KEY.len()..TAIL - 2] != sum.as_bytes() {
            return Err("its checksum doesn't fit, so this line or one before was changed");
        }
        self.last = sum;
        Ok(())
    }

    /// Goes on from a snapshot, which names the checksum before it.
    pub fn from(last: String) -> Self {
        Self { last }
    }

    pub fn last(&self) -> &str {
        &self.last
    }
}

/// What `verify` found in a ledger.
#[derive(Debug, PartialEq)]
pub struct Verified {
    /// The number of the first event in the file, or of the one after the snapshot.
    pub first: u64,
    /// The number of the last event.
    pub last: u64,
    /// When the last line was written, in milliseconds since 1970.
    pub at: i64,
    /// How many lines are from before 0.4 and have no checksum.
    pub unchecked: u64,
    /// The checksum of the last line. Kept elsewhere, it proves later that nothing up to here was changed.
    pub check: String,
    /// Whether the last line was cut off. Opening the ledger removes it.
    pub cut_off: bool,
}

/// The parts of a line that all ledgers have.
#[derive(Deserialize)]
pub(crate) struct Outline {
    #[serde(default)]
    pub snapshot: bool,
    #[serde(default)]
    pub before: String,
    seq: u64,
    at: i64,
}

/// Checks a ledger without knowing what its events mean, and without changing it. An app may have it open.
pub fn verify(path: impl AsRef<Path>) -> io::Result<Verified> {
    let path = path.as_ref();
    let mut reader = BufReader::new(File::open(path)?);
    let mut found = Verified { first: 0, last: 0, at: 0, unchecked: 0, check: String::new(), cut_off: false };
    let mut chain = Chain::default();
    let mut line = Vec::new();
    for number in 1_u64.. {
        line.clear();
        if reader.read_until(b'\n', &mut line)? == 0 {
            break;
        }
        if line.pop() != Some(b'\n') {
            found.cut_off = true;
            break;
        }
        let bad = |why: String| io::Error::new(io::ErrorKind::InvalidData, format!("{}: line {number}: {why}", path.display()));
        let outline: Outline = serde_json::from_slice(&line).map_err(|e| bad(e.to_string()))?;
        if number == 1 && outline.snapshot {
            chain = Chain::from(outline.before);
            found.first = next_seq(outline.seq)?;
        } else if number == 1 {
            found.first = outline.seq;
        }
        if number > 1 && outline.snapshot {
            return Err(bad("unexpected snapshot".into()));
        }
        let expected = next_seq(found.last)?;
        if !outline.snapshot && outline.seq != expected {
            return Err(bad(format!("expected event {}, found {}", expected, outline.seq)));
        }
        let before = chain.last().to_string();
        chain.follow(&line).map_err(|e| bad(e.into()))?;
        found.unchecked += u64::from(before == chain.last());
        (found.last, found.at) = (outline.seq, outline.at);
    }
    found.check = chain.last().into();
    Ok(found)
}
