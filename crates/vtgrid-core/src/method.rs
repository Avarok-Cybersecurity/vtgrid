//! The methods of pyte's `Screen`/`HistoryScreen` the core knows, with the shape of their
//! Python signatures, so the native dispatch and the binding raise the same `TypeError`s
//! (spec 01 and 04).

use crate::fault::Fault;

/// What a method does with `private=True`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrivatePolicy {
    /// No `private` parameter and no `**kwargs`: `TypeError` (unexpected keyword).
    Rejected,
    /// `**kwargs` (or a keyword-only use): accepted.
    Keyword,
    /// A positional-or-keyword parameter at this index: accepted unless that many positional
    /// arguments were given too (`TypeError`, multiple values).
    Slot(u8),
}

/// The arity of a Python signature, `self` excluded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shape {
    /// Required positional parameters.
    pub min: u8,
    /// Accepted positional parameters; `None` with `*args`.
    pub max: Option<u8>,
    pub private: PrivatePolicy,
}

impl Shape {
    /// Checks a call with `given` positional arguments and, if `private`, a `private=`
    /// keyword, in CPython's order (keywords first, then too many, then missing).
    pub fn check(&self, method: Method, given: usize, private: bool) -> Result<(), Fault> {
        if private {
            match self.private {
                PrivatePolicy::Rejected => return Err(Fault::UnexpectedPrivate { method }),
                PrivatePolicy::Slot(i) if given > usize::from(i) => {
                    return Err(Fault::MultiplePrivate { method })
                }
                _ => {}
            }
        }
        if let Some(max) = self.max {
            if given > usize::from(max) {
                return Err(Fault::TooManyPositional { method, given });
            }
        }
        if given < usize::from(self.min) {
            return Err(Fault::MissingPositional { method, given });
        }
        Ok(())
    }
}

const fn shape(min: u8, max: Option<u8>, private: PrivatePolicy) -> Shape {
    Shape { min, max, private }
}
const NONE: Shape = shape(0, Some(0), PrivatePolicy::Rejected);
const ONE_OPT: Shape = shape(0, Some(1), PrivatePolicy::Rejected);
const TWO_OPT: Shape = shape(0, Some(2), PrivatePolicy::Rejected);
const ONE_REQ: Shape = shape(1, Some(1), PrivatePolicy::Rejected);
const VAR_KW: Shape = shape(0, None, PrivatePolicy::Keyword);

macro_rules! methods {
    ($($variant:ident $name:literal $shape:expr, $flags:literal;)*) => {
        /// A method of pyte's `Screen` (and `HistoryScreen`), by its Python name.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum Method { $($variant,)* }

        impl Method {
            /// Every method, in declaration order.
            pub const ALL: &'static [Method] = &[$(Method::$variant,)*];

            /// The Python name.
            pub fn name(self) -> &'static str {
                match self { $(Method::$variant => $name,)* }
            }

            /// The Python signature's shape.
            pub fn shape(self) -> Shape {
                match self { $(Method::$variant => $shape,)* }
            }

            fn flags(self) -> u8 {
                match self { $(Method::$variant => $flags,)* }
            }
        }
    };
}

// Flags: 1 = in `Stream.events`; 2 = wrapped by `HistoryScreen` (spec 07).
methods! {
    Draw "draw" ONE_REQ, 3;
    SetTitle "set_title" ONE_REQ, 3;
    SetIconName "set_icon_name" ONE_REQ, 3;
    CarriageReturn "carriage_return" NONE, 3;
    Index "index" NONE, 3;
    ReverseIndex "reverse_index" NONE, 3;
    Linefeed "linefeed" NONE, 3;
    Tab "tab" NONE, 3;
    Backspace "backspace" NONE, 3;
    SaveCursor "save_cursor" NONE, 3;
    RestoreCursor "restore_cursor" NONE, 3;
    Reset "reset" NONE, 3;
    Bell "bell" shape(0, None, PrivatePolicy::Rejected), 3;
    InsertLines "insert_lines" ONE_OPT, 3;
    DeleteLines "delete_lines" ONE_OPT, 3;
    InsertCharacters "insert_characters" ONE_OPT, 3;
    DeleteCharacters "delete_characters" ONE_OPT, 3;
    EraseCharacters "erase_characters" ONE_OPT, 3;
    EraseInLine "erase_in_line" shape(0, Some(2), PrivatePolicy::Slot(1)), 3;
    EraseInDisplay "erase_in_display" VAR_KW, 3;
    SetTabStop "set_tab_stop" NONE, 3;
    ClearTabStop "clear_tab_stop" ONE_OPT, 3;
    EnsureHbounds "ensure_hbounds" NONE, 0;
    EnsureVbounds "ensure_vbounds" ONE_OPT, 0;
    CursorUp "cursor_up" ONE_OPT, 3;
    CursorUp1 "cursor_up1" ONE_OPT, 3;
    CursorDown "cursor_down" ONE_OPT, 3;
    CursorDown1 "cursor_down1" ONE_OPT, 3;
    CursorBack "cursor_back" ONE_OPT, 3;
    CursorForward "cursor_forward" ONE_OPT, 3;
    CursorPosition "cursor_position" TWO_OPT, 3;
    CursorToColumn "cursor_to_column" ONE_OPT, 3;
    CursorToLine "cursor_to_line" ONE_OPT, 3;
    AlignmentDisplay "alignment_display" NONE, 3;
    SelectGraphicRendition "select_graphic_rendition" shape(0, None, PrivatePolicy::Rejected), 3;
    SetMargins "set_margins" TWO_OPT, 3;
    SetMode "set_mode" VAR_KW, 3;
    ResetMode "reset_mode" VAR_KW, 3;
    DefineCharset "define_charset" shape(2, Some(2), PrivatePolicy::Rejected), 3;
    ShiftIn "shift_in" NONE, 3;
    ShiftOut "shift_out" NONE, 3;
    Resize "resize" TWO_OPT, 0;
    ReportDeviceAttributes "report_device_attributes" shape(0, Some(1), PrivatePolicy::Keyword), 3;
    ReportDeviceStatus "report_device_status" ONE_REQ, 3;
    WriteProcessInput "write_process_input" ONE_REQ, 0;
    Debug "debug" VAR_KW, 3;
    BeforeEvent "before_event" ONE_REQ, 0;
    AfterEvent "after_event" ONE_REQ, 0;
    PrevPage "prev_page" NONE, 2;
    NextPage "next_page" NONE, 2;
}

impl Method {
    /// The method of this Python name.
    pub fn from_name(name: &str) -> Option<Method> {
        Method::ALL.iter().copied().find(|m| m.name() == name)
    }

    /// Whether the name is in `Stream.events` (the strict attach check).
    pub fn is_event(self) -> bool {
        self.flags() & 1 != 0
    }

    /// Whether `HistoryScreen` wraps it in `before_event`/`after_event`.
    pub fn is_wrapped(self) -> bool {
        self.flags() & 2 != 0
    }

    /// Whether `HistoryScreen` paging (no auto-return in `before_event`).
    pub fn is_page(self) -> bool {
        matches!(self, Method::PrevPage | Method::NextPage)
    }
}
