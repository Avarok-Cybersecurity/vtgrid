//! The steps of a screen case (spec 10 §1.2): feeds through a stream, direct method calls
//! with Python-style arguments, and attribute pokes.

use serde_json::{json, Value};
use vtgrid_core::decode::{self, ByteDecoder};
use vtgrid_core::dispatch::apply;
use vtgrid_core::{Event, Fault, Handler, Parser, Sink, Tables};

use super::tracer::Tracer;

/// Why a step did not complete.
pub enum StepErr {
    Fault(Fault),
    /// The step needs a Python-only construct; the case is skipped.
    Skip(&'static str),
}

impl From<Fault> for StepErr {
    fn from(f: Fault) -> StepErr {
        StepErr::Fault(f)
    }
}

/// A stream attached to the screen: parser plus, for `ByteStream`, the decoder.
pub struct Stream {
    pub parser: Parser,
    pub bytes: Option<ByteDecoder>,
}

impl Stream {
    pub fn new(binary: bool) -> Stream {
        Stream {
            parser: Parser::new(Tables::stock(), true),
            bytes: binary.then(ByteDecoder::new),
        }
    }
}

/// The form a listener call takes in a trace.
pub fn event_form(ev: &Event<'_>) -> (String, Value, Value) {
    let s = |n: &str, a: Value, k: Value| (n.to_string(), a, k);
    match *ev {
        Event::Draw(t) => s("draw", json!([t]), json!({})),
        Event::SetTitle(t) => s("set_title", json!([t]), json!({})),
        Event::SetIconName(t) => s("set_icon_name", json!([t]), json!({})),
        Event::DefineCharset { code, mode } => s(
            "define_charset",
            json!([code.to_string()]),
            json!({"mode": mode.to_string()}),
        ),
        Event::Call {
            handler,
            params,
            private,
        } => {
            let name = match handler {
                Handler::Known(m) => m.name(),
                Handler::Custom(_) => "?",
            };
            let kw = if private {
                json!({"private": true})
            } else {
                json!({})
            };
            s(name, json!(params), kw)
        }
    }
}

struct ScreenSink<'a> {
    t: &'a mut Tracer,
    decoder: Option<&'a mut ByteDecoder>,
}

impl Sink for ScreenSink<'_> {
    type Error = Fault;
    fn event(&mut self, ev: Event<'_>) -> Result<(), Fault> {
        self.t.outer = Some(event_form(&ev));
        let r = apply(self.t, ev);
        self.t.outer = None;
        r
    }
    fn select_other_charset(&mut self, code: char, use_utf8: &mut bool) -> Result<(), Fault> {
        if let Some(d) = self.decoder.as_deref_mut() {
            decode::select_other_charset(code, use_utf8, d);
        }
        Ok(())
    }
}

/// `stream.feed(text)` for a text stream, or `feed(bytes)` for a byte stream.
pub fn feed(
    t: &mut Tracer,
    st: &mut Stream,
    text: Option<&str>,
    bytes: Option<&[u8]>,
) -> Result<(), StepErr> {
    match (&mut st.bytes, text, bytes) {
        (None, Some(text), _) => Ok(st.parser.feed(text, &mut ScreenSink { t, decoder: None })?),
        (Some(d), _, Some(b)) => {
            let mut text = String::new();
            d.decode(b, st.parser.use_utf8, &mut text);
            Ok(st.parser.feed(
                &text,
                &mut ScreenSink {
                    t,
                    decoder: Some(d),
                },
            )?)
        }
        _ => Err(StepErr::Skip(
            "str/bytes type mismatch is a Python-level TypeError",
        )),
    }
}
