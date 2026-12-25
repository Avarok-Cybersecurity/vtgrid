//! From parser events to [`Ops`] calls: argument shapes checked as Python would (spec 04),
//! `HistoryScreen`'s `before_event`/`after_event` around each wrapped call, and a [`Sink`]
//! that drives a screen natively.

use alloc::vec::Vec;

use crate::fault::Fault;
use crate::method::Method;
use crate::ops::{Arg, Ops, SgrAttr};
use crate::parser::{Event, Sink};
use crate::tables::Handler;

/// Calls `f` as `self.<method>(...)` is called in pyte: when [`Ops::hooks`] says so,
/// between `before_event(name)` and `after_event(name)` (the latter skipped if `f` fails).
#[inline]
pub fn wrapped<O, F>(o: &mut O, method: Method, f: F) -> Result<(), O::Error>
where
    O: Ops + ?Sized,
    F: FnOnce(&mut O) -> Result<(), O::Error>,
{
    if o.hooks(method) {
        o.before_event(method.name())?;
        f(o)?;
        o.after_event(method.name())
    } else {
        f(o)
    }
}

fn arg(params: &[u16], i: usize) -> Arg {
    params
        .get(i)
        .map_or(Arg::Omitted, |&v| Arg::Int(i64::from(v)))
}

/// `method(*params)` (plus `private=True` if `private`) as the stream calls it: the shape is
/// checked, then the typed method runs, wrapped.
pub fn call<O: Ops + ?Sized>(
    o: &mut O,
    method: Method,
    params: &[u16],
    private: bool,
) -> Result<(), O::Error> {
    wrapped(o, method, |o| {
        method.shape().check(method, params.len(), private)?;
        invoke(o, method, params, private)
    })
}

fn invoke<O: Ops + ?Sized>(o: &mut O, m: Method, p: &[u16], private: bool) -> Result<(), O::Error> {
    use Method::*;
    let a0 = arg(p, 0);
    match m {
        CarriageReturn => o.carriage_return(),
        Index => o.index(),
        ReverseIndex => o.reverse_index(),
        Linefeed => o.linefeed(),
        Tab => o.tab(),
        Backspace => o.backspace(),
        SaveCursor => o.save_cursor(),
        RestoreCursor => o.restore_cursor(),
        Reset => o.reset(),
        Bell => o.bell(),
        Debug => o.debug(),
        InsertLines => o.insert_lines(a0),
        DeleteLines => o.delete_lines(a0),
        InsertCharacters => o.insert_characters(a0),
        DeleteCharacters => o.delete_characters(a0),
        EraseCharacters => o.erase_characters(a0),
        EraseInLine => o.erase_in_line(a0, private || p.get(1).is_some_and(|&v| v != 0)),
        EraseInDisplay => o.erase_in_display(a0, private),
        SetTabStop => o.set_tab_stop(),
        ClearTabStop => o.clear_tab_stop(a0),
        EnsureHbounds => o.ensure_hbounds(),
        EnsureVbounds => o.ensure_vbounds(p.first().map(|&v| v != 0)),
        CursorUp => o.cursor_up(a0),
        CursorUp1 => o.cursor_up1(a0),
        CursorDown => o.cursor_down(a0),
        CursorDown1 => o.cursor_down1(a0),
        CursorBack => o.cursor_back(a0),
        CursorForward => o.cursor_forward(a0),
        CursorPosition => o.cursor_position(a0, arg(p, 1)),
        CursorToColumn => o.cursor_to_column(a0),
        CursorToLine => o.cursor_to_line(a0),
        AlignmentDisplay => o.alignment_display(),
        SelectGraphicRendition => {
            let attrs: Vec<SgrAttr> = p.iter().map(|&v| SgrAttr::Int(i64::from(v))).collect();
            o.select_graphic_rendition(&attrs)
        }
        SetMargins => o.set_margins(a0, arg(p, 1)),
        SetMode | ResetMode => {
            let modes: Vec<i64> = p.iter().map(|&v| i64::from(v)).collect();
            if m == SetMode {
                o.set_mode(&modes, private)
            } else {
                o.reset_mode(&modes, private)
            }
        }
        ShiftIn => o.shift_in(),
        ShiftOut => o.shift_out(),
        Resize => o.resize(a0, arg(p, 1)),
        ReportDeviceAttributes => o.report_device_attributes(a0, private),
        ReportDeviceStatus => o.report_device_status(a0),
        PrevPage => o.prev_page(),
        NextPage => o.next_page(),
        Draw | SetTitle | SetIconName | DefineCharset | WriteProcessInput | BeforeEvent
        | AfterEvent => Err(Fault::BadArgument { method: m }.into()),
    }
}

/// Applies one parser event to a screen natively. A `Custom` handler is an error (the
/// native screen has no such method).
pub fn apply<O: Ops + ?Sized>(o: &mut O, event: Event<'_>) -> Result<(), O::Error> {
    match event {
        Event::Draw(text) => wrapped(o, Method::Draw, |o| o.draw(text)),
        Event::SetTitle(t) => wrapped(o, Method::SetTitle, |o| o.set_title(t)),
        Event::SetIconName(t) => wrapped(o, Method::SetIconName, |o| o.set_icon_name(t)),
        Event::DefineCharset { code, mode } => {
            let (mut a, mut b) = ([0u8; 4], [0u8; 4]);
            let (code, mode) = (code.encode_utf8(&mut a), mode.encode_utf8(&mut b));
            wrapped(o, Method::DefineCharset, |o| o.define_charset(code, mode))
        }
        Event::Call {
            handler: Handler::Known(m),
            params,
            private,
        } => call(o, m, params, private),
        Event::Call {
            handler: Handler::Custom(_),
            ..
        } => Err(Fault::NoSuchHandler.into()),
    }
}

/// A [`Sink`] that applies events to a screen; `ESC % x` is a text `Stream`'s (no effect).
pub struct ScreenSink<'a, O: ?Sized>(pub &'a mut O);

impl<O: Ops + ?Sized> Sink for ScreenSink<'_, O> {
    type Error = O::Error;

    fn event(&mut self, event: Event<'_>) -> Result<(), O::Error> {
        apply(self.0, event)
    }

    fn select_other_charset(&mut self, _code: char, _use_utf8: &mut bool) -> Result<(), O::Error> {
        Ok(())
    }
}
