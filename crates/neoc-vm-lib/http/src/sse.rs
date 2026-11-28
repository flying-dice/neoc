//! The server-sent events parser of the HTML standard (§9.2.6, "Interpreting an event stream"), field by field.
//!
//! It is written here rather than taken from a crate because a reconnecting stream needs what a dispatching parser
//! hides: a `retry:` takes effect when its line is read, an `id:` is committed by the blank line that ends its block
//! whether or not an event is dispatched there, and an empty `id:` resets the last event id (which an event's empty
//! id cannot tell apart from "no id"). An `id:` in a block the connection never ended is not committed, so a
//! reconnection asks again from the last event that did arrive.

use std::time::Duration;

/// What a line of the stream does, in the order the lines came.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Item {
    /// A blank line committed an `id:` field of its block: the last event id is now this (`""` resets it).
    Id(String),
    /// A `retry:` field: the reconnection time is now this.
    Retry(Duration),
    /// A blank line ended an event with data: dispatch it, with the last event id as it is now.
    Event {
        /// The `event:` field, or `"message"`.
        event: String,
        /// The `data:` lines, joined with `"\n"`.
        data: String,
    },
}

/// The parser's state across chunks: the line not ended yet, and the event being built.
#[derive(Debug)]
pub(crate) struct Parser {
    /// The most bytes the line not ended yet and the event being built may hold together.
    limit: u64,
    /// They held more: the parser stopped, and the stream is to end.
    too_large: bool,
    pending: Vec<u8>,
    /// The last chunk ended with `\r`: a `\n` that starts the next one belongs to it.
    after_cr: bool,
    /// The stream's first bytes were looked at for a byte order mark.
    started: bool,
    event: String,
    data: String,
    /// The standard's "last event ID buffer": an `id:` read since the last blank line, not committed yet.
    id: Option<String>,
}

impl Parser {
    /// A parser that holds at most `limit` bytes of a line and the event it belongs to together: a line, ended or
    /// not, that would take what is held past it stops the parser, whatever chunks the bytes came in.
    pub(crate) fn new(limit: u64) -> Self {
        Self {
            limit,
            too_large: false,
            pending: Vec::new(),
            after_cr: false,
            started: false,
            event: String::new(),
            data: String::new(),
            id: None,
        }
    }

    /// A line or an event outgrew the limit: nothing more is parsed, and what was kept is let go of.
    pub(crate) fn too_large(&self) -> bool {
        self.too_large
    }

    /// Feed the next piece of the stream; what its complete lines did. Past the limit, nothing.
    pub(crate) fn feed(&mut self, chunk: &[u8]) -> Vec<Item> {
        if self.too_large {
            return Vec::new();
        }
        let items = self.parse(chunk);
        if self.too_large {
            // what the earlier lines did stands; what was held goes
            *self = Self { too_large: true, ..Self::new(self.limit) };
        }
        items
    }

    /// The bytes of the event being built.
    fn held(&self) -> usize {
        self.event.len() + self.data.len() + self.id.as_ref().map_or(0, String::len)
    }

    /// Whether a line of `line` bytes, with the event being built, is within the limit.
    fn fits(&self, line: usize) -> bool {
        (self.held() + line) as u64 <= self.limit
    }

    fn parse(&mut self, mut chunk: &[u8]) -> Vec<Item> {
        let mut items = Vec::new();
        if self.after_cr {
            self.after_cr = false;
            if chunk.first() == Some(&b'\n') {
                chunk = &chunk[1..];
            }
        }
        let mut start = 0;
        let mut at = 0;
        while at < chunk.len() {
            match chunk[at] {
                b'\n' | b'\r' => {
                    if !self.fits(self.pending.len() + (at - start)) {
                        self.too_large = true;
                        return items;
                    }
                    self.pending.extend_from_slice(&chunk[start..at]);
                    let line = std::mem::take(&mut self.pending);
                    self.line(&line, &mut items);
                    if chunk[at] == b'\r' {
                        if at + 1 == chunk.len() {
                            self.after_cr = true;
                        } else if chunk[at + 1] == b'\n' {
                            at += 1;
                        }
                    }
                    start = at + 1;
                }
                _ => {}
            }
            at += 1;
        }
        if !self.fits(self.pending.len() + (chunk.len() - start)) {
            self.too_large = true;
            return items;
        }
        self.pending.extend_from_slice(&chunk[start..]);
        items
    }

    fn line(&mut self, line: &[u8], items: &mut Vec<Item>) {
        let mut line = line;
        if !self.started {
            self.started = true;
            line = line.strip_prefix("\u{feff}".as_bytes()).unwrap_or(line);
        }
        if line.is_empty() {
            // the event source's last event id is set at every blank line, an event dispatched or not
            if let Some(id) = self.id.take() {
                items.push(Item::Id(id));
            }
            if !self.data.is_empty() {
                self.data.pop(); // the last data line's "\n"
                let event = if self.event.is_empty() {
                    "message".to_owned()
                } else {
                    std::mem::take(&mut self.event)
                };
                items.push(Item::Event { event, data: std::mem::take(&mut self.data) });
            }
            self.event.clear();
            self.data.clear();
            return;
        }
        if line.first() == Some(&b':') {
            return;
        }
        let (field, value) = match line.iter().position(|&b| b == b':') {
            Some(colon) => {
                let value = &line[colon + 1..];
                (&line[..colon], value.strip_prefix(b" ").unwrap_or(value))
            }
            None => (line, &[][..]),
        };
        let value = String::from_utf8_lossy(value);
        match field {
            b"event" => self.event = value.into_owned(),
            b"data" => {
                self.data.push_str(&value);
                self.data.push('\n');
            }
            b"id" if !value.contains('\0') => self.id = Some(value.into_owned()),
            b"retry" if !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit()) => {
                if let Ok(millis) = value.parse::<u64>() {
                    items.push(Item::Retry(Duration::from_millis(millis)));
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(event: &str, data: &str) -> Item {
        Item::Event { event: event.to_owned(), data: data.to_owned() }
    }

    #[test]
    fn fields_take_effect_as_they_are_read() {
        let mut parser = Parser::new(1 << 20);
        let items =
            parser.feed(b"retry: 50\nid: 1\nevent: greet\ndata: a\ndata: b\n\nid\n\nretry: x\nretry: 7\n\n");
        assert_eq!(
            items,
            [
                Item::Retry(Duration::from_millis(50)),
                Item::Id("1".to_owned()),
                event("greet", "a\nb"),
                // an `id` with no value resets the last id, with no event
                Item::Id(String::new()),
                // a `retry` that is not digits is ignored; one alone still counts
                Item::Retry(Duration::from_millis(7)),
            ]
        );
    }

    #[test]
    fn every_line_end_works_across_chunks_and_an_unended_event_is_not_dispatched() {
        let mut parser = Parser::new(1 << 20);
        let mut items = parser.feed("\u{feff}data: one\r".as_bytes());
        items.extend(parser.feed(b"\n\r\ndata:two\r\r: a comment\ndata"));
        items.extend(parser.feed(b"\n\ndata: cut"));
        assert_eq!(items, [event("message", "one"), event("message", "two"), event("message", "")]);
    }

    #[test]
    fn an_id_in_a_block_the_stream_never_ended_is_not_committed() {
        let mut parser = Parser::new(1 << 20);
        let items = parser.feed(b"id: 1\ndata: delivered\n\nid: 2\ndata: partial\n");
        assert_eq!(items, [Item::Id("1".to_owned()), event("message", "delivered")]);
    }

    /// What `stream` gives, fed in two chunks split at `at`, with a limit of 16; and whether it went past it.
    fn split(stream: &[u8], at: usize) -> (Vec<Item>, bool) {
        let mut parser = Parser::new(16);
        let mut items = parser.feed(&stream[..at]);
        items.extend(parser.feed(&stream[at..]));
        (items, parser.too_large())
    }

    #[test]
    fn the_limit_holds_however_the_stream_is_cut() {
        let cases: [(&[u8], &[Item], bool); 5] = [
            // a whole event within the limit ("data: 1234567890" is 16 bytes)
            (b"data: 1234567890\n\n", &[Item::Event { event: String::new(), data: String::new() }], false),
            // one line past it, ended, with its event ended
            (b"data: 12345678901\n\n", &[], true),
            // an id past it
            (b"id: 1234567890123\n\n", &[], true),
            // short data lines that together pass it
            (b"data: 123456\ndata: 789012\n\n", &[], true),
            // a good event, then one past the limit: the first stands
            (
                b"data: a\n\ndata: 12345678901\n\n",
                &[Item::Event { event: String::new(), data: String::new() }],
                true,
            ),
        ];
        for (stream, want, over) in cases {
            for at in 0..=stream.len() {
                let (items, too_large) = split(stream, at);
                let want: Vec<Item> = want
                    .iter()
                    .map(|item| match item {
                        Item::Event { .. } if stream.starts_with(b"data: a") => event("message", "a"),
                        Item::Event { .. } => event("message", "1234567890"),
                        other => other.clone(),
                    })
                    .collect();
                assert_eq!(
                    (items, too_large),
                    (want, over),
                    "{:?} cut at {at}",
                    String::from_utf8_lossy(stream)
                );
            }
        }
    }

    #[test]
    fn a_line_that_never_ends_stops_the_parser_and_nothing_more_is_parsed() {
        // a line that never ends
        let mut parser = Parser::new(8);
        assert_eq!(parser.feed(b"data: 12"), []);
        assert!(!parser.too_large());
        assert_eq!(parser.feed(b"3"), []);
        assert!(parser.too_large());
        assert_eq!(parser.feed(b"\n\n"), [], "nothing more is parsed");
    }

    #[test]
    fn an_id_with_a_nul_is_ignored_and_a_blank_line_without_data_dispatches_nothing() {
        let mut parser = Parser::new(1 << 20);
        assert_eq!(parser.feed(b"id: a\0b\nevent: x\n\ndata\n\n"), [event("message", "")]);
    }
}
