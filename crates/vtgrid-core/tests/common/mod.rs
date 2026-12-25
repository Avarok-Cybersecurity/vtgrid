//! Shared conformance harness: replays `docs/spec/conformance/*.jsonl` against the core.
#![allow(dead_code)]

pub mod calls;
pub mod snapshot;
pub mod steps;
pub mod tracer;

use std::collections::BTreeSet;

use serde_json::{json, Map, Value};
use vtgrid_core::dispatch::wrapped;
use vtgrid_core::{Flags, Method, Ops, Screen};

use steps::{StepErr, Stream};
use tracer::Tracer;

pub fn load(file: &str) -> Vec<Value> {
    let path = format!(
        "{}/../../docs/spec/conformance/{file}",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    text.lines()
        .map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("{path}: {e}")))
        .collect()
}

pub fn b64(s: &str) -> Vec<u8> {
    let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let (mut out, mut acc, mut bits) = (Vec::new(), 0u32, 0);
    for c in s.bytes().filter(|&c| c != b'=') {
        let v = alphabet.iter().position(|&a| a == c).unwrap_or(0) as u32;
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    out
}

fn make_screen(spec: &Value) -> Screen {
    let cols = spec["columns"].as_i64().unwrap_or(0);
    let lines = spec["lines"].as_i64().unwrap_or(0);
    if spec["cls"] == "HistoryScreen" {
        // pyte's documented defaults for HistoryScreen (history=100, ratio=0.5), applied
        // here because the corpus omits keyword arguments the case did not pass.
        let size = spec["kwargs"]["history"].as_i64().unwrap_or(100);
        let ratio = spec["kwargs"]["ratio"].as_f64().unwrap_or(0.5);
        Screen::new_history(cols, lines, size, ratio).unwrap_or_else(|| Screen::new(cols, lines))
    } else {
        Screen::new(cols, lines)
    }
}

fn drain(t: &mut Tracer, dirty: &mut BTreeSet<i64>) {
    let d = t.screen.drain_dirty();
    if d.replaced {
        dirty.clear();
    }
    dirty.extend(d.lines);
}

/// Runs one screen case. `Err(reason)` if skipped; `Ok(diffs)` otherwise.
pub fn run_screen_case(case: &Value) -> Result<Vec<String>, &'static str> {
    let input = &case["input"];
    let expected = case["expected"].as_object().ok_or("no expected")?;
    let mut t = Tracer::new(
        make_screen(&input["screen"]),
        expected.contains_key("trace"),
    );
    let mut dirty = BTreeSet::new();
    let mut errors = Vec::new();
    let mut trace = Vec::new();
    if let Err(f) = wrapped(&mut t, Method::Reset, |o| o.reset()) {
        errors.push(json!([-1, f.kind().name()]));
    }
    drain(&mut t, &mut dirty);
    let take_log = |t: &mut Tracer, i: i64, trace: &mut Vec<Value>| {
        if let Some(log) = t.log.as_mut() {
            if !log.is_empty() {
                trace.push(json!([i, std::mem::take(log)]));
            }
        }
    };
    take_log(&mut t, -1, &mut trace);
    let mut stream =
        (!input["stream"].is_null()).then(|| Stream::new(input["stream"]["cls"] == "ByteStream"));
    for (i, step) in input["steps"]
        .as_array()
        .ok_or("no steps")?
        .iter()
        .enumerate()
    {
        let r = run_step(&mut t, stream.as_mut(), step);
        drain(&mut t, &mut dirty);
        match r {
            Ok(()) => {}
            Err(StepErr::Fault(f)) => errors.push(json!([i, f.kind().name()])),
            Err(StepErr::Skip(why)) => return Err(why),
        }
        if step.get("clear_dirty").is_some() {
            dirty.clear();
        }
        take_log(&mut t, i as i64, &mut trace);
    }
    let mut actual = snapshot::snapshot(&t.screen, &t.host, &dirty);
    match t.screen.display() {
        Ok(lines) => actual.insert("display".into(), json!(lines)),
        Err(e) => actual.insert("display_error".into(), json!([e.kind().name()])),
    };
    if let Some(st) = &stream {
        actual.insert("use_utf8".into(), json!(st.parser.use_utf8));
    }
    actual.insert("errors".into(), Value::Array(errors));
    actual.insert("trace".into(), Value::Array(trace));
    let mut diffs = snapshot::compare(expected, &actual);
    if expected.contains_key("display") != actual.contains_key("display") {
        diffs.push(format!(
            "display presence differs: got {:?}",
            actual.get("display_error")
        ));
    }
    Ok(diffs)
}

fn run_step(t: &mut Tracer, stream: Option<&mut Stream>, step: &Value) -> Result<(), StepErr> {
    if let Some(text) = step.get("feed") {
        let st = stream.ok_or(StepErr::Skip("feed without a stream"))?;
        return steps::feed(t, st, text.as_str(), None);
    }
    if let Some(b) = step.get("feed_b64") {
        let st = stream.ok_or(StepErr::Skip("feed without a stream"))?;
        return steps::feed(t, st, None, Some(&b64(b.as_str().unwrap_or(""))));
    }
    if let Some(name) = step.get("call") {
        let empty = Map::new();
        let args = step["args"].as_array().map(Vec::as_slice).unwrap_or(&[]);
        let kw = step["kwargs"].as_object().unwrap_or(&empty);
        return calls::call(t, name.as_str().unwrap_or(""), args, kw);
    }
    if let Some(n) = step.get("add_tabstop") {
        t.screen
            .tabstops
            .insert(n.as_i64().ok_or(StepErr::Skip("tabstop"))?);
        return Ok(());
    }
    if let Some(sa) = step.get("setattr") {
        let (target, attr, v) = (&sa[0], &sa[1], &sa[2]);
        match (target.as_str(), attr.as_str()) {
            (Some("cursor"), Some("x")) => {
                t.screen.cursor.x = v.as_i64().ok_or(StepErr::Skip("x"))?
            }
            (Some("cursor"), Some("y")) => {
                t.screen.cursor.y = v.as_i64().ok_or(StepErr::Skip("y"))?
            }
            (Some("cursor"), Some("hidden")) => {
                t.screen.cursor.hidden = v.as_bool().ok_or(StepErr::Skip("hidden"))?
            }
            (Some("stream"), Some("use_utf8")) => {
                let st = stream.ok_or(StepErr::Skip("no stream"))?;
                st.parser.use_utf8 = v.as_bool().ok_or(StepErr::Skip("use_utf8"))?;
            }
            _ => return Err(StepErr::Skip("setattr target")),
        }
        return Ok(());
    }
    if let Some(p) = step.get("put") {
        let (y, x) = (p[0].as_i64().unwrap_or(0), p[1].as_i64().unwrap_or(0));
        let a = &p[3];
        let mut flags = Flags(0);
        for (name, bit) in Flags::FIELDS {
            flags = flags.with(bit, a[name].as_bool().unwrap_or(false));
        }
        let cell = t.screen.make_cell(
            p[2].as_str().unwrap_or(""),
            a["fg"].as_str().unwrap_or("default"),
            a["bg"].as_str().unwrap_or("default"),
            flags,
        );
        let row = t.screen.row_or_insert(y);
        t.screen.put_cell(row, x, cell);
        return Ok(());
    }
    if step.get("clear_dirty").is_some() {
        return Ok(());
    }
    Err(StepErr::Skip("unknown step"))
}
