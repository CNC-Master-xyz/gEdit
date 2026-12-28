//! The code entry: one entry of the code database, read once per run.
//!
//! The context gives a command the code database as JSON (`CodeDb.codes`, the TypeScript
//! `CodeEntry` in `src/lib/core/codes/types.ts`). The run frame reads it into
//! [`CodeEntries`] one time, and every command, the path walker and the Backplot read the data
//! marks of an entry here, never from the JSON: a mark is read in one place, with one meaning
//! and one test (`tests/code_entry.rs`). The members keep the names of the data files.
//!
//! What an entry carries besides its marks (its code, aliases, group and parameters) is the
//! entry as written, [`CodeEntry::json`]. The one question the marks answer together, "may
//! this block call a program", is [`may_call`]. A test of `tests/code_entry.rs` searches the
//! crate's sources for a mark read anywhere else.

use std::ops::Deref;

use crate::json::{Json, Obj};
use crate::modal;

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
    /// `argumentsBehind`: the words of the blocks behind the code are its arguments too, until
    /// a code of its group ends it (Fanuc `G66.1` … `G67`). Only on a modal code whose words are
    /// data.
    pub arguments_behind: bool,
    /// What the axis words of a block with this code are: `data` (also for
    /// [`CodeEntry::words_are_data`]), `machine` (`axisWords`), or `None`: positions in the
    /// program's own frame.
    pub axis_words: Option<&'c str>,
    /// `axisWords` by its truth value, whatever it says.
    pub axis_words_truthy: bool,
    /// `mayStopShort`: a signal can end the move before the position it writes (a probe move,
    /// Fanuc `G31`), so where the tool stands after the block is not known.
    pub may_stop_short: bool,
    /// `keepsCycle`: a motion code that does not end the drilling cycle in force: `always`
    /// (Okuma `G60`), or `start-block`, in the block that starts the cycle (Okuma `G0`).
    pub keeps_cycle: Option<&'c str>,
    /// `returnLevel`: the axis word of the code is the level drilling cycles return to while
    /// a code with `cycleReturn: "level"` is in force (Okuma `G71`). It is absolute in every
    /// distance mode and moves nothing.
    pub return_level: bool,
    /// `frameUnread`: the frame the code opens is no rotation, mirror or scaling, but words
    /// or moves gEdit cannot read as positions of the program.
    pub frame_unread: bool,
    /// `machineValue` of a parameter: the address and the value at which the code selects the
    /// coordinate system of the machine (Okuma `G15 H0`, `G16 H0`).
    pub machine_value: Option<(&'c str, &'c str)>,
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
    /// `ownSpindle`, what the control does with the spindle by itself: `"starts"` when it
    /// switches it on while this cycle runs (the call needs no spindle start before it, and is
    /// none for what follows; one that runs where it is written turns the driven
    /// tool), `"orients"` when it stops it at an angle.
    pub own_spindle: Option<&'c str>,
    /// `actsAtDefinition`: the cycle works where it is defined and is never called.
    pub acts_at_definition: bool,
    /// `wordConflicts` as written; [`CodeEntry::word_conflicts`] reads its rows.
    pub word_conflicts: &'c [Json],
    /// `refusedWords` as written; [`CodeEntry::refused_words`] reads them.
    pub refused_words: &'c [Json],
    /// `frameParts`: several blocks of the code open one frame together.
    pub frame_parts: Option<FrameParts<'c>>,
    /// `builderDatum`: the positions of the block count from a point the machine builder sets,
    /// and not from the machine datum (Heidenhain `M92`).
    pub builder_datum: bool,
    /// `tappingElsewhere`: the code taps on other controls of the family.
    pub tapping_elsewhere: bool,
    /// `pitchFeed`, `tapping` or `pitchFeedAmbiguous` by their truth value: the cycle
    /// expansion's test for a code that keeps the spindle and the feed in step.
    pub threads_truthy: bool,
    /// `expand`: the schema a cycle expands by (one schema, or `{by, cases}`); `None` when
    /// it is absent, empty or not an object.
    pub expand: Option<&'c Json>,
    /// The address of the first parameter with `expandRole: "repeat"`: how often the cycle
    /// runs. A cycle without [`CodeEntry::expand`] has it too.
    pub repeat: Option<&'c str>,
    /// `arcCount` of a parameter of an arc code: the address of the word that counts, and what
    /// it counts. A parameter with `unit: "count"` and no such mark counts something gEdit
    /// does not know.
    pub arc_count: Option<(&'c str, ArcCountKind)>,
}

/// The blocks that open one frame together (`frameParts`): Mazak `G68.2 P2` with `Q1`, `Q2` and
/// `Q3`.
#[derive(Clone, Copy, Debug)]
pub struct FrameParts<'c> {
    /// The address that says so, with one of the whole numbers `values` behind it.
    pub word: &'c str,
    pub values: &'c [Json],
    /// The address that numbers the blocks; a block without it is number 0.
    pub number: &'c str,
}

impl<'c> FrameParts<'c> {
    fn read(json: &'c Json) -> Option<FrameParts<'c>> {
        Some(FrameParts {
            word: json.get("word").as_str()?,
            values: json.get("values").items(),
            number: json.get("number").as_str()?,
        })
    }
}

/// One row of `wordConflicts`: words of a code the control refuses in a state, where it takes
/// the code itself (Brother: `,C` under scaling, `G10` with `L2` under a mirror).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WordConflict {
    /// The addresses, upper case; one of them in the block is enough.
    pub words: Vec<String>,
    /// Only with one of these whole numbers behind the word; empty: with any value.
    pub values: Vec<String>,
    /// The states, as in `conflicts`.
    pub conflicts: Vec<String>,
    /// Only when the block writes the work offset in use.
    pub offset_in_use: Option<OffsetInUse>,
}

/// How a block names the work offset it writes (`offsetInUse`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OffsetInUse {
    /// The address of the number, upper case.
    pub word: String,
    /// The offset codes the number counts, from 1; empty: the number is the one written with
    /// the offset code (`G54.1 P2`).
    pub codes: Vec<String>,
}

/// What the count word of an arc code counts (`arcCount`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArcCountKind {
    /// `repeat`: how often the block runs, each run from where the last one ended (Haas `L`).
    Repeat,
    /// `turns`: the turns of a helix on its way to the end point (Mazak `P`).
    Turns,
    /// A count the entry does not explain.
    Unknown,
}

impl<'c> CodeEntry<'c> {
    /// The rows of `wordConflicts`. One that lacks a member it needs is left out: nothing is
    /// refused on a row that cannot be read.
    pub fn word_conflicts(&self) -> Vec<WordConflict> {
        let texts = |value: &Json| -> Vec<String> {
            let texts = value.items().iter().filter_map(Json::as_str);
            texts.map(str::to_uppercase).collect()
        };
        let row = |row: &Json| {
            let in_use = row.get("offsetInUse");
            let offset_in_use = match in_use.as_obj() {
                Some(_) => Some(OffsetInUse {
                    word: in_use.get("word").as_str()?.to_uppercase(),
                    codes: texts(in_use.get("codes")),
                }),
                None => None,
            };
            let states = row.get("conflicts").items().iter();
            let read = WordConflict {
                words: texts(row.get("words")),
                values: texts(row.get("values")),
                conflicts: states
                    .filter_map(|c| c.as_str().map(str::to_string))
                    .collect(),
                offset_in_use,
            };
            (!read.words.is_empty() && !read.conflicts.is_empty()).then_some(read)
        };
        self.word_conflicts.iter().filter_map(row).collect()
    }

    /// The addresses of `refusedWords`, upper case: words the control refuses in the block of the
    /// code, because they have to stand in a block before it (`H` beside a Fanuc `G37`).
    pub fn refused_words(&self) -> Vec<String> {
        let words = self.refused_words.iter().filter_map(Json::as_str);
        let words = words.filter(|word| !word.is_empty());
        words.map(str::to_uppercase).collect()
    }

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
            arguments_behind: false,
            axis_words: None,
            axis_words_truthy: false,
            may_stop_short: false,
            keeps_cycle: None,
            return_level: false,
            frame_unread: false,
            machine_value: None,
            f_not_feed: false,
            pitch_feed: false,
            pitch_feed_ambiguous: false,
            tapping: false,
            tapping_truthy: false,
            own_spindle: None,
            acts_at_definition: false,
            word_conflicts: &[],
            refused_words: &[],
            frame_parts: None,
            builder_datum: false,
            tapping_elsewhere: false,
            threads_truthy: false,
            expand: None,
            repeat: None,
            arc_count: None,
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
                    read.repeat = repeat_of(json);
                    read.arc_count = arc_count_of(json);
                    read.machine_value = machine_value_of(json);
                }
                "modal" => read.modal = value.is_true(),
                "wordsAreData" => read.words_are_data = value.is_true(),
                "argumentsBehind" => read.arguments_behind = value.is_true(),
                "axisWords" => axis_words = value,
                "mayStopShort" => read.may_stop_short = value.is_true(),
                "keepsCycle" => read.keeps_cycle = one_of(value, &["always", "start-block"]),
                "returnLevel" => read.return_level = value.is_true(),
                "frameUnread" => read.frame_unread = value.is_true(),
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
                "ownSpindle" => read.own_spindle = one_of(value, &["starts", "orients"]),
                "actsAtDefinition" => read.acts_at_definition = value.is_true(),
                "wordConflicts" => read.word_conflicts = value.items(),
                "refusedWords" => read.refused_words = value.items(),
                "frameParts" => read.frame_parts = FrameParts::read(value),
                "builderDatum" => read.builder_datum = value.is_true(),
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
        read.arguments_behind = read.arguments_behind && read.modal_data();
        read.axis_words_truthy = axis_words.truthy();
        read.threads_truthy = threads;
        read
    }

    /// The code calls a program: [`CodeEntry::call`], or a parameter holds the number of the
    /// program ([`CodeEntry::program_number`]).
    pub fn calls(&self) -> bool {
        self.call || self.program_number.is_some()
    }

    /// [`CodeEntry::calls`] with the parameters that have a text address only (the reading of
    /// the cycle expansion and of the geometry checks).
    pub fn calls_addressed(&self) -> bool {
        self.call || self.program_number_addressed
    }

    /// A modal code whose words are data: a modal macro call (`G66`), which calls again in
    /// every block while it is in force.
    pub fn modal_data(&self) -> bool {
        self.modal && self.words_are_data
    }

    /// The parameters of the entry that are objects (`CodeEntry.params`).
    pub fn params(&self) -> impl Iterator<Item = &'c Json> {
        params_of(self.json)
    }

    /// The parameters of the entry that are objects with a text `address`.
    pub fn addressed_params(&self) -> impl Iterator<Item = &'c Json> {
        addressed_params_of(self.json)
    }

    /// Whether the cycle this code starts, defines or calls may leave the tool somewhere else in
    /// the working plane than at the point it was called at. A cycle ends there only where the
    /// data or a manual says so; of any other one gEdit does not know where the tool stands.
    pub fn leaves_point(&self) -> bool {
        // The `R` of a drilling cycle can be a point on the tool axis.
        let beside = self.addressed_params().any(|param| {
            param.get("lengthAlong").as_str() == Some("plane")
                || modal::position_of(param) == Some("other")
                    && param.get("address").as_str() != Some("R")
        });
        let code = self.json.get("code").as_str().unwrap_or("");
        let named = code.starts_with(|c: char| c.is_ascii_alphabetic())
            && !code[1..].starts_with(|c: char| c.is_ascii_digit());
        match self.sets.text("cycle") {
            Some("define") => {
                let number = code.strip_prefix("CYCL DEF ").or(code.strip_prefix('G'));
                !number.is_some_and(|number| CENTRED_DEFINITIONS.contains(&number))
            }
            Some("start") if named => !CENTRED_CALLS.contains(&code),
            Some("start") if self.json.get("params").items().is_empty() => {
                !CENTRED_WORDS.contains(&code)
            }
            // An assumption for Mazak `G71.1` and `G72.1` (a chamfer round a hole): the manuals give the
            // format and the sequence, but not where X and Y end (SmoothG H749PB0026E p. 256-257,
            // Matrix H740PB0031E).
            Some("start") => beside,
            // A call on a pattern, a pattern of holes. The data of a contour moves nothing.
            _ => self
                .addressed_params()
                .any(|param| modal::position_of(param) == Some("other")),
        }
    }
}

/// The Heidenhain cycles that end over the point they were called at: drilling, tapping and boring
/// (202 and 204 say that they go back to the middle), bore milling (208), the circular pocket (252)
/// and the inside threads (262 to 265, back to the start point): TNC 640, cycles, 892905-18,
/// p. 92-93, 102, 114, 148, 152, 156, 160 and 179-180. The rectangular pocket (251) goes back to
/// the start position: TNC 620, cycles, 1096886-12, p. 138; iTNC 530, cycles, 670388-12, p. 146.
/// Not here, because the manual says that the tool may end somewhere else: the slots (253, TNC 640
/// p. 187; 254, TNC 620 p. 151) and the rectangular stud (256, p. 197-198); the outside thread
/// (267, p. 164) ends beside the stud, and about the circular stud (257) p. 202 and p. 203 say
/// different things. The others do not say where the tool stands.
const CENTRED_DEFINITIONS: &[&str] = &[
    "2", "17", "18", "200", "201", "202", "203", "204", "205", "206", "207", "208", "209", "240",
    "241", "251", "252", "262", "263", "264", "265",
];

/// The Sinumerik cycles that drill, bore or tap at the point they are called at (840D sl NC
/// programming, SW 4.94, p. 1068-1088), and `CYCLE62`, which only names a contour (p. 1050). Every
/// other one mills, turns or has positions of its own.
const CENTRED_CALLS: &[&str] = &[
    "CYCLE81", "CYCLE82", "CYCLE83", "CYCLE84", "CYCLE840", "CYCLE85", "CYCLE86", "CYCLE87",
    "CYCLE88", "CYCLE89", "CYCLE62",
];

/// The drilling and tapping cycles written as a word whose own words the data does not describe:
/// Sinumerik `G63`, Fanuc `G84.2`, and the fixed cycles of the Okuma mill that only its table of
/// codes names (OSP-P200M, MG33-018-R11, p. 277).
const CENTRED_WORDS: &[&str] = &[
    "G63", "G84.2", "G88", "G107", "G108", "G272", "G273", "G274", "G281", "G282", "G283", "G284",
];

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

/// The address of the parameter that says how often a cycle runs.
fn repeat_of(entry: &Json) -> Option<&str> {
    params_of(entry)
        .filter(|param| param.get("expandRole").as_str() == Some("repeat"))
        .find_map(|param| param.get("address").as_str())
}

/// The count word of an arc code: the parameter with `arcCount`, else the first one with
/// `unit: "count"`.
fn arc_count_of(entry: &Json) -> Option<(&str, ArcCountKind)> {
    if entry.get("sets").get("path").as_str() != Some("arc") {
        return None;
    }
    let mut unmarked = None;
    for param in addressed_params_of(entry) {
        let address = param.get("address").as_str()?;
        match param.get("arcCount").as_str() {
            Some("repeat") => return Some((address, ArcCountKind::Repeat)),
            Some("turns") => return Some((address, ArcCountKind::Turns)),
            _ if param.get("unit").as_str() == Some("count") && unmarked.is_none() => {
                unmarked = Some((address, ArcCountKind::Unknown));
            }
            _ => {}
        }
    }
    unmarked
}

/// The address and the value of the first parameter with a `machineValue`.
fn machine_value_of(entry: &Json) -> Option<(&str, &str)> {
    addressed_params_of(entry).find_map(|param| {
        Some((
            param.get("address").as_str()?,
            param.get("machineValue").as_str()?,
        ))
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

    /// The word an arc of this control runs its block again by (`arcCount: "repeat"`, Haas
    /// `L`), or `None`. On a move that is no arc the word stands for something the data does
    /// not explain.
    pub fn repeat_word(&self) -> Option<&'c str> {
        self.entries.iter().find_map(|entry| match entry.arc_count {
            Some((address, ArcCountKind::Repeat)) => Some(address),
            _ => None,
        })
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

/// The two readings of "may this block call a program", the quick test before the full one
/// (the scripts' `may_call`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallReading {
    /// The path walker (Extents, the Backplot): a modal code whose words are data may call
    /// whether it calls itself or not, in the block that writes it and in every block while
    /// it is in force.
    Walk,
    /// Translate (and rotate, mirror): a modal code whose words are data counts only where it
    /// calls itself; from then on every block may call (`macro_seen`). The codes in force are
    /// not asked.
    Translate,
}

/// What a block shows of a call, for [`may_call`].
pub struct CallSigns<'s, 'e, W: IntoIterator<Item = CodeEntry<'e>>> {
    /// The lexer found a call in the block (`Step.calls`).
    pub calls_found: bool,
    /// The code entries the block writes, in their order.
    pub written: W,
    /// [`CallReading::Translate`]: a modal macro call was seen earlier in the run; set here
    /// when the block writes one.
    pub macro_seen: &'s mut bool,
}

/// May the block call a program: the one quick test of the walker and of Translate. `in_force`
/// asks `walk` (the caller's walk, a path tracker) whether a modal code whose words are data
/// is in force ([`CallReading::Walk`] only); `text_calls` asks whether a call rule of the
/// profile matches the text of the block. Both are asked last, and only when the codes do not
/// answer.
pub fn may_call<'e, T, W: IntoIterator<Item = CodeEntry<'e>>>(
    reading: CallReading,
    signs: CallSigns<'_, 'e, W>,
    walk: &mut T,
    in_force: impl FnOnce(&T) -> bool,
    text_calls: impl FnOnce(&mut T) -> bool,
) -> bool {
    match reading {
        CallReading::Walk => {
            if signs.calls_found {
                return true;
            }
            if signs
                .written
                .into_iter()
                .any(|read| read.calls() || read.modal_data())
            {
                return true;
            }
            if in_force(walk) {
                return true;
            }
        }
        CallReading::Translate => {
            if signs.calls_found || *signs.macro_seen {
                return true;
            }
            if let Some(read) = signs.written.into_iter().find(CodeEntry::calls) {
                if read.modal_data() {
                    *signs.macro_seen = true;
                }
                return true;
            }
        }
    }
    text_calls(walk)
}
