import std;
import contract;

fn at(sorted: f64[:], hundredths: i64) -> f64 { sorted[(sorted.len - 1) * hundredths / 100] }

fn report(ask: const contract::ReportAsk&, out: contract::ReportOut&) {
    out.count = ask.values.len;
    guard ask.values.len > 0 else { return; }
    var sorted: f64[>..] = [];
    var sum = 0.0;
    for v in ask.values { sorted.push(v); sum += v; }
    sort(sorted);
    out.mean = sum / sorted.len;
    out.p50 = at(sorted, 50);
    out.p95 = at(sorted, 95);
    out.p99 = at(sorted, 99);
    out.highest = sorted[sorted.len - 1];
}

fn incidents(ask: const contract::IncidentsAsk&, out: contract::IncidentsOut&) {
    var row = 0;
    for v in ask.values {
        if v > ask.limit { row++; } else { row = 0; }
        if row == 3 { out.count++; }
    }
}
