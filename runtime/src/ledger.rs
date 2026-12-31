//! What happened, one JSON line per event. It is the only thing an app has to keep.
use crate::chain::{Chain, next_seq};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    fmt,
    fs::{self, File, OpenOptions, TryLockError},
    io::{self, BufRead, BufReader, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

/// What an app knows, worked out from its events. `apply` must depend on nothing else, not even on the
/// clock, because it runs again for every event when the app starts.
///
/// It can be written and read by serde, so that [`Ledger::shorten`] can put it in place of old events. A field that is
/// added later needs `#[serde(default)]`.
pub trait State: Default + Serialize + DeserializeOwned {
    /// What can happen. Its JSON form is what stays on disk, so old forms must remain readable.
    type Event: Serialize + DeserializeOwned;
    /// Takes in one event.
    fn apply(&mut self, entry: &Entry<Self::Event>);
}

/// An event with its number, from 1, and its time in milliseconds since 1970.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry<E> {
    /// The number of the event.
    pub seq: u64,
    /// When it was recorded.
    pub at: i64,
    /// What happened.
    pub event: E,
}

// RawValue can contain formatting whitespace. Escaped newlines in strings are
// two printable bytes, so removing physical line breaks preserves the payload.
fn encode(value: &impl Serialize) -> io::Result<Vec<u8>> {
    let mut bytes = serde_json::to_vec(value)?;
    bytes.retain(|c| !matches!(c, b'\n' | b'\r'));
    Ok(bytes)
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// Makes sure that new names in the file's folder are on disk.
fn sync_folder(file: &Path) -> io::Result<()> {
    if cfg!(unix) {
        File::open(file.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new(".")))?.sync_all()?;
    }
    Ok(())
}

#[cfg(unix)]
fn same_file(a: &fs::Metadata, b: &fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    (a.dev(), a.ino()) == (b.dev(), b.ino())
}

/// Writing failed at a point where it is unknown what reached the disk. The app must open the ledger again.
#[derive(Debug)]
pub struct Broken;

impl fmt::Display for Broken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("an earlier write to the ledger failed, so it must be opened again")
    }
}

impl std::error::Error for Broken {}

/// The first line of a ledger that was shortened: all that came before, as a state.
#[derive(Serialize, Deserialize)]
struct Snapshot<S> {
    snapshot: bool,
    /// The checksum of the last event that it stands for.
    #[serde(default)]
    before: String,
    seq: u64,
    at: i64,
    state: S,
}

/// Tells a snapshot from an event without reading the rest.
#[derive(Deserialize)]
struct Kind {
    #[serde(default)]
    snapshot: bool,
    #[serde(default)]
    before: String,
}

/// A file of events and the state that follows from them.
pub struct Ledger<S: State> {
    path: PathBuf,
    file: File,
    bytes: u64,
    events: u64,
    state: S,
    last: u64,
    chain: Chain,
    broken: bool,
}

impl<S: State> Ledger<S> {
    /// Opens or creates the ledger and works out its state. Only one program can have it open.
    ///
    /// A last line that was cut off by a crash is removed: `record` never returned for it. Damage anywhere
    /// else is an error, because leaving out events would silently change history.
    pub fn open(path: impl AsRef<Path>) -> io::Result<Self> {
        let path = path.as_ref();
        let named = |kind, why: String| io::Error::new(kind, format!("{}: {why}", path.display()));
        let file = OpenOptions::new().read(true).append(true).create(true).open(path).map_err(|e| named(e.kind(), e.to_string()))?;
        match file.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => return Err(named(io::ErrorKind::WouldBlock, "another program has it open".into())),
            Err(TryLockError::Error(e)) => return Err(e),
        }
        // Another program may have shortened the ledger between opening and locking, and this would be the old file.
        #[cfg(unix)]
        if !same_file(&fs::metadata(path)?, &file.metadata()?) {
            return Err(named(io::ErrorKind::WouldBlock, "another program has it open".into()));
        }
        // Without this, a new file itself could be gone after a power cut.
        sync_folder(path)?;

        let (mut state, mut last, mut events, mut whole) = (S::default(), 0, 0, 0);
        let mut chain = Chain::default();
        let mut reader = BufReader::new(&file);
        let mut line = Vec::new();
        loop {
            line.clear();
            let read = reader.read_until(b'\n', &mut line)?;
            if read == 0 {
                break;
            }
            if line.last() != Some(&b'\n') {
                file.set_len(whole)?;
                file.sync_all()?;
                break;
            }
            let first = whole == 0;
            whole += read as u64;
            let expected = next_seq(last)?;
            let bad = |why: String| named(io::ErrorKind::InvalidData, format!("event {}: {why}", expected));
            line.pop();
            let snapshot = if first { serde_json::from_slice::<Kind>(&line).ok().filter(|k| k.snapshot) } else { None };
            if let Some(kind) = &snapshot {
                chain = Chain::from(kind.before.clone());
            }
            chain.follow(&line).map_err(|e| bad(e.into()))?;
            if snapshot.is_some() {
                let old: Snapshot<S> =
                    serde_json::from_slice(&line).map_err(|e| named(io::ErrorKind::InvalidData, format!("the snapshot: {e}")))?;
                next_seq(old.seq)?;
                (state, last) = (old.state, old.seq);
                continue;
            }
            let entry: Entry<S::Event> = serde_json::from_slice(&line).map_err(|e| bad(e.to_string()))?;
            if entry.seq != expected {
                return Err(bad(format!("expected event {}, found {}", expected, entry.seq)));
            }
            state.apply(&entry);
            last = entry.seq;
            events += 1;
        }
        Ok(Self { path: path.into(), file, bytes: whole, events, state, last, chain, broken: false })
    }

    fn checked_metadata(&self) -> io::Result<fs::Metadata> {
        let current = self.file.metadata()?;
        if current.len() != self.bytes {
            return Err(io::Error::other("ledger length changed, reopen it"));
        }
        Ok(current)
    }

    /// Records an event. When this returns, it is on disk and part of the state.
    ///
    /// Keep the directory stable while the writer is open. The Unix identity
    /// check detects a file already replaced but cannot prevent a racing rename.
    pub fn record(&mut self, event: S::Event) -> io::Result<u64> {
        self.record_with_sync(event, File::sync_data)
    }

    fn record_with_sync(&mut self, event: S::Event, sync: impl FnOnce(&File) -> io::Result<()>) -> io::Result<u64> {
        if self.broken {
            return Err(io::Error::other(Broken));
        }
        let bytes = encode(&Entry { seq: next_seq(self.last)?, at: now(), event })?;
        // Apply exactly what replay would see. For example, JSON turns a non-finite f64 into null.
        let entry: Entry<S::Event> = serde_json::from_slice(&bytes)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("the event can't be read back: {e}")))?;
        let (line, chain) = self.chain.seal(bytes);
        let current = self.checked_metadata()?;
        #[cfg(unix)]
        if !same_file(&fs::metadata(&self.path)?, &current) {
            return Err(io::Error::other("ledger path changed"));
        }
        let before = current.len();
        if let Err(e) = self.file.write_all(&line).and_then(|()| sync(&self.file)) {
            // After a failed sync nobody knows what is on disk. Half a line must not stay either.
            self.broken = true;
            if let Err(rollback) = self.file.set_len(before).and_then(|()| self.file.sync_data()) {
                return Err(io::Error::new(e.kind(), format!("append failed ({e}), rollback uncertain ({rollback})")));
            }
            return Err(e);
        }
        self.bytes += line.len() as u64;
        self.state.apply(&entry);
        self.last = entry.seq;
        self.chain = chain;
        self.events += 1;
        Ok(entry.seq)
    }

    /// Puts the state in place of all events so far, so that the app starts quickly again. The numbers go on.
    ///
    /// The old ledger stays beside the new one and is returned: `ledger.until-1200` ends with event 1200. Delete it when
    /// nobody needs the history any more. On a name collision the backup gets a numeric suffix. Without new events
    /// there is nothing to do, and this returns `None`.
    pub fn shorten(&mut self) -> io::Result<Option<PathBuf>> {
        self.shorten_with_sync(sync_folder)
    }

    fn shorten_with_sync(&mut self, sync: impl FnOnce(&Path) -> io::Result<()>) -> io::Result<Option<PathBuf>> {
        if self.broken {
            return Err(io::Error::other(Broken));
        }
        // Going on would also replace the history that was kept last time, which has the same name.
        if self.events == 0 {
            return Ok(None);
        }
        next_seq(self.last)?;
        let before = self.chain.last().to_string();
        let line = encode(&Snapshot { snapshot: true, before, seq: self.last, at: now(), state: &self.state })?;
        // Some values can be written but not read, such as NaN. Better to know that now.
        let checked = serde_json::from_slice::<Snapshot<S>>(&line)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("the state can't be read back: {e}")))?;
        let (line, chain) = self.chain.seal(line);

        let beside = |end: String| {
            let mut name = self.path.clone().into_os_string();
            name.push(end);
            PathBuf::from(name)
        };
        // Interrupted attempts and unrelated neighbours are indistinguishable. Never unlink either.
        let mut options = OpenOptions::new();
        options.read(true).append(true).create_new(true);
        #[cfg(not(unix))]
        self.checked_metadata()?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
            let original = self.checked_metadata()?;
            let named = fs::symlink_metadata(&self.path)?;
            if !same_file(&named, &original) {
                return Err(io::Error::other("ledger path changed or is a symlink"));
            }
            options.mode(original.mode() & 0o600);
        }
        let (fresh, mut file) = reserve(|suffix| beside(format!("{suffix}.new")), |path| options.open(path))?;
        let mut replace = || -> io::Result<PathBuf> {
            file.try_lock()?;
            file.write_all(&line)?;
            file.sync_all()?;
            let (old, ()) = reserve(|suffix| beside(format!(".until-{}{suffix}", self.last)), |path| fs::hard_link(&self.path, path))?;
            fs::rename(&fresh, &self.path)?;
            Ok(old)
        };
        let old = replace().inspect_err(|_| {
            let _ = fs::remove_file(&fresh);
        })?;
        self.file = file;
        self.bytes = line.len() as u64;
        self.state = checked.state;
        self.chain = chain;
        self.events = 0;
        // From here on only the new file counts, so a failure means that nobody knows which one is there after a power cut.
        sync(&self.path).inspect_err(|_| self.broken = true)?;
        Ok(Some(old))
    }

    /// The checksum of the last line. It covers all lines before, too. If it is kept where whoever can change the ledger
    /// can't reach it, it proves later that the ledger up to here is still the same.
    pub fn check(&self) -> &str {
        self.chain.last()
    }

    /// How many events are read when the app starts: those since the ledger was shortened last.
    pub fn events(&self) -> u64 {
        self.events
    }

    /// What the app knows now.
    pub fn state(&self) -> &S {
        &self.state
    }

    /// The number of the last event, or 0.
    pub fn last(&self) -> u64 {
        self.last
    }
}

fn reserve<T>(name: impl Fn(&str) -> PathBuf, create: impl Fn(&Path) -> io::Result<T>) -> io::Result<(PathBuf, T)> {
    for i in 0..1024 {
        let path = if i == 0 { name("") } else { name(&format!(".{i}")) };
        match create(&path) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            result => return result.map(|value| (path, value)),
        }
    }
    Err(io::Error::new(io::ErrorKind::AlreadyExists, "no free ledger name"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default, Serialize, Deserialize)]
    struct Sum(i64);

    impl State for Sum {
        type Event = i64;
        fn apply(&mut self, entry: &Entry<i64>) {
            self.0 += entry.event;
        }
    }

    #[test]
    fn failed_data_sync_after_append_blocks_the_writer_until_reopen() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ledger");
        let mut book = Ledger::<Sum>::open(&path).unwrap();
        book.record(7).unwrap();
        let before = fs::read(&path).unwrap();
        let error = book
            .record_with_sync(9, |file| {
                assert!(file.metadata()?.len() > before.len() as u64);
                Err(io::Error::other("injected data sync error"))
            })
            .unwrap_err();
        assert_eq!(error.to_string(), "injected data sync error");
        assert_eq!((book.last(), book.state().0), (1, 7));
        assert_eq!(fs::read(&path).unwrap(), before);
        assert!(book.record(1).unwrap_err().get_ref().unwrap().is::<Broken>());
        assert!(book.shorten().is_err());
        drop(book);
        let mut reopened = Ledger::<Sum>::open(&path).unwrap();
        assert_eq!(reopened.record(1).unwrap(), 2);
        assert_eq!(reopened.state().0, 8);
    }

    #[test]
    fn failed_folder_sync_after_replacement_keeps_both_versions() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ledger");
        let mut book = Ledger::<Sum>::open(&path).unwrap();
        book.record(7).unwrap();
        let before = fs::read(&path).unwrap();
        let error = book
            .shorten_with_sync(|p| {
                assert_ne!(fs::read(p)?, before);
                Err(io::Error::other("injected directory sync error"))
            })
            .unwrap_err();
        assert_eq!(error.to_string(), "injected directory sync error");
        assert_eq!(fs::read(dir.path().join("ledger.until-1")).unwrap(), before);
        assert!(book.record(1).is_err());
        assert!(book.shorten().is_err());
        drop(book);
        let mut reopened = Ledger::<Sum>::open(&path).unwrap();
        assert_eq!((reopened.events(), reopened.last(), reopened.state().0), (0, 1, 7));
        assert_eq!(reopened.record(1).unwrap(), 2);
    }
}
