//! What the ledger promises after a crash.
use rusty_goose_blood::{Entry, Ledger, State};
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
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 3);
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
