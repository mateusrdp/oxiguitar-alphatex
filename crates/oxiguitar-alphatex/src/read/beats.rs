// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mateus Rocha de Paula and the OxiGuitar contributors

//! Beats and notes, with their effects.

use oxiguitar_model::{
    Accent, Barre, Beat, BeatKind, BeatTechnique, Bend, BendPoint, ChordDiagram, Duration, Fade,
    Fermata, Golpe, GraceKind, Hairpin, Harmonic, Note, NoteEffects, NotePlace, NoteValue,
    Ornament, Pedal, Pitch, Ratio, Slide, Spelling, Stroke, StrokeDirection, Trill, Tuplet,
    Vibrato, Wah,
};

use super::{At, MAX_BEATS, MAX_FRET, Moment, Reader, Sounded, Spelled, Written, whole};
use crate::parser::{self, Content, Value, What, Word};
use crate::{Fault, drums, names};

/// Bend and whammy points stand at sixtieths of the beat.
const BEND_STEPS: i64 = 60;
/// Their heights are quarter tones.
const QUARTER_TONE: f64 = 50.0;
/// How many bars back a tied note looks for the one it goes on with.
const TIE_BARS: usize = 3;
/// A strum's time is in ticks, 960 to a quarter note.
const WHOLE_NOTE: f64 = 3840.0;

/// A beat being read, with what its length settles once it is known.
#[derive(Debug, Default)]
struct Draft {
    beat: Beat,
    tuplet: Option<Tuplet>,
    /// A strum and the ticks it takes, if the text says.
    strum: Option<(StrokeDirection, Option<f64>)>,
}

impl Reader {
    pub(super) fn beat(&mut self, node: &parser::Beat) -> Result<(), Fault> {
        if let Some((value, properties)) = &node.lasting {
            self.duration = Some(self.note_value(value)?);
            self.tuplet = None;
            for p in properties {
                self.tuplet = tuplet(p)?;
            }
        }
        let mut draft = Draft::default();
        match &node.content {
            Content::Nothing => return Ok(()),
            Content::Rest => draft.beat.kind = BeatKind::Rest,
            Content::Notes(notes) => {
                for note in notes {
                    self.note(note, &mut draft)?;
                }
                if notes.is_empty() {
                    draft.beat.kind = BeatKind::Empty;
                }
            }
        }
        if let Some(value) = &node.duration {
            self.duration = Some(self.note_value(value)?);
        }
        for p in &node.properties {
            self.beat_property(p, &mut draft)?;
        }
        let times = match &node.times {
            Some(Value {
                what: What::Number(n),
                ..
            }) => n.max(1.0) as usize,
            _ => 1,
        };
        self.beats = self.beats.saturating_add(times);
        if self.beats > MAX_BEATS {
            return Err(Fault::new(
                node.at,
                format!("the song has more than {MAX_BEATS} beats"),
            ));
        }
        let beat = self.finished(draft);
        self.add(beat, times, node.duration.is_some());
        Ok(())
    }

    /// The beat with its length, and what depends on it.
    fn finished(&mut self, draft: Draft) -> Beat {
        let Draft {
            mut beat,
            tuplet,
            strum,
        } = draft;
        beat.duration.value = self.duration.unwrap_or(NoteValue::Quarter);
        beat.duration.tuplets = tuplet.or(self.tuplet).into_iter().collect();
        if beat.duration.length().is_none() {
            beat.duration = Duration::new(beat.duration.value);
        }
        if let Some((direction, ticks)) = strum {
            // By itself a strum takes a quarter of the beat, shared among its
            // notes.
            let ticks = ticks.unwrap_or_else(|| {
                let length = beat.duration.length().map_or(0.25, Ratio::to_f64);
                length * WHOLE_NOTE / 4.0 / beat.notes.len().max(1) as f64
            });
            beat.effects.stroke = Some(Stroke {
                direction,
                speed: nearest_value(ticks),
            });
        }
        if beat.effects.dead_slap {
            // Written as a dead note too, which is only how it sounds.
            if matches!(&beat.notes[..], [n] if n.effects.dead) {
                beat.notes.clear();
            }
            beat.kind = BeatKind::Rest;
        }
        if beat.notes.is_empty() {
            if beat.kind == BeatKind::Notes {
                beat.kind = BeatKind::Rest;
            }
        } else {
            beat.kind = BeatKind::Notes;
        }
        let dynamic = self.loudness();
        for note in &mut beat.notes {
            note.dynamic = dynamic;
        }
        // Highest string first, as OxiGuitar's other readers have them.
        beat.notes.sort_by_key(|n| n.string().unwrap_or(0));
        beat
    }

    fn loudness(&mut self) -> oxiguitar_model::Dynamic {
        let voice = self.voice;
        self.state().voices[voice].0.current
    }

    fn add(&mut self, beat: Beat, times: usize, has_duration: bool) {
        let (bar, voice) = (self.bar, self.voice);
        self.written_bars = self.written_bars.max(bar + 1);
        if !beat.notes.is_empty() {
            let sounded = &mut self.state().voices[voice].1;
            sounded.pitches.clear();
            for note in &beat.notes {
                match note.place {
                    NotePlace::Fretted { string, fret } => {
                        sounded.frets.insert(string, (fret, bar));
                    }
                    NotePlace::Pitched(pitch) => {
                        sounded.pitches.push(pitch);
                        sounded.bars.insert(pitch, bar);
                    }
                }
            }
        }
        let grace = beat.grace.is_some();
        let has_duration = has_duration || self.grace_has_duration;
        let beats = &mut self.state().bars[bar].voices[voice].beats;
        let follows_grace = beats.last().is_some_and(|b| b.grace.is_some());
        // What marks one place isn't said again by the copies.
        let mut copy = beat.clone();
        copy.effects.dynamic = None;
        beats.push(beat);
        beats.extend(std::iter::repeat_n(copy, times - 1));
        if !grace {
            self.grace_has_duration = false;
            return;
        }
        let before = beats.len() - times;
        let start = if follows_grace {
            beats[..before]
                .iter()
                .rposition(|b| b.grace.is_none())
                .map_or(0, |i| i + 1)
        } else {
            before
        };
        // Without a duration of their own grace notes have the usual ones: an
        // eighth, two sixteenths, or thirty-seconds.
        if !has_duration {
            let value = match beats.len() - start {
                1 => NoteValue::Eighth,
                2 => NoteValue::Sixteenth,
                _ => NoteValue::ThirtySecond,
            };
            for b in &mut beats[start..] {
                b.duration.value = value;
            }
        }
        self.grace_has_duration = has_duration;
    }

    fn note_value(&mut self, value: &Value) -> Result<NoteValue, Fault> {
        let n = match value.what {
            What::Number(n) => n,
            _ => 0.0,
        };
        if n == -4.0 {
            self.log.lost(
                "quadruple whole notes are read as double whole notes",
                self.here(),
            );
        }
        if n == -4.0 || n == -2.0 {
            return Ok(NoteValue::DoubleWhole);
        }
        (n.fract() == 0.0 && (1.0..=256.0).contains(&n))
            .then(|| NoteValue::from_denominator(n as u16))
            .flatten()
            .ok_or_else(|| {
                Fault::new(
                    value.at,
                    "a duration is -4, -2, 1, 2, 4, 8, 16, 32, 64, 128 or 256",
                )
            })
    }

    fn note(&mut self, node: &parser::Note, draft: &mut Draft) -> Result<(), Fault> {
        let mut effects = NoteEffects::default();
        let mut tie = false;
        let mut alter = None;
        let place = match &node.value.what {
            What::Number(fret) => match &node.string {
                Some(string) => {
                    let fret = whole(*fret, 0, MAX_FRET).ok_or_else(|| {
                        Fault::new(node.value.at, format!("frets go from 0 to {MAX_FRET}"))
                    })?;
                    Some(self.fretted(node, string, fret)?)
                }
                None => {
                    let drum = whole(*fret, 0, 127);
                    Some(self.drum(node, drum)?)
                }
            },
            What::Word(word) | What::Quoted(word) => match word.as_str() {
                "-" | "x" => {
                    tie = word == "-";
                    effects.dead = !tie;
                    self.same_again(node, tie, draft.beat.notes.len())?
                }
                word => match names::pitch(word) {
                    Some((key, spelled)) => {
                        self.written_as(Written::Pitched, node)?;
                        let key = u8::try_from(key).ok().filter(|k| *k <= 127);
                        let key = key.ok_or_else(|| {
                            Fault::new(node.value.at, format!("{word} is too high or too low"))
                        })?;
                        if self.spelled == Spelled::AsWritten {
                            alter = spelled;
                        }
                        Some(NotePlace::Pitched(Pitch(key)))
                    }
                    None => {
                        let name = word.to_lowercase();
                        let named = self.drum_names.get(&name).copied();
                        let Some(number) = named.or_else(|| drums::number(word)) else {
                            return Err(Fault::new(
                                node.value.at,
                                format!("\"{word}\" is no pitch and no drum"),
                            ));
                        };
                        Some(self.drum(node, Some(number))?)
                    }
                },
            },
        };
        let mut note = Note {
            place: place.unwrap_or(NotePlace::Pitched(Pitch(0))),
            tie,
            effects,
            ..Note::fretted(1, 0)
        };
        for p in &node.properties {
            if !self.note_property(p, &mut note, &mut alter)? {
                self.beat_property(p, draft)?;
            }
        }
        if place.is_none() {
            return Ok(());
        }
        if note.tie {
            self.follow_tie(&mut note, tie);
        }
        // Its step is worked out when the staff's transposition is known
        // (`finish`); until then only the alteration counts.
        note.spelling = alter.map(|alter| Spelling { step: 0, alter });
        let taken = |n: &Note| n.string().is_some() && n.string() == note.string();
        if draft.beat.notes.iter().any(taken) {
            self.log.lost(
                "a second note on the same string in one beat was left out",
                self.here(),
            );
        } else {
            draft.beat.notes.push(note);
        }
        Ok(())
    }

    fn fretted(
        &mut self,
        node: &parser::Note,
        string: &Value,
        fret: u8,
    ) -> Result<NotePlace, Fault> {
        self.written_as(Written::Fretted, node)?;
        let program = self.program();
        self.state().settle_strings(program);
        let strings = self.state().staff.tuning.len();
        let number = match string.what {
            What::Number(n) => whole(n, 1, u8::try_from(strings).unwrap_or(u8::MAX)),
            _ => None,
        };
        let string = number.ok_or_else(|| {
            Fault::new(
                string.at,
                format!("this staff has {strings} strings, 1 being the highest"),
            )
        })?;
        Ok(NotePlace::Fretted { string, fret })
    }

    fn drum(&mut self, node: &parser::Note, number: Option<u8>) -> Result<NotePlace, Fault> {
        self.written_as(Written::Drums, node)?;
        let drum = number.and_then(drums::by_number).ok_or_else(|| {
            Fault::new(
                node.value.at,
                "a number alone is a drum, and there is none with this one: a fret needs its string, such as 3.2",
            )
        })?;
        if drum.nearest {
            self.log.note(
                "drum sounds General MIDI lacks are the nearest it has",
                self.here(),
            );
        }
        Ok(NotePlace::Pitched(Pitch(drum.key)))
    }

    /// Where a tied (`-`) or dead (`x`) note is. Without a string it is one
    /// of the last beat's: the one in the same place of the chord.
    fn same_again(
        &mut self,
        node: &parser::Note,
        tie: bool,
        index: usize,
    ) -> Result<Option<NotePlace>, Fault> {
        if let Some(string) = &node.string {
            let place = self.fretted(node, string, 0)?;
            return Ok(Some(place));
        }
        if self.state().written == Some(Written::Fretted) {
            return Err(Fault::new(
                node.value.at,
                "this note needs its string, such as x.3",
            ));
        }
        let pitch = self.sounded().pitches.get(index).copied();
        if pitch.is_none() {
            let what = if tie {
                "ties to nothing are left out"
            } else {
                "dead notes without a string or a note before them are left out"
            };
            self.log.lost(what, self.here());
        }
        Ok(pitch.map(NotePlace::Pitched))
    }

    fn sounded(&mut self) -> &mut Sounded {
        let voice = self.voice;
        &mut self.state().voices[voice].1
    }

    /// A tied note goes on with what sounded before it on its string, or at
    /// its pitch; one after nothing is struck. `bare` is a `-`, which names
    /// no fret of its own.
    fn follow_tie(&mut self, note: &mut Note, bare: bool) {
        let near = self.bar.saturating_sub(TIE_BARS);
        let sounded = self.sounded();
        let found = match &mut note.place {
            NotePlace::Fretted { string, fret } => {
                let before = sounded.frets.get(string).filter(|(_, bar)| *bar >= near);
                if let Some((before, _)) = before {
                    *fret = *before;
                }
                before.is_some()
            }
            NotePlace::Pitched(pitch) => {
                bare || sounded.bars.get(pitch).is_some_and(|bar| *bar >= near)
            }
        };
        if !found {
            note.tie = false;
            self.log
                .note("tied notes after nothing are struck", self.here());
        }
    }

    /// Settles how the staff's notes are written, or checks it.
    fn written_as(&mut self, kind: Written, node: &parser::Note) -> Result<(), Fault> {
        let drums = self.tracks[self.track].track.instrument.percussion;
        let staff = self.state();
        match staff.written {
            None => {
                staff.written = Some(kind);
                if kind != Written::Fretted {
                    staff.staff.tuning.clear();
                    staff.tuned = true;
                }
                if kind == Written::Drums && !drums {
                    self.percussion();
                }
                Ok(())
            }
            Some(before) if before == kind => Ok(()),
            Some(before) => {
                let staff = match before {
                    Written::Fretted => "frets on strings (3.2)",
                    Written::Pitched => "pitches (C4)",
                    Written::Drums => "drums (38)",
                };
                Err(Fault::new(
                    node.value.at,
                    format!("this staff is written in {staff}, and a staff keeps to one way"),
                ))
            }
        }
    }

    /// Puts a note's own property on it; false for one of its beat.
    fn note_property(
        &mut self,
        p: &Word,
        note: &mut Note,
        alter: &mut Option<i8>,
    ) -> Result<bool, Fault> {
        let fx = &mut note.effects;
        let slide_out = |fx: &mut NoteEffects, slide| {
            fx.slides
                .retain(|s| matches!(s, Slide::InFromBelow | Slide::InFromAbove));
            fx.slides.push(slide);
        };
        let slide_in = |fx: &mut NoteEffects, slide| {
            fx.slides
                .retain(|s| !matches!(s, Slide::InFromBelow | Slide::InFromAbove));
            fx.slides.insert(0, slide);
        };
        match p.name.as_str() {
            "nh" => fx.harmonic = Some(Harmonic::Natural),
            "ah" => {
                fx.harmonic = Some(Harmonic::Artificial {
                    semitones: above(touched(p)?),
                });
            }
            "th" => {
                let fret = match note.place {
                    NotePlace::Fretted { fret, .. } => fret,
                    NotePlace::Pitched(_) => 0,
                };
                let up = touched(p)?.round() as u8;
                fx.harmonic = Some(Harmonic::Tapped {
                    fret: fret.saturating_add(up).min(MAX_FRET),
                });
            }
            "ph" => fx.harmonic = Some(Harmonic::Pinch),
            "sh" => fx.harmonic = Some(Harmonic::Semi),
            "fh" => fx.harmonic = Some(Harmonic::Feedback),
            "v" => fx.vibrato = Some(Vibrato::Slight),
            "vw" => fx.vibrato = Some(Vibrato::Wide),
            "sl" | "ss" | "h" => {
                if !p.values.is_empty() && !self.links(p)? {
                    // The note it goes to: the one it comes from has it.
                    return Ok(true);
                }
                match p.name.as_str() {
                    "sl" => slide_out(fx, Slide::Legato),
                    "ss" => slide_out(fx, Slide::Shift),
                    _ => fx.hammer_pull = true,
                }
            }
            "sib" => slide_in(fx, Slide::InFromBelow),
            "sia" => slide_in(fx, Slide::InFromAbove),
            "sou" => slide_out(fx, Slide::OutUp),
            "sod" => slide_out(fx, Slide::OutDown),
            "lht" => fx.left_hand_tap = true,
            "g" => fx.ghost = true,
            "ac" => fx.accent = Some(Accent::Normal),
            "hac" => fx.accent = Some(Accent::Heavy),
            "ten" => self.log.lost("tenuto marks are left out", self.here()),
            "tr" => {
                let speed = if p.values.len() > 1 {
                    p.number(1)?
                } else {
                    16.0
                };
                let speed = whole(speed, 2, 64)
                    .and_then(|n| NoteValue::from_denominator(n.into()))
                    .ok_or_else(|| {
                        Fault::new(p.place(1), "a trill's speed is 2, 4, 8, 16, 32 or 64")
                    })?;
                let fret = whole(p.number(0)?, 0, MAX_FRET)
                    .ok_or_else(|| Fault::new(p.place(0), "there is no such fret"))?;
                fx.trill = Some(Trill { fret, speed });
            }
            "pm" => fx.palm_mute = true,
            "st" => fx.staccato = true,
            "sti" => {
                fx.staccato = true;
                self.log
                    .note("staccatissimo is read as staccato", self.here());
            }
            "lr" => fx.let_ring = true,
            "x" => fx.dead = true,
            "t" | "-" => note.tie = true,
            "turn" => fx.ornament = Some(Ornament::Turn),
            "iturn" => fx.ornament = Some(Ornament::InvertedTurn),
            "umordent" => fx.ornament = Some(Ornament::UpperMordent),
            "lmordent" => fx.ornament = Some(Ornament::LowerMordent),
            "string" => {
                if p.values.is_empty() {
                    fx.string_number = true;
                } else {
                    self.log
                        .lost("the strings of pitched notes are left out", self.here());
                }
            }
            "b" | "be" => fx.bend = self.curve(p, p.name == "be")?,
            "lf" => fx.left_finger = Some(finger(p)?),
            "rf" => fx.right_finger = Some(finger(p)?),
            "acc" => *alter = p.one_of(0, &names::ACCIDENTALS)?,
            "slur" => self.slur(p)?,
            "hide" => self.log.note("hidden notes are shown", self.here()),
            "playbackvelocity"
            | "playbackvelocitygain"
            | "playbackstartoffset"
            | "durationpercent"
            | "playbackendoffset" => self.log.lost(
                "how a single note is played apart from its marks is left out",
                self.here(),
            ),
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// Whether this is the first note of a named pair (`h "a"` on both), the
    /// one a hammer-on or slide leaves. Pairs share the slurs' names, told
    /// apart by the property's.
    fn links(&mut self, p: &Word) -> Result<bool, Fault> {
        let name = format!("{} {}", p.name, p.text(0)?);
        let here = self.next_beat();
        let slurs = &mut self.state().slurs;
        if slurs.remove(&name).is_some() {
            return Ok(false);
        }
        slurs.insert(name, here);
        Ok(true)
    }

    /// Where the beat being read will stand.
    fn next_beat(&mut self) -> (usize, usize, usize) {
        let (bar, voice) = (self.bar, self.voice);
        let beats = self.state().bars[bar].voices[voice].beats.len();
        (bar, voice, beats)
    }

    /// A slur from one note to another, both with its name: OxiGuitar has it
    /// on every beat from the first to the one before the last.
    fn slur(&mut self, p: &Word) -> Result<(), Fault> {
        let name = p.text(0)?.to_owned();
        let (last_bar, voice, last_beat) = self.next_beat();
        let staff = self.state();
        let Some((bar, from_voice, beat)) = staff.slurs.remove(&name) else {
            staff.slurs.insert(name, (last_bar, voice, last_beat));
            return Ok(());
        };
        if from_voice != voice {
            self.log
                .lost("slurs from voice to voice are left out", self.here());
            return Ok(());
        }
        for (b, bar_state) in staff
            .bars
            .iter_mut()
            .enumerate()
            .take(last_bar + 1)
            .skip(bar)
        {
            let Some(v) = bar_state.voices.get_mut(voice) else {
                continue;
            };
            let from = if b == bar { beat } else { 0 };
            for beat in v.beats.iter_mut().skip(from) {
                beat.slur = true;
            }
        }
        Ok(())
    }

    fn here_at(&mut self) -> At {
        let (bar, voice, beat) = self.next_beat();
        At {
            track: self.track,
            staff: self.staff,
            bar,
            voice,
            beat,
        }
    }

    fn beat_property(&mut self, p: &Word, draft: &mut Draft) -> Result<(), Fault> {
        use StrokeDirection::{Down, Up};
        let at = self.here_at();
        let beat = &mut draft.beat;
        let fx = &mut beat.effects;
        match p.name.as_str() {
            "f" => fx.fade = Some(Fade::In),
            "fo" => fx.fade = Some(Fade::Out),
            "vs" => fx.fade = Some(Fade::Swell),
            "v" => fx.bridge_vibrato = Some(Vibrato::Slight),
            "vw" => fx.bridge_vibrato = Some(Vibrato::Wide),
            "s" => fx.technique = Some(BeatTechnique::Slap),
            "p" => fx.technique = Some(BeatTechnique::Pop),
            "tt" => fx.technique = Some(BeatTechnique::Tap),
            "psu" => fx.pick_scrape = Some(Up),
            "psd" => fx.pick_scrape = Some(Down),
            "d" => beat.duration.dots = 1,
            "dd" => beat.duration.dots = 2,
            "su" => fx.pick_stroke = Some(Up),
            "sd" => fx.pick_stroke = Some(Down),
            "cre" => beat.hairpin = Some(Hairpin::Crescendo),
            "dec" => beat.hairpin = Some(Hairpin::Decrescendo),
            "spd" => self.pedal(at, Pedal::Down),
            "spu" => self.pedal(at, Pedal::Up),
            // At the beat's end, which is the next one's start.
            "spe" => self.pedal(
                At {
                    beat: at.beat + 1,
                    ..at
                },
                Pedal::Up,
            ),
            // Still down.
            "sph" => {}
            "slashed" => beat.slash = true,
            "ds" => fx.dead_slap = true,
            "glpf" => fx.golpe = Some(Golpe::Finger),
            "glpt" => fx.golpe = Some(Golpe::Thumb),
            "waho" => fx.wah = Some(Wah::Open),
            "wahc" => fx.wah = Some(Wah::Closed),
            "legatoorigin" => beat.slur = true,
            "tu" => draft.tuplet = tuplet(p)?,
            "txt" => p.text(0)?.clone_into(&mut beat.text),
            "lyrics" => {
                let two = p.values.len() > 1;
                let line = if two { p.number(0)? } else { 0.0 };
                let line = line.clamp(0.0, 15.0) as usize;
                let text = p.text(usize::from(two))?.trim().to_owned();
                self.state().syllables.push((line, at, text));
            }
            "tb" | "tbe" => fx.whammy = self.curve(p, p.name == "tbe")?,
            "bu" | "bd" => {
                let ticks = p.values.first().map(|_| p.number(0)).transpose()?;
                draft.strum = Some((if p.name == "bu" { Up } else { Down }, ticks));
            }
            "au" => fx.arpeggio = Some(Up),
            "ad" => fx.arpeggio = Some(Down),
            "ch" => beat.chord = Some(self.chord_named(p.text(0)?)),
            "gr" => {
                let on_beat = match p.values.first() {
                    Some(_) => p.one_of(
                        0,
                        &[
                            ("onbeat", true),
                            ("ob", true),
                            ("beforebeat", false),
                            ("bb", false),
                            ("bendgrace", false),
                            ("b", false),
                        ],
                    )?,
                    None => false,
                };
                beat.grace = Some(if on_beat {
                    GraceKind::OnBeat
                } else {
                    GraceKind::BeforeBeat
                });
            }
            "dy" => {
                let name = p.text(0)?;
                let dynamic = match names::value(&names::DYNAMICS, name) {
                    Some(dynamic) => dynamic,
                    None => {
                        let nearest = p.one_of(0, &names::OTHER_DYNAMICS)?;
                        self.log.note(
                            "dynamics OxiGuitar lacks are the nearest it has",
                            self.here(),
                        );
                        nearest
                    }
                };
                fx.dynamic = Some(dynamic);
                let voice = self.voice;
                self.state().voices[voice].0.current = dynamic;
            }
            "tempo" => {
                let label = match p.values.get(1).map(|v| &v.what) {
                    Some(What::Quoted(label)) => label,
                    _ => "",
                };
                self.tempo(Moment::Beat(at), p.number(0)?, label);
            }
            "tp" => {
                // Beams across the stem, or in older texts the note value.
                let value = match p.number(0)? {
                    1.0 | 8.0 => Some(NoteValue::Eighth),
                    2.0 | 16.0 => Some(NoteValue::Sixteenth),
                    3.0 | 32.0 => Some(NoteValue::ThirtySecond),
                    4.0 => Some(NoteValue::SixtyFourth),
                    5.0 => Some(NoteValue::OneTwentyEighth),
                    0.0 => None,
                    _ => {
                        return Err(Fault::new(
                            p.place(0),
                            "tremolo picking has from 1 to 5 beams",
                        ));
                    }
                };
                fx.tremolo_picking = value;
                if value.is_none() || matches!(p.text(1), Ok("buzzroll" | "buzzRoll")) {
                    self.log.lost("buzz rolls are left out", self.here());
                }
            }
            "barre" => {
                let half = p.values.len() > 1 && p.one_of(1, &[("full", false), ("half", true)])?;
                beat.barre = whole(p.number(0)?, 1, MAX_FRET).map(|fret| Barre { fret, half });
            }
            "rasg" => fx.rasgueado = Some(p.one_of(0, &names::RASGUEADOS)?),
            "ot" => beat.ottava = p.one_of(0, &names::OTTAVAS)?,
            "fermata" => {
                let kind = p.one_of(0, &names::FERMATAS)?;
                let length = p.number(1).unwrap_or(0.0) as f32;
                let position = Ratio::ZERO;
                self.fermatas.push((
                    at,
                    Fermata {
                        position,
                        kind,
                        length,
                    },
                ));
            }
            "beam" => match names::value(&names::BEAMINGS, p.text(0)?) {
                Some(beaming) => beat.beaming = beaming,
                None => {
                    p.one_of(0, &[("invert", ()), ("up", ()), ("down", ())])?;
                    self.looks();
                }
            },
            "instrument" if at.bar == 0 && at.beat == 0 => self.instrument(p)?,
            "bank" => self.bank(p)?,
            "volume" | "balance" | "instrument" => self.log.lost(
                "changes of volume, balance or sound inside a track are left out",
                self.here(),
            ),
            _ => self.looks(),
        }
        Ok(())
    }

    fn pedal(&mut self, at: At, pedal: Pedal) {
        self.pedals
            .push((at.track, at.staff, Moment::Beat(at), pedal));
    }

    /// The track's chord of this name: its diagram, or a name alone.
    fn chord_named(&mut self, name: &str) -> usize {
        let chords = &mut self.tracks[self.track].track.chords;
        let known = chords
            .iter()
            .position(|c| c.name.eq_ignore_ascii_case(name));
        known.unwrap_or_else(|| {
            chords.push(ChordDiagram {
                name: name.to_owned(),
                first_fret: 1,
                frets: Vec::new(),
            });
            chords.len() - 1
        })
    }

    /// A bend or whammy curve: heights spread evenly, or places and heights
    /// (`exact`). A curve that never leaves zero is none.
    fn curve(&mut self, p: &Word, exact: bool) -> Result<Option<Bend>, Fault> {
        let numbers: Vec<f64> = p
            .values
            .iter()
            .filter_map(|v| match v.what {
                What::Number(n) => Some(n),
                _ => None,
            })
            .collect();
        if exact && !numbers.len().is_multiple_of(2) {
            return Err(Fault::new(
                p.at,
                format!("\"{}\" has a place and a height for every point", p.name),
            ));
        }
        // How a curve eases has no place in the score; what kind it is shows
        // in its points.
        if p.values.iter().any(
            |v| matches!(&v.what, What::Word(w) | What::Quoted(w) if w == "gradual" || w == "fast"),
        ) {
            self.looks();
        }
        let mut points: Vec<(i64, f64)> = if exact {
            numbers
                .as_chunks::<2>()
                .0
                .iter()
                .map(|[at, height]| (at.round().clamp(0.0, 60.0) as i64, *height))
                .collect()
        } else {
            let step = BEND_STEPS / (numbers.len() as i64 - 1).max(1);
            (0..).map(|i| i * step).zip(numbers).collect()
        };
        points.truncate(BEND_STEPS as usize);
        points.sort_by_key(|(at, _)| *at);
        let points: Vec<BendPoint> = points
            .into_iter()
            .map(|(at, height)| BendPoint {
                offset: Ratio::new(at, BEND_STEPS).unwrap_or(Ratio::ZERO),
                cents: (height * QUARTER_TONE).round().clamp(-2400.0, 2400.0) as i32,
            })
            .collect();
        let bends = points.iter().any(|p| p.cents != 0);
        Ok(bends.then_some(Bend { points }))
    }
}

/// `tu 3` or `tu 5 4`.
fn tuplet(p: &Word) -> Result<Option<Tuplet>, Fault> {
    let wrong = |i| {
        Fault::new(
            p.place(i),
            "a tuplet is a number of notes, such as tu 3, or two, such as tu 5 4",
        )
    };
    let notes = whole(p.number(0)?, 1, 255).ok_or_else(|| wrong(0))?;
    let in_time_of = if p.values.len() > 1 {
        whole(p.number(1)?, 1, 255).ok_or_else(|| wrong(1))?
    } else {
        match notes {
            3 => 2,
            5..=7 => 4,
            9..=12 => 8,
            _ => return Err(wrong(0)),
        }
    };
    Ok((notes != in_time_of).then_some(Tuplet { notes, in_time_of }))
}

/// 1 the thumb to 5 the little finger; from 0 in the score.
fn finger(p: &Word) -> Result<u8, Fault> {
    whole(p.number(0)?, 1, 5)
        .map(|n| n - 1)
        .ok_or_else(|| Fault::new(p.place(0), "fingers go from 1, the thumb, to 5"))
}

/// Where a harmonic is touched: frets above the note, an octave's 12 unless
/// the text says.
fn touched(p: &Word) -> Result<f64, Fault> {
    let frets = if p.values.is_empty() {
        12.0
    } else {
        p.number(0)?
    };
    Ok(if frets > 0.0 { frets.min(48.0) } else { 12.0 })
}

/// The semitones a harmonic touched `frets` above the note sounds above it.
fn above(frets: f64) -> u8 {
    HARMONICS
        .iter()
        .find(|(touched, _)| (touched - frets).abs() < 0.26)
        .map_or(frets.round() as u8, |(_, semitones)| *semitones)
}

/// Where the nodes of a string are, in frets, and how far above it they
/// sound; the first place of a height is the one written.
pub(crate) const HARMONICS: [(f64, u8); 15] = [
    (12.0, 12),
    (7.0, 19),
    (19.0, 19),
    (5.0, 24),
    (24.0, 24),
    (4.0, 28),
    (9.0, 28),
    (16.0, 28),
    (3.2, 31),
    (2.7, 34),
    (5.8, 34),
    (9.6, 34),
    (14.7, 34),
    (2.4, 36),
    (8.2, 36),
];

/// The note value nearest to a time in ticks.
fn nearest_value(ticks: f64) -> NoteValue {
    const VALUES: [NoteValue; 8] = [
        NoteValue::Whole,
        NoteValue::Half,
        NoteValue::Quarter,
        NoteValue::Eighth,
        NoteValue::Sixteenth,
        NoteValue::ThirtySecond,
        NoteValue::SixtyFourth,
        NoteValue::OneTwentyEighth,
    ];
    let distance = |v: &NoteValue| (v.length().to_f64() * WHOLE_NOTE - ticks).abs();
    VALUES
        .into_iter()
        .min_by(|a, b| distance(a).total_cmp(&distance(b)))
        .unwrap_or(NoteValue::ThirtySecond)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn harmonics_sound_where_their_nodes_do() {
        assert_eq!(above(12.0), 12);
        assert_eq!(above(7.0), 19);
        assert_eq!(above(2.4), 36);
        // No node there: as many semitones as frets.
        assert_eq!(above(13.0), 13);
    }

    #[test]
    fn strums_take_the_nearest_value() {
        assert_eq!(nearest_value(60.0), NoteValue::SixtyFourth);
        assert_eq!(nearest_value(131.0), NoteValue::ThirtySecond);
        assert_eq!(nearest_value(f64::NAN), NoteValue::Whole);
    }
}
