//! `impl Ops for PyScreen`: each method runs the core's stock body unless the instance overrides
//! it, in which case it calls the Python attribute with the spec's arguments (spec 04). Hooks
//! are run natively only for methods that are not overridden: an overridden method on a
//! `HistoryScreen` is reached through its Python wrapper, which runs them itself.

use pyo3::types::PyDictMethods;
use vtgrid_core::ops::base;
use vtgrid_core::{Arg, Method, Ops, Screen, SgrAttr};

use crate::bind::Fail;
use crate::pycall as form;
use crate::pyscreen::{bit, PyScreen};

macro_rules! py_ops {
    ($($name:ident($($a:ident: $t:ty),*) => $m:ident, |$py:ident| $form:expr, |$o:ident| $body:expr;)*) => {
        impl<'py> Ops for PyScreen<'py> {
            type Error = Fail;
            type Host = PyScreen<'py>;

            #[inline]
            fn state(&mut self) -> &mut Screen {
                self.core()
            }

            #[inline]
            fn host(&mut self) -> &mut PyScreen<'py> {
                self
            }

            #[inline]
            fn hooks(&mut self, m: Method) -> bool {
                m.is_wrapped()
                    && (self.force == Some(m) || self.mask & bit(m) == 0)
                    && self.core().history.is_some()
            }

            $(
                #[inline]
                fn $name(&mut self, $($a: $t),*) -> Result<(), Fail> {
                    if self.overridden(Method::$m) {
                        let $py = self.py;
                        let (args, kwargs) = $form;
                        self.py_call(Method::$m, args, kwargs)
                    } else {
                        let $o = self;
                        $body
                    }
                }
            )*
        }
    };
}

fn store_text(o: &mut PyScreen<'_>, key: &str, value: &str) -> Result<(), Fail> {
    let py = o.py;
    o.dict
        .set_item(pyo3::types::PyString::intern(py, key), value)?;
    Ok(())
}

py_ops! {
    draw(data: &str) => Draw, |py| form::text(py, data), |o| base::draw(o, data);
    set_title(param: &str) => SetTitle, |py| form::text(py, param), |o| store_text(o, "title", param);
    set_icon_name(param: &str) => SetIconName, |py| form::text(py, param),
        |o| store_text(o, "icon_name", param);
    carriage_return() => CarriageReturn, |_py| form::none(), |o| base::carriage_return(o);
    index() => Index, |_py| form::none(), |o| base::index(o);
    reverse_index() => ReverseIndex, |_py| form::none(), |o| base::reverse_index(o);
    linefeed() => Linefeed, |_py| form::none(), |o| base::linefeed(o);
    tab() => Tab, |_py| form::none(), |o| base::tab(o);
    backspace() => Backspace, |_py| form::none(), |o| base::backspace(o);
    save_cursor() => SaveCursor, |_py| form::none(), |o| base::save_cursor(o);
    restore_cursor() => RestoreCursor, |_py| form::none(), |o| base::restore_cursor(o);
    reset() => Reset, |_py| form::none(), |o| base::reset(o);
    bell() => Bell, |_py| form::none(), |_o| Ok(());
    insert_lines(c: Arg) => InsertLines, |py| form::pos(py, &[c]), |o| base::insert_lines(o, c);
    delete_lines(c: Arg) => DeleteLines, |py| form::pos(py, &[c]), |o| base::delete_lines(o, c);
    insert_characters(c: Arg) => InsertCharacters, |py| form::pos(py, &[c]),
        |o| base::insert_characters(o, c);
    delete_characters(c: Arg) => DeleteCharacters, |py| form::pos(py, &[c]),
        |o| base::delete_characters(o, c);
    erase_characters(c: Arg) => EraseCharacters, |py| form::pos(py, &[c]),
        |o| base::erase_characters(o, c);
    erase_in_line(h: Arg, p: bool) => EraseInLine, |py| form::with_private(py, &[h], p),
        |o| base::erase_in_line(o, h, p);
    erase_in_display(h: Arg, p: bool) => EraseInDisplay, |py| form::with_private(py, &[h], p),
        |o| base::erase_in_display(o, h, p);
    set_tab_stop() => SetTabStop, |_py| form::none(), |o| base::set_tab_stop(o);
    clear_tab_stop(h: Arg) => ClearTabStop, |py| form::pos(py, &[h]), |o| base::clear_tab_stop(o, h);
    ensure_hbounds() => EnsureHbounds, |_py| form::none(), |o| base::ensure_hbounds(o);
    ensure_vbounds(u: Option<bool>) => EnsureVbounds, |py| form::vbounds(py, u),
        |o| base::ensure_vbounds(o, u);
    cursor_up(c: Arg) => CursorUp, |py| form::pos(py, &[c]), |o| base::cursor_up(o, c);
    cursor_up1(c: Arg) => CursorUp1, |py| form::pos(py, &[c]), |o| base::cursor_up1(o, c);
    cursor_down(c: Arg) => CursorDown, |py| form::pos(py, &[c]), |o| base::cursor_down(o, c);
    cursor_down1(c: Arg) => CursorDown1, |py| form::pos(py, &[c]), |o| base::cursor_down1(o, c);
    cursor_back(c: Arg) => CursorBack, |py| form::pos(py, &[c]), |o| base::cursor_back(o, c);
    cursor_forward(c: Arg) => CursorForward, |py| form::pos(py, &[c]), |o| base::cursor_forward(o, c);
    cursor_position(l: Arg, c: Arg) => CursorPosition, |py| form::pos(py, &[l, c]),
        |o| base::cursor_position(o, l, c);
    cursor_to_column(c: Arg) => CursorToColumn, |py| form::pos(py, &[c]),
        |o| base::cursor_to_column(o, c);
    cursor_to_line(l: Arg) => CursorToLine, |py| form::pos(py, &[l]), |o| base::cursor_to_line(o, l);
    alignment_display() => AlignmentDisplay, |_py| form::none(), |o| base::alignment_display(o);
    select_graphic_rendition(a: &[SgrAttr]) => SelectGraphicRendition, |py| form::sgr(py, a),
        |o| base::select_graphic_rendition(o, a);
    set_margins(t: Arg, b: Arg) => SetMargins, |py| form::pos(py, &[t, b]),
        |o| base::set_margins(o, t, b);
    set_mode(m: &[i64], p: bool) => SetMode, |py| form::ints(py, m, p), |o| base::set_mode(o, m, p);
    reset_mode(m: &[i64], p: bool) => ResetMode, |py| form::ints(py, m, p),
        |o| base::reset_mode(o, m, p);
    define_charset(c: &str, m: &str) => DefineCharset, |py| form::charset(py, c, m),
        |o| base::define_charset(o, c, m);
    shift_in() => ShiftIn, |_py| form::none(), |o| base::shift(o, 0);
    shift_out() => ShiftOut, |_py| form::none(), |o| base::shift(o, 1);
    resize(l: Arg, c: Arg) => Resize, |py| form::resize(py, l, c), |o| base::resize(o, l, c);
    report_device_attributes(m: Arg, p: bool) => ReportDeviceAttributes,
        |py| form::with_private(py, &[m], p), |o| base::report_device_attributes(o, m, p);
    report_device_status(m: Arg) => ReportDeviceStatus, |py| form::pos(py, &[m]),
        |o| base::report_device_status(o, m);
    write_process_input(d: &str) => WriteProcessInput, |py| form::text(py, d), |_o| Ok(());
    debug() => Debug, |_py| form::none(), |_o| Ok(());
    before_event(e: &str) => BeforeEvent, |py| form::text(py, e), |o| base::before_event(o, e);
    after_event(e: &str) => AfterEvent, |py| form::text(py, e), |o| base::after_event(o, e);
    prev_page() => PrevPage, |_py| form::none(), |o| base::prev_page(o);
    next_page() => NextPage, |_py| form::none(), |o| base::next_page(o);
}
