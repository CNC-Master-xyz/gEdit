//! The code entry: one entry of the code database, read once per run.
//!
//! The context gives a command the code database as JSON (`CodeDb.codes`, the TypeScript
//! `CodeEntry` in `src/lib/core/codes/types.ts`). The run frame reads it into
//! [`CodeEntries`] one time, and every command, the path walker and the Backplot read the data
//! marks of an entry here, never from the JSON: a mark is read in one place, with one meaning
//! and one test (`tests/code_entry.rs`). The members keep the names of the data files.
//!
//! What an entry carries besides its marks (its code, aliases, group and parameters) is the
//! entry as written, [`CodeEntry::json`].

use std::ops::Deref;

use crate::json::{Json, Obj};

static NULL: Json = Json::Null;

/// What a code switches on (`CodeEntry.sets`, the TypeScript `CodeSets`): the entry's `sets`
/// object, or nothing when the member is absent or not an object.
///
/// The commands read `sets` in three spellings before the code entry (the object or null; the
/// member as written; the object of an object, or null). Every reader asked the result only for
/// a member or whether it has one, and those answers are the same in all three: the one
/// spelling is this.
#[derive(Clone, Copy, Debug, Default)]
pub struct Sets<'c> {
    obj: Option<&'c Obj>,
}

impl<'c> Sets<'c> {
    /// The `sets` of an entry: its object, or nothing.
    pub fn of(entry: &'c Json) -> Sets<'c> {
        Sets {
            obj: entry.get("sets").as_obj(),
        }
    }

    /// The entry has a `sets` object.
    pub fn is_some(&self) -> bool {
        self.obj.is_some()
    }

    /// The value of `member`; null when it is absent or the entry has no `sets`.
    pub fn get(&self, member: &str) -> &'c Json {
        self.obj.and_then(|obj| obj.get(member)).unwrap_or(&NULL)
    }

    /// The value of `member` when it is text.
    pub fn text(&self, member: &str) -> Option<&'c str> {
        self.get(member).as_str()
    }

    /// `sets` names `member`, whatever its value (null included).
    pub fn has(&self, member: &str) -> bool {
        self.obj.is_some_and(|obj| obj.contains_key(member))
    }

    /// Python's truth of `sets`: the entry has a `sets` object with a member.
    pub fn truthy(&self) -> bool {
        self.obj.is_some_and(|obj| !obj.is_empty())
    }

    /// The value of `member` when it is one of `allowed`.
    fn one_of(&self, member: &str, allowed: &[&'static str]) -> Option<&'c str> {
        self.text(member).filter(|text| allowed.contains(text))
    }

    /// Which side of the speed range this code's `S` bounds (`speedLimit`,
    /// `speedLimitBound`): `upper` (also when the bound is not given) or `lower`; `None` when
    /// the code sets no speed limit.
    pub fn speed_limit_bound(&self) -> Option<&'static str> {
        if !self.get("speedLimit").is_true() {
            return None;
        }
        Some(if self.text("speedLimitBound") == Some("lower") {
            "lower"
        } else {
            "upper"
        })
    }

    /// `tcp`: `on` or `off` for a code that switches tool centre point control, else `None`.
    pub fn tcp(&self) -> Option<&'c str> {
        self.one_of("tcp", &["on", "off"])
    }

    /// `arcDirection`: `cw` or `ccw`, the direction of the arc the code cuts; only with
    /// `path` `arc`, else `None`.
    pub fn arc_direction(&self) -> Option<&'c str> {
        if self.text("path") != Some("arc") {
            return None;
        }
        self.one_of("arcDirection", &["cw", "ccw"])
    }

    /// `compSide`: `left` or `right`, the side the tool keeps to under the compensation code;
    /// only with `radiusComp` `on`, else `None`.
    pub fn comp_side(&self) -> Option<&'c str> {
        if self.text("radiusComp") != Some("on") {
            return None;
        }
        self.one_of("compSide", &["left", "right"])
    }
}

/// One entry of the code database, its data marks read.
///
/// A flag mark counts only when it is `true` (`is True`). Where a command of the Python
/// scripts reads a mark by its truth value instead (`1` and `"yes"` count too), the entry
/// keeps that reading as a variant of its own, named `…_truthy`; the two differ only for a
/// database that writes a flag as something other than a boolean.
#[derive(Clone, Copy, Debug)]
pub struct CodeEntry<'c> {
    /// The entry as the database writes it, for what is no data mark: its `code`,
    /// `aliases`, `group`, `params` and the schemas of a cycle.
    pub json: &'c Json,
    /// `sets`: what the code switches on.
    pub sets: Sets<'c>,
    /// `call`: the code runs another program or a section of this one and comes back.
    pub call: bool,
    /// The first parameter (an object) that holds the number of the program a code calls
    /// (`CodeParam.programNumber`, `plain` or `packed`: any true value), or `None`.
    pub program_number: Option<&'c Json>,
    /// [`CodeEntry::program_number`] among the parameters with a text `address` only (the
    /// reading of the cycle expansion and of the geometry checks).
    pub program_number_addressed: bool,
    /// `modal`: the code stays in force until another code of its group.
    pub modal: bool,
    /// `wordsAreData`: every word of a block with this code is data, no position.
    pub words_are_data: bool,
    /// What the axis words of a block with this code are: `data` (also for
    /// [`CodeEntry::words_are_data`]), `machine` (`axisWords`), or `None`: positions in the
    /// program's own frame.
    pub axis_words: Option<&'c str>,
    /// `axisWords` by its truth value, whatever it says.
    pub axis_words_truthy: bool,
    /// `fNotFeed`: the feed word of a block with this code is no feed (a dwell time).
    pub f_not_feed: bool,
    /// `pitchFeed`: the feed word of a block with this code is a thread pitch.
    pub pitch_feed: bool,
    /// `pitchFeedAmbiguous`: the code is a threading cycle on some controls only.
    pub pitch_feed_ambiguous: bool,
    /// `tapping`: the code taps or cuts a thread with the spindle and the feed in step.
    pub tapping: bool,
    /// `tapping` by its truth value.
    pub tapping_truthy: bool,
    /// `tappingElsewhere`: the code taps on other controls of the family.
    pub tapping_elsewhere: bool,
    /// `pitchFeed`, `tapping` or `pitchFeedAmbiguous` by their truth value: the cycle
    /// expansion's test for a code that keeps the spindle and the feed in step.
    pub threads_truthy: bool,
    /// `expand`: the schema a cycle expands by (one schema, or `{by, cases}`); `None` when
    /// it is absent, empty or not an object.
    pub expand: Option<&'c Json>,
}

impl<'c> CodeEntry<'c> {
    /// Reads the marks of one entry. Anything that is not an object reads as an entry with no
    /// marks.
    pub fn read(json: &'c Json) -> CodeEntry<'c> {
        let mut read = CodeEntry {
            json,
            sets: Sets::default(),
            call: false,
            program_number: None,
            program_number_addressed: false,
            modal: false,
            words_are_data: false,
            axis_words: None,
            axis_words_truthy: false,
            f_not_feed: false,
            pitch_feed: false,
            pitch_feed_ambiguous: false,
            tapping: false,
            tapping_truthy: false,
            tapping_elsewhere: false,
            threads_truthy: false,
            expand: None,
        };
        let obj = match json.as_obj() {
            Some(obj) => obj,
            None => return read,
        };
        // One pass over the members (a key is there once: the parser keeps the last).
        let mut axis_words = &NULL;
        let mut threads = false;
        for (key, value) in obj.iter() {
            match key {
                "sets" => {
                    read.sets = Sets {
                        obj: value.as_obj(),
                    }
                }
                "call" => read.call = value.is_true(),
                "params" => {
                    read.program_number = program_number_of(json, false);
                    read.program_number_addressed = program_number_of(json, true).is_some();
                }
                "modal" => read.modal = value.is_true(),
                "wordsAreData" => read.words_are_data = value.is_true(),
                "axisWords" => axis_words = value,
                "fNotFeed" => read.f_not_feed = value.is_true(),
                "pitchFeed" => {
                    read.pitch_feed = value.is_true();
                    threads |= value.truthy();
                }
                "pitchFeedAmbiguous" => {
                    read.pitch_feed_ambiguous = value.is_true();
                    threads |= value.truthy();
                }
                "tapping" => {
                    read.tapping = value.is_true();
                    read.tapping_truthy = value.truthy();
                    threads |= value.truthy();
                }
                "tappingElsewhere" => read.tapping_elsewhere = value.is_true(),
                "expand" => read.expand = expand_of(json),
                _ => {}
            }
        }
        read.axis_words = if read.words_are_data {
            Some("data")
        } else {
            one_of(axis_words, &["data", "machine"])
        };
        read.axis_words_truthy = axis_words.truthy();
        read.threads_truthy = threads;
        read
    }

    /// The parameters of the entry that are objects (`CodeEntry.params`).
    pub fn params(&self) -> impl Iterator<Item = &'c Json> {
        params_of(self.json)
    }

    /// The parameters of the entry that are objects with a text `address`.
    pub fn addressed_params(&self) -> impl Iterator<Item = &'c Json> {
        addressed_params_of(self.json)
    }
}

/// [`CodeEntry::axis_words`] of an entry that is not read into code entries (one a caller
/// lends).
pub fn axis_words_of(entry: &Json) -> Option<&str> {
    if entry.get("wordsAreData").is_true() {
        return Some("data");
    }
    one_of(entry.get("axisWords"), &["data", "machine"])
}

/// [`CodeEntry::expand`] of an entry that is not read into code entries.
pub fn expand_of(entry: &Json) -> Option<&Json> {
    let value = entry.get("expand");
    value.as_obj().filter(|obj| !obj.is_empty()).map(|_| value)
}

/// The parameters of an entry that are objects; none when the entry has no `params` list.
pub fn params_of(entry: &Json) -> impl Iterator<Item = &Json> {
    entry
        .get("params")
        .items()
        .iter()
        .filter(|param| param.as_obj().is_some())
}

/// The parameters of an entry that are objects with a text `address`.
pub fn addressed_params_of(entry: &Json) -> impl Iterator<Item = &Json> {
    params_of(entry).filter(|param| param.get("address").as_str().is_some())
}

/// The first parameter (of those with an address when `addressed`) that holds a program
/// number.
fn program_number_of(entry: &Json, addressed: bool) -> Option<&Json> {
    params_of(entry).find(|param| {
        param.get("programNumber").truthy()
            && (!addressed || param.get("address").as_str().is_some())
    })
}

/// The value of `member` when it is text and one of `allowed`.
fn one_of<'a>(value: &'a Json, allowed: &[&str]) -> Option<&'a str> {
    value.as_str().filter(|text| allowed.contains(text))
}

/// The code database of a run, read into code entries one time. It dereferences to the entries
/// in database order; [`CodeEntries::json`] is the database as written.
#[derive(Clone, Debug, Default)]
pub struct CodeEntries<'c> {
    json: &'c [Json],
    entries: Vec<CodeEntry<'c>>,
}

impl<'c> CodeEntries<'c> {
    /// Reads every entry of `codes` (the context's `codes` list).
    pub fn read(codes: &'c [Json]) -> CodeEntries<'c> {
        CodeEntries {
            json: codes,
            entries: codes.iter().map(CodeEntry::read).collect(),
        }
    }

    /// The database as written.
    pub fn json(&self) -> &'c [Json] {
        self.json
    }

    /// The place of `entry` in the database when it is one of its own entries (the same
    /// object, not an equal one).
    pub fn place_of(&self, entry: &Json) -> Option<usize> {
        let size = std::mem::size_of::<Json>();
        let start = self.json.as_ptr() as usize;
        let at = (entry as *const Json as usize).checked_sub(start)?;
        let place = at / size;
        (at % size == 0 && place < self.json.len()).then_some(place)
    }

    /// The code entry of `entry`: the one read for it when it is an entry of the database,
    /// else (an entry lent by a command, a copy with a changed member) read now.
    pub fn of<'e>(&self, entry: &'e Json) -> CodeEntry<'e>
    where
        'c: 'e,
    {
        match self.place_of(entry) {
            Some(place) => self.entries[place],
            None => CodeEntry::read(entry),
        }
    }
}

impl<'c> Deref for CodeEntries<'c> {
    type Target = [CodeEntry<'c>];

    fn deref(&self) -> &[CodeEntry<'c>] {
        &self.entries
    }
}
