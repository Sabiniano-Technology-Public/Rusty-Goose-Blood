// `rgb test` runs this. An assert that fails names its line.
import std;
import contract;
import crunch;

fn main() {
    let values = [1.0, 2.0, 6.0];
    let ask = contract::AverageOfAsk { values: values };
    var out = contract::AverageOfOut { .. };
    average_of(ask, out);
    assert(out.average == 3.0);
    print("ok");
}
