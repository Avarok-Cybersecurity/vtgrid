//! Replays `dispatch.jsonl` (spec 10 §1.1): the listener calls a stream makes for each input,
//! split across feeds as recorded, through the core parser and (for `ByteStream`) decoder.

mod common;

use serde_json::{json, Value};
use vtgrid_core::decode::{self, ByteDecoder};
use vtgrid_core::{Event, Parser, Sink, Tables};

struct Recorder<'a> {
    calls: Vec<Value>,
    decoder: Option<&'a mut ByteDecoder>,
}

impl Sink for Recorder<'_> {
    type Error = ();
    fn event(&mut self, ev: Event<'_>) -> Result<(), ()> {
        let (name, args, kwargs) = common::steps::event_form(&ev);
        self.calls.push(json!([name, args, kwargs]));
        Ok(())
    }
    fn select_other_charset(&mut self, code: char, use_utf8: &mut bool) -> Result<(), ()> {
        if let Some(d) = self.decoder.as_deref_mut() {
            decode::select_other_charset(code, use_utf8, d);
        }
        Ok(())
    }
}

fn run(case: &Value) -> (Vec<Value>, bool) {
    let input = &case["input"];
    let use_utf8 = input["stream_attrs"]["use_utf8"].as_bool().unwrap_or(true);
    let mut parser = Parser::new(Tables::stock(), use_utf8);
    let mut decoder = (input["stream"] == "ByteStream").then(ByteDecoder::new);
    let mut calls = Vec::new();
    for chunk in input["chunks"].as_array().into_iter().flatten() {
        let text = match (&mut decoder, chunk.get("feed"), chunk.get("feed_b64")) {
            (None, Some(t), _) => t.as_str().unwrap_or("").to_string(),
            (Some(d), _, Some(b)) => {
                let mut s = String::new();
                d.decode(
                    &common::b64(b.as_str().unwrap_or("")),
                    parser.use_utf8,
                    &mut s,
                );
                s
            }
            _ => panic!("{}: chunk type does not match the stream", case["id"]),
        };
        let mut rec = Recorder {
            calls: Vec::new(),
            decoder: decoder.as_mut(),
        };
        let _ = parser.feed(&text, &mut rec);
        calls.extend(rec.calls);
    }
    (calls, parser.use_utf8)
}

#[test]
fn dispatch() {
    let mut failed = Vec::new();
    let cases = common::load("dispatch.jsonl");
    for case in &cases {
        let (calls, use_utf8) = run(case);
        let want = &case["expected"];
        if json!(calls) != want["calls"] || json!(use_utf8) != want["use_utf8"] {
            failed.push(format!(
                "{}: expected {} got {}",
                case["id"],
                want["calls"],
                json!(calls)
            ));
        }
    }
    println!(
        "dispatch.jsonl: {} passed, {} failed, 0 skipped",
        cases.len() - failed.len(),
        failed.len()
    );
    for f in failed.iter().take(20) {
        println!("  FAIL {f}");
    }
    assert!(failed.is_empty());
}
