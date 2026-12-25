//! pyte 0.8.2's stream tables (spec 03; `conformance/constants.json` "pyte.streams.Stream",
//! which a test compares against these).

use crate::method::Method::{self, *};

pub(crate) const BASIC: &[(char, Method)] = &[
    ('\x07', Bell),
    ('\x08', Backspace),
    ('\t', Tab),
    ('\n', Linefeed),
    ('\x0b', Linefeed),
    ('\x0c', Linefeed),
    ('\r', CarriageReturn),
    ('\x0e', ShiftOut),
    ('\x0f', ShiftIn),
];

pub(crate) const ESCAPE: &[(char, Method)] = &[
    ('c', Reset),
    ('D', Index),
    ('E', Linefeed),
    ('M', ReverseIndex),
    ('H', SetTabStop),
    ('7', SaveCursor),
    ('8', RestoreCursor),
];

pub(crate) const SHARP: &[(char, Method)] = &[('8', AlignmentDisplay)];

pub(crate) const CSI: &[(char, Method)] = &[
    ('@', InsertCharacters),
    ('A', CursorUp),
    ('B', CursorDown),
    ('C', CursorForward),
    ('D', CursorBack),
    ('E', CursorDown1),
    ('F', CursorUp1),
    ('G', CursorToColumn),
    ('H', CursorPosition),
    ('J', EraseInDisplay),
    ('K', EraseInLine),
    ('L', InsertLines),
    ('M', DeleteLines),
    ('P', DeleteCharacters),
    ('X', EraseCharacters),
    ('a', CursorForward),
    ('c', ReportDeviceAttributes),
    ('d', CursorToLine),
    ('e', CursorDown),
    ('f', CursorPosition),
    ('g', ClearTabStop),
    ('h', SetMode),
    ('l', ResetMode),
    ('m', SelectGraphicRendition),
    ('n', ReportDeviceStatus),
    ('r', SetMargins),
    ('\'', CursorToColumn),
];
