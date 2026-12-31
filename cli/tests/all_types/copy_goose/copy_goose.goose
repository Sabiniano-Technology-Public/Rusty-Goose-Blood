import std;
import contract;

fn point(p: contract::Point) -> contract::NewPoint { contract::NewPoint { x: p.x, y: p.y } }

fn label(l: const contract::Label&) -> contract::NewLabel {
    var colour: contract::Colour[>..] = [];
    var at: contract::NewPoint[>..] = [];
    var tags: u8[][>..] = [];
    var note: u8[][>..] = [];
    let the_colour = l.colour; if the_colour { colour.push(the_colour); }
    let the_at = l.at; if the_at { at.push(point(the_at)); }
    for t in l.tags { tags.push(str(t)); }
    let the_note = l.note; if the_note { note.push(str(the_note)); }
    return contract::NewLabel { text: l.text, colour: colour, at: at, tags: tags, note: note };
}

fn through_goose(ask: const contract::ThroughGooseAsk&, out: contract::ThroughGooseOut&) {
    // The lists of all the others must not have got into this one.
    for m in ask.more { assert(m.labels.len == 0 || (m.labels.len == 3 && m.labels[2].text == "3" && m.labels[2].tags.len == 3)); }
    let a .= ask.all;
    out.yes = a.yes;
    out.count = a.count;
    out.ratio = a.ratio;
    out.title.append(a.title);
    out.colour = a.colour;
    out.at.push(point(a.at));
    out.label.push(label(a.label));
    let maybe_yes = a.maybe_yes; if maybe_yes { out.maybe_yes.push(maybe_yes); }
    let maybe_count = a.maybe_count; if maybe_count { out.maybe_count.push(maybe_count); }
    let maybe_ratio = a.maybe_ratio; if maybe_ratio { out.maybe_ratio.push(maybe_ratio); }
    let maybe_title = a.maybe_title; if maybe_title { out.maybe_title.push(str(maybe_title)); }
    let maybe_colour = a.maybe_colour; if maybe_colour { out.maybe_colour.push(maybe_colour); }
    let maybe_at = a.maybe_at; if maybe_at { out.maybe_at.push(point(maybe_at)); }
    let maybe_label = a.maybe_label; if maybe_label { out.maybe_label.push(label(maybe_label)); }
    for x in a.flags { out.flags.push(x); }
    out.counts.append(a.counts);
    out.ratios.append(a.ratios);
    for x in a.titles { out.titles.push(str(x)); }
    for x in a.colours { out.colours.push(x); }
    for x in a.points { out.points.push(point(x)); }
    for x in a.labels { out.labels.push(label(x)); }
    out.id = a.id;
    out.ok = a.ok;
    out.in_out = a.in_out;
    out.value.append(a.value);
    out.len = a.len;
    out.str.append(a.str);
    out.copy = a.copy;
    out.ask = a.ask;
}

fn pong(ask: const contract::PongAsk&, out: contract::PongOut&) {}

fn crash(ask: const contract::CrashAsk&, out: contract::CrashOut&) { assert(ask.value != 0); }
