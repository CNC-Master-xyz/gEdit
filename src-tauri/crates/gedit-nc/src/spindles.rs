//! Which spindle the `S` in force belongs to, on a control whose spindles share the word `S`.
//!
//! Mazak in G-code series T writes the speed of the turning spindle (`M3`), of the milling spindle
//! (`M203`) and of the second turning spindle (`M303`) with the same `S` (EIA/ISO programming
//! manual H740PB0031E, PDF pages 462 and 478). A feed per revolution follows one of them, and its
//! time comes out wrong with the speed of another. A database without a second spindle group is not
//! concerned: nothing is asked and nothing changes there.

use std::collections::BTreeSet;

use crate::code_entry::{CodeEntries, CodeEntry};
use crate::json::Json;

/// The code groups that start and stop a spindle.
pub const GROUPS: [&str; 3] = ["spindle", "toolSpindle", "spindle2"];

/// The spindle an `M` code outside the code file may start. No group has this name.
pub const UNKNOWN: &str = "?";

#[derive(Default)]
pub struct Spindles {
    seen: BTreeSet<&'static str>,
    running: BTreeSet<&'static str>,
    /// The spindle the `S` in force was written for, if the program says so.
    owner: Option<&'static str>,
}

fn starts(entry: &CodeEntry) -> bool {
    ["spindle", "toolSpindle"]
        .iter()
        .any(|key| entry.sets.text(key) == Some("on"))
}

fn stops(entry: &CodeEntry) -> bool {
    ["spindle", "toolSpindle"]
        .iter()
        .any(|key| entry.sets.text(key) == Some("off"))
}

/// The spindles the codes of one block start. `G112 M3 S500` speaks to the other turret: its words
/// are data and start nothing here.
pub fn started(codes: &CodeEntries, written: &[&Json]) -> BTreeSet<&'static str> {
    spindles_with(codes, written, starts)
}

/// The spindles the codes of one block stop (`M5`).
pub fn stopped(codes: &CodeEntries, written: &[&Json]) -> BTreeSet<&'static str> {
    spindles_with(codes, written, stops)
}

fn spindles_with(
    codes: &CodeEntries,
    written: &[&Json],
    does: fn(&CodeEntry) -> bool,
) -> BTreeSet<&'static str> {
    let entries: Vec<CodeEntry> = written.iter().map(|entry| codes.of(entry)).collect();
    if entries.iter().any(|entry| entry.words_are_data) {
        return BTreeSet::new();
    }
    let those = entries.iter().filter(|entry| does(entry));
    let groups = those.filter_map(|entry| entry.json.get("group").as_str());
    groups
        .filter_map(|group| GROUPS.into_iter().find(|name| *name == group))
        .collect()
}

impl Spindles {
    /// `None` where the database knows one spindle only.
    pub fn of(codes: &[Json]) -> Option<Spindles> {
        let more = |entry: &Json| {
            entry
                .get("group")
                .as_str()
                .is_some_and(|group| GROUPS[1..].contains(&group))
        };
        codes.iter().any(more).then(Spindles::default)
    }

    /// Reads the codes of one line; `speed` says that the line wrote the `S` now in force.
    pub fn read(&mut self, codes: &CodeEntries, written: &[&Json], speed: bool) {
        let entries: Vec<CodeEntry> = written.iter().map(|entry| codes.of(entry)).collect();
        // `G112 M3 S500` speaks to the other turret: its words are data here.
        if entries.iter().any(|entry| entry.words_are_data) {
            return;
        }
        let mut started = BTreeSet::new();
        for entry in &entries {
            let group = entry.json.get("group").as_str();
            let Some(group) = GROUPS.into_iter().find(|name| group == Some(*name)) else {
                continue;
            };
            if starts(entry) {
                self.seen.insert(group);
                self.running.insert(group);
                started.insert(group);
            } else {
                self.running.remove(group);
            }
        }
        if speed {
            let of = if started.is_empty() {
                &self.running
            } else {
                &started
            };
            self.owner = of.first().copied().filter(|_| of.len() == 1);
        }
    }

    /// Whether the `S` in force is not surely the speed of the one spindle that turns.
    pub fn unsure(&self) -> bool {
        let one = self.running.len() == 1 && self.owner == self.running.first().copied();
        self.seen.len() > 1 && !one
    }
}
