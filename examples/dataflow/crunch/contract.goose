// Written by `rgb gen` from app.rgb. Changes here are lost.
import std;
import json;
import os;

namespace contract;

let FINGERPRINT = "d66965ab48ebe628";

// --- What is given: views into the request, which are gone after the call.

struct AverageOfAsk {
    values: const f64[:],
}

// --- What is answered. Push the value of an optional field, or leave it empty.

root struct AverageOfOut {
    average: f64 = 0.0,
}

// --- Reading a request.

// Holds what the views point to. `bad` says what doesn't fit the contract.
root struct Room {
    doc: json::Node[>..] = [],
    decoded: u8[>..] = [],
    bad: u8[>..] = [],
    all_float: f64[>..] = [],
    raw_float: f64[>..] = [],
    raw_int: i64[>..] = [],
    raw: Block[>..] = [],
}

// Numbers that came behind the request, as a part of raw_float or raw_int.
struct Block { float: bool, from: i64, to: i64 }

fn read_raw(list: json::Node?, room: Room&) {
    guard list else { return; }
    json::each(list) { item =>
        var float = false;
        var size = -1;
        json::each(item) { x =>
            let kind, named = json::as_string(x);
            if named { float = kind == "float"; }
            let n, counted = json::as_i64(x);
            if counted { size = n; }
        };
        var bytes: u8[>..] = [];
        if size > 0 { read_stdin(bytes, size); }
        if float {
            let from = room.raw_float.len;
            let numbers, ok = from_bytes<f64[>..]>(bytes);
            if ok { room.raw_float.append(numbers); } else { refuse(room, "the block", "readable"); }
            room.raw.push(Block { float: true, from: from, to: room.raw_float.len });
        } else {
            let from = room.raw_int.len;
            let numbers, ok = from_bytes<i64[>..]>(bytes);
            if ok { room.raw_int.append(numbers); } else { refuse(room, "the block", "readable"); }
            room.raw.push(Block { float: false, from: from, to: room.raw_int.len });
        }
    };
}

fn refuse(room: Room&, field: const u8[:], what: const u8[:]) {
    if room.bad.len == 0 { format(room.bad, field, " must be ", what); }
}

fn take_float(n: json::Node?, field: const u8[:], room: Room&) -> f64 {
    let v, ok = json::as_f64(n);
    if !ok { refuse(room, field, "a float"); }
    return v;
}

fn take_list_float(n: json::Node?, field: const u8[:], room: Room&) -> const f64[:] {
    let from = room.all_float.len;
    var ok = false;
    if n {
        let k, sent = json::as_i64(json::member(n, "raw"));
        if sent && k >= 0 && k < room.raw.len && room.raw[k].float == true { return room.raw_float[room.raw[k].from..room.raw[k].to]; }
        match n.val { Arr => { ok = true; }, _ => {}, }
        if ok { json::each(n) { x => let one = take_float(x, field, room); room.all_float.push(one); }; }
    }
    if !ok { refuse(room, field, "a list"); }
    return room.all_float[from..];
}

fn take_AverageOfAsk(n: json::Node?, field: const u8[:], room: Room&) -> AverageOfAsk {
    let the_values = take_list_float(json::member(n, "values"), "AverageOfAsk.values", room);
    return AverageOfAsk { values: the_values };
}

// --- Writing an answer.

fn put(w: json::Writer&, v: bool) { json::write_bool(w, v); }
fn put(w: json::Writer&, v: i64) { json::write_int(w, v); }
fn put(w: json::Writer&, v: f64) { json::write_number(w, v); }
fn put(w: json::Writer&, v: const u8[:]) { json::write_string(w, v); }

// An optional field holds nothing or one value.
fn one(w: json::Writer&, len: i64) {
    assert(len <= 1);
    if len == 0 { json::write_null(w); }
}

fn put(w: json::Writer&, v: const AverageOfOut&) {
    json::write_object(w) {
        json::write_key(w, "average"); put(w, v.average);
    };
}
