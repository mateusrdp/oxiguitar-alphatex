// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mateus Rocha de Paula and the OxiGuitar contributors

//! What only the finished song settles: every staff as long as the song, the
//! octave each is written in, where changes inside a bar fall, lyrics.

use oxiguitar_model::{
    Bar, Beat, BeatKind, Clef, KeySignature, LyricLine, NotePlace, Pitch, Ratio, Score, Simile,
    Spelling, Staff, TempoChange, Track, Voice,
};

use super::{At, Moment, Reader, StaffBar, StaffState, TrackState, Written, exact};
use crate::log::{Log, place};
use crate::names::Sign;
use crate::{Hidden, lyrics};

pub(super) fn score(mut reader: Reader) -> (Score, Hidden, Log) {
    trim(&mut reader);
    let bars = reader.masters.len();
    for track in &mut reader.tracks {
        for staff in &mut track.staves {
            pad(staff, bars);
            staff.settle_strings(track.track.instrument.midi_program);
        }
    }
    let keys = keys(&reader.tracks, &mut reader.log);
    for (master, key) in reader.masters.iter_mut().zip(keys) {
        master.key_signature = key;
    }
    moments(&mut reader);
    let staves = || reader.tracks.iter().flat_map(|t| &t.staves);
    let mut fretted = staves().filter(|s| !s.staff.tuning.is_empty()).peekable();
    let hidden = Hidden {
        tuning: fretted.peek().is_some() && fretted.all(|s| s.hides_tuning),
        ..reader.hidden
    };
    let Reader {
        mut log,
        song,
        masters,
        tracks,
        ..
    } = reader;
    let tracks = tracks
        .into_iter()
        .enumerate()
        .map(|(i, t)| track(t, i, &mut log))
        .collect();
    let score = Score {
        master_bars: masters,
        tracks,
        ..song
    };
    (score, hidden, log)
}

/// Takes the bars off the end that say nothing: a last `|` or a tag about
/// the text opened them.
fn trim(reader: &mut Reader) {
    let bars = reader.written_bars.max(1);
    reader.masters.truncate(bars);
    for staff in reader.tracks.iter_mut().flat_map(|t| &mut t.staves) {
        staff.bars.truncate(bars);
    }
}

fn pad(staff: &mut StaffState, bars: usize) {
    let new = staff
        .bars
        .last()
        .map_or_else(StaffBar::default, |b| StaffBar {
            simile: None,
            voices: Vec::new(),
            ..b.clone()
        });
    staff.bars.resize(bars, new);
}

/// The song's keys: the first staff's that has any. OxiGuitar has one for
/// every track.
fn keys(tracks: &[TrackState], log: &mut Log) -> Vec<KeySignature> {
    let mut staves = tracks
        .iter()
        .enumerate()
        .flat_map(|(i, t)| t.staves.iter().map(move |s| (i, s)))
        .filter(|(_, s)| s.has_keys);
    let Some((_, first)) = staves.next() else {
        return Vec::new();
    };
    let keys: Vec<KeySignature> = first.bars.iter().map(|b| b.key).collect();
    for (track, staff) in staves {
        if let Some(bar) = staff.bars.iter().zip(&keys).position(|(b, k)| b.key != *k) {
            log.lost(
                "every track is in the first one's key: OxiGuitar has one for them all",
                place(bar, track),
            );
        }
    }
    keys
}

/// Where a beat starts in its bar.
fn position(tracks: &[TrackState], at: At) -> Ratio {
    let voice = tracks
        .get(at.track)
        .and_then(|t| t.staves.get(at.staff))
        .and_then(|s| s.bars.get(at.bar))
        .and_then(|b| b.voices.get(at.voice));
    let beats = voice.map_or(&[][..], |v| &v.beats[..at.beat.min(v.beats.len())]);
    let lengths = beats.iter().filter(|b| b.grace.is_none());
    lengths
        .filter_map(|b| b.duration.length())
        .try_fold(Ratio::ZERO, Ratio::checked_add)
        .unwrap_or(Ratio::ZERO)
}

/// Puts what happens inside bars at its place: tempos, fermatas, the pedal.
fn moments(reader: &mut Reader) {
    let Reader {
        masters,
        tracks,
        song,
        log,
        ..
    } = reader;
    song.initial_tempo = 120.0;
    let mut first = false;
    for tempo in std::mem::take(&mut reader.tempos) {
        let bar = tempo.moment.bar();
        let Some(master) = masters.get_mut(bar) else {
            continue;
        };
        let position = match tempo.moment {
            Moment::Part(_, part) => exact(part, master.expected_length().unwrap_or(Ratio::ONE)),
            Moment::Beat(at) => position(tracks, at),
        };
        if bar == 0 && position == Ratio::ZERO {
            // Several tracks may say it; the first is the song's.
            if !std::mem::replace(&mut first, true) {
                song.initial_tempo = tempo.bpm;
                song.tempo_label = tempo.label;
            }
            continue;
        }
        let change = TempoChange {
            position,
            bpm: tempo.bpm,
            label: tempo.label,
            linear: false,
        };
        let changes = &mut master.tempo_changes;
        match changes.iter_mut().find(|c| c.position == position) {
            Some(same) => *same = change,
            None => changes.push(change),
        }
    }
    for (at, fermata) in std::mem::take(&mut reader.fermatas) {
        let position = position(tracks, at);
        if let Some(master) = masters.get_mut(at.bar)
            && !master.fermatas.iter().any(|f| f.position == position)
        {
            master.fermatas.push(oxiguitar_model::Fermata {
                position,
                ..fermata
            });
        }
    }
    for master in masters.iter_mut() {
        master.tempo_changes.sort_by_key(|c| c.position);
        master.fermatas.sort_by_key(|f| f.position);
    }
    for (track, staff, moment, pedal) in std::mem::take(&mut reader.pedals) {
        let target = match moment {
            Moment::Beat(at) => at,
            Moment::Part(bar, part) => {
                let length = masters.get(bar).and_then(|m| m.expected_length());
                let place = exact(part, length.unwrap_or(Ratio::ONE));
                let mut at = At {
                    track,
                    staff,
                    bar,
                    voice: 0,
                    beat: 0,
                };
                let beats = tracks[track].staves[staff]
                    .bars
                    .get(bar)
                    .and_then(|b| b.voices.first())
                    .map_or(0, |v| v.beats.len());
                while at.beat < beats && position(tracks, at) < place {
                    at.beat += 1;
                }
                at
            }
        };
        // Past the bar's last beat it is on the next bar's first.
        let bars = &mut tracks[target.track].staves[target.staff].bars;
        let mut later = bars
            .iter_mut()
            .enumerate()
            .skip(target.bar)
            .take(2)
            .filter_map(|(i, b)| {
                let from = if i == target.bar { target.beat } else { 0 };
                b.voices.get_mut(target.voice)?.beats.get_mut(from)
            });
        match later.next() {
            Some(beat) => beat.effects.pedal = Some(pedal),
            None => log.lost(
                "pedal signs after the last beat are left out",
                place(target.bar, target.track),
            ),
        }
    }
}

fn track(state: TrackState, index: usize, log: &mut Log) -> Track {
    let mut track = state.track;
    for mut staff in state.staves {
        let lines = std::mem::take(&mut staff.lyrics);
        let syllables = std::mem::take(&mut staff.syllables);
        let first = track.staves.is_empty();
        let program = track.instrument.midi_program;
        track.staves.push(self::staff(staff, program, index, log));
        if first {
            sing(&mut track, lines, &syllables, index, log);
        } else if !syllables.is_empty() {
            log.lost(
                "lyrics are sung by a track's first voice: the others' are left out",
                format!("track {}", index + 1),
            );
        }
    }
    track
}

/// The verses of the track, from their texts and from the syllables written
/// on the beats.
fn sing(
    track: &mut Track,
    lines: Vec<LyricLine>,
    syllables: &[(usize, At, String)],
    index: usize,
    log: &mut Log,
) {
    let staff = &track.staves[0];
    for line in lines {
        let (text, left_out) = lyrics::from_alphatex(&line.text, line.start_bar, staff);
        for _ in 0..left_out {
            log.lost(
                "syllables on tied or grace notes are left out",
                format!("track {}", index + 1),
            );
        }
        track.lyrics.push(LyricLine { text, ..line });
    }
    let written = track.lyrics.len();
    let last = syllables.iter().map(|(line, ..)| *line + 1).max();
    for number in 0..last.unwrap_or(0) {
        let mut verse: Vec<(usize, usize, &str)> = syllables
            .iter()
            .filter(|(line, at, _)| *line == number && at.voice == 0)
            .map(|(_, at, text)| (at.bar, at.beat, text.as_str()))
            .collect();
        verse.sort_by_key(|(bar, beat, _)| (*bar, *beat));
        let Some(&(start_bar, ..)) = verse.first() else {
            continue;
        };
        let mut sung = Vec::new();
        for (b, bar) in staff.bars.iter().enumerate().skip(start_bar) {
            let beats = bar.voices.first().map_or(&[][..], |v| &v.beats);
            for (i, beat) in beats.iter().enumerate() {
                if !oxiguitar_model::lyrics::is_sung(beat) {
                    continue;
                }
                // One syllable a beat, whose spaces are its own.
                let syllable = verse
                    .iter()
                    .find(|(bar, beat, _)| (*bar, *beat) == (b, i))
                    .and_then(|(.., text)| {
                        let joined = text.replace([' ', '\n', '\r', '\t'], "+");
                        lyrics::syllables(&joined).into_iter().next()
                    });
                sung.push(syllable.unwrap_or_default());
            }
        }
        let text = lyrics::in_our_way(&sung);
        // Its line, or the next free one after the track's own.
        let line = LyricLine { start_bar, text };
        if number < written && track.lyrics[number].text.is_empty() {
            track.lyrics[number] = line;
        } else {
            track.lyrics.push(line);
        }
    }
}

fn staff(state: StaffState, program: u8, track: usize, log: &mut Log) -> Staff {
    let mut staff = state.staff;
    let drums = state.written == Some(Written::Drums);
    let fretted = !staff.tuning.is_empty();

    // A guitar and a bass are written an octave above where they sound.
    let octave_up = fretted && matches!(program, 24..=39 | 43);
    let above = match state.written_above {
        Some(above) => above,
        None if octave_up => 12,
        None => 0,
    };
    // OxiGuitar shows that octave by the clef's 8, and the rest as the
    // staff's transposition.
    let octave = i32::from((12..=23).contains(&above));
    staff.transposition = i8::try_from(above - 12 * octave).unwrap_or(0);

    let raise = |p: Pitch| {
        let key = i32::from(p.0) + state.sounds_above;
        Pitch(u8::try_from(key.clamp(0, 127)).unwrap_or(p.0))
    };
    if !drums {
        for string in &mut staff.tuning {
            *string = raise(*string);
        }
    }

    let shown = state.shown;
    staff.show_standard = shown.is_none_or(|s| s.standard || s.slash || !s.tablature);
    staff.show_tablature = fretted && shown.is_none_or(|s| s.tablature);
    if !staff.show_tablature {
        staff.show_standard = true;
    }
    let slashes = shown.is_some_and(|s| s.slash && !s.standard);

    let mut clefs = Clefs { octave, drums };
    let mut bars: Vec<Bar> = Vec::with_capacity(state.bars.len());
    for (i, bar) in state.bars.into_iter().enumerate() {
        let clef = clefs.clef(&bar, &place(i, track), log);
        let mut voices = bar.voices;
        for voice in &mut voices {
            // A bar of nothing but empty beats is an empty bar.
            if voice.beats.iter().all(is_blank) {
                voice.beats.clear();
            }
            for beat in &mut voice.beats {
                beat.slash |= slashes && !beat.notes.is_empty();
                for note in &mut beat.notes {
                    if let NotePlace::Pitched(p) = &mut note.place
                        && !drums
                    {
                        *p = raise(*p);
                    }
                    note.spelling = note.spelling.take().and_then(|s| {
                        let sounding = match note.place {
                            NotePlace::Pitched(p) => p,
                            NotePlace::Fretted { string, fret } => staff.pitch_of(string, fret)?,
                        };
                        let written = i32::from(sounding.0) + i32::from(staff.transposition);
                        Spelling::with_alter(Pitch(u8::try_from(written).ok()?), s.alter)
                    });
                }
            }
        }
        let used = voices.iter().rposition(|v| !v.beats.is_empty());
        voices.truncate(used.map_or(1, |v| v + 1));
        if voices.is_empty() {
            voices.push(Voice::default());
        }
        // A repeat sign's bar holds a copy of what it repeats, so that it
        // plays and edits as any bar.
        if used.is_none()
            && let Some(source) = repeated(bar.simile, i).and_then(|j| bars.get(j))
        {
            voices.clone_from(&source.voices);
        }
        bars.push(Bar {
            clef,
            voices,
            simile: bar.simile,
            ..Bar::default()
        });
    }
    staff.bars = bars;
    staff
}

/// The bar that bar `i` repeats.
pub(crate) fn repeated(simile: Option<Simile>, i: usize) -> Option<usize> {
    i.checked_sub(match simile? {
        Simile::Simple => 1,
        Simile::FirstOfDouble | Simile::SecondOfDouble => 2,
    })
}

/// Whether a beat only takes time.
pub(crate) fn is_blank(beat: &Beat) -> bool {
    let plain = Beat {
        kind: BeatKind::Empty,
        duration: beat.duration.clone(),
        ..Beat::default()
    };
    *beat == plain
}

/// The clefs of a staff.
struct Clefs {
    /// Octaves it is written above where it sounds.
    octave: i32,
    drums: bool,
}

impl Clefs {
    fn clef(&mut self, bar: &StaffBar, here: &str, log: &mut Log) -> Clef {
        let sign = bar.sign.unwrap_or(if self.drums {
            Sign::Neutral
        } else {
            Sign::Treble
        });
        // The clef's own octave, on top of the staff's.
        let octave = self.octave - bar.clef_octaves;
        let (plain, low) = match sign {
            Sign::Treble => (Clef::Treble, Clef::Treble8vb),
            Sign::Bass => (Clef::Bass, Clef::Bass8vb),
            // Drums have no octave, and the others no clef with an 8.
            Sign::Alto => (Clef::Alto, Clef::Alto),
            Sign::Tenor => (Clef::Tenor, Clef::Tenor),
            Sign::Neutral => return Clef::Neutral,
        };
        let known = octave == 0 || (octave == 1 && plain != low);
        if !known {
            log.lost(
                "clefs with an 8 or 15 other than treble and bass 8vb are read without it",
                here,
            );
        }
        if octave >= 1 { low } else { plain }
    }
}
