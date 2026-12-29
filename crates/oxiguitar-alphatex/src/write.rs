// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mateus Rocha de Paula and the OxiGuitar contributors

//! OxiGuitar's score as alphaTex: what [`crate::read()`] and alphaTab make
//! of the text is the score again, wherever alphaTex can hold it, and what
//! it can't is named.
//!
//! The text is meant to be read and changed by hand: what alphaTex assumes
//! by itself isn't written, a duration only where it changes, and every bar
//! has a line.

mod beats;

use std::collections::HashMap;
use std::fmt::Write as _;

use oxiguitar_model::{
    Bar, Clef, Color, KeySignature, MasterBar, Mix, NotePlace, NoteValue, Pitch, Ratio, Score,
    Staff, TimeSignature, Track, TripletFeel, Tuplet, Voice,
};

use crate::log::{Log, place};
use crate::names::{self, Sign};
use crate::read::is_blank;
use crate::{Hidden, Written, lyrics};

/// Writes `score`: a whole song, or with `copy` some bars that hide what it
/// says.
pub(crate) fn text(score: &Score, copy: Option<Hidden>) -> Written {
    let mut writer = Writer {
        score,
        copy,
        out: String::new(),
        log: Log::default(),
        marks: HashMap::new(),
        lasting: None,
    };
    writer.score();
    Written {
        text: writer.out,
        losses: writer.log.into_entries(),
    }
}

/// A beat, by its track, staff, bar, voice and place in the voice.
type At = [usize; 5];

struct Writer<'a> {
    score: &'a Score,
    /// It is a copy of some bars, and what is hidden of it.
    copy: Option<Hidden>,
    out: String,
    log: Log,
    /// Properties that beats carry for the whole song, such as a tempo.
    marks: HashMap<At, Vec<String>>,
    /// The duration beats have until the text says another; `None` where the
    /// text should say it.
    lasting: Option<(NoteValue, Option<Tuplet>)>,
}

/// A staff being written.
struct Part<'a> {
    number: [usize; 2],
    track: &'a Track,
    staff: &'a Staff,
    clefs: Clefs,
}

/// How the octaves a staff is written in are said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Clefs {
    /// Semitones the staff is written above where it sounds, but for its
    /// clefs' own octaves.
    above: i32,
    /// The staff's octave is in `above`: a clef without it says so.
    octave: bool,
}

impl Writer<'_> {
    /// `\name` with its arguments, on a line of its own.
    fn tag(&mut self, name: &str, arguments: &str) {
        self.out.push('\\');
        self.out.push_str(name);
        if !arguments.is_empty() {
            self.out.push(' ');
            self.out.push_str(arguments);
        }
        self.out.push('\n');
    }

    fn score(&mut self) {
        self.header();
        self.place_marks();
        for (t, track) in self.score.tracks.iter().enumerate() {
            self.track(t, track);
        }
        if self.score.tracks.is_empty() {
            // alphaTex has no song without a track: its bars go on one.
            let staff = Staff {
                tuning: Staff::standard_guitar_tuning(),
                bars: vec![Bar::default(); self.score.master_bars.len()],
                ..Staff::default()
            };
            let track = Track {
                staves: vec![staff],
                ..Track::default()
            };
            self.track(0, &track);
        }
    }

    fn header(&mut self) {
        let info = &self.score.info;
        let notices = info.notices.join("\n");
        let notices = notices.trim_end().to_owned();
        for (name, text) in [
            ("title", &info.title),
            ("subtitle", &info.subtitle),
            ("artist", &info.artist),
            ("album", &info.album),
            ("words", &info.words),
            ("music", &info.music),
            ("copyright", &info.copyright),
            ("tab", &info.transcriber),
            ("instructions", &info.instructions),
            ("notices", &notices),
        ] {
            if !text.is_empty() {
                self.tag(name, &quoted(text));
            }
        }
        if !self.score.layout.is_empty() {
            self.tag("systemsLayout", &list(&self.score.layout));
        }
        let bpm = self.score.initial_tempo;
        // A change at the very start is the tempo it starts in.
        let start = self.score.master_bars.first().and_then(|m| {
            let mut changes = m.tempo_changes.iter();
            changes.find(|c| c.position == Ratio::ZERO)
        });
        let (bpm, label) = match start {
            Some(c) => (c.bpm, &c.label),
            None => (bpm, &self.score.tempo_label),
        };
        let hidden = self.copy.unwrap_or_default();
        if hidden.bar_numbers {
            self.tag("defaultBarNumberDisplay", "hide");
        }
        if hidden.tempo {
            self.tag("tempo", &format!("({bpm} {} 0 hide)", quoted(label)));
        } else {
            self.tag("tempo", &tempo(bpm, label, None));
        }
    }

    /// Finds a beat for what happens inside bars: alphaTex has fermatas only
    /// on beats, and tempos exactly placed only there.
    fn place_marks(&mut self) {
        for (b, master) in self.score.master_bars.iter().enumerate() {
            for change in &master.tempo_changes {
                if change.linear {
                    self.log.lost(
                        "gradual tempo changes become sudden ones",
                        format!("bar {}", b + 1),
                    );
                }
                // The first staff's: every track's would say it again.
                if change.position != Ratio::ZERO
                    && let Some(at) = self.beat_at(b, change.position, true)
                {
                    let mark = format!("tempo {}", tempo(change.bpm, &change.label, None));
                    self.marks.entry(at).or_default().push(mark);
                }
            }
            for fermata in &master.fermatas {
                let kind = names::name(&names::FERMATAS, &fermata.kind).unwrap_or("medium");
                let mark = if fermata.length == 0.0 {
                    format!("fermata {kind}")
                } else {
                    format!("fermata ({kind} {})", fermata.length)
                };
                match self.beat_at(b, fermata.position, false) {
                    Some(at) => self.marks.entry(at).or_default().push(mark),
                    None => self.log.lost(
                        "fermatas where no beat starts are left out",
                        format!("bar {}", b + 1),
                    ),
                }
            }
        }
    }

    /// The first beat that starts at `position` of bar `bar`, in the first
    /// voice alone or in any.
    fn beat_at(&self, bar: usize, position: Ratio, first: bool) -> Option<At> {
        let tracks = self.score.tracks.iter().enumerate();
        let mut voices = tracks
            .flat_map(|(t, track)| track.staves.iter().enumerate().map(move |(s, x)| (t, s, x)))
            .filter_map(|(t, s, staff)| Some((t, s, staff.bars.get(bar)?)))
            .flat_map(|(t, s, bar)| {
                bar.voices
                    .iter()
                    .enumerate()
                    .filter(|(v, x)| *v == 0 || !is_silent(x))
                    .map(move |(v, x)| (t, s, v, x))
            })
            .take(if first { 1 } else { usize::MAX });
        voices.find_map(|(t, s, v, voice)| {
            let mut from = Ratio::ZERO;
            for (i, beat) in voice.beats.iter().enumerate() {
                if beat.grace.is_some() {
                    continue;
                }
                if from == position {
                    return Some([t, s, bar, v, i]);
                }
                from = from.checked_add(beat.duration.length()?)?;
            }
            None
        })
    }

    fn track(&mut self, t: usize, track: &Track) {
        self.out.push('\n');
        let names = if track.short_name.is_empty() {
            quoted(&track.name)
        } else {
            format!("({} {})", quoted(&track.name), quoted(&track.short_name))
        };
        let mut properties: Vec<String> = Vec::new();
        if track.color != Color::default() {
            let Color { r, g, b } = track.color;
            properties.push(format!("color \"#{r:02X}{g:02X}{b:02X}\""));
        }
        properties.push(if track.instrument.percussion {
            "instrument percussion".to_owned()
        } else {
            let program = track.instrument.midi_program;
            format!("instrument {}", names::instrument(program))
        });
        let usual = Mix::default();
        if track.mix.volume != usual.volume {
            properties.push(format!("volume {}", track.mix.volume * 16.0));
        }
        if track.mix.pan != usual.pan {
            properties.push(format!("balance {}", track.mix.pan * 8.0 + 8.0));
        }
        if track.mix.mute {
            properties.push("mute".to_owned());
        }
        if track.mix.solo {
            properties.push("solo".to_owned());
        }
        if !track.layout.is_empty() {
            properties.push(format!("systemsLayout {}", list(&track.layout)));
        }
        self.tag("track", &format!("{names} {{ {} }}", properties.join(" ")));
        for (s, staff) in track.staves.iter().enumerate() {
            self.staff([t, s], track, staff);
        }
    }

    fn staff(&mut self, number: [usize; 2], track: &Track, staff: &Staff) {
        let [t, s] = number;
        let here = format!("track {}", t + 1);
        let drums = track.instrument.percussion;
        let fretted = !drums && !staff.tuning.is_empty();
        if drums && staff.show_tablature {
            self.log.lost("drums have no tablature", &*here);
        }
        let tablature = staff.show_tablature && !drums;
        let usual = staff.show_standard && tablature == fretted;
        if s > 0 || !usual {
            let mut shown = Vec::new();
            if staff.show_standard || !tablature {
                shown.push("score");
            }
            if tablature {
                shown.push("tabs");
            }
            self.tag("staff", &format!("{{ {} }}", shown.join(" ")));
        }
        let guitar = matches!(track.instrument.midi_program, 24..=31);
        let hidden = self.copy.is_some_and(|h| h.tuning);
        if fretted {
            if hidden || !guitar || staff.tuning != Staff::standard_guitar_tuning() {
                let strings: Vec<String> = staff.tuning.iter().map(|p| string_name(*p)).collect();
                let hide = if hidden { " { hide }" } else { "" };
                self.tag("tuning", &format!("({}){hide}", strings.join(" ")));
            }
        } else if !drums && !has_notes(staff) {
            // Notes would say that they are pitches.
            self.tag("tuning", "none");
        }
        if staff.capo > 0 {
            self.tag("capo", &staff.capo.to_string());
        }
        if staff.fret_count != Staff::default().fret_count {
            self.log
                .lost("how many frets a neck has is left out", &*here);
        }
        let clefs = Clefs::of(staff);
        let octave_up = fretted && matches!(track.instrument.midi_program, 24..=39 | 43);
        if clefs.above != if octave_up { 12 } else { 0 } {
            self.tag("displayTranspose", &clefs.above.to_string());
        }
        if s == 0 {
            self.chords(track, &here);
            for line in &track.lyrics {
                let text = quoted(&lyrics::to_alphatex(&line.text, line.start_bar, staff));
                let arguments = match line.start_bar {
                    0 => text,
                    bar => format!("({bar} {text})"),
                };
                self.tag("lyrics", &arguments);
            }
        } else if used_chords(staff) {
            // Every staff has chords of its own.
            self.chords(track, &here);
        }

        let part = Part {
            number,
            track,
            staff,
            clefs,
        };
        let voices = staff.bars.iter().map(|b| used_voices(&b.voices)).max();
        let voices = voices.unwrap_or(0).max(1);
        for voice in 0..voices {
            if voices > 1 {
                self.tag("voice", "");
            }
            self.lasting = None;
            let mut loudness = beats::Loudness::default();
            for (b, bar) in staff.bars.iter().enumerate() {
                if voice == 0 {
                    self.bar_tags(&part, b, bar);
                }
                let beats = bar.voices.get(voice).filter(|v| {
                    let marked = |i| self.marks.contains_key(&[t, s, b, voice, i]);
                    !is_silent(v) || (0..v.beats.len()).any(marked)
                });
                let beats = beats.map_or(&[][..], |v| &v.beats);
                let mut line: Vec<String> = beats
                    .iter()
                    .enumerate()
                    .map(|(i, beat)| self.beat(&part, [t, s, b, voice, i], beat, &mut loudness))
                    .collect();
                if line.is_empty() && number == [0, 0] && voice == 0 && self.ends_empty(b) {
                    // An empty beat, or the bar would be left off the end.
                    line.push("()".to_owned());
                }
                line.push("|\n".to_owned());
                self.out.push_str(&line.join(" "));
            }
        }
    }

    /// Whether bar `b` is the last one and empty on every track.
    fn ends_empty(&self, b: usize) -> bool {
        let staves = self.score.tracks.iter().flat_map(|t| &t.staves);
        b > 0
            && b + 1 == self.score.master_bars.len()
            && staves
                .filter_map(|s| s.bars.get(b))
                .all(|bar| used_voices(&bar.voices) == 0)
    }

    fn chords(&mut self, track: &Track, here: &str) {
        for (i, chord) in track.chords.iter().enumerate() {
            let same = |c: &oxiguitar_model::ChordDiagram| c.name.eq_ignore_ascii_case(&chord.name);
            if let Some(first) = track.chords[..i].iter().find(|c| same(c)) {
                if first != chord {
                    self.log.lost(
                        "of several diagrams of one chord name the first is written",
                        here,
                    );
                }
                continue;
            }
            let mut arguments = quoted(&chord.name);
            for fret in &chord.frets {
                match fret {
                    Some(fret) => write!(arguments, " {fret}").unwrap_or_default(),
                    None => arguments.push_str(" x"),
                }
            }
            let mut properties = Vec::new();
            if chord.first_fret > 1 {
                properties.push(format!("firstFret {}", chord.first_fret));
            }
            // The song shows its diagrams at its start, not on its bars.
            if chord.frets.is_empty() || self.copy.is_some() {
                properties.push("showDiagram false".to_owned());
            }
            arguments = format!("({arguments})");
            if !properties.is_empty() {
                write!(arguments, " {{ {} }}", properties.join(" ")).unwrap_or_default();
            }
            self.tag("chord", &arguments);
        }
    }

    /// What a bar changes, before its notes.
    fn bar_tags(&mut self, part: &Part<'_>, b: usize, bar: &Bar) {
        let masters = &self.score.master_bars;
        let Some(master) = masters.get(b) else {
            return;
        };
        let before = b.checked_sub(1).and_then(|i| masters.get(i));
        if part.number == [0, 0] {
            self.master_tags(b, master, before);
        }
        let key = |m: Option<&MasterBar>| m.map_or(KeySignature::default(), |m| m.key_signature);
        if key(Some(master)) != key(before)
            && let Some(name) = names::name(&names::KEYS, &master.key_signature)
        {
            self.tag("ks", name);
        }
        let before = b.checked_sub(1).and_then(|i| part.staff.bars.get(i));
        let (sign, ottava) = part.clefs.say(bar.clef);
        let (sign_before, ottava_before) =
            before.map_or((Sign::Treble, "regular"), |bar| part.clefs.say(bar.clef));
        // Whether drums start with a treble clef or their own is open.
        let open = b == 0 && part.track.instrument.percussion;
        if sign != sign_before || open {
            let name = names::name(&names::CLEFS, &sign).unwrap_or("treble");
            self.tag("clef", name);
        }
        if ottava != ottava_before {
            self.tag("ottava", ottava);
        }
        if bar.simile.is_some()
            && let Some(name) = names::name(&names::SIMILES, &bar.simile)
        {
            self.tag("simile", name);
        }
        if bar.bar_color.is_some() || bar.bar_fill.is_some() {
            self.log
                .lost("colours of bars are left out", place(b, part.number[0]));
        }
    }

    fn master_tags(&mut self, b: usize, master: &MasterBar, before: Option<&MasterBar>) {
        let here = format!("bar {}", b + 1);
        if let Some(marker) = &master.marker {
            let text = quoted(&marker.text);
            if marker.letter.is_empty() {
                self.tag("section", &text);
            } else {
                self.tag("section", &format!("({} {text})", quoted(&marker.letter)));
            }
            if marker.color != Color::default() {
                self.log.lost("colours of sections are left out", &*here);
            }
        }
        let time = |m: Option<&MasterBar>| m.map_or(TimeSignature::COMMON, |m| m.time_signature);
        if time(Some(master)) != time(before) {
            let TimeSignature {
                numerator,
                denominator,
            } = master.time_signature;
            if numerator > 0 && denominator.is_power_of_two() {
                self.tag("ts", &format!("({numerator} {denominator})"));
            } else {
                self.log.lost(
                    "time signatures over anything but 1, 2, 4 … 128 are left out",
                    &*here,
                );
            }
        }
        if master.free_time {
            self.tag("ft", "");
        }
        let feel = |m: Option<&MasterBar>| m.map_or(TripletFeel::None, |m| m.triplet_feel);
        if feel(Some(master)) != feel(before)
            && let Some(name) = names::name(&names::TRIPLET_FEELS, &master.triplet_feel)
        {
            self.tag("tf", name);
        }
        for change in &master.tempo_changes {
            let position = change.position;
            let start = position == Ratio::ZERO;
            if (start && b > 0) || (!start && self.beat_at(b, position, true).is_none()) {
                let length = master.expected_length().unwrap_or(Ratio::ONE);
                let part = position.checked_div(length).map_or(0.0, Ratio::to_f64);
                let part = (!start).then_some(part);
                self.tag("tempo", &tempo(change.bpm, &change.label, part));
            }
        }
        if master.repeat_start {
            self.tag("ro", "");
        }
        if master.alternate_endings != 0 {
            let endings: Vec<u8> = (1..=16)
                .filter(|n| master.alternate_endings & (1 << (n - 1)) != 0)
                .collect();
            self.tag("ae", &list(&endings));
        }
        if let Some(times) = master.repeat_end {
            self.tag("rc", &times.to_string());
        }
        for direction in &master.directions {
            if let Some(name) = names::name(&names::DIRECTIONS, direction) {
                self.tag("jump", name);
            }
        }
        if master.double_bar {
            self.tag("db", "");
        }
        if master.bar_color.is_some() || master.bar_fill.is_some() {
            self.log.lost("colours of bars are left out", here);
        }
    }
}

impl Clefs {
    fn of(staff: &Staff) -> Clefs {
        let above = i32::from(staff.transposition);
        // The first clef that can say it has an octave decides for the rest.
        let low = staff.bars.iter().find_map(|b| match b.clef {
            Clef::Treble8vb | Clef::Bass8vb => Some(true),
            Clef::Treble | Clef::Bass => Some(false),
            _ => None,
        });
        // The reader takes an octave to be the clef's from 12 to 23
        // semitones; elsewhere every clef says its own.
        let octave = low == Some(true) && (0..12).contains(&above);
        Clefs {
            above: above + if octave { 12 } else { 0 },
            octave,
        }
    }

    /// The clef's sign, and its octave where the staff doesn't have it.
    fn say(self, clef: Clef) -> (Sign, &'static str) {
        let (sign, low) = match clef {
            Clef::Treble => (Sign::Treble, false),
            Clef::Treble8vb => (Sign::Treble, true),
            Clef::Bass => (Sign::Bass, false),
            Clef::Bass8vb => (Sign::Bass, true),
            // No octave to say, so nothing to say it about.
            Clef::Alto => return (Sign::Alto, "regular"),
            Clef::Tenor => return (Sign::Tenor, "regular"),
            Clef::Neutral => return (Sign::Neutral, "regular"),
        };
        let ottava = match (low, self.octave) {
            (true, false) => "8vb",
            (false, true) => "8va",
            _ => "regular",
        };
        (sign, ottava)
    }
}

/// Whether a voice has nothing but empty beats, as good as none.
fn is_silent(voice: &Voice) -> bool {
    voice.beats.iter().all(is_blank)
}

/// How many voices are used, the empty ones before the last included.
fn used_voices(voices: &[Voice]) -> usize {
    voices
        .iter()
        .rposition(|v| !is_silent(v))
        .map_or(0, |i| i + 1)
}

fn all_beats(staff: &Staff) -> impl Iterator<Item = &oxiguitar_model::Beat> {
    let voices = staff.bars.iter().flat_map(|b| &b.voices);
    voices.flat_map(|v| &v.beats)
}

fn has_notes(staff: &Staff) -> bool {
    all_beats(staff).any(|b| !b.notes.is_empty())
}

fn used_chords(staff: &Staff) -> bool {
    all_beats(staff).any(|b| b.chord.is_some())
}

/// An open string as `\tuning` has it. alphaTex's octaves start at C0.
fn string_name(pitch: Pitch) -> String {
    Pitch(pitch.0.max(12)).name()
}

/// `(1 2 3)`, or one number alone.
fn list(numbers: &[u8]) -> String {
    let words: Vec<String> = numbers.iter().map(u8::to_string).collect();
    match &words[..] {
        [one] => one.clone(),
        _ => format!("({})", words.join(" ")),
    }
}

/// A tempo's arguments; `part` is where in the bar, from 0 to 1.
fn tempo(bpm: f64, label: &str, part: Option<f64>) -> String {
    match part {
        Some(part) => format!("({bpm} {} {part})", quoted(label)),
        None if label.is_empty() => bpm.to_string(),
        None => format!("({bpm} {})", quoted(label)),
    }
}

/// A text in quotes.
fn quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\0' => {}
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A string and fret for `pitch` on a staff whose notes have both: the
/// highest free string that reaches it.
fn on_a_string(staff: &Staff, pitch: Pitch, taken: &[u8]) -> Option<NotePlace> {
    (1..=u8::try_from(staff.tuning.len()).ok()?)
        .filter(|string| !taken.contains(string))
        .find_map(|string| {
            let open = staff.pitch_of(string, 0)?;
            let fret = pitch.0.checked_sub(open.0)?;
            (fret <= staff.fret_count).then_some(NotePlace::Fretted { string, fret })
        })
}
