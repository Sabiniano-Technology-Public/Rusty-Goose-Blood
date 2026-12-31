//! CLI validation must run before building or executing repository code.
use std::process::Command;

fn refusal(args: &[&str], reason: &str) {
    let empty = tempfile::tempdir().unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_rgb")).args(args).current_dir(empty.path()).output().unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success() && stderr.contains(reason), "{args:?} {stderr}");
    assert_eq!(std::fs::read_dir(empty.path()).unwrap().count(), 0);
}

#[test]
fn reject_invalid_and_unbounded_runs() {
    for n in ["-1", "0", "101", "many"] {
        refusal(&["demo", "agent", "--repeat", n], "1 to 100");
    }
    refusal(&["demo", "unknown"], "Use rgb demo");
    refusal(&["demo", "migrate", "--repeat", "2", "extra"], "Use rgb demo");
}

#[test]
fn require_a_matching_checkout() {
    for args in [
        &["demo"][..],
        &["demo", "--repeat", "2"],
        &["demo", "all"],
        &["demo", "agent"],
        &["demo", "accelerate"],
        &["demo", "migrate"],
        &["bench"],
    ] {
        refusal(args, "trusted RGB");
    }
}
