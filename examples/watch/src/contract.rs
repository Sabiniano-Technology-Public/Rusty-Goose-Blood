// Written by `rgb gen` from app.rgb. Changes here are lost.
#![allow(dead_code)]
use rusty_goose_blood::{Part, Raw, Stats, Trouble};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Step {
    #[serde(rename = "nothing")]
    Nothing,
    #[serde(rename = "open")]
    Open,
    #[serde(rename = "close")]
    Close,
}

/// One look at a service.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Reading {
    pub ms: f64,
    pub failed: bool,
}

/// The last readings of a service in a few numbers.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Summary {
    pub count: i64,
    pub failures: i64,
    /// How many of the newest readings failed, or worked, without a break.
    pub failed_in_a_row: i64,
    pub worked_in_a_row: i64,
    /// Of those that worked: half were faster than this. Missing if none worked.
    pub typical_ms: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Decision {
    pub step: Step,
    pub why: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SummariseAsk {
    pub readings: Vec<Reading>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct JudgeAsk {
    pub summary: Summary,
    pub incident_open: bool,
    pub slow_ms: f64,
}

/// Turns many readings into a summary.
#[derive(Clone)]
pub struct Crunch(Part);

impl Crunch {
    /// Starts the part, and fails if it was built from another contract.
    pub async fn start() -> Result<Self, Trouble> {
        let part = Part::new("crunch", "029b7217c2029681", false);
        part.check().await?;
        Ok(Self(part))
    }

    /// What the part has done so far, for monitoring.
    pub fn stats(&self) -> Stats {
        self.0.stats()
    }

    /// The newest reading comes last.
    pub async fn summarise(&self, ask: &SummariseAsk) -> Result<Summary, Trouble> {
        self.0.ask("summarise", ask, &[]).await
    }
}

/// Decides when someone should be told.
#[derive(Clone)]
pub struct Rules(Part);

impl Rules {
    /// Starts the part, and fails if it was built from another contract.
    pub async fn start() -> Result<Self, Trouble> {
        let part = Part::new("rules", "029b7217c2029681", false);
        part.check().await?;
        Ok(Self(part))
    }

    /// What the part has done so far, for monitoring.
    pub fn stats(&self) -> Stats {
        self.0.stats()
    }

    pub async fn judge(&self, ask: &JudgeAsk) -> Result<Decision, Trouble> {
        self.0.ask("judge", ask, &[]).await
    }
}
