// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mateus Rocha de Paula and the OxiGuitar contributors

//! The tokens as bars of beats, with their tags and properties. A bar is
//! read at a time, so a long song is never held twice.

use crate::Fault;
use crate::grammar::{self, Group, NUMBER, Owner, Param, QUOTED, Signatures, Times, WORD};
use crate::lexer::{Kind, Lexer, Token};

/// A bar, or the part of one between two sets of tags.
#[derive(Debug, Default)]
pub(crate) struct Bar {
    pub(crate) tags: Vec<Tag>,
    pub(crate) beats: Vec<Beat>,
    /// Ended by `|`.
    pub(crate) closed: bool,
}

#[derive(Debug)]
pub(crate) struct Tag {
    pub(crate) group: Group,
    pub(crate) word: Word,
    pub(crate) properties: Vec<Word>,
}

/// A tag or a property: a name and its arguments.
#[derive(Debug)]
pub(crate) struct Word {
    /// In lower case.
    pub(crate) name: String,
    pub(crate) at: usize,
    pub(crate) values: Vec<Value>,
}

/// An argument.
#[derive(Clone, Debug)]
pub(crate) struct Value {
    pub(crate) at: usize,
    pub(crate) what: What,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum What {
    Word(String),
    Quoted(String),
    Number(f64),
}

#[derive(Debug, Default)]
pub(crate) struct Beat {
    pub(crate) at: usize,
    /// `:8 {tu 3}`: the duration from here on, and its properties.
    pub(crate) lasting: Option<(Value, Vec<Word>)>,
    pub(crate) content: Content,
    pub(crate) duration: Option<Value>,
    pub(crate) properties: Vec<Word>,
    /// `*4`: how many times it is written.
    pub(crate) times: Option<Value>,
}

#[derive(Debug, Default)]
pub(crate) enum Content {
    /// Only a change of duration.
    #[default]
    Nothing,
    Rest,
    Notes(Vec<Note>),
}

#[derive(Debug)]
pub(crate) struct Note {
    pub(crate) value: Value,
    pub(crate) string: Option<Value>,
    pub(crate) properties: Vec<Word>,
}

#[derive(Debug)]
pub(crate) struct Parser<'a> {
    lexer: Lexer<'a>,
}

impl Word {
    /// Its number `index`, from 0.
    pub(crate) fn number(&self, index: usize) -> Result<f64, Fault> {
        match self.values.get(index) {
            Some(Value {
                what: What::Number(n),
                ..
            }) => Ok(*n),
            other => Err(self.expected(other, "a number")),
        }
    }

    /// Its text `index`, from 0.
    pub(crate) fn text(&self, index: usize) -> Result<&str, Fault> {
        match self.values.get(index) {
            Some(Value {
                what: What::Word(t) | What::Quoted(t),
                ..
            }) => Ok(t),
            other => Err(self.expected(other, "a text")),
        }
    }

    /// Where argument `index` is.
    pub(crate) fn place(&self, index: usize) -> usize {
        self.values.get(index).map_or(self.at, |v| v.at)
    }

    /// Its text `index` as one of `table`'s values.
    pub(crate) fn one_of<T: Copy>(&self, index: usize, table: &[(&str, T)]) -> Result<T, Fault> {
        let text = self.text(index)?;
        crate::names::value(table, text).ok_or_else(|| {
            let mut known: Vec<&str> = table.iter().map(|(name, _)| *name).collect();
            known.dedup();
            Fault::new(
                self.place(index),
                format!(
                    "\"{}\" doesn't take \"{text}\", only one of: {}",
                    self.name,
                    known.join(", ")
                ),
            )
        })
    }

    fn expected(&self, found: Option<&Value>, what: &str) -> Fault {
        Fault::new(
            found.map_or(self.at, |v| v.at),
            format!("\"{}\" needs {what} here", self.name),
        )
    }
}

impl<'a> Parser<'a> {
    pub(crate) fn new(text: &'a str) -> Parser<'a> {
        Parser {
            lexer: Lexer::new(text),
        }
    }

    /// The next bar; `None` at the end.
    pub(crate) fn bar(&mut self) -> Result<Option<Bar>, Fault> {
        if self.lexer.peek()?.is_none() {
            return Ok(None);
        }
        let mut bar = Bar::default();
        loop {
            match self.lexer.peek()?.map(|t| &t.kind) {
                // Older texts have a dot between the song's tags, its music
                // and its sync points.
                Some(Kind::Dot) => {
                    self.lexer.next()?;
                }
                Some(Kind::Tag(_)) => bar.tags.push(self.tag()?),
                _ => break,
            }
        }
        while !matches!(
            self.lexer.peek()?.map(|t| &t.kind),
            None | Some(Kind::Pipe | Kind::Dot | Kind::Tag(_))
        ) {
            bar.beats.push(self.beat()?);
        }
        bar.closed = self.lexer.take(&Kind::Pipe)?;
        Ok(Some(bar))
    }

    fn tag(&mut self) -> Result<Tag, Fault> {
        let Some(Token {
            kind: Kind::Tag(name),
            at,
        }) = self.lexer.next()?
        else {
            return Err(Fault::new(self.lexer.place(), "a tag is missing here"));
        };
        let Some((group, signatures)) = grammar::tag(&name) else {
            return Err(Fault::new(at, format!("there is no tag \"\\{name}\"")));
        };
        let owner = |name| Owner::Tag(name);
        // A chord's properties may also stand before its arguments.
        let mut properties = Vec::new();
        if name == "chord" {
            properties = self.properties(owner(&name))?;
        }
        let values = if signatures.is_empty() {
            Vec::new()
        } else {
            self.arguments(&name, at, signatures, false)?
        };
        if properties.is_empty() {
            properties = self.properties(owner(&name))?;
        }
        Ok(Tag {
            group,
            word: Word { name, at, values },
            properties,
        })
    }

    fn beat(&mut self) -> Result<Beat, Fault> {
        let mut beat = Beat {
            at: self.lexer.place(),
            ..Beat::default()
        };
        if self.lexer.take(&Kind::Colon)? {
            let value = self.number("a duration, such as :8")?;
            beat.lasting = Some((value, self.properties(Owner::Duration)?));
        }
        let single = match self.lexer.peek()?.map(|t| &t.kind) {
            Some(Kind::Ident(word)) if word == "r" => {
                self.lexer.next()?;
                beat.content = Content::Rest;
                false
            }
            Some(Kind::ParenOpen) => {
                let open = self.lexer.next()?.map_or(0, |t| t.at);
                let mut notes = Vec::new();
                while !self.lexer.take(&Kind::ParenClose)? {
                    if self.lexer.peek()?.is_none() {
                        return Err(Fault::new(open, "this parenthesis is never closed"));
                    }
                    notes.push(self.note()?);
                }
                beat.content = Content::Notes(notes);
                false
            }
            // A change of duration may stand alone before a tag or bar line.
            None | Some(Kind::Pipe | Kind::Dot | Kind::Tag(_) | Kind::Colon)
                if beat.lasting.is_some() =>
            {
                return Ok(beat);
            }
            _ => true,
        };
        if single {
            beat.content = Content::Notes(vec![self.note()?]);
        }
        if self.lexer.take(&Kind::Dot)? {
            match self.lexer.peek()?.map(|t| &t.kind) {
                // The dot before the sync points of an older text.
                None | Some(Kind::Tag(_)) => {}
                _ => beat.duration = Some(self.number("a duration after the dot")?),
            }
        }
        // Until alphaTab 1.7 the multiplier stood before the properties.
        beat.times = self.times()?;
        beat.properties = self.properties(Owner::Beat)?;
        if let Some(times) = self.times()? {
            beat.times = Some(times);
        }
        Ok(beat)
    }

    fn times(&mut self) -> Result<Option<Value>, Fault> {
        if !self.lexer.take(&Kind::Star)? {
            return Ok(None);
        }
        self.number("how many times, such as *4").map(Some)
    }

    fn number(&mut self, what: &str) -> Result<Value, Fault> {
        let place = self.lexer.place();
        match self.lexer.next()? {
            Some(Token {
                kind: Kind::Number(n),
                at,
            }) => Ok(Value {
                at,
                what: What::Number(n),
            }),
            other => Err(Fault::new(
                other.map_or(place, |t| t.at),
                format!("{what} should stand here"),
            )),
        }
    }

    fn note(&mut self) -> Result<Note, Fault> {
        let place = self.lexer.place();
        let token = self.lexer.next()?;
        let at = token.as_ref().map_or(place, |t| t.at);
        let what = token.and_then(|t| what(t.kind)).ok_or_else(|| {
            Fault::new(
                at,
                "a note should stand here, such as 3.2 (fret and string) or C4",
            )
        })?;
        let fretted = match &what {
            What::Number(_) => true,
            What::Word(w) | What::Quoted(w) => w == "x" || w == "-",
        };
        let value = Value { at, what };
        let separator = if fretted && self.lexer.take(&Kind::Dot)? {
            true
        } else {
            self.lexer.take(&Kind::At)?
        };
        let mut string = None;
        if separator {
            // The dot before the sync points of an older text again.
            if matches!(self.lexer.peek()?.map(|t| &t.kind), Some(Kind::Tag(_))) {
                return Ok(Note {
                    value,
                    string,
                    properties: Vec::new(),
                });
            }
            string = Some(self.number("the note's string")?);
        }
        Ok(Note {
            value,
            string,
            properties: self.properties(Owner::Note)?,
        })
    }

    /// The properties in braces, if any stand here.
    fn properties(&mut self, owner: Owner<'_>) -> Result<Vec<Word>, Fault> {
        let mut out = Vec::new();
        let open = self.lexer.place();
        if !self.lexer.take(&Kind::BraceOpen)? {
            return Ok(out);
        }
        loop {
            let place = self.lexer.place();
            match self.lexer.next()? {
                Some(Token {
                    kind: Kind::BraceClose,
                    ..
                }) => return Ok(out),
                Some(Token {
                    kind: Kind::Ident(name),
                    at,
                }) => {
                    let name = name.to_lowercase();
                    let signatures = grammar::property(owner, &name).ok_or_else(|| {
                        Fault::new(at, format!("there is no property \"{name}\" here"))
                    })?;
                    let values = self.arguments(&name, at, signatures, true)?;
                    out.push(Word { name, at, values });
                }
                Some(token) => {
                    return Err(Fault::new(token.at, "a property's name should stand here"));
                }
                None => {
                    let at = if place > open { open } else { place };
                    return Err(Fault::new(at, "this brace is never closed"));
                }
            }
        }
    }

    /// The arguments of `name`, in parentheses or not.
    fn arguments(
        &mut self,
        name: &str,
        at: usize,
        signatures: Signatures,
        property: bool,
    ) -> Result<Vec<Value>, Fault> {
        let mut matching = Matching::new(signatures);
        let mut values = Vec::new();
        let listed = matches!(self.lexer.peek()?.map(|t| &t.kind), Some(Kind::ParenOpen));
        if listed {
            values = self.list()?;
            for value in &values {
                matching.take(Some(&value.what), false);
            }
        } else {
            while matching.wants_more() {
                let next = self.lexer.peek()?.map(|t| t.kind.clone());
                let (value, list) = match next {
                    Some(Kind::ParenOpen) => (None, true),
                    Some(kind) => match what(kind) {
                        Some(value) => (Some(value), false),
                        None => break,
                    },
                    None => break,
                };
                let ends = property && matches!(value, Some(What::Word(_)));
                let Some(param) = matching.take(value.as_ref(), ends) else {
                    break;
                };
                if list {
                    values.extend(self.list()?);
                } else {
                    if param.float {
                        self.lexer.extend_to_float();
                    }
                    if let Some(token) = self.lexer.next()?
                        && let Some(what) = what(token.kind)
                    {
                        values.push(Value { at: token.at, what });
                    }
                }
            }
            if property
                && let Some(token) = self.lexer.peek()?
                && !matches!(token.kind, Kind::Ident(_) | Kind::BraceClose)
            {
                return Err(Fault::new(
                    token.at,
                    format!("\"{name}\" doesn't take this"),
                ));
            }
        }
        if !signatures.is_empty() && !matching.complete() {
            return Err(Fault::new(
                values.last().map_or(at, |v| v.at),
                format!("the arguments of \"{name}\" are missing or of the wrong kind"),
            ));
        }
        Ok(values)
    }

    /// The values in parentheses, numbers with their decimals.
    fn list(&mut self) -> Result<Vec<Value>, Fault> {
        let open = self.lexer.next()?.map_or(0, |t| t.at);
        let mut out = Vec::new();
        loop {
            self.lexer.peek()?;
            self.lexer.extend_to_float();
            match self.lexer.next()? {
                Some(Token {
                    kind: Kind::ParenClose,
                    ..
                }) => return Ok(out),
                Some(Token { kind, at }) => match what(kind) {
                    Some(what) => out.push(Value { at, what }),
                    None => {
                        return Err(Fault::new(at, "only texts and numbers can stand here"));
                    }
                },
                None => return Err(Fault::new(open, "this parenthesis is never closed")),
            }
        }
    }
}

fn what(kind: Kind) -> Option<What> {
    match kind {
        Kind::Ident(word) => Some(What::Word(word)),
        Kind::Text(text) => Some(What::Quoted(text)),
        Kind::Number(n) => Some(What::Number(n)),
        _ => None,
    }
}

/// The signatures the arguments so far may still be of, each with the
/// parameter it has come to.
struct Matching {
    open: Vec<(&'static [Param], bool, usize)>,
}

impl Matching {
    fn new(signatures: Signatures) -> Matching {
        Matching {
            open: signatures.iter().map(|s| (s.params, s.strict, 0)).collect(),
        }
    }

    /// Whether another argument could belong: until the only signature left
    /// is full.
    fn wants_more(&self) -> bool {
        match &self.open[..] {
            [] => false,
            [(params, _, at)] => *at < params.len(),
            _ => true,
        }
    }

    /// The parameter that takes `value` (`None` for a list in parentheses)
    /// in the first signature with one; signatures without are left behind.
    /// `None`, and nothing changes, when no signature takes it. `ends` says
    /// that the value may as well be what comes after the arguments.
    fn take(&mut self, value: Option<&What>, ends: bool) -> Option<Param> {
        let mut taken = None;
        let next: Vec<_> = self
            .open
            .iter()
            .filter_map(|&(params, strict, from)| {
                let place = (from..params.len())
                    .take_while(|&i| i == from || params[i - 1].times != Times::Once)
                    .find(|&i| takes(&params[i], value))
                    .filter(|_| !strict || from == 0);
                match place {
                    Some(i) => {
                        taken = taken.or(Some(params[i]));
                        let stays = params[i].times == Times::Many;
                        Some((params, strict, i + usize::from(!stays)))
                    }
                    None => (ends && from == params.len()).then_some((params, strict, from)),
                }
            })
            .collect();
        if taken.is_some() {
            self.open = next;
        }
        taken
    }

    /// Whether the arguments are all there.
    fn complete(&self) -> bool {
        self.open
            .iter()
            .any(|(params, _, at)| params[*at..].iter().all(|p| p.times != Times::Once))
    }
}

fn takes(param: &Param, value: Option<&What>) -> bool {
    let kind = |k| param.kinds & k != 0;
    match value {
        None => param.times == Times::Many,
        Some(What::Number(_)) => kind(NUMBER),
        Some(What::Word(w)) => kind(WORD) && param.takes_word(w, false),
        Some(What::Quoted(w)) => kind(QUOTED) && param.takes_word(w, true),
    }
}
