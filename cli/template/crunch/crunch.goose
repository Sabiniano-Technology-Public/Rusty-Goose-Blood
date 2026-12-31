import std;
import contract;

fn summarise(ask: const contract::SummariseAsk&, out: contract::SummariseOut&) {
    out.count = ask.values.len;
    guard ask.values.len > 0 else { return; }
    var sum = 0.0;
    var highest = ask.values[0];
    for v in ask.values {
        sum += v;
        highest = max(highest, v);
    }
    out.average = sum / ask.values.len;
    out.highest.push(highest);
}
