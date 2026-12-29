// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mateus Rocha de Paula and the OxiGuitar contributors

//! The test corpus (`tests/support/corpus.rs`: `OXIGUITAR_CORPUS`, or
//! `corpus/files/`; never committed): every alphaTex file in it, recognised
//! by its first characters, reads into a score that holds together and
//! crosses the plugin interface unchanged; written back it settles, and any
//! of its bars copied alone reads too. A text with a mistake in it is
//! refused with its place, and any other file left alone. `cargo test --test
//! corpus -- --nocapture`; with no corpus it checks nothing (unless
//! `OXIGUITAR_CORPUS_REQUIRED` is set).

#[path = "support/corpus.rs"]
mod corpus;

use std::path::Path;

use corpus::Outcome;
use oxiguitar_alphatex_plugin::{Bars, read, read_score, write_score};
use oxiguitar_model::{Score, wire};
use oxiguitar_plugin::api::manifest::Manifest;
use oxiguitar_plugin::api::signature::Sniff;

fn is_alphatex(data: &[u8]) -> bool {
    let manifest: Manifest = serde_json::from_str(include_str!("../manifest.json")).unwrap();
    let sniff = Sniff::new(data);
    manifest.formats[0]
        .signatures
        .iter()
        .any(|s| s.matches(&sniff))
}

fn reads(data: &[u8]) -> Result<Outcome, String> {
    if !is_alphatex(data) {
        return Ok(Outcome::NotTaken);
    }
    let score = match read_score(data) {
        Ok((score, _)) => score,
        // People keep texts that alphaTab refuses too; the place helps.
        Err(e) if e.message.starts_with("line ") => return Ok(Outcome::Passed),
        Err(e) => return Err(e.message),
    };
    let crossed = wire::from_wire(read(data).map_err(|e| e.message)?.score)?;
    if crossed != score {
        return Err("the score changes crossing the plugin interface".into());
    }
    let trip = |s: &Score| {
        let (score, _) = read_score(&write_score(s).0)
            .map_err(|e| format!("written, it doesn't read back: {}", e.message))?;
        Ok::<_, String>(score)
    };
    let first = trip(&score)?;
    if trip(&first)? != first {
        return Err("written twice, it doesn't settle".into());
    }
    let last = score.master_bars.len().saturating_sub(1);
    for bar in [0, last / 2, last] {
        let bars = Bars {
            tracks: 0..=usize::MAX,
            bars: bar..=last.min(bar + 3),
        };
        read_score(bars.text(&score).text.as_bytes())
            .map_err(|e| format!("copied from bar {}: {}", bar + 1, e.message))?;
    }
    Ok(Outcome::Passed)
}

#[test]
fn every_corpus_alphatex_file_reads() {
    let fallback = Path::new(env!("CARGO_MANIFEST_DIR")).join("corpus/files");
    corpus::check("alphatex read", &fallback, |_, data| reads(data));
}

/// The picking itself: what it takes and what it leaves.
#[test]
fn alphatex_files_are_recognised_by_their_contents() {
    for own in [
        &include_bytes!("../fixtures/twinkle.atex")[..],
        include_bytes!("../fixtures/two-guitars.atex"),
    ] {
        assert!(matches!(reads(own), Ok(Outcome::Passed)));
    }
    assert!(!is_alphatex(b"\x18FICHIER GUITAR PRO v3.00"));
    assert!(!is_alphatex(b""));
}
