//! Replays the screen files of the conformance corpus (spec 10 §1.2) against the core:
//! buffer (key presence included), cursor, dirty, modes, margins, tab stops, charsets, title,
//! savepoints, replies, history, display, exception types and, in trace.jsonl, every call.
//! Cases that need a Python-only construct are skipped, counted and printed with the reason.

mod common;

use std::collections::BTreeMap;

/// The number of cases each file may skip (the reasons are printed).
fn replay(file: &str, allowed_skips: usize) {
    let mut passed = 0;
    let mut failed = Vec::new();
    let mut skipped: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for case in common::load(file) {
        let id = case["id"].as_str().unwrap_or("?").to_string();
        match common::run_screen_case(&case) {
            Err(reason) => skipped.entry(reason).or_default().push(id),
            Ok(diffs) if diffs.is_empty() => passed += 1,
            Ok(diffs) => failed.push((id, diffs)),
        }
    }
    let nskip: usize = skipped.values().map(Vec::len).sum();
    println!(
        "{file}: {passed} passed, {} failed, {nskip} skipped",
        failed.len()
    );
    for (reason, ids) in &skipped {
        println!("  skipped ({reason}): {}", ids.join(", "));
    }
    for (id, diffs) in failed.iter().take(15) {
        println!("  FAIL {id}");
        for d in diffs.iter().take(4) {
            let d: String = d.chars().take(600).collect();
            println!("      {d}");
        }
    }
    assert!(failed.is_empty(), "{file}: {} cases failed", failed.len());
    assert!(
        nskip <= allowed_skips,
        "{file}: {nskip} skips, {allowed_skips} allowed"
    );
}

#[test]
fn screen_a() {
    replay("screen-a.jsonl", 0);
}

#[test]
fn screen_b() {
    replay("screen-b.jsonl", 0);
}

#[test]
fn screen_c() {
    replay("screen-c.jsonl", 1);
}

#[test]
fn history() {
    replay("history.jsonl", 1);
}

#[test]
fn trace() {
    replay("trace.jsonl", 0);
}

#[test]
fn fuzz() {
    replay("fuzz.jsonl", 0);
}
