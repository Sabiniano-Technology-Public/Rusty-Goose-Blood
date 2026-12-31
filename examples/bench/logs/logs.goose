import std;
import os;
import contract;

// The number at `at`, and where it ends.
fn number(text: const u8[:], at: i64) -> i64, i64 {
    var i = at;
    var n = 0;
    while i < text.len && text[i] >= '0' && text[i] <= '9' { n = n * 10 + (text[i] - '0'); i++; }
    return n, i;
}

fn scan(ask: const contract::ScanAsk&, out: contract::ScanOut&) {
    var text: u8[>..] = [];
    guard read_file(ask.path, text) else { return; }
    var times: i64[>..] = [];
    var at = 0;
    while at < text.len {
        // Three words come before the numbers.
        var spaces = 0;
        while at < text.len && spaces < 3 { if text[at] == ' ' { spaces++; } at++; }
        let status, a = number(text, at);
        let bytes, b = number(text, a + 1);
        let ms, c = number(text, b + 1);
        out.lines++;
        if status >= 500 { out.errors++; }
        out.bytes += bytes;
        times.push(ms);
        at = c + 1;
    }
    guard times.len > 0 else { return; }
    sort(times);
    out.slowest_ms = times[times.len - 1];
    out.p95_ms = times[(times.len - 1) * 95 / 100];
}
