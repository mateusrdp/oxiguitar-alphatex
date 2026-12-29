# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project
follows [Semantic Versioning](https://semver.org/). A release's number is
the plugin's own; the plugin interface it uses is in `manifest.json` and in
the release notes.

## [Unreleased]

## [1.0.0] - 2026-12-29

### Added

- **Opening and saving alphaTex**: `alphatex.oxp` opens and saves `.atex` and `.alphatex` files, the text format of [alphaTab](https://alphatab.net) (by Daniel Kuschny and contributors). It reads the whole language: tracks, staves, voices, drums, every note and beat effect, lyrics, chords, repeats and jumps. What has no place in a score is named in the import log, and a mistake in the text is shown with its line and column. What it writes opens again as the same score, in alphaTab too.
- **Copy as alphaTex**, on the page's right-click menu: the selected bars go to the clipboard as a text that stands on its own. Pasted where alphaTex is shown, it is those bars and nothing else: what they need but don't show in the song, such as the tuning, is in it and hidden.
- **A library**, `crates/oxiguitar-alphatex`, with the language alone, for OxiGuitar's Obsidian plugin and Android app.
