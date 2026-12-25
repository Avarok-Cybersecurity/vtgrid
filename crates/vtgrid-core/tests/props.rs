//! Property tests: (a) any split of an input into feeds gives the same listener calls as the
//! whole input, text runs aside; (b) no input panics the parser or the screen (plain and
//! history, any size); (c) the native screen and the fully overridden (tracing) screen end
//! in the same state.

mod common;

use std::collections::BTreeSet;

use proptest::prelude::*;
use serde_json::{json, Value};
use vtgrid_core::dispatch::{wrapped, ScreenSink};
use vtgrid_core::{Event, Method, Native, Ops, Parser, Screen, Sink, Tables, VecHost};

const TOKENS: &[&str] = &[
    "a",
    "xyz",
    "\u{4e2d}",
    "\u{301}",
    "\u{200b}",
    "\u{1f600}",
    "e\u{301}",
    "\r",
    "\n",
    "\t",
    "\x08",
    "\x07",
    "\x0e",
    "\x0f",
    "\x00",
    "\x7f",
    "\x18",
    "\x1b",
    "\x1b[",
    "\x1b]",
    "\x1b#8",
    "\x1b(0",
    "\x1b%@",
    "\x1b7",
    "\x1b8",
    "\x1bD",
    "\x1bM",
    "\x1bc",
    "\x1bE",
    "\x1bH",
    "[",
    "?",
    ";",
    "$",
    ">",
    " ",
    "0",
    "1",
    "2",
    "5",
    "9",
    "12345",
    "H",
    "J",
    "K",
    "L",
    "M",
    "P",
    "@",
    "X",
    "m",
    "h",
    "l",
    "r",
    "n",
    "c",
    "g",
    "A",
    "B",
    "C",
    "D",
    "G",
    "d",
    "\u{9b}",
    "\u{9c}",
    "\u{9d}",
    "\u{85}",
    "\x1b\\",
    "0;t\x07",
    "\x1b[?5h",
    "\x1b[?6h",
    "\x1b[?3h",
    "\x1b[4h",
    "\x1b[20h",
    "\x1b[?7l",
    "\x1b[2;4r",
    "\x1b[38;5;200m",
    "\x1b[48;2;1;2;3m",
];

fn input() -> impl Strategy<Value = String> {
    prop::collection::vec(prop::sample::select(TOKENS), 0..60).prop_map(|v| v.concat())
}

struct Rec(Vec<Value>);

impl Sink for Rec {
    type Error = ();
    fn event(&mut self, ev: Event<'_>) -> Result<(), ()> {
        let (n, a, k) = common::steps::event_form(&ev);
        match (self.0.last_mut(), &ev) {
            (Some(last), Event::Draw(t)) if last[0] == "draw" => {
                let joined = format!("{}{t}", last[1][0].as_str().unwrap_or(""));
                *last = json!(["draw", [joined], {}]);
            }
            _ => self.0.push(json!([n, a, k])),
        }
        Ok(())
    }
    fn select_other_charset(&mut self, code: char, use_utf8: &mut bool) -> Result<(), ()> {
        self.0.push(json!(["%", code.to_string()]));
        *use_utf8 = code != '@';
        Ok(())
    }
}

fn events(chunks: &[&str]) -> Vec<Value> {
    let mut p = Parser::new(Tables::stock(), true);
    let mut r = Rec(Vec::new());
    for c in chunks {
        let _ = p.feed(c, &mut r);
    }
    r.0
}

fn split_at_chars(s: &str, cuts: &[usize]) -> Vec<String> {
    let chars: Vec<char> = s.chars().collect();
    let mut points: BTreeSet<usize> = cuts.iter().map(|c| c % (chars.len() + 1)).collect();
    points.insert(chars.len());
    let mut out = Vec::new();
    let mut start = 0;
    for p in points {
        out.push(chars[start..p].iter().collect());
        start = p;
    }
    out
}

fn native(columns: i64, lines: i64, history: Option<(i64, f64)>) -> Native<VecHost> {
    match history {
        Some((size, ratio)) => Native::new_history(columns, lines, size, ratio, VecHost::new())
            .expect("size")
            .expect("init"),
        None => Native::new(columns, lines, VecHost::new()).expect("init"),
    }
}

proptest! {
    #[test]
    fn any_split_gives_the_same_calls(s in input(), cuts in prop::collection::vec(0usize..200, 0..8)) {
        let parts = split_at_chars(&s, &cuts);
        let refs: Vec<&str> = parts.iter().map(String::as_str).collect();
        prop_assert_eq!(events(&refs), events(&[&s]));
    }

    #[test]
    fn nothing_panics(s in input(), columns in -2i64..12, lines in -2i64..7, hist in prop::option::of((0i64..8, 0.0f64..2.0)), pages in 0u8..4) {
        let mut n = native(columns, lines, hist);
        let mut p = Parser::new(Tables::stock(), true);
        let _ = n.feed(&mut p, &s);
        for i in 0..pages {
            let m = if i % 2 == 0 { Method::PrevPage } else { Method::NextPage };
            let _ = wrapped(&mut n, m, |o| if m == Method::PrevPage { o.prev_page() } else { o.next_page() });
        }
        let _ = n.feed(&mut p, &s);
        let _ = n.screen.display();
        let _ = n.screen.drain_dirty();
    }

    #[test]
    fn native_and_overridden_screens_agree(s in input(), columns in 1i64..12, lines in 1i64..7, hist in prop::option::of((0i64..8, 0.0f64..1.5))) {
        let mut n = native(columns, lines, hist);
        let screen = match hist {
            Some((size, ratio)) => Screen::new_history(columns, lines, size, ratio).expect("size"),
            None => Screen::new(columns, lines),
        };
        let mut t = common::tracer::Tracer::new(screen, false);
        prop_assert!(wrapped(&mut t, Method::Reset, |o| o.reset()).is_ok());
        let (mut p1, mut p2) = (Parser::new(Tables::stock(), true), Parser::new(Tables::stock(), true));
        let r1 = n.feed(&mut p1, &s);
        let r2 = p2.feed(&s, &mut ScreenSink(&mut t));
        prop_assert_eq!(r1, r2);
        let none = BTreeSet::new();
        let a = common::snapshot::snapshot(&n.screen, &n.host, &none);
        let b = common::snapshot::snapshot(&t.screen, &t.host, &none);
        prop_assert_eq!(a, b);
        prop_assert_eq!(n.screen.display(), t.screen.display());
    }
}

#[test]
fn huge_inputs_are_linear() {
    let mut n = native(80, 24, Some((100, 0.5)));
    let mut p = Parser::new(Tables::stock(), true);
    let line = "\x1b[1;31mhello\x1b[0m world \u{4e2d}\u{301} 0123456789\r\n";
    let text: String = line.repeat(20_000);
    assert!(n.feed(&mut p, &text).is_ok());
    let osc = format!("\x1b]2;{}", "x".repeat(2_000_000));
    assert!(n.feed(&mut p, &osc).is_ok());
    assert!(n.feed(&mut p, "\x07").is_ok());
    assert_eq!(n.screen.title.len(), 2_000_000);
    let params = format!("\x1b[{}m", "1;".repeat(200_000));
    assert!(n.feed(&mut p, &params).is_ok());
}
