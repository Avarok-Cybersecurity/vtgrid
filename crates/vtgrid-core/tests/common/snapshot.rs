//! The state snapshot of spec 10 §1.2, built from the core, and its comparison with the
//! recorded one (buffer and history rows as mappings: key presence matters, order does not).

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{json, Map, Value};
use vtgrid_core::{Cell, CellData, Charset, Flags, RowId, Screen, StyleId, VecHost};

pub fn attrs_json(s: &Screen, style: StyleId) -> Value {
    let (fg, bg, flags) = s.style_parts(style);
    let mut m = Map::new();
    if fg != "default" {
        m.insert("fg".into(), json!(fg));
    }
    if bg != "default" {
        m.insert("bg".into(), json!(bg));
    }
    for (name, bit) in Flags::FIELDS {
        if flags.has(bit) {
            m.insert(name.into(), json!(true));
        }
    }
    Value::Object(m)
}

fn data_string(s: &Screen, cell: Cell) -> String {
    match s.cell_data(cell) {
        CellData::Char(c) => c.to_string(),
        CellData::Str(t) => t.to_string(),
    }
}

fn row_json(s: &Screen, row: RowId) -> Value {
    let cells: Vec<Value> = s
        .cells(row)
        .into_iter()
        .map(|(x, c)| {
            let a = attrs_json(s, c.style);
            if a.as_object().is_some_and(|m| m.is_empty()) {
                json!([x, data_string(s, c)])
            } else {
                json!([x, data_string(s, c), a])
            }
        })
        .collect();
    Value::Array(cells)
}

fn charset_name(c: &Charset) -> Value {
    c.name().map_or(Value::Null, |n| json!(n))
}

/// Every field the core owns, before `display` is read.
pub fn snapshot(s: &Screen, host: &VecHost, dirty: &BTreeSet<i64>) -> Map<String, Value> {
    let mut m = Map::new();
    m.insert("columns".into(), json!(s.columns));
    m.insert("lines".into(), json!(s.lines));
    let buffer: Vec<Value> = s
        .rows()
        .into_iter()
        .map(|(y, r)| json!([y, row_json(s, r)]))
        .collect();
    m.insert("buffer".into(), Value::Array(buffer));
    let c = s.cursor;
    let cursor = json!({"x": c.x, "y": c.y, "hidden": c.hidden, "data": data_string(s, c.attrs), "attrs": attrs_json(s, c.attrs.style)});
    m.insert("cursor".into(), cursor);
    m.insert("dirty".into(), json!(dirty.iter().collect::<Vec<_>>()));
    m.insert("mode".into(), json!(s.mode.iter().collect::<Vec<_>>()));
    m.insert(
        "tabstops".into(),
        json!(s.tabstops.iter().collect::<Vec<_>>()),
    );
    m.insert(
        "margins".into(),
        s.margins.map_or(Value::Null, |g| json!([g.top, g.bottom])),
    );
    m.insert("charset".into(), json!(s.charset));
    m.insert("g0".into(), charset_name(&s.g0_charset));
    m.insert("g1".into(), charset_name(&s.g1_charset));
    m.insert("title".into(), json!(s.title));
    m.insert("icon_name".into(), json!(s.icon_name));
    m.insert("saved_columns".into(), json!(s.saved_columns));
    let sps: Vec<Value> = host
        .savepoints
        .iter()
        .map(|p| {
            json!({"x": p.cursor.x, "y": p.cursor.y, "hidden": p.cursor.hidden, "attrs": attrs_json(s, p.cursor.attrs.style),
                "g0": charset_name(&p.g0_charset), "g1": charset_name(&p.g1_charset), "charset": p.charset,
                "origin": p.origin, "wrap": p.wrap})
        })
        .collect();
    m.insert("savepoints".into(), Value::Array(sps));
    m.insert(
        "default_char_reverse".into(),
        json!(s.mode.contains(vtgrid_core::modes::DECSCNM)),
    );
    m.insert("replies".into(), json!(host.replies));
    if let Some(h) = &s.history {
        let rows = |d: &std::collections::VecDeque<RowId>| {
            Value::Array(d.iter().map(|&r| row_json(s, r)).collect())
        };
        m.insert(
            "history".into(),
            json!({"position": h.position, "size": h.size, "ratio": h.ratio, "top_maxlen": h.maxlen,
                "bottom_maxlen": h.maxlen, "top": rows(&h.top), "bottom": rows(&h.bottom)}),
        );
    }
    m
}

type RowMap = BTreeMap<i64, Value>;

fn row_map(cells: &Value) -> RowMap {
    let mut out = RowMap::new();
    for c in cells.as_array().into_iter().flatten() {
        let attrs = c.get(2).cloned().unwrap_or_else(|| json!({}));
        out.insert(c[0].as_i64().unwrap_or(i64::MIN), json!([c[1], attrs]));
    }
    out
}

fn buffer_map(b: &Value) -> BTreeMap<i64, RowMap> {
    b.as_array()
        .into_iter()
        .flatten()
        .map(|e| (e[0].as_i64().unwrap_or(i64::MIN), row_map(&e[1])))
        .collect()
}

fn history_norm(h: &Value) -> Value {
    let mut h = h.clone();
    for side in ["top", "bottom"] {
        let rows: Vec<Value> = h[side]
            .as_array()
            .into_iter()
            .flatten()
            .map(|r| json!(row_map(r)))
            .collect();
        h[side] = Value::Array(rows);
    }
    h
}

/// Compares the fields present in `expected`; returns a description of the first mismatches.
pub fn compare(expected: &Map<String, Value>, actual: &Map<String, Value>) -> Vec<String> {
    let mut diffs = Vec::new();
    for (k, want) in expected {
        let Some(got) = actual.get(k) else { continue };
        let same = match k.as_str() {
            "buffer" => buffer_map(want) == buffer_map(got),
            "history" => history_norm(want) == history_norm(got),
            "errors" => {
                let strip = |v: &Value| -> Vec<Value> {
                    v.as_array()
                        .into_iter()
                        .flatten()
                        .map(|e| json!([e[0], e[1]]))
                        .collect()
                };
                strip(want) == strip(got)
            }
            "display_error" => want.get(0) == got.get(0),
            "ratio" => want.as_f64() == got.as_f64(),
            _ => want == got,
        };
        if !same {
            diffs.push(format!("{k}: expected {want}, got {got}"));
        }
    }
    diffs
}
