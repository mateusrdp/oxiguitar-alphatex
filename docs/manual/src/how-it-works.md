# Architecture and strategy

There is no Rust library for alphaTex, so the reader and the writer are our own code. They follow [alphaTab](https://github.com/CoderLine/alphaTab), which defines the language: its documentation first, and what its own reader does where the documentation leaves a question open.

The language is a library of its own in this repository (`crates/oxiguitar-alphatex`). It knows OxiGuitar's score and nothing else, so other programs can have it too: OxiGuitar for Obsidian runs it inside the note-taking app, and OxiGuitar for Android puts it on the phone. The plugin around it (`src/lib.rs`) connects it to OxiGuitar.

Opening a text takes three steps:

1. **Words** (`lexer.rs`). The text is cut into notes, numbers, tags and signs, each with its place, so a mistake can be shown where it is.
2. **Bars** (`parser.rs`, `grammar.rs`). The words are put together into tracks, staves, voices, bars and beats. A table says which words there are and what may follow each.
3. **The score** (`read/`). Every word gets its meaning: what a duration lasts for, which note a tie goes on with, how a clef and an instrument change the octave a note is written in.

Saving (`write.rs`) goes the other way. The rule it follows: what the reader makes of the text must be the score again. A copy of some bars is made into a small song of its own first (`excerpt.rs`) and then written like any other.

## Current limitations

- **Files that start with a note** aren't recognised. OxiGuitar picks the plugin by how a file starts, and `3.3` could be anything.
- **How things look** (bar widths, hidden clefs, the order of the header) is skipped when reading.
- **Sync points**, which tie a score to a recording, are skipped.
- **Clefs an octave up or two octaves away** are read as the plain clef. Bass and treble clefs an octave down are kept.

## Where you can help

- **A text that alphaTab shows and OxiGuitar doesn't**, or shows differently. Send it if it's yours to share.
- **New words.** alphaTab's language grows. If a new version has a tag we refuse, tell us.

Every change needs its tests and a row on the [Features](features.md) page; the [Testing](testing.md) page says how to run them.
