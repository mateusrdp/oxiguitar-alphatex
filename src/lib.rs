// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mateus Rocha de Paula and the OxiGuitar contributors

//! The alphaTex plugin (`alphatex.oxp`, id `oxiguitar.alphatex`): reads and
//! writes alphaTab's text format (`.atex`, `.alphatex`), and copies bars to
//! the clipboard as alphaTex ("Copy as alphaTex", on the page's right-click
//! menu).
//!
//! The language is the [`oxiguitar_alphatex`] library's; this crate carries
//! it across the plugin interface. The host recognises the files from the
//! signatures in `manifest.json` (a tag, a comment or a duration at the
//! start), without loading the plugin. Design and decisions:
//! `docs/design.md`.

use std::ops::RangeInclusive;

use oxiguitar_alphatex::Entry;
use oxiguitar_model::{Score, wire};
use oxiguitar_plugin::{
    Error, ErrorKind, FormatReader, FormatWriter, Host, Level, LogEntry, Plugin, Read, Selection,
    Tool, Written, score,
};

/// The id of alphaTex files in `manifest.json`.
pub const ALPHATEX: &str = "alphatex";

/// The id of "Copy as alphaTex" in `manifest.json`.
pub const COPY: &str = "copy";

/// Reads alphaTex into OxiGuitar's score and its import log.
pub fn read(data: &[u8]) -> Result<Read, Error> {
    let (score, log) = read_score(data)?;
    Ok(Read {
        score: wire::to_wire(&score),
        log,
    })
}

/// Reads alphaTex into OxiGuitar's own score, with its import log: what
/// [`read`] sends, before it crosses the plugin interface.
pub fn read_score(data: &[u8]) -> Result<(Score, Vec<LogEntry>), Error> {
    // alphaTex is UTF-8. Bytes that aren't cost their characters, not the
    // whole song.
    let text = String::from_utf8_lossy(data);
    let imported = oxiguitar_alphatex::read(&text).map_err(|e| Error {
        // In a text with replaced characters it is another byte's place.
        offset: matches!(text, std::borrow::Cow::Borrowed(_)).then_some(e.offset as u64),
        ..invalid(e.to_string())
    })?;
    imported.score.check_structure().map_err(invalid)?;
    let mut log = entries(imported.log);
    if let std::borrow::Cow::Owned(_) = text {
        log.push(LogEntry {
            level: Level::Warning,
            message: "the file isn't UTF-8 throughout: some characters are lost".to_owned(),
            place: "the file's text".to_owned(),
            count: 1,
        });
    }
    Ok((imported.score, log))
}

/// Writes `score` as alphaTex, with what the text can't hold.
pub fn write(score: &score::Score) -> Result<Written, Error> {
    let score = wire::from_wire(score.clone()).map_err(invalid)?;
    let (data, losses) = write_score(&score);
    Ok(Written { data, losses })
}

/// Writes OxiGuitar's own score as alphaTex, with what the text can't hold:
/// what [`write()`] does once the score has crossed the plugin interface.
pub fn write_score(score: &Score) -> (Vec<u8>, Vec<LogEntry>) {
    let written = oxiguitar_alphatex::write(score);
    (written.text.into_bytes(), entries(written.losses))
}

/// What "Copy as alphaTex" copies: whole bars, since alphaTex starts with
/// one. A caret is its bar, and beats the bars they are in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bars {
    /// The tracks, from 0.
    pub tracks: RangeInclusive<usize>,
    /// The bars, from 0.
    pub bars: RangeInclusive<usize>,
}

impl Bars {
    /// The bars of a selection.
    pub fn of(selection: &Selection) -> Bars {
        let range = |a: u32, b: u32| a.min(b) as usize..=a.max(b) as usize;
        match *selection {
            Selection::Caret { track, bar, .. } => Bars {
                tracks: range(track, track),
                bars: range(bar, bar),
            },
            Selection::Beats {
                track, from, to, ..
            } => Bars {
                tracks: range(track, track),
                bars: range(from.bar, to.bar),
            },
            Selection::Bars {
                first_track,
                last_track,
                first_bar,
                last_bar,
            } => Bars {
                tracks: range(first_track, last_track),
                bars: range(first_bar, last_bar),
            },
        }
    }

    /// These bars of `score` as alphaTex.
    pub fn text(&self, score: &Score) -> oxiguitar_alphatex::Written {
        let part = oxiguitar_alphatex::excerpt(score, self.tracks.clone(), self.bars.clone());
        oxiguitar_alphatex::write(&part)
    }

    /// "bar 3" or "bars 3 to 5".
    fn name(&self) -> String {
        let (first, last) = (self.bars.start() + 1, self.bars.end() + 1);
        if first == last {
            format!("bar {first}")
        } else {
            format!("bars {first} to {last}")
        }
    }
}

/// What the footer says once `bars` are copied, after the tool's name: which,
/// and what stayed out.
pub fn copied(bars: &Bars, losses: &[Entry]) -> String {
    let mut out = format!("Copied {}.", bars.name());
    let lost: Vec<&str> = losses
        .iter()
        .filter(|e| e.lost)
        .map(|e| e.message.as_str())
        .collect();
    if !lost.is_empty() {
        out.push_str(&format!(" Not everything fits: {}.", lost.join("; ")));
    }
    out
}

fn entries(log: Vec<Entry>) -> Vec<LogEntry> {
    log.into_iter()
        .map(|e| LogEntry {
            level: if e.lost { Level::Warning } else { Level::Info },
            message: e.message,
            place: e.place,
            count: e.count,
        })
        .collect()
}

/// A score or text that can't be used, as the interface carries it.
fn invalid(message: String) -> Error {
    Error {
        kind: ErrorKind::Invalid,
        message,
        offset: None,
        context: String::new(),
    }
}

/// The plugin.
#[derive(Debug)]
pub struct AlphaTex {
    host: Host,
}

impl Plugin for AlphaTex {
    fn start(host: Host) -> Result<AlphaTex, Error> {
        Ok(AlphaTex { host })
    }

    fn reader(&self, format: &str) -> Option<&dyn FormatReader> {
        (format == ALPHATEX).then_some(self as &dyn FormatReader)
    }

    fn writer(&self, format: &str) -> Option<&dyn FormatWriter> {
        (format == ALPHATEX).then_some(self as &dyn FormatWriter)
    }

    fn tool(&self, tool: &str) -> Option<&dyn Tool> {
        (tool == COPY).then_some(self as &dyn Tool)
    }
}

impl FormatReader for AlphaTex {
    fn read(&self, data: &[u8]) -> Result<Read, Error> {
        read(data)
    }
}

impl FormatWriter for AlphaTex {
    fn write(&self, score: &score::Score) -> Result<Written, Error> {
        write(score)
    }
}

impl Tool for AlphaTex {
    fn run(&self, _options: Option<&serde_json::Value>) -> Result<String, Error> {
        let (Some(selection), Some((_, score))) = (self.host.selection()?, self.host.score()?)
        else {
            return Ok("Open a score first, then select the bars to copy.".to_owned());
        };
        let score = wire::from_wire(score).map_err(invalid)?;
        let bars = Bars::of(&selection);
        let written = bars.text(&score);
        self.host.copy(&written.text)?;
        Ok(copied(&bars, &written.losses))
    }
}

oxiguitar_plugin::export_plugin!(AlphaTex);
