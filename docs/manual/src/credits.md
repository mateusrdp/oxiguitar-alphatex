# Credits

alphaTex isn't ours. It was made by **Daniel Kuschny** and the contributors of [alphaTab](https://alphatab.net), who designed the language, documented it and gave it to everyone. This plugin exists because of their work. Thank you.

## What we follow

| Project | Authors | What we took | Licence |
| --- | --- | --- | --- |
| [alphaTab](https://github.com/CoderLine/alphaTab) | Daniel Kuschny (CoderLine) and contributors | The alphaTex language: its grammar, the names of its tags, instruments and drums, and what they mean. Our code is written anew in Rust and follows what alphaTab's reader does | MPL-2.0 |
| [Tab Flow](https://github.com/LIUBINfighter/Obsidian-Tab-Flow) | Jay Bridge (LIUBINfighter) | The idea: alphaTex in the middle of a note, in Obsidian. No code | MPL-2.0 |

## Code we use

| Project | Authors | What it does here | Licence |
| --- | --- | --- | --- |
| [OxiGuitar's plugin SDK](https://github.com/mateusrdp/oxiguitar) (`oxiguitar-plugin`, `oxiguitar-model`, and `oxiguitar-plugin-test` for the tests) | Mateus Rocha de Paula and the OxiGuitar contributors | The plugin interface and the score model | MIT OR Apache-2.0 for the interface and SDK; GPL-3.0-or-later for the model |
| [serde_json](https://github.com/serde-rs/json) | Erick Tryzelaar, David Tolnay and contributors | Reading the plugin's manifest | MIT OR Apache-2.0 |
| [Rust](https://www.rust-lang.org/) and its standard library | The Rust Project | Everything else | MIT OR Apache-2.0 |

## Tools

| Tool | Use |
| --- | --- |
| [alphaTab](https://github.com/CoderLine/alphaTab) 1.10 | Read hundreds of texts beside our reader while we wrote it, to compare the two. It isn't part of the plugin or its tests |
| [cargo-fuzz](https://github.com/rust-fuzz/cargo-fuzz) and [libfuzzer-sys](https://github.com/rust-fuzz/libfuzzer) | Fuzzing the reader (`fuzz/`) |
| [mdBook](https://github.com/rust-lang/mdBook) | Builds this manual |
| [cargo-deny](https://github.com/EmbarkStudios/cargo-deny) | Checks the licences of everything we build with |
