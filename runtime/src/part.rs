//! A part is a program that answers one JSON request per line and keeps nothing in between.
use crate::sandbox;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::value::RawValue;
use std::{
    env, fmt, io,
    path::{Path, PathBuf},
    process::Stdio,
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    process::{Child, ChildStdin, ChildStdout, Command},
    sync::Semaphore,
};

/// Longer answers are refused, so that a broken part can't fill the memory.
const LONGEST_ANSWER: u64 = 256 * 1024 * 1024;

/// Why a part gave no answer.
#[derive(Clone, Debug, PartialEq)]
pub enum Trouble {
    /// The program isn't there or can't start.
    Start(String),
    /// The program was built from another contract than this app. `rgb build` builds all of it.
    OtherContract(String),
    /// The program ended before it answered.
    Died(String),
    /// The answer didn't come in time, and the program was stopped.
    Late(String),
    /// The part couldn't read the request.
    Refused(String),
    /// The answer isn't what the contract says.
    Answer(String),
}

impl fmt::Display for Trouble {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (Self::Start(why) | Self::OtherContract(why) | Self::Died(why) | Self::Late(why) | Self::Refused(why) | Self::Answer(why)) =
            self;
        f.write_str(why)
    }
}

impl std::error::Error for Trouble {}

/// Numbers that go to a part as they are in memory, behind the request. In the request, `{"raw": 0}` stands for the first.
#[derive(Clone, Copy, Debug)]
pub enum Raw<'a> {
    /// Values of the type `[float]`.
    Floats(&'a [f64]),
    /// Values of the type `[int]`.
    Ints(&'a [i64]),
}

impl Raw<'_> {
    /// Appends the numbers the way Goose's `from_bytes` reads them: their size in bytes as a varint, and then they.
    fn put(&self, out: &mut Vec<u8>) {
        let len = 8 * match self {
            Self::Floats(v) => v.len(),
            Self::Ints(v) => v.len(),
        };
        out.reserve(len + 10);
        let mut left = len;
        while left >= 0x80 {
            out.push(left as u8 | 0x80);
            left >>= 7;
        }
        out.push(left as u8);
        match self {
            Self::Floats(v) => v.iter().for_each(|x| out.extend_from_slice(&x.to_le_bytes())),
            Self::Ints(v) => v.iter().for_each(|x| out.extend_from_slice(&x.to_le_bytes())),
        }
    }
}

#[derive(Serialize)]
struct Request<'a, T> {
    id: u64,
    call: &'a str,
    ask: &'a T,
    /// The kind and the size of each block that follows.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    raw: Vec<(&'static str, usize)>,
}

#[derive(Deserialize)]
struct Reply<'a> {
    id: u64,
    #[serde(borrow, default)]
    ok: Option<&'a RawValue>,
    #[serde(default)]
    why: Option<String>,
}

/// What a part has done since the app started.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Stats {
    /// How often it was asked.
    pub calls: u64,
    /// How often that ended in an error.
    pub failures: u64,
    /// How often its program was started. More than there are workers means that some had to be replaced.
    pub starts: u64,
    /// How long all calls took together, in microseconds, with waiting for a free program.
    pub micros: u64,
    /// How long the slowest took.
    pub slowest_micros: u64,
}

struct Program {
    /// Kept because dropping it ends the program.
    _child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    asked: u64,
}

struct Inner {
    name: String,
    contract: String,
    program: PathBuf,
    limit: Duration,
    may_read: bool,
    seats: Semaphore,
    idle: Mutex<Vec<Program>>,
    stats: Mutex<Stats>,
}

/// Runs a part's program: starts it when first needed, asks it, and replaces it when it breaks.
/// Clones share the same programs.
#[derive(Clone)]
pub struct Part(Arc<Inner>);

impl Part {
    /// The part `name`, which must have been built from the contract with this fingerprint.
    ///
    /// Its program is looked for in the folder `RGB_PARTS`, then in `parts` beside the app.
    /// `RGB_WORKERS` says how many of them may run at once, or else as many as there are processors, up to 4.
    /// `RGB_LIMIT_MS` says how long an answer may take, or else 10 seconds.
    pub fn new(name: &str, contract: &str, may_read: bool) -> Self {
        let program = match env::var_os("RGB_PARTS") {
            Some(dir) => PathBuf::from(dir).join(name),
            None => env::current_exe().ok().and_then(|exe| Some(exe.parent()?.join("parts").join(name))).unwrap_or_else(|| name.into()),
        };
        let workers = env::var("RGB_WORKERS").ok().and_then(|n| n.parse().ok());
        let workers = workers.unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get().min(4)));
        let limit = env::var("RGB_LIMIT_MS").ok().and_then(|n| n.parse().ok()).unwrap_or(10_000);
        Self::at(program, name, contract, workers, Duration::from_millis(limit), may_read)
    }

    /// The part with everything said: where its program is, how many may run at once, how long an answer may take,
    /// and whether it may read files. Set RGB_SANDBOX=required to refuse incomplete protection.
    pub fn at(program: impl AsRef<Path>, name: &str, contract: &str, workers: usize, limit: Duration, may_read: bool) -> Self {
        Self(Arc::new(Inner {
            name: name.into(),
            contract: contract.into(),
            program: program.as_ref().into(),
            limit,
            may_read,
            seats: Semaphore::new(workers.clamp(1, 1024)),
            idle: Mutex::new(Vec::new()),
            stats: Mutex::default(),
        }))
    }

    /// Asks the part. If a program that answered before has died since, a new one is asked once more,
    /// which is safe because parts keep nothing and do nothing but answer.
    pub async fn ask<A: Serialize, R: DeserializeOwned>(&self, call: &str, ask: &A, raw: &[Raw<'_>]) -> Result<R, Trouble> {
        let start = Instant::now();
        let answer = self.answer(call, ask, raw).await;
        let took = start.elapsed().as_micros() as u64;
        let mut stats = self.0.stats.lock().unwrap_or_else(PoisonError::into_inner);
        stats.calls += 1;
        stats.failures += u64::from(answer.is_err());
        stats.micros += took;
        stats.slowest_micros = stats.slowest_micros.max(took);
        answer
    }

    /// Run a single JSON call from a synchronous CLI, using the usual handshake and limits.
    /// The external request has id 1 even though the internal handshake consumes a request.
    pub fn ask_json(self, call: &str, input: &str) -> Result<String, Trouble> {
        if tokio::runtime::Handle::try_current().is_ok() {
            return Err(Trouble::Start("ask_json requires a synchronous caller. Use ask in Tokio.".into()));
        }
        let input: &RawValue = serde_json::from_str(input).map_err(|e| Trouble::Refused(e.to_string()))?;
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| Trouble::Start(e.to_string()))?;
        match rt.block_on(self.ask::<_, Box<RawValue>>(call, &input, &[])) {
            Ok(value) => Ok(format!(r#"{{"id":1,"ok":{value}}}"#)),
            Err(Trouble::Refused(why)) => {
                let prefix = format!("{}.{call}: ", self.0.name);
                let why = why.strip_prefix(&prefix).unwrap_or(&why);
                Ok(serde_json::json!({"id": 1, "why": why}).to_string())
            }
            Err(e) => Err(e),
        }
    }

    /// What the part has done so far, for monitoring.
    pub fn stats(&self) -> Stats {
        self.0.stats.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    async fn answer<A: Serialize, R: DeserializeOwned>(&self, call: &str, ask: &A, raw: &[Raw<'_>]) -> Result<R, Trouble> {
        let _seat = self.0.seats.acquire().await.map_err(|_| Trouble::Start("The part was closed.".into()))?;
        let used = self.0.idle.lock().unwrap_or_else(PoisonError::into_inner).pop();
        if let Some(program) = used {
            match self.0.ask(program, call, ask, raw).await {
                Err(Trouble::Died(_)) => {}
                other => return other,
            }
        }
        self.0.ask(self.0.start().await?, call, ask, raw).await
    }

    /// Starts the part and checks that it fits, so that an app can refuse to start instead of failing later.
    pub async fn check(&self) -> Result<(), Trouble> {
        let _seat = self.0.seats.acquire().await.map_err(|_| Trouble::Start("The part was closed.".into()))?;
        // A check must test the current executable. Give up an idle slot before
        // launching its replacement so repeated probes cannot grow the pool.
        self.0.idle.lock().unwrap_or_else(PoisonError::into_inner).pop();
        let program = self.0.start().await?;
        self.0.keep(program);
        Ok(())
    }
}

impl Inner {
    fn keep(&self, program: Program) {
        self.idle.lock().unwrap_or_else(PoisonError::into_inner).push(program);
    }

    async fn start(&self) -> Result<Program, Trouble> {
        let start = |why: String| Trouble::Start(format!("{} ({}) can't start: {why}", self.name, self.program.display()));
        self.stats.lock().unwrap_or_else(PoisonError::into_inner).starts += 1;
        let mut command = Command::new(&self.program);
        // Parts get no secrets of the app through its environment.
        command.env_clear().stdin(Stdio::piped()).stdout(Stdio::piped()).kill_on_drop(true);
        let mut child = sandbox::spawn(command, self.may_read).await.map_err(|e| match e.kind() {
            io::ErrorKind::NotFound => start("it isn't there. `rgb run` and `rgb build` build it, and RGB_PARTS says where it is".into()),
            _ => start(e.to_string()),
        })?;
        let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else { return Err(start("it has no pipes".into())) };
        let mut program = Program { _child: child, stdin, stdout: BufReader::new(stdout), asked: 0 };
        let theirs: String = self.talk(&mut program, "contract", &(), &[]).await?;
        if theirs != self.contract {
            return Err(Trouble::OtherContract(format!(
                "{} was built from another contract ({theirs}) than this app ({}). Run `rgb build`.",
                self.name, self.contract
            )));
        }
        Ok(program)
    }

    /// The program is only kept if it answered. One that is late, or whose request was dropped halfway, is stopped,
    /// so that its answer can't be taken for the next one's.
    async fn ask<A: Serialize, R: DeserializeOwned>(
        &self,
        mut program: Program,
        call: &str,
        ask: &A,
        raw: &[Raw<'_>],
    ) -> Result<R, Trouble> {
        let answer = self.talk(&mut program, call, ask, raw).await;
        if matches!(answer, Ok(_) | Err(Trouble::Refused(_))) {
            self.keep(program);
        }
        answer
    }

    async fn talk<A: Serialize, R: DeserializeOwned>(
        &self,
        program: &mut Program,
        call: &str,
        ask: &A,
        raw: &[Raw<'_>],
    ) -> Result<R, Trouble> {
        let name = &self.name;
        program.asked += 1;
        let id = program.asked;
        let mut blocks = Vec::new();
        let sizes = raw.iter().map(|r| {
            let before = blocks.len();
            r.put(&mut blocks);
            (if matches!(r, Raw::Floats(_)) { "float" } else { "int" }, blocks.len() - before)
        });
        let request = Request { id, call, ask, raw: sizes.collect() };
        let mut line = serde_json::to_vec(&request).map_err(|e| Trouble::Refused(format!("{name}.{call}: {e}")))?;
        // RawValue can preserve indentation inside an otherwise valid JSON request.
        if line.contains(&b'\n') {
            line.retain(|c| !matches!(c, b'\n' | b'\r'));
        }
        line.push(b'\n');
        let mut reply = Vec::new();
        let exchange = async {
            program.stdin.write_all(&line).await?;
            program.stdin.write_all(&blocks).await?;
            program.stdin.flush().await?;
            (&mut program.stdout).take(LONGEST_ANSWER).read_until(b'\n', &mut reply).await?;
            io::Result::Ok(())
        };
        match tokio::time::timeout(self.limit, exchange).await {
            Err(_) => return Err(Trouble::Late(format!("{name}.{call} didn't answer within {:?}.", self.limit))),
            Ok(Err(e)) => return Err(Trouble::Died(format!("{name} ended during {call}: {e}"))),
            Ok(Ok(())) if reply.len() as u64 == LONGEST_ANSWER => return Err(Trouble::Answer(format!("{name}.{call} answered too much."))),
            Ok(Ok(())) if reply.last() != Some(&b'\n') => return Err(Trouble::Died(format!("{name} ended during {call}."))),
            Ok(Ok(())) => {}
        }
        let odd = |why: String| Trouble::Answer(format!("{name}.{call} gave no usable answer: {why}"));
        let reply: Reply = serde_json::from_slice(&reply).map_err(|e| odd(e.to_string()))?;
        if reply.id != id && !(reply.id == 0 && reply.why.is_some()) {
            return Err(odd(format!("it answered request {} instead of {id}", reply.id)));
        }
        if let Some(why) = reply.why {
            return Err(Trouble::Refused(format!("{name}.{call}: {why}")));
        }
        let ok = reply.ok.ok_or_else(|| odd("it is empty".into()))?;
        serde_json::from_str(ok.get()).map_err(|e| odd(e.to_string()))
    }
}
