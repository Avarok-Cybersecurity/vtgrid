//! One character in a non-text position: the ground specials, ESC, CSI and OSC states.

use super::{Event, Parser, Sink, State, CSI_C1, ESC, OSC_C1};
use crate::method::Method;
use crate::tables::Handler;

const DEBUG: Handler = Handler::Known(Method::Debug);
const ST_C1: char = '\u{9c}';
const PARAM_CAP: u32 = 9999;

fn call(handler: Handler) -> Event<'static> {
    Event::Call {
        handler,
        params: &[],
        private: false,
    }
}

impl Parser {
    pub(super) fn step<S: Sink>(&mut self, ch: char, sink: &mut S) -> Result<(), S::Error> {
        match self.state {
            State::Ground => self.ground(ch, sink),
            State::Escape => self.escape(ch, sink),
            State::Sharp => {
                self.state = State::Ground;
                sink.event(call(self.tables.sharp.get(ch).unwrap_or(DEBUG)))
            }
            State::Percent => {
                self.state = State::Ground;
                sink.select_other_charset(ch, &mut self.use_utf8)
            }
            State::Charset(mode) => {
                self.state = State::Ground;
                if self.use_utf8 {
                    Ok(())
                } else {
                    sink.event(Event::DefineCharset { code: ch, mode })
                }
            }
            State::Csi => self.csi(ch, sink),
            State::CsiDollar => {
                self.state = State::Ground;
                Ok(())
            }
            State::OscCode => {
                if ch == 'P' || ch == 'R' {
                    self.state = State::Ground;
                } else {
                    self.osc_code = ch;
                    self.osc.clear();
                    self.state = State::Osc;
                }
                Ok(())
            }
            State::Osc => match ch {
                '\x07' | ST_C1 => self.osc_end(sink),
                ESC => {
                    self.state = State::OscEsc;
                    Ok(())
                }
                _ => {
                    self.osc.push(ch);
                    Ok(())
                }
            },
            State::OscEsc => {
                if ch == '\\' {
                    self.osc_end(sink)
                } else {
                    self.osc.push(ESC);
                    self.osc.push(ch);
                    self.state = State::Osc;
                    Ok(())
                }
            }
        }
    }

    fn ground<S: Sink>(&mut self, ch: char, sink: &mut S) -> Result<(), S::Error> {
        match ch {
            '\0' | '\x7f' => Ok(()),
            ESC => {
                self.state = State::Escape;
                Ok(())
            }
            CSI_C1 => {
                self.csi_start();
                Ok(())
            }
            OSC_C1 => {
                self.state = State::OscCode;
                Ok(())
            }
            '\x0e' | '\x0f' if self.use_utf8 => Ok(()),
            _ => match self.tables.basic.get(ch) {
                Some(h) => sink.event(call(h)),
                None => Ok(()),
            },
        }
    }

    fn escape<S: Sink>(&mut self, ch: char, sink: &mut S) -> Result<(), S::Error> {
        self.state = State::Ground;
        match ch {
            '[' => self.csi_start(),
            ']' => self.state = State::OscCode,
            '#' => self.state = State::Sharp,
            '%' => self.state = State::Percent,
            '(' | ')' => self.state = State::Charset(ch),
            _ => return sink.event(call(self.tables.escape.get(ch).unwrap_or(DEBUG))),
        }
        Ok(())
    }

    fn csi_start(&mut self) {
        self.state = State::Csi;
        self.params.clear();
        self.current = 0;
        self.private = false;
    }

    fn csi<S: Sink>(&mut self, ch: char, sink: &mut S) -> Result<(), S::Error> {
        match ch {
            '?' => self.private = true,
            '>' | ' ' => {}
            '$' => self.state = State::CsiDollar,
            '\x07' | '\x08' | '\t' | '\n' | '\x0b' | '\x0c' | '\r'
                if self.tables.basic.get(ch).is_some() =>
            {
                let h = self.tables.basic.get(ch).unwrap_or(DEBUG);
                return sink.event(call(h));
            }
            '\x18' | '\x1a' => {
                self.state = State::Ground;
                let mut buf = [0u8; 4];
                return sink.event(Event::Draw(ch.encode_utf8(&mut buf)));
            }
            '0'..='9' => {
                let digit = ch as u32 - u32::from(b'0');
                self.current = (self.current * 10 + digit).min(PARAM_CAP + 1);
            }
            ';' => {
                self.params.push(self.current.min(PARAM_CAP) as u16);
                self.current = 0;
            }
            _ => {
                self.params.push(self.current.min(PARAM_CAP) as u16);
                self.current = 0;
                self.state = State::Ground;
                let handler = self.tables.csi.get(ch).unwrap_or(DEBUG);
                return sink.event(Event::Call {
                    handler,
                    params: &self.params,
                    private: self.private,
                });
            }
        }
        Ok(())
    }

    fn osc_end<S: Sink>(&mut self, sink: &mut S) -> Result<(), S::Error> {
        self.state = State::Ground;
        let skip = self.osc.chars().next().map_or(0, char::len_utf8);
        let param = &self.osc[skip..];
        match self.osc_code {
            '0' => {
                sink.event(Event::SetIconName(param))?;
                sink.event(Event::SetTitle(param))
            }
            '1' => sink.event(Event::SetIconName(param)),
            '2' => sink.event(Event::SetTitle(param)),
            _ => Ok(()),
        }
    }
}
