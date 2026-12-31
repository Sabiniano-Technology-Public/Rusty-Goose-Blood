import std;
import contract;

fn summarise(ask: const contract::SummariseAsk&, out: contract::SummariseOut&) {
    var times: f64[>..] = [];
    for r in ask.readings {
        if r.failed {
            out.failures++;
            out.failed_in_a_row++;
            out.worked_in_a_row = 0;
        } else {
            times.push(r.ms);
            out.worked_in_a_row++;
            out.failed_in_a_row = 0;
        }
    }
    out.count = ask.readings.len;
    guard times.len > 0 else { return; }
    sort(times);
    // Of an even number, the lower one of the two in the middle.
    out.typical_ms.push(times[(times.len - 1) / 2]);
}
