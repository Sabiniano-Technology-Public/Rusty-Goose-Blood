//! Kills the app at bad moments, with the real rules. `rgb test` builds the parts first.
use serde_json::{Value, json};
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::TcpStream,
    path::Path,
    process::{Child, Command, Stdio},
};

struct App {
    child: Child,
    address: String,
}

impl App {
    fn start(data: &Path) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_watch"))
            .env("WATCH_DATA", data)
            // So few that the ledger is shortened between the readings, too.
            .env("WATCH_MANY", "3")
            .env("WATCH_ADDRESS", "127.0.0.1:0")
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let lines = BufReader::new(child.stdout.take().unwrap()).lines();
        let address = lines.map_while(Result::ok).find_map(|l| l.strip_prefix("listening on ").map(String::from)).expect("it didn't start");
        Self { child, address }
    }

    fn call(&self, method: &str, path: &str, body: &str) -> (u16, Value) {
        let mut stream = TcpStream::connect(&self.address).unwrap();
        let length = body.len();
        write!(stream, "{method} {path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {length}\r\n\r\n{body}").unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).unwrap();
        let (head, body) = answer.split_once("\r\n\r\n").unwrap();
        (head.split(' ').nth(1).unwrap().parse().unwrap(), serde_json::from_str(body).unwrap_or(json!(body)))
    }

    fn read(&self, failed: bool) -> Value {
        let (status, service) = self.call("POST", "/readings", &json!({"service": "shop", "ms": 50, "failed": failed}).to_string());
        assert_eq!(status, 200, "{service}");
        service
    }
}

/// Like a power cut for the program: it gets no chance to tidy up.
impl Drop for App {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn an_incident_survives_being_killed_after_every_reading() {
    let data = tempfile::tempdir().unwrap();
    let mut open = Vec::new();
    for failed in [true, true, true, true, false, false, false, false, false] {
        let app = App::start(data.path());
        open.push(app.read(failed)["incident"].is_object());
        drop(app);
    }
    assert_eq!(open, [false, false, true, true, true, true, true, true, false]);
    let app = App::start(data.path());
    let (_, services) = app.call("GET", "/services", "");
    assert_eq!((services["shop"]["incidents_so_far"].as_u64(), services["shop"]["readings"].as_array().unwrap().len()), (Some(1), 9));
    drop(app);
}

#[test]
fn what_was_not_decided_before_the_end_is_decided_once_at_the_start() {
    let data = tempfile::tempdir().unwrap();
    let ledger = data.path().join("ledger");
    // Killed after the third failure was recorded, before the rules were asked, in the middle of the next line.
    let mut text: String = (1..=3)
        .map(|n| format!("{{\"seq\":{n},\"at\":{n},\"event\":{{\"kind\":\"read\",\"service\":\"shop\",\"reading\":{{\"ms\":1.0,\"failed\":true}}}}}}\n"))
        .collect();
    text += "{\"seq\":4,\"at\":4,\"ev";
    fs::write(&ledger, text).unwrap();
    for _ in 0..2 {
        let app = App::start(data.path());
        let (_, services) = app.call("GET", "/services", "");
        assert_eq!(services["shop"]["incident"]["why"], "It failed 3 times in a row.");
        assert_eq!(services["shop"]["incidents_so_far"], 1);
        drop(app);
    }
    // Four events, or the snapshot in their place.
    assert!(fs::read_to_string(&ledger).unwrap().contains("\"seq\":4"));
}

#[test]
fn bad_requests_change_nothing() {
    let data = tempfile::tempdir().unwrap();
    let app = App::start(data.path());
    for body in ["", "{}", r#"{"service":"","ms":1,"failed":false}"#, r#"{"service":"shop","ms":"fast","failed":false}"#] {
        assert!((400..500).contains(&app.call("POST", "/readings", body).0), "{body}");
    }
    assert_eq!(app.call("GET", "/services", "").1, json!({}));
    drop(app);
}
