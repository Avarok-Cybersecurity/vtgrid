//! The handler methods of `ScreenBase`, with pyte 0.8.2's names and (through
//! `__text_signature__`) signatures (spec 01), and `HistoryScreen`'s variants under the private
//! names `vtgrid._history` binds to pyte's. Each takes `*args, **kwargs` and binds them itself,
//! so a wrong call raises CPython's own `TypeError` wording (see `bind`).

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyTuple};
use vtgrid_core::Method;

use crate::screen::ScreenBase;

macro_rules! handlers {
    ($($name:ident = $m:ident, $history:literal, $sig:literal;)*) => {
        #[pymethods]
        impl ScreenBase {
            $(
                #[pyo3(signature = (*args, **kwargs), text_signature = $sig)]
                fn $name(
                    slf: &Bound<'_, Self>,
                    args: &Bound<'_, PyTuple>,
                    kwargs: Option<&Bound<'_, PyDict>>,
                ) -> PyResult<()> {
                    crate::direct::call(slf, Method::$m, $history, args, kwargs)
                }
            )*
        }
    };
}

handlers! {
    draw = Draw, false, "($self, data)";
    set_title = SetTitle, false, "($self, param)";
    set_icon_name = SetIconName, false, "($self, param)";
    carriage_return = CarriageReturn, false, "($self)";
    index = Index, false, "($self)";
    reverse_index = ReverseIndex, false, "($self)";
    linefeed = Linefeed, false, "($self)";
    tab = Tab, false, "($self)";
    backspace = Backspace, false, "($self)";
    save_cursor = SaveCursor, false, "($self)";
    restore_cursor = RestoreCursor, false, "($self)";
    reset = Reset, false, "($self)";
    bell = Bell, false, "($self, *args)";
    insert_lines = InsertLines, false, "($self, count=None)";
    delete_lines = DeleteLines, false, "($self, count=None)";
    insert_characters = InsertCharacters, false, "($self, count=None)";
    delete_characters = DeleteCharacters, false, "($self, count=None)";
    erase_characters = EraseCharacters, false, "($self, count=None)";
    erase_in_line = EraseInLine, false, "($self, how=0, private=False)";
    erase_in_display = EraseInDisplay, false, "($self, how=0, *args, **kwargs)";
    set_tab_stop = SetTabStop, false, "($self)";
    clear_tab_stop = ClearTabStop, false, "($self, how=0)";
    ensure_hbounds = EnsureHbounds, false, "($self)";
    ensure_vbounds = EnsureVbounds, false, "($self, use_margins=None)";
    cursor_up = CursorUp, false, "($self, count=None)";
    cursor_up1 = CursorUp1, false, "($self, count=None)";
    cursor_down = CursorDown, false, "($self, count=None)";
    cursor_down1 = CursorDown1, false, "($self, count=None)";
    cursor_back = CursorBack, false, "($self, count=None)";
    cursor_forward = CursorForward, false, "($self, count=None)";
    cursor_position = CursorPosition, false, "($self, line=None, column=None)";
    cursor_to_column = CursorToColumn, false, "($self, column=None)";
    cursor_to_line = CursorToLine, false, "($self, line=None)";
    alignment_display = AlignmentDisplay, false, "($self)";
    select_graphic_rendition = SelectGraphicRendition, false, "($self, *attrs)";
    set_margins = SetMargins, false, "($self, top=None, bottom=None)";
    set_mode = SetMode, false, "($self, *modes, **kwargs)";
    reset_mode = ResetMode, false, "($self, *modes, **kwargs)";
    define_charset = DefineCharset, false, "($self, code, mode)";
    shift_in = ShiftIn, false, "($self)";
    shift_out = ShiftOut, false, "($self)";
    resize = Resize, false, "($self, lines=None, columns=None)";
    report_device_attributes = ReportDeviceAttributes, false, "($self, mode=0, **kwargs)";
    report_device_status = ReportDeviceStatus, false, "($self, mode)";
    write_process_input = WriteProcessInput, false, "($self, data)";
    debug = Debug, false, "($self, *args, **kwargs)";
    _history_index = Index, true, "($self)";
    _history_reverse_index = ReverseIndex, true, "($self)";
    _history_erase_in_display = EraseInDisplay, true, "($self, how=0, *args, **kwargs)";
    _history_reset = Reset, true, "($self)";
    _prev_page = PrevPage, true, "($self)";
    _next_page = NextPage, true, "($self)";
    _before_event = BeforeEvent, true, "($self, event)";
    _after_event = AfterEvent, true, "($self, event)";
}
