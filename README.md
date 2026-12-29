# oxiguitar-alphatex

The alphaTex plugin for [OxiGuitar](https://github.com/mateusrdp/oxiguitar), a free, open-source guitar tablature and score viewer, editor and player for Windows, macOS and Linux. With it OxiGuitar opens and saves alphaTex files, and copies bars as alphaTex.

In plain words: alphaTex is a way to write music as plain text, made by [alphaTab](https://alphatab.net), the library many websites and apps show tablature with. Being text, it fits where a tablature file doesn't: in a message, in a program's source code, in the middle of a page of notes. This plugin reads and writes it. The [manual](https://mateusrdp.github.io/oxiguitar-alphatex/) says how to use it.

| Plugin file | Id | Reads | Writes |
| --- | --- | --- | --- |
| `alphatex.oxp` | `oxiguitar.alphatex` | alphaTex (.atex, .alphatex) | alphaTex (.atex) |

![OxiGuitar with two bars of a song selected, the page's right-click menu open and "Copy as alphaTex" in it](docs/images/copy.png)

**Copying.** Select some bars, right-click the page and pick **Copy as alphaTex**. This is what the clipboard has then:

```text
\defaultBarNumberDisplay hide
\tempo (96 "" 0 hide)

\track "Guitar" { instrument acousticguitarsteel }
\tuning (E4 B3 G3 D3 A2 E2) { hide }
\chord ("F" 1 1 2 3 3 1) { showDiagram false }
\chord ("C" 0 1 0 2 3 x) { showDiagram false }
\lyrics "lit-tle star, How I won-der"
:4 2.3.4{ch "F"} 2.3 :2 0.3.2{ch "C"} |
:4 3.4 3.4 2.4 2.4 |
```

The copy stands on its own: it has the tuning, tempo, time signature and key those bars have in the song, with their words and chords. In [Obsidian](https://github.com/mateusrdp/oxiguitar-obsidian), paste it into an `alphatex` code block and you see those bars in your note, and nothing else: what they need but don't show in the song is in the text, hidden.

**Opening.** The whole language: the header, tracks, staves, voices and drums; time and key signatures, clefs, tempos, sections, repeats, endings and jumps; dots, tuplets and grace notes; lyrics, chords, texts and dynamics; and every effect. What OxiGuitar has no place for (how wide a bar is drawn, for one) is named in the import log. A mistake in the text is shown with its line and column.

**Saving.** The text is made to be read and changed: a line for each bar, and nothing that goes without saying. It opens again as the same score, in OxiGuitar and in alphaTab. The little alphaTex can't hold is named before saving.

OxiGuitar recognises an alphaTex file by how it starts: a tag such as `\title`, a comment, or a duration such as `:4`. It needs OxiGuitar 1.0 or later.

[docs/design.md](docs/design.md) says what is read and how, what is left out, and why.

## Manual

The manual is at <https://mateusrdp.github.io/oxiguitar-alphatex/>. Its source is in [docs/manual](docs/manual). It covers what the plugin is for, how it works, what it needs and how to install it.

## Install

Every [release](https://github.com/mateusrdp/oxiguitar-alphatex/releases) holds a zip per system (Linux x86_64 and ARM64, Windows x86_64 and ARM64, macOS), a `.deb` and an `.rpm` for Linux, a per-user installer for Windows (no administrator needed), a `.pkg` for macOS, and a `SHA256SUMS` file. The [manual's install page](https://mateusrdp.github.io/oxiguitar-alphatex/install.html) says which one to use and how to keep it updated.

You can also copy `alphatex.oxp` from a zip into OxiGuitar's plugin folder by hand ([Installing](https://mateusrdp.github.io/oxiguitar-alphatex/install.html)).

Found a text it reads wrongly? Please [open an issue](https://github.com/mateusrdp/oxiguitar-alphatex/issues/new) with the text if you can share it.

## Testing

Every test, with one command (`--corpus DIR` adds your own files):

```sh
python3 scripts/test-all.py
```

## Build and test

Rust 1.99 or later from [rustup](https://rustup.rs). The plugin SDK and the score model come from OxiGuitar's repository by its git tag (`v1.0.0`); nothing of OxiGuitar's is on crates.io. No Rust library reads alphaTex, so the reader and the writer are our own code.

```sh
cargo test --workspace      # the language, and the plugin as an .oxp file
./build-oxp.sh              # dist/alphatex-VERSION-SYSTEM-ARCH.oxp
python3 scripts/test-all.py --corpus DIR   # every test on your own files, as the manual's Testing page says
```

What is where:

- `crates/oxiguitar-alphatex/`: the language, as a library that needs only OxiGuitar's score model. `lexer.rs` and `parser.rs` read the text, with `grammar.rs`, the table of its words; `read/` makes a score of it; `write.rs` and `write/` make text of a score; `excerpt.rs` makes a song of some bars; `names.rs`, `drums.rs` and `lyrics.rs` have the names, the drums and the words of songs.
- `src/lib.rs`: the plugin, with "Copy as alphaTex".
- `fixtures/`: songs written for the tests.
- `fuzz/`: a fuzz target for the reader ([fuzz/README.md](fuzz/README.md)).

## Releases

The maintainer releases with the Release button in oxiguitar-packages: it bumps the version, merges `develop` into `main` and tags it. [`release.yml`](.github/workflows/release.yml) then builds the plugin for every system with the packages' reusable plugin-release workflow, makes the packages and a draft release; publishing the draft starts [`publish.yml`](.github/workflows/publish.yml), which tells the package repositories. Every pull request gets the same builds as test builds, kept for 14 days under its Release run.

## Credits

alphaTex was designed by Daniel Kuschny and the contributors of [alphaTab](https://github.com/CoderLine/alphaTab) (MPL-2.0). This plugin follows their documentation and what their reader does; its code is our own. The idea of keeping alphaTex inside notes comes from [Tab Flow](https://github.com/LIUBINfighter/Obsidian-Tab-Flow) by Jay Bridge (MPL-2.0), an Obsidian plugin built on alphaTab. Built on OxiGuitar's plugin SDK. Thank you to all of them. The manual's [Credits](https://mateusrdp.github.io/oxiguitar-alphatex/credits.html) page has the full list.

## Licence

GPL-3.0-or-later. See LICENSE.
Contributions are welcome under the same terms; see
[CONTRIBUTING.md](CONTRIBUTING.md).
