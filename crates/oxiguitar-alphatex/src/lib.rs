// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mateus Rocha de Paula and the OxiGuitar contributors

//! alphaTex, the text format for guitar tablature and scores that alphaTab
//! defines: [`read()`] makes OxiGuitar's score of it and [`write()`] the
//! reverse, for a whole song or for some of its bars ([`excerpt()`]).
//!
//! The language and what it means are alphaTab's (Daniel Kuschny and
//! contributors, <https://alphatab.net/docs/alphatex/introduction>); this is
//! our own implementation of it, following alphaTab's importer wherever its
//! documentation leaves a question open. `lexer` makes tokens of the text,
//! `parser` bars of the tokens with the help of `grammar` (which arguments
//! each word takes), `read` a score of the bars. Design and decisions:
//! `docs/design.md`.
//!
//! It depends on the score model only, so that other programs than the
//! plugin can have it (the Obsidian plugin compiles it to WebAssembly).

mod drums;
mod excerpt;
mod grammar;
mod lexer;
mod log;
mod lyrics;
mod names;
mod parser;
mod read;
mod write;

use std::fmt;

use oxiguitar_model::Score;

pub use excerpt::excerpt;
pub use grammar::tags;
pub use log::Entry;

/// A score read from alphaTex.
#[derive(Clone, Debug, PartialEq)]
pub struct Imported {
    /// The score.
    pub score: Score,
    /// What the text says that the score can't hold.
    pub log: Vec<Entry>,
}

/// A score written as alphaTex.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Written {
    /// The text.
    pub text: String,
    /// What the score holds that alphaTex can't.
    pub losses: Vec<Entry>,
}

/// Why a text can't be read, and where.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadError {
    /// What is wrong, as a sentence without its place.
    pub message: String,
    /// The line, from 1.
    pub line: usize,
    /// The character in the line, from 1.
    pub column: usize,
    /// The byte in the text, from 0.
    pub offset: usize,
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "line {}, column {}: {}",
            self.line, self.column, self.message
        )
    }
}

impl std::error::Error for ReadError {}

/// Reads alphaTex into a score.
pub fn read(text: &str) -> Result<Imported, ReadError> {
    read::score(text).map_err(|fault| {
        let before = text.get(..fault.at).unwrap_or(text);
        let line = before.rfind('\n').map_or(0, |i| i + 1);
        ReadError {
            message: fault.message,
            line: before.matches('\n').count() + 1,
            column: before[line..].chars().count() + 1,
            offset: before.len(),
        }
    })
}

/// Writes a score as alphaTex.
pub fn write(score: &Score) -> Written {
    write::text(score)
}

/// Something wrong at a byte of the text.
#[derive(Clone, Debug)]
struct Fault {
    at: usize,
    message: String,
}

impl Fault {
    fn new(at: usize, message: impl Into<String>) -> Fault {
        Fault {
            at,
            message: message.into(),
        }
    }
}
