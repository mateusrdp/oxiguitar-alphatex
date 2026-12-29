// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mateus Rocha de Paula and the OxiGuitar contributors

//! Percussion: alphaTex names a drum by its articulation in Guitar Pro 7's
//! kit, or by that articulation's number, which for the ones General MIDI
//! has is its key. OxiGuitar has General MIDI's keys alone.

/// Every articulation's name and number, as Guitar Pro and alphaTab have
/// them. The first of a number is the one Guitar Pro calls it now.
const ARTICULATIONS: [(&str, u8); 109] = [
    ("Snare (hit)", 38),
    ("Snare (side stick)", 37),
    ("Snare (rim shot)", 91),
    ("Hi-Hat (closed)", 42),
    ("Hi-Hat (half)", 92),
    ("Hi-Hat (open)", 46),
    ("Pedal Hi-Hat (hit)", 44),
    ("Kick (hit)", 35),
    ("Kick (hit) 2", 36),
    ("High Floor Tom (hit)", 50),
    ("High Tom (hit)", 48),
    ("Mid Tom (hit)", 47),
    ("Low Tom (hit)", 45),
    ("Very Low Tom (hit)", 43),
    ("Ride (edge)", 93),
    ("Ride (middle)", 51),
    ("Ride (bell)", 53),
    ("Ride (choke)", 94),
    ("Splash (hit)", 55),
    ("Splash (choke)", 95),
    ("China (hit)", 52),
    ("China (choke)", 96),
    ("Crash high (hit)", 49),
    ("Crash high (choke)", 97),
    ("Crash medium (hit)", 57),
    ("Crash medium (choke)", 98),
    ("Cowbell low (hit)", 99),
    ("Cowbell low (tip)", 100),
    ("Cowbell medium (hit)", 56),
    ("Cowbell medium (tip)", 101),
    ("Cowbell high (hit)", 102),
    ("Cowbell high (tip)", 103),
    ("Woodblock low (hit)", 77),
    ("Woodblock high (hit)", 76),
    ("Bongo High (hit)", 60),
    ("Bongo High (mute)", 104),
    ("Bongo High (slap)", 105),
    ("Bongo Low (hit)", 61),
    ("Bongo Low (mute)", 106),
    ("Bongo Low (slap)", 107),
    ("Timbale low (hit)", 66),
    ("Timbale high (hit)", 65),
    ("Agogo low (hit)", 68),
    ("Agogo high (hit)", 67),
    ("Conga low (hit)", 64),
    ("Conga low (slap)", 108),
    ("Conga low (mute)", 109),
    ("Conga high (hit)", 63),
    ("Conga high (slap)", 110),
    ("Conga high (mute)", 62),
    ("Whistle low (hit)", 72),
    ("Whistle high (hit)", 71),
    ("Guiro (hit)", 73),
    ("Guiro (scrap-return)", 74),
    ("Surdo (hit)", 86),
    ("Surdo (mute)", 87),
    ("Tambourine (hit)", 54),
    ("Tambourine (return)", 111),
    ("Tambourine (roll)", 112),
    ("Tambourine (hand)", 113),
    ("Cuica (open)", 79),
    ("Cuica (mute)", 78),
    ("Vibraslap (hit)", 58),
    ("Triangle (hit)", 81),
    ("Triangle (mute)", 80),
    ("Grancassa (hit)", 114),
    ("Piatti (hit)", 115),
    ("Piatti (hand)", 116),
    ("Cabasa (hit)", 69),
    ("Cabasa (return)", 117),
    ("Castanets (hit)", 85),
    ("Claves (hit)", 75),
    ("Left Maraca (hit)", 70),
    ("Left Maraca (return)", 118),
    ("Right Maraca (hit)", 119),
    ("Right Maraca (return)", 120),
    ("Shaker (hit)", 82),
    ("Shaker (return)", 122),
    ("Bell Tree (hit)", 84),
    ("Bell Tree (return)", 123),
    ("Jingle Bell (hit)", 83),
    ("Tinkle Bell (hit)", 83),
    ("Golpe (thumb)", 124),
    ("Golpe (finger)", 125),
    ("Hand Clap (hit)", 39),
    ("Electric Snare (hit)", 40),
    ("Snare (side stick) 2", 31),
    ("Low Floor Tom (hit)", 41),
    ("Ride (edge) 2", 59),
    ("Ride (middle) 2", 126),
    ("Ride (bell) 2", 127),
    ("Ride (choke) 2", 29),
    ("Reverse Cymbal (hit)", 30),
    ("Metronome (hit)", 33),
    ("Metronome (bell)", 34),
    ("Hand (hit)", 61),
    ("Tinkle Bell (hat)", 83),
    ("Cymbal (hit)", 30),
    ("Snare (side stick) 3", 37),
    ("Snare (hit) 2", 38),
    ("Snare (hit) 3", 40),
    ("Agogo tow (hit)", 68),
    ("Triangle (rnute)", 80),
    ("Hand (mute)", 104),
    ("Hand (slap)", 105),
    ("Hand (mute) 2", 106),
    ("Hand (slap) 2", 107),
    ("Piatti (hat)", 115),
    ("Bell Tee (return)", 123),
];

/// The articulations past General MIDI's keys, or with another meaning than
/// General MIDI's, as the key nearest to them.
const NEAREST: [(u8, u8); 38] = [
    (29, 59),
    (30, 49),
    (91, 38),
    (92, 46),
    (93, 51),
    (94, 51),
    (95, 55),
    (96, 52),
    (97, 49),
    (98, 57),
    (99, 56),
    (100, 56),
    (101, 56),
    (102, 56),
    (103, 56),
    (104, 60),
    (105, 60),
    (106, 61),
    (107, 61),
    (108, 64),
    (109, 64),
    (110, 63),
    (111, 54),
    (112, 54),
    (113, 54),
    (114, 36),
    (115, 49),
    (116, 49),
    (117, 69),
    (118, 70),
    (119, 70),
    (120, 70),
    (122, 82),
    (123, 84),
    (126, 59),
    (127, 53),
    (124, 37),
    (125, 37),
];

/// A drum as a General MIDI key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Drum {
    pub(crate) key: u8,
    /// The key isn't quite the articulation, only the nearest.
    pub(crate) nearest: bool,
}

/// The drum numbered `number`, if alphaTex has it.
pub(crate) fn by_number(number: u8) -> Option<Drum> {
    if !ARTICULATIONS.iter().any(|(_, n)| *n == number) {
        return None;
    }
    let other = NEAREST.iter().find(|(n, _)| *n == number);
    Some(Drum {
        key: other.map_or(number, |(_, key)| *key),
        nearest: other.is_some(),
    })
}

/// The number of the drum called `name`, as Guitar Pro writes it ("Snare
/// (side stick)") or with its letters and digits alone (`snaresidestick`).
pub(crate) fn number(name: &str) -> Option<u8> {
    let plain = |text: &str| -> String {
        let letters = text.chars().filter(char::is_ascii_alphanumeric);
        letters.map(|c| c.to_ascii_lowercase()).collect()
    };
    let name = plain(name);
    ARTICULATIONS
        .iter()
        .find(|(n, _)| plain(n) == name)
        .map(|(_, number)| *number)
}

/// Whether alphaTex has a drum for General MIDI's `key`, whose number is
/// then the key itself.
pub(crate) fn has(key: u8) -> bool {
    by_number(key)
        == Some(Drum {
            key,
            nearest: false,
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drums_by_name_and_number() {
        assert_eq!(number("Snare (hit)"), Some(38));
        assert_eq!(number("snarehit"), Some(38));
        assert_eq!(number("KickHit2"), Some(36));
        assert_eq!(number("theremin"), None);
        let half_open = by_number(92).unwrap();
        assert_eq!((half_open.key, half_open.nearest), (46, true));
        assert_eq!(by_number(3), None);
    }

    #[test]
    fn every_articulation_is_a_general_midi_key() {
        for (name, number) in ARTICULATIONS {
            let drum = by_number(number).unwrap();
            assert!(oxiguitar_model::drums::KEYS.contains(&drum.key), "{name}");
        }
        // The kit itself is written as it is.
        for element in oxiguitar_model::drums::KIT {
            assert!(has(element.key), "{}", element.name);
        }
        assert!(!has(28), "General MIDI's slap has no place in the kit");
    }
}
