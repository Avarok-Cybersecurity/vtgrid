//! A screen that overrides every method to log `[depth, name, args, kwargs]` and then run the
//! stock body: the conformance recorder's tracing subclass (spec 10, trace.jsonl). Without a
//! log it is a plain screen whose `write_process_input` reaches the host (the recorder's
//! reply-capturing subclass).

use serde_json::{json, Map, Value};
use vtgrid_core::ops::base;
use vtgrid_core::{Arg, Fault, Ops, Screen, SgrAttr, VecHost};

pub struct Tracer {
    pub screen: Screen,
    pub host: VecHost,
    pub log: Option<Vec<Value>>,
    /// The exact form of the next depth-0 call (from the stream or a direct call step).
    pub outer: Option<(String, Value, Value)>,
    depth: i64,
}

impl Tracer {
    pub fn new(screen: Screen, trace: bool) -> Tracer {
        Tracer {
            screen,
            host: VecHost::new(),
            log: trace.then(Vec::new),
            outer: None,
            depth: 0,
        }
    }

    fn enter(&mut self, name: &str, form: impl FnOnce() -> (Value, Value)) {
        if let Some(log) = self.log.as_mut() {
            let matches = self.depth == 0 && self.outer.as_ref().is_some_and(|o| o.0 == name);
            let (args, kwargs) = match self.outer.take() {
                Some((_, a, k)) if matches => (a, k),
                other => {
                    self.outer = other;
                    form()
                }
            };
            log.push(json!([self.depth, name, args, kwargs]));
        }
        self.depth += 1;
    }
}

fn arg_json(a: Arg) -> Option<Value> {
    match a {
        Arg::Omitted => None,
        Arg::Null => Some(Value::Null),
        Arg::Int(n) => Some(json!(n)),
    }
}

fn pos(args: &[Arg]) -> (Value, Value) {
    (
        Value::Array(args.iter().filter_map(|&a| arg_json(a)).collect()),
        json!({}),
    )
}

fn none() -> (Value, Value) {
    (json!([]), json!({}))
}

fn private_kw(private: bool) -> Value {
    if private {
        json!({"private": true})
    } else {
        json!({})
    }
}

fn sgr_json(a: &SgrAttr) -> Value {
    match a {
        SgrAttr::Int(n) => json!(n),
        SgrAttr::Float(f) => json!(f),
        SgrAttr::Null => Value::Null,
        SgrAttr::Other(_) => json!("?"),
    }
}

macro_rules! traced_ops {
    ($($name:ident($($a:ident: $t:ty),*) => $form:expr, $body:expr;)*) => {
        impl Ops for Tracer {
            type Error = Fault;
            type Host = VecHost;

            fn state(&mut self) -> &mut Screen {
                &mut self.screen
            }

            fn host(&mut self) -> &mut VecHost {
                &mut self.host
            }

            $(fn $name(&mut self, $($a: $t),*) -> Result<(), Fault> {
                self.enter(stringify!($name), || $form);
                let r = ($body)(&mut *self);
                self.depth -= 1;
                r
            })*
        }
    };
}

fn one(v: Value) -> (Value, Value) {
    (json!([v]), json!({}))
}

fn resize_kw(l: Arg, c: Arg) -> (Value, Value) {
    let mut kw = Map::new();
    if let Some(v) = arg_json(l) {
        kw.insert("lines".into(), v);
    }
    if let Some(v) = arg_json(c) {
        kw.insert("columns".into(), v);
    }
    (json!([]), Value::Object(kw))
}

fn vbounds_kw(u: Option<bool>) -> (Value, Value) {
    (
        json!([]),
        u.map_or(json!({}), |u| json!({ "use_margins": u })),
    )
}

fn replied(t: &mut Tracer, d: &str) -> Result<(), Fault> {
    t.host.replies.push(d.into());
    Ok(())
}

traced_ops! {
    draw(d: &str) => one(json!(d)), |o| base::draw(o, d);
    set_title(p: &str) => one(json!(p)), |o| base::set_title(o, p);
    set_icon_name(p: &str) => one(json!(p)), |o| base::set_icon_name(o, p);
    carriage_return() => none(), base::carriage_return;
    index() => none(), base::index;
    reverse_index() => none(), base::reverse_index;
    linefeed() => none(), base::linefeed;
    tab() => none(), base::tab;
    backspace() => none(), base::backspace;
    save_cursor() => none(), base::save_cursor;
    restore_cursor() => none(), base::restore_cursor;
    reset() => none(), base::reset;
    bell() => none(), |_| Ok(());
    insert_lines(c: Arg) => pos(&[c]), |o| base::insert_lines(o, c);
    delete_lines(c: Arg) => pos(&[c]), |o| base::delete_lines(o, c);
    insert_characters(c: Arg) => pos(&[c]), |o| base::insert_characters(o, c);
    delete_characters(c: Arg) => pos(&[c]), |o| base::delete_characters(o, c);
    erase_characters(c: Arg) => pos(&[c]), |o| base::erase_characters(o, c);
    erase_in_line(h: Arg, p: bool) => (pos(&[h]).0, private_kw(p)), |o| base::erase_in_line(o, h, p);
    erase_in_display(h: Arg, p: bool) => (pos(&[h]).0, private_kw(p)), |o| base::erase_in_display(o, h, p);
    set_tab_stop() => none(), base::set_tab_stop;
    clear_tab_stop(h: Arg) => pos(&[h]), |o| base::clear_tab_stop(o, h);
    ensure_hbounds() => none(), base::ensure_hbounds;
    ensure_vbounds(u: Option<bool>) => vbounds_kw(u), |o| base::ensure_vbounds(o, u);
    cursor_up(c: Arg) => pos(&[c]), |o| base::cursor_up(o, c);
    cursor_up1(c: Arg) => pos(&[c]), |o| base::cursor_up1(o, c);
    cursor_down(c: Arg) => pos(&[c]), |o| base::cursor_down(o, c);
    cursor_down1(c: Arg) => pos(&[c]), |o| base::cursor_down1(o, c);
    cursor_back(c: Arg) => pos(&[c]), |o| base::cursor_back(o, c);
    cursor_forward(c: Arg) => pos(&[c]), |o| base::cursor_forward(o, c);
    cursor_position(l: Arg, c: Arg) => pos(&[l, c]), |o| base::cursor_position(o, l, c);
    cursor_to_column(c: Arg) => pos(&[c]), |o| base::cursor_to_column(o, c);
    cursor_to_line(l: Arg) => pos(&[l]), |o| base::cursor_to_line(o, l);
    alignment_display() => none(), base::alignment_display;
    select_graphic_rendition(a: &[SgrAttr]) => (Value::Array(a.iter().map(sgr_json).collect()), json!({})), |o| base::select_graphic_rendition(o, a);
    set_margins(t: Arg, b: Arg) => pos(&[t, b]), |o| base::set_margins(o, t, b);
    set_mode(m: &[i64], p: bool) => (json!(m), private_kw(p)), |o| base::set_mode(o, m, p);
    reset_mode(m: &[i64], p: bool) => (json!(m), private_kw(p)), |o| base::reset_mode(o, m, p);
    define_charset(c: &str, m: &str) => (json!([c]), json!({ "mode": m })), |o| base::define_charset(o, c, m);
    shift_in() => none(), |o| base::shift(o, 0);
    shift_out() => none(), |o| base::shift(o, 1);
    resize(l: Arg, c: Arg) => resize_kw(l, c), |o| base::resize(o, l, c);
    report_device_attributes(m: Arg, p: bool) => (pos(&[m]).0, private_kw(p)), |o| base::report_device_attributes(o, m, p);
    report_device_status(m: Arg) => pos(&[m]), |o| base::report_device_status(o, m);
    write_process_input(d: &str) => one(json!(d)), |o| replied(o, d);
    debug() => none(), |_| Ok(());
    before_event(e: &str) => one(json!(e)), |o| base::before_event(o, e);
    after_event(e: &str) => one(json!(e)), |o| base::after_event(o, e);
    prev_page() => none(), base::prev_page;
    next_page() => none(), base::next_page;
}
