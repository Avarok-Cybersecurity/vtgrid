//! The argument types of [`super::Ops`] methods.

/// An optional argument as Python passes it: left out, `None`, or an int. Self-calls that
/// pass nothing use `Omitted`; `cursor_up1(None)` passes `Null` on to `cursor_up`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arg {
    Omitted,
    Null,
    Int(i64),
}

impl Arg {
    /// `count or 1`.
    #[inline]
    pub fn or1(self) -> i64 {
        match self {
            Arg::Int(n) if n != 0 => n,
            _ => 1,
        }
    }

    /// The value with the parameter's default for `Omitted`; `None` for `Null`.
    #[inline]
    pub fn value(self, default: i64) -> Option<i64> {
        match self {
            Arg::Omitted => Some(default),
            Arg::Null => None,
            Arg::Int(n) => Some(n),
        }
    }

    /// `None` when omitted or `None`, else the int (for `x is None` tests).
    #[inline]
    pub fn int(self) -> Option<i64> {
        match self {
            Arg::Int(n) => Some(n),
            _ => None,
        }
    }
}

/// One argument of `select_graphic_rendition`, which Python accepts of any type.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SgrAttr {
    Int(i64),
    /// A float: equal ints match dictionary keys; as a list index or `%x` operand it raises.
    Float(f64),
    /// `None`.
    Null,
    /// A `str` (or any other object): matches no key; raises where an int is required.
    Other(&'static str),
}
