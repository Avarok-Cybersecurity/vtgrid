//! Conversions between the core's values and pyte's Python objects: a [`Cell`] and a `Char`,
//! a [`Charset`] and a translation-table `str`, `Margins`, and the per-screen `Char` cache.

use std::collections::HashMap;

use pyo3::prelude::*;
use pyo3::types::{PyString, PyTuple};
use vtgrid_core::{Cell, CellData, Charset, Flags, Margins, Screen};

use crate::reg::Reg;

/// `Char` objects already built for a cell of one screen (styles are per screen). Bounded: a
/// full cache is dropped and refilled, so a long session's palette cannot grow it forever.
#[derive(Default)]
pub struct Chars {
    map: HashMap<Cell, Py<PyAny>>,
}

const CHARS_MAX: usize = 4096;

impl Chars {
    /// The `Char` for `cell`.
    pub fn get<'py>(
        &mut self,
        py: Python<'py>,
        reg: &Reg,
        core: &Screen,
        cell: Cell,
    ) -> PyResult<Bound<'py, PyAny>> {
        if let Some(obj) = self.map.get(&cell) {
            return Ok(obj.bind(py).clone());
        }
        let obj = build_char(py, reg, core, cell)?;
        if self.map.len() >= CHARS_MAX {
            self.map.clear();
        }
        self.map.insert(cell, obj.clone().unbind());
        Ok(obj)
    }
}

fn build_char<'py>(
    py: Python<'py>,
    reg: &Reg,
    core: &Screen,
    cell: Cell,
) -> PyResult<Bound<'py, PyAny>> {
    let data = match core.cell_data(cell) {
        CellData::Char(c) => {
            let mut buf = [0u8; 4];
            PyString::new(py, c.encode_utf8(&mut buf))
        }
        CellData::Str(s) => PyString::new(py, s),
    };
    let (fg, bg, flags) = core.style_parts(cell.style);
    let mut fields: Vec<Bound<'py, PyAny>> = vec![
        data.into_any(),
        PyString::new(py, fg).into_any(),
        PyString::new(py, bg).into_any(),
    ];
    for (_, bit) in Flags::FIELDS {
        fields.push(
            pyo3::types::PyBool::new(py, flags.has(bit))
                .to_owned()
                .into_any(),
        );
    }
    let tuple = PyTuple::new(py, fields)?;
    reg.tuple_new.bind(py).call1((reg.char.bind(py), tuple))
}

fn text(obj: &Bound<'_, PyAny>) -> PyResult<String> {
    match obj.cast::<PyString>() {
        Ok(s) => Ok(s.to_cow()?.into_owned()),
        Err(_) => Ok(obj.str()?.to_cow()?.into_owned()),
    }
}

/// The cell for a `Char` (any 9-field tuple; fields read by position).
pub fn cell_of(core: &mut Screen, obj: &Bound<'_, PyAny>) -> PyResult<Cell> {
    let data = text(&obj.get_item(0)?)?;
    let fg = text(&obj.get_item(1)?)?;
    let bg = text(&obj.get_item(2)?)?;
    let mut flags = Flags(0);
    for (i, (_, bit)) in Flags::FIELDS.iter().enumerate() {
        flags = flags.with(*bit, obj.get_item(3 + i)?.is_truthy()?);
    }
    Ok(core.make_cell(&data, &fg, &bg, flags))
}

const KNOWN: [Charset; 4] = [
    Charset::Lat1,
    Charset::Vt100,
    Charset::Ibmpc,
    Charset::Vax42,
];

/// The charset a `g0_charset`/`g1_charset` value stands for: one of the four map objects by
/// identity, or any string as a table (equal to a known map counts as that map).
pub fn charset_of(reg: &Reg, obj: &Bound<'_, PyAny>) -> PyResult<Charset> {
    for (i, m) in reg.maps.iter().enumerate() {
        if m.as_ptr() == obj.as_ptr() {
            return Ok(KNOWN[i].clone());
        }
    }
    let table: Vec<char> = text(obj)?.chars().collect();
    Ok(Charset::from_table(&table))
}

/// The Python value for a charset: the map object itself for a known map.
pub fn charset_obj<'py>(py: Python<'py>, reg: &Reg, cs: &Charset) -> Bound<'py, PyAny> {
    match KNOWN.iter().position(|k| k == cs) {
        Some(i) => reg.maps[i].bind(py).clone().into_any(),
        None => {
            let s: String = cs.table().into_iter().collect();
            PyString::new(py, &s).into_any()
        }
    }
}

/// `Margins(top, bottom)`, or `None`.
pub fn margins_obj<'py>(
    py: Python<'py>,
    reg: &Reg,
    m: Option<Margins>,
) -> PyResult<Bound<'py, PyAny>> {
    match m {
        None => Ok(py.None().into_bound(py)),
        Some(m) => {
            let t = PyTuple::new(py, [m.top, m.bottom])?;
            reg.tuple_new.bind(py).call1((reg.margins.bind(py), t))
        }
    }
}

/// `screen.margins` read back: `None`, or any `(top, bottom)` pair.
pub fn margins_of(obj: &Bound<'_, PyAny>) -> PyResult<Option<Margins>> {
    if obj.is_none() {
        return Ok(None);
    }
    Ok(Some(Margins {
        top: obj.get_item(0)?.extract()?,
        bottom: obj.get_item(1)?.extract()?,
    }))
}
