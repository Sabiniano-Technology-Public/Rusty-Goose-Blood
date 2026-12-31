import std;
import contract;
import crunch;

fn main() {
    let results = [0, 1, 2, 1];
    let ask = contract::SummariseAsk { results: results };
    var out = contract::SummariseOut { .. };
    summarise(ask, out);
    assert(out.total == 4 && out.failed == 2 && out.blocked == 1);
    print("ok");
}
