//! Exercise setup with disposable tools and no downloads.
#![cfg(unix)]
use std::{env, fs, os::unix::fs::PermissionsExt, path::Path, process::Command};

fn tool(path: &Path, script: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, format!("#!/bin/sh\n{script}\n")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

fn local(home: &Path) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_rgb"));
    let bin = home.join("bin");
    for name in ["curl", "git", "cmake", "c++", "clang", "cargo"] {
        tool(&bin.join(name), if matches!(name, "git" | "curl") { "exit 42" } else { "echo available" });
    }
    tool(&home.join(".blood/bin/blood"), "echo 'blood 0.0.28'");
    cmd.env("HOME", home).env_remove("RGB_GOOSE").env_remove("RGB_BLOOD").env_remove("RGB_SANDBOX");
    cmd.env("PATH", env::join_paths([bin, "/bin".into(), "/usr/bin".into()]).unwrap());
    cmd
}

#[test]
fn an_unavailable_upgrade_keeps_the_installed_goose() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    let goose = home.join(".rgb/goose/build/goose");
    tool(&goose, "echo 'goose v0 (runtime test)'");
    let original = fs::read(&goose).unwrap();
    assert!(!local(home).arg("setup").output().unwrap().status.success());
    assert_eq!(fs::read(goose).unwrap(), original);
}

#[test]
fn setup_only_installs_dora_on_explicit_request() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    tool(&home.join(".rgb/goose/build/goose"), "echo 'goose v2026.8 (runtime test)'");
    assert!(local(home).env("WITH_DORA", "1").arg("setup").output().unwrap().status.success());
    assert!(!home.join(".rgb/dora").exists());
}

#[test]
fn verify_requires_the_tested_version_and_successful_probes() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    let goose = home.join(".rgb/goose/build/goose");
    tool(&goose, "echo 'goose v2026.8 (runtime test)'");
    assert!(local(home).arg("verify").output().unwrap().status.success());
    tool(&goose, "echo 'goose v0 (runtime test)'");
    assert!(!local(home).arg("verify").output().unwrap().status.success());
    tool(&goose, "echo 'goose v2026.8 (runtime test)'; exit 1");
    assert!(!local(home).arg("verify").output().unwrap().status.success());
}

#[test]
fn starter_pins_the_cli_release() {
    let dir = tempfile::tempdir().unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_rgb")).current_dir(dir.path()).args(["new", "hello"]).output().unwrap();
    assert!(output.status.success());
    let manifest = fs::read_to_string(dir.path().join("hello/Cargo.toml")).unwrap();
    assert!(manifest.contains(&format!("tag = \"v{}\"", env!("CARGO_PKG_VERSION"))));
}
