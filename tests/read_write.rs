// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mateus Rocha de Paula and the OxiGuitar contributors

//! Scores written as alphaTex and read back: what alphaTex holds comes back
//! as it was, what it can't hold is named, and the text is fit to read.

use oxiguitar_alphatex::{read, write};
use oxiguitar_model::{
    Bar, Beat, BeatKind, ChordDiagram, Color, Duration, Dynamic, Fermata, FermataKind, Instrument,
    MasterBar, Mix, Note, NoteEffects, NotePlace, NoteValue, Pitch, Ratio, Score, Staff,
    TempoChange, Track, Tuplet, Voice,
};

const FIXTURES: [&str; 2] = [
    include_str!("../fixtures/twinkle.atex"),
    include_str!("../fixtures/two-guitars.atex"),
];

fn beat(value: NoteValue, notes: &[(u8, u8)]) -> Beat {
    Beat {
        duration: Duration::new(value),
        notes: notes.iter().map(|&(s, f)| Note::fretted(s, f)).collect(),
        ..Beat::default()
    }
}

fn guitar(bars: Vec<Vec<Beat>>) -> Score {
    let bar = |beats| Bar {
        voices: vec![Voice { beats }],
        ..Bar::default()
    };
    Score {
        master_bars: vec![MasterBar::default(); bars.len()],
        tracks: vec![Track {
            name: "Guitar".to_owned(),
            staves: vec![Staff {
                tuning: Staff::standard_guitar_tuning(),
                bars: bars.into_iter().map(bar).collect(),
                ..Staff::default()
            }],
            ..Track::default()
        }],
        ..Score::new()
    }
}

/// The text without its header and the track's line.
fn music(score: &Score) -> String {
    let text = write(score).text;
    let lines = text.lines().skip_while(|l| !l.starts_with("\\track"));
    lines.skip(1).collect::<Vec<_>>().join("\n")
}

#[test]
fn songs_come_back_as_they_were() {
    for text in FIXTURES {
        let song = read(text).unwrap().score;
        let written = write(&song);
        assert_eq!(written.losses, []);
        let back = read(&written.text).unwrap();
        assert_eq!(back.log, []);
        assert_eq!(back.score, song);
        // And the text itself settles at once.
        assert_eq!(write(&back.score).text, written.text);
    }
}

#[test]
fn the_text_is_one_to_read() {
    let mut song = guitar(vec![
        vec![
            beat(NoteValue::Eighth, &[(3, 3)]),
            beat(NoteValue::Eighth, &[(3, 5)]),
            beat(NoteValue::Quarter, &[(1, 0), (2, 1)]),
            Beat {
                kind: BeatKind::Rest,
                ..beat(NoteValue::Half, &[])
            },
        ],
        vec![],
        vec![beat(NoteValue::Whole, &[(6, 0)])],
    ]);
    song.info.title = "Quotes \" and \\ slashes".to_owned();
    // A duration only where it changes, and a line for every bar.
    assert_eq!(music(&song), ":8 3.3 5.3 :4 (0.1 1.2) :2 r |\n|\n:1 0.6 |");
    assert!(
        write(&song)
            .text
            .contains(r#"\title "Quotes \" and \\ slashes""#)
    );
}

#[test]
fn what_happens_inside_bars_goes_on_its_beat() {
    let mut song = guitar(vec![vec![beat(NoteValue::Half, &[(1, 0)]); 2]]);
    let half = Ratio::new(1, 2).unwrap();
    let bar = &mut song.master_bars[0];
    bar.tempo_changes = vec![TempoChange {
        position: half,
        bpm: 80.0,
        label: String::new(),
        linear: false,
    }];
    bar.fermatas = vec![Fermata {
        position: half,
        kind: FermataKind::Long,
        length: 0.0,
    }];
    let written = write(&song);
    assert_eq!(written.losses, []);
    let back = read(&written.text).unwrap().score;
    assert_eq!(back.master_bars, song.master_bars);
}

#[test]
fn empty_bars_and_songs_stay() {
    let mut song = guitar(vec![
        vec![],
        vec![beat(NoteValue::Whole, &[(1, 0)])],
        vec![],
    ]);
    let back = |song: &Score| read(&write(song).text).unwrap().score;
    assert_eq!(back(&song).master_bars.len(), 3);
    // A voice of empty beats is no voice.
    song.tracks[0].staves[0].bars[1].voices.push(Voice {
        beats: vec![Beat {
            kind: BeatKind::Empty,
            ..Beat::default()
        }],
    });
    assert!(!write(&song).text.contains("\\voice"));
    assert_eq!(back(&Score::new()).master_bars.len(), 1);
    let nothing = Score {
        tracks: Vec::new(),
        master_bars: Vec::new(),
        ..Score::new()
    };
    assert_eq!(back(&nothing).tracks.len(), 1);
}

#[test]
fn dynamics_are_written_where_they_change() {
    let mut beats = vec![beat(NoteValue::Quarter, &[(1, 0)]); 4];
    for beat in &mut beats[..2] {
        beat.notes[0].dynamic = Dynamic::P;
    }
    let song = guitar(vec![beats]);
    let text = music(&song);
    assert_eq!(text.matches("dy p").count(), 1);
    assert_eq!(text.matches("dy ").count(), 2);
    let back = read(&write(&song).text).unwrap().score;
    let loud = |s: &Score| -> Vec<Dynamic> {
        let beats = &s.tracks[0].staves[0].bars[0].voices[0].beats;
        beats.iter().map(|b| b.notes[0].dynamic).collect()
    };
    assert_eq!(loud(&back), loud(&song));
}

#[test]
fn what_alphatex_lacks_is_named() {
    let mut chord = beat(NoteValue::Quarter, &[(1, 0), (2, 0)]);
    chord.notes[1].dynamic = Dynamic::PP;
    chord.duration.tuplets = vec![Tuplet::TRIPLET, Tuplet::TRIPLET];
    let mut song = guitar(vec![vec![chord]]);
    song.master_bars[0].tempo_changes = vec![TempoChange {
        position: Ratio::ZERO,
        bpm: 80.0,
        label: String::new(),
        linear: true,
    }];
    song.master_bars[0].bar_color = Some(Color::default());
    let diagram = |fret| ChordDiagram {
        name: "Em".to_owned(),
        first_fret: 1,
        frets: vec![Some(fret); 6],
    };
    song.tracks[0].chords = vec![diagram(0), diagram(2)];
    song.tracks[0].staves[0].fret_count = 19;
    let mut kit = song.tracks[0].clone();
    kit.instrument = Instrument {
        midi_program: 0,
        percussion: true,
    };
    kit.mix = Mix::default();
    // No drum of alphaTex's.
    kit.staves[0].bars[0].voices[0].beats = vec![Beat {
        notes: vec![Note {
            place: NotePlace::Pitched(Pitch(3)),
            effects: NoteEffects::default(),
            ..Note::fretted(1, 0)
        }],
        ..beat(NoteValue::Quarter, &[])
    }];
    song.tracks.push(kit);
    let losses = write(&song).losses;
    for lost in [
        "gradual tempo",
        "colours of bars",
        "tuplets inside tuplets",
        "as loud as",
        "several diagrams",
        "how many frets",
        "drums alphaTex doesn't have",
        "drums have no tablature",
    ] {
        assert!(
            losses.iter().any(|l| l.message.contains(lost)),
            "{lost} is not named in {losses:#?}"
        );
    }
}

#[test]
fn a_pitch_on_a_tablature_finds_a_string() {
    let mut low = beat(NoteValue::Whole, &[(1, 3)]);
    low.notes.push(Note {
        place: NotePlace::Pitched(Pitch(45)),
        ..Note::fretted(1, 0)
    });
    assert_eq!(music(&guitar(vec![vec![low]])), ":1 (3.1 0.5) |");
}
