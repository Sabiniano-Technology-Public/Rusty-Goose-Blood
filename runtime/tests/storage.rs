//! Keep the child launch in its own test binary. A fork can briefly
//! retain other tests' ledger locks until exec closes their descriptors.
#![cfg(target_os = "linux")]
use rusty_goose_blood::{Entry, Ledger, State, verify};
use serde::{Deserialize, Serialize};
use std::fs;

#[test]
fn limited_append_and_compaction() {
    // Only this subprocess inherits the file limit. Ignoring SIGXFSZ turns
    // the partial write into a recoverable EFBIG on the next write.
    const CHILD: &str = "RGB_LEDGER_LIMITED_CHILD";
    if std::env::var_os(CHILD).is_none() {
        let out = std::process::Command::new("bash")
            .args(["-c", r#"trap '' XFSZ && ulimit -f 1 && exec "$1" --exact limited_append_and_compaction --nocapture"#, "bash"])
            .arg(std::env::current_exe().unwrap())
            .env(CHILD, "1")
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        assert!(String::from_utf8_lossy(&out.stdout).contains("1 passed"), "{out:?}");
        return;
    }

    #[derive(Default, Serialize, Deserialize)]
    struct Expanded(String);
    impl State for Expanded {
        type Event = String;
        fn apply(&mut self, entry: &Entry<String>) {
            self.0.push_str(&entry.event.repeat(2048));
        }
    }
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("ledger");
    let mut book = Ledger::<Expanded>::open(&path).unwrap();
    book.record("a".into()).unwrap();
    let first = fs::read(&path).unwrap();
    assert_eq!(book.shorten().unwrap_err().raw_os_error(), Some(libc::EFBIG));
    assert_eq!(fs::read(&path).unwrap(), first);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);

    // A failed temporary snapshot leaves the writer usable.
    assert_eq!(book.record("b".into()).unwrap(), 2);
    let before = fs::read(&path).unwrap();
    let check = book.check().to_owned();
    assert_eq!(book.record("x".repeat(4096)).unwrap_err().raw_os_error(), Some(libc::EFBIG));
    assert_eq!(fs::read(&path).unwrap(), before);
    assert_eq!((book.last(), book.events(), book.check()), (2, 2, check.as_str()));
    assert!(book.record("c".into()).is_err());
    assert!(book.shorten().is_err());
    drop(book);
    assert_eq!(verify(&path).unwrap().check, check);
    let mut reopened = Ledger::<Expanded>::open(&path).unwrap();
    assert_eq!(reopened.state().0, "a".repeat(2048) + &"b".repeat(2048));
    assert_eq!(reopened.record("c".into()).unwrap(), 3);
}
