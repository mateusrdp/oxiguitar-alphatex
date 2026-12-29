// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mateus Rocha de Paula and the OxiGuitar contributors

//! Which arguments every tag and property takes. alphaTex may leave the
//! parentheses around arguments out (`\tempo 120 "Fast" 3.3`), so the parser
//! has to know where they end: at the first token that no [`Signature`] of
//! the word takes. The tables are alphaTab's language definitions, less what
//! only checks a value, which `read` does as it uses it.

/// The kinds of token a parameter takes, as bits.
type Kinds = u8;

/// A bare word.
pub(crate) const WORD: Kinds = 1;
/// A quoted text.
pub(crate) const QUOTED: Kinds = 2;
/// A number.
pub(crate) const NUMBER: Kinds = 4;
/// Either way to write a text.
const TEXT: Kinds = WORD | QUOTED;

/// How often a parameter is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Times {
    Once,
    Optional,
    /// Any number of times, parentheses around them allowed.
    Many,
}

/// One parameter.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Param {
    pub(crate) kinds: Kinds,
    pub(crate) times: Times,
    /// A number may have decimals.
    pub(crate) float: bool,
    /// The only words it takes, in lower case; empty for any.
    only: &'static [&'static str],
    /// Bare words it leaves to what comes after.
    never: &'static [&'static str],
}

impl Param {
    const fn new(kinds: Kinds) -> Param {
        Param {
            kinds,
            times: Times::Once,
            float: false,
            only: &[],
            never: &[],
        }
    }

    const fn opt(self) -> Param {
        Param {
            times: Times::Optional,
            ..self
        }
    }

    const fn many(self) -> Param {
        Param {
            times: Times::Many,
            ..self
        }
    }

    const fn only(self, only: &'static [&'static str]) -> Param {
        Param { only, ..self }
    }

    /// Whether it takes `word`, bare or quoted.
    pub(crate) fn takes_word(&self, word: &str, quoted: bool) -> bool {
        let listed = |list: &[&str]| list.iter().any(|w| word.eq_ignore_ascii_case(w));
        (self.only.is_empty() || listed(self.only)) && (quoted || !listed(self.never))
    }
}

/// One way to write a word's arguments.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Signature {
    pub(crate) params: &'static [Param],
    /// Only inside parentheses.
    pub(crate) strict: bool,
}

/// The ways to write a word's arguments; none for a word without any.
pub(crate) type Signatures = &'static [Signature];

const fn sig(params: &'static [Param]) -> Signature {
    Signature {
        params,
        strict: false,
    }
}

const T: Param = Param::new(TEXT);
const Q: Param = Param::new(QUOTED);
const N: Param = Param::new(NUMBER);
const F: Param = Param {
    float: true,
    ..Param::new(NUMBER)
};
const ANY: Param = Param::new(TEXT | NUMBER);

const NONE: Signatures = &[];
const ONE_TEXT: Signatures = &[sig(&[T])];
const ONE_NUMBER: Signatures = &[sig(&[N])];
const ONE_FLOAT: Signatures = &[sig(&[F])];
const NUMBERS: Signatures = &[sig(&[N.many()])];
const WORD_OR_NUMBER: Signatures = &[sig(&[ANY])];
/// A switch: `x`, `x true` or `x 0`.
const SWITCH: Signatures = &[sig(&[]), sig(&[T.only(&["true", "false"])]), sig(&[N])];

const ALIGN: Param = T.opt().only(&["left", "center", "right"]);
/// A line of the header: the text, how it is written, where it is.
const HEADER: Signatures = &[sig(&[T, Q.opt(), ALIGN])];
/// A line made of others: how it is written, where it is.
const HEADER_LAYOUT: Signatures = &[sig(&[Q, ALIGN])];
const STAFF_TYPES: Signatures = &[sig(&[T
    .many()
    .only(&["score", "tabs", "slash", "numbered"])])];
const LYRICS: Signatures = &[sig(&[Q]), sig(&[N, Q])];
const TUPLET: Signatures = &[sig(&[N]), sig(&[N, N])];
const DIRECTION: Param = T.opt().only(&["up", "down"]);
const HIDE: Param = Param::new(WORD).opt().only(&["hide"]);

const CURVE_STYLES: Param = T.only(&["default", "gradual", "fast"]);
const BENDS: Param = T.only(&[
    "custom",
    "bend",
    "release",
    "bendrelease",
    "hold",
    "prebend",
    "prebendbend",
    "prebendrelease",
]);
const DIVES: Param = T.only(&["custom", "dive", "dip", "hold", "predive", "predivedive"]);
const BEND: Signatures = &[
    sig(&[N.many()]),
    sig(&[BENDS, N.many()]),
    sig(&[CURVE_STYLES, N.many()]),
    sig(&[BENDS, CURVE_STYLES, N.many()]),
];
const WHAMMY: Signatures = &[
    sig(&[N.many()]),
    sig(&[DIVES, N.many()]),
    sig(&[CURVE_STYLES, N.many()]),
    sig(&[DIVES, CURVE_STYLES, N.many()]),
];

/// What a tag is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Group {
    /// The whole song.
    Score,
    /// Starts a track, a staff or a voice.
    Structure,
    /// The staff.
    Staff,
    /// The bar.
    Bar,
}

/// Every tag, in lower case: alphaTex reads them in any.
const TAGS: &[(&str, Group, Signatures)] = {
    use Group::{Bar, Score, Staff, Structure};
    &[
        ("title", Score, HEADER),
        ("subtitle", Score, HEADER),
        ("artist", Score, HEADER),
        ("album", Score, HEADER),
        ("words", Score, HEADER),
        ("music", Score, HEADER),
        ("wordsandmusic", Score, HEADER_LAYOUT),
        ("copyright", Score, HEADER),
        ("copyright2", Score, HEADER_LAYOUT),
        ("instructions", Score, ONE_TEXT),
        ("notices", Score, ONE_TEXT),
        ("tab", Score, HEADER),
        ("systemslayout", Score, NUMBERS),
        ("defaultsystemslayout", Score, ONE_NUMBER),
        ("showdynamics", Score, NONE),
        ("hidedynamics", Score, NONE),
        ("usesystemsignseparator", Score, NONE),
        ("tuningdisplaymode", Score, ONE_TEXT),
        ("lyricsplacement", Score, ONE_TEXT),
        ("fullbarcenteringmode", Score, ONE_TEXT),
        ("multibarrest", Score, NONE),
        ("bracketextendmode", Score, ONE_TEXT),
        ("singletracktracknamepolicy", Score, ONE_TEXT),
        ("multitracktracknamepolicy", Score, ONE_TEXT),
        ("firstsystemtracknamemode", Score, ONE_TEXT),
        ("othersystemstracknamemode", Score, ONE_TEXT),
        ("firstsystemtracknameorientation", Score, ONE_TEXT),
        ("othersystemstracknameorientation", Score, ONE_TEXT),
        ("extendbarlines", Score, NONE),
        (
            "chorddiagramsinscore",
            Score,
            &[sig(&[Param::new(WORD).opt().only(&["true", "false"])])],
        ),
        ("hideemptystaves", Score, NONE),
        ("hideemptystavesinfirstsystem", Score, NONE),
        ("showsinglestaffbrackets", Score, NONE),
        ("defaultbarnumberdisplay", Score, ONE_TEXT),
        ("defaultstaffdisplay", Score, STAFF_TYPES),
        ("track", Structure, &[sig(&[Q.opt(), Q.opt()])]),
        ("staff", Structure, NONE),
        ("voice", Structure, NONE),
        (
            "tuning",
            Staff,
            &[
                sig(&[T.only(&["piano", "none", "voice"])]),
                sig(&[T.many()]),
            ],
        ),
        ("chord", Staff, &[sig(&[T, ANY.many()])]),
        ("capo", Staff, ONE_NUMBER),
        ("lyrics", Staff, LYRICS),
        (
            "articulation",
            Staff,
            &[sig(&[Param::new(WORD).only(&["defaults"])]), sig(&[T, N])],
        ),
        ("displaytranspose", Staff, ONE_NUMBER),
        ("transpose", Staff, ONE_NUMBER),
        ("instrument", Staff, WORD_OR_NUMBER),
        ("bank", Staff, ONE_NUMBER),
        ("staffdisplay", Staff, STAFF_TYPES),
        ("staffrole", Staff, ONE_TEXT),
        ("ts", Bar, &[sig(&[T.only(&["common"])]), sig(&[N, N])]),
        ("ro", Bar, NONE),
        ("rc", Bar, ONE_NUMBER),
        // Several only in parentheses: in `\ae 1 2` the 2 is a drum note.
        ("ae", Bar, ONE_NUMBER),
        ("ks", Bar, ONE_TEXT),
        ("clef", Bar, WORD_OR_NUMBER),
        ("ottava", Bar, ONE_TEXT),
        (
            "tempo",
            Bar,
            &[
                sig(&[F, Q.opt()]),
                Signature {
                    params: &[F, Q, N.opt(), HIDE],
                    strict: true,
                },
            ],
        ),
        ("tf", Bar, WORD_OR_NUMBER),
        ("ac", Bar, NONE),
        (
            "section",
            Bar,
            &[
                sig(&[T]),
                sig(&[
                    T,
                    // The note after a section's name is not its second one.
                    Param {
                        never: &["x", "-", "r"],
                        ..T
                    },
                ]),
            ],
        ),
        ("jump", Bar, ONE_TEXT),
        ("ft", Bar, NONE),
        ("simile", Bar, ONE_TEXT),
        ("barlineleft", Bar, ONE_TEXT),
        ("barlineright", Bar, ONE_TEXT),
        ("scale", Bar, ONE_FLOAT),
        ("width", Bar, ONE_FLOAT),
        (
            "sync",
            Bar,
            &[sig(&[
                N,
                N,
                F,
                Param {
                    times: Times::Optional,
                    ..F
                },
            ])],
        ),
        ("accidentals", Bar, ONE_TEXT),
        ("spd", Bar, ONE_FLOAT),
        ("sph", Bar, ONE_FLOAT),
        ("spu", Bar, ONE_FLOAT),
        ("db", Bar, NONE),
        ("voicemode", Bar, ONE_TEXT),
        ("barnumberdisplay", Bar, ONE_TEXT),
        ("beaming", Bar, &[sig(&[N, N.many()])]),
        ("barnumber", Bar, WORD_OR_NUMBER),
        ("bardisplay", Bar, STAFF_TYPES),
    ]
};

const TRACK_PROPERTIES: &[(&str, Signatures)] = &[
    ("color", &[sig(&[Q])]),
    ("systemslayout", NUMBERS),
    ("defaultsystemslayout", ONE_NUMBER),
    ("solo", NONE),
    ("mute", NONE),
    ("volume", ONE_FLOAT),
    ("balance", ONE_FLOAT),
    ("instrument", WORD_OR_NUMBER),
    ("bank", ONE_NUMBER),
    ("multibarrest", NONE),
];

const STAFF_PROPERTIES: &[(&str, Signatures)] = &[
    ("score", &[sig(&[N.opt()])]),
    ("tabs", NONE),
    ("slash", NONE),
    ("numbered", NONE),
];

const CHORD_PROPERTIES: &[(&str, Signatures)] = &[
    ("firstfret", ONE_NUMBER),
    ("barre", NUMBERS),
    ("showdiagram", SWITCH),
    ("showfingering", SWITCH),
    ("showname", SWITCH),
];

/// How a kind of staff looks: read past, since OxiGuitar has its own ways.
const DISPLAY_PROPERTIES: &[(&str, Signatures)] = &[
    ("clefvisibility", SWITCH),
    ("clefplacement", ONE_TEXT),
    ("clefsystems", ONE_TEXT),
    ("ksvisibility", SWITCH),
    ("ksplacement", ONE_TEXT),
    ("kssystems", ONE_TEXT),
    ("tsvisibility", SWITCH),
    ("tsplacement", ONE_TEXT),
    ("tssystems", ONE_TEXT),
    ("restsvisibility", SWITCH),
    ("restsplacement", ONE_TEXT),
    ("restssystems", ONE_TEXT),
    ("barnumber", ONE_TEXT),
    ("rhythm", ONE_TEXT),
    ("notes", ONE_TEXT),
];

const TUNING_PROPERTIES: &[(&str, Signatures)] = &[("hide", NONE), ("label", &[sig(&[Q])])];

const LYRICS_PROPERTIES: &[(&str, Signatures)] = &[("voice", ONE_NUMBER)];

const DURATION_PROPERTIES: &[(&str, Signatures)] = &[("tu", TUPLET)];

const NOTE_PROPERTIES: &[(&str, Signatures)] = {
    const HARMONIC: Signatures = &[sig(&[Param {
        times: Times::Optional,
        ..F
    }])];
    const LINK: Signatures = &[sig(&[]), sig(&[Q])];
    const CURVE: Signatures = &[sig(&[DIRECTION])];
    &[
        ("nh", NONE),
        ("ah", HARMONIC),
        ("th", HARMONIC),
        ("ph", HARMONIC),
        ("sh", HARMONIC),
        ("fh", HARMONIC),
        ("v", NONE),
        ("vw", NONE),
        ("sl", LINK),
        ("ss", LINK),
        ("sib", NONE),
        ("sia", NONE),
        ("sou", NONE),
        ("sod", NONE),
        ("psu", NONE),
        ("psd", NONE),
        ("h", LINK),
        ("lht", NONE),
        ("g", NONE),
        ("ac", NONE),
        ("hac", NONE),
        ("ten", NONE),
        ("tr", &[sig(&[N, N.opt()])]),
        ("pm", NONE),
        ("st", NONE),
        ("sti", NONE),
        ("lr", NONE),
        ("x", NONE),
        ("t", CURVE),
        ("-", CURVE),
        ("turn", NONE),
        ("iturn", NONE),
        ("umordent", NONE),
        ("lmordent", NONE),
        ("string", &[sig(&[]), sig(&[N])]),
        ("hide", NONE),
        ("b", BEND),
        ("be", BEND),
        ("lf", ONE_NUMBER),
        ("rf", ONE_NUMBER),
        ("acc", ONE_TEXT),
        ("slur", &[sig(&[T, DIRECTION])]),
        ("playbackvelocity", ONE_NUMBER),
        ("playbackvelocitygain", ONE_FLOAT),
        ("playbackstartoffset", ONE_FLOAT),
        ("durationpercent", ONE_FLOAT),
        ("playbackendoffset", ONE_FLOAT),
    ]
};

const BEAT_PROPERTIES: &[(&str, Signatures)] = {
    const BRUSH: Signatures = &[sig(&[N.opt()])];
    &[
        ("f", NONE),
        ("fo", NONE),
        ("vs", NONE),
        ("v", NONE),
        ("vw", NONE),
        ("s", NONE),
        ("p", NONE),
        ("tt", NONE),
        ("d", NONE),
        ("dd", NONE),
        ("su", NONE),
        ("sd", NONE),
        ("cre", NONE),
        ("dec", NONE),
        ("spd", NONE),
        ("sph", NONE),
        ("spu", NONE),
        ("spe", NONE),
        ("slashed", NONE),
        ("ds", NONE),
        ("glpf", NONE),
        ("glpt", NONE),
        ("waho", NONE),
        ("wahc", NONE),
        ("legatoorigin", &[sig(&[DIRECTION])]),
        ("timer", NONE),
        ("tu", TUPLET),
        ("txt", ONE_TEXT),
        ("lyrics", LYRICS),
        ("tb", WHAMMY),
        ("tbe", WHAMMY),
        ("bu", BRUSH),
        ("bd", BRUSH),
        ("au", BRUSH),
        ("ad", BRUSH),
        ("ch", ONE_TEXT),
        (
            "gr",
            &[sig(&[T.opt().only(&[
                "onbeat",
                "beforebeat",
                "bendgrace",
                "ob",
                "bb",
                "b",
            ])])],
        ),
        (
            "graceslash",
            &[sig(&[Param::new(WORD).opt().only(&["true", "false"])])],
        ),
        ("size", ONE_TEXT),
        ("dy", ONE_TEXT),
        ("tempo", &[sig(&[N, HIDE]), sig(&[N, Q, HIDE])]),
        ("volume", ONE_FLOAT),
        ("balance", ONE_FLOAT),
        ("tp", &[sig(&[N, T.opt().only(&["default", "buzzroll"])])]),
        ("barre", &[sig(&[N, T.opt().only(&["full", "half"])])]),
        ("rasg", ONE_TEXT),
        ("ot", ONE_TEXT),
        ("instrument", WORD_OR_NUMBER),
        ("bank", ONE_NUMBER),
        (
            "fermata",
            &[sig(&[
                T,
                Param {
                    times: Times::Optional,
                    ..F
                },
            ])],
        ),
        ("beam", ONE_TEXT),
        ("restdisplaypitch", ONE_TEXT),
        ("displayduration", ONE_FLOAT),
    ]
};

/// Where properties stand, which says which there are.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Owner<'a> {
    /// A tag, by its name.
    Tag(&'a str),
    /// A change of duration (`:8 {tu 3}`).
    Duration,
    /// A note, which also takes the properties of its beat.
    Note,
    /// A beat.
    Beat,
}

/// A tag's group and arguments, by its name in lower case.
pub(crate) fn tag(name: &str) -> Option<(Group, Signatures)> {
    TAGS.iter()
        .find(|(n, ..)| *n == name)
        .map(|(_, group, signatures)| (*group, *signatures))
}

/// A property's arguments, by its name in lower case.
pub(crate) fn property(owner: Owner<'_>, name: &str) -> Option<Signatures> {
    let tables: &[&[(&str, Signatures)]] = match owner {
        Owner::Tag("track") => &[TRACK_PROPERTIES],
        Owner::Tag("staff") => &[STAFF_PROPERTIES],
        Owner::Tag("chord") => &[CHORD_PROPERTIES],
        Owner::Tag("tuning") => &[TUNING_PROPERTIES],
        Owner::Tag("lyrics") => &[LYRICS_PROPERTIES],
        Owner::Tag("defaultstaffdisplay" | "staffdisplay" | "bardisplay") => &[DISPLAY_PROPERTIES],
        Owner::Tag(_) => &[],
        Owner::Duration => &[DURATION_PROPERTIES],
        Owner::Note => &[NOTE_PROPERTIES, BEAT_PROPERTIES],
        Owner::Beat => &[BEAT_PROPERTIES],
    };
    tables
        .iter()
        .flat_map(|t| t.iter())
        .find(|(n, _)| *n == name)
        .map(|(_, signatures)| *signatures)
}

/// Every tag's name, in lower case and without its backslash: a text that
/// starts with one of them is alphaTex.
pub fn tags() -> impl Iterator<Item = &'static str> {
    TAGS.iter().map(|(name, ..)| *name)
}
