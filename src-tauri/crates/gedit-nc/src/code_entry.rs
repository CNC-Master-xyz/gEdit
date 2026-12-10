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
#[derive(Clone, Copy, Debug)]
pub struct CodeEntry<'c> {
    /// The entry as the database writes it, for what is no data mark: its `code`,
    /// `aliases`, `group` and `params`.
    pub json: &'c Json,
    /// `sets`: what the code switches on.
    pub sets: Sets<'c>,
    /// `call`: the code runs another program or a section of this one and comes back. Only
    /// `true` counts.
    pub call: bool,
}

impl<'c> CodeEntry<'c> {
    /// Reads the marks of one entry. Anything that is not an object reads as an entry with no
    /// marks.
    pub fn read(json: &'c Json) -> CodeEntry<'c> {
        CodeEntry {
            json,
            sets: Sets::of(json),
            call: json.get("call").is_true(),
        }
    }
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
