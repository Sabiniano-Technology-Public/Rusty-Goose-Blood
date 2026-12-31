import std;
import contract;

fn summarise(ask: const contract::SummariseAsk&, out: contract::SummariseOut&) {
    out.total = ask.results.len;
    for code in ask.results {
        if code == 1 { out.failed++; }
        if code == 2 { out.blocked++; }
    }
}
