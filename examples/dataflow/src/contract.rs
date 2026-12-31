// Written by `rgb gen` from app.rgb. Changes here are lost.
#![allow(dead_code)]
use rusty_goose_blood::{Part, Raw, Stats, Trouble};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Average {
    pub average: f64,
}

/// What the alarm said last.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Memory {
    pub high: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Notice {
    /// Missing if there is nothing to say. Then no message is sent.
    pub notice: Option<String>,
    pub state: Memory,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AverageOfAsk {
    pub values: Vec<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WatchAsk {
    pub average: f64,
    pub limit: f64,
    pub state: Option<Memory>,
}

#[derive(Clone)]
pub struct Crunch(Part);

impl Crunch {
    /// Starts the part, and fails if it was built from another contract.
    pub async fn start() -> Result<Self, Trouble> {
        let part = Part::new("crunch", "d66965ab48ebe628", false);
        part.check().await?;
        Ok(Self(part))
    }

    /// What the part has done so far, for monitoring.
    pub fn stats(&self) -> Stats {
        self.0.stats()
    }

    pub async fn average_of(&self, ask: &AverageOfAsk) -> Result<Average, Trouble> {
        #[derive(Serialize)]
        struct Block {
            raw: usize,
        }
        #[derive(Serialize)]
        struct Short {
            values: Block,
        }
        let short = Short { values: Block { raw: 0 } };
        self.0.ask("average_of", &short, &[Raw::Floats(&ask.values)]).await
    }
}

#[derive(Clone)]
pub struct Rules(Part);

impl Rules {
    /// Starts the part, and fails if it was built from another contract.
    pub async fn start() -> Result<Self, Trouble> {
        let part = Part::new("rules", "d66965ab48ebe628", false);
        part.check().await?;
        Ok(Self(part))
    }

    /// What the part has done so far, for monitoring.
    pub fn stats(&self) -> Stats {
        self.0.stats()
    }

    /// `state` is what the last call answered, or nothing at the start.
    pub async fn watch(&self, ask: &WatchAsk) -> Result<Notice, Trouble> {
        self.0.ask("watch", ask, &[]).await
    }
}
