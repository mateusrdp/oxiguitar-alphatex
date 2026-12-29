// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mateus Rocha de Paula and the OxiGuitar contributors

//! Lyrics between the two ways of writing them. Both are one text whose
//! syllables go on the beats one by one, but alphaTex sings on tied and
//! grace notes too, which OxiGuitar passes over, and has signs of its own:
//! `_` for a held syllable, `~` to join two and a backslash before any of
//! them as itself. So a text is taken apart into syllables and beats, and
//! put together the other way.

use oxiguitar_model::{Beat, BeatKind, Staff, lyrics};

/// A syllable, or an empty beat.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Syllable {
    pub(crate) text: String,
    /// A hyphen follows: the word goes on.
    pub(crate) hyphen: bool,
}

/// The syllables of a text in alphaTex's way.
pub(crate) fn syllables(text: &str) -> Vec<Syllable> {
    let mut out = Vec::new();
    let mut chars = text.chars().peekable();
    loop {
        // Before a syllable: line ends and tabs, and after a hyphen spaces.
        let after_hyphen = out.last().is_some_and(|s: &Syllable| s.hyphen);
        while chars
            .next_if(|c| matches!(c, '\n' | '\r' | '\t') || (*c == ' ' && after_hyphen))
            .is_some()
        {}
        while chars.next_if_eq(&'[').is_some() {
            for c in chars.by_ref() {
                if c == ']' {
                    break;
                }
            }
        }
        if chars.peek().is_none() {
            return out;
        }
        let mut syllable = Syllable::default();
        // Held sounds, unless a letter comes after.
        let mut held = 0;
        while let Some(c) = chars.next() {
            if c == '_' {
                held += 1;
                continue;
            }
            if !matches!(c, '-' | ' ' | '\n' | '\r') {
                syllable.text.extend(std::iter::repeat_n('_', held));
                held = 0;
            }
            match c {
                '-' => {
                    // Of several hyphens the last is the sign.
                    while chars.next_if_eq(&'-').is_some() {
                        syllable.text.push('-');
                    }
                    syllable.hyphen = true;
                    break;
                }
                ' ' | '\n' | '\r' => break,
                '\\' => syllable.text.push(chars.next().unwrap_or('\\')),
                '+' => syllable.text.push(' '),
                '~' => syllable.text.push('\u{203f}'),
                c => syllable.text.push(c),
            }
        }
        out.push(syllable);
    }
}

/// Whether alphaTex sings a syllable on `beat`.
fn sings(beat: &Beat) -> bool {
    (beat.kind == BeatKind::Notes && !beat.notes.is_empty()) || beat.effects.dead_slap
}

/// The beats of the first voice from `bar` on where one of the two sings:
/// each with its bar and beat, whether alphaTex does and whether we do.
fn beats(staff: &Staff, bar: usize) -> impl Iterator<Item = (usize, usize, bool, bool)> {
    staff
        .bars
        .iter()
        .enumerate()
        .skip(bar)
        .filter_map(|(i, b)| Some((i, b.voices.first()?)))
        .flat_map(|(i, v)| v.beats.iter().enumerate().map(move |(j, b)| (i, j, b)))
        .map(|(i, j, b)| (i, j, sings(b), lyrics::is_sung(b)))
        .filter(|(.., theirs, ours)| *theirs || *ours)
}

/// alphaTex's `text` from `bar` on as OxiGuitar's, and how many syllables
/// stood on beats OxiGuitar doesn't sing on.
pub(crate) fn from_alphatex(text: &str, bar: usize, staff: &Staff) -> (String, usize) {
    let theirs = syllables(text);
    let mut left_out = 0;
    let ours: Vec<Syllable> = beats(staff, bar)
        .filter(|(.., theirs, _)| *theirs)
        .zip(theirs.iter().cloned())
        .filter_map(|((.., ours), syllable)| {
            left_out += usize::from(!ours && !syllable.text.is_empty());
            ours.then_some(syllable)
        })
        .collect();
    // As written, comments included, where it means the same.
    let same = lyrics::syllables(text)
        .into_iter()
        .map(|s| (s.text, s.hyphen))
        .eq(trimmed(&ours).iter().map(|s| (s.text.clone(), s.hyphen)));
    if same && left_out == 0 {
        return (text.to_owned(), 0);
    }
    (in_our_way(&ours), left_out)
}

/// `syllables` as an OxiGuitar text.
pub(crate) fn in_our_way(syllables: &[Syllable]) -> String {
    let mut out = String::new();
    for (i, s) in trimmed(syllables).iter().enumerate() {
        // Signs OxiGuitar has no other way to write.
        let text = s.text.replace([' ', '\n', '\r', '\t'], "+");
        out.push_str(&text.replace('-', "\u{2011}").replace('[', "("));
        let leading = out.trim_matches(['-', ' ']).is_empty();
        // A leading space would be trimmed, so an empty beat is a hyphen.
        if s.hyphen || (s.text.is_empty() && leading) {
            out.push('-');
        } else if i + 1 < syllables.len() {
            out.push(' ');
        }
    }
    out.truncate(out.trim_end_matches(' ').len());
    out
}

/// OxiGuitar's `text` from `bar` on as alphaTex's.
pub(crate) fn to_alphatex(text: &str, bar: usize, staff: &Staff) -> String {
    let mut ours = lyrics::syllables(text).into_iter();
    let mut theirs: Vec<Syllable> = Vec::new();
    for (.., they_sing, we_sing) in beats(staff, bar) {
        let syllable = we_sing.then(|| ours.next()).flatten();
        if they_sing {
            theirs.push(syllable.map_or_else(Syllable::default, |s| Syllable {
                text: s.text,
                hyphen: s.hyphen,
            }));
        }
    }
    // Past the last beat: kept, for bars still to be written.
    theirs.extend(ours.map(|s| Syllable {
        text: s.text,
        hyphen: s.hyphen,
    }));
    let theirs = trimmed(&theirs);
    let same = syllables(text);
    if trimmed(&same) == theirs {
        return text.to_owned();
    }
    let mut out = String::new();
    for (i, s) in theirs.iter().enumerate() {
        if s.text.is_empty() && !s.hyphen && i > 0 && theirs[i - 1].hyphen {
            // Spaces after a hyphen don't count; after a comment they do.
            out.push_str("[]");
        }
        for c in s.text.chars() {
            match c {
                ' ' => out.push('+'),
                '\u{203f}' => out.push('~'),
                '-' | '_' | '+' | '~' | '[' | '\\' => out.extend(['\\', c]),
                c => out.push(c),
            }
        }
        if s.hyphen {
            out.push('-');
        } else if i + 1 < theirs.len() {
            out.push(' ');
        }
    }
    out
}

/// Without the empty beats at the end.
fn trimmed(syllables: &[Syllable]) -> &[Syllable] {
    let used = syllables
        .iter()
        .rposition(|s| !s.text.is_empty() || s.hyphen);
    &syllables[..used.map_or(0, |i| i + 1)]
}

/// The part of `text`, which starts at `from`, that is sung in `bars`.
pub(crate) fn part(
    text: &str,
    from: usize,
    bars: &std::ops::RangeInclusive<usize>,
    staff: &Staff,
) -> String {
    let sung: Vec<Syllable> = beats(staff, from)
        .filter(|(.., ours)| *ours)
        .zip(lyrics::syllables(text))
        .filter(|((bar, ..), _)| bars.contains(bar))
        .map(|(_, s)| Syllable {
            text: s.text,
            hyphen: s.hyphen,
        })
        .collect();
    in_our_way(&sung)
}

#[cfg(test)]
mod tests {
    use super::*;
    use oxiguitar_model::{Bar, GraceKind, Note, Voice};

    fn drawn(text: &str) -> Vec<String> {
        syllables(text)
            .into_iter()
            .map(|s| s.text + if s.hyphen { "-" } else { "" })
            .collect()
    }

    /// A staff of one bar: a note, one tied to it, a grace note, a note.
    fn staff() -> Staff {
        let note = |tie| {
            let mut n = Note::fretted(1, 0);
            n.tie = tie;
            Beat {
                notes: vec![n],
                ..Beat::default()
            }
        };
        let grace = Beat {
            grace: Some(GraceKind::BeforeBeat),
            ..note(false)
        };
        Staff {
            bars: vec![Bar {
                voices: vec![Voice {
                    beats: vec![note(false), note(true), grace, note(false)],
                }],
                ..Bar::default()
            }],
            ..Staff::default()
        }
    }

    #[test]
    fn alphatex_s_syntax() {
        assert_eq!(drawn("re-ceive love_ now"), ["re-", "ceive", "love", "now"]);
        assert_eq!(drawn("Do  Mi"), ["Do", "", "Mi"]);
        assert_eq!(drawn("glo- - ri-a"), ["glo-", "-", "ri-", "a"]);
        assert_eq!(drawn("[Chorus]world,+and"), ["world, and"]);
        assert_eq!(drawn("a\nb"), ["a", "b"]);
        assert_eq!(drawn(r"x\-y a_b"), ["x-y", "a_b"]);
        assert_eq!(drawn("a--"), ["a--"]);
        assert!(drawn("").is_empty());
    }

    #[test]
    fn syllables_keep_their_beats() {
        let (ours, left_out) = from_alphatex("Hel-  _ [] lo", 0, &staff());
        assert_eq!(left_out, 0);
        let sung: Vec<_> = lyrics::syllables(&ours)
            .into_iter()
            .map(|s| s.text)
            .collect();
        assert_eq!(sung, ["Hel", "lo"]);
        assert_eq!(from_alphatex("one two", 0, &staff()).1, 1);
        // And back, past the tied note and the grace note.
        let theirs = to_alphatex(&ours, 0, &staff());
        assert_eq!(drawn(&theirs), ["Hel-", "", "", "lo"]);
    }

    #[test]
    fn a_text_that_means_the_same_stays_as_written() {
        let mut plain = staff();
        plain.bars[0].voices[0].beats.drain(1..3);
        let text = "[Verse 1]Got+to go";
        assert_eq!(from_alphatex(text, 0, &plain).0, text);
        assert_eq!(to_alphatex(text, 0, &plain), text);
    }
}
