import std;
import os;
import contract;

// -1 if it can't be read.
fn size(ask: const contract::SizeAsk&, out: contract::SizeOut&) {
    var text: u8[>..] = [];
    out.bytes = if read_file(ask.path, text) { text.len } else { -1 };
}
