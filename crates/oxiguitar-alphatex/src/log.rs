// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mateus Rocha de Paula and the OxiGuitar contributors

//! What the text holds that the score can't carry, or the other way round:
//! one entry per kind, counted, with the first place it happened, as
//! OxiGuitar's plugin guide asks.

/// One kind of thing left out or changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// It is not in the result; otherwise it is there in another form.
    pub lost: bool,
    /// What happened.
    pub message: String,
    /// The first place it did, such as "bar 3 of track 1".
    pub place: String,
    /// How many times.
    pub count: u32,
}

/// A log being written.
#[derive(Debug, Default)]
pub(crate) struct Log {
    entries: Vec<Entry>,
}

impl Log {
    /// Something was lost: it is not in the result.
    pub(crate) fn lost(&mut self, message: impl Into<String>, place: impl Into<String>) {
        self.add(true, message.into(), place.into());
    }

    /// Something was changed or approximated, nothing lost.
    pub(crate) fn note(&mut self, message: impl Into<String>, place: impl Into<String>) {
        self.add(false, message.into(), place.into());
    }

    fn add(&mut self, lost: bool, message: String, place: String) {
        if let Some(e) = self
            .entries
            .iter_mut()
            .find(|e| e.message == message && e.lost == lost)
        {
            e.count = e.count.saturating_add(1);
            return;
        }
        self.entries.push(Entry {
            lost,
            message,
            place,
            count: 1,
        });
    }

    /// The entries, in the order they first happened.
    pub(crate) fn into_entries(self) -> Vec<Entry> {
        self.entries
    }
}

/// "bar 12 of track 2", as places read; both counted from 0 here.
pub(crate) fn place(bar: usize, track: usize) -> String {
    format!("bar {} of track {}", bar + 1, track + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_entry_per_kind_counted() {
        let mut log = Log::default();
        log.lost("a", place(0, 0));
        log.lost("a", place(1, 0));
        log.note("a", place(2, 1));
        let e = log.into_entries();
        assert_eq!(e.len(), 2);
        assert_eq!(e[0].count, 2);
        assert_eq!(e[0].place, "bar 1 of track 1");
        assert!(!e[1].lost);
    }
}
