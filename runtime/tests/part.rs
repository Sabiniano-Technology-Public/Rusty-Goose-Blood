//! How a part is run, with shell scripts in place of real ones.
#![cfg(unix)]
use rusty_goose_blood::{Part, Trouble};
use std::{fs, os::unix::fs::PermissionsExt, path::Path, time::Duration};

/// A part that names its contract and then does `rest` with each request, whose number is in `$n`.
fn part(dir: &Path, rest: &str, workers: usize) -> Part {
    let path = dir.join("part");
    let script = format!(
        "#!/bin/sh\nPATH=/usr/bin:/bin\nn=1\nread l\necho '{{\"id\":1,\"ok\":\"c1\"}}'\nwhile read l; do n=$((n+1))\n{rest}\ndone\n"
    );
    fs::write(&path, script).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    Part::at(&path, "part", "c1", workers, Duration::from_millis(1500), true)
}

async fn ask(part: &Part) -> Result<i64, Trouble> {
    part.ask("double", &7, &[]).await
}

#[tokio::test]
async fn one_program_answers_many_times() {
    let dir = tempfile::tempdir().unwrap();
    let p = part(dir.path(), r#"echo "{\"id\":$n,\"ok\":$n}""#, 1);
    p.check().await.unwrap();
    assert_eq!((ask(&p).await, ask(&p).await, ask(&p).await), (Ok(2), Ok(3), Ok(4)));
}

#[tokio::test]
async fn a_program_that_died_is_replaced_without_an_error() {
    let dir = tempfile::tempdir().unwrap();
    // It ends after its first answer.
    let p = part(dir.path(), r#"echo "{\"id\":$n,\"ok\":$n}"; exit"#, 1);
    for _ in 0..5 {
        assert_eq!(ask(&p).await, Ok(2));
    }
}

#[tokio::test]
async fn a_program_that_always_dies_is_an_error_and_not_a_loop() {
    let dir = tempfile::tempdir().unwrap();
    let p = part(dir.path(), "exit 3", 1);
    assert!(matches!(ask(&p).await, Err(Trouble::Died(_))));
}

#[tokio::test]
async fn a_late_answer_is_never_taken_for_the_next() {
    let dir = tempfile::tempdir().unwrap();
    // Only the first request is slow, because the test takes the mark away meanwhile.
    let mark = dir.path().join("mark");
    fs::write(&mark, "").unwrap();
    let p = part(dir.path(), &format!("[ ! -e {0} ] || sleep 3\necho \"{{\\\"id\\\":$n,\\\"ok\\\":$$}}\"", mark.display()), 1);
    assert!(matches!(ask(&p).await, Err(Trouble::Late(_))));
    fs::remove_file(&mark).unwrap();
    let first = ask(&p).await.unwrap();
    assert_eq!(ask(&p).await, Ok(first));
}

#[tokio::test]
async fn a_dropped_request_leaves_no_answer_behind() {
    let dir = tempfile::tempdir().unwrap();
    let p = part(dir.path(), r#"sleep 0.3; echo "{\"id\":$n,\"ok\":$n}""#, 1);
    p.check().await.unwrap();
    assert!(tokio::time::timeout(Duration::from_millis(50), ask(&p)).await.is_err());
    assert_eq!(ask(&p).await, Ok(2));
}

#[tokio::test]
async fn another_contract_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    part(dir.path(), "", 1);
    let p = Part::at(dir.path().join("part"), "part", "c2", 1, Duration::from_secs(2), true);
    assert!(matches!(p.check().await, Err(Trouble::OtherContract(_))));
}

#[tokio::test]
async fn a_refusal_keeps_the_program_and_nonsense_does_not() {
    let dir = tempfile::tempdir().unwrap();
    let p = part(dir.path(), r#"if [ $n = 2 ]; then echo "{\"id\":2,\"why\":\"no\"}"; else echo "{\"id\":$n,\"ok\":$n}"; fi"#, 1);
    assert_eq!(ask(&p).await, Err(Trouble::Refused("part.double: no".into())));
    assert_eq!(ask(&p).await, Ok(3));
    let p = part(dir.path(), "echo nonsense", 1);
    assert!(matches!(ask(&p).await, Err(Trouble::Answer(_))));
    let p = part(dir.path(), r#"echo '{"id":9,"ok":1}'"#, 1);
    assert!(matches!(ask(&p).await, Err(Trouble::Answer(_))));
    let p = part(dir.path(), r#"echo "{\"id\":$n,\"ok\":\"text\"}""#, 1);
    assert!(matches!(ask(&p).await, Err(Trouble::Answer(_))));
}

#[tokio::test]
async fn workers_answer_side_by_side_but_never_more_than_allowed() {
    let dir = tempfile::tempdir().unwrap();
    let p = part(dir.path(), r#"sleep 0.4; echo "{\"id\":$n,\"ok\":$$}""#, 2);
    let start = std::time::Instant::now();
    let answers = tokio::join!(ask(&p), ask(&p), ask(&p), ask(&p));
    let took = start.elapsed();
    let mut programs = [answers.0.unwrap(), answers.1.unwrap(), answers.2.unwrap(), answers.3.unwrap()];
    programs.sort();
    assert!(programs[0] == programs[1] && programs[1] != programs[2] && programs[2] == programs[3], "{programs:?}");
    assert!(took >= Duration::from_millis(800) && took < Duration::from_millis(1500), "{took:?}");
}

#[tokio::test]
async fn a_missing_program_and_the_environment() {
    let p = Part::at("/nowhere/part", "part", "c1", 1, Duration::from_secs(1), true);
    assert!(matches!(p.check().await, Err(Trouble::Start(_))));
    let dir = tempfile::tempdir().unwrap();
    // Cargo sets this for tests, and a part must not see it.
    let p = part(dir.path(), r#"echo "{\"id\":$n,\"ok\":${#CARGO_MANIFEST_DIR}}""#, 1);
    assert!(std::env::var("CARGO_MANIFEST_DIR").is_ok());
    assert_eq!(ask(&p).await, Ok(0));
}

/// Answers 1 for each of these that a part can do: read a file, write one, connect by TCP, open UDP.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn the_sandbox_holds() {
    if !rusty_goose_blood::sandbox_available() {
        assert!(std::env::var_os("CI").is_none(), "no sandbox on this kernel");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("secret"), "x\n").unwrap();
    let door = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = door.local_addr().unwrap().port();
    let script = format!(
        "#!/bin/bash\nread l\necho '{{\"id\":1,\"ok\":\"c1\"}}'\nread l\nr=0 w=0 t=0 u=0\n\
         (read x < {0}/secret) 2>/dev/null && r=1\n(echo y > {0}/new) 2>/dev/null && w=1\n(exec 3<>/dev/tcp/127.0.0.1/{port}) 2>/dev/null && t=1\n(exec 3<>/dev/udp/127.0.0.1/{port}) 2>/dev/null && u=1\n\
         echo \"{{\\\"id\\\":2,\\\"ok\\\":[$r,$w,$t,$u]}}\"\n",
        dir.path().display()
    );
    let path = dir.path().join("part");
    fs::write(&path, script).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    let can = async |may_read| {
        let part = Part::at(&path, "part", "c1", 1, Duration::from_secs(5), may_read);
        part.ask::<_, [u8; 4]>("try", &(), &[]).await.unwrap()
    };
    assert_eq!(can(false).await, [0, 0, 0, 0]);
    assert_eq!(can(true).await, [1, 0, 0, 0]);
    // The same script outside of the sandbox can do all of it, so the test means something.
    let out = std::process::Command::new("bash").arg("-c").arg(format!("printf 'a\\nb\\n' | {}", path.display())).output().unwrap();
    assert!(String::from_utf8_lossy(&out.stdout).ends_with("[1,1,1,1]}\n"), "{out:?}");
    // The app itself isn't restricted.
    fs::write(dir.path().join("app"), "").unwrap();
}

#[tokio::test]
async fn the_counters_tell_what_happened() {
    let dir = tempfile::tempdir().unwrap();
    // It ends after its second answer.
    let p = part(dir.path(), r#"echo "{\"id\":$n,\"ok\":$n}"; [ $n = 3 ] && exit"#, 1);
    for _ in 0..4 {
        ask(&p).await.unwrap();
    }
    let missing = Part::at("/nowhere/part", "part", "c1", 1, Duration::from_secs(1), false);
    ask(&missing).await.unwrap_err();
    let (stats, none) = (p.stats(), missing.stats());
    assert_eq!((stats.calls, stats.failures, stats.starts), (4, 0, 2));
    assert!(stats.slowest_micros > 0 && stats.micros >= stats.slowest_micros);
    assert_eq!((none.calls, none.failures), (1, 1));
}

#[tokio::test]
async fn repeated_checks_do_not_stockpile_workers() {
    let dir = tempfile::tempdir().unwrap();
    let p = part(dir.path(), r#"echo '{"id":2,"ok":7}'; exit"#, 1);
    for _ in 0..4 {
        p.check().await.unwrap();
    }
    fs::remove_file(dir.path().join("part")).unwrap();
    assert_eq!(ask(&p).await, Ok(7));
    // With a single worker there cannot be another idle part after it exits.
    for _ in 0..2 {
        assert!(matches!(ask(&p).await, Err(Trouble::Start(_))));
    }
}

#[test]
fn cli_json_uses_the_handshake_and_clears_the_environment() {
    let dir = tempfile::tempdir().unwrap();
    let p = part(dir.path(), r#"echo "{\"id\":$n,\"ok\":${#CARGO_MANIFEST_DIR}}""#, 1);
    assert_eq!(p.ask_json("probe", "{}").unwrap(), r#"{"id":1,"ok":0}"#);
    let bad = Part::at(dir.path().join("part"), "part", "different", 1, Duration::from_secs(2), true);
    assert!(matches!(bad.ask_json("probe", "{}"), Err(Trouble::OtherContract(_))));
}

#[test]
fn cli_accepts_one_pretty_printed_request() {
    let dir = tempfile::tempdir().unwrap();
    let p = part(dir.path(), r#"case "$l" in *sentinel*) echo '{"id":2,"ok":1}' ;; *) exit 1 ;; esac"#, 1);
    assert_eq!(p.ask_json("probe", "{\n\"x\":\"sentinel\"\n}").unwrap(), r#"{"id":1,"ok":1}"#);
}
