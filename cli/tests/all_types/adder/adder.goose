import std;
import contract;

fn add(ask: const contract::AddAsk&, out: contract::AddOut&) {
    assert(ask.word == "stop");
    for x in ask.a { if x == x { out.floats += x; } else { out.odd++; } }
    for x in ask.b { out.ints += x; }
    for x in ask.c { out.floats += 1000.0 * x; }
    out.words = ask.words.len;
}
