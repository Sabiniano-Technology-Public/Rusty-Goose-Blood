// Written by `rgb gen` from app.rgb. Changes here are lost.
import std;
import json;

namespace contract;

let FINGERPRINT = "739411ca3fa79347";

// --- What is given: views into the request, which are gone after the call.

// One look at a service.
struct Reading {
    ms: f64,
    failed: bool,
}

struct SummariseAsk {
    readings: const Reading[:],
}

// --- What is answered. Push the value of an optional field, or leave it empty.

// The last readings of a service in a few numbers.
root struct SummariseOut {
    count: i64 = 0,
    failures: i64 = 0,
    // How many of the newest readings failed, or worked, without a break.
    failed_in_a_row: i64 = 0,
    worked_in_a_row: i64 = 0,
    // Of those that worked: half were faster than this. Missing if none worked.
    typical_ms: f64[>..] = [],
}

// --- Reading a request.

// Holds what the views point to. `bad` says what doesn't fit the contract.
root struct Room {
    doc: json::Node[>..] = [],
    decoded: u8[>..] = [],
    bad: u8[>..] = [],
    all_Reading: Reading[>..] = [],
}

fn refuse(room: Room&, field: const u8[:], what: const u8[:]) {
    if room.bad.len == 0 { format(room.bad, field, " must be ", what); }
}

fn take_float(n: json::Node?, field: const u8[:], room: Room&) -> f64 {
    let v, ok = json::as_f64(n);
    if !ok { refuse(room, field, "a float"); }
    return v;
}

fn take_bool(n: json::Node?, field: const u8[:], room: Room&) -> bool {
    let v, ok = json::as_bool(n);
    if !ok { refuse(room, field, "a bool"); }
    return v;
}

fn take_Reading(n: json::Node?, field: const u8[:], room: Room&) -> Reading {
    let the_ms = take_float(json::member(n, "ms"), "Reading.ms", room);
    let the_failed = take_bool(json::member(n, "failed"), "Reading.failed", room);
    return Reading { ms: the_ms, failed: the_failed };
}

fn take_list_Reading(n: json::Node?, field: const u8[:], room: Room&) -> const Reading[:] {
    let from = room.all_Reading.len;
    var ok = false;
    if n {
        match n.val { Arr => { ok = true; }, _ => {}, }
        if ok { json::each(n) { x => let one = take_Reading(x, field, room); room.all_Reading.push(one); }; }
    }
    if !ok { refuse(room, field, "a list"); }
    return room.all_Reading[from..];
}

fn take_SummariseAsk(n: json::Node?, field: const u8[:], room: Room&) -> SummariseAsk {
    let the_readings = take_list_Reading(json::member(n, "readings"), "SummariseAsk.readings", room);
    return SummariseAsk { readings: the_readings };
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

fn put(w: json::Writer&, v: const SummariseOut&) {
    json::write_object(w) {
        json::write_key(w, "count"); put(w, v.count);
        json::write_key(w, "failures"); put(w, v.failures);
        json::write_key(w, "failed_in_a_row"); put(w, v.failed_in_a_row);
        json::write_key(w, "worked_in_a_row"); put(w, v.worked_in_a_row);
        json::write_key(w, "typical_ms"); one(w, v.typical_ms.len); for x in v.typical_ms { put(w, x); }
    };
}
