// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mateus Rocha de Paula and the OxiGuitar contributors

//! What alphaTex says and how it reads, checked against what alphaTab 1.10
//! makes of the same texts.

use oxiguitar_alphatex::read;
use oxiguitar_model::{
    Accent, Beat, BeatKind, Clef, Dynamic, GraceKind, Harmonic, NotePlace, NoteValue, Pitch, Ratio,
    Score, Simile, Slide, TimeSignature, Tuplet, Vibrato,
};

fn score(text: &str) -> Score {
    let imported = read(text).unwrap_or_else(|e| panic!("{e}\n{text}"));
    assert_eq!(imported.log, [], "{text}");
    imported.score.check_structure().unwrap();
    imported.score
}

/// The first voice of the first staff, all bars in a row.
fn beats(score: &Score) -> Vec<Beat> {
    let bars = &score.tracks[0].staves[0].bars;
    let voices = bars.iter().filter_map(|b| b.voices.first());
    voices.flat_map(|v| v.beats.clone()).collect()
}

/// The sounding pitches of each beat.
fn pitches(score: &Score) -> Vec<Vec<u8>> {
    let staff = &score.tracks[0].staves[0];
    let pitch = |place| match place {
        NotePlace::Pitched(pitch) => pitch,
        NotePlace::Fretted { string, fret } => staff.pitch_of(string, fret).unwrap(),
    };
    beats(score)
        .iter()
        .map(|b| b.notes.iter().map(|n| pitch(n.place).0).collect())
        .collect()
}

fn values(score: &Score) -> Vec<NoteValue> {
    beats(score).iter().map(|b| b.duration.value).collect()
}

#[test]
fn string_1_is_the_highest() {
    let score = score("3.1 0.6 (0.1 2.2 x.3) r");
    assert_eq!(
        pitches(&score),
        [vec![67], vec![40], vec![64, 61, 55], vec![]]
    );
    let beats = beats(&score);
    assert_eq!(
        beats[0].notes[0].place,
        NotePlace::Fretted { string: 1, fret: 3 }
    );
    assert!(beats[2].notes[2].effects.dead);
    assert_eq!(beats[3].kind, BeatKind::Rest);
}

#[test]
fn a_duration_lasts_until_the_next() {
    use NoteValue::{Eighth, Half, Quarter, Sixteenth};
    assert_eq!(
        values(&score("1.1 :8 1.1 1.1.16 1.1 :2 1.1 | 1.1")),
        [Quarter, Eighth, Sixteenth, Sixteenth, Half, Half]
    );
    let triplets = score(":8 { tu 3 } 1.1 1.1 1.1 :4 1.1 1.1{tu (5 4)} 1.1*2");
    let tuplets: Vec<_> = beats(&triplets)
        .iter()
        .map(|b| b.duration.tuplets.first().copied())
        .collect();
    let five = Tuplet {
        notes: 5,
        in_time_of: 4,
    };
    let three = Some(Tuplet::TRIPLET);
    assert_eq!(tuplets, [three, three, three, None, Some(five), None, None]);
}

#[test]
fn pitched_notes_and_drums() {
    let piano = score("\\instrument acousticgrandpiano C4 (C#4 Eb4) B3");
    assert_eq!(pitches(&piano), [vec![60], vec![61, 63], vec![59]]);
    assert!(piano.tracks[0].staves[0].tuning.is_empty());
    let kit = score("\\instrument percussion 36 KickHit (42 \"Snare (hit)\")");
    assert!(kit.tracks[0].instrument.percussion);
    assert_eq!(pitches(&kit)[2], [42, 38]);
    assert_eq!(kit.tracks[0].staves[0].bars[0].clef, Clef::Neutral);
}

#[test]
fn notes_have_their_effects() {
    let score = score(
        ":8 3.3{h} 5.3{b (0 4)} 5.3{ss} 7.3{sl v} 7.3{vw} 12.3{nh} 5.3{pm st} 5.3{hac g} | \
         5.3{t} 7.3{tr (9 16)} 5.3{lr} 5.3{lf 2 rf 1}",
    );
    let beats = beats(&score);
    let fx = |i: usize| &beats[i].notes[0].effects;
    assert!(fx(0).hammer_pull);
    let bend = fx(1).bend.as_ref().unwrap();
    // Quarter tones, over the whole note.
    assert_eq!((bend.points[0].cents, bend.points[1].cents), (0, 200));
    assert_eq!(bend.points[1].offset, Ratio::ONE);
    assert_eq!(fx(2).slides, [Slide::Shift]);
    assert_eq!(
        (&fx(3).slides[..], fx(3).vibrato),
        (&[Slide::Legato][..], Some(Vibrato::Slight))
    );
    assert_eq!(fx(4).vibrato, Some(Vibrato::Wide));
    assert_eq!(fx(5).harmonic, Some(Harmonic::Natural));
    assert!(fx(6).palm_mute && fx(6).staccato);
    assert!(fx(7).ghost && fx(7).accent == Some(Accent::Heavy));
    assert!(beats[8].notes[0].tie);
    let trill = fx(9).trill.unwrap();
    assert_eq!((trill.fret, trill.speed), (9, NoteValue::Sixteenth));
    assert!(fx(10).let_ring);
    // Thumb 1, index 2 there; from 0 here.
    assert_eq!(
        (fx(11).left_finger, fx(11).right_finger),
        (Some(1), Some(0))
    );
}

#[test]
fn a_tie_takes_the_fret_before() {
    let beats = beats(&score("3.3 5.1 -.3 | -.3"));
    let places: Vec<_> = beats
        .iter()
        .map(|b| (b.notes[0].place, b.notes[0].tie))
        .collect();
    let g = NotePlace::Fretted { string: 3, fret: 3 };
    assert_eq!(
        (places[0], places[2], places[3]),
        ((g, false), (g, true), (g, true))
    );
}

#[test]
fn beats_have_their_marks() {
    let score = score(
        ":8 5.1{gr} 7.1.4{d txt \"softly\" dy p} 7.1{ch \"Am\"} 7.1{tbe (0 0 60 -4)} 7.1{su} 7.1{cre} 7.1{ot 8va}",
    );
    let beats = beats(&score);
    assert_eq!(beats[0].grace, Some(GraceKind::BeforeBeat));
    assert_eq!(
        (beats[1].duration.dots, beats[1].text.as_str()),
        (1, "softly")
    );
    assert_eq!(beats[1].effects.dynamic, Some(Dynamic::P));
    let chord = beats[2].chord.unwrap();
    assert_eq!(score.tracks[0].chords[chord].name, "Am");
    assert_eq!(
        beats[3].effects.whammy.as_ref().unwrap().points[1].cents,
        -200
    );
    assert!(beats[4].effects.pick_stroke.is_some());
    assert!(beats[5].hairpin.is_some());
    assert!(beats[6].ottava.is_some());
}

#[test]
fn bars_have_their_tags() {
    let score = score(
        "\\tempo 90 \\ts (3 4) \\ks D \\ro 3.3 | \\ae 1 3.3 | \\ae 2 \\rc 3 3.3 | \
         \\section (\"B\" \"Chorus\") \\tempo 120 \\db \\ts (4 4) \\clef bass 3.3",
    );
    let bars = &score.master_bars;
    assert_eq!(score.initial_tempo, 90.0);
    let waltz = TimeSignature {
        numerator: 3,
        denominator: 4,
    };
    assert_eq!(
        (bars[0].time_signature, bars[2].time_signature),
        (waltz, waltz)
    );
    assert_eq!(bars[3].time_signature, TimeSignature::COMMON);
    assert_eq!(bars[3].key_signature.fifths, 2);
    assert!(bars[0].repeat_start);
    assert_eq!(
        (bars[1].alternate_endings, bars[2].alternate_endings),
        (1, 2)
    );
    assert_eq!(bars[2].repeat_end, Some(3));
    let marker = bars[3].marker.as_ref().unwrap();
    assert_eq!(
        (marker.letter.as_str(), marker.text.as_str()),
        ("B", "Chorus")
    );
    assert_eq!(bars[3].tempo_changes[0].bpm, 120.0);
    assert!(bars[3].double_bar);
    let bass = score.tracks[0].staves[0].bars[3].clef;
    assert!(matches!(bass, Clef::Bass | Clef::Bass8vb));
}

#[test]
fn tracks_staves_and_voices() {
    let score = score(
        "\\track (\"Left\" \"L\") { volume 8 balance 16 instrument violin } \\staff { score } C5 | D5 \
         \\track \"Right\" \\staff { tabs } \\tuning (D4 A3) \\capo 2 3.1 | 3.2 \
         \\staff { score } \\voice C4 | C4 \\voice | E4",
    );
    let [left, right] = &score.tracks[..] else {
        panic!("two tracks");
    };
    assert_eq!(
        (left.name.as_str(), left.short_name.as_str()),
        ("Left", "L")
    );
    assert_eq!((left.mix.volume, left.mix.pan), (0.5, 1.0));
    assert_eq!(left.instrument.midi_program, 40);
    let tab = &right.staves[0];
    assert_eq!(
        (&tab.tuning[..], tab.capo),
        (&[Pitch(62), Pitch(57)][..], 2)
    );
    assert!(tab.show_tablature && !tab.show_standard);
    let voices: Vec<_> = right.staves[1]
        .bars
        .iter()
        .map(|b| b.voices.len())
        .collect();
    assert_eq!(voices, [1, 2]);
}

#[test]
fn a_simile_holds_what_it_repeats() {
    let score = score("3.3*4 | \\simile simple |");
    let bars = &score.tracks[0].staves[0].bars;
    assert_eq!(bars[1].simile, Some(Simile::Simple));
    assert_eq!(bars[1].voices, bars[0].voices);
}

#[test]
fn lyrics_and_the_header() {
    let score = score(
        "\\title \"A \\\"quoted\\\" title\" \\words \"W\" \\tab \"T\" \\lyrics \"Glo-ri-a in\" 1.1*4 | 1.1",
    );
    assert_eq!(score.info.title, "A \"quoted\" title");
    assert_eq!(
        (score.info.words.as_str(), score.info.transcriber.as_str()),
        ("W", "T")
    );
    assert_eq!(score.tracks[0].lyrics[0].text, "Glo-ri-a in");
}

#[test]
fn an_unknown_instrument_is_a_piano_and_said() {
    let imported = read("\\instrument kazoo C4").unwrap();
    assert_eq!(imported.score.tracks[0].instrument.midi_program, 0);
    assert!(imported.log[0].message.contains("kazoo"));
}

#[test]
fn mistakes_say_where_they_are() {
    for (text, line, column) in [
        ("3.3 4.3 |\n5.3{zz}", 2, 5),
        ("\\title \"x\"\n\\nonsense", 2, 1),
        ("3.3 C4", 1, 5),
        ("3.3 (3.3 4.4", 1, 5),
        ("\\track \"never closed", 1, 8),
    ] {
        let e = read(text).unwrap_err();
        assert_eq!((e.line, e.column), (line, column), "{text:?}: {e}");
    }
}

#[test]
fn a_song_that_asks_for_too_much_is_refused() {
    assert!(read("1.1*4000000000").is_err());
    assert!(read(&"\\track ".repeat(300)).is_err());
}
