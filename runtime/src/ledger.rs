//! What happened, one JSON line per event. It is the only thing an app has to keep.
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    fmt,
    fs::{self, File, OpenOptions, TryLockError},
    io::{self, BufRead, BufReader, Seek, SeekFrom, Write},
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
    seq: u64,
    at: i64,
    state: S,
}

/// Tells a snapshot from an event without reading the rest.
#[derive(Deserialize)]
struct Kind {
    #[serde(default)]
    snapshot: bool,
}

/// A file of events and the state that follows from them.
pub struct Ledger<S: State> {
    path: PathBuf,
    file: File,
    events: u64,
    state: S,
    last: u64,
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
        {
            use std::os::unix::fs::MetadataExt;
            if std::fs::metadata(path)?.ino() != file.metadata()?.ino() {
                return Err(named(io::ErrorKind::WouldBlock, "another program has it open".into()));
            }
        }
        // Without this, a new file itself could be gone after a power cut.
        sync_folder(path)?;

        let (mut state, mut last, mut events, mut whole) = (S::default(), 0, 0, 0);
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
            let bad = |why: String| named(io::ErrorKind::InvalidData, format!("event {}: {why}", last + 1));
            if first && serde_json::from_slice::<Kind>(&line).is_ok_and(|k| k.snapshot) {
                let old: Snapshot<S> =
                    serde_json::from_slice(&line).map_err(|e| named(io::ErrorKind::InvalidData, format!("the snapshot: {e}")))?;
                (state, last) = (old.state, old.seq);
                continue;
            }
            let entry: Entry<S::Event> = serde_json::from_slice(&line).map_err(|e| bad(e.to_string()))?;
            if entry.seq != last + 1 {
                return Err(bad(format!("expected event {}, found {}", last + 1, entry.seq)));
            }
            state.apply(&entry);
            last = entry.seq;
            events += 1;
        }
        Ok(Self { path: path.into(), file, events, state, last, broken: false })
    }

    /// Records an event. When this returns, it is on disk and part of the state.
    ///
    /// It waits for the disk, which takes a few milliseconds.
    pub fn record(&mut self, event: S::Event) -> io::Result<u64> {
        if self.broken {
            return Err(io::Error::other(Broken));
        }
        let entry = Entry { seq: self.last + 1, at: now(), event };
        let mut line = serde_json::to_vec(&entry)?;
        line.push(b'\n');
        let before = self.file.seek(SeekFrom::End(0))?;
        if let Err(e) = self.file.write_all(&line).and_then(|()| self.file.sync_data()) {
            // After a failed sync nobody knows what is on disk. Half a line must not stay either.
            self.broken = true;
            let _ = self.file.set_len(before);
            return Err(e);
        }
        self.state.apply(&entry);
        self.last = entry.seq;
        self.events += 1;
        Ok(entry.seq)
    }

    /// Puts the state in place of all events so far, so that the app starts quickly again. The numbers go on.
    ///
    /// The old ledger stays beside the new one and is returned: `ledger.until-1200` ends with event 1200. Delete it when
    /// nobody needs the history any more. If this fails or is interrupted, the ledger is as it was. Without new events
    /// there is nothing to do, and this returns `None`.
    pub fn shorten(&mut self) -> io::Result<Option<PathBuf>> {
        if self.broken {
            return Err(io::Error::other(Broken));
        }
        // Going on would also replace the history that was kept last time, which has the same name.
        if self.events == 0 {
            return Ok(None);
        }
        let mut line = serde_json::to_vec(&Snapshot { snapshot: true, seq: self.last, at: now(), state: &self.state })?;
        // Some values can be written but not read, such as NaN. Better to know that now.
        serde_json::from_slice::<Snapshot<S>>(&line)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("the state can't be read back: {e}")))?;
        line.push(b'\n');

        let beside = |end: String| {
            let mut name = self.path.clone().into_os_string();
            name.push(end);
            PathBuf::from(name)
        };
        let (fresh, old) = (beside(".new".into()), beside(format!(".until-{}", self.last)));
        // What an interrupted attempt left behind.
        for path in [&fresh, &old] {
            if let Err(e) = fs::remove_file(path)
                && e.kind() != io::ErrorKind::NotFound
            {
                return Err(e);
            }
        }
        let mut file = OpenOptions::new().read(true).append(true).create_new(true).open(&fresh)?;
        file.try_lock()?;
        file.write_all(&line)?;
        file.sync_all()?;
        // The old file gets a second name before the new one takes its place, so there is always a whole ledger.
        fs::hard_link(&self.path, &old)?;
        fs::rename(&fresh, &self.path)?;
        self.file = file;
        self.events = 0;
        // From here on only the new file counts, so a failure means that nobody knows which one is there after a power cut.
        sync_folder(&self.path).inspect_err(|_| self.broken = true)?;
        Ok(Some(old))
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
