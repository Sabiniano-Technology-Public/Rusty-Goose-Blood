//! A local route switch. Only the selected answer updates the incident state.
use crate::{Result, contract::*};
use serde::Deserialize;
use std::process::Command;

#[derive(Clone, Debug, Deserialize, PartialEq)]
struct Outcome {
    report: Report,
    decision: Decision,
}

fn reference(values: [f64; 4], open: bool) -> Result<Outcome> {
    let input = serde_json::to_string(&(values, open))?;
    let out = Command::new("python3").args(["-I", "-c", include_str!("../python/reference.py"), &input]).output()?;
    if !out.status.success() {
        return Err(format!("Python reference failed: {}", String::from_utf8_lossy(&out.stderr)).into());
    }
    Ok(serde_json::from_slice(&out.stdout)?)
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Route {
    Shadow,
    Rgb,
    Python,
}

impl Route {
    fn select<'a>(&mut self, py: &'a Outcome, rgb: Option<&'a Outcome>) -> Result<&'a Outcome> {
        match (*self, rgb) {
            (Self::Python, None) => Ok(py),
            (Self::Shadow, Some(other)) if py == other => Ok(py),
            (Self::Rgb, Some(other)) if py == other => Ok(other),
            (Self::Rgb, Some(_)) => {
                *self = Self::Python;
                Ok(py)
            }
            _ => Err(format!("Cannot proceed on {self:?}: Python {py:?}, candidate {rgb:?}").into()),
        }
    }
}

pub(super) async fn run() -> Result<()> {
    use Step::{Close, Nothing, Open};
    // Reuse the same batch before and after changing only the candidate limit.
    let edge = [80.0, 81.0, 80.0, 81.0];
    let batches = [
        ([60.0, 80.0, 100.0, 80.0], Nothing),
        ([80.0, 82.0, 80.0, 82.0], Open),
        ([90.0, 60.0, 72.0, 58.0], Close),
        (edge, Open),
        ([60.0, 90.0, 70.0, 80.0], Close),
        (edge, Open),
        ([72.0, 79.0, 63.0, 74.0], Close),
    ];
    let crunch = Crunch::start().await?;
    let rules = Rules::start().await?;
    let mut route = Route::Shadow;
    let mut open = false;
    for (index, (values, expected)) in batches.into_iter().enumerate() {
        let batch = index + 1;
        let py = reference(values, open)?;
        let fault = batch == 6;
        let rgb = if route == Route::Python {
            None
        } else {
            let report = crunch.report(&ReportAsk { values: values.into() }).await?;
            let metric = Metric { value: report.mean, limit: if fault { 81.0 } else { 80.0 }, failures: 0, incident_open: open };
            let decision = rules.judge(&JudgeAsk { metric }).await?;
            Some(Outcome { report, decision })
        };
        let previous = route;
        let selected = route.select(&py, rgb.as_ref())?;
        if py.decision.step != expected {
            return Err(format!("Unexpected reference decision on batch {batch}: {:?}", py.decision).into());
        }
        if fault {
            let other = rgb.as_ref().ok_or("Skipped the negative control")?;
            if route != Route::Python || other.report != py.report || other.decision.step != Nothing || !other.decision.why.is_empty() {
                return Err(format!("Wrong threshold did not produce the expected mismatch: {other:?}").into());
            }
            println!("Mismatch at mean {}. RGB limit 81 gave Nothing, Python limit 80 gave Open. Rolled back to Python.", py.report.mean);
        } else if previous != route {
            return Err(format!("Unexpected difference on batch {batch}: Python {py:?}, RGB {rgb:?}").into());
        }
        open = match selected.decision.step {
            Open => true,
            Close => false,
            Nothing => open,
        };
        let source = if std::ptr::eq(selected, &py) { "Python" } else { "RGB" };
        println!("Batch {batch} | {source} | mean {} | {:?}", selected.report.mean, selected.decision.step);
        if batch == 3 {
            println!("All 3 shadow batches matched. Switching local decisions to RGB.");
            route = Route::Rgb;
        }
    }
    if route != Route::Python || open || crunch.stats().calls != 6 || rules.stats().calls != 6 {
        return Err("Rollback failed. Expected Python alone to close the incident on batch 7.".into());
    }
    println!("Verified rollback. Python closed the incident without another worker call.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switch_and_rollback_select_the_real_source() {
        let mut route = Route::Shadow;
        let py = reference([81.0, 80.0, 81.0, 80.0], false).unwrap();
        let mut rgb = py.clone();
        assert_eq!(py.decision.step, Step::Open);
        assert!(std::ptr::eq(route.select(&py, Some(&rgb)).unwrap(), &py));
        route = Route::Rgb;
        assert!(std::ptr::eq(route.select(&py, Some(&rgb)).unwrap(), &rgb));
        rgb.decision.step = Step::Nothing;
        assert!(std::ptr::eq(route.select(&py, Some(&rgb)).unwrap(), &py));
        assert_eq!(route, Route::Python);
        assert!(std::ptr::eq(route.select(&py, None).unwrap(), &py));
    }

    #[test]
    fn a_wrong_summary_blocks_cutover_even_if_the_decision_matches() {
        let mut route = Route::Shadow;
        let py = reference([40.0; 4], false).unwrap();
        let mut rgb = py.clone();
        rgb.report.p95 += 1.0;
        assert!(route.select(&py, Some(&rgb)).is_err());
        assert_eq!(route, Route::Shadow);
    }
}
