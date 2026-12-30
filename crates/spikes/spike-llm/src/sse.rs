//! Our own parser of the event stream (`eventsource-stream` is excluded, `adr-013`). Only the
//! `data` of an event is kept: the provider sends nothing else that is needed.

/// The longest line, and the most data of one event.
const LONGEST: usize = 1024 * 1024;

/// The stream is not text, or does not end its lines or events.
#[derive(Debug, PartialEq, Eq)]
pub struct Broken;

#[derive(Debug, Default)]
pub struct Parser {
    /// The bytes of the line that has not ended yet: it may end in the middle of a character.
    line: Vec<u8>,
    data: Option<String>,
    /// The last byte was a CR, so that a LF right after it ends no second line.
    after_cr: bool,
    /// A line was already read: only the first one may start with a byte order mark.
    started: bool,
}

impl Parser {
    /// Takes the next bytes and returns the data of every event that they end. What is left
    /// unfinished when the stream stops is never given.
    pub fn push(&mut self, bytes: &[u8]) -> Result<Vec<String>, Broken> {
        let mut events = Vec::new();
        for &byte in bytes {
            let after_cr = std::mem::replace(&mut self.after_cr, byte == b'\r');
            match byte {
                b'\n' if after_cr => {}
                b'\r' | b'\n' => self.end_line(&mut events)?,
                _ if self.line.len() >= LONGEST => return Err(Broken),
                _ => self.line.push(byte),
            }
        }
        Ok(events)
    }

    fn end_line(&mut self, events: &mut Vec<String>) -> Result<(), Broken> {
        let bytes = std::mem::take(&mut self.line);
        let mut line = std::str::from_utf8(&bytes).map_err(|_| Broken)?;
        if !std::mem::replace(&mut self.started, true) {
            line = line.strip_prefix('\u{feff}').unwrap_or(line);
        }
        if line.is_empty() {
            events.extend(self.data.take());
            return Ok(());
        }
        // A line that starts with a colon is a comment, such as `: keep-alive`.
        let (field, value) = line.split_once(':').unwrap_or((line, ""));
        if field != "data" {
            return Ok(());
        }
        let value = value.strip_prefix(' ').unwrap_or(value);
        match &mut self.data {
            None => self.data = Some(value.to_owned()),
            Some(data) if data.len() + value.len() < LONGEST => {
                data.push('\n');
                data.push_str(value);
            }
            Some(_) => return Err(Broken),
        }
        Ok(())
    }
}
