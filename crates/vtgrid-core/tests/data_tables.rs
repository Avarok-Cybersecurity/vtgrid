//! The bundled tables against their sources: `conformance/constants.json` (stream tables,
//! events, SGR tables, palette, charsets, modes) and the NFC vectors generated from CPython.

mod common;

use serde_json::Value;
use vtgrid_core::{graphics, modes, unicode, Charset, Handler, Method, Tables};

fn constants() -> Value {
    let path = format!(
        "{}/../../docs/spec/conformance/constants.json",
        env!("CARGO_MANIFEST_DIR")
    );
    serde_json::from_str(&std::fs::read_to_string(path).expect("constants.json")).expect("json")
}

#[test]
fn stream_tables_and_events_match() {
    let c = constants();
    let s = &c["pyte.streams.Stream"];
    let t = Tables::stock();
    for (name, table) in [
        ("basic", &t.basic),
        ("escape", &t.escape),
        ("sharp", &t.sharp),
        ("csi", &t.csi),
    ] {
        let want = s[name].as_object().expect(name);
        assert_eq!(table.entries().count(), want.len(), "{name}");
        for (k, v) in want {
            let ch = k.chars().next().expect("key");
            assert_eq!(
                table.get(ch),
                Some(Handler::Known(
                    Method::from_name(v.as_str().unwrap_or("")).expect("method")
                )),
                "{name} {k:?}"
            );
        }
    }
    let events: Vec<&str> = t.event_methods().into_iter().map(Method::name).collect();
    let want: Vec<&str> = s["events"]
        .as_array()
        .expect("events")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert_eq!(events, want);
    for m in Method::ALL {
        assert_eq!(m.is_event(), want.contains(&m.name()), "{}", m.name());
    }
    let wrapped: Vec<&str> = c["pyte.screens.HistoryScreen._wrapped(private, informative)"]
        .as_array()
        .expect("wrapped")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    for m in Method::ALL {
        assert_eq!(m.is_wrapped(), wrapped.contains(&m.name()), "{}", m.name());
    }
}

#[test]
fn graphics_match() {
    let c = constants();
    let g = &c["pyte.graphics"];
    let name = |id: u32| graphics::COLOR_NAMES[id as usize];
    for k in 0..300i64 {
        let key = k.to_string();
        let check = |table: &str, got: Option<u32>| {
            assert_eq!(got.map(name), g[table][&key].as_str(), "{table} {k}");
        };
        check("FG_ANSI", graphics::fg_ansi(k));
        check("BG_ANSI", graphics::bg_ansi(k));
        check("FG_AIXTERM", graphics::fg_aixterm(k));
        check("BG_AIXTERM", graphics::bg_aixterm(k));
        let text = graphics::text(k).map(|(bit, on)| {
            let field = vtgrid_core::Flags::FIELDS
                .iter()
                .find(|f| f.1 == bit)
                .expect("bit")
                .0;
            format!("{}{field}", if on { '+' } else { '-' })
        });
        assert_eq!(text.as_deref(), g["TEXT"][&key].as_str(), "TEXT {k}");
    }
    let palette = g["FG_BG_256"].as_array().expect("palette");
    for (i, v) in palette.iter().enumerate() {
        assert_eq!(Some(graphics::palette_hex(i).as_str()), v.as_str(), "{i}");
    }
}

#[test]
fn charsets_and_modes_match() {
    let c = constants();
    for (code, map, name) in [
        ("B", Charset::Lat1, "LAT1_MAP"),
        ("0", Charset::Vt100, "VT100_MAP"),
        ("U", Charset::Ibmpc, "IBMPC_MAP"),
        ("V", Charset::Vax42, "VAX42_MAP"),
    ] {
        let want: Vec<char> = c["pyte.charsets"][name]
            .as_str()
            .expect(name)
            .chars()
            .collect();
        assert_eq!(map.table(), want, "{name}");
        assert_eq!(Charset::from_code(code), Some(map.clone()));
        assert_eq!(map.name(), Some(name));
    }
    let m = &c["pyte.modes"];
    for (name, v) in [
        ("LNM", modes::LNM),
        ("IRM", modes::IRM),
        ("DECTCEM", modes::DECTCEM),
        ("DECSCNM", modes::DECSCNM),
        ("DECOM", modes::DECOM),
        ("DECAWM", modes::DECAWM),
        ("DECCOLM", modes::DECCOLM),
    ] {
        assert_eq!(m[name].as_i64(), Some(v), "{name}");
    }
}

#[test]
fn nfc_matches_cpython_vectors() {
    let path = format!("{}/data/nfc.vectors", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(path).expect("vectors");
    let decode = |s: &str| -> String {
        s.split(' ')
            .map(|h| char::from_u32(u32::from_str_radix(h, 16).expect("hex")).expect("char"))
            .collect()
    };
    let mut n = 0;
    for line in text.lines() {
        let (input, want) = line.split_once('\t').expect("tab");
        assert_eq!(unicode::nfc(&decode(input)), decode(want), "{line}");
        n += 1;
    }
    assert_eq!(n, 3000);
    assert_eq!(unicode::nfc("e\u{301}"), "\u{e9}");
    assert_eq!(unicode::nfc("\u{1100}\u{1161}\u{11a8}"), "\u{ac01}");
    assert_eq!(unicode::combining('\u{301}'), 230);
    assert_eq!(unicode::combining('a'), 0);
}
