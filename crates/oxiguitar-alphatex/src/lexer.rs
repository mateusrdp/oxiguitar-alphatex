// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mateus Rocha de Paula and the OxiGuitar contributors

//! The text as tokens. Numbers are whole ones here: `3.3.4` is a fret, a
//! string and a duration, so only the grammar knows where `3.5` is one
//! number, and asks for it ([`Lexer::extend_to_float`]).

use crate::Fault;

/// A token and where it is in the text, in bytes.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Token {
    pub(crate) kind: Kind,
    pub(crate) at: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Kind {
    Dot,
    Colon,
    Pipe,
    Star,
    At,
    ParenOpen,
    ParenClose,
    BraceOpen,
    BraceClose,
    /// `\title`, without the backslash and in lower case.
    Tag(String),
    Ident(String),
    Text(String),
    Number(f64),
}

/// Reads the tokens one by one, looking one ahead.
#[derive(Debug)]
pub(crate) struct Lexer<'a> {
    text: &'a str,
    /// The byte after the token looked at.
    at: usize,
    peeked: Option<Option<Token>>,
}

impl<'a> Lexer<'a> {
    pub(crate) fn new(text: &'a str) -> Lexer<'a> {
        Lexer {
            text,
            at: 0,
            peeked: None,
        }
    }

    /// The next token, which stays the next one; `None` at the end.
    pub(crate) fn peek(&mut self) -> Result<Option<&Token>, Fault> {
        if self.peeked.is_none() {
            self.peeked = Some(self.token()?);
        }
        Ok(self.peeked.as_ref().and_then(Option::as_ref))
    }

    /// Takes the next token.
    pub(crate) fn next(&mut self) -> Result<Option<Token>, Fault> {
        match self.peeked.take() {
            Some(token) => Ok(token),
            None => self.token(),
        }
    }

    /// Whether the next token is `kind`, which is then taken.
    pub(crate) fn take(&mut self, kind: &Kind) -> Result<bool, Fault> {
        let found = self.peek()?.is_some_and(|t| t.kind == *kind);
        if found {
            self.peeked = None;
        }
        Ok(found)
    }

    /// Where the next token starts, or the text ends.
    pub(crate) fn place(&mut self) -> usize {
        match &self.peeked {
            Some(Some(token)) => token.at,
            _ => self.at,
        }
    }

    /// Joins the decimals after the number looked at to it, if there are
    /// any: `1.5`, but not `1.5a`.
    pub(crate) fn extend_to_float(&mut self) {
        let Some(Some(Token {
            kind: Kind::Number(value),
            at,
        })) = &mut self.peeked
        else {
            return;
        };
        let rest = &self.text[self.at..];
        let Some(decimals) = rest.strip_prefix('.') else {
            return;
        };
        let digits = decimals.bytes().take_while(u8::is_ascii_digit).count();
        if digits == 0 || decimals[digits..].starts_with(is_ident) {
            return;
        }
        let end = self.at + 1 + digits;
        if let Ok(float) = self.text[*at..end].parse() {
            *value = float;
            self.at = end;
        }
    }

    fn char(&self) -> Option<char> {
        self.text[self.at..].chars().next()
    }

    fn token(&mut self) -> Result<Option<Token>, Fault> {
        while let Some(c) = self.char() {
            let at = self.at;
            let single = match c {
                '.' => Kind::Dot,
                ':' => Kind::Colon,
                '|' => Kind::Pipe,
                '*' => Kind::Star,
                '@' => Kind::At,
                '(' => Kind::ParenOpen,
                ')' => Kind::ParenClose,
                '{' => Kind::BraceOpen,
                '}' => Kind::BraceClose,
                '\\' => {
                    // Two backslashes, as in text copied from a program.
                    self.at += 1 + usize::from(self.text[at + 1..].starts_with('\\'));
                    let tag = self.ident().to_lowercase();
                    if tag.is_empty() {
                        return Err(Fault::new(at, "a backslash needs a tag's name after it"));
                    }
                    let kind = Kind::Tag(tag);
                    return Ok(Some(Token { kind, at }));
                }
                '"' | '\'' => {
                    let kind = Kind::Text(self.string(c)?);
                    return Ok(Some(Token { kind, at }));
                }
                '/' => {
                    self.comment()?;
                    continue;
                }
                c if is_ident(c) => {
                    let word = self.ident();
                    let digits = word.strip_prefix('-').unwrap_or(word);
                    let number = digits.bytes().all(|b| b.is_ascii_digit());
                    let kind = match word.parse() {
                        Ok(value) if number && !digits.is_empty() => Kind::Number(value),
                        _ => Kind::Ident(word.to_owned()),
                    };
                    return Ok(Some(Token { kind, at }));
                }
                // Spaces, and control characters nobody can see.
                _ => {
                    self.at += c.len_utf8();
                    continue;
                }
            };
            self.at += 1;
            return Ok(Some(Token { kind: single, at }));
        }
        Ok(None)
    }

    fn ident(&mut self) -> &'a str {
        let rest = &self.text[self.at..];
        let word = &rest[..rest.find(|c| !is_ident(c)).unwrap_or(rest.len())];
        self.at += word.len();
        word
    }

    fn comment(&mut self) -> Result<(), Fault> {
        let rest = &self.text[self.at..];
        let length = if rest.starts_with("//") {
            rest.find('\n')
        } else if let Some(inside) = rest.strip_prefix("/*") {
            inside.find("*/").map(|i| i + 4)
        } else {
            return Err(Fault::new(
                self.at,
                "a comment starts with \"//\" or \"/*\"",
            ));
        };
        self.at += length.unwrap_or(rest.len());
        Ok(())
    }

    fn string(&mut self, quote: char) -> Result<String, Fault> {
        let start = self.at;
        self.at += 1;
        let mut out = String::new();
        // The first half of a character written as two \uXXXX.
        let mut half: Option<u16> = None;
        while let Some(c) = self.char() {
            let at = self.at;
            self.at += c.len_utf8();
            if c == quote {
                return Ok(out);
            }
            if c != '\\' {
                half = None;
                out.extend((c != '\0').then_some(c));
                continue;
            }
            let escape = self.char();
            self.at += escape.map_or(0, char::len_utf8);
            match escape {
                Some('n' | 'N') => out.push('\n'),
                Some('r' | 'R') => out.push('\r'),
                Some('t' | 'T') => out.push('\t'),
                Some(e) if e == quote || e == '\\' => out.push(e),
                Some('u') => {
                    let unit = self
                        .text
                        .get(self.at..self.at + 4)
                        .and_then(|hex| u16::from_str_radix(hex, 16).ok())
                        .ok_or_else(|| {
                            Fault::new(at, "\\u needs four hexadecimal digits after it")
                        })?;
                    self.at += 4;
                    let units = half.take().into_iter().chain([unit]);
                    match char::decode_utf16(units).next() {
                        Some(Ok(c)) => out.push(c),
                        _ => half = Some(unit),
                    }
                    continue;
                }
                _ => {
                    return Err(Fault::new(
                        at,
                        "an unknown escape: write \\\\ for a backslash, or \\n, \\r, \\t or \\uXXXX",
                    ));
                }
            }
            half = None;
        }
        Err(Fault::new(start, "a text without its closing quote"))
    }
}

/// Whether names and numbers may hold `c`: everything but what has a
/// meaning of its own. Percussion and pitches rely on it (`C#4`, `r`, `-`).
fn is_ident(c: char) -> bool {
    !matches!(
        c,
        '/' | '"'
            | '\''
            | '.'
            | ':'
            | '('
            | ')'
            | '{'
            | '}'
            | '|'
            | '*'
            | '@'
            | '\\'
            | '\t'
            | '\n'
            | '\x0b'
            | '\r'
            | ' '
            | '\0'
            | '\u{feff}'
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(text: &str) -> Vec<Kind> {
        let mut lexer = Lexer::new(text);
        std::iter::from_fn(|| lexer.next().unwrap())
            .map(|t| t.kind)
            .collect()
    }

    fn number(n: f64) -> Kind {
        Kind::Number(n)
    }

    #[test]
    fn notes_are_numbers_and_dots() {
        assert_eq!(
            kinds("3.3.4 -.2 :-2 x C#4"),
            [
                number(3.0),
                Kind::Dot,
                number(3.0),
                Kind::Dot,
                number(4.0),
                Kind::Ident("-".into()),
                Kind::Dot,
                number(2.0),
                Kind::Colon,
                number(-2.0),
                Kind::Ident("x".into()),
                Kind::Ident("C#4".into()),
            ]
        );
        assert_eq!(kinds("8va"), [Kind::Ident("8va".into())]);
    }

    #[test]
    fn comments_and_tags() {
        assert_eq!(
            kinds("// one\n\\Title /* two */ \\\\ts // three"),
            [Kind::Tag("title".into()), Kind::Tag("ts".into())]
        );
        assert!(Lexer::new("/ x").next().is_err());
        assert!(Lexer::new("\\ x").next().is_err());
    }

    #[test]
    fn texts_and_their_escapes() {
        assert_eq!(
            kinds(r#""a \"b\" \\ \n" 'it"s' "\u00e9\ud83d\ude00""#),
            [
                Kind::Text("a \"b\" \\ \n".into()),
                Kind::Text("it\"s".into()),
                Kind::Text("\u{e9}\u{1f600}".into()),
            ]
        );
        for wrong in ["\"open", r#""\q""#, r#""\u12""#, "\"\\"] {
            assert!(Lexer::new(wrong).next().is_err(), "{wrong}");
        }
    }

    #[test]
    fn decimals_are_joined_when_asked() {
        let float = |text| {
            let mut lexer = Lexer::new(text);
            lexer.peek().unwrap();
            lexer.extend_to_float();
            lexer.next().unwrap().unwrap().kind
        };
        assert_eq!(float("1.25 "), number(1.25));
        assert_eq!(float("-1.5"), number(-1.5));
        assert_eq!(float("1.5a"), number(1.0));
        assert_eq!(float("1. 5"), number(1.0));
    }
}
