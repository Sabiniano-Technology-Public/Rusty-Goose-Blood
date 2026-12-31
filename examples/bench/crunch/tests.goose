// `rgb test` runs this. An assert that fails names its line.
import std;
import contract;
import crunch;

fn main() {
    var values: f64[>..] = [];
    for i in 101 { values.push(100.0 - i); }
    let ask = contract::ReportAsk { values: values };
    var out = contract::ReportOut { .. };
    report(ask, out);
    assert(out.count == 101 && out.mean == 50.0 && out.p50 == 50.0 && out.p95 == 95.0 && out.highest == 100.0);
    let row = [9.0, 9.0, 9.0, 9.0, 1.0, 9.0, 9.0, 1.0, 9.0, 9.0, 9.0];
    let many = contract::IncidentsAsk { values: row, limit: 5.0 };
    var found = contract::IncidentsOut { .. };
    incidents(many, found);
    assert(found.count == 2);
    print("ok");
}
