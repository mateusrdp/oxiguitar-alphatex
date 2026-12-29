# How to use it

## Check it is installed

**Tools → Plugins…** lists every plugin OxiGuitar found, with its version, and lets you switch any of them off. alphaTex should be there.

## Copy bars as alphaTex

1. Select the bars you want, on one track or several.
2. Right-click the page and pick **Copy as alphaTex**.
3. Paste it wherever you write.

If you select only some beats, you get the bars they are in. With nothing selected, you get the bar the caret is in. The line at the bottom of the window says which bars were copied.

The copy stands on its own: it starts with the tuning, the tempo, the time signature and the key those bars have in the song. It has the words and chords of those bars only, and a note tied to one you didn't copy is struck again. The title stays behind.

Where the text is shown as a score, you see those bars and nothing else. The tuning, the tempo and the chord shapes are written in it, but hidden. To show one of them, delete its `hide`.

It works while the song plays, too.

### In an Obsidian note

Put the copied text between these two lines, and [OxiGuitar for Obsidian](https://github.com/mateusrdp/oxiguitar-obsidian) shows it as a score:

````text
```alphatex
:4 3.5 3.5 0.3 0.3 |
```
````

## Open an alphaTex file

**File → Open…** and pick an `.atex` or `.alphatex` file. If there is a mistake in the text, OxiGuitar says on which line and in which column it is.

OxiGuitar looks at how a file starts to know what it is. An alphaTex file has to start with a tag such as `\title`, with a comment, or with a duration such as `:4`. If yours starts with a note, put `\title ""` in front.

## Save as alphaTex

**File → Save As…** and pick alphaTex (`.atex`). alphaTex can hold nearly all of a song. Before saving, OxiGuitar lists what it can't. What to expect:

- **Sudden tempo changes** where the song slows down or speeds up little by little.
- **One loudness for a whole chord.**
- **No colours** for bars and sections.
- **Tuplets inside tuplets** become one tuplet of the same length.
- **Drums** alphaTex doesn't know are left out.

The text is meant for you to read and change: each bar has a line, and nothing that goes without saying is written.

## What you'll see

- **Notes on a tablature and drums look the same as in alphaTab.** We compared the two on hundreds of texts.
- **An instrument name nobody knows becomes a piano.** alphaTab does the same.
- **Looks are left out.** alphaTex can also say how wide a bar is drawn, or whether a clef is hidden. OxiGuitar lays out the page itself, so it skips those words and says so.
