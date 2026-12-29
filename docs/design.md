# The alphaTex plugin: design

alphaTex is the text format of alphaTab (CoderLine; Daniel Kuschny and contributors, MPL-2.0). This plugin opens it in OxiGuitar, saves scores as it, and copies bars as it.

Status: built (29 Dec 2026): the reader, the writer, the copy tool, their tests and the workflows. Not released yet.

## Decided

- **Reading and writing alphaTex, and copying selected bars as it** (Mateus, 29 Dec 2026).
- **The language is a library** (`crates/oxiguitar-alphatex`) that depends on `oxiguitar-model` alone. The plugin, OxiGuitar for Obsidian (WebAssembly) and OxiGuitar for Android all use it.
- **No other library**: no Rust crate reads alphaTex. The code is our own and follows alphaTab 1.11's documentation and, where that leaves a question open, its importer. Its tables of names are facts of the language; the code isn't a translation.
- **One plugin, one format, one tool** (`oxiguitar.alphatex`, file `alphatex.oxp`, format `alphatex`, extensions `atex` and `alphatex`; tool `copy` in the page's menu).
- **The core is untouched.** `Host::selection`, `Host::score` and `Host::copy` are all the tool needs.

## Recognising the files

The core picks a format by fixed bytes at the start of a file and doesn't fall back on another, so the signatures are narrow: every tag of the language, as alphaTab spells it and in lower case; a byte order mark or a blank line with a backslash after it; `//`, `/*`; and the durations a text can open with. `\` alone would take LaTeX and LilyPond files. A text that starts with a note or an indent isn't recognised, and the manual says so. `tests/contract.rs` checks the manifest against the reader's own list of tags.

## Reading

`lexer` → `parser` with `grammar` → `read`.

- **`grammar`** is a table: which words there are in each place, and the kinds of arguments each takes. alphaTex has arguments without parentheses (`\ts 3 4`), so how many a word takes decides where the next one begins.
- **A mistake refuses the text**, with its line and column, as in alphaTab. A half-read song would hide the mistake.
- **Limits**: 256 staves, 200,000 bars over all staves, 500,000 beats. A few characters (`*4000000000`) could otherwise ask for any amount of memory.
- **Strings** count from the highest, 1, as in OxiGuitar.
- **Bends** are in quarter tones at sixtieths of the beat; **the whammy bar** too.
- **Octaves.** alphaTab writes guitars and basses an octave above where they sound. OxiGuitar has a clef with an 8 for that, so an octave of display transposition becomes one, and `\ottava` moves it.
- **Ties** go on with the note on their string up to three bars back, as in alphaTab; with none there the note is struck, and the log says so.
- **Bar repeats** (`\simile`) hold the music of the bar they repeat, as OxiGuitar expects.
- **Lyrics.** alphaTab sings on tied and grace notes and OxiGuitar doesn't, so the syllables are dealt out again, both ways.
- **Unknown instruments** are a piano, as in alphaTab, and named.
- **Skipped and named**: how things look, sync points, MIDI banks, clefs with an 8 or 15 other than treble and bass 8vb.

## Writing

What the reader makes of the text is the score again, wherever alphaTex can hold it, and the second text is the first one, character for character. The text is for people: a line for each bar, durations, dynamics and tags only where they change, and nothing that alphaTex assumes by itself.

- Fermatas, and tempos inside a bar, go on the beat that starts there.
- Bars with nothing but empty beats are a bare `|`. The last bar of a song gets `()`, or alphaTab would leave it out.
- Drums are written by their General MIDI number, which alphaTab knows too.
- Pinch and feedback harmonics are written with the node OxiGuitar plays them at.

## Copying

A selection becomes whole bars: alphaTex has no place for half of one. `excerpt` makes a song of them, with the tempo, time, key, tuning and capo that hold where they start. Ties and bar repeats that point outside become notes; words and chords from outside are dropped, and the header too.

Pasted into a note, a copy has to show those bars and nothing else, and still have all they need (Mateus, 29 Dec 2026). So what the song doesn't show on them is written and hidden, in alphaTex's own words: `\tuning (…) { hide }`, `\tempo (96 "" 0 hide)` unless the first bar has a tempo mark of its own, `showDiagram false` on the chords, and `\defaultBarNumberDisplay hide`, since the numbers would start at 1. The library tells a program that draws the text what is hidden (`Hidden`); OxiGuitar itself, which has no place for it, shows its page as always.

## Tests

- `tests/language.rs`: what each part of the language reads as. `tests/read_write.rs`: scores and texts that come back the same, and the losses. `tests/copy.rs`: the copy tool. `tests/damaged_files.rs` and `fuzz/`: damaged texts.
- **The private corpus**, locally (`tests/corpus.rs`); `scripts/test-all.py` also saves every Guitar Pro file of it as alphaTex through the newest OxiGuitar.
- **Beside alphaTab 1.10**, before the first push. We gave both readers 547 texts from alphaTab's documentation and tests. They agree on 529, the 64 that both refuse included. 14 read differently on purpose: alphaTab thins out the points of bends after reading, leaves the bars of a `\simile` empty, drops hidden notes and numbers a few cymbals its own way. Three we read and alphaTab refuses (a string number given twice), and one it reads and we refuse (a bar of 10,000 beats). Then we wrote 102 Guitar Pro files of the private corpus as alphaTex and gave them to both: every note, duration and effect was the same but for those thinned-out bends. So were 306 copies of six bars from them.
