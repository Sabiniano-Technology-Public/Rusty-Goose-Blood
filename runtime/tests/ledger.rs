//! What the ledger promises after a crash.
use rusty_goose_blood::{Entry, Ledger, State, verify};
use serde::{Deserialize, Serialize};
use std::{fs, io::Write};

#[derive(Default, Serialize, Deserialize)]
struct Sum(i64);

impl State for Sum {
    type Event = i64;
    fn apply(&mut self, entry: &Entry<i64>) {
        self.0 += entry.event;
    }
}

#[test]
fn the_state_comes_back() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("ledger");
    let mut ledger = Ledger::<Sum>::open(&path).unwrap();
    assert_eq!((ledger.record(2).unwrap(), ledger.record(5).unwrap()), (1, 2));
    drop(ledger);
    let ledger = Ledger::<Sum>::open(&path).unwrap();
    assert_eq!((ledger.state().0, ledger.last()), (7, 2));
}

#[test]
fn a_line_cut_off_anywhere_is_dropped_and_writing_goes_on() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("ledger");
    let line = b"{\"seq\":2,\"at\":1,\"event\":40}\n";
    for cut in 1..line.len() {
        let _ = fs::remove_file(&path);
        Ledger::<Sum>::open(&path).unwrap().record(1).unwrap();
        fs::OpenOptions::new().append(true).open(&path).unwrap().write_all(&line[..cut]).unwrap();
        let mut ledger = Ledger::<Sum>::open(&path).unwrap();
        assert_eq!(ledger.state().0, 1);
        assert_eq!(ledger.record(2).unwrap(), 2);
        drop(ledger);
        assert_eq!(Ledger::<Sum>::open(&path).unwrap().state().0, 3);
    }
}

#[test]
fn damage_and_gaps_are_errors_and_change_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("ledger");
    for text in ["nonsense\n", "{\"seq\":2,\"at\":0,\"event\":1}\n", "{\"seq\":1,\"at\":0,\"event\":1}\n{\"seq\":3,\"at\":0,\"event\":1}\n"]
    {
        fs::write(&path, text).unwrap();
        assert!(Ledger::<Sum>::open(&path).is_err(), "{text}");
        assert_eq!(fs::read_to_string(&path).unwrap(), text);
    }
}

#[test]
fn only_one_can_have_it_open() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("ledger");
    let first = Ledger::<Sum>::open(&path).unwrap();
    assert!(Ledger::<Sum>::open(&path).is_err());
    drop(first);
    assert!(Ledger::<Sum>::open(&path).is_ok());
}

#[test]
fn a_shortened_ledger_knows_the_same_and_goes_on() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("ledger");
    let mut ledger = Ledger::<Sum>::open(&path).unwrap();
    for n in 1..=100 {
        ledger.record(n).unwrap();
    }
    let before = fs::read(&path).unwrap();
    // As if an earlier attempt had been killed halfway.
    fs::write(dir.path().join("ledger.new"), "half").unwrap();
    fs::write(dir.path().join("ledger.until-100"), "half").unwrap();
    let old = ledger.shorten().unwrap().unwrap();
    for name in ["ledger.new", "ledger.until-100"] {
        assert_eq!(fs::read_to_string(dir.path().join(name)).unwrap(), "half");
    }
    // A second time changes nothing, least of all the history that was kept.
    assert_eq!(ledger.shorten().unwrap(), None);
    assert_eq!(fs::read(&old).unwrap(), before);
    assert_eq!((ledger.state().0, ledger.last(), ledger.events()), (5050, 100, 0));
    // It is still locked, and can be written to at once.
    assert!(Ledger::<Sum>::open(&path).is_err());
    assert_eq!(ledger.record(1).unwrap(), 101);
    drop(ledger);
    let mut ledger = Ledger::<Sum>::open(&path).unwrap();
    assert_eq!((ledger.state().0, ledger.last(), ledger.events()), (5051, 101, 1));
    ledger.shorten().unwrap();
    drop(ledger);
    assert_eq!(Ledger::<Sum>::open(&path).unwrap().state().0, 5051);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 5);
    // The old one is a whole ledger, too.
    assert_eq!(Ledger::<Sum>::open(&old).unwrap().state().0, 5050);
}

#[test]
fn a_state_that_cannot_be_read_back_is_never_put_in_place() {
    #[derive(Default, Serialize, Deserialize)]
    struct Odd(f64);
    impl State for Odd {
        type Event = ();
        fn apply(&mut self, _: &Entry<()>) {
            self.0 = f64::NAN;
        }
    }
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("ledger");
    let mut ledger = Ledger::<Odd>::open(&path).unwrap();
    ledger.record(()).unwrap();
    let before = fs::read(&path).unwrap();
    assert!(ledger.shorten().is_err());
    assert_eq!(fs::read(&path).unwrap(), before);
    assert_eq!(ledger.record(()).unwrap(), 2);
}

#[test]
fn every_change_of_a_byte_is_noticed() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("ledger");
    let mut ledger = Ledger::<Sum>::open(&path).unwrap();
    (1..=4).for_each(|n| assert_eq!(ledger.record(n * 10).unwrap(), n as u64));
    let check = ledger.check().to_string();
    drop(ledger);
    let good = fs::read(&path).unwrap();
    let found = verify(&path).unwrap();
    assert_eq!((found.first, found.last, found.unchecked, found.check.as_str()), (1, 4, 0, check.as_str()));
    // Not the very last byte: without the end of the line, the line counts as cut off.
    for at in 0..good.len() - 1 {
        let mut bad = good.clone();
        bad[at] ^= 1;
        fs::write(&path, &bad).unwrap();
        assert!(Ledger::<Sum>::open(&path).is_err(), "byte {at}");
        assert!(verify(&path).is_err(), "byte {at}");
    }
}

#[test]
fn lines_that_were_left_out_moved_or_added_are_noticed() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("ledger");
    let mut ledger = Ledger::<Sum>::open(&path).unwrap();
    (1..=3).for_each(|n| assert!(ledger.record(n).is_ok()));
    drop(ledger);
    let good = fs::read_to_string(&path).unwrap();
    let lines: Vec<&str> = good.lines().collect();
    // Without its checksum, a line looks like one from before 0.4.
    let bare = |l: &str| l.split(",\"check\"").next().unwrap().to_string() + "}";
    for bad in [
        vec![lines[0].into(), lines[2].into()],
        vec![lines[0].into(), lines[1].into(), lines[2].into(), bare(lines[2]).replace("\"seq\":3", "\"seq\":4")],
        vec![lines[0].into(), bare(lines[1]).replace("\"event\":2", "\"event\":9"), lines[2].into()],
    ] {
        fs::write(&path, bad.join("\n") + "\n").unwrap();
        assert!(Ledger::<Sum>::open(&path).is_err() && verify(&path).is_err(), "{bad:?}");
    }
}

#[test]
fn older_ledgers_go_on_and_shortened_ones_stay_connected() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("ledger");
    fs::write(&path, "{\"seq\":1,\"at\":0,\"event\":5}\n{\"seq\":2,\"at\":0,\"event\":6}\n").unwrap();
    let mut ledger = Ledger::<Sum>::open(&path).unwrap();
    ledger.record(7).unwrap();
    assert_eq!(verify(&path).unwrap().unchecked, 2);
    let before = ledger.check().to_string();
    let old = ledger.shorten().unwrap().unwrap();
    assert_eq!(verify(&old).unwrap().check, before);
    assert!(fs::read_to_string(&path).unwrap().contains(&format!("\"before\":\"{before}\"")));
    ledger.record(8).unwrap();
    drop(ledger);
    assert_eq!(Ledger::<Sum>::open(&path).unwrap().state().0, 26);
    let found = verify(&path).unwrap();
    assert_eq!((found.first, found.last), (4, 4));
    let bad = fs::read_to_string(&path).unwrap().replacen("\"state\":18", "\"state\":19", 1);
    fs::write(&path, bad).unwrap();
    assert!(Ledger::<Sum>::open(&path).is_err());
}

#[test]
fn unreadable_events_never_reach_disk_or_state() {
    #[derive(Default, Serialize, Deserialize)]
    struct Float(f64);
    impl State for Float {
        type Event = f64;
        fn apply(&mut self, e: &Entry<f64>) {
            self.0 += e.event;
        }
    }
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("ledger");
    let mut ledger = Ledger::<Float>::open(&path).unwrap();
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(ledger.record(bad).is_err());
        assert_eq!((ledger.last(), ledger.events(), ledger.state().0, ledger.check()), (0, 0, 0., ""));
        assert!(fs::read(&path).unwrap().is_empty());
    }
    assert_eq!(ledger.record(0.25).unwrap(), 1);
    drop(ledger);
    assert_eq!(Ledger::<Float>::open(&path).unwrap().state().0, 0.25);
}

#[test]
fn a_damaged_first_line_is_not_an_old_ledger() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("ledger");
    Ledger::<Sum>::open(&path).unwrap().record(1).unwrap();
    let line = fs::read_to_string(&path).unwrap();
    for bad in [
        line.replace("check", "chEck"),
        line.replace("check\":\"", "check\":\"0"),
        "{\"snapshot\":true,\"state\":0,\"at\":0,\"seq\":18446744073709551615}\n".into(),
    ] {
        fs::write(&path, bad).unwrap();
        assert!(verify(&path).is_err());
        assert!(Ledger::<Sum>::open(&path).is_err());
    }
}

#[cfg(unix)]
#[test]
fn shortening_never_opens_permissions() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("ledger");
    let mut ledger = Ledger::<Sum>::open(&path).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    ledger.record(5).unwrap();
    ledger.shorten().unwrap();
    assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
}

#[test]
fn raw_json_preserves_one_record_per_line() {
    use serde_json::value::RawValue;
    #[derive(Default, Serialize, Deserialize)]
    struct Stored(Option<Box<RawValue>>);
    impl State for Stored {
        type Event = Box<RawValue>;
        fn apply(&mut self, e: &Entry<Self::Event>) {
            let value: serde_json::Value = serde_json::from_str(e.event.get()).unwrap();
            let pretty = serde_json::to_string_pretty(&value).unwrap();
            self.0 = Some(RawValue::from_string(pretty).unwrap());
        }
    }
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("ledger");
    let mut book = Ledger::<Stored>::open(&path).unwrap();
    let raw = RawValue::from_string("{\n\"x\":\"a\\nb\"\n}".into()).unwrap();
    book.record(raw).unwrap();
    assert_eq!(verify(&path).unwrap().last, 1);
    book.shorten().unwrap();
    drop(book);
    let book = Ledger::<Stored>::open(&path).unwrap();
    let value: serde_json::Value = serde_json::from_str(book.state().0.as_ref().unwrap().get()).unwrap();
    assert_eq!(value["x"], "a\nb");
}

#[cfg(unix)]
#[test]
fn a_rotated_ledger_must_not_acknowledge_an_invisible_write() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("ledger");
    let archive = dir.path().join("archive");
    let mut book = Ledger::<Sum>::open(&path).unwrap();
    book.record(7).unwrap();
    let before = fs::read(&path).unwrap();
    fs::rename(&path, &archive).unwrap();
    fs::write(&path, b"").unwrap();
    assert!(book.shorten().is_err());
    assert!(book.record(9).is_err());
    assert_eq!(book.state().0, 7);
    assert_eq!(fs::read(&archive).unwrap(), before);
    assert!(fs::read(&path).unwrap().is_empty());
}

#[test]
fn a_changed_file_length_requires_reopen_before_writing() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("ledger");
    let mut book = Ledger::<Sum>::open(&path).unwrap();
    book.record(7).unwrap();
    let before = fs::read(&path).unwrap();
    fs::OpenOptions::new().append(true).open(&path).unwrap().write_all(b"partial").unwrap();
    assert!(book.record(9).is_err());
    assert!(book.shorten().is_err());
    drop(book);
    let mut reopened = Ledger::<Sum>::open(&path).unwrap();
    assert_eq!(fs::read(&path).unwrap(), before);
    assert_eq!(reopened.record(1).unwrap(), 2);
    assert_eq!(reopened.state().0, 8);
}
