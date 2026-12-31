import std;
import contract;

fn average_of(ask: const contract::AverageOfAsk&, out: contract::AverageOfOut&) {
    guard ask.values.len > 0 else { return; }
    var sum = 0.0;
    for v in ask.values { sum += v; }
    out.average = sum / ask.values.len;
}
