// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mateus Rocha de Paula and the OxiGuitar contributors

//! The bars of the text as OxiGuitar's score.
//!
//! A song is written staff by staff: each staff's bars from the first on,
//! then its next voice's. Tags move the reader (`\track`, `\staff`,
//! `\voice`), describe the staff or the bar, or the whole song. What only
//! the finished song settles (positions, tunings' octaves, lyrics) waits for
//! `finish`; a beat and its notes are `beats`' work.

mod beats;
mod finish;

pub(crate) use beats::HARMONICS;
pub(crate) use finish::{is_blank, repeated};

use std::collections::HashMap;

use oxiguitar_model::{
    ChordDiagram, Color, Dynamic, KeySignature, LyricLine, Marker, MasterBar, NoteValue, Pitch,
    Ratio, Score, Simile, Staff, TimeSignature, Track, Tuplet, Voice,
};

use crate::log::{Log, place};
use crate::names::{self, Sign};
use crate::parser::{self, Parser, Tag, What, Word};
use crate::{Fault, Hidden, Imported, drums, grammar};

/// More tracks, bars (counted for every staff) or beats than any song has: a
/// short text can ask for billions (`*999999999`).
const MAX_STAVES: usize = 256;
const MAX_BARS: usize = 200_000;
const MAX_BEATS: usize = 500_000;
/// The voices OxiGuitar has.
const VOICES: usize = 4;
/// The strings OxiGuitar's other readers take.
const MAX_STRINGS: usize = 10;
const MAX_FRET: u8 = 99;

pub(crate) fn score(text: &str) -> Result<Imported, Fault> {
    let mut reader = Reader::default();
    reader.start_track();
    let mut parser = Parser::new(text);
    while let Some(bar) = parser.bar()? {
        reader.bar(&bar)?;
    }
    if reader.masters.is_empty() {
        reader.open_bar(0)?;
    }
    let (score, hidden, log) = finish::score(reader);
    Ok(Imported {
        score,
        hidden,
        log: log.into_entries(),
    })
}

/// How a staff's notes are written; the first note decides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Written {
    /// `3.2`: a fret and a string.
    Fretted,
    /// `C4`.
    Pitched,
    /// `38` or `"Snare (hit)"`.
    Drums,
}

/// Where a beat is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct At {
    track: usize,
    staff: usize,
    bar: usize,
    voice: usize,
    beat: usize,
}

/// A bar of a staff being read.
#[derive(Clone, Debug, Default)]
struct StaffBar {
    sign: Option<Sign>,
    /// Octaves the clef says the music sounds above where it is written.
    clef_octaves: i32,
    key: KeySignature,
    simile: Option<Simile>,
    voices: Vec<Voice>,
}

/// The dynamics of a voice as it is read.
#[derive(Clone, Copy, Debug, Default)]
struct Loudness {
    current: Dynamic,
}

/// What a voice sounded last, for the notes tied to it.
#[derive(Clone, Debug, Default)]
struct Sounded {
    /// The last fret of each string, and its bar.
    frets: HashMap<u8, (u8, usize)>,
    /// The last bar of each pitch.
    bars: HashMap<Pitch, usize>,
    /// The pitches of the last beat that had any.
    pitches: Vec<Pitch>,
}

#[derive(Debug, Default)]
struct StaffState {
    /// Its tuning, capo and strings; the bars wait in `bars`.
    staff: Staff,
    bars: Vec<StaffBar>,
    written: Option<Written>,
    /// The tuning is the text's own, not the instrument's.
    own_tuning: bool,
    hides_tuning: bool,
    /// The strings are settled: the instrument's or its own.
    tuned: bool,
    /// Semitones it is written above where it sounds, if the text says.
    written_above: Option<i32>,
    /// Semitones it sounds above its strings and pitches.
    sounds_above: i32,
    /// Which notations the text asks for.
    shown: Option<Shown>,
    /// It sets a key somewhere.
    has_keys: bool,
    voices: [(Loudness, Sounded); VOICES],
    /// Slurs begun, by name: the bar, voice and beat.
    slurs: HashMap<String, (usize, usize, usize)>,
    /// Verses, by the bar they start in.
    lyrics: Vec<LyricLine>,
    /// Syllables written on their beats: line, voice, bar and beat.
    syllables: Vec<(usize, At, String)>,
}

#[derive(Clone, Copy, Debug, Default)]
struct Shown {
    standard: bool,
    tablature: bool,
    slash: bool,
}

#[derive(Debug, Default)]
struct TrackState {
    /// Its staves wait in `staves`.
    track: Track,
    staves: Vec<StaffState>,
}

/// Where in a bar something happens.
#[derive(Clone, Copy, Debug)]
enum Moment {
    /// A part of the bar's length.
    Part(usize, f64),
    Beat(At),
}

impl Moment {
    fn bar(self) -> usize {
        match self {
            Moment::Part(bar, _) => bar,
            Moment::Beat(at) => at.bar,
        }
    }
}

#[derive(Debug)]
struct Tempo {
    moment: Moment,
    bpm: f64,
    label: String,
}

#[derive(Debug, Default)]
struct Reader {
    log: Log,
    /// The header and the bars of a page.
    song: Score,
    hidden: Hidden,
    masters: Vec<MasterBar>,
    tracks: Vec<TrackState>,

    // Where the next notes go.
    track: usize,
    staff: usize,
    bar: usize,
    voice: usize,
    /// The bar the reader was in is over.
    bar_done: bool,
    /// The first `\track`, `\staff` and `\voice` may only name what is there
    /// from the start.
    named_track: bool,
    named_staff: bool,
    named_voice: bool,
    /// A `\voice` after a bar's notes is in the same bar, not from the
    /// staff's first bar on.
    voices_in_bars: bool,

    // What holds until it is changed.
    duration: Option<NoteValue>,
    tuplet: Option<Tuplet>,
    /// The grace notes being read have a duration of their own.
    grace_has_duration: bool,
    /// `C#4` says how it is spelled, not only what it is.
    spelled: Spelled,
    /// Names the text gives to drums, by their articulation's number.
    drum_names: HashMap<String, u8>,

    // What waits for the finished song.
    tempos: Vec<Tempo>,
    fermatas: Vec<(At, oxiguitar_model::Fermata)>,
    /// The pedal goes down or up.
    pedals: Vec<(usize, usize, Moment, oxiguitar_model::Pedal)>,

    /// Bars up to the last with a beat written, or that says something of
    /// its own.
    written_bars: usize,
    beats: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Spelled {
    #[default]
    AsWritten,
    ByKey,
}

impl StaffState {
    /// Gives a staff without a tuning of its own its instrument's strings,
    /// as alphaTab does: any instrument played by fret has a guitar's
    /// unless it has its own.
    fn settle_strings(&mut self, program: u8) {
        if self.tuned {
            return;
        }
        let strings: &[u8] = match (self.written, program) {
            (Some(Written::Pitched | Written::Drums), _) => &[],
            (_, 32..=39) => {
                // And a bass its clef.
                if let Some(first) = self.bars.first_mut() {
                    first.sign.get_or_insert(Sign::Bass);
                }
                &[43, 38, 33, 28]
            }
            (_, 40 | 44 | 45 | 48..=51) => &[52, 57, 50, 43],
            (_, 41) => &[57, 50, 43, 36],
            (_, 42) => &[45, 38, 31, 24],
            (_, 43) => &[43, 38, 33, 28],
            (_, 105) => &[50, 47, 43, 38, 55],
            (_, 106) => &[57, 52, 45],
            (_, 107) => &[52, 45, 38, 31],
            (_, 110) => &[64, 57, 50, 43],
            (Some(Written::Fretted), _) | (None, 15 | 24..=31) => &[64, 59, 55, 50, 45, 40],
            // The first note says whether it has strings.
            (None, _) => return,
        };
        self.staff.tuning = strings.iter().copied().map(Pitch).collect();
        self.tuned = true;
    }
}

impl Reader {
    fn here(&self) -> String {
        place(self.bar, self.track)
    }

    fn track_name(&self) -> String {
        format!("track {}", self.track + 1)
    }

    fn state(&mut self) -> &mut StaffState {
        &mut self.tracks[self.track].staves[self.staff]
    }

    fn bar(&mut self, node: &parser::Bar) -> Result<(), Fault> {
        let at = node
            .tags
            .first()
            .map(|t| t.word.at)
            .or(node.beats.first().map(|b| b.at))
            .unwrap_or(0);
        self.tags(&node.tags, at)?;
        let (bar, voice) = (self.bar, self.voice);
        if voice < VOICES {
            let voices = &mut self.state().bars[bar].voices;
            voices.resize(voices.len().max(voice + 1), Voice::default());
            let program = self.program();
            self.state().settle_strings(program);
            for beat in &node.beats {
                self.beat(beat)?;
            }
        } else {
            self.log.lost(
                "OxiGuitar has four voices: the others are left out",
                self.here(),
            );
        }
        if !self.voices_in_bars {
            self.bar += 1;
            self.bar_done = true;
        } else if node.closed {
            self.bar += 1;
            self.voice = 0;
            self.named_voice = false;
            self.bar_done = true;
        }
        Ok(())
    }

    /// The tags before a bar's notes, after which the bar is there.
    fn tags(&mut self, tags: &[Tag], at: usize) -> Result<(), Fault> {
        // Bar tags before the first `\track` are about the first bar too, so
        // the first bar's wait until the tags have led to it.
        let first = self.masters.is_empty();
        let mut waiting: Vec<&Word> = Vec::new();
        let mut open = false;
        let mut new_voice = false;
        for tag in tags {
            let word = &tag.word;
            match tag.group {
                grammar::Group::Score => self.score_tag(word)?,
                grammar::Group::Staff => self.staff_tag(tag)?,
                grammar::Group::Structure => {
                    let starts = match word.name.as_str() {
                        "track" => self.named_track || !self.masters.is_empty(),
                        "staff" => self.named_staff || !self.state().bars.is_empty(),
                        _ => false,
                    };
                    if starts && !waiting.is_empty() {
                        // An empty track or staff, whose bar they are about.
                        self.open_bar(at)?;
                        for word in waiting.drain(..) {
                            self.bar_tag(word)?;
                        }
                    }
                    self.structure_tag(tag)?;
                    new_voice |= word.name == "voice";
                    open = false;
                }
                grammar::Group::Bar if first && self.masters.is_empty() => waiting.push(word),
                grammar::Group::Bar => {
                    if !open {
                        self.next_bar(new_voice, at)?;
                        open = true;
                    }
                    self.bar_tag(word)?;
                }
            }
        }
        if !open {
            self.next_bar(new_voice, at)?;
        }
        for word in waiting {
            self.bar_tag(word)?;
        }
        Ok(())
    }

    fn next_bar(&mut self, new_voice: bool, at: usize) -> Result<(), Fault> {
        if !new_voice && !self.bar_done {
            self.bar += 1;
        }
        self.open_bar(at)
    }

    /// Makes `self.bar` a bar that is there: itself, or a new one after the
    /// staff's last.
    fn open_bar(&mut self, at: usize) -> Result<(), Fault> {
        let bar = self.bar;
        let bars = &mut self.state().bars;
        if bar < bars.len() {
            return Ok(());
        }
        // A bar goes on with the clef and key of the one before.
        let new = bars.last().map_or_else(StaffBar::default, |b| StaffBar {
            simile: None,
            voices: Vec::new(),
            ..b.clone()
        });
        bars.push(new);
        let count = bars.len();
        self.bar = count - 1;
        if count > self.masters.len() {
            let master = self.masters.last().map(|m| MasterBar {
                time_signature: m.time_signature,
                triplet_feel: m.triplet_feel,
                ..MasterBar::default()
            });
            self.masters.push(master.unwrap_or_default());
        }
        let staves: usize = self.tracks.iter().map(|t| t.staves.len()).sum();
        if staves.saturating_mul(self.masters.len()) > MAX_BARS {
            return Err(Fault::new(
                at,
                format!("the song has more than {MAX_BARS} bars"),
            ));
        }
        Ok(())
    }

    fn start_track(&mut self) {
        // The name comes with its tag; the sound is alphaTex's default, a
        // steel-string guitar, which is the model's too.
        self.tracks.push(TrackState::default());
        self.track = self.tracks.len() - 1;
        self.tuplet = None;
        self.start_staff();
    }

    fn start_staff(&mut self) {
        let drums = self.tracks[self.track].track.instrument.percussion;
        let staves = &mut self.tracks[self.track].staves;
        staves.push(StaffState {
            written: drums.then_some(Written::Drums),
            ..StaffState::default()
        });
        self.staff = staves.len() - 1;
        self.bar = 0;
        self.voice = 0;
    }

    fn structure_tag(&mut self, tag: &Tag) -> Result<(), Fault> {
        match tag.word.name.as_str() {
            "track" => {
                if self.named_track || !self.masters.is_empty() {
                    self.check_staves(tag.word.at)?;
                    self.start_track();
                }
                self.named_track = true;
                self.named_staff = false;
                self.named_voice = false;
                self.track_tag(tag)
            }
            "staff" => {
                if self.named_staff || !self.state().bars.is_empty() {
                    self.check_staves(tag.word.at)?;
                    self.start_staff();
                }
                self.named_staff = true;
                self.named_voice = false;
                self.show(&tag.properties);
                Ok(())
            }
            _ => {
                self.start_voice();
                Ok(())
            }
        }
    }

    fn check_staves(&self, at: usize) -> Result<(), Fault> {
        let staves: usize = self.tracks.iter().map(|t| t.staves.len()).sum();
        if staves < MAX_STAVES {
            return Ok(());
        }
        Err(Fault::new(
            at,
            format!("the song has more than {MAX_STAVES} staves"),
        ))
    }

    fn start_voice(&mut self) {
        let (bar, in_bars) = (self.bar, self.voices_in_bars);
        let empty = |b: &StaffBar| b.voices.first().is_none_or(|v| v.beats.is_empty());
        let bars = &self.state().bars;
        let nothing_yet = if in_bars {
            bars.get(bar).is_none_or(empty)
        } else {
            bars.is_empty() || (bars.len() == 1 && empty(&bars[0]))
        };
        if self.voice == 0 && !self.named_voice && nothing_yet {
            self.named_voice = true;
            return;
        }
        self.voice += 1;
        self.tuplet = None;
        if !in_bars {
            self.bar = 0;
        }
    }

    fn track_tag(&mut self, tag: &Tag) -> Result<(), Fault> {
        let track = &mut self.tracks[self.track].track;
        if !tag.word.values.is_empty() {
            tag.word.text(0)?.clone_into(&mut track.name);
        }
        if tag.word.values.len() > 1 {
            tag.word.text(1)?.clone_into(&mut track.short_name);
        }
        for p in &tag.properties {
            let track = &mut self.tracks[self.track].track;
            match p.name.as_str() {
                "color" => {
                    track.color = color(p.text(0)?).ok_or_else(|| {
                        Fault::new(p.place(0), "a colour is written as \"#RRGGBB\"")
                    })?;
                }
                "volume" => track.mix.volume = (p.number(0)? as f32 / 16.0).clamp(0.0, 1.0),
                "balance" => {
                    track.mix.pan = (p.number(0)? as f32 / 8.0 - 1.0).clamp(-1.0, 1.0);
                }
                "mute" => track.mix.mute = true,
                "solo" => track.mix.solo = true,
                "systemslayout" => track.layout = layout(p)?,
                "instrument" => self.instrument(p)?,
                "bank" => self.bank(p)?,
                _ => self.looks(),
            }
        }
        Ok(())
    }

    fn show(&mut self, properties: &[Word]) {
        if properties.is_empty() {
            return;
        }
        let mut shown = Shown::default();
        for p in properties {
            match p.name.as_str() {
                "score" => {
                    shown.standard = true;
                    if !p.values.is_empty() {
                        self.looks();
                    }
                }
                "tabs" => shown.tablature = true,
                "slash" => shown.slash = true,
                _ => {
                    shown.standard = true;
                    self.log.note(
                        "numbered notation is shown as standard notation",
                        self.track_name(),
                    );
                }
            }
        }
        self.state().shown = Some(shown);
    }

    /// alphaTab's own ways to draw a score, which say nothing about music.
    fn looks(&mut self) {
        self.log.note(
            "settings of alphaTab's own page (what is shown, and how) are passed over",
            "the song",
        );
    }

    fn bank(&mut self, p: &Word) -> Result<(), Fault> {
        if p.number(0)? != 0.0 {
            self.log.lost("MIDI banks are left out", self.track_name());
        }
        Ok(())
    }

    /// The track's sound: a General MIDI program, by number or name, or
    /// percussion.
    fn instrument(&mut self, p: &Word) -> Result<(), Fault> {
        let program = match p.values.first().map(|v| &v.what) {
            Some(What::Number(n)) => whole(*n, 0, 127),
            Some(What::Word(name) | What::Quoted(name)) => {
                if name.eq_ignore_ascii_case("percussion") {
                    self.percussion();
                    return Ok(());
                }
                Some(names::program(name).unwrap_or_else(|| {
                    // As alphaTab does.
                    self.log.lost(
                        format!("\"{name}\" is no General MIDI instrument: a piano stands in"),
                        self.track_name(),
                    );
                    0
                }))
            }
            None => None,
        };
        let program = program.ok_or_else(|| {
            Fault::new(
                p.place(0),
                "an instrument is a General MIDI program, from 0 to 127 or by name, or \"percussion\"",
            )
        })?;
        let track = &mut self.tracks[self.track];
        track.track.instrument.midi_program = program;
        track.track.instrument.percussion = false;
        for staff in &mut track.staves {
            staff.tuned = staff.own_tuning;
        }
        Ok(())
    }

    fn percussion(&mut self) {
        let track = &mut self.tracks[self.track];
        track.track.instrument.percussion = true;
        track.track.instrument.midi_program = 0;
        for staff in &mut track.staves {
            staff.written = Some(Written::Drums);
        }
    }

    fn score_tag(&mut self, word: &Word) -> Result<(), Fault> {
        let info = &mut self.song.info;
        let field = match word.name.as_str() {
            "title" => &mut info.title,
            "subtitle" => &mut info.subtitle,
            "artist" => &mut info.artist,
            "album" => &mut info.album,
            "words" => &mut info.words,
            "music" => &mut info.music,
            "copyright" => &mut info.copyright,
            "tab" => &mut info.transcriber,
            "instructions" => &mut info.instructions,
            "notices" => {
                info.notices = word.text(0)?.lines().map(str::to_owned).collect();
                return Ok(());
            }
            "systemslayout" => {
                self.song.layout = layout(word)?;
                return Ok(());
            }
            "defaultbarnumberdisplay" => {
                self.hidden.bar_numbers = word.text(0)?.eq_ignore_ascii_case("hide");
                self.looks();
                return Ok(());
            }
            _ => {
                self.looks();
                return Ok(());
            }
        };
        word.text(0)?.clone_into(field);
        if word.values.len() > 1 {
            self.looks();
        }
        Ok(())
    }

    fn staff_tag(&mut self, tag: &Tag) -> Result<(), Fault> {
        let word = &tag.word;
        match word.name.as_str() {
            "tuning" => self.tuning(tag)?,
            "capo" => {
                self.state().staff.capo = whole(word.number(0)?, 0, MAX_FRET)
                    .ok_or_else(|| Fault::new(word.place(0), "there is no such fret"))?;
            }
            "instrument" => self.instrument(word)?,
            "bank" => self.bank(word)?,
            "transpose" => self.state().sounds_above = semitones(word)?,
            "displaytranspose" => self.state().written_above = Some(semitones(word)?),
            "chord" => self.chord(tag)?,
            "lyrics" => {
                let (bar, text) = if word.values.len() > 1 {
                    (word.number(0)?, word.text(1)?)
                } else {
                    (0.0, word.text(0)?)
                };
                let start_bar = bar.clamp(0.0, MAX_BARS as f64) as usize;
                let text = text.to_owned();
                let voice = tag.properties.first().map_or(Ok(0.0), |p| p.number(0))?;
                if voice > 0.0 || self.staff > 0 {
                    self.log.lost(
                        "lyrics are sung by a track's first voice: the others' are left out",
                        self.track_name(),
                    );
                } else {
                    self.state().lyrics.push(LyricLine { start_bar, text });
                }
            }
            "articulation" => {
                let name = word.text(0)?;
                if word.values.len() > 1 {
                    let number = word.number(1)?;
                    let number = whole(number, 0, 127)
                        .filter(|n| drums::by_number(*n).is_some())
                        .ok_or_else(|| Fault::new(word.place(1), "there is no such drum"))?;
                    self.drum_names.insert(name.to_lowercase(), number);
                }
            }
            _ => self.looks(),
        }
        Ok(())
    }

    fn tuning(&mut self, tag: &Tag) -> Result<(), Fault> {
        let word = &tag.word;
        let mut strings: Vec<Pitch> = Vec::new();
        let mut hides = tag.properties.iter().any(|p| p.name == "hide");
        for i in 0..word.values.len() {
            let text = word.text(i)?;
            if ["piano", "none", "voice"].contains(&text.to_lowercase().as_str()) {
                let staff = self.state();
                staff.written = Some(Written::Pitched);
                staff.own_tuning = true;
                staff.tuned = true;
                staff.staff.tuning.clear();
                return Ok(());
            }
            match names::pitch(text).and_then(|(key, _)| u8::try_from(key).ok()) {
                Some(key) if key <= 127 => strings.push(Pitch(key)),
                // Older texts end with the tuning's name, or "hide".
                _ if text == "hide" || (i + 1 == word.values.len() && i > 0) => {
                    hides |= text == "hide";
                    self.looks();
                }
                _ => {
                    return Err(Fault::new(
                        word.place(i),
                        format!("\"{text}\" is not a string's pitch, such as E4 or Bb3"),
                    ));
                }
            }
        }
        if strings.len() > MAX_STRINGS {
            return Err(Fault::new(
                word.at,
                format!("OxiGuitar has at most {MAX_STRINGS} strings"),
            ));
        }
        if !tag.properties.is_empty() {
            self.looks();
        }
        let staff = self.state();
        staff.own_tuning = true;
        staff.hides_tuning = hides;
        staff.tuned = true;
        staff.staff.tuning = strings;
        Ok(())
    }

    fn program(&self) -> u8 {
        self.tracks[self.track].track.instrument.midi_program
    }

    fn chord(&mut self, tag: &Tag) -> Result<(), Fault> {
        let mut chord = ChordDiagram {
            name: tag.word.text(0)?.to_owned(),
            first_fret: 1,
            frets: Vec::new(),
        };
        for value in tag.word.values.iter().skip(1) {
            chord.frets.push(match &value.what {
                What::Number(n) => Some(
                    whole(*n, 0, MAX_FRET)
                        .ok_or_else(|| Fault::new(value.at, "there is no such fret"))?,
                ),
                What::Word(w) | What::Quoted(w) if w.eq_ignore_ascii_case("x") => None,
                _ => {
                    return Err(Fault::new(
                        value.at,
                        "a chord's strings are frets, or x for one not played",
                    ));
                }
            });
        }
        if chord.frets.len() > MAX_STRINGS {
            return Err(Fault::new(tag.word.at, "a chord of too many strings"));
        }
        for p in &tag.properties {
            match p.name.as_str() {
                "firstfret" => {
                    chord.first_fret = whole(p.number(0)?, 1, MAX_FRET).unwrap_or(1);
                }
                "showdiagram" if !switch(p) => chord.frets.clear(),
                "barre" => self.log.lost(
                    "the barres of chord diagrams are left out",
                    self.track_name(),
                ),
                _ => {}
            }
        }
        let chords = &mut self.tracks[self.track].track.chords;
        match chords
            .iter_mut()
            .find(|c| c.name.eq_ignore_ascii_case(&chord.name))
        {
            Some(same) => *same = chord,
            None => chords.push(chord),
        }
        Ok(())
    }

    fn bar_tag(&mut self, word: &Word) -> Result<(), Fault> {
        let bar = self.bar;
        // These are about the text or its recording, not the bar.
        if !["accidentals", "voicemode", "sync"].contains(&word.name.as_str()) {
            self.written_bars = self.written_bars.max(bar + 1);
        }
        let here = format!("bar {}", bar + 1);
        let master = &mut self.masters[bar];
        match word.name.as_str() {
            "ts" => {
                if word.values.len() < 2 {
                    master.time_signature = TimeSignature::COMMON;
                    return Ok(());
                }
                let lower = whole(word.number(1)?, 1, 128)
                    .filter(|d| d.is_power_of_two())
                    .ok_or_else(|| {
                        Fault::new(
                            word.place(1),
                            "a time signature's lower number is 1, 2, 4, 8, 16, 32, 64 or 128",
                        )
                    })?;
                let upper = whole(word.number(0)?, 1, 255)
                    .ok_or_else(|| Fault::new(word.place(0), "a bar has from 1 to 255 beats"))?;
                master.time_signature = TimeSignature {
                    numerator: upper,
                    denominator: lower,
                };
            }
            "ks" => {
                let key = word.one_of(0, &names::KEYS)?;
                let staff = self.state();
                staff.bars[bar].key = key;
                staff.has_keys = true;
            }
            "clef" => {
                let sign = match word.values.first().map(|v| &v.what) {
                    Some(What::Number(n)) => names::CLEF_NUMBERS
                        .iter()
                        .find(|(number, _)| f64::from(*number) == *n)
                        .map(|(_, sign)| *sign)
                        .ok_or_else(|| Fault::new(word.place(0), "there is no such clef"))?,
                    _ => word.one_of(0, &names::CLEFS)?,
                };
                self.state().bars[bar].sign = Some(sign);
            }
            "ottava" => {
                let ottava = word.one_of(0, &names::OTTAVAS)?;
                self.state().bars[bar].clef_octaves = ottava.map_or(0, |o| o.shift() / 12);
            }
            "tempo" => {
                let bpm = word.number(0)?;
                let mut label = "";
                let mut part = 0.0;
                let mut hide = false;
                for (i, value) in word.values.iter().enumerate().skip(1) {
                    match &value.what {
                        What::Number(n) => part = *n,
                        What::Word(w) if w == "hide" => hide = true,
                        _ => label = word.text(i)?,
                    }
                }
                if hide {
                    self.looks();
                }
                if bar == 0 && part == 0.0 {
                    self.hidden.tempo = hide;
                }
                self.tempo(Moment::Part(bar, part), bpm, label);
            }
            "ro" => master.repeat_start = true,
            "rc" => {
                let times = word.number(0)?;
                if times >= 2.0 {
                    master.repeat_end = Some(times.min(255.0) as u8);
                }
            }
            "ae" => {
                for i in 0..word.values.len() {
                    match whole(word.number(i)?, 1, 16) {
                        Some(n) => master.alternate_endings |= 1 << (n - 1),
                        None => self
                            .log
                            .lost("alternate endings after the 16th are left out", &*here),
                    }
                }
            }
            "section" => {
                let two = word.values.len() > 1;
                master.marker = Some(Marker {
                    letter: if two { word.text(0)? } else { "" }.to_owned(),
                    text: word.text(usize::from(two))?.to_owned(),
                    color: Color::default(),
                });
            }
            "tf" => {
                // Older texts have numbers, in the order of the words.
                master.triplet_feel = match word.values.first().map(|v| &v.what) {
                    Some(What::Number(n)) => {
                        let row = whole(*n, 0, 6).map(usize::from);
                        row.and_then(|i| names::TRIPLET_FEELS.get(i))
                            .map(|(_, feel)| *feel)
                            .ok_or_else(|| {
                                Fault::new(word.place(0), "there is no such triplet feel")
                            })?
                    }
                    _ => word.one_of(0, &names::TRIPLET_FEELS)?,
                };
            }
            "jump" => {
                let direction = word.one_of(0, &names::DIRECTIONS)?;
                if !master.directions.contains(&direction) {
                    master.directions.push(direction);
                }
            }
            "ft" => master.free_time = true,
            "db" => master.double_bar = true,
            "barlineright" if word.text(0)?.eq_ignore_ascii_case("lightlight") => {
                master.double_bar = true;
            }
            "barlineleft" | "barlineright" => {
                if !["automatic", "regular"].contains(&word.text(0)?.to_lowercase().as_str()) {
                    self.log
                        .lost("bar lines of other kinds are drawn as usual", here);
                }
            }
            "ac" => self.log.note("a pickup bar is a bar that isn't full", here),
            "simile" => {
                let simile = word.one_of(0, &names::SIMILES)?;
                self.state().bars[bar].simile = simile;
            }
            "spd" | "spu" => {
                let pedal = if word.name == "spd" {
                    oxiguitar_model::Pedal::Down
                } else {
                    oxiguitar_model::Pedal::Up
                };
                let moment = Moment::Part(bar, word.number(0)?);
                self.pedals.push((self.track, self.staff, moment, pedal));
            }
            // The pedal is still down: nothing changes.
            "sph" => {}
            "accidentals" => {
                self.spelled = word.one_of(
                    0,
                    &[("auto", Spelled::ByKey), ("explicit", Spelled::AsWritten)],
                )?;
            }
            "voicemode" => {
                self.voices_in_bars = word.one_of(0, &[("staffwise", false), ("barwise", true)])?;
            }
            "sync" => self.log.note(
                "the points that tie the song to a recording are passed over",
                "the song",
            ),
            "beaming" => self.log.lost(
                "beaming rules are left out: OxiGuitar beams by the time signature",
                here,
            ),
            _ => self.looks(),
        }
        Ok(())
    }

    fn tempo(&mut self, moment: Moment, bpm: f64, label: &str) {
        self.tempos.push(Tempo {
            moment,
            bpm: bpm.clamp(1.0, 2000.0),
            label: label.to_owned(),
        });
    }
}

/// `n` if it is a whole number from `low` to `high`.
fn whole(n: f64, low: u8, high: u8) -> Option<u8> {
    let fits = n.fract() == 0.0 && n >= f64::from(low) && n <= f64::from(high);
    fits.then_some(n as u8)
}

/// Whether a switch is on: by itself, or by its value.
fn switch(p: &Word) -> bool {
    match p.values.first().map(|v| &v.what) {
        Some(What::Number(n)) => *n != 0.0,
        Some(What::Word(w) | What::Quoted(w)) => !w.eq_ignore_ascii_case("false"),
        None => true,
    }
}

fn semitones(word: &Word) -> Result<i32, Fault> {
    let n = word.number(0)?;
    if n.abs() <= 48.0 {
        return Ok(n as i32);
    }
    Err(Fault::new(
        word.place(0),
        "a transposition goes at most four octaves up or down",
    ))
}

/// Bars a system.
fn layout(word: &Word) -> Result<Vec<u8>, Fault> {
    (0..word.values.len())
        .map(|i| {
            whole(word.number(i)?, 1, 255)
                .ok_or_else(|| Fault::new(word.place(i), "a system has from 1 to 255 bars"))
        })
        .collect()
}

/// `#RRGGBB`; what comes after, its transparency, is passed over.
fn color(text: &str) -> Option<Color> {
    let digits = text.strip_prefix('#')?;
    let short = digits.len() == 3 || digits.len() == 4;
    let channel = |i: usize| {
        if short {
            let digit = digits.get(i..=i)?;
            u8::from_str_radix(&digit.repeat(2), 16).ok()
        } else {
            u8::from_str_radix(digits.get(2 * i..2 * i + 2)?, 16).ok()
        }
    };
    (short || digits.len() == 6 || digits.len() == 8).then_some(())?;
    Some(Color {
        r: channel(0)?,
        g: channel(1)?,
        b: channel(2)?,
    })
}

/// A part of a bar as an exact place: to a thousandth of a quarter's
/// 960 ticks' worth, the grid alphaTab plays on.
fn exact(part: f64, length: Ratio) -> Ratio {
    const TICKS: i64 = 3840;
    let ticks = part.clamp(0.0, 1.0) * length.to_f64() * TICKS as f64;
    Ratio::new(ticks.round() as i64, TICKS).unwrap_or(Ratio::ZERO)
}
