// Written by `rgb gen` from app.rgb. Changes here are lost.
// Answers one JSON request per line, and keeps nothing between them.
import std;
import json;
import os;
import contract;
import crunch;

fn refuse(out: u8[>..]&, id: i64, why: const u8[:]) {
    var w = json::Writer { out: out, .. };
    json::write_object(w) {
        json::write_key(w, "id"); json::write_int(w, id);
        json::write_key(w, "why"); json::write_string(w, why);
    };
}

fn answer(line: const u8[:], out: u8[>..]&) {
    var room = contract::Room { .. };
    let root, err = json::parse(line, room.doc, room.decoded);
    guard root else { refuse(out, 0, err); return; }
    contract::read_raw(json::member(root, "raw"), room);
    let id, _ = json::as_i64(json::member(root, "id"));
    let call, _ = json::as_string(json::member(root, "call"));
    let ask = json::member(root, "ask");
    var w = json::Writer { out: out, .. };
    if call == "contract" {
        json::write_object(w) {
            json::write_key(w, "id"); json::write_int(w, id);
            json::write_key(w, "ok"); json::write_string(w, contract::FINGERPRINT);
        };
        return;
    }
    if call == "average_of" {
        let given = contract::take_AverageOfAsk(ask, "ask", room);
        if room.bad.len > 0 { refuse(out, id, room.bad); return; }
        var gives = contract::AverageOfOut { .. };
        average_of(given, gives);
        json::write_object(w) {
            json::write_key(w, "id"); json::write_int(w, id);
            json::write_key(w, "ok"); contract::put(w, gives);
        };
        return;
    }
    refuse(out, id, "There is no such call.");
}

fn main() {
    loop {
        var line: u8[>..] = [];
        guard read_line(line) else { return; }
        var out: u8[>..] = [];
        answer(line, out);
        out.push('\n');
        write_stdout(out);
        flush_stdout();
        trim_memory();
    }
}
