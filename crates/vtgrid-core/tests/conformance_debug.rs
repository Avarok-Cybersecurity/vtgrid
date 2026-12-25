//! Replays `debug.jsonl` (spec 08) where the core is involved: the listener calls behind
//! `DebugScreen` output and `dis()`, formatted as Python's `json.dumps` would.

mod common;

use serde_json::Value;
use vtgrid_core::decode::{self, ByteDecoder};
use vtgrid_core::{Event, Parser, Sink, Tables};

/// `json.dumps` with default settings (`ensure_ascii=True`, `", "` and `": "`).
fn dumps(v: &Value, out: &mut String) {
    match v {
        Value::String(s) => {
            out.push('"');
            for c in s.chars() {
                match c {
                    '"' => out.push_str("\\\""),
                    '\\' => out.push_str("\\\\"),
                    '\n' => out.push_str("\\n"),
                    '\r' => out.push_str("\\r"),
                    '\t' => out.push_str("\\t"),
                    '\x08' => out.push_str("\\b"),
                    '\x0c' => out.push_str("\\f"),
                    c if (c as u32) < 0x20 || (c as u32) > 0x7e => {
                        let mut buf = [0u16; 2];
                        for u in c.encode_utf16(&mut buf) {
                            out.push_str(&format!("\\u{u:04x}"));
                        }
                    }
                    c => out.push(c),
                }
            }
            out.push('"');
        }
        Value::Array(a) => {
            out.push('[');
            for (i, x) in a.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                dumps(x, out);
            }
            out.push(']');
        }
        Value::Object(m) => {
            out.push('{');
            for (i, (k, x)) in m.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                dumps(&Value::String(k.clone()), out);
                out.push_str(": ");
                dumps(x, out);
            }
            out.push('}');
        }
        other => out.push_str(&other.to_string()),
    }
}

struct Writer<'a> {
    out: String,
    only: Vec<String>,
    decoder: Option<&'a mut ByteDecoder>,
}

impl Sink for Writer<'_> {
    type Error = ();
    fn event(&mut self, ev: Event<'_>) -> Result<(), ()> {
        let (name, args, kwargs) = common::steps::event_form(&ev);
        if self.only.is_empty() || self.only.contains(&name) {
            dumps(
                &Value::Array(vec![Value::String(name), args, kwargs]),
                &mut self.out,
            );
            self.out.push('\n');
        }
        Ok(())
    }
    fn select_other_charset(&mut self, code: char, use_utf8: &mut bool) -> Result<(), ()> {
        if let Some(d) = self.decoder.as_deref_mut() {
            decode::select_other_charset(code, use_utf8, d);
        }
        Ok(())
    }
}

#[test]
fn debug_output() {
    let cases = common::load("debug.jsonl");
    for case in &cases {
        let input = &case["input"];
        let mut parser = Parser::new(Tables::stock(), true);
        let (text, binary, want, trailer) = if let Some(feed) = input.get("feed") {
            (
                feed.as_str().unwrap_or("").to_string(),
                false,
                &case["expected"]["output"],
                "",
            )
        } else {
            (
                input["data"].as_str().unwrap_or("").to_string(),
                input["arg_is_bytes"] == true,
                &case["expected"]["stdout"],
                "\n",
            )
        };
        let only = input["only"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(String::from)
            .collect();
        let mut decoder = binary.then(ByteDecoder::new);
        let decoded = match decoder.as_mut() {
            Some(d) => {
                let mut s = String::new();
                d.decode(text.as_bytes(), true, &mut s);
                s
            }
            None => text,
        };
        let mut w = Writer {
            out: String::new(),
            only,
            decoder: decoder.as_mut(),
        };
        let _ = parser.feed(&decoded, &mut w);
        w.out.push_str(trailer);
        assert_eq!(Some(w.out.as_str()), want.as_str(), "{}", case["id"]);
    }
    println!("debug.jsonl: {} passed, 0 failed, 0 skipped", cases.len());
}
