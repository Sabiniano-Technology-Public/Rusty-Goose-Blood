// `rgb test` runs this. An assert that fails names its line.
import std;
import contract;
import crunch;

fn main() {
    let values = [4.0, 9.0, 2.0];
    let ask = contract::SummariseAsk { values: values };
    var out = contract::SummariseOut { .. };
    summarise(ask, out);
    assert(out.count == 3 && out.average == 5.0);
    assert(out.highest.len == 1 && out.highest[0] == 9.0);

    let none: f64[>..] = [];
    let empty = contract::SummariseAsk { values: none };
    var nothing = contract::SummariseOut { .. };
    summarise(empty, nothing);
    assert(nothing.count == 0 && nothing.highest.len == 0);
    print("ok");
}
