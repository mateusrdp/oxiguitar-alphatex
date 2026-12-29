// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mateus Rocha de Paula and the OxiGuitar contributors

//! Some bars of a song as a song of their own, to be written into a note or
//! sent to someone: what held where they start holds from their first beat.

use std::ops::RangeInclusive;

use oxiguitar_model::{Bar, Color, LyricLine, NotePlace, Score, Staff, Track};

use crate::lyrics;
use crate::read::repeated;

/// Bars `bars` of tracks `tracks`, both counted from 0; what lies past the
/// song's end is left out. The header stays behind, since a title belongs to
/// the whole song, and so does what alphaTex can't say and nobody misses in a
/// few bars: how long the neck is, the colours of sections, a tablature of
/// drums.
pub fn excerpt(score: &Score, tracks: RangeInclusive<usize>, bars: RangeInclusive<usize>) -> Score {
    let from = *bars.start();
    let mut masters = part(&score.master_bars, &bars).to_vec();
    for marker in masters.iter_mut().filter_map(|m| m.marker.as_mut()) {
        marker.color = Color::default();
    }
    let tempo = tempo_before(score, from);
    Score {
        initial_tempo: tempo,
        tempo_label: if from == 0 {
            score.tempo_label.clone()
        } else {
            String::new()
        },
        tracks: part(&score.tracks, &tracks)
            .iter()
            .map(|t| track(t, &bars))
            .collect(),
        master_bars: masters,
        ..Score::default()
    }
}

/// The part of `all` in `range` that is there.
fn part<'a, T>(all: &'a [T], range: &RangeInclusive<usize>) -> &'a [T] {
    let end = range.end().saturating_add(1).min(all.len());
    all.get(*range.start()..end).unwrap_or_default()
}

/// The tempo a bar starts at.
fn tempo_before(score: &Score, bar: usize) -> f64 {
    let before = score.master_bars.iter().take(bar);
    let last = before.flat_map(|m| &m.tempo_changes).last();
    last.map_or(score.initial_tempo, |c| c.bpm)
}

fn track(track: &Track, bars: &RangeInclusive<usize>) -> Track {
    let staff = |s: &Staff| Staff {
        tuning: s.tuning.clone(),
        bars: part(&s.bars, bars).to_vec(),
        fret_count: Staff::default().fret_count,
        show_tablature: s.show_tablature && !track.instrument.percussion,
        ..*s
    };
    let mut out = Track {
        name: track.name.clone(),
        short_name: track.short_name.clone(),
        color: track.color,
        instrument: track.instrument,
        mix: track.mix,
        staves: track.staves.iter().map(staff).collect(),
        chords: track.chords.clone(),
        ..Track::default()
    };
    for staff in &mut out.staves {
        for (i, bar) in staff.bars.iter_mut().enumerate().take(2) {
            if repeated(bar.simile, i).is_none() {
                // It repeated bars that stayed behind; it holds their music.
                bar.simile = None;
            }
        }
        strike_first_notes(&mut staff.bars);
    }
    if let Some(staff) = track.staves.first() {
        for line in &track.lyrics {
            let text = lyrics::part(&line.text, line.start_bar, bars, staff);
            let start_bar = line.start_bar.saturating_sub(*bars.start());
            if !text.is_empty() {
                out.lyrics.push(LyricLine { start_bar, text });
            }
        }
    }
    keep_used_chords(&mut out);
    out
}

/// A note tied to one that stayed behind is struck.
fn strike_first_notes(bars: &mut [Bar]) {
    for voice in 0..bars.iter().map(|b| b.voices.len()).max().unwrap_or(0) {
        let mut sounded: Vec<NotePlace> = Vec::new();
        let same = |a: &NotePlace, b: &NotePlace| match (a, b) {
            (NotePlace::Fretted { string: a, .. }, NotePlace::Fretted { string: b, .. }) => a == b,
            _ => a == b,
        };
        let beats = bars
            .iter_mut()
            .filter_map(|b| b.voices.get_mut(voice))
            .flat_map(|v| &mut v.beats);
        for note in beats.flat_map(|b| &mut b.notes) {
            if !sounded.iter().any(|p| same(p, &note.place)) {
                note.tie = false;
                sounded.push(note.place);
            }
        }
    }
}

fn keep_used_chords(track: &mut Track) {
    let mut kept: Vec<usize> = Vec::new();
    let beats = track
        .staves
        .iter_mut()
        .flat_map(|s| &mut s.bars)
        .flat_map(|b| &mut b.voices)
        .flat_map(|v| &mut v.beats);
    for chord in beats.filter_map(|b| b.chord.as_mut()) {
        let at = kept.iter().position(|c| c == chord).unwrap_or_else(|| {
            kept.push(*chord);
            kept.len() - 1
        });
        *chord = at;
    }
    track.chords = kept
        .iter()
        .map(|c| track.chords.get(*c).cloned().unwrap_or_default())
        .collect();
}
