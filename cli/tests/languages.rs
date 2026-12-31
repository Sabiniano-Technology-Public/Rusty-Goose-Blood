//! The whole way, with the real compilers: `cargo test -- --ignored`
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

const RUNTIME: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../runtime");

fn rgb(dir: &Path, args: &[&str]) -> Output {
    let out = Command::new(env!("CARGO_BIN_EXE_rgb")).args(args).current_dir(dir).output().unwrap();
    println!("rgb {args:?}\n{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    out
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_str().unwrap();
        if path.is_dir() {
            copy(&path, &to.join(name));
        } else {
            let text = fs::read_to_string(&path).unwrap().replace("\"RUNTIME\"", &format!("{{ path = {RUNTIME:?} }}"));
            fs::write(to.join(name.trim_end_matches(".txt")), text).unwrap();
        }
    }
}

#[test]
#[ignore = "needs the Blood and Goose compilers"]
fn every_type_survives_both_languages() {
    let dir = tempfile::tempdir().unwrap();
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/all_types"), dir.path());
    assert!(rgb(dir.path(), &["gen"]).status.success());
    assert!(rgb(dir.path(), &["test"]).status.success());
}

#[test]
#[ignore = "needs the Blood and Goose compilers"]
fn a_new_app_works_and_notices_a_changed_contract() {
    let dir = tempfile::tempdir().unwrap();
    assert!(rgb(dir.path(), &["new", "hello", "--runtime", RUNTIME]).status.success());
    let app = dir.path().join("hello");
    for args in [&["check"][..], &["test"], &["build"]] {
        assert!(rgb(&app, args).status.success());
    }
    let said = rgb(&app, &["run", "--", "12", "90"]);
    assert!(
        String::from_utf8_lossy(&said.stdout).contains("Busy: 90.0 is over the limit of 50.0.\nThat was run 1, and 1 of them were busy.")
    );
    let said = rgb(&app, &["ask", "crunch", "summarise", r#"{"values":[1,"a"]}"#]);
    assert!(String::from_utf8_lossy(&said.stdout).contains(r#"{"id":1,"why":"SummariseAsk.values must be a float"}"#));

    // The app works from another folder, with only what `rgb build` made.
    let elsewhere = dir.path().join("elsewhere");
    fs::rename(app.join("build"), &elsewhere).unwrap();
    assert!(Command::new(elsewhere.join("hello")).arg("1").current_dir(dir.path()).status().unwrap().success());

    // A changed contract is noticed before it can do harm: by `rgb`, and by the app if only one side was built.
    let contract = fs::read_to_string(app.join("app.rgb")).unwrap();
    fs::write(app.join("app.rgb"), contract.replace("why: text", "why: text, sure: bool?")).unwrap();
    assert!(!rgb(&app, &["check"]).status.success());
    assert!(rgb(&app, &["gen"]).status.success());
    let main = app.join("src/main.rs");
    let old = Command::new("cargo").args(["run", "-q"]).current_dir(&app).env("RGB_PARTS", elsewhere.join("parts")).output().unwrap();
    assert!(String::from_utf8_lossy(&old.stderr).contains("OtherContract"), "{old:?} {main:?}");
}

#[test]
#[ignore = "needs the Blood and Goose compilers"]
fn a_new_part_compiles_before_it_does_anything() {
    let dir = tempfile::tempdir().unwrap();
    assert!(rgb(dir.path(), &["new", "hello", "--runtime", RUNTIME]).status.success());
    let app = dir.path().join("hello");
    let mut contract = fs::read_to_string(app.join("app.rgb")).unwrap();
    contract += "record Plan { mood: Mood, first: Summary, rest: [Summary], none: Opinion? }\n\
                 part planner in blood { plan(summary: Summary, mood: Mood, sure: bool) -> Plan }\n\
                 /// Orders.\npart sorter in goose { order(values: [int]) -> Summary }\n";
    fs::write(app.join("app.rgb"), contract).unwrap();
    assert!(rgb(&app, &["gen"]).status.success());
    assert!(rgb(&app, &["test"]).status.success());
}

#[test]
fn an_app_needs_a_good_name_and_a_free_place() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["Hello", "my-app", "match", "", "a/B"] {
        assert!(!rgb(dir.path(), &["new", name]).status.success(), "{name}");
    }
    fs::create_dir(dir.path().join("there")).unwrap();
    assert!(!rgb(dir.path(), &["new", "there"]).status.success());
    assert!(!rgb(dir.path(), &["check"]).status.success());
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
#[ignore = "needs the Blood and Goose compilers"]
fn dev_starts_the_app_again_and_survives_mistakes() {
    use std::{
        io::{BufRead, BufReader},
        process::Stdio,
        sync::mpsc,
        time::Duration,
    };
    let dir = tempfile::tempdir().unwrap();
    assert!(rgb(dir.path(), &["new", "hello", "--runtime", RUNTIME]).status.success());
    let app = dir.path().join("hello");
    let mut child = Command::new(env!("CARGO_BIN_EXE_rgb"))
        .args(["dev", "--", "60"])
        .current_dir(&app)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let (tell, told) = mpsc::channel();
    let streams: [Box<dyn std::io::Read + Send>; 2] = [Box::new(child.stdout.take().unwrap()), Box::new(child.stderr.take().unwrap())];
    for stream in streams {
        let tell = tell.clone();
        std::thread::spawn(move || BufReader::new(stream).lines().map_while(Result::ok).for_each(|l| drop(tell.send(l))));
    }
    let wait = |text: &str| {
        let mut seen = Vec::new();
        while let Ok(line) = told.recv_timeout(Duration::from_secs(120)) {
            seen.push(line);
            if seen.last().unwrap().contains(text) {
                return;
            }
        }
        panic!("never saw {text:?}, only:\n{}", seen.join("\n"));
    };
    let change = |file: &str, from: &str, to: &str| {
        let text = fs::read_to_string(app.join(file)).unwrap();
        assert!(text.contains(from));
        fs::write(app.join(file), text.replacen(from, to, 1)).unwrap();
    };
    wait("Busy: 60.0 is over the limit of 50.0.");
    wait("the app ended");
    change("rules/rules.blood", "is over the limit", "is above the limit");
    wait("Busy: 60.0 is above the limit of 50.0.");
    wait("the app ended");
    // A mistake in the contract, and its correction.
    change("app.rgb", "why: text", "why: txt");
    wait("there is no type `txt`");
    wait("waiting for changes");
    change("app.rgb", "why: txt", "why: text");
    wait("Busy: 60.0 is above the limit of 50.0.");
    wait("That was run 3");
    child.kill().unwrap();
    child.wait().unwrap();
}
