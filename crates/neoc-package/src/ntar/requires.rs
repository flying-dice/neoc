//! The modules a Luau file requires by literal name, found by lexing it: comments and ordinary strings are skipped, the
//! string forms Luau accepts are read (quotes, long brackets, escapes, interpolated strings), and a `require` that is
//! a field or method, or is being defined, is not a call of the global.
//!
//! What this cannot find is a name built at run time (`require(name)`, `require("a" .. b)`): it is reported as computed,
//! and the runtime's grants and its own catalog are what hold it back, as they hold back anything not named here.

/// One `require` of a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Call {
    /// `require("name")`, `require "name"`, `require[[name]]`: the name as the string reads, on this 1-based line.
    Literal(String, usize),
    /// A `require` whose argument is not one string, on this line.
    Computed(usize),
}

/// The longest string literal read; a longer one is not a module name.
const MAX_LITERAL: usize = 1024;
/// How deep interpolated strings may nest.
const MAX_DEPTH: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq)]
enum Token {
    /// An identifier or keyword.
    Word(String),
    /// A string, decoded; `None` when too long to be a name.
    Str(Option<String>),
    /// A single `.` or `:` (a field or method follows).
    Member,
    /// `(`
    Open,
    /// `)`
    Close,
    /// Anything else.
    Other,
}

/// One place in the source: where the lexer is, and the line.
struct Lexer<'a> {
    src: &'a [u8],
    at: usize,
    line: usize,
}

impl Lexer<'_> {
    fn peek(&self, ahead: usize) -> Option<u8> {
        self.src.get(self.at + ahead).copied()
    }

    fn bump(&mut self) -> Option<u8> {
        let byte = self.peek(0)?;
        self.at += 1;
        if byte == b'\n' {
            self.line += 1;
        }
        Some(byte)
    }

    /// The level of a long bracket (`[==[` is 2) opening here, with the bracket's length.
    fn long_open(&self) -> Option<usize> {
        if self.peek(0) != Some(b'[') {
            return None;
        }
        let level = self.src[self.at + 1..].iter().take_while(|b| **b == b'=').count();
        (self.peek(level + 1) == Some(b'[')).then_some(level)
    }

    /// Reads a long bracket's body, the opening bracket being here; an unterminated one runs to the end. As Luau reads it,
    /// one newline (`\n` or `\r\n`) straight after the opening bracket is not part of the body.
    fn long_string(&mut self, level: usize) -> Vec<u8> {
        for _ in 0..level + 2 {
            self.bump();
        }
        if self.peek(0) == Some(b'\r') && self.peek(1) == Some(b'\n') {
            self.at += 1;
        }
        if self.peek(0) == Some(b'\n') {
            self.bump();
        }
        let mut body = Vec::new();
        while let Some(byte) = self.peek(0) {
            if byte == b']'
                && self.src[self.at + 1..].iter().take_while(|b| **b == b'=').count() == level
                && self.peek(level + 1) == Some(b']')
            {
                for _ in 0..level + 2 {
                    self.bump();
                }
                return body;
            }
            if body.len() <= MAX_LITERAL {
                body.push(byte);
            }
            self.bump();
        }
        body
    }

    /// Skips a comment, `--` being here.
    fn comment(&mut self) {
        self.at += 2;
        if let Some(level) = self.long_open() {
            self.long_string(level);
        } else {
            while self.peek(0).is_some_and(|b| b != b'\n') {
                self.at += 1;
            }
        }
    }

    /// Reads an escape after its backslash, pushing what it stands for.
    fn escape(&mut self, out: &mut Vec<u8>) {
        let Some(byte) = self.bump() else { return };
        match byte {
            b'n' => out.push(b'\n'),
            b't' => out.push(b'\t'),
            b'r' => out.push(b'\r'),
            b'a' => out.push(7),
            b'b' => out.push(8),
            b'f' => out.push(12),
            b'v' => out.push(11),
            b'x' => {
                let digits: String = self.src[self.at..]
                    .iter()
                    .take(2)
                    .take_while(|b| b.is_ascii_hexdigit())
                    .map(|b| char::from(*b))
                    .collect();
                self.at += digits.len();
                out.extend(u8::from_str_radix(&digits, 16));
            }
            b'z' => {
                while self.peek(0).is_some_and(|b| b.is_ascii_whitespace()) {
                    self.bump();
                }
            }
            b'u' if self.peek(0) == Some(b'{') => {
                let digits: String = self.src[self.at + 1..]
                    .iter()
                    .take_while(|b| b.is_ascii_hexdigit())
                    .map(|b| char::from(*b))
                    .collect();
                self.at += digits.len() + 1;
                if self.peek(0) == Some(b'}') {
                    self.at += 1;
                }
                if let Some(c) = u32::from_str_radix(&digits, 16).ok().and_then(char::from_u32) {
                    out.extend(c.to_string().into_bytes());
                }
            }
            b'0'..=b'9' => {
                let mut value = u32::from(byte - b'0');
                for _ in 0..2 {
                    match self.peek(0).filter(u8::is_ascii_digit) {
                        Some(d) => {
                            value = value * 10 + u32::from(d - b'0');
                            self.at += 1;
                        }
                        None => break,
                    }
                }
                out.extend(u8::try_from(value));
            }
            b'\r' => {
                if self.peek(0) == Some(b'\n') {
                    self.bump();
                }
                out.push(b'\n');
            }
            other => out.push(other),
        }
    }

    /// Reads a quoted string, the opening quote being here; one that is not closed on its line ends there.
    fn quoted(&mut self) -> Token {
        let quote = self.bump().unwrap_or(b'"');
        let mut out = Vec::new();
        while let Some(byte) = self.peek(0) {
            match byte {
                b'\n' => break,
                b'\\' => {
                    self.at += 1;
                    let mut piece = Vec::new();
                    self.escape(&mut piece);
                    if out.len() <= MAX_LITERAL {
                        out.extend(piece);
                    }
                }
                b if b == quote => {
                    self.at += 1;
                    break;
                }
                b => {
                    if out.len() <= MAX_LITERAL {
                        out.push(b);
                    }
                    self.at += 1;
                }
            }
        }
        literal(&out)
    }
}

fn literal(bytes: &[u8]) -> Token {
    Token::Str((bytes.len() <= MAX_LITERAL).then(|| String::from_utf8_lossy(bytes).into_owned()))
}

/// What the lexer is inside: code (with the `{` it has open, when it is the inside of an interpolation) or an
/// interpolated string's text.
enum Mode {
    Code { braces: usize },
    Template,
}

/// An interpolated string's text up to its end or its next `{`, which starts an expression.
fn template_text(lexer: &mut Lexer<'_>, modes: &mut Vec<Mode>) -> Token {
    let mut text = Vec::new();
    loop {
        match lexer.peek(0) {
            None | Some(b'`') => {
                lexer.bump();
                modes.pop();
                break;
            }
            Some(b'{') => {
                lexer.bump();
                modes.push(Mode::Code { braces: 0 });
                break;
            }
            Some(b'\\') => {
                lexer.bump();
                let mut piece = Vec::new();
                lexer.escape(&mut piece);
                if text.len() <= MAX_LITERAL {
                    text.extend(piece);
                }
            }
            Some(b) => {
                if text.len() <= MAX_LITERAL {
                    text.push(b);
                }
                lexer.bump();
            }
        }
    }
    literal(&text)
}

/// Gives `sink` the tokens of `src` one at a time with the line each starts on, none kept. An interpolated string's text
/// is one string token, followed by the tokens of each expression in it.
fn tokens(src: &[u8], sink: &mut impl FnMut(Token, usize)) {
    let mut lexer = Lexer { src, at: 0, line: 1 };
    let mut modes = vec![Mode::Code { braces: 0 }];
    while lexer.peek(0).is_some() {
        let line = lexer.line;
        if matches!(modes.last(), Some(Mode::Template)) {
            sink(template_text(&mut lexer, &mut modes), line);
            continue;
        }
        let Some(byte) = lexer.peek(0) else { break };
        let token = match byte {
            b if b.is_ascii_whitespace() => {
                lexer.bump();
                continue;
            }
            b'-' if lexer.peek(1) == Some(b'-') => {
                lexer.comment();
                continue;
            }
            b'"' | b'\'' => lexer.quoted(),
            b'`' => {
                lexer.bump();
                if modes.len() < MAX_DEPTH {
                    modes.push(Mode::Template);
                }
                continue;
            }
            b'[' if lexer.long_open().is_some() => {
                let level = lexer.long_open().unwrap_or(0);
                literal(&lexer.long_string(level))
            }
            b'{' => {
                lexer.bump();
                if let Some(Mode::Code { braces }) = modes.last_mut() {
                    *braces += 1;
                }
                Token::Other
            }
            b'}' => {
                lexer.bump();
                let closes = match modes.last_mut() {
                    Some(Mode::Code { braces }) if *braces > 0 => {
                        *braces -= 1;
                        false
                    }
                    // the end of an interpolated expression: back to the string's text
                    Some(Mode::Code { .. }) => true,
                    _ => false,
                };
                if closes && modes.len() > 1 {
                    modes.pop();
                }
                Token::Other
            }
            b'(' => {
                lexer.bump();
                Token::Open
            }
            b')' => {
                lexer.bump();
                Token::Close
            }
            b'.' | b':' => {
                let run = lexer.src[lexer.at..].iter().take_while(|b| **b == byte).count();
                lexer.at += run;
                if run == 1 { Token::Member } else { Token::Other }
            }
            b if b.is_ascii_alphanumeric() || b == b'_' => {
                let start = lexer.at;
                while lexer.peek(0).is_some_and(|b| b.is_ascii_alphanumeric() || b == b'_') {
                    lexer.at += 1;
                }
                let word = String::from_utf8_lossy(&lexer.src[start..lexer.at]).into_owned();
                if byte.is_ascii_digit() { Token::Other } else { Token::Word(word) }
            }
            _ => {
                lexer.bump();
                Token::Other
            }
        };
        sink(token, line);
    }
}

/// What came before a token, as far as telling a call of the global `require` from anything else needs.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Prev {
    /// A `.` or `:`: a field or method follows.
    Member,
    /// `function` or `local`: a definition follows.
    Define,
    Other,
}

/// What follows a `require` word, which is at most three tokens: `(`, a string, `)`.
enum Decision {
    Wait,
    Call(Call),
    No,
}

fn named(name: Option<&str>, line: usize) -> Call {
    name.map_or(Call::Computed(line), |name| Call::Literal(name.to_owned(), line))
}

/// Settles what the tokens after a `require` (on `line`) make of it; `last` is whether there are no more.
fn decide(after: &[Token], line: usize, last: bool) -> Decision {
    match after {
        // require "name", require("name")
        [Token::Str(name), ..] | [Token::Open, Token::Str(name), Token::Close] => {
            Decision::Call(named(name.as_deref(), line))
        }
        [Token::Open] | [Token::Open, Token::Str(_)] if !last => Decision::Wait,
        // require(<anything else>)
        [Token::Open, ..] => Decision::Call(Call::Computed(line)),
        // `require` alone, as a value (`local r = require`)
        _ => Decision::No,
    }
}

/// Finds the calls as the tokens come and gives each to `sink`, keeping the last token's kind and up to three tokens
/// after a `require`: nothing else is held, and no list of calls is built.
struct Matcher<F: FnMut(Call)> {
    prev: Prev,
    pending: Option<(usize, Vec<Token>)>,
    sink: F,
}

impl<F: FnMut(Call)> Matcher<F> {
    fn settle(&mut self, last: bool) {
        let Some((line, after)) = &self.pending else { return };
        match decide(after, *line, last) {
            Decision::Wait => {}
            Decision::Call(call) => {
                (self.sink)(call);
                self.pending = None;
            }
            Decision::No => self.pending = None,
        }
    }

    fn feed(&mut self, token: &Token, line: usize) {
        if let Some((_, after)) = &mut self.pending {
            after.push(token.clone());
            self.settle(false);
        }
        if matches!(token, Token::Word(word) if word == "require") && self.prev == Prev::Other {
            // a `require` straight after an undecided one ends it
            self.settle(true);
            self.pending = Some((line, Vec::new()));
        }
        self.prev = match token {
            Token::Member => Prev::Member,
            Token::Word(word) if word == "function" || word == "local" => Prev::Define,
            _ => Prev::Other,
        };
    }
}

/// Gives `sink` each `require` call of the global in `src`, in order, as it is found. Nothing but the one token before a
/// `require` and the three after it is held, whatever the size of the file or the number of calls.
pub(crate) fn scan(src: &[u8], sink: impl FnMut(Call)) {
    let mut matcher = Matcher { prev: Prev::Other, pending: None, sink };
    tokens(src, &mut |token, line| matcher.feed(&token, line));
    matcher.settle(true);
}

/// The calls of `src` in a list; for tests, which want them all.
#[cfg(test)]
pub(crate) fn calls(src: &[u8]) -> Vec<Call> {
    let mut found = Vec::new();
    scan(src, |call| found.push(call));
    found
}
