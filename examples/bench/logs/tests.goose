// `rgb test` runs this. An assert that fails names its line.
import std;
import os;
import contract;
import logs;

fn main() {
    let path = "logs_test.log";
    let text = "10.0.0.7 GET /a 200 5 30\n10.0.0.8 GET /b 503 7 90\n10.0.0.9 GET /c 404 1 10\n";
    assert(write_file(path, text));
    let ask = contract::ScanAsk { path: path };
    var out = contract::ScanOut { .. };
    scan(ask, out);
    delete_file(path);
    assert(out.lines == 3 && out.errors == 1 && out.bytes == 13 && out.slowest_ms == 90 && out.p95_ms == 30);
    print("ok");
}
