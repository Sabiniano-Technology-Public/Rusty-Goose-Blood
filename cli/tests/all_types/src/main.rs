//! Sends values through Blood and Goose, and expects them back unchanged.
#[rustfmt::skip]
mod contract;

fn main() {}

#[cfg(test)]
mod tests {
    use crate::contract::*;
    use rusty_goose_blood::Trouble;

    fn label(text: &str, full: bool) -> Label {
        Label {
            text: text.into(),
            colour: full.then_some(Colour::A1),
            at: full.then_some(Point { x: 0.1, y: -2.5 }),
            tags: if full { vec!["a".into(), String::new(), "ü\n".into()] } else { vec![] },
            note: full.then(|| "\"quoted\" \\ \u{1F98A} \u{1}".into()),
        }
    }

    fn all(full: bool) -> All {
        All {
            yes: full,
            count: if full { i64::MIN } else { i64::MAX },
            ratio: if full { 1.5e300 } else { -0.1 },
            title: if full { "Zoë\t\u{7f}/\u{2028}".into() } else { String::new() },
            colour: if full { Colour::DarkRed } else { Colour::Red },
            at: Point { x: 1.0, y: 5e-324 },
            label: label("inner", full),
            maybe_yes: full.then_some(false),
            maybe_count: full.then_some(0),
            maybe_ratio: full.then_some(0.30000000000000004),
            maybe_title: full.then(String::new),
            maybe_colour: full.then_some(Colour::Red),
            maybe_at: full.then_some(Point { x: 0.0, y: 0.0 }),
            maybe_label: full.then(|| label("maybe", false)),
            flags: if full { vec![true, false] } else { vec![] },
            counts: if full { vec![1, -1] } else { vec![] },
            ratios: if full { vec![1.0, 2.25] } else { vec![] },
            titles: if full { vec!["one".into(), "two".into()] } else { vec![] },
            colours: if full { vec![Colour::A1, Colour::Red] } else { vec![] },
            points: if full { vec![Point { x: 1.0, y: 2.0 }, Point { x: 3.0, y: 4.0 }] } else { vec![] },
            labels: if full { vec![label("1", true), label("2", false), label("3", true)] } else { vec![] },
            id: 7,
            ok: true,
            in_out: 1,
            value: "v".into(),
            len: 2,
            str: "s".into(),
            copy: false,
            ask: 3,
        }
    }

    #[tokio::test]
    async fn everything_comes_back_unchanged() {
        let (blood, goose) = (CopyBlood::start().await.unwrap(), CopyGoose::start().await.unwrap());
        for full in [true, false] {
            let more = vec![all(true), all(false), all(true)];
            let there = all(full);
            assert_eq!(blood.through_blood(&ThroughBloodAsk { all: there.clone(), more: more.clone() }).await.unwrap(), there);
            assert_eq!(goose.through_goose(&ThroughGooseAsk { all: there.clone(), more }).await.unwrap(), there);
        }
        blood.ping(&PingAsk {}).await.unwrap();
        goose.pong(&PongAsk {}).await.unwrap();
    }

    #[tokio::test]
    async fn a_million_numbers_arrive() {
        let (blood, goose) = (CopyBlood::start().await.unwrap(), CopyGoose::start().await.unwrap());
        let big = All { ratios: (0..1_000_000).map(|n| f64::from(n) / 7.0).collect(), ..all(false) };
        assert!(blood.through_blood(&ThroughBloodAsk { all: big.clone(), more: vec![] }).await.unwrap() == big);
        assert!(goose.through_goose(&ThroughGooseAsk { all: big.clone(), more: vec![] }).await.unwrap() == big);
    }

    #[tokio::test]
    async fn a_crash_is_an_error_and_the_next_call_works() {
        let goose = CopyGoose::start().await.unwrap();
        assert!(matches!(goose.crash(&CrashAsk { value: 0 }).await, Err(Trouble::Died(_))));
        goose.crash(&CrashAsk { value: 1 }).await.unwrap();
    }

    #[tokio::test]
    async fn only_parts_that_may_read_files_can() {
        let path = std::env::current_dir().unwrap().join("app.rgb");
        let (there, path) = (std::fs::metadata(&path).unwrap().len() as i64, path.to_str().unwrap().to_string());
        let (reader, blind) = (Reader::start().await.unwrap(), Blind::start().await.unwrap());
        assert_eq!(reader.size(&SizeAsk { path: path.clone() }).await.unwrap().bytes, there);
        let seen = blind.guess(&GuessAsk { path }).await.unwrap().bytes;
        assert_eq!(seen, if rusty_goose_blood::sandbox_available() { -1 } else { there });
    }
}
