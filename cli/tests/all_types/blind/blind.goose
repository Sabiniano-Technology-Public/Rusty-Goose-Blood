import std;
import os;
import contract;

// -1 if it can't be read.
fn guess(ask: const contract::GuessAsk&, out: contract::GuessOut&) {
    var text: u8[>..] = [];
    out.bytes = if read_file(ask.path, text) { text.len } else { -1 };
}
