//! `select_graphic_rendition` (spec 06): positional reset, colour tables, text flags, and
//! extended colours (38/48 with 5 or 2), with Python's comparisons for non-int arguments.

use alloc::string::String;

use super::{Ops, SgrAttr, R};
use crate::fault::Fault;
use crate::graphics::{self, push_hex2};
use crate::style::Style;

/// The int a dictionary lookup or `==` sees (`True` is 1, `1.0` equals 1).
fn key(a: &SgrAttr) -> Option<i64> {
    match *a {
        SgrAttr::Int(n) => Some(n),
        SgrAttr::Float(f) if f.abs() < 9.2e18 && (f as i64) as f64 == f => Some(f as i64),
        _ => None,
    }
}

fn type_name(a: &SgrAttr) -> &'static str {
    match a {
        SgrAttr::Int(_) => "int",
        SgrAttr::Float(_) => "float",
        SgrAttr::Null => "NoneType",
        SgrAttr::Other(t) => t,
    }
}

#[derive(Default)]
struct Replace {
    fg: Option<u32>,
    bg: Option<u32>,
    set: u8,
    clear: u8,
}

pub fn select_graphic_rendition<O: Ops + ?Sized>(o: &mut O, attrs: &[SgrAttr]) -> R<O> {
    let s = o.state();
    let default_attrs = [SgrAttr::Int(0)];
    let attrs = if attrs.is_empty() {
        &default_attrs[..]
    } else {
        attrs
    };
    let mut base = s.cursor.attrs;
    let mut rep = Replace::default();
    let mut i = 0;
    let next = |i: &mut usize| {
        let v = attrs.get(*i);
        *i += 1;
        v
    };
    while let Some(a) = next(&mut i) {
        let Some(k) = key(a) else { continue };
        if k == 0 {
            base = s.default_char();
            rep = Replace::default();
        } else if let Some(c) = graphics::fg_ansi(k) {
            rep.fg = Some(c);
        } else if let Some(c) = graphics::bg_ansi(k) {
            rep.bg = Some(c);
        } else if let Some((bit, on)) = graphics::text(k) {
            if on {
                rep.set |= bit;
                rep.clear &= !bit;
            } else {
                rep.clear |= bit;
                rep.set &= !bit;
            }
        } else if let Some(c) = graphics::fg_aixterm(k) {
            rep.fg = Some(c);
        } else if let Some(c) = graphics::bg_aixterm(k) {
            rep.bg = Some(c);
        } else if k == 38 || k == 48 {
            let Some(sel) = next(&mut i) else { break };
            let color = match key(sel) {
                Some(5) => {
                    let Some(m) = next(&mut i) else { continue };
                    let Some(idx) = (match m {
                        SgrAttr::Int(n) => Some(*n),
                        other => {
                            return Err(Fault::ListIndexType {
                                type_name: type_name(other),
                            }
                            .into())
                        }
                    }) else {
                        continue;
                    };
                    let idx = if idx < 0 { idx + 256 } else { idx };
                    if !(0..256).contains(&idx) {
                        continue;
                    }
                    s.styles.color_id(&graphics::palette_hex(idx as usize))
                }
                Some(2) => {
                    let rgb = [next(&mut i), next(&mut i), next(&mut i)];
                    let [Some(r), Some(g), Some(b)] = rgb else {
                        continue;
                    };
                    let mut hex = String::new();
                    for v in [r, g, b] {
                        match v {
                            SgrAttr::Int(n) => push_hex2(&mut hex, *n),
                            other => {
                                return Err(Fault::HexFormatType {
                                    type_name: type_name(other),
                                }
                                .into())
                            }
                        }
                    }
                    s.styles.color_id(&hex)
                }
                _ => continue,
            };
            if k == 38 {
                rep.fg = Some(color);
            } else {
                rep.bg = Some(color);
            }
        }
    }
    let old = s.styles.get(base.style);
    let style = Style {
        fg: rep.fg.unwrap_or(old.fg),
        bg: rep.bg.unwrap_or(old.bg),
        flags: crate::style::Flags((old.flags.0 | rep.set) & !rep.clear),
    };
    s.cursor.attrs = base.with_style(s.styles.intern(style));
    Ok(())
}
