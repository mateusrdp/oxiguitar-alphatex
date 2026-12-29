// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mateus Rocha de Paula and the OxiGuitar contributors

//! The contract suite: builds this crate as an `.oxp` file and checks it
//! through OxiGuitar's own plugin host, as the app would load it. `cargo
//! test` runs it with the rest.

use std::path::Path;

use oxiguitar_plugin::api::manifest::Manifest;
use oxiguitar_plugin::api::signature::Sniff;

fn manifest() -> Manifest {
    serde_json::from_str(include_str!("../manifest.json")).expect("the manifest reads")
}

fn recognises(data: &[u8]) -> bool {
    let sniff = Sniff::new(data);
    let manifest = manifest();
    manifest.formats[0]
        .signatures
        .iter()
        .any(|s| s.matches(&sniff))
}

#[test]
fn the_plugin_file_keeps_the_contract() {
    let crate_folder = Path::new(env!("CARGO_MANIFEST_DIR"));
    let oxp = oxiguitar_plugin_test::build(crate_folder, env!("CARGO_PKG_NAME"), "alphatex", false)
        .expect("the .oxp file builds");
    let report = oxiguitar_plugin_test::check(&oxp);
    for passed in &report.passed {
        println!("ok    {passed}");
    }
    assert!(report.ok(), "failed: {:#?}", report.failed);
}

#[test]
fn every_tag_starts_an_alphatex_file() {
    for tag in oxiguitar_alphatex::tags() {
        assert!(recognises(format!("\\{tag} 1").as_bytes()), "\\{tag}");
    }
    for start in [
        "\\defaultSystemsLayout 3",
        "\\showDynamics",
        "\u{feff}\\title \"x\"",
        "\n\\title \"x\"",
        "\r\n\\title \"x\"",
        "// a comment",
        "/* another */",
        ":8 3.3 5.3",
    ] {
        assert!(recognises(start.as_bytes()), "{start}");
    }
    // What the plugin writes, it must open again.
    let empty = oxiguitar_alphatex::write(&oxiguitar_model::Score::new());
    assert!(recognises(empty.text.as_bytes()));
    assert!(recognises(include_bytes!("../fixtures/twinkle.atex")));
}

#[test]
fn other_files_are_left_alone() {
    for other in [
        &b"\x18FICHIER GUITAR PRO v5.00"[..],
        b"MThd",
        b"<?xml version=\"1.0\"?><score-partwise/>",
        b"PK\x03\x04",
        b"\\version \"2.24.0\"",
        b"\\documentclass{article}",
        b"\\relative c' { c4 }",
        b"{\\rtf1",
        b"X:1\nT:Tune",
        b"Dear diary",
        b"",
    ] {
        assert!(!recognises(other), "{}", String::from_utf8_lossy(other));
    }
}

#[test]
fn copying_is_on_the_page_s_menu() {
    let manifest = manifest();
    let tool = &manifest.tools[0];
    assert_eq!(tool.id, oxiguitar_alphatex_plugin::COPY);
    assert_eq!(tool.menu.as_deref(), Some("Page"));
    // So it works while the song plays.
    assert!(!tool.edits);
}
