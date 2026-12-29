// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mateus Rocha de Paula and the OxiGuitar contributors

//! The words alphaTex has for the score's values. Each table goes both ways:
//! the first word of a value is the one written.

use oxiguitar_model::{
    Beaming, Direction, Dynamic, FermataKind, KeyMode, KeySignature, Ottava, Rasgueado, Simile,
    TripletFeel,
};

/// The value of `name`, in any case.
pub(crate) fn value<T: Copy>(table: &[(&str, T)], name: &str) -> Option<T> {
    table
        .iter()
        .find(|(n, _)| n.eq_ignore_ascii_case(name))
        .map(|(_, v)| *v)
}

/// The word written for `value`.
pub(crate) fn name<T: PartialEq>(table: &[(&'static str, T)], value: &T) -> Option<&'static str> {
    table.iter().find(|(_, v)| v == value).map(|(n, _)| *n)
}

/// A clef without the octave a staff may read lower.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Sign {
    #[default]
    Treble,
    Bass,
    Alto,
    Tenor,
    Neutral,
}

pub(crate) const CLEFS: [(&str, Sign); 10] = [
    ("treble", Sign::Treble),
    ("bass", Sign::Bass),
    ("alto", Sign::Alto),
    ("tenor", Sign::Tenor),
    ("neutral", Sign::Neutral),
    ("g2", Sign::Treble),
    ("f4", Sign::Bass),
    ("c3", Sign::Alto),
    ("c4", Sign::Tenor),
    ("n", Sign::Neutral),
];

/// Older texts have numbers for clefs.
pub(crate) const CLEF_NUMBERS: [(u8, Sign); 5] = [
    (0, Sign::Neutral),
    (43, Sign::Treble),
    (48, Sign::Alto),
    (60, Sign::Tenor),
    (65, Sign::Bass),
];

const fn major(fifths: i8) -> KeySignature {
    KeySignature {
        fifths,
        mode: KeyMode::Major,
    }
}

const fn minor(fifths: i8) -> KeySignature {
    KeySignature {
        fifths,
        mode: KeyMode::Minor,
    }
}

pub(crate) const KEYS: [(&str, KeySignature); 45] = [
    ("cb", major(-7)),
    ("gb", major(-6)),
    ("db", major(-5)),
    ("ab", major(-4)),
    ("eb", major(-3)),
    ("bb", major(-2)),
    ("f", major(-1)),
    ("c", major(0)),
    ("g", major(1)),
    ("d", major(2)),
    ("a", major(3)),
    ("e", major(4)),
    ("b", major(5)),
    ("f#", major(6)),
    ("c#", major(7)),
    ("cbmajor", major(-7)),
    ("gbmajor", major(-6)),
    ("dbmajor", major(-5)),
    ("abmajor", major(-4)),
    ("ebmajor", major(-3)),
    ("bbmajor", major(-2)),
    ("fmajor", major(-1)),
    ("cmajor", major(0)),
    ("gmajor", major(1)),
    ("dmajor", major(2)),
    ("amajor", major(3)),
    ("emajor", major(4)),
    ("bmajor", major(5)),
    ("f#major", major(6)),
    ("c#major", major(7)),
    ("abminor", minor(-7)),
    ("ebminor", minor(-6)),
    ("bbminor", minor(-5)),
    ("fminor", minor(-4)),
    ("cminor", minor(-3)),
    ("gminor", minor(-2)),
    ("dminor", minor(-1)),
    ("aminor", minor(0)),
    ("eminor", minor(1)),
    ("bminor", minor(2)),
    ("f#minor", minor(3)),
    ("c#minor", minor(4)),
    ("g#minor", minor(5)),
    ("d#minor", minor(6)),
    ("a#minor", minor(7)),
];

pub(crate) const TRIPLET_FEELS: [(&str, TripletFeel); 21] = [
    ("none", TripletFeel::None),
    ("triplet16th", TripletFeel::Triplet16th),
    ("triplet8th", TripletFeel::Triplet8th),
    ("dotted16th", TripletFeel::Dotted16th),
    ("dotted8th", TripletFeel::Dotted8th),
    ("scottish16th", TripletFeel::Scottish16th),
    ("scottish8th", TripletFeel::Scottish8th),
    ("no", TripletFeel::None),
    ("notripletfeel", TripletFeel::None),
    ("triplet-16th", TripletFeel::Triplet16th),
    ("t16", TripletFeel::Triplet16th),
    ("triplet-8th", TripletFeel::Triplet8th),
    ("t8", TripletFeel::Triplet8th),
    ("dotted-16th", TripletFeel::Dotted16th),
    ("d16", TripletFeel::Dotted16th),
    ("dotted-8th", TripletFeel::Dotted8th),
    ("d8", TripletFeel::Dotted8th),
    ("scottish-16th", TripletFeel::Scottish16th),
    ("s16", TripletFeel::Scottish16th),
    ("scottish-8th", TripletFeel::Scottish8th),
    ("s8", TripletFeel::Scottish8th),
];

pub(crate) const DIRECTIONS: [(&str, Direction); 19] = [
    ("fine", Direction::Fine),
    ("segno", Direction::Segno),
    ("segnosegno", Direction::SegnoSegno),
    ("coda", Direction::Coda),
    ("doublecoda", Direction::DoubleCoda),
    ("dacapo", Direction::DaCapo),
    ("dacapoalcoda", Direction::DaCapoAlCoda),
    ("dacapoaldoublecoda", Direction::DaCapoAlDoubleCoda),
    ("dacapoalfine", Direction::DaCapoAlFine),
    ("dalsegno", Direction::DalSegno),
    ("dalsegnoalcoda", Direction::DalSegnoAlCoda),
    ("dalsegnoaldoublecoda", Direction::DalSegnoAlDoubleCoda),
    ("dalsegnoalfine", Direction::DalSegnoAlFine),
    ("dalsegnosegno", Direction::DalSegnoSegno),
    ("dalsegnosegnoalcoda", Direction::DalSegnoSegnoAlCoda),
    (
        "dalsegnosegnoaldoublecoda",
        Direction::DalSegnoSegnoAlDoubleCoda,
    ),
    ("dalsegnosegnoalfine", Direction::DalSegnoSegnoAlFine),
    ("dacoda", Direction::ToCoda),
    ("dadoublecoda", Direction::ToDoubleCoda),
];

pub(crate) const SIMILES: [(&str, Option<Simile>); 4] = [
    ("none", None),
    ("simple", Some(Simile::Simple)),
    ("firstofdouble", Some(Simile::FirstOfDouble)),
    ("secondofdouble", Some(Simile::SecondOfDouble)),
];

pub(crate) const OTTAVAS: [(&str, Option<Ottava>); 5] = [
    ("regular", None),
    ("8va", Some(Ottava::Alta8)),
    ("8vb", Some(Ottava::Bassa8)),
    ("15ma", Some(Ottava::Alta15)),
    ("15mb", Some(Ottava::Bassa15)),
];

/// The dynamics OxiGuitar has.
pub(crate) const DYNAMICS: [(&str, Dynamic); 8] = [
    ("ppp", Dynamic::PPP),
    ("pp", Dynamic::PP),
    ("p", Dynamic::P),
    ("mp", Dynamic::MP),
    ("mf", Dynamic::MF),
    ("f", Dynamic::F),
    ("ff", Dynamic::FF),
    ("fff", Dynamic::FFF),
];

/// The other dynamics alphaTex has, as the nearest of ours.
pub(crate) const OTHER_DYNAMICS: [(&str, Dynamic); 18] = [
    ("pppp", Dynamic::PPP),
    ("ppppp", Dynamic::PPP),
    ("pppppp", Dynamic::PPP),
    ("n", Dynamic::PPP),
    ("ffff", Dynamic::FFF),
    ("fffff", Dynamic::FFF),
    ("ffffff", Dynamic::FFF),
    ("sf", Dynamic::F),
    ("sfp", Dynamic::F),
    ("sfpp", Dynamic::F),
    ("fp", Dynamic::F),
    ("rf", Dynamic::F),
    ("rfz", Dynamic::F),
    ("fz", Dynamic::F),
    ("sfz", Dynamic::F),
    ("sfzp", Dynamic::F),
    ("sffz", Dynamic::FF),
    ("pf", Dynamic::MF),
];

pub(crate) const FERMATAS: [(&str, FermataKind); 3] = [
    ("short", FermataKind::Short),
    ("medium", FermataKind::Medium),
    ("long", FermataKind::Long),
];

pub(crate) const BEAMINGS: [(&str, Beaming); 4] = [
    ("auto", Beaming::Automatic),
    ("split", Beaming::Break),
    ("merge", Beaming::Force),
    ("splitsecondary", Beaming::BreakSecondary),
];

pub(crate) const RASGUEADOS: [(&str, Rasgueado); 18] = [
    ("ii", Rasgueado::Ii),
    ("mi", Rasgueado::Mi),
    ("miitriplet", Rasgueado::MiiTriplet),
    ("miianapaest", Rasgueado::MiiAnapaest),
    ("pmptriplet", Rasgueado::PmpTriplet),
    ("pmpanapaest", Rasgueado::PmpAnapaest),
    ("peitriplet", Rasgueado::PeiTriplet),
    ("peianapaest", Rasgueado::PeiAnapaest),
    ("paitriplet", Rasgueado::PaiTriplet),
    ("paianapaest", Rasgueado::PaiAnapaest),
    ("amitriplet", Rasgueado::AmiTriplet),
    ("amianapaest", Rasgueado::AmiAnapaest),
    ("ppp", Rasgueado::Ppp),
    ("amii", Rasgueado::Amii),
    ("amip", Rasgueado::Amip),
    ("eami", Rasgueado::Eami),
    ("eamii", Rasgueado::Eamii),
    ("peami", Rasgueado::Peami),
];

/// How a note is told to be spelled: the semitones from its step's natural,
/// or `None` to leave it to the key.
pub(crate) const ACCIDENTALS: [(&str, Option<i8>); 15] = [
    ("d", None),
    ("n", Some(0)),
    ("#", Some(1)),
    ("x", Some(2)),
    ("b", Some(-1)),
    ("bb", Some(-2)),
    ("##", Some(2)),
    ("-", None),
    ("default", None),
    ("forcenone", None),
    ("forcenatural", Some(0)),
    ("forcesharp", Some(1)),
    ("forcedoublesharp", Some(2)),
    ("forceflat", Some(-1)),
    ("forcedoubleflat", Some(-2)),
];

/// The General MIDI instruments, by program.
const INSTRUMENTS: [&str; 128] = [
    "acousticgrandpiano",
    "brightacousticpiano",
    "electricgrandpiano",
    "honkytonkpiano",
    "electricpiano1",
    "electricpiano2",
    "harpsichord",
    "clavinet",
    "celesta",
    "glockenspiel",
    "musicbox",
    "vibraphone",
    "marimba",
    "xylophone",
    "tubularbells",
    "dulcimer",
    "drawbarorgan",
    "percussiveorgan",
    "rockorgan",
    "churchorgan",
    "reedorgan",
    "accordion",
    "harmonica",
    "tangoaccordion",
    "acousticguitarnylon",
    "acousticguitarsteel",
    "electricguitarjazz",
    "electricguitarclean",
    "electricguitarmuted",
    "overdrivenguitar",
    "distortionguitar",
    "guitarharmonics",
    "acousticbass",
    "electricbassfinger",
    "electricbasspick",
    "fretlessbass",
    "slapbass1",
    "slapbass2",
    "synthbass1",
    "synthbass2",
    "violin",
    "viola",
    "cello",
    "contrabass",
    "tremolostrings",
    "pizzicatostrings",
    "orchestralharp",
    "timpani",
    "stringensemble1",
    "stringensemble2",
    "synthstrings1",
    "synthstrings2",
    "choiraahs",
    "voiceoohs",
    "synthvoice",
    "orchestrahit",
    "trumpet",
    "trombone",
    "tuba",
    "mutedtrumpet",
    "frenchhorn",
    "brasssection",
    "synthbrass1",
    "synthbrass2",
    "sopranosax",
    "altosax",
    "tenorsax",
    "baritonesax",
    "oboe",
    "englishhorn",
    "bassoon",
    "clarinet",
    "piccolo",
    "flute",
    "recorder",
    "panflute",
    "blownbottle",
    "shakuhachi",
    "whistle",
    "ocarina",
    "lead1square",
    "lead2sawtooth",
    "lead3calliope",
    "lead4chiff",
    "lead5charang",
    "lead6voice",
    "lead7fifths",
    "lead8bassandlead",
    "pad1newage",
    "pad2warm",
    "pad3polysynth",
    "pad4choir",
    "pad5bowed",
    "pad6metallic",
    "pad7halo",
    "pad8sweep",
    "fx1rain",
    "fx2soundtrack",
    "fx3crystal",
    "fx4atmosphere",
    "fx5brightness",
    "fx6goblins",
    "fx7echoes",
    "fx8scifi",
    "sitar",
    "banjo",
    "shamisen",
    "koto",
    "kalimba",
    "bagpipe",
    "fiddle",
    "shanai",
    "tinklebell",
    "agogo",
    "steeldrums",
    "woodblock",
    "taikodrum",
    "melodictom",
    "synthdrum",
    "reversecymbal",
    "guitarfretnoise",
    "breathnoise",
    "seashore",
    "birdtweet",
    "telephonering",
    "helicopter",
    "applause",
    "gunshot",
];

/// The General MIDI program called `name`; spaces and case don't count.
pub(crate) fn program(name: &str) -> Option<u8> {
    let name = name.to_lowercase().replace(' ', "");
    if name == "piano" {
        return Some(0);
    }
    let at = INSTRUMENTS.iter().position(|n| *n == name)?;
    u8::try_from(at).ok()
}

/// The word for a General MIDI program.
pub(crate) fn instrument(program: u8) -> &'static str {
    INSTRUMENTS[usize::from(program.min(127))]
}

/// A pitch as `C#4` is one: its MIDI key, and how it says it is spelled.
/// `None` for anything else.
pub(crate) fn pitch(text: &str) -> Option<(i32, Option<i8>)> {
    let mut letters = text.chars();
    let step = match letters.next()?.to_ascii_lowercase() {
        'c' => 0,
        'd' => 2,
        'e' => 4,
        'f' => 5,
        'g' => 7,
        'a' => 9,
        'b' => 11,
        _ => return None,
    };
    let (octave, accidental): (String, String) = letters.partition(char::is_ascii_digit);
    let octave: i32 = octave.parse::<u8>().ok()?.into();
    let alter = if accidental.is_empty() {
        None
    } else {
        value(&ACCIDENTALS, &accidental)?
    };
    let key = (octave + 1) * 12 + step + i32::from(alter.unwrap_or(0));
    Some((key, alter))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pitches_and_their_spelling() {
        assert_eq!(pitch("C4"), Some((60, None)));
        assert_eq!(pitch("e2"), Some((40, None)));
        assert_eq!(pitch("Cb4"), Some((59, Some(-1))));
        assert_eq!(pitch("f##3"), Some((55, Some(2))));
        assert_eq!(pitch("Bn3"), Some((59, Some(0))));
        for wrong in ["", "4", "H4", "C", "C%4", "r", "x", "C999"] {
            assert_eq!(pitch(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn instruments_by_name_and_program() {
        assert_eq!(program("Acoustic Guitar Steel"), Some(25));
        assert_eq!(program("piano"), Some(0));
        assert_eq!(program("kazoo"), None);
        for p in 0..128 {
            assert_eq!(program(instrument(p)), Some(p));
        }
    }

    #[test]
    fn every_value_has_a_word_that_reads_back() {
        for fifths in -7..=7 {
            for key in [major(fifths), minor(fifths)] {
                assert_eq!(value(&KEYS, name(&KEYS, &key).unwrap()), Some(key));
            }
        }
        for pattern in Rasgueado::ALL {
            let word = name(&RASGUEADOS, &pattern).unwrap();
            assert_eq!(value(&RASGUEADOS, word), Some(pattern));
        }
    }
}
