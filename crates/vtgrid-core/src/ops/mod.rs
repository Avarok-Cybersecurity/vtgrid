//! The trait [`Ops`]: pyte's `Screen` (and `HistoryScreen`) methods, with the same names and
//! arguments. Each default body is the behaviour of spec 05-07, written in the submodules as
//! free functions; every call a pyte method makes to itself (spec 04, "Internal self-call
//! table") goes back through the trait, in the same order with the same arguments, wrapped
//! in `before_event`/`after_event` where `HistoryScreen` wraps it. An implementation that
//! overrides a method (the Python binding, for a subclass) sees every such call.

mod cursor;
mod draw;
mod edit;
mod history;
mod modes;
mod scroll;
mod sgr;
mod state;

mod args;
pub mod base;

pub use args::{Arg, SgrAttr};

use crate::fault::Fault;
use crate::host::Host;
use crate::method::Method;
use crate::screen::Screen;

type R<O> = Result<(), <O as Ops>::Error>;

/// pyte's `Screen` methods. See the module documentation.
pub trait Ops {
    type Error: From<Fault>;
    type Host: Host<Error = Self::Error>;

    /// The screen state. No borrow of it is held across a self-call.
    fn state(&mut self) -> &mut Screen;
    /// The host (savepoints, the stock `write_process_input`, NFC).
    fn host(&mut self) -> &mut Self::Host;
    /// Whether a self-call of `method` is wrapped in `before_event`/`after_event` here: by
    /// default when this is a `HistoryScreen` and pyte wraps the method. An implementation
    /// that forwards an overridden method to code that wraps it itself returns false.
    fn hooks(&mut self, method: Method) -> bool {
        method.is_wrapped() && self.state().history.is_some()
    }

    fn draw(&mut self, data: &str) -> R<Self> {
        draw::draw(self, data)
    }
    fn set_title(&mut self, param: &str) -> R<Self> {
        modes::set_title(self, param)
    }
    fn set_icon_name(&mut self, param: &str) -> R<Self> {
        modes::set_icon_name(self, param)
    }
    fn carriage_return(&mut self) -> R<Self> {
        cursor::carriage_return(self)
    }
    fn index(&mut self) -> R<Self> {
        history::index(self)
    }
    fn reverse_index(&mut self) -> R<Self> {
        history::reverse_index(self)
    }
    fn linefeed(&mut self) -> R<Self> {
        scroll::linefeed(self)
    }
    fn tab(&mut self) -> R<Self> {
        cursor::tab(self)
    }
    fn backspace(&mut self) -> R<Self> {
        cursor::backspace(self)
    }
    fn save_cursor(&mut self) -> R<Self> {
        state::save_cursor(self)
    }
    fn restore_cursor(&mut self) -> R<Self> {
        state::restore_cursor(self)
    }
    fn reset(&mut self) -> R<Self> {
        history::reset(self)
    }
    fn bell(&mut self) -> R<Self> {
        Ok(())
    }
    fn insert_lines(&mut self, count: Arg) -> R<Self> {
        scroll::insert_lines(self, count)
    }
    fn delete_lines(&mut self, count: Arg) -> R<Self> {
        scroll::delete_lines(self, count)
    }
    fn insert_characters(&mut self, count: Arg) -> R<Self> {
        edit::insert_characters(self, count)
    }
    fn delete_characters(&mut self, count: Arg) -> R<Self> {
        edit::delete_characters(self, count)
    }
    fn erase_characters(&mut self, count: Arg) -> R<Self> {
        edit::erase_characters(self, count)
    }
    fn erase_in_line(&mut self, how: Arg, private: bool) -> R<Self> {
        edit::erase_in_line(self, how, private)
    }
    fn erase_in_display(&mut self, how: Arg, private: bool) -> R<Self> {
        history::erase_in_display(self, how, private)
    }
    fn set_tab_stop(&mut self) -> R<Self> {
        cursor::set_tab_stop(self)
    }
    fn clear_tab_stop(&mut self, how: Arg) -> R<Self> {
        cursor::clear_tab_stop(self, how)
    }
    fn ensure_hbounds(&mut self) -> R<Self> {
        cursor::ensure_hbounds(self)
    }
    /// `use_margins`: `None` when omitted, else its truth value (passed as a keyword).
    fn ensure_vbounds(&mut self, use_margins: Option<bool>) -> R<Self> {
        cursor::ensure_vbounds(self, use_margins)
    }
    fn cursor_up(&mut self, count: Arg) -> R<Self> {
        cursor::cursor_up(self, count)
    }
    fn cursor_up1(&mut self, count: Arg) -> R<Self> {
        cursor::cursor_up1(self, count)
    }
    fn cursor_down(&mut self, count: Arg) -> R<Self> {
        cursor::cursor_down(self, count)
    }
    fn cursor_down1(&mut self, count: Arg) -> R<Self> {
        cursor::cursor_down1(self, count)
    }
    fn cursor_back(&mut self, count: Arg) -> R<Self> {
        cursor::cursor_back(self, count)
    }
    fn cursor_forward(&mut self, count: Arg) -> R<Self> {
        cursor::cursor_forward(self, count)
    }
    fn cursor_position(&mut self, line: Arg, column: Arg) -> R<Self> {
        cursor::cursor_position(self, line, column)
    }
    fn cursor_to_column(&mut self, column: Arg) -> R<Self> {
        cursor::cursor_to_column(self, column)
    }
    fn cursor_to_line(&mut self, line: Arg) -> R<Self> {
        cursor::cursor_to_line(self, line)
    }
    fn alignment_display(&mut self) -> R<Self> {
        edit::alignment_display(self)
    }
    fn select_graphic_rendition(&mut self, attrs: &[SgrAttr]) -> R<Self> {
        sgr::select_graphic_rendition(self, attrs)
    }
    fn set_margins(&mut self, top: Arg, bottom: Arg) -> R<Self> {
        state::set_margins(self, top, bottom)
    }
    fn set_mode(&mut self, modes: &[i64], private: bool) -> R<Self> {
        modes::set_mode(self, modes, private)
    }
    fn reset_mode(&mut self, modes: &[i64], private: bool) -> R<Self> {
        modes::reset_mode(self, modes, private)
    }
    fn define_charset(&mut self, code: &str, mode: &str) -> R<Self> {
        modes::define_charset(self, code, mode)
    }
    fn shift_in(&mut self) -> R<Self> {
        modes::shift(self, 0)
    }
    fn shift_out(&mut self) -> R<Self> {
        modes::shift(self, 1)
    }
    /// Self-calls pass `columns` as a keyword and leave `lines` out.
    fn resize(&mut self, lines: Arg, columns: Arg) -> R<Self> {
        state::resize(self, lines, columns)
    }
    fn report_device_attributes(&mut self, mode: Arg, private: bool) -> R<Self> {
        state::report_device_attributes(self, mode, private)
    }
    fn report_device_status(&mut self, mode: Arg) -> R<Self> {
        state::report_device_status(self, mode)
    }
    fn write_process_input(&mut self, data: &str) -> R<Self> {
        self.host().write_process_input(data)
    }
    fn debug(&mut self) -> R<Self> {
        Ok(())
    }
    fn before_event(&mut self, event: &str) -> R<Self> {
        history::before_event(self, event)
    }
    fn after_event(&mut self, event: &str) -> R<Self> {
        history::after_event(self, event)
    }
    fn prev_page(&mut self) -> R<Self> {
        history::prev_page(self)
    }
    fn next_page(&mut self) -> R<Self> {
        history::next_page(self)
    }
}
