// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mateus Rocha de Paula and the OxiGuitar contributors

//! Any bytes, read as alphaTex: an error or a score that holds together,
//! never a panic, a hang or an allocation of what the text claims; and a
//! score that reads writes as a text that reads, whole and in part.

#![no_main]

use libfuzzer_sys::fuzz_target;
use oxiguitar_alphatex_plugin::{Bars, read_score, write_score};

fuzz_target!(|data: &[u8]| {
    if let Ok((score, _)) = read_score(data) {
        let (written, _) = write_score(&score);
        assert!(read_score(&written).is_ok());
        let bars = Bars {
            tracks: 0..=0,
            bars: 1..=2,
        };
        assert!(read_score(bars.text(&score).text.as_bytes()).is_ok());
    }
});
