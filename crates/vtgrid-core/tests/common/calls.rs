//! Direct method calls with Python-style arguments (`getattr(screen, name)(*args, **kwargs)`).

use serde_json::{json, Map, Value};
use vtgrid_core::dispatch::wrapped;
use vtgrid_core::{Arg, Method, Ops, PrivatePolicy, SgrAttr};

use super::steps::StepErr;
use super::tracer::Tracer;

fn arg(v: Option<&Value>) -> Result<Arg, StepErr> {
    match v {
        None => Ok(Arg::Omitted),
        Some(Value::Null) => Ok(Arg::Null),
        Some(Value::Bool(b)) => Ok(Arg::Int(i64::from(*b))),
        Some(v) => v
            .as_i64()
            .map(Arg::Int)
            .ok_or(StepErr::Skip("non-int argument")),
    }
}

fn sgr(v: &Value) -> SgrAttr {
    match v {
        Value::Bool(b) => SgrAttr::Int(i64::from(*b)),
        Value::Null => SgrAttr::Null,
        Value::String(_) => SgrAttr::Other("str"),
        v => v.as_i64().map_or_else(
            || SgrAttr::Float(v.as_f64().unwrap_or(f64::NAN)),
            SgrAttr::Int,
        ),
    }
}

fn text(v: Option<&Value>) -> Result<&str, StepErr> {
    v.and_then(Value::as_str)
        .ok_or(StepErr::Skip("non-str argument to a str parameter"))
}

fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(v) => v.as_i64() != Some(0) && v.as_str() != Some(""),
    }
}

/// `getattr(screen, name)(*args, **kwargs)`.
pub fn call(
    t: &mut Tracer,
    name: &str,
    args: &[Value],
    kw: &Map<String, Value>,
) -> Result<(), StepErr> {
    let m = Method::from_name(name).ok_or(StepErr::Skip("unknown method"))?;
    let private = kw.contains_key("private");
    let named = |k: &str| kw.get(k).or(None);
    for k in kw.keys() {
        let ok = k == "private"
            || m.shape().private == PrivatePolicy::Keyword
            || matches!(
                (m, k.as_str()),
                (Method::Resize, "lines" | "columns") | (Method::EnsureVbounds, "use_margins")
            );
        if !ok {
            return Err(StepErr::Skip("unexpected keyword"));
        }
    }
    t.outer = Some((name.to_string(), json!(args), Value::Object(kw.clone())));
    let a = |i: usize| arg(args.get(i));
    let truth = truthy(kw.get("private"));
    let mut result: Result<(), StepErr> = Ok(());
    let r = wrapped(t, m, |o| {
        m.shape().check(m, args.len(), private)?;
        let r: Result<(), StepErr> = (|| {
            use Method::*;
            match m {
                Draw => o.draw(text(args.first())?)?,
                SetTitle => o.set_title(text(args.first())?)?,
                SetIconName => o.set_icon_name(text(args.first())?)?,
                DefineCharset => o.define_charset(text(args.first())?, text(args.get(1))?)?,
                WriteProcessInput => o.write_process_input(text(args.first())?)?,
                BeforeEvent => o.before_event(text(args.first())?)?,
                AfterEvent => o.after_event(text(args.first())?)?,
                SelectGraphicRendition => {
                    o.select_graphic_rendition(&args.iter().map(sgr).collect::<Vec<_>>())?
                }
                SetMode | ResetMode => {
                    let modes: Option<Vec<i64>> = args.iter().map(Value::as_i64).collect();
                    let modes = modes.ok_or(StepErr::Skip("non-int mode"))?;
                    if m == SetMode {
                        o.set_mode(&modes, truth)?
                    } else {
                        o.reset_mode(&modes, truth)?
                    }
                }
                Resize => {
                    let l = if args.is_empty() {
                        arg(named("lines"))?
                    } else {
                        a(0)?
                    };
                    let c = if args.len() < 2 {
                        arg(named("columns"))?
                    } else {
                        a(1)?
                    };
                    o.resize(l, c)?
                }
                EnsureVbounds => {
                    let u = args.first().or(named("use_margins"));
                    o.ensure_vbounds(u.map(|v| truthy(Some(v))))?
                }
                ReportDeviceAttributes => o.report_device_attributes(a(0)?, truth)?,
                EraseInLine => o.erase_in_line(a(0)?, truth || truthy(args.get(1)))?,
                EraseInDisplay => o.erase_in_display(a(0)?, truth)?,
                CursorPosition => o.cursor_position(a(0)?, a(1)?)?,
                SetMargins => o.set_margins(a(0)?, a(1)?)?,
                InsertLines => o.insert_lines(a(0)?)?,
                DeleteLines => o.delete_lines(a(0)?)?,
                InsertCharacters => o.insert_characters(a(0)?)?,
                DeleteCharacters => o.delete_characters(a(0)?)?,
                EraseCharacters => o.erase_characters(a(0)?)?,
                ClearTabStop => o.clear_tab_stop(a(0)?)?,
                CursorUp => o.cursor_up(a(0)?)?,
                CursorUp1 => o.cursor_up1(a(0)?)?,
                CursorDown => o.cursor_down(a(0)?)?,
                CursorDown1 => o.cursor_down1(a(0)?)?,
                CursorBack => o.cursor_back(a(0)?)?,
                CursorForward => o.cursor_forward(a(0)?)?,
                CursorToColumn => o.cursor_to_column(a(0)?)?,
                CursorToLine => o.cursor_to_line(a(0)?)?,
                ReportDeviceStatus => o.report_device_status(a(0)?)?,
                CarriageReturn => o.carriage_return()?,
                Index => o.index()?,
                ReverseIndex => o.reverse_index()?,
                Linefeed => o.linefeed()?,
                Tab => o.tab()?,
                Backspace => o.backspace()?,
                SaveCursor => o.save_cursor()?,
                RestoreCursor => o.restore_cursor()?,
                Reset => o.reset()?,
                Bell => o.bell()?,
                Debug => o.debug()?,
                SetTabStop => o.set_tab_stop()?,
                EnsureHbounds => o.ensure_hbounds()?,
                AlignmentDisplay => o.alignment_display()?,
                ShiftIn => o.shift_in()?,
                ShiftOut => o.shift_out()?,
                PrevPage => o.prev_page()?,
                NextPage => o.next_page()?,
            }
            Ok(())
        })();
        match r {
            Err(StepErr::Fault(f)) => Err(f),
            Err(skip) => {
                result = Err(skip);
                Ok(())
            }
            Ok(()) => Ok(()),
        }
    });
    t.outer = None;
    r?;
    result
}
