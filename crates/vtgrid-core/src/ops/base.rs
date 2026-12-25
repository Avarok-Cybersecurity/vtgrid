//! The default bodies, by pyte's method names, for implementations that override a method
//! and call the stock behaviour (`super().method(...)`). `index`, `reverse_index`, `reset`
//! and `erase_in_display` are `HistoryScreen`'s when history is enabled; the `screen_*`
//! functions are always `Screen`'s.

pub use super::cursor::{
    backspace, carriage_return, clear_tab_stop, cursor_back, cursor_down, cursor_down1,
    cursor_forward, cursor_position, cursor_to_column, cursor_to_line, cursor_up, cursor_up1,
    ensure_hbounds, ensure_vbounds, set_tab_stop, tab,
};
pub use super::draw::draw;
pub use super::edit::{
    alignment_display, delete_characters, erase_characters, erase_in_line, insert_characters,
};
pub use super::history::{
    after_event, after_event_page_check, before_event, erase_in_display, index, next_page,
    prev_page, reset, reverse_index, screen_erase_in_display, screen_index, screen_reset,
    screen_reverse_index,
};
pub use super::modes::{define_charset, reset_mode, set_icon_name, set_mode, set_title, shift};
pub use super::scroll::{delete_lines, insert_lines, linefeed};
pub use super::sgr::select_graphic_rendition;
pub use super::state::{
    report_device_attributes, report_device_status, resize, restore_cursor, save_cursor,
    set_margins,
};
