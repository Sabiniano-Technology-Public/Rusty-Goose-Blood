//! Many clients write at once, and the app is killed again and again. What it confirmed must be there in the end.
use std::{
    collections::HashSet,
    env, fs,
    io::{BufRead, BufReader, Read, Write},
    net::TcpStream,
    path::Path,
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

fn start(data: &Path) -> (Child, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_watch"))
        .env("WATCH_DATA", data)
        .env("WATCH_ADDRESS", "127.0.0.1:0")
        // So few that the ledger is shortened at most starts, too.
        .env("WATCH_MANY", "50")
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let address = lines.map_while(Result::ok).find_map(|l| l.strip_prefix("listening on ").map(String::from));
    (child, address.expect("it didn't start"))
}

/// Sends a reading, whose `ms` is a number that no other has. Returns whether the app confirmed it.
fn send(address: &str, number: u64) -> bool {
    let talk = || -> std::io::Result<String> {
        let mut stream = TcpStream::connect(address)?;
        stream.set_read_timeout(Some(Duration::from_secs(5)))?;
        let body = format!("{{\"service\":\"s{}\",\"ms\":{number},\"failed\":{}}}", number % 7, number % 11 < 4);
        let length = body.len();
        write!(
            stream,
            "POST /readings HTTP/1.1\r\nHost: x\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {length}\r\n\r\n{body}"
        )?;
        let mut answer = String::new();
        stream.read_to_string(&mut answer)?;
        Ok(answer)
    };
    talk().is_ok_and(|a| a.starts_with("HTTP/1.1 200"))
}

/// `LOAD_ROUNDS` makes it longer, for example over night.
#[test]
fn nothing_that_was_confirmed_is_lost() {
    let rounds: u32 = env::var("LOAD_ROUNDS").ok().and_then(|n| n.parse().ok()).unwrap_or(40);
    let data = tempfile::tempdir().unwrap();
    let next = Arc::new(AtomicU64::new(1));
    let confirmed = Arc::new(Mutex::new(HashSet::new()));
    let mut random = Instant::now().elapsed().subsec_nanos() as u64 ^ u64::from(std::process::id());
    for _ in 0..rounds {
        let (mut child, address) = start(data.path());
        let stop = Arc::new(AtomicBool::new(false));
        let clients: Vec<_> = (0..6)
            .map(|_| {
                let (address, next, confirmed, stop) = (address.clone(), next.clone(), confirmed.clone(), stop.clone());
                thread::spawn(move || {
                    while !stop.load(Ordering::Relaxed) {
                        let number = next.fetch_add(1, Ordering::Relaxed);
                        if send(&address, number) {
                            confirmed.lock().unwrap().insert(number);
                        }
                    }
                })
            })
            .collect();
        random = random.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        thread::sleep(Duration::from_millis(5 + (random >> 33) % 200));
        child.kill().unwrap();
        child.wait().unwrap();
        stop.store(true, Ordering::Relaxed);
        clients.into_iter().for_each(|c| c.join().unwrap());
    }
    // One more start repairs a last line that was cut off.
    let (mut child, _) = start(data.path());
    child.kill().unwrap();
    child.wait().unwrap();

    let mut kept = HashSet::new();
    for file in fs::read_dir(data.path()).unwrap().map(|e| e.unwrap().path()) {
        if file.extension().is_some_and(|e| e == "new") {
            continue;
        }
        rusty_goose_blood::verify(&file).unwrap();
        for line in fs::read_to_string(&file).unwrap().lines() {
            let line: serde_json::Value = serde_json::from_str(line).unwrap();
            if let Some(ms) = line["event"]["reading"]["ms"].as_f64() {
                kept.insert(ms as u64);
            }
        }
    }
    let confirmed = confirmed.lock().unwrap();
    let lost: Vec<_> = confirmed.difference(&kept).collect();
    assert!(lost.is_empty(), "{} of {} confirmed readings are lost: {lost:?}", lost.len(), confirmed.len());
    assert!(confirmed.len() > rounds as usize, "only {} were confirmed", confirmed.len());
    println!("{rounds} kills, {} readings confirmed, none lost", confirmed.len());
}

/// How fast the whole app is: HTTP, the ledger on disk, and both parts. `cargo test --release --test load -- --ignored --nocapture`
#[test]
#[ignore = "a measurement"]
fn how_fast() {
    let data = tempfile::tempdir().unwrap();
    let (mut child, address) = start(data.path());
    let mut took: Vec<Duration> = thread::scope(|s| {
        let clients: Vec<_> = (0..6)
            .map(|client| {
                let address = &address;
                s.spawn(move || {
                    let mut took = vec![];
                    for number in 0..1_000 {
                        let start = Instant::now();
                        assert!(send(address, client * 1_000 + number));
                        took.push(start.elapsed());
                    }
                    took
                })
            })
            .collect();
        clients.into_iter().flat_map(|c| c.join().unwrap()).collect()
    });
    let seconds = took.iter().sum::<Duration>().as_secs_f64() / 6.0;
    child.kill().unwrap();
    child.wait().unwrap();
    took.sort();
    println!("{:.0} readings per second, median {:?}, 99 of 100 below {:?}", 6_000.0 / seconds, took[3_000], took[5_940]);
}
