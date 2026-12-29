// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mateus Rocha de Paula and the OxiGuitar contributors

//! "Copy as alphaTex": which bars a selection means, and that they stand on
//! their own.

use oxiguitar_alphatex::{excerpt, read};
use oxiguitar_alphatex_plugin::{AlphaTex, Bars, COPY, copied};
use oxiguitar_model::{NotePlace, Score, TimeSignature};
use oxiguitar_plugin::{Host, Plugin, Position, Selection};

fn song() -> Score {
    read(include_str!("../fixtures/two-guitars.atex"))
        .unwrap()
        .score
}

fn bars(tracks: (usize, usize), bars: (usize, usize)) -> Bars {
    Bars {
        tracks: tracks.0..=tracks.1,
        bars: bars.0..=bars.1,
    }
}

#[test]
fn a_selection_is_whole_bars() {
    let caret = Selection::Caret {
        track: 1,
        staff: 0,
        voice: 0,
        bar: 3,
        beat: 2,
        string: 0,
    };
    assert_eq!(Bars::of(&caret), bars((1, 1), (3, 3)));
    let beats = Selection::Beats {
        track: 0,
        staff: 0,
        voice: 0,
        from: Position { bar: 1, beat: 3 },
        to: Position { bar: 2, beat: 0 },
    };
    assert_eq!(Bars::of(&beats), bars((0, 0), (1, 2)));
    let whole = Selection::Bars {
        first_track: 0,
        last_track: 2,
        first_bar: 2,
        last_bar: 4,
    };
    assert_eq!(Bars::of(&whole), bars((0, 2), (2, 4)));
}

#[test]
fn the_copied_bars_read_back_alone() {
    let song = song();
    let written = bars((0, 1), (3, 4)).text(&song);
    assert_eq!(written.losses, []);
    let copy = read(&written.text).unwrap().score;
    assert_eq!((copy.tracks.len(), copy.master_bars.len()), (2, 2));
    // What held there holds from the first bar: its tempo, time and key.
    assert_eq!(copy.initial_tempo, 96.0);
    let first = &copy.master_bars[0];
    assert_eq!(first.time_signature, song.master_bars[3].time_signature);
    assert_eq!(first.key_signature, song.master_bars[3].key_signature);
    assert_eq!(copy.master_bars[1].time_signature, TimeSignature::COMMON);
    let track = &song.tracks[0];
    assert_eq!(copy.tracks[0].name, track.name);
    assert_eq!(copy.tracks[0].staves[0].tuning, track.staves[0].tuning);
    assert_eq!(copy.tracks[0].staves[0].capo, 2);
    for (a, b) in copy.tracks[0].staves[0]
        .bars
        .iter()
        .zip(&track.staves[0].bars[3..])
    {
        let notes = |bar: &oxiguitar_model::Bar| -> Vec<_> {
            let beats = bar.voices[0].beats.iter();
            beats
                .map(|b| {
                    (
                        b.duration.clone(),
                        b.notes.iter().map(|n| n.place).collect::<Vec<_>>(),
                    )
                })
                .collect()
        };
        assert_eq!(notes(a), notes(b));
    }
    assert_eq!(copy.info.title, "", "a title belongs to the whole song");
}

#[test]
fn a_tie_to_a_note_left_behind_is_struck() {
    let song = read("3.3.1 | -.3.2 -.3.2 | \\simile simple |")
        .unwrap()
        .score;
    let part = excerpt(&song, 0..=0, 1..=1);
    let beats = &part.tracks[0].staves[0].bars[0].voices[0].beats;
    let ties: Vec<_> = beats.iter().map(|b| b.notes[0].tie).collect();
    assert_eq!(ties, [false, true]);
    assert_eq!(
        beats[0].notes[0].place,
        NotePlace::Fretted { string: 3, fret: 3 }
    );
    // A bar that repeats one left behind has its music instead of the sign.
    let part = excerpt(&song, 0..=0, 2..=2);
    let bar = &part.tracks[0].staves[0].bars[0];
    assert_eq!(bar.simile, None);
    assert_eq!(bar.voices[0].beats.len(), 2);
}

#[test]
fn only_the_words_and_chords_of_those_bars() {
    let song = read(include_str!("../fixtures/twinkle.atex"))
        .unwrap()
        .score;
    let part = excerpt(&song, 0..=0, 1..=1);
    let track = &part.tracks[0];
    assert_eq!(track.lyrics[0].text, "lit-tle star,");
    let names: Vec<_> = track.chords.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["F", "C"]);
    let beats = &track.staves[0].bars[0].voices[0].beats;
    assert_eq!((beats[0].chord, beats[2].chord), (Some(0), Some(1)));
}

#[test]
fn bars_past_the_end_are_left_out() {
    let song = song();
    let part = excerpt(&song, 1..=99, 4..=usize::MAX);
    assert_eq!((part.tracks.len(), part.master_bars.len()), (2, 1));
    part.check_structure().unwrap();
    excerpt(&song, 50..=60, 70..=80).check_structure().unwrap();
}

#[test]
fn the_footer_says_what_was_copied() {
    assert_eq!(copied(&bars((0, 0), (2, 2)), &[]), "Copied bar 3.");
    let lost = oxiguitar_alphatex::Entry {
        lost: true,
        message: "colours of bars are left out".to_owned(),
        place: String::new(),
        count: 1,
    };
    assert_eq!(
        copied(&bars((0, 0), (2, 4)), &[lost]),
        "Copied bars 3 to 5. Not everything fits: colours of bars are left out."
    );
}

#[test]
fn the_plugin_has_the_tool() {
    let plugin = AlphaTex::start(Host::detached()).unwrap();
    assert!(plugin.tool(COPY).is_some());
    assert!(plugin.tool("paste").is_none());
}
