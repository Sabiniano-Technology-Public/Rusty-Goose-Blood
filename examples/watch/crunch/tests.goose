// `rgb test` runs this. An assert that fails names its line.
import std;
import contract;
import crunch;

fn main() {
    var readings: contract::Reading[>..] = [];
    for ms in [30.0, 10.0, 20.0] { readings.push(contract::Reading { ms: ms, failed: false }); }
    readings.push(contract::Reading { ms: 9000.0, failed: true });
    let ask = contract::SummariseAsk { readings: readings };
    var out = contract::SummariseOut { .. };
    summarise(ask, out);
    assert(out.count == 4 && out.failures == 1);
    assert(out.failed_in_a_row == 1 && out.worked_in_a_row == 0);
    assert(out.typical_ms[0] == 20.0);

    let none: contract::Reading[>..] = [];
    let empty = contract::SummariseAsk { readings: none };
    var nothing = contract::SummariseOut { .. };
    summarise(empty, nothing);
    assert(nothing.count == 0 && nothing.typical_ms.len == 0);
    print("ok");
}
