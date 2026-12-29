# alphaTex plugin

This plugin lets OxiGuitar open and save alphaTex (`.atex` and `.alphatex` files), and copy bars of any open song as alphaTex, ready to paste into a note, a web page or a chat.

It makes no sound of its own.

## What alphaTex is

alphaTex is a way to write music as plain text, made by [alphaTab](https://alphatab.net), the library many websites and apps show tablature with. It looks like this:

```text
\title "Twinkle, Twinkle, Little Star"
\tempo 96
:4 3.5 3.5 0.3 0.3 | 2.3 2.3 :2 0.3 |
```

`3.5` is fret 3 on string 5 (string 1 is the thinnest), `:4` says that quarter notes follow, and `|` ends a bar. There is a word for nearly everything a tablature has: bends, slides, chords, lyrics, repeats, drums, several tracks. [alphaTab's documentation](https://alphatab.net/docs/alphatex/introduction) explains them all.

Being text, it goes where a tablature file doesn't: into a message, a program's source code or the middle of a page of notes. OxiGuitar's [Obsidian plugin](https://github.com/mateusrdp/oxiguitar-obsidian) shows alphaTex written right inside a note.

## What comes across

The header; every track with its tuning, capo, instrument, volume and pan; staves with notation, tablature or both; several voices; drums; time and key signatures, clefs, tempo changes, sections, repeats, endings and jumps; note values with dots, tuplets and grace notes; dynamics, lyrics, chords and texts; and the effects: bends, whammy bar, slides, hammer-ons, vibrato, harmonics, palm mutes, trills, tremolo picking, strums, fingerings and the rest. What one side has no place for is listed when you open or save.
