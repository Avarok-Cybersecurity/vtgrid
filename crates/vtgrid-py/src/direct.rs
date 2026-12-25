//! A handler called from Python (`screen.cursor_up(2)`, or `super().draw(data)` from an
//! override): arguments bound as CPython binds them, converted to the core's types, and the
//! stock body run as that method itself (its self-calls still dispatch dynamically).

use pyo3::exceptions::{PyAttributeError, PyTypeError};
use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyFloat, PyInt, PyString, PyTuple};
use vtgrid_core::{Arg, Method, Ops, SgrAttr};

use crate::bind::{bind, Args, Fail};
use crate::pyscreen::PyScreen;
use crate::screen::ScreenBase;

fn arg(a: Option<&Bound<'_, PyAny>>) -> PyResult<Arg> {
    match a {
        None => Ok(Arg::Omitted),
        Some(v) if v.is_none() => Ok(Arg::Null),
        Some(v) => Ok(Arg::Int(v.extract()?)),
    }
}

fn truthy(a: Option<&Bound<'_, PyAny>>) -> PyResult<bool> {
    a.map_or(Ok(false), |v| v.is_truthy())
}

fn type_name(v: &Bound<'_, PyAny>) -> &'static str {
    if v.is_instance_of::<PyString>() {
        "str"
    } else if v.is_instance_of::<pyo3::types::PyList>() {
        "list"
    } else if v.is_instance_of::<PyTuple>() {
        "tuple"
    } else if v.is_instance_of::<PyDict>() {
        "dict"
    } else if v.is_instance_of::<pyo3::types::PyBytes>() {
        "bytes"
    } else {
        "object"
    }
}

fn sgr(v: &Bound<'_, PyAny>) -> SgrAttr {
    if v.is_none() {
        SgrAttr::Null
    } else if v.is_instance_of::<PyBool>() || v.is_instance_of::<PyInt>() {
        v.extract().map_or(SgrAttr::Other("int"), SgrAttr::Int)
    } else if let Ok(f) = v.cast::<PyFloat>() {
        SgrAttr::Float(f.value())
    } else {
        SgrAttr::Other(type_name(v))
    }
}

fn text(v: Option<&Bound<'_, PyAny>>) -> PyResult<Option<String>> {
    match v.map(|v| v.cast::<PyString>()) {
        Some(Ok(s)) => Ok(Some(s.to_cow()?.into_owned())),
        _ => Ok(None),
    }
}

/// `set_mode`/`reset_mode`: the int modes (shifted by the core when private), and the others,
/// which only Python's set can hold.
fn modes<'py>(a: &Args<'py>, private: bool) -> PyResult<(Vec<i64>, Vec<Bound<'py, PyAny>>)> {
    let (mut ints, mut others) = (Vec::new(), Vec::new());
    for v in &a.rest {
        match v.extract::<i64>() {
            Ok(n) if v.is_instance_of::<PyInt>() => ints.push(n),
            _ if private => {
                return Err(PyTypeError::new_err(format!(
                    "unsupported operand type(s) for <<: '{}' and 'int'",
                    v.get_type().name()?
                )))
            }
            _ => others.push(v.clone()),
        }
    }
    Ok((ints, others))
}

fn invoke(ps: &mut PyScreen<'_>, m: Method, a: &Args<'_>) -> Result<(), Fail> {
    use Method::*;
    let a0 = || arg(a.get(0));
    match m {
        Draw => {
            let data = a.get(0).ok_or_else(|| PyTypeError::new_err("draw"))?;
            let s = data.cast::<PyString>().map_err(|_| {
                let t = data
                    .get_type()
                    .name()
                    .map(|n| n.to_string())
                    .unwrap_or_default();
                PyAttributeError::new_err(format!("'{t}' object has no attribute 'translate'"))
            })?;
            ps.draw(&s.to_cow()?)
        }
        CarriageReturn => ps.carriage_return(),
        Index => ps.index(),
        ReverseIndex => ps.reverse_index(),
        Linefeed => ps.linefeed(),
        Tab => ps.tab(),
        Backspace => ps.backspace(),
        SaveCursor => ps.save_cursor(),
        RestoreCursor => ps.restore_cursor(),
        Reset => ps.reset(),
        InsertLines => ps.insert_lines(a0()?),
        DeleteLines => ps.delete_lines(a0()?),
        InsertCharacters => ps.insert_characters(a0()?),
        DeleteCharacters => ps.delete_characters(a0()?),
        EraseCharacters => ps.erase_characters(a0()?),
        EraseInLine => ps.erase_in_line(a0()?, truthy(a.get(1))?),
        EraseInDisplay => ps.erase_in_display(a0()?, truthy(a.kw("private"))?),
        SetTabStop => ps.set_tab_stop(),
        ClearTabStop => ps.clear_tab_stop(a0()?),
        EnsureHbounds => ps.ensure_hbounds(),
        EnsureVbounds => match a.get(0) {
            Some(v) if !v.is_none() => ps.ensure_vbounds(Some(v.is_truthy()?)),
            _ => ps.ensure_vbounds(None),
        },
        CursorUp => ps.cursor_up(a0()?),
        CursorUp1 => ps.cursor_up1(a0()?),
        CursorDown => ps.cursor_down(a0()?),
        CursorDown1 => ps.cursor_down1(a0()?),
        CursorBack => ps.cursor_back(a0()?),
        CursorForward => ps.cursor_forward(a0()?),
        CursorPosition => ps.cursor_position(a0()?, arg(a.get(1))?),
        CursorToColumn => ps.cursor_to_column(a0()?),
        CursorToLine => ps.cursor_to_line(a0()?),
        AlignmentDisplay => ps.alignment_display(),
        SelectGraphicRendition => {
            let attrs: Vec<SgrAttr> = a.rest.iter().map(sgr).collect();
            ps.select_graphic_rendition(&attrs)
        }
        SetMargins => ps.set_margins(a0()?, arg(a.get(1))?),
        SetMode | ResetMode => {
            let private = truthy(a.kw("private"))?;
            let (ints, others) = modes(a, private)?;
            if m == SetMode {
                ps.set_mode(&ints, private)?;
            } else {
                ps.reset_mode(&ints, private)?;
            }
            if let Some(set) = ps.dict.get_item(intern!(ps.py, "mode"))? {
                let op = if m == SetMode { "add" } else { "discard" };
                for v in others {
                    set.call_method1(op, (v,))?;
                }
            }
            Ok(())
        }
        DefineCharset => match (text(a.get(0))?, text(a.get(1))?) {
            (Some(code), Some(mode)) => ps.define_charset(&code, &mode),
            _ => Ok(()),
        },
        ShiftIn => ps.shift_in(),
        ShiftOut => ps.shift_out(),
        Resize => ps.resize(a0()?, arg(a.get(1))?),
        ReportDeviceAttributes => ps.report_device_attributes(a0()?, truthy(a.kw("private"))?),
        ReportDeviceStatus => ps.report_device_status(a0()?),
        BeforeEvent => ps.before_event(&text(a.get(0))?.unwrap_or_default()),
        AfterEvent => ps.after_event(&text(a.get(0))?.unwrap_or_default()),
        PrevPage => ps.prev_page(),
        NextPage => ps.next_page(),
        SetTitle | SetIconName | Bell | Debug | WriteProcessInput => Ok(()),
    }
}

/// The body of every handler method of `ScreenBase`.
pub fn call(
    slf: &Bound<'_, ScreenBase>,
    m: Method,
    history: bool,
    args: &Bound<'_, PyTuple>,
    kwargs: Option<&Bound<'_, PyDict>>,
) -> PyResult<()> {
    let a = bind(m, history, args, kwargs)?;
    match m {
        Method::Bell | Method::Debug | Method::WriteProcessInput => return Ok(()),
        Method::SetTitle | Method::SetIconName => {
            let key = if m == Method::SetTitle {
                "title"
            } else {
                "icon_name"
            };
            let value = a.get(0).ok_or_else(|| PyTypeError::new_err(key))?;
            return slf.as_any().setattr(key, value);
        }
        _ => {}
    }
    let mut ps = PyScreen::enter(slf)?;
    ps.force = Some(m);
    let r = invoke(&mut ps, m, &a);
    ps.force = None;
    let left = ps.leave();
    r?;
    left
}
