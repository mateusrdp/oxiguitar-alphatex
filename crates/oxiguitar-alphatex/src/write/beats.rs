// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mateus Rocha de Paula and the OxiGuitar contributors

//! Beats and notes, with their effects.

use oxiguitar_model::{
    Accent, Beaming, Beat, BeatKind, BeatTechnique, Bend, Dynamic, Fade, Golpe, GraceKind, Hairpin,
    Harmonic, KeySignature, Note, NotePlace, NoteValue, Ornament, Pedal, Pitch, Ratio, Slide,
    Spelling, StrokeDirection, Tuplet, Vibrato, Wah,
};

use super::{At, Part, Writer, on_a_string, quoted};
use crate::log::place;
use crate::read::HARMONICS;
use crate::{drums, names};

/// How loud a voice is as its beats are written.
#[derive(Debug, Default)]
pub(super) struct Loudness {
    /// What the notes have until the text says another: forte, at first.
    notes: Dynamic,
    /// The last marking shown.
    marked: Option<Dynamic>,
}

impl Writer<'_> {
    pub(super) fn beat(
        &mut self,
        part: &Part<'_>,
        at: At,
        beat: &Beat,
        loudness: &mut Loudness,
    ) -> String {
        let here = place(at[2], at[0]);
        let mut out = String::new();
        let value = beat.duration.value;
        let tuplet = self.tuplet(&beat.duration.tuplets, &here);
        if self.lasting != Some((value, tuplet)) {
            let number = match value {
                NoteValue::DoubleWhole => "-2".to_owned(),
                other => other.denominator().to_string(),
            };
            out = format!(":{number} ");
            if let Some(t) = tuplet {
                out.push_str(&format!("{{ {} }} ", tuplet_words(t)));
            }
            self.lasting = Some((value, tuplet));
        }

        let key = self.score.master_bars.get(at[2]);
        let key = key.map(|m| m.key_signature).unwrap_or_default();
        let notes = self.notes(part, key, beat, &here);
        let mut properties = self.beat_properties(part, beat, notes.is_empty(), &here);
        self.dynamics(beat, loudness, &mut properties, &here);
        properties.extend(self.marks.remove(&at).into_iter().flatten());

        // Without a duration of its own a grace note would have the usual
        // one; a single note needs one to keep its beat's properties apart.
        let mut says_duration = beat.grace.is_some();
        match &notes[..] {
            [] if beat.kind == BeatKind::Empty || beat.effects.dead_slap => out.push_str("()"),
            [] => out.push('r'),
            [note] if !part.track.instrument.percussion => {
                out.push_str(note);
                says_duration |= !properties.is_empty();
            }
            // A drum's number followed by a duration would be a fret.
            [note] if !says_duration && properties.is_empty() => out.push_str(note),
            _ => out.push_str(&format!("({})", notes.join(" "))),
        }
        if says_duration {
            out.push_str(&match value {
                NoteValue::DoubleWhole => ".-2".to_owned(),
                other => format!(".{}", other.denominator()),
            });
        }
        push_properties(&mut out, &properties);
        out
    }

    /// The beat's tuplet: alphaTex has one, so nested ones become one of the
    /// same length.
    fn tuplet(&mut self, tuplets: &[Tuplet], here: &str) -> Option<Tuplet> {
        let first = *tuplets.first()?;
        if tuplets.len() == 1 {
            return Some(first);
        }
        let factor = tuplets
            .iter()
            .try_fold(Ratio::ONE, |all, t| all.checked_mul(t.factor()?));
        let joined = factor.and_then(|f| {
            Some(Tuplet {
                notes: u8::try_from(f.denom()).ok()?,
                in_time_of: u8::try_from(f.numer()).ok()?,
            })
        });
        self.log
            .note("tuplets inside tuplets become one of the same length", here);
        joined.or(Some(first))
    }

    /// The dynamic marking, where it changes.
    fn dynamics(
        &mut self,
        beat: &Beat,
        loudness: &mut Loudness,
        properties: &mut Vec<String>,
        here: &str,
    ) {
        let notes = beat.notes.first().map(|n| n.dynamic);
        if beat.notes.iter().any(|n| Some(n.dynamic) != notes) {
            self.log
                .lost("the notes of a chord are as loud as its highest", here);
        }
        let marked = beat.effects.dynamic.filter(|d| loudness.marked != Some(*d));
        let changed = notes.filter(|d| *d != loudness.notes);
        let Some(dynamic) = notes.filter(|_| marked.is_some()).or(changed).or(marked) else {
            return;
        };
        loudness.notes = dynamic;
        loudness.marked = Some(dynamic);
        if let Some(name) = names::name(&names::DYNAMICS, &dynamic) {
            properties.push(format!("dy {name}"));
        }
    }

    fn beat_properties(
        &mut self,
        part: &Part<'_>,
        beat: &Beat,
        silent: bool,
        here: &str,
    ) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut word = |w: &str| out.push(w.to_owned());
        let fx = &beat.effects;
        match beat.duration.dots {
            0 => {}
            1 => word("d"),
            dots => {
                word("dd");
                if dots > 2 {
                    self.log.lost("more than two dots are two", here);
                }
            }
        }
        match beat.grace {
            Some(GraceKind::BeforeBeat) => word("gr"),
            Some(GraceKind::OnBeat) => word("gr onBeat"),
            None => {}
        }
        match fx.fade {
            Some(Fade::In) => word("f"),
            Some(Fade::Out) => word("fo"),
            Some(Fade::Swell) => word("vs"),
            None => {}
        }
        match fx.bridge_vibrato {
            Some(Vibrato::Slight) => word("v"),
            Some(Vibrato::Wide) => word("vw"),
            None => {}
        }
        match fx.technique {
            Some(BeatTechnique::Tap) => word("tt"),
            Some(BeatTechnique::Slap) => word("s"),
            Some(BeatTechnique::Pop) => word("p"),
            None => {}
        }
        match fx.pick_stroke {
            Some(StrokeDirection::Up) => word("su"),
            Some(StrokeDirection::Down) => word("sd"),
            None => {}
        }
        if let Some(stroke) = fx.stroke {
            let name = match stroke.direction {
                StrokeDirection::Up => "bu",
                StrokeDirection::Down => "bd",
            };
            let ticks = (stroke.speed.length().to_f64() * 3840.0).round();
            word(&format!("{name} {ticks}"));
        }
        match fx.arpeggio {
            Some(StrokeDirection::Up) => word("au"),
            Some(StrokeDirection::Down) => word("ad"),
            None => {}
        }
        if let Some(bend) = &fx.whammy {
            word(&format!("tbe {}", self.curve(bend, here)));
        }
        let note_tremolo = beat.notes.iter().find_map(|n| n.effects.tremolo_picking);
        if let Some(value) = fx.tremolo_picking.or(note_tremolo) {
            let beams = match value {
                NoteValue::Sixteenth => 2,
                NoteValue::ThirtySecond => 3,
                NoteValue::SixtyFourth => 4,
                NoteValue::OneTwentyEighth | NoteValue::TwoFiftySixth => 5,
                _ => 1,
            };
            word(&format!("tp {beams}"));
        }
        match fx.pedal {
            Some(Pedal::Down) => word("spd"),
            Some(Pedal::Up) => word("spu"),
            None => {}
        }
        match fx.wah {
            Some(Wah::Open) => word("waho"),
            Some(Wah::Closed) => word("wahc"),
            None => {}
        }
        match fx.golpe {
            Some(Golpe::Finger) => word("glpf"),
            Some(Golpe::Thumb) => word("glpt"),
            None => {}
        }
        if let Some(name) = fx
            .rasgueado
            .and_then(|r| names::name(&names::RASGUEADOS, &r))
        {
            word(&format!("rasg {name}"));
        }
        if fx.dead_slap {
            word("ds");
        }
        if fx.pick_scrape.is_some() && silent {
            self.log
                .lost("pick scrapes without a note are left out", here);
        }
        if let Some(barre) = beat.barre {
            word(&if barre.half {
                format!("barre ({} half)", barre.fret)
            } else {
                format!("barre {}", barre.fret)
            });
        }
        match beat.hairpin {
            Some(Hairpin::Crescendo) => word("cre"),
            Some(Hairpin::Decrescendo) => word("dec"),
            None => {}
        }
        if beat.ottava.is_some()
            && let Some(name) = names::name(&names::OTTAVAS, &beat.ottava)
        {
            word(&format!("ot {name}"));
        }
        if beat.slash {
            word("slashed");
        }
        if beat.slur {
            word("legatoOrigin");
        }
        if beat.beaming != Beaming::Automatic
            && let Some(name) = names::name(&names::BEAMINGS, &beat.beaming)
        {
            word(&format!("beam {name}"));
        }
        if beat.tuplet_group {
            self.log.lost("how tuplets are bracketed is left out", here);
        }
        if let Some(chord) = beat.chord.and_then(|c| part.track.chords.get(c)) {
            word(&format!("ch {}", quoted(&chord.name)));
        }
        if !beat.text.is_empty() {
            word(&format!("txt {}", quoted(&beat.text)));
        }
        out
    }

    /// The notes of a beat, each with its properties.
    fn notes(
        &mut self,
        part: &Part<'_>,
        key: KeySignature,
        beat: &Beat,
        here: &str,
    ) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut taken: Vec<u8> = beat.notes.iter().filter_map(Note::string).collect();
        for note in &beat.notes {
            let mut properties: Vec<String> = Vec::new();
            let Some(mut text) = note_place(part, key, note, &mut taken, &mut properties) else {
                self.log.lost(
                    if part.track.instrument.percussion {
                        "drums alphaTex doesn't have are left out"
                    } else {
                        "notes no string reaches, or below C0, are left out"
                    },
                    here,
                );
                continue;
            };
            let dead = properties.is_empty() && note.effects.dead && !note.tie;
            if dead && let Some(string) = text.strip_prefix("0.") {
                text = format!("x.{string}");
            } else if note.effects.dead {
                properties.push("x".to_owned());
            }
            self.note_properties(note, beat, &mut properties, here);
            // A scrape is the beat's in the score and one note's in alphaTex.
            if out.is_empty() {
                match beat.effects.pick_scrape {
                    Some(StrokeDirection::Up) => properties.push("psu".to_owned()),
                    Some(StrokeDirection::Down) => properties.push("psd".to_owned()),
                    None => {}
                }
            }
            push_properties(&mut text, &properties);
            out.push(text);
        }
        out
    }

    fn note_properties(&mut self, note: &Note, beat: &Beat, out: &mut Vec<String>, here: &str) {
        let fx = &note.effects;
        let mut word = |w: &str| out.push(w.to_owned());
        if note.tie {
            word("t");
        }
        if fx.ghost {
            word("g");
        }
        if let Some(bend) = &fx.bend {
            word(&format!("be {}", self.curve(bend, here)));
        }
        match fx.harmonic {
            Some(Harmonic::Natural) => word("nh"),
            Some(Harmonic::Artificial { semitones }) => {
                let node = HARMONICS.iter().find(|(_, up)| *up == semitones);
                let touched = node.map_or(f64::from(semitones), |(touched, _)| *touched);
                word(&format!("ah {touched}"));
            }
            Some(Harmonic::Tapped { fret }) => {
                let from = match note.place {
                    NotePlace::Fretted { fret, .. } => fret,
                    NotePlace::Pitched(_) => 0,
                };
                let above = if fret > from { fret - from } else { fret };
                word(&format!("th {above}"));
            }
            // Touched where they sound as in OxiGuitar.
            Some(Harmonic::Pinch) => word("ph 7"),
            Some(Harmonic::Semi) => word("sh"),
            Some(Harmonic::Feedback) => word("fh 12"),
            None => {}
        }
        for slide in &fx.slides {
            word(match slide {
                Slide::Shift => "ss",
                Slide::Legato => "sl",
                Slide::InFromBelow => "sib",
                Slide::InFromAbove => "sia",
                Slide::OutDown => "sod",
                Slide::OutUp => "sou",
            });
        }
        if fx.hammer_pull {
            word("h");
        }
        match fx.vibrato {
            Some(Vibrato::Slight) => word("v"),
            Some(Vibrato::Wide) => word("vw"),
            None => {}
        }
        if fx.palm_mute {
            word("pm");
        }
        if fx.let_ring || beat.effects.let_ring {
            word("lr");
        }
        match fx.accent {
            Some(Accent::Normal) => word("ac"),
            Some(Accent::Heavy) => word("hac"),
            None => {}
        }
        if fx.staccato {
            word("st");
        }
        if let Some(trill) = fx.trill {
            let speed = trill.speed.denominator().clamp(2, 64);
            word(&format!("tr ({} {speed})", trill.fret));
        }
        if fx.left_hand_tap {
            word("lht");
        }
        if let Some(finger) = fx.left_finger {
            word(&format!("lf {}", finger.min(4) + 1));
        }
        if let Some(finger) = fx.right_finger {
            word(&format!("rf {}", finger.min(4) + 1));
        }
        match fx.ornament {
            Some(Ornament::UpperMordent) => word("umordent"),
            Some(Ornament::LowerMordent) => word("lmordent"),
            Some(Ornament::Turn) => word("turn"),
            Some(Ornament::InvertedTurn) => word("iturn"),
            None => {}
        }
        if fx.string_number {
            word("string");
        }
    }

    /// A curve as places, in sixtieths of the beat, and heights, in quarter
    /// tones.
    fn curve(&mut self, bend: &Bend, here: &str) -> String {
        let mut numbers: Vec<String> = Vec::new();
        for point in &bend.points {
            let at = point.offset.to_f64() * 60.0;
            if (at - at.round()).abs() > 1e-9 {
                self.log.note(
                    "points of bends go to the nearest sixtieth of their beat",
                    here,
                );
            }
            numbers.push(at.round().to_string());
            numbers.push((f64::from(point.cents) / 50.0).to_string());
        }
        format!("({})", numbers.join(" "))
    }
}

/// `3.2`, `C#4` or `38`, and how it is spelled where that is chosen.
fn note_place(
    part: &Part<'_>,
    key: KeySignature,
    note: &Note,
    taken: &mut Vec<u8>,
    properties: &mut Vec<String>,
) -> Option<String> {
    let staff = part.staff;
    let fretted = !staff.tuning.is_empty();
    let place = match note.place {
        NotePlace::Pitched(Pitch(key)) if part.track.instrument.percussion => {
            return drums::has(key).then(|| key.to_string());
        }
        NotePlace::Pitched(pitch) if fretted => {
            let place = on_a_string(staff, pitch, taken)?;
            if let NotePlace::Fretted { string, .. } = place {
                taken.push(string);
            }
            place
        }
        NotePlace::Fretted { string, .. } if usize::from(string) > staff.tuning.len() => {
            return None;
        }
        place => place,
    };
    let sounding = match place {
        NotePlace::Pitched(pitch) => pitch,
        NotePlace::Fretted { string, fret } => staff.pitch_of(string, fret).unwrap_or(Pitch(0)),
    };
    let written = i32::from(sounding.0) + i32::from(staff.transposition);
    let written = Pitch(u8::try_from(written.clamp(0, 127)).unwrap_or(0));
    let automatic = Spelling::automatic(written, key);
    let chosen = note.spelling.filter(|s| s.spells(written));
    let accidental = |s: Spelling| {
        names::name(&names::ACCIDENTALS, &Some(s.alter)).map(|name| format!("acc {name}"))
    };
    match place {
        NotePlace::Fretted { string, fret } => {
            properties.extend(chosen.filter(|s| *s != automatic).and_then(accidental));
            Some(format!("{fret}.{string}"))
        }
        NotePlace::Pitched(pitch) => {
            let spelled = chosen.unwrap_or(automatic);
            let own = staff.transposition % 12 == 0;
            // On a transposed staff the name is where it sounds, and the
            // accidental the one it is written with.
            let name = if own {
                spelled
            } else {
                Spelling::automatic(pitch, key)
            };
            if !own && (spelled.alter != 0 || name.alter != 0) {
                properties.extend(accidental(spelled));
            }
            (pitch.0 >= 12).then(|| pitch_name(pitch, name))
        }
    }
}

fn push_properties(out: &mut String, properties: &[String]) {
    if !properties.is_empty() {
        out.push('{');
        out.push_str(&properties.join(" "));
        out.push('}');
    }
}

/// `tu 3`, or both numbers where the second isn't the usual one.
fn tuplet_words(t: Tuplet) -> String {
    let usual = match t.notes {
        3 => 2,
        5..=7 => 4,
        9 | 10 | 12 => 8,
        _ => 0,
    };
    if t.in_time_of == usual {
        format!("tu {}", t.notes)
    } else {
        format!("tu ({} {})", t.notes, t.in_time_of)
    }
}

/// `C#4`.
fn pitch_name(pitch: Pitch, spelling: Spelling) -> String {
    let step = ["C", "D", "E", "F", "G", "A", "B"]
        .get(usize::from(spelling.step))
        .copied()
        .unwrap_or("C");
    let accidental = match spelling.alter {
        1 => "#",
        2 => "##",
        -1 => "b",
        -2 => "bb",
        _ => "",
    };
    format!("{step}{accidental}{}", spelling.octave(pitch))
}
