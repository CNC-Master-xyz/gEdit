//! The speeds and the feeds the taps of a program run at.
//!
//! A tap's feed follows from its speed and its pitch, so a command that changes one of the two
//! cuts another thread. A tap that writes both in its own block is easy to see. This module finds
//! the words that stand somewhere else: what is in force where the control taps.
//!
//! A tap is often written in one place and cut in another: the cycle is defined once and called at
//! every hole, `G84` goes on at every position below it, and the positions stand in a label or a
//! subprogram that a drill has used before. So the cycle and the word are followed together, back
//! along every jump, loop and call ([`crate::ways`]) from each place that cuts what is active
//! ([`crate::tap_search`]).
//!
//! What a tap takes when it writes no feed is a question of the control. Where the manuals settle
//! it the answer stands at [`feed_of`] with its page; where they do not, the feed in force is a
//! tap's feed too and the finding says that gEdit does not know.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;

use crate::block::{self, BlockFlags, BlockLine, BlockReader};
use crate::code_entry::{params_of, CodeEntries};
use crate::control_names::{control_name, ControlName};
use crate::data_entry::{self, DataEntry, Unclosed};
use crate::defined_threads::{self, DefinedThreads, Text, ThreadRun};
use crate::json::Json;
use crate::lex::{self, CompiledProfile, Kind, Token};
use crate::mid_skip;
use crate::modal::{self, py_str, FeedModeTracker};
use crate::outside::{self, Exit, Leaves, Outside, Standing};
use crate::re::{Flags, Regex};
use crate::run::{self, Program};
use crate::spindles;
use crate::tap_search::{self, Effect, Pass, Search, Slot, Tap, Wanted, SLOTS};
use crate::thread_words::{self, Unsettled};
use crate::unread;
use crate::ways::{self, AfterMoves, Ways, WaysReader};

/// Klartext words that are a feed and name its unit.
pub const FEED_UNIT_ADDRESSES: [&str; 2] = ["FU", "FZ"];

/// The place of a word: its line in [`Program::lines`] and the start of its token.
pub type Place = (usize, usize);

/// A speed or a feed the program writes.
#[derive(Clone, Debug)]
pub struct Word {
    pub place: Place,
    /// The spindles the word can drive, `None` for the master spindle the machine starts with.
    pub spindles: Vec<Option<String>>,
    /// The word drives the master spindle, whichever one that is where the block runs.
    pub plain: bool,
    /// The word is a number: one a command may change.
    pub number: bool,
    /// A feed in a tool call (Klartext `TOOL CALL 5 Z S500 F625`).
    pub tool_call: bool,
    /// The word stands behind a skip mark or an `IF`: the value before may stay in force.
    pub optional: bool,
    /// The other spindles that start without a speed of their own while this one is in force, where
    /// the spindles share the word `S`.
    pub taken_by: Vec<String>,
}

/// What a command reads off a block.
#[derive(Debug, Default)]
pub struct Values {
    pub words: Vec<Word>,
    /// The master spindle the block chooses (`SETMS(3)`), `None` inside for the one the machine
    /// starts with.
    pub master: Option<Option<String>>,
}

/// The words of a block that can be a tap's: the speeds or the feeds.
pub trait Reader<'a> {
    fn read(
        &mut self,
        block: &[BlockLine<'a, '_>],
        flags: &BlockFlags<'a>,
        tracker: &FeedModeTracker<'a>,
        program: &Program,
    ) -> Values;

    /// Whether the words are feeds.
    fn feeds(&self) -> bool;
}

/// How a word was found to be a tap's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    /// It stands in the tapping block.
    Block,
    /// It is in force when the tapping block runs.
    InForce,
    /// It is in force at a jump or a call that does not say where it goes.
    Jump,
    /// A cycle that taps is still active where the program ends or comes back to one of another
    /// file: [`Mark::line`] is that place, this is the line of the cycle.
    Back(i64),
    /// A cycle that taps is still active at a line that calls a program this file does not have, or
    /// that writes no position: [`Mark::line`] is that line, this is the one of the cycle.
    Near(i64),
    /// The search gave up: the program has too many ways, so any tap may run at it.
    Lost,
    /// It is one of the speeds the block may run at; the text does not say which one (Mazak
    /// series T).
    Unsettled(Unsettled),
}

/// Why a feed in force is a tap's feed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// The manuals say so.
    Modal,
    /// gEdit does not know what the tapping code takes when it writes no feed.
    Unsure,
    /// The cycle asks for the feed of the tool call (`Q206=AUTO`).
    ToolCall,
    /// The code taps on another kind of machine (`tappingElsewhere`).
    Elsewhere,
    /// The `F` of the thread is the change of its lead (Sinumerik `G34`, `G35`).
    LeadChange,
}

/// Why a word stays as written.
#[derive(Clone, Debug)]
pub struct Mark {
    /// The tapping code, or for [`How::Jump`] the jump as written.
    pub code: String,
    /// The line that writes the tapping code, or the one that runs it where the word stands behind
    /// the code (`G84 …`, `S400`, `X20.`: the line of `X20.`), or the line of the jump.
    pub line: i64,
    pub how: How,
    /// The tap runs at the word whenever its turn comes: no jump, no call and no condition stands
    /// between the two.
    pub sure: bool,
    /// The program gives several spindles a speed and does not say which one taps.
    pub spindles: bool,
    pub source: Source,
    /// The code cuts a thread and is no tap ([`thread_words::is_thread`]).
    pub thread: bool,
}

impl Mark {
    /// The verb of a finding: a word that a jump, a call or a condition stands behind can be the
    /// tap's, it need not be.
    pub fn is(&self) -> &'static str {
        if self.sure {
            "is"
        } else {
            "can be"
        }
    }

    /// Why a word stays although no tap of the text is known to run at it. `what` is `speed` or
    /// `feed`. No line is named as one that taps.
    pub fn open_text(&self, word: &str, what: &str) -> Option<String> {
        let (code, line) = (&self.code, self.line);
        let (cuts, cut, none, can) = if self.thread {
            let can = "it can cut a thread with";
            (
                "cuts a thread",
                "A thread may be cut",
                "no thread is cut",
                can,
            )
        } else {
            ("taps", "A tap may run", "no tap runs", "it can tap at")
        };
        let why = match self.how {
            How::Back(tap) => format!(
                "{word} is in force where the program ends or comes back (line {line}), with \
                 {code} of line {tap} still active. If another program calls this one, {can} \
                 this {what}"
            ),
            How::Near(tap) => format!(
                "{word} is in force on line {line}, with {code} of line {tap} still active. gEdit \
                 cannot tell whether that line {cuts}"
            ),
            How::Lost => format!(
                "gEdit could not follow this program to the end: its skip marks, jumps and calls \
                 give too many ways through it. {cut} at {word}"
            ),
            _ => return None,
        };
        Some(format!(
            "{why}, so it is left as written. Change it by hand if {none} at it."
        ))
    }
}

/// The code whose lead or tapping feed a word of its own block is.
#[derive(Clone, Debug)]
pub struct OwnLead {
    pub code: String,
    /// The code cuts a thread and is no tap.
    pub thread: bool,
    /// The word is the change of the lead ([`Source::LeadChange`]).
    pub change: bool,
}

/// What the program does with its speeds or feeds.
#[derive(Debug, Default)]
pub struct Taps {
    /// The words a tap runs at.
    pub marks: HashMap<Place, Mark>,
    /// The lines (places in [`Program::lines`]) of the tapping blocks.
    pub blocks: HashSet<usize>,
    /// The words in force where the reading ends at an ISO part ([`Program::iso`]).
    pub at_iso: HashSet<Place>,
    /// The feeds a thread or a tap writes in its own block.
    pub own_leads: HashMap<Place, OwnLead>,
    /// Where programs of other files take over.
    pub outside: Outside,
    /// The spindles that turn at a speed, or start with it, where the spindles share the word `S`:
    /// the group, or [`spindles::UNKNOWN`] with the `M` code gEdit does not know.
    pub spindles: HashMap<Place, Vec<String>>,
    /// For a speed with [`Unsettled::UnknownCode`] the `M` code that may start a spindle, as written.
    pub unknown_codes: HashMap<Place, String>,
    /// The speeds the thread cycles run at that are defined first and called later.
    pub threads: Vec<ThreadRun>,
    /// The lines (places in [`Program::lines`]) that define one.
    pub thread_definitions: HashSet<usize>,
}

// -- what a tap takes ------------------------------------------------------------------

/// The spindle a tapping cycle of an Okuma lathe turns, `None` where the code does not say.
///
/// `G77`, `G78`, `G107`, `G108` run with the last `S` of the main spindle (OSP-P300 special
/// functions LG32-164-R30, p. 402-404); `G178`, `G179`, `G184`, `G298` with `SB=`, the speed of
/// the driven tool (OSP-P300 programming LG33-019-R22, p. 233-236). A dialect without lettered
/// spindle words has no `SB=` to find, and there its plain `S` is the answer for these numbers too.
fn spindle_of(code: &str) -> Option<Option<&'static str>> {
    match code {
        "G77" | "G78" | "G107" | "G108" => Some(None),
        "G178" | "G179" | "G184" | "G298" => Some(Some("B")),
        _ => None,
    }
}

/// Whether a manual says that this tapping code runs at the feed in force when it writes none.
///
/// * Fanuc `G74`, `G84`: the lead is the feed divided by the speed, or the feed itself per
///   revolution (0i-F Plus machining center B-64694EN-2, p. 77-78), and a feed stays in force from
///   and behind a drilling cycle (0i-F Plus turning B-64694EN-1, p. 95, for `G84`, `G88`).
/// * Okuma machining center `G74`, `G84`: `F` may be left out of the block and is set before it
///   (OSP-P200M MG33-018-R11, p. 126-127).
/// * Sinumerik `G63`: the feed is the speed times the pitch, and the retraction block of the
///   example writes none (840D sl NC programming, p. 244-245). `CYCLE840` without an encoder takes
///   its pitch from the programmed feed (p. 1115-1117).
fn page_settles(profile: &str, code: &str) -> bool {
    let codes: &[&str] = match profile {
        "fanuc-gcode" | "okuma-osp-mill" => &["G74", "G84"],
        "fanuc-lathe" => &["G84", "G88"],
        "sinumerik" | "sinumerik-mill" => &["G63", "CYCLE840"],
        _ => &[],
    };
    codes.contains(&code)
}

/// What the tapping code takes as its feed when its block writes no `F`; `None` where the feed in
/// force is not the tap's.
///
/// * `CYCLE84` takes `MPIT` or `PIT` (840D sl NC programming, p. 1075-1078), `G331` and `G332` take
///   `I`, `J`, `K` (p. 240): the feed in force is not theirs.
/// * Klartext `CYCL DEF 207`, `209` and DIN/ISO `G207`, `G209`, `G85` take the pitch `Q239` or
///   `P03` (TNC 320 cycles, NC-SW 340551-04, p. 95-96). Cycle 206 takes `Q206`, or with `AUTO` the
///   feed of the tool call (p. 94; TNC 620 Klartext, NC-SW 817600-03, p. 158).
/// * Brother `G77`, `G78` and the drill-and-tap cycles need the pitch `I` or the threads `J`
///   (S500X1/S700X1 canned cycles, p. 10-12).
fn feed_of(entry: &Json, codes: &CodeEntries, profile: &Json, automatic: bool) -> Option<Source> {
    let read = codes.of(entry);
    if read.tapping_elsewhere && !read.tapping {
        return Some(Source::Elsewhere);
    }
    if !read.pitch_feed {
        return None;
    }
    if read.sets.text("cycle") == Some("define") {
        let takes_feed = params_of(entry).any(|param| param.get("unit").as_str() == Some("feed"));
        return (automatic && takes_feed).then_some(Source::ToolCall);
    }
    let feed = feed_address(profile);
    let is_feed = |param: &&Json| address_of(param) == feed;
    let own = params_of(entry).any(|param| is_feed(&param));
    let mut others = params_of(entry).filter(|param| !is_feed(param));
    let pitch = others.any(|param| {
        param.get("unit").as_str() == Some("feedPerRev")
            || (!own && ["I", "J"].contains(&address_of(param).as_str()))
    });
    if pitch {
        return None;
    }
    let id = profile.get("id").as_str().unwrap_or("");
    let code = entry.get("code").as_str().unwrap_or("");
    Some(if page_settles(id, code) {
        Source::Modal
    } else {
        Source::Unsure
    })
}

fn address_of(param: &Json) -> String {
    param.get("address").as_str().map(upper).unwrap_or_default()
}

fn feed_address(profile: &Json) -> String {
    let feed = profile.get("addresses").get("feed").as_str();
    upper(feed.filter(|feed| !feed.is_empty()).unwrap_or("F"))
}

// -- the taps -------------------------------------------------------------------------

/// Whether a block of this control can set a variable beside other words (`#1=5 S2000`). On the
/// Heidenhain controls `Q200=2` is a value of the cycle the block defines, and what stands behind it is
/// read.
pub fn sets_variables(profile: &Json) -> bool {
    let grammar = profile.get("grammar").as_str();
    !matches!(grammar, Some("klartext" | "heidenhain-iso"))
}

/// The places of the words behind a variable that the line sets, which no command changes: whether the
/// control reads them is not known ([`unread::behind_assignment`]). `sets` is [`sets_variables`].
pub fn behind_variable(sets: bool, tokens: &[Token]) -> Vec<usize> {
    match sets {
        true => unread::behind_assignment(tokens),
        false => Vec::new(),
    }
}

/// From which character on the words of a line may not run: behind a skip mark, at the start of the
/// block or inside it (`X10. /S500`), or behind an `IF`. The `/` of a division (`X=R1/2 S500`) is no
/// mark. Behind a variable that the line sets (`#1=5 G80 S500`) it is the same: whether the control
/// reads the rest of the block is not known.
fn may_not_run_from(profile: &Json, tokens: &[Token]) -> Option<usize> {
    let leads = |token: &Token| match token.kind {
        Kind::Skip => true,
        Kind::Keyword => token.address.as_deref().map(upper).as_deref() == Some("IF"),
        _ => false,
    };
    let lead = tokens.iter().position(leads);
    let mark = mid_skip::slash(tokens).filter(|_| mid_skip::possible(profile));
    let behind = behind_variable(sets_variables(profile), tokens);
    let behind = behind.first().copied();
    let from = lead.into_iter().chain(mark).chain(behind).min()?;
    Some(tokens[from].start)
}

/// Whether the line asks a cycle for the feed of the tool call: `Q206=AUTO`, `Q206=FAUTO`.
fn asks_for_tool_feed(tokens: &[Token]) -> bool {
    tokens.iter().any(|token| {
        matches!(token.kind, Kind::Word | Kind::Unknown | Kind::Keyword)
            && ["AUTO", "FAUTO"].contains(&upper(lex::py_strip(&token.text)).as_str())
    })
}

/// What a block does to the cycle in force under a mechanism of the control.
struct Reading<'c, 'a> {
    codes: &'c CodeEntries<'a>,
    /// The modal groups outside the cycles and the moves with a code that taps (Fanuc `G63`).
    modes: Vec<&'a str>,
}

impl<'c, 'a> Reading<'c, 'a> {
    fn new(codes: &'c CodeEntries<'a>) -> Reading<'c, 'a> {
        let mut modes: Vec<&str> = Vec::new();
        for read in codes.iter() {
            let group = read.json.get("group").as_str();
            let mode = group.filter(|group| !["cycle", "motion"].contains(group));
            if let Some(group) = mode.filter(|group| read.modal && !modes.contains(group)) {
                if read.tapping {
                    modes.push(group);
                }
            }
        }
        Reading { codes, modes }
    }

    /// Whether the code taps, here or on another kind of machine.
    fn taps(&self, entry: &Json) -> bool {
        let read = self.codes.of(entry);
        read.tapping || read.tapping_elsewhere
    }

    /// What a code does to the cycle that goes on until another code ends it: `Some(true)` begins
    /// a tap, `Some(false)` ends one. `started` says that a cycle starts in the same block. The
    /// rules are those of [`crate::modal::ModalInterpreter`].
    fn modal(&self, entry: &Json, started: bool) -> Option<(Slot, bool)> {
        let read = self.codes.of(entry);
        let group = entry.get("group").as_str();
        match read.sets.text("cycle") {
            Some("cancel") => return Some((Slot::Modal, false)),
            Some("start") => return read.modal.then(|| (Slot::Modal, self.taps(entry))),
            Some(_) => return None,
            None => {}
        }
        if group == Some("motion") {
            if read.pitch_feed || read.pitch_feed_ambiguous {
                return Some((Slot::Modal, self.taps(entry)));
            }
            let keeps = match read.keeps_cycle {
                Some("always") => true,
                Some(_) => started,
                None => false,
            };
            return (read.modal && !keeps).then_some((Slot::Modal, false));
        }
        let mode = group.filter(|group| read.modal && self.modes.contains(group));
        mode.map(|_| (Slot::Mode, read.tapping))
    }
}

/// The master spindles a program names, as bits behind those of the slots.
struct Masters {
    names: Vec<Option<String>>,
    chosen: HashMap<usize, (usize, bool)>,
}

/// The bit of a modal call (`M89`), behind those of the slots.
const AT_POSITIONS: u64 = 1 << SLOTS.len();
/// The first bit of the master spindles.
const MASTER: usize = tap_search::FIRST;
/// The most of them; the bit behind them is [`ways::REACHED`].
const LAST_MASTER: usize = 62 - MASTER;

impl Masters {
    fn bit(&mut self, name: &Option<String>) -> usize {
        let same = |known: &Option<String>| match (known, name) {
            (Some(a), Some(b)) => modal::same_spindle(a, b),
            (a, b) => a.is_none() && b.is_none(),
        };
        let at = self.names.iter().position(same).unwrap_or_else(|| {
            self.names.push(name.clone());
            self.names.len() - 1
        });
        // No machine has as many spindles as there are bits.
        MASTER + at.min(LAST_MASTER)
    }

    /// The master spindles in force at a block, out of what can hold before it.
    fn of(&self, bits: u64) -> Vec<Option<String>> {
        let held = |at: &usize| bits & (1 << (MASTER + at)) != 0;
        let names = (0..self.names.len().min(LAST_MASTER + 1)).filter(held);
        let names: Vec<Option<String>> = names.map(|at| self.names[at].clone()).collect();
        if names.is_empty() {
            vec![None]
        } else {
            names
        }
    }
}

/// Finds the words of `reader` that the taps of the program run at. The whole program is read: a
/// tap below a selection runs at a word in it.
pub fn find<'a>(
    program: &Program,
    cp: &CompiledProfile,
    codes: &Rc<CodeEntries<'a>>,
    reader: &mut dyn Reader<'a>,
) -> Taps {
    let mut out = Taps::default();
    let all = &program.lines;
    let feeds = reader.feeds();
    // Mazak series T: its threads keep their words the way a tap does.
    let mut series_t = SeriesT::of(codes, &cp.profile);
    // The other controls where another spindle can share the word `S`. Series T is read above: its
    // code file knows the codes of all spindles, also where the profile has the mark from its parent.
    let mut builder = SeriesT::of_builder(&cp.profile).filter(|_| !feeds && series_t.is_none());
    // On the other controls a thread keeps the feed only.
    let threads = feeds || series_t.is_some();
    // A tap is written with its code, so a program whose text names none cannot have one.
    let written = tapping_spelling(codes, threads);
    // A thread cycle that is defined and called keeps no speed; the run says which one it is cut at.
    let defines = match feeds {
        false => spelling_of(codes, &|entry| defined_threads::is_one(entry, codes)),
        true => Vec::new(),
    };
    let may_tap = !(written.is_empty() && defines.is_empty()) && {
        let joined: Vec<char> = all.join("\n").chars().collect();
        spelled_in(&written, &joined) || spelled_in(&defines, &joined)
    };
    let calls: Vec<&Regex> = cp
        .patterns
        .outline
        .iter()
        .filter(|(kind, _)| kind.as_str() == Some("subprogram-call"))
        .map(|(_, regex)| regex)
        .collect();
    if !may_tap
        && series_t.is_none()
        && program.iso.is_none()
        && builder.is_none()
        && !may_leave(all, &calls, cp)
        && !may_call_unread(all, codes)
    {
        return out;
    }
    let mut tracker = FeedModeTracker::with_entries(Rc::clone(codes)).with_master_of(cp);
    block::power_on_state(&mut tracker, cp);
    let axes = axis_letters(&cp.profile);
    let mut positions = axes.clone();
    if run::positions_unread(&cp.profile) {
        // Heidenhain DIN/ISO writes a polar position with these; whether they are one here is
        // not known, and a tap under `M89` runs at it.
        positions.extend(["R", "H"].map(str::to_string));
    }
    let reading = Reading::new(codes);
    let feed = feed_address(&cp.profile);

    let mut taps: Vec<Tap> = Vec::new();
    let mut effects: [HashMap<usize, Vec<Effect>>; SLOTS.len()] = Default::default();
    let mut events: ThreadEvents = HashMap::new();
    // The blocks that run what is in force in each slot.
    let mut runs: [Vec<usize>; SLOTS.len()] = Default::default();
    // The blocks that may run a tap, though nothing they write says so.
    let mut doubtful: [Vec<usize>; SLOTS.len()] = Default::default();
    // The blocks that run a tap of their own, which does not go on behind them.
    let mut alone: Vec<(usize, usize)> = Vec::new();
    let mut at_positions: HashMap<usize, (bool, bool)> = HashMap::new();
    // The blocks a modal call (`M89`) runs the defined cycle at.
    let mut holes: Vec<usize> = Vec::new();
    // The blocks that call a program, which may run what is in force where it is not here.
    let mut calling: Vec<usize> = Vec::new();
    let mut words: HashMap<usize, Vec<Word>> = HashMap::new();
    let mut masters = Masters {
        names: vec![None],
        chosen: HashMap::new(),
    };
    let mut ways = WaysReader::new(cp);
    // The blocks that call a program, as far as the text of the block says so.
    let mut exits: Vec<Exit> = Vec::new();
    // The blocks that call one at every move from there on.
    let mut later: HashSet<usize> = HashSet::new();
    let mut standing: HashMap<usize, Standing> = HashMap::new();
    // The blocks with a statement of the control (`WRITE(...)`), and with a cycle of its own that
    // the code data does not have.
    let (mut statements, mut cycles) = (HashSet::new(), HashSet::new());
    // The line of every block.
    let mut lines: Vec<usize> = Vec::new();
    // The blocks that define the cycle of the calls below: the name of one gEdit does not know, and
    // whether the block may not run. And the blocks that call the cycle defined last.
    let mut definitions: BTreeMap<usize, (Option<String>, bool)> = BTreeMap::new();
    let mut called_here: Vec<usize> = Vec::new();
    let mut defined_threads = DefinedThreads::default();
    // The code of the definition under a keyword (`CYCL DEF 207`) that is the last one written.
    let mut defined: Option<(String, usize)> = None;

    let mut blocks = BlockReader::new(cp, None);
    let mut walk = blocks.blocks(all, 0);
    while let Some(mut block) = walk.next_block() {
        let node = lines.len();
        lines.push(block[0].index);
        let mut flags = BlockFlags::new(&tracker);
        let (mut moves, mut position, mut acts, mut calls_cycle) = (false, false, false, false);
        let (mut names, mut call_line) = (false, false);
        // The call as it is written, where the block calls no cycle gEdit knows.
        let mut leaves: Option<String> = None;
        // What the control has under the name the block calls.
        let mut called = ControlName::Unknown;
        // From which line and character on a word may not run.
        let mut optional: Option<(usize, usize)> = None;
        // The tap the block defines and the ones it runs alone.
        let mut own: Vec<usize> = Vec::new();
        let mut defines: Option<usize> = None;
        for line in block.iter_mut() {
            block::read_line(&mut tracker, line, true, true);
            flags.add(&tracker, line);
            if optional.is_none() {
                let from = may_not_run_from(&cp.profile, &line.tokens);
                optional = from.map(|from| (line.index, from));
            }
            let conditional = optional.is_some();
            if let Some(unread) = tracker.defines_unread() {
                if unread.is_some() {
                    // Its call has a warning of its own.
                    defined_threads.ends(node, conditional);
                }
                definitions.insert(node, (unread.map(str::to_string), conditional));
            }
            let repeats = line
                .written
                .iter()
                .any(|(entry, _)| codes.of(entry).sets.text("cycle") == Some("call-modal-next"));
            let started = line.written.iter().any(|(entry, _)| {
                codes.of(entry).modal && codes.of(entry).sets.text("cycle") == Some("start")
            });
            let mut repeated = None;
            for (entry, kind) in &line.written {
                let read = codes.of(entry);
                let code = entry.get("code").as_str().unwrap_or("");
                let cycle = read.sets.text("cycle");
                let tap = |taps: &mut Vec<Tap>, own: &mut Vec<usize>| {
                    taps.push(Tap {
                        node,
                        code: py_str(entry.get("code")),
                        line: program.number(block_line(&lines)),
                        source: None,
                        own_feed: false,
                        turns: spindle_of(code),
                        thread: thread_words::is_thread(entry, codes),
                    });
                    own.push(taps.len() - 1);
                    taps.len() - 1
                };
                if repeats {
                    // Behind `MCALL` the cycle runs after every position that follows.
                    if *kind == Kind::Call && read.tapping {
                        repeated = Some(tap(&mut taps, &mut own));
                    }
                    continue;
                }
                if let Some((slot, begins)) = reading.modal(entry, started) {
                    let begun = begins.then(|| tap(&mut taps, &mut own));
                    acts = acts || begins;
                    effects[slot as usize]
                        .entry(node)
                        .or_default()
                        .push(Effect {
                            tap: begun,
                            optional: conditional,
                        });
                } else if cycle != Some("define") && reading.taps(entry) {
                    let begun = tap(&mut taps, &mut own);
                    acts = true;
                    alone.push((node, begun));
                }
                match threads.then(|| reading.thread(entry, started)).flatten() {
                    Some(Thread::Alone) => alone.push((node, tap(&mut taps, &mut own))),
                    Some(thread) => {
                        let begins = matches!(thread, Thread::Modal(true) | Thread::Repeats);
                        let begun = begins.then(|| tap(&mut taps, &mut own));
                        let events = events.entry(node).or_default();
                        events.push((thread, begun, conditional));
                    }
                    None => {}
                }
                if threads && thread_words::arc_without_lead(entry, codes, &line.tokens, &feed) {
                    let begun = tap(&mut taps, &mut own);
                    taps[begun].thread = true;
                    alone.push((node, begun));
                }
                if matches!(cycle, Some("start") | Some("define")) {
                    let is = (*kind == Kind::Keyword || cycle == Some("define"))
                        && !read.modal
                        && read.tapping;
                    let begun = is.then(|| match &defined {
                        // The lines of one definition: `CYCL DEF 2.0` to `CYCL DEF 2.4`.
                        Some((known, begun)) if known == code && continues(&line.tokens) => {
                            own.push(*begun);
                            *begun
                        }
                        _ => tap(&mut taps, &mut own),
                    });
                    defined = begun.map(|begun| (code.to_string(), begun));
                    defines = begun;
                    effects[Slot::Defined as usize]
                        .entry(node)
                        .or_default()
                        .push(Effect {
                            tap: begun,
                            optional: conditional,
                        });
                    at_positions.insert(node, (false, conditional));
                    if !feeds && defined_threads::is_one(entry, codes) {
                        let number = program.number(line.index);
                        defined_threads.begins(node, code, number, conditional);
                        out.thread_definitions.insert(line.index);
                    } else {
                        defined_threads.ends(node, conditional);
                    }
                } else if entry.get("group").as_str() == Some("cycle") {
                    // Another definition under the keyword that defined the cycle is active on
                    // definition and calls nothing (`CYCL DEF 7`), but for the pattern cycles 220,
                    // 221 and 224: they run the cycle defined last by themselves (TNC 320 cycles,
                    // NC-SW 340551-04, p. 159; TNC 640 cycles, NC-SW 34059x-10, p. 260, 262).
                    let still = *kind == Kind::Keyword && cycle.is_none();
                    let defined = defined.as_ref().filter(|_| still);
                    if defined.is_some_and(|(known, _)| another_definition(code, known)) {
                        continue;
                    }
                    // A cycle word that calls nothing: `G62` sets a tolerance, `G420` measures.
                    if *kind == Kind::Word && cycle.is_none() {
                        continue;
                    }
                    calls_cycle = true;
                    match cycle {
                        Some("call-modal") => {
                            called_here.push(node);
                            at_positions.insert(node, (true, conditional));
                        }
                        Some("call") => {
                            called_here.push(node);
                            at_positions.insert(node, (false, conditional));
                        }
                        _ => {}
                    }
                }
            }
            if repeats {
                effects[Slot::Repeat as usize]
                    .entry(node)
                    .or_default()
                    .push(Effect {
                        tap: repeated,
                        optional: conditional,
                    });
            }
            if let Some(tap) = defines.filter(|_| feeds && asks_for_tool_feed(&line.tokens)) {
                taps[tap].source = Some(Source::ToolCall);
            }
            if !call_line && !calls.is_empty() {
                let text: Vec<char> = all[line.index].chars().collect();
                let masked: Vec<char> = lex::mask_chars(&text, cp).chars().collect();
                let found = calls.iter().find_map(|call| {
                    let found = call.search(&masked)?;
                    let named = call.group_index("text").and_then(|at| found.group(at));
                    let (from, to) = named.unwrap_or((found.start(), found.end()));
                    let file = ways::selects_a_file(&text[from..to]);
                    (!file).then(|| text[from..to].iter().collect::<String>())
                });
                call_line = found.is_some();
                let cycle = |(_, kind): &(&Json, Kind)| *kind == Kind::Call;
                let known = line.written.iter().any(cycle);
                let heads = ways::heads_a_program(line.tokens.iter());
                leaves = found.filter(|_| !known && !heads);
            }
            let known = line.written.iter().any(|(_, kind)| *kind == Kind::Call);
            if let Some(name) = called_name(&line.tokens).filter(|_| !known) {
                called = control_name(name, cp);
            }
            let header = ways::heads_a_program(line.tokens.iter());
            position = position || writes_position(&line.tokens, &positions);
            moves = moves || moves_axis(&line.tokens, &axes);
            names = names || !header && line.tokens.iter().any(|token| token.kind == Kind::Call);
        }
        let ends = ways.add(&block, codes, moves || position || names && own.is_empty());

        let away = ways.away();
        let call = ways.call_at_moves();
        if matches!(call, Some(AfterMoves::On(_))) {
            later.insert(node);
        }
        let ends_interrupt = ways.ends_interrupt(&block, codes);
        if call.is_some() || ends_interrupt {
            let change = Standing {
                call,
                ends_interrupt,
                optional: optional.is_some(),
            };
            standing.insert(node, change);
        }
        let own_name = matches!(called, ControlName::Setting | ControlName::Action);
        if own_name {
            statements.insert(node);
        }
        if called == ControlName::Cycle {
            cycles.insert(node);
        }
        if (leaves.is_some() || away.is_some()) && !own_name {
            let written = block.iter().find(|line| {
                let blank = |token: &Token| matches!(token.kind, Kind::Whitespace | Kind::Comment);
                !line.tokens.iter().all(blank)
            });
            let written = || written.map_or("", |line| lex::py_strip(line.text));
            exits.push(Exit {
                node,
                leaves: match away {
                    Some(ways::Away::Interrupt) => Leaves::Interrupt,
                    _ => Leaves::Call,
                },
                text: leaves.unwrap_or_else(|| written().chars().take(40).collect()),
                cycle: false,
            });
        }

        // What the block's own taps take as their feed.
        if feeds {
            for place in &own {
                let tap = &mut taps[*place];
                let automatic = tap.source == Some(Source::ToolCall);
                let entry = tracker.entry(&tap.code);
                tap.source = entry.and_then(|e| feed_of(e, codes, &cp.profile, automatic));
                let thread = tap.thread;
                if thread {
                    tap.source = entry.and_then(|entry| thread_words::lead_source(entry, &feed));
                }
                // The first block of a peck cycle (`G74 R1.`) writes no feed and drills nothing.
                let alone = thread && alone.contains(&(node, *place));
                let nothing = (tap.source == Some(Source::Elsewhere) || alone) && !moves;
                if nothing || (alone && thread_words::block_writes_lead(entry, &block)) {
                    tap.source = None;
                }
            }
        }
        if position && flags.data_code.is_none() {
            holes.push(node);
        }
        if calls_cycle {
            runs[Slot::Defined as usize].push(node);
        }
        if moves || acts {
            runs[Slot::Modal as usize].push(node);
            runs[Slot::Mode as usize].push(node);
        }
        if call_line || away == Some(ways::Away::Call) {
            calling.push(node);
        }
        let repeats = effects[Slot::Repeat as usize].contains_key(&node);
        let writes_call = |line: &BlockLine| line.written.iter().any(|(_, k)| *k == Kind::Call);
        if repeats || only_sets(&block) {
            // No position, no tap.
        } else if moves || position || block.iter().any(writes_call) {
            runs[Slot::Repeat as usize].push(node);
        } else if !ends {
            doubtful[Slot::Repeat as usize].push(node);
        }
        if !own.is_empty() {
            out.blocks.extend(block.iter().map(|line| line.index));
        }

        let read = reader.read(&block, &flags, &tracker, program);
        if let Some(master) = &read.master {
            let bit = masters.bit(master);
            masters.chosen.insert(node, (bit, optional.is_some()));
        }
        let mut read = read.words;
        for word in &mut read {
            word.optional |= optional.is_some_and(|from| word.place >= from);
        }
        let at = Here {
            node,
            block: &block,
            flags: &flags,
            tracker: &tracker,
            moves,
            acts: acts || moves,
        };
        if threads && at.cuts_thread(codes, feeds) {
            runs[Slot::Thread as usize].push(node);
        }
        if let Some(shared) = series_t.as_mut().or(builder.as_mut()) {
            shared.turns(&at, codes, !read.is_empty(), optional.is_some());
        }
        if let Some(series_t) = &mut series_t {
            series_t.block(&at, codes, all, cp);
            // The search answers for every thread, so a block that only stands under one is no news.
            if thread_words::code_in(&flags, codes, true, &thread_words::names).is_some() {
                out.blocks.extend(block.iter().map(|line| line.index));
            }
        }
        if feeds {
            let change = series_t.is_some();
            at.leads(codes, &cp.profile, &read, change, &mut out.own_leads);
        }
        // The words of a block that writes a tap: its speeds are the tap's. The feed is the
        // command's own to judge, but for a cycle written as a call, which takes the one in force.
        let named = |tap: &&usize| !feeds || starts_like_a_name(&taps[**tap].code);
        let takes = |tap: &&usize| {
            let source = taps[**tap].source;
            !feeds || (source.is_some() && source != Some(Source::ToolCall))
        };
        if let Some(tap) = own.iter().filter(named).find(takes) {
            for word in read.iter().filter(|word| word.number) {
                let mark = Mark {
                    code: taps[*tap].code.clone(),
                    line: taps[*tap].line,
                    how: How::Block,
                    sure: true,
                    spindles: false,
                    source: taps[*tap].source.unwrap_or(Source::Modal),
                    thread: taps[*tap].thread,
                };
                out.marks.entry(word.place).or_insert(mark);
            }
        }
        if feeds && !read.is_empty() {
            // A tap that writes a feed of its own takes no other one.
            for tap in &own {
                let tap = &mut taps[*tap];
                if tap.source != Some(Source::ToolCall) && !starts_like_a_name(&tap.code) {
                    tap.own_feed = true;
                }
            }
        }
        if !read.is_empty() {
            words.insert(node, read);
        }
    }

    let mut ways = ways.finish(program.iso.is_some());
    if let Some(series_t) = &series_t {
        ways.add_parts(&series_t.parts);
    }
    if let Some(builder) = &mut builder {
        builder.find_starts(&ways);
    }
    if let Some(shared) = series_t.as_mut().or(builder.as_mut()) {
        shared.follow(&ways);
        for (node, names) in shared.names() {
            let places = words.get(&node).into_iter().flatten();
            let named = places.map(|word| (word.place, names.clone()));
            out.spindles.extend(named);
        }
    }
    if !events.is_empty() {
        effects[Slot::Thread as usize] = thread_effects(&events, &ways, &taps);
    }
    let chosen = &masters.chosen;
    // What can be in force before each block: a tap in each slot, a modal call, the master
    // spindle.
    let held = ways.forward(1 << MASTER, &|node, before| {
        let mut bits = before;
        for (slot, effects) in effects.iter().enumerate() {
            for effect in effects.get(&node).into_iter().flatten() {
                let bit = 1u64 << slot;
                if effect.tap.is_some() {
                    bits |= bit;
                } else if !effect.optional {
                    bits &= !bit;
                }
            }
        }
        match at_positions.get(&node) {
            Some((true, _)) => bits |= AT_POSITIONS,
            Some((false, false)) => bits &= !AT_POSITIONS,
            _ => {}
        }
        if let Some((master, optional)) = chosen.get(&node) {
            if !optional {
                bits &= ((1 << MASTER) - 1) | ways::REACHED;
            }
            bits |= 1 << master;
        }
        bits
    });

    // A plain `S` drives the master spindle, and which one that is can depend on the way.
    for (node, words) in &mut words {
        for word in words.iter_mut().filter(|word| word.plain) {
            word.spindles = masters.of(held[*node]);
        }
    }
    let shared = series_t.as_ref().filter(|_| !feeds).or(builder.as_ref());
    let unsettled = shared.and_then(|shared| shared.unsettled(&mut words));
    let holds = |slot: Slot, node: usize| held[node] & (1 << slot as usize) != 0;
    for node in &holes {
        if held[*node] & AT_POSITIONS != 0 && at_positions.get(node).is_none_or(|(on, _)| *on) {
            runs[Slot::Defined as usize].push(*node);
            called_here.push(*node);
        }
    }
    if !defined_threads.is_empty() {
        out.threads = defined_threads.runs(&Text {
            ways: &ways,
            words: &words,
            held: &held,
            masters: chosen,
            calls: &runs[Slot::Defined as usize],
            number: &|node| program.number(lines[node]),
        });
    }
    for node in &calling {
        if ways.bodies(*node).is_empty() || ways.open(*node) {
            for slot in [Slot::Defined, Slot::Modal, Slot::Mode, Slot::Thread] {
                doubtful[slot as usize].push(*node);
            }
        }
    }
    for node in ways.returns() {
        // The program that called this one may run the cycle it defines or repeats.
        if held[*node] & ways::REACHED != 0 {
            doubtful[Slot::Defined as usize].push(*node);
            doubtful[Slot::Repeat as usize].push(*node);
        }
    }
    // A modal tap or thread that is still on there runs at the next position of that program. The
    // values stay where it is surely on; where it only may be, the command warns of the value.
    let still_on: Vec<(usize, Slot)> = ways
        .returns()
        .iter()
        .filter(|node| held[**node] & ways::REACHED != 0)
        .flat_map(|node| [Slot::Modal, Slot::Mode, Slot::Thread].map(|slot| (*node, slot)))
        .collect();
    if !still_on.is_empty() {
        let off = may_be_off(&ways, &effects);
        for (node, slot) in still_on {
            let (behind, may_be_off) = behind(node, slot, &held, &off, &effects);
            if !behind {
                continue;
            }
            if !may_be_off {
                doubtful[slot as usize].push(node);
            } else if !exits
                .iter()
                .any(|exit| exit.node == node && matches!(exit.leaves, Leaves::Back(_)))
            {
                let tap = taps
                    .iter()
                    .rev()
                    .filter(|tap| tap.thread == (slot == Slot::Thread));
                let above = tap.clone().find(|tap| tap.node <= node);
                let last = above.or_else(|| tap.clone().next_back());
                exits.push(Exit {
                    node,
                    leaves: Leaves::Back(last.map_or(0, |tap| tap.line)),
                    text: String::new(),
                    cycle: false,
                });
            }
        }
    }
    let both = SLOTS.iter().zip(&mut runs);
    for (slot, runs) in both.chain(SLOTS.iter().zip(&mut doubtful)) {
        let effects = &effects[*slot as usize];
        // A block with a cycle of its own, or with the end of the one before, runs no tap that was
        // in force.
        runs.retain(|node| {
            let mut own = effects.get(node).into_iter().flatten().rev();
            let settled = own.find(|effect| effect.tap.is_some() || !effect.optional);
            settled.map_or_else(|| holds(*slot, *node), |effect| effect.tap.is_some())
        });
        runs.sort_unstable();
        runs.dedup();
    }

    for node in runs.iter().chain(&doubtful).flatten() {
        let below = lines.get(node + 1).copied().unwrap_or(all.len());
        out.blocks.extend(lines[*node]..below);
    }

    // The spindles with a number or a letter of their own.
    let mut spindles: Vec<String> = Vec::new();
    for name in words.values().flatten().flat_map(|word| &word.spindles) {
        if let Some(name) = name.as_ref().filter(|name| !spindles.contains(name)) {
            spindles.push(name.clone());
        }
    }
    spindles.sort();
    let mut open = vec![Wanted::Master];
    open.extend(spindles.iter().cloned().map(Wanted::MaybeMaster));

    let mut search = Search::new(&ways, &words, &effects, &taps, &held, chosen);
    let everywhere = |_: usize| true;
    if feeds {
        let modal = |tap: &Tap| tap.source.is_some_and(|source| source != Source::ToolCall);
        search.run(&Pass {
            wanted: Wanted::Feed,
            runs: &runs,
            alone: &alone,
            doubtful: &doubtful,
            at: &everywhere,
            master: None,
            taps: &modal,
        });
        let called = |tap: &Tap| tap.source == Some(Source::ToolCall);
        search.run(&Pass {
            wanted: Wanted::ToolCallFeed,
            runs: &runs,
            alone: &alone,
            doubtful: &doubtful,
            at: &everywhere,
            master: None,
            taps: &called,
        });
    } else if let Some((series_t, Unsettled::Spindles | Unsettled::UnknownCode)) =
        shared.zip(unsettled)
    {
        for name in &series_t.turning {
            // A tap runs with a spindle that turns.
            let may_turn = |node: usize| series_t.may_turn(name, node);
            let turns = |node: usize| !series_t.builder || may_turn(node);
            let own = Wanted::MaySpin(name.clone(), series_t.others(name));
            let passes: [(Wanted, &dyn Fn(usize) -> bool); 2] =
                [(own, &turns), (Wanted::Taken(name.clone()), &may_turn)];
            let taken = series_t.taken.values().any(|names| names.contains(name));
            for (wanted, at) in passes.into_iter().take(1 + usize::from(taken)) {
                search.run(&Pass {
                    wanted,
                    runs: &runs,
                    alone: &alone,
                    doubtful: &doubtful,
                    at,
                    master: None,
                    taps: &|_| true,
                });
            }
        }
    } else {
        let at = |node: usize| masters.of(held[node]);
        // The plain `S` drives the master spindle, whichever one that is. Without a `SETMS(n)`
        // the machine decides, so a speed written after it for a spindle with a number may be the
        // master's as well.
        let first = |node: usize| at(node).contains(&None);
        let main_spindle = cp.profile.get("addresses").get("mainSpindle").as_str();
        let free = |tap: &Tap| tap.turns.is_none();
        for wanted in &open {
            search.run(&Pass {
                wanted: wanted.clone(),
                runs: &runs,
                alone: &alone,
                doubtful: &doubtful,
                at: &first,
                master: Some(MASTER),
                taps: &free,
            });
        }
        for (at_name, name) in masters.names.iter().enumerate() {
            let Some(name) = name else {
                continue;
            };
            let master = (at_name < LAST_MASTER).then_some(MASTER + at_name);
            let own = |node: usize| at(node).iter().flatten().any(|own| own == name);
            // Which spindle the machine starts with is a machine data; the profile names the usual
            // one (840D sl programming manual SW 4.94, p. 89-92).
            let main = main_spindle.is_some_and(|main| modal::same_spindle(name, main));
            let wanted = match main {
                true => Wanted::Main(name.clone()),
                false => Wanted::Spindle(name.clone()),
            };
            let outcome = search.run(&Pass {
                wanted,
                runs: &runs,
                alone: &alone,
                doubtful: &doubtful,
                at: &own,
                master,
                taps: &free,
            });
            // A way without a speed for this spindle: it may be the one the machine starts with.
            if main || outcome.unset {
                search.run(&Pass {
                    wanted: match main {
                        true => Wanted::MainPlain(name.clone(), outcome.found),
                        false => Wanted::Master,
                    },
                    runs: &runs,
                    alone: &alone,
                    doubtful: &doubtful,
                    at: &own,
                    master,
                    taps: &free,
                });
            }
        }
        for turns in [None, Some("B")] {
            let its = |tap: &Tap| tap.turns == Some(turns);
            if !taps.iter().any(its) {
                continue;
            }
            let wanted = turns.map_or(Wanted::Master, |name| Wanted::Spindle(name.to_string()));
            if !search
                .run(&Pass {
                    wanted,
                    runs: &runs,
                    alone: &alone,
                    doubtful: &doubtful,
                    at: &everywhere,
                    master: None,
                    taps: &its,
                })
                .found
            {
                for wanted in &open {
                    search.run(&Pass {
                        wanted: wanted.clone(),
                        runs: &runs,
                        alone: &alone,
                        doubtful: &doubtful,
                        at: &everywhere,
                        master: None,
                        taps: &its,
                    });
                }
            }
        }
    }
    if program.iso.is_some() {
        // The part below is not read: a tap of it may run at what is in force where it starts.
        let wanted = if feeds { vec![Wanted::Feed] } else { open };
        for wanted in &wanted {
            search.at_end(wanted);
        }
    }

    let mut speeds: HashMap<usize, (Option<String>, bool)> = HashMap::new();
    let hits = search.finish();
    for hit in &hits {
        // The program gives several spindles a speed and does not say which one taps.
        let spindle = hit.word.spindles.first().cloned().flatten();
        let known = speeds.entry(hit.tap.unwrap_or(usize::MAX));
        let (first, several) = known.or_insert_with(|| (spindle.clone(), false));
        *several = *several || *first != spindle || hit.word.spindles.len() > 1;
    }
    for hit in hits {
        let place = hit.word.place;
        if !hit.word.number {
            continue;
        }
        if hit
            .tap
            .is_some_and(|tap| taps[tap].own_feed && taps[tap].node == hit.node)
        {
            // The `F` in the block that writes the tap is the command's own to judge.
            continue;
        }
        let Some(tap) = hit.tap else {
            match hit.jump {
                None => {
                    out.at_iso.insert(place);
                }
                Some(jump) => {
                    let mark = Mark {
                        code: ways.text(jump).to_string(),
                        line: program.number(lines[jump]),
                        how: How::Jump,
                        sure: false,
                        spindles: false,
                        source: Source::Unsure,
                        thread: false,
                    };
                    out.marks.entry(place).or_insert(mark);
                }
            }
            continue;
        };
        let several = speeds
            .get(&hit.tap.unwrap_or(usize::MAX))
            .is_some_and(|(_, s)| *s);
        let known = out.marks.contains_key(&place);
        let tap = &taps[tap];
        if let Some(shared) = shared.filter(|_| !known) {
            let code = shared.unknown_at(hit.node, hit.runs.unwrap_or(tap.node));
            out.unknown_codes.extend(code.map(|code| (place, code)));
        }
        if hit.own && out.own_leads.contains_key(&place) {
            continue;
        }
        let mark = out.marks.entry(place).or_insert_with(|| Mark {
            code: hit
                .jump
                .map_or(tap.code.clone(), |jump| ways.text(jump).to_string()),
            line: hit
                .jump
                .or(hit.doubt.filter(|_| unsettled.is_none()))
                .or(hit.runs.filter(|_| hit.doubt.is_none()))
                .map_or(tap.line, |node| program.number(lines[node])),
            how: match hit.jump {
                _ if hit.lost => How::Lost,
                Some(_) => How::Jump,
                None => match (unsettled, hit.doubt) {
                    _ if hit.own => How::Block,
                    (Some(why), _) => How::Unsettled(why),
                    (_, Some(node)) if ways.returns().contains(&node) => How::Back(tap.line),
                    (_, Some(_)) => How::Near(tap.line),
                    _ => How::InForce,
                },
            },
            sure: hit.sure,
            spindles: false,
            source: tap.source.unwrap_or(Source::Modal),
            thread: tap.thread,
        });
        mark.spindles = mark.spindles || (several && !known);
    }
    if let Some(series_t) = series_t
        .as_ref()
        .filter(|series_t| !feeds && series_t.parts.len() > 1)
    {
        let sure: HashSet<usize> = runs.iter().flatten().copied().collect();
        let blocks = runs.iter().chain(&doubtful).flatten().copied();
        let blocks = blocks.chain(alone.iter().map(|(node, _)| *node));
        let mut cuts: BTreeMap<usize, Mark> = BTreeMap::new();
        for node in blocks {
            // The tap the block writes, or the one written last above it.
            let behind = taps.partition_point(|tap| tap.node <= node);
            if let Some(tap) = taps.get(behind.saturating_sub(1)) {
                let own = sure.contains(&node) || tap.node == node;
                cuts.entry(node).or_insert_with(|| Mark {
                    code: tap.code.clone(),
                    line: match own {
                        true => program.number(lines[node]),
                        false => tap.line,
                    },
                    how: How::Unsettled(Unsettled::Parts),
                    sure: false,
                    spindles: false,
                    source: Source::Modal,
                    thread: tap.thread,
                });
            }
        }
        mark_other_parts(&cuts, &words, &series_t.running(&ways), &mut out.marks);
    }
    // The calls gEdit follows know best what is not here: `G66 P9010`, `MCALL TAPSUB`, `M98 P#1`.
    let listed: HashSet<usize> = exits.iter().map(|exit| exit.node).collect();
    let open = (0..ways.end()).filter(|node| ways.calls_away(*node) && !listed.contains(node));
    let open = open.filter(|node| !statements.contains(node));
    let open = open.map(|node| Exit {
        node,
        leaves: Leaves::Call,
        text: ways.text(node).to_string(),
        cycle: false,
    });
    exits.extend(open.collect::<Vec<_>>());
    exits.retain(|exit| {
        // `G66 P9010` runs its program at the moves behind it, so the block itself has none.
        let bodies = !ways.bodies(exit.node).is_empty() || later.contains(&exit.node);
        let here = (bodies || ways.repeats(exit.node)) && !ways.open(exit.node);
        matches!(exit.leaves, Leaves::Interrupt | Leaves::Back(_)) || !here
    });
    for exit in &mut exits {
        exit.cycle = cycles.contains(&exit.node);
        if exit.leaves == Leaves::Call && later.contains(&exit.node) {
            exit.leaves = Leaves::CallAfterMoves;
        }
    }
    if definitions.values().any(|(unread, _)| unread.is_some()) {
        let on = ways.forward(0, &|node, before| match definitions.get(&node) {
            Some((Some(_), _)) => before | 1,
            Some((None, false)) => before & !1,
            _ => before,
        });
        called_here.sort_unstable();
        called_here.dedup();
        for node in called_here.into_iter().filter(|node| on[*node] & 1 != 0) {
            let unread = |(_, (name, _)): (&usize, &(Option<String>, bool))| name.clone();
            let above = definitions.range(..node).rev().find_map(unread);
            let name = above.or_else(|| definitions.iter().find_map(unread));
            exits.push(Exit {
                node,
                leaves: Leaves::Call,
                text: name.unwrap_or_default(),
                cycle: true,
            });
        }
    }
    for open in data_without_end(program, cp) {
        let line = (open.line - program.first) as usize;
        exits.push(Exit {
            node: lines.partition_point(|first| *first <= line).max(1) - 1,
            leaves: Leaves::Data,
            text: open.clause(),
            cycle: false,
        });
    }
    exits.sort_by_key(|exit| exit.node);
    out.outside = Outside {
        lines: lines.iter().map(|line| program.number(*line)).collect(),
        ways,
        words,
        still: match shared.filter(|_| unsettled.is_some()) {
            Some(shared) => exits
                .iter()
                .map(|exit| (exit.node, shared.still(exit.node)))
                .collect(),
            None => HashMap::new(),
        },
        exits,
        standing,
    };
    out
}

/// The data without its end code in the programs a selection has no line of. The command itself
/// speaks of the one in the program of the selection (`run::say_open_ahead`).
fn data_without_end(program: &Program, cp: &CompiledProfile) -> Vec<Unclosed> {
    let input = program.input.clone();
    if (input.start == 0 && input.end == program.lines.len()) || DataEntry::of(cp).is_none() {
        return Vec::new();
    }
    let lines: Vec<String> = program.lines.iter().map(|line| line.to_string()).collect();
    data_entry::unclosed(
        cp,
        &lines[..input.start],
        &lines[input.clone()],
        (!program.below_missing).then_some(&lines[input.end..]),
        program.number(input.start),
    )
    .elsewhere
}

// -- Mazak series T ----------------------------------------------------------------------

/// What a block does to the thread in force.
enum Thread {
    /// It cuts one alone (`G76`).
    Alone,
    /// It begins one that goes on (`G32`, `G92`), or ends it with another move.
    Modal(bool),
    /// It begins a threading cycle, which goes on until a move or the end of the cycles ends it
    /// (Brother `G392`).
    Repeats,
    /// It begins a cycle, which runs in place of the thread, or ends it (`G80`): then the thread may
    /// go on.
    Cycle(bool),
}

/// What each block does to the thread in force, with the tap of a thread it begins and whether it
/// may not run.
type ThreadEvents = HashMap<usize, Vec<(Thread, Option<usize>, bool)>>;

impl Reading<'_, '_> {
    /// `started` says that a cycle starts in the same block ([`Reading::modal`]).
    fn thread(&self, entry: &Json, started: bool) -> Option<Thread> {
        let read = self.codes.of(entry);
        let threads = thread_words::is_thread(entry, self.codes);
        match read.sets.text("cycle") {
            Some("start") if read.modal => {
                return Some(match threads {
                    true => Thread::Repeats,
                    false => Thread::Cycle(true),
                })
            }
            Some("cancel") => return Some(Thread::Cycle(false)),
            _ => {}
        }
        if read.modal && entry.get("group").as_str() == Some("motion") {
            let keeps = read
                .keeps_cycle
                .is_some_and(|keeps| keeps == "always" || started);
            return (threads || !keeps).then_some(Thread::Modal(threads));
        }
        threads.then_some(Thread::Alone)
    }
}

/// The block that is read.
struct Here<'h, 'a, 'l> {
    node: usize,
    block: &'h [BlockLine<'a, 'l>],
    flags: &'h BlockFlags<'a>,
    tracker: &'h FeedModeTracker<'a>,
    moves: bool,
    /// The block moves an axis or writes a tapping code.
    acts: bool,
}

/// What Mazak in G-code series T has and the other controls do not: threads that keep their words
/// the way a tap does ([`thread_words`]), spindles that share the word `S` ([`spindles`]), and a part
/// of the program for each turret (`G109 L1`, `G109 L2`).
#[derive(Default)]
struct SeriesT {
    part_start: Option<Regex>,
    /// [`SeriesT::of_builder`].
    builder: bool,
    /// The blocks that start the part of a turret.
    parts: Vec<usize>,
    /// The spindles the program starts.
    turning: BTreeSet<String>,
    /// The spindle a block starts, where it starts exactly one.
    starting: HashMap<usize, String>,
    /// The block above, where it writes an `S` and starts no spindle with it.
    open_speed: Option<usize>,
    /// The blocks with an `M` code gEdit does not know that may start a spindle, and the code.
    unknown: Vec<(usize, String)>,
    /// Every block that starts or stops a spindle, writes a speed or an unknown `M` code.
    turns: Vec<Turn>,
    /// The spindles of [`SeriesT::spinning`], by their bit.
    names: Vec<String>,
    /// What can turn before and in each block: a bit per spindle, and [`STILL`].
    spinning: Vec<u64>,
    /// The spindles that can start with the `S` of a block that was written for another one.
    taken: HashMap<usize, BTreeSet<String>>,
}

/// What a block says about the spindles and their speed.
struct Turn {
    node: usize,
    starts: Vec<&'static str>,
    stops: Vec<&'static str>,
    speed: bool,
    /// The `M` code gEdit does not know, as written.
    unknown: Option<String>,
    /// The block may leave what was in force before.
    optional: bool,
}

/// The bit of [`SeriesT::spinning`]: no spindle gEdit knows of may turn.
const STILL: u64 = 1;
/// The most spindles that are told apart. Each has a bit from 1 on for turning, and one for the `S`
/// in force that was written for it.
const MOST_SPINDLES: usize = 30;

impl SeriesT {
    /// `None` where threads do not keep their words.
    fn of(codes: &CodeEntries, profile: &Json) -> Option<SeriesT> {
        thread_words::kept_by(codes).then(|| SeriesT {
            part_start: part_start_of(profile),
            ..SeriesT::default()
        })
    }

    /// A control whose machine builder starts the other spindles with `M` codes of his own and gives
    /// them all the word `S` (`addresses.sharedSpindleWord`, inherited by an own profile). Only the
    /// start of the first one is in the code files.
    ///
    /// The numbers mean something else on every machine: with a Fanuc control `M203` is the second
    /// spindle and `M13` the driven tool on one lathe (Mori Seiki NL, PX-NL-A0DEEN, p. 213), `M53`
    /// and `M88` on another (Nakamura-Tome 4810004EDG-1, p. 58), and `M13` the live tool on a third
    /// (Muratec TE0001E-08, p. 40). On an Integrex e- or j-series, which is written with the Mazak
    /// milling codes, `M203` is the turning spindle and on the series T the milling spindle
    /// (docs/planning/syntax/mazak-integrex.md, 1.2).
    fn of_builder(profile: &Json) -> Option<SeriesT> {
        let shared = profile.get("addresses").get("sharedSpindleWord").is_true();
        shared.then(|| SeriesT {
            builder: true,
            ..SeriesT::default()
        })
    }

    /// Notes what the block says about the spindles. `speed`: it writes one.
    fn turns(&mut self, at: &Here, codes: &CodeEntries, speed: bool, optional: bool) {
        let written: Vec<&Json> = at.flags.written.iter().map(|(entry, _)| *entry).collect();
        let turn = Turn {
            node: at.node,
            starts: spindles::started(codes, &written).into_iter().collect(),
            stops: spindles::stopped(codes, &written).into_iter().collect(),
            speed,
            unknown: unknown_m_code(at.block, at.flags, at.tracker),
            optional,
        };
        if speed || turn.unknown.is_some() || !(turn.starts.is_empty() && turn.stops.is_empty()) {
            self.turns.push(turn);
        }
    }

    /// The turn at a block.
    fn turn(&self, node: usize) -> Option<&Turn> {
        let at = self.turns.binary_search_by_key(&node, |turn| turn.node);
        at.ok().map(|at| &self.turns[at])
    }

    /// For [`SeriesT::of_builder`]: which spindles the program starts, and which `M` codes gEdit does
    /// not know may start one. Those are the codes that stand with an `S`: in its block, behind an
    /// `S` that no known code has started a spindle with (`S1000`, `G0 X100.`, `M203`), or in front
    /// of one (`M203`, `S1000`). An unknown code beside a known start is no other spindle: the `S` of
    /// a block goes with the one it starts (`S500 M3 M41`).
    fn find_starts(&mut self, ways: &Ways) {
        // An `S` alone in front of a known start is the speed of that one (`S500`, `M3`).
        let taken = |at: usize| {
            let mut next = self.turns[at + 1..].iter();
            let next = next.find(|turn| turn.speed || !turn.starts.is_empty());
            next.is_some_and(|turn| !turn.speed && !turn.optional)
        };
        let alone: HashSet<usize> = (0..self.turns.len())
            .filter(|at| self.turns[*at].speed && self.turns[*at].starts.is_empty() && !taken(*at))
            .map(|at| self.turns[at].node)
            .collect();
        let mut codes: Vec<String> = Vec::new();
        let unknown = |turn: &Turn| turn.unknown.clone().filter(|_| turn.starts.is_empty());
        for code in self.turns.iter().filter_map(unknown) {
            if !codes.contains(&code) {
                codes.push(code);
            }
        }
        // The lowest bit: an `S` in force that no known code has started a spindle with. Then a bit
        // for each unknown code that no `S` and no known start has followed.
        const OPEN: u64 = 1;
        let bit = |code: &String| {
            let at = codes.iter().position(|known| known == code);
            2u64 << at.unwrap_or(0).min(MOST_SPINDLES)
        };
        let before = ways.forward(0, &|node, before| {
            let Some(turn) = self.turn(node) else {
                return before;
            };
            let mut bits = before;
            if (turn.speed || !turn.starts.is_empty()) && !turn.optional {
                bits &= ways::REACHED;
            }
            if turn.speed && turn.starts.is_empty() && turn.unknown.is_none() {
                bits |= OPEN;
            }
            bits | unknown(turn).map_or(0, |code| bit(&code))
        });
        let mut may_start = 0u64;
        for turn in &self.turns {
            if let Some(code) = unknown(turn) {
                if turn.speed || before[turn.node] & OPEN != 0 {
                    may_start |= bit(&code);
                }
            }
            if alone.contains(&turn.node) {
                may_start |= before[turn.node] & !(OPEN | ways::REACHED);
            }
        }
        let mut found: Vec<(usize, String)> = Vec::new();
        for turn in &self.turns {
            let code = unknown(turn).filter(|code| may_start & bit(code) != 0);
            let name = code
                .as_ref()
                .map(|code| format!("{}{code}", spindles::UNKNOWN));
            found.extend(code.map(|code| (turn.node, code)));
            let started = turn.starts.iter().map(|one| one.to_string()).chain(name);
            if let Some(first) = started.clone().next().filter(|_| turn.speed) {
                self.starting.insert(turn.node, first);
            }
            self.turning.extend(started);
        }
        self.unknown = found;
    }

    /// The spindles a block may start: those of its known codes, and the one of an unknown code.
    fn starts_at(&self, turn: &Turn) -> Vec<String> {
        let known = turn.starts.iter().map(|one| one.to_string());
        let code = turn.unknown.as_ref().filter(|_| turn.starts.is_empty());
        let code = code.map(|code| format!("{}{code}", spindles::UNKNOWN));
        known
            .chain(code)
            .filter(|name| self.turning.contains(name))
            .collect()
    }

    /// Follows the spindles through the program: which ones can turn at each block, and which `S`
    /// is in force where one starts without its own.
    fn follow(&mut self, ways: &Ways) {
        self.names = self.turning.iter().cloned().collect();
        let place = |name: &str| {
            let at = self.names.iter().position(|known| known == name);
            at.unwrap_or(0).min(MOST_SPINDLES - 1)
        };
        let turns = |name: &str| (STILL << 1) << place(name);
        let speed_of = |name: &str| turns(name) << MOST_SPINDLES;
        let speeds: u64 = self
            .names
            .iter()
            .fold(0, |bits, name| bits | speed_of(name));
        let through = |node: usize, before: u64| {
            let Some(turn) = self.turn(node) else {
                return before;
            };
            let mut bits = before;
            for name in &turn.stops {
                if bits & turns(name) != 0 {
                    bits |= STILL;
                }
                if !turn.optional {
                    bits &= !turns(name);
                }
            }
            if turn.speed && !turn.optional {
                bits &= !speeds;
            }
            for name in self.starts_at(turn) {
                bits |= turns(&name);
                if !turn.optional {
                    bits &= !STILL;
                }
            }
            if let Some(name) = self.starting.get(&node).filter(|_| turn.speed) {
                bits |= speed_of(name);
            }
            bits
        };
        let before = ways.forward(STILL, &through);
        // The blocks that start a spindle while the `S` of another one can be in force.
        let mut late: Vec<(usize, Vec<String>)> = Vec::new();
        for turn in self.turns.iter().filter(|t| !t.speed || t.optional) {
            let mut starts = self.starts_at(turn);
            starts.retain(|name| before[turn.node] & speeds & !speed_of(name) != 0);
            if !starts.is_empty() {
                late.push((turn.node, starts));
            }
        }
        let taken = self.speeds_taken(ways, &late);
        // A tap runs with what turns when its block has begun.
        let spinning = before.iter().enumerate();
        let spinning = spinning.map(|(node, before)| before | through(node, *before));
        self.spinning = spinning.collect();
        self.taken = taken;
    }

    /// For each block with the `S` of one spindle the others that `late` starts while it is in force.
    /// No manual at hand says whether such a spindle turns at the last `S` of the program or at the
    /// last one written for it (searched for Mazak `M203`), so both can be its speed.
    fn speeds_taken(
        &self,
        ways: &Ways,
        late: &[(usize, Vec<String>)],
    ) -> HashMap<usize, BTreeSet<String>> {
        let mut taken: HashMap<usize, BTreeSet<String>> = HashMap::new();
        if late.is_empty() {
            return taken;
        }
        let owned = self.turns.iter().filter(|turn| turn.speed);
        let owned = owned.filter(|turn| self.starting.contains_key(&turn.node));
        let owned: Vec<usize> = owned.map(|turn| turn.node).collect();
        for part in owned.chunks(outside::FACTS) {
            let before = ways.forward(0, &|node, before| {
                let Some(turn) = self.turn(node).filter(|turn| turn.speed) else {
                    return before;
                };
                let kept = match turn.optional {
                    true => before,
                    false => before & ways::REACHED,
                };
                let own = part.binary_search(&node).map_or(0, |at| 1u64 << at);
                kept | own
            });
            for (node, starts) in late {
                let on = part.iter().enumerate();
                for (_, speed) in on.filter(|(at, _)| before[*node] & (1 << at) != 0) {
                    let others = starts.iter().filter(|name| self.starting[speed] != **name);
                    let others: Vec<String> = others.cloned().collect();
                    if !others.is_empty() {
                        taken.entry(*speed).or_default().extend(others);
                    }
                }
            }
        }
        taken
    }

    /// Whether this spindle can turn at the block. Where none turns that gEdit knows of, each may:
    /// it was started in another file, or by a code gEdit does not know as a start.
    fn may_turn(&self, name: &str, node: usize) -> bool {
        let at = self.names.iter().position(|known| known == name);
        let bit = (STILL << 1) << at.unwrap_or(0).min(MOST_SPINDLES - 1);
        let any = ((STILL << 1) << MOST_SPINDLES) - 1;
        let bits = self.spinning.get(node).copied().unwrap_or(0) & any;
        bits == 0 || bits & (bit | STILL) != 0
    }

    /// The spindles the program starts that surely stand still at the block.
    fn still(&self, node: usize) -> Vec<String> {
        let bits = self.spinning.get(node).copied().unwrap_or(0);
        let any = ((STILL << 1) << MOST_SPINDLES) - 1;
        let names = self.names.iter().enumerate();
        let turns = |place: usize| (STILL << 1) << place.min(MOST_SPINDLES - 1);
        names
            .filter(|(place, _)| bits & any != 0 && bits & turns(*place) == 0)
            .map(|(_, name)| name.clone())
            .collect()
    }

    /// The spindles each speed belongs to: the one its block starts, or those that turn there and
    /// the one that starts next with it.
    fn names(&self) -> Vec<(usize, Vec<String>)> {
        let mut out = Vec::new();
        for (at, turn) in self.turns.iter().enumerate().filter(|(_, turn)| turn.speed) {
            if let Some(name) = self.starting.get(&turn.node) {
                out.push((turn.node, vec![name.clone()]));
                continue;
            }
            let beside = turn.unknown.is_some() || !turn.starts.is_empty();
            if beside {
                continue;
            }
            let bits = self.spinning.get(turn.node).copied().unwrap_or(0);
            let turns = |place: usize| (STILL << 1) << place.min(MOST_SPINDLES - 1);
            let names = self.names.iter().enumerate();
            let names = names.filter(|(place, _)| bits & turns(*place) != 0);
            let mut names: Vec<String> = names.map(|(_, name)| name.clone()).collect();
            let mut below = self.turns[at + 1..].iter().take_while(|turn| !turn.speed);
            let next = below.find_map(|turn| self.starts_at(turn).into_iter().next());
            names.extend(next.filter(|next| !names.contains(next)));
            if !names.is_empty() {
                out.push((turn.node, names));
            }
        }
        out
    }

    /// The unknown code to name for an `S` that a tap or a thread may run at: the one that stands
    /// with this `S`, or the last one above the tap.
    fn unknown_at(&self, speed: usize, tap: usize) -> Option<String> {
        let below = self.unknown.partition_point(|(node, _)| *node < speed);
        let next = self.unknown.get(below).filter(|(node, _)| {
            let mut between = self
                .turns
                .iter()
                .filter(|turn| turn.speed || !turn.starts.is_empty());
            !between.any(|turn| speed < turn.node && turn.node <= *node)
                && self.turn(speed).is_none_or(|turn| turn.starts.is_empty())
        });
        let above = self.unknown.partition_point(|(node, _)| *node <= tap);
        let near = self.unknown[..above].last().or(self.unknown.first());
        next.or(near).map(|(_, code)| code.clone())
    }

    /// Reads the spindles a block starts and whether it starts the part of a turret.
    fn block(&mut self, at: &Here, codes: &CodeEntries, all: &[&str], cp: &CompiledProfile) {
        let written: Vec<&Json> = at.flags.written.iter().map(|(entry, _)| *entry).collect();
        let started = spindles::started(codes, &written);
        let speed = writes_speed(at.block, at.flags);
        // `S200 M304`, or `S200` and `M304` in the next block.
        let unknown = unknown_m_code(at.block, at.flags, at.tracker);
        let beside = unknown.filter(|_| speed || self.open_speed.is_some());
        self.open_speed = (speed && started.is_empty()).then_some(at.node);
        if let (Some(one), 1, None) = (started.first(), started.len(), &beside) {
            self.starting.insert(at.node, one.to_string());
        }
        if let Some(code) = beside {
            self.unknown.push((at.node, code));
            self.turning.insert(spindles::UNKNOWN.to_string());
        }
        self.turning.extend(started.into_iter().map(str::to_string));
        let starts_part = self.part_start.as_ref().is_some_and(|start| {
            at.block.iter().any(|line| {
                let text: Vec<char> = all[line.index].chars().collect();
                let masked: Vec<char> = lex::mask_chars(&text, cp).chars().collect();
                start.search(&masked).is_some()
            })
        });
        if starts_part {
            self.parts.push(at.node);
        }
    }

    /// The spindles whose speeds are surely not those of this one. Beside one spindle and one `M`
    /// code gEdit does not know, an `S` with that code is never kept for the spindle: where the code
    /// starts no spindle, the last such `S` is the speed of the tap, and the way of the code finds it.
    fn others(&self, name: &str) -> Vec<String> {
        let one_code = self.turning.len() == 2;
        let code = |name: &&String| {
            one_code && name.starts_with(spindles::UNKNOWN) && *name != spindles::UNKNOWN
        };
        let mut others: Vec<String> = spindles::GROUPS.iter().map(|one| one.to_string()).collect();
        others.extend(self.turning.iter().filter(code).cloned());
        others.retain(|one| one != name);
        others
    }

    /// Why the text does not say which speed a tap or a thread runs at. With several spindles each
    /// speed gets the spindle its block starts.
    fn unsettled(&self, words: &mut HashMap<usize, Vec<Word>>) -> Option<Unsettled> {
        // The word `S` of a program that starts one spindle only is that one's.
        let several = self.turning.len() > 1 || self.turning.contains(spindles::UNKNOWN);
        if several {
            for (node, name) in &self.starting {
                for word in words.get_mut(node).into_iter().flatten() {
                    if word.spindles.iter().all(Option::is_none) {
                        word.spindles = vec![Some(name.to_string())];
                        word.plain = false;
                    }
                }
            }
            for (node, names) in &self.taken {
                for word in words.get_mut(node).into_iter().flatten() {
                    word.taken_by = names.iter().cloned().collect();
                }
            }
            return Some(match self.unknown.is_empty() {
                false => Unsettled::UnknownCode,
                true => Unsettled::Spindles,
            });
        }
        (self.parts.len() > 1).then_some(Unsettled::Parts)
    }

    /// The parts each block can run in, a bit for each; none above the first part. A subprogram runs
    /// in the parts that call it, wherever it stands, and in each of them when no call of it is in
    /// the text.
    fn running(&self, ways: &Ways) -> Vec<u64> {
        let part = |node: usize| self.parts.binary_search(&node).ok();
        let part = |node: usize| part(node).map(|part| 1u64 << part.min(LAST_PART));
        let every = (0..self.parts.len()).fold(0, |bits, part| bits | 1u64 << part.min(LAST_PART));
        let programs = ways.programs();
        let without_part = |start: &usize| {
            let next = programs.partition_point(|program| program <= start);
            let next = programs.get(next).copied().unwrap_or(usize::MAX);
            let part = self.parts.partition_point(|part| part < start);
            self.parts.get(part).is_none_or(|part| *part >= next)
        };
        let uncalled = ways.entries().iter().copied().filter(without_part);
        let uncalled: HashSet<usize> = uncalled.collect();
        let part = |node: usize| part(node).or(uncalled.contains(&node).then_some(every));
        let mut out = ways.forward(0, &|node, before| part(node).unwrap_or(before));
        for (node, bits) in out.iter_mut().enumerate() {
            *bits = part(node).unwrap_or(*bits & !ways::REACHED);
        }
        out
    }
}

/// The most threading codes of one program that are told apart: each takes two bits below
/// [`ways::REACHED`].
const MOST_THREADS: usize = 30;

/// The effects of the blocks on the thread in force. A cycle ends it, and the end of the cycle
/// begins it again where the thread can have been in force before the cycle, on any way. A threading
/// cycle ends with the cycles.
fn thread_effects(events: &ThreadEvents, ways: &Ways, taps: &[Tap]) -> HashMap<usize, Vec<Effect>> {
    let begun = |tap: &usize| taps[*tap].code.as_str();
    let mut threads: Vec<(usize, bool)> = events
        .values()
        .flatten()
        .filter_map(|(thread, tap, _)| tap.map(|tap| (tap, matches!(thread, Thread::Repeats))))
        .collect();
    threads.sort_unstable();
    let mut codes: Vec<&str> = Vec::new();
    // The bits of the threading cycles.
    let mut cycles = 0u64;
    for (tap, repeats) in &threads {
        let known = codes.iter().position(|code| *code == begun(tap));
        let at = known.unwrap_or_else(|| {
            codes.push(begun(tap));
            codes.len() - 1
        });
        if *repeats {
            cycles |= 2 << at.min(MOST_THREADS - 1);
        }
    }
    codes.truncate(MOST_THREADS);
    // For every threading code a bit while it is in force, and one while a cycle runs in its
    // place. The lowest bit: neither.
    let at = |tap: usize| {
        let same = |code: &&str| *code == taps[tap].code;
        codes.iter().position(same).unwrap_or(codes.len() - 1)
    };
    let under = codes.len();
    let on = ((1u64 << under) - 1) << 1;
    let step = |bits: u64, (thread, tap, optional): &(Thread, Option<usize>, bool)| {
        // Where a threading cycle ends, no thread is in force.
        let ended = u64::from(bits & cycles != 0);
        let after = match (thread, tap) {
            (_, Some(tap)) => 2 << at(*tap),
            (Thread::Cycle(true), _) => (bits & !on) | (bits & on & !cycles) << under | ended,
            (Thread::Cycle(false), _) => {
                let bits = bits & !cycles;
                let covered = bits & (on << under);
                (bits & !covered) | covered >> under | ended
            }
            _ => 1,
        };
        let before = if *optional {
            bits
        } else {
            bits & ways::REACHED
        };
        before | after
    };
    let held = ways.forward(1, &|node, before| {
        let events = events.get(&node).into_iter().flatten();
        events.fold(before, step)
    });
    let mut out = HashMap::new();
    for (node, events) in events {
        let mut bits = held[*node];
        let mut effects: Vec<Effect> = Vec::new();
        for event in events {
            let (thread, tap, optional) = event;
            if matches!(thread, Thread::Cycle(false)) {
                if bits & cycles != 0 {
                    effects.push(Effect {
                        tap: None,
                        optional: *optional,
                    });
                }
                for (place, code) in codes.iter().enumerate() {
                    if bits & (2 << (place + under)) == 0 {
                        continue;
                    }
                    // The one written last above the block, or one below it.
                    let same = threads.iter().map(|(tap, _)| tap);
                    let mut same = same.filter(|tap| begun(tap) == *code);
                    let first = same.clone().next();
                    let last = same.rfind(|tap| taps[**tap].node <= *node).or(first);
                    // Behind a cycle that surely ran in place of this thread nothing else holds.
                    let sure = !optional && bits & !ways::REACHED == 2 << (place + under);
                    effects.push(Effect {
                        tap: last.copied(),
                        optional: !sure,
                    });
                }
            } else {
                effects.push(Effect {
                    tap: *tap,
                    optional: *optional,
                });
            }
            bits = step(bits, event);
        }
        out.insert(*node, effects);
    }
    out
}

/// The part from which on the parts of a file share a bit.
const LAST_PART: usize = 61;

/// `program.partStart` as a pattern; one that cannot be read starts no part.
pub fn part_start_of(profile: &Json) -> Option<Regex> {
    let written = profile.get("program").get("partStart").as_str()?;
    let flags = Flags {
        ignore_case: true,
        ecma: true,
    };
    Regex::new(written, flags).ok()
}

/// What can hold before each block: a bit per slot says that no tap is in force there.
fn may_be_off(ways: &Ways, effects: &[HashMap<usize, Vec<Effect>>; SLOTS.len()]) -> Vec<u64> {
    ways.forward((1 << SLOTS.len()) - 1, &|node, before| {
        let mut bits = before;
        for (slot, effects) in effects.iter().enumerate() {
            for effect in effects.get(&node).into_iter().flatten() {
                match effect.tap {
                    None => bits |= 1 << slot,
                    Some(_) if !effect.optional => bits &= !(1 << slot),
                    Some(_) => {}
                }
            }
        }
        bits
    })
}

/// `(a tap can be in force behind the block, none can be)` for one slot.
fn behind(
    node: usize,
    slot: Slot,
    held: &[u64],
    off: &[u64],
    effects: &[HashMap<usize, Vec<Effect>>; SLOTS.len()],
) -> (bool, bool) {
    let bit = 1u64 << slot as usize;
    let mut now = (held[node] & bit != 0, off[node] & bit != 0);
    for effect in effects[slot as usize].get(&node).into_iter().flatten() {
        let kept = |before: bool| effect.optional && before;
        now = match effect.tap {
            Some(_) => (true, kept(now.1)),
            None => (kept(now.0), true),
        };
    }
    now
}

/// The name at the head of a block (`TAPSUB`, `WRITE(...)`), also behind `MCALL`.
fn called_name(tokens: &[Token]) -> Option<&str> {
    let head = |token: &&Token| match token.kind {
        Kind::Whitespace | Kind::BlockNumber | Kind::Skip | Kind::Label => true,
        Kind::Keyword => token.address.as_deref() == Some("MCALL"),
        _ => false,
    };
    let first = tokens.iter().find(|token| !head(token))?;
    let address = first.address.as_deref();
    address.filter(|_| first.kind == Kind::Call)
}

/// Whether the text may end in a name alone in its block. `BRISK` passes too: the tokens tell.
fn name_alone(masked: &str) -> bool {
    let text = masked.split(';').next().unwrap_or("").trim_end();
    let is_name = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let name = text.rsplit(|c| !is_name(c)).next().unwrap_or("");
    let letter = |byte: &u8| !byte.is_ascii_digit();
    name.as_bytes().windows(2).any(|two| two.iter().all(letter))
}

/// Whether a line of the text can call a program of another file or name one for an interrupt.
fn may_leave(lines: &[&str], calls: &[&Regex], cp: &CompiledProfile) -> bool {
    let rules = ways::call_triggers(&cp.profile);
    let modal = cp.profile.get("syntax").get("calls").is_true();
    lines.iter().any(|line| {
        // The outline of a DIN/ISO program lists no Klartext call, that of Klartext no selected one.
        let calls_klartext = || {
            let upper = line.to_uppercase();
            let mut calls = upper.match_indices("CALL ");
            calls.any(|(at, call)| {
                let called = upper[at + call.len()..].trim_start();
                called.starts_with("PGM ") || called.starts_with("SELECTED ")
            })
        };
        let text: Vec<char> = line.chars().collect();
        let masked = lex::mask_chars(&text, cp).to_uppercase();
        let text: Vec<char> = masked.chars().collect();
        let mut all = calls.iter().copied().chain(&rules);
        modal && masked.contains("MCALL")
            || modal && name_alone(&masked)
            || calls_klartext()
            || all.any(|call| call.is_match(&text))
    })
}

/// Whether a program may define a cycle that gEdit does not know (`CYCL DEF 380`, `SEL CYCLE`, a `G`
/// code of the machine builder): only a control that defines a cycle and calls it later has one.
fn may_call_unread(lines: &[&str], codes: &CodeEntries) -> bool {
    let mut entries = codes.json().iter();
    entries.any(|entry| codes.of(entry).sets.text("cycle") == Some("define"))
        && lines.iter().any(|line| {
            let line = line.to_uppercase();
            ["CYCL", "G79", "M99", "M89"]
                .iter()
                .any(|call| line.contains(call))
        })
}

/// Whether the block writes an `S` that can be a speed.
fn writes_speed(block: &[BlockLine], flags: &BlockFlags) -> bool {
    let is_speed = |token: &Token| {
        token.kind == Kind::Word && token.address.as_deref().map(upper).as_deref() == Some("S")
    };
    flags.data_code.is_none() && block.iter().flat_map(|line| &line.tokens).any(is_speed)
}

/// The first `M` word of the block that the code file does not know, as written.
fn unknown_m_code(
    block: &[BlockLine],
    flags: &BlockFlags,
    tracker: &FeedModeTracker,
) -> Option<String> {
    if flags.data_code.is_some() {
        return None;
    }
    let mut tokens = block.iter().flat_map(|line| &line.tokens);
    let unknown = tokens.find(|token| {
        let is_m =
            token.kind == Kind::Word && token.address.as_deref().map(upper).as_deref() == Some("M");
        let number = lex::py_strip(token.value_text.as_deref().unwrap_or(""));
        let number = match number.trim_start_matches('0') {
            "" if !number.is_empty() => "0",
            bare => bare,
        };
        is_m && tracker.entry(&format!("M{number}")).is_none()
    });
    unknown.map(|token| lex::py_strip(&token.text).to_string())
}

/// Marks the speeds that stand in the part of the other turret, above the tap or below it. Both
/// turrets can work on one spindle, and then the part of one of them has the `S` for both. `cuts`
/// are the blocks that tap or cut a thread, `running` is [`SeriesT::running`].
fn mark_other_parts(
    cuts: &BTreeMap<usize, Mark>,
    words: &HashMap<usize, Vec<Word>>,
    running: &[u64],
    marks: &mut HashMap<Place, Mark>,
) {
    // One tap for all that run in the same parts.
    let mut first: Vec<(u64, &Mark)> = Vec::new();
    for (node, mark) in cuts {
        let parts = running[*node];
        if parts != 0 && first.iter().all(|(known, _)| *known != parts) {
            first.push((parts, mark));
        }
    }
    let differ = |a: u64, b: u64| (a | b).count_ones() > 1 || a == 1 << LAST_PART;
    for (node, words) in words {
        let parts = running[*node];
        let cut = first.iter().find(|(other, _)| differ(*other, parts));
        let Some((_, mark)) = cut.filter(|_| parts != 0) else {
            continue;
        };
        for word in words.iter().filter(|word| word.number) {
            marks.entry(word.place).or_insert_with(|| (*mark).clone());
        }
    }
}

impl Here<'_, '_, '_> {
    /// Whether the block cuts a thread in force with the speed or the feed in force. Which thread or
    /// cycle that is depends on the way there, which the search follows. A cycle of the block itself
    /// cuts none, and a block with a lead under `E` takes no feed.
    fn cuts_thread(&self, codes: &CodeEntries, feeds: bool) -> bool {
        let code = thread_words::code_in(self.flags, codes, self.moves, &|code| {
            let entry = self.tracker.entry(code);
            entry.is_some_and(|entry| thread_words::is_thread(entry, codes))
        });
        let cycle = |entry: &Json| {
            codes.of(entry).sets.text("cycle") == Some("start")
                && !thread_words::is_thread(entry, codes)
        };
        if self.flags.written.iter().any(|(entry, _)| cycle(entry)) {
            return false;
        }
        let entry = code.as_deref().and_then(|code| self.tracker.entry(code));
        let lead = thread_words::block_writes_lead(entry, self.block);
        self.moves && !(feeds && lead) || !feeds && code.is_some()
    }

    /// Keeps the feeds the block writes for its own tap or thread, and with `change` the `K` of a
    /// `G34`: the change of the lead belongs to the thread too (Mazak series T).
    fn leads(
        &self,
        codes: &CodeEntries,
        profile: &Json,
        words: &[Word],
        change: bool,
        out: &mut HashMap<Place, OwnLead>,
    ) {
        if !self.acts {
            return;
        }
        let elsewhere = |code: &&String| {
            let entry = self.tracker.entry(code);
            entry.is_some_and(|entry| codes.of(entry).tapping_elsewhere)
        };
        let tap = self.flags.tapping_code.as_ref();
        let tap = tap.or(self.flags.ambiguous_code.as_ref().filter(elsewhere));
        let is_thread = |code: &str| {
            let entry = self.tracker.entry(code);
            entry.is_some_and(|entry| thread_words::is_thread(entry, codes))
        };
        let in_force = || thread_words::code_in(self.flags, codes, self.moves, &is_thread);
        let Some(code) = tap.cloned().or_else(in_force) else {
            return;
        };
        let entry = self.tracker.entry(&code);
        // The `F` beside a lead in another word is a feed for the moves behind (Sinumerik `G33 K2`).
        let lead = entry.and_then(|entry| thread_words::lead_source(entry, &feed_address(profile)));
        let takes = entry.is_none_or(|entry| match is_thread(&code) {
            true => lead.is_some(),
            false => feed_of(entry, codes, profile, false).is_some(),
        });
        if !takes {
            return;
        }
        let own = OwnLead {
            thread: is_thread(&code),
            change: is_thread(&code) && lead == Some(Source::LeadChange),
            code: code.clone(),
        };
        let changes = self
            .block
            .iter()
            .filter(|_| change && code == "G34")
            .flat_map(|line| {
                let is_change = |token: &&Token| {
                    token.kind == Kind::Word && upper(token.address.as_deref().unwrap_or("")) == "K"
                };
                let changes = line.tokens.iter().filter(is_change);
                changes.map(|token| (line.index, token.start))
            });
        let changed = OwnLead {
            change: true,
            ..own.clone()
        };
        out.extend(changes.map(|place| (place, changed.clone())));
        out.extend(words.iter().map(|word| (word.place, own.clone())));
    }
}

/// The line of the block that is read.
fn block_line(lines: &[usize]) -> usize {
    lines.last().copied().unwrap_or(0)
}

/// Whether the line goes on with the definition above it: `CYCL DEF 2.1`.
fn continues(tokens: &[Token]) -> bool {
    let mut words = tokens.iter().filter(|token| token.kind == Kind::Word);
    let number = words.find(|token| token.address.is_none());
    let part = number.and_then(|token| token.value_text.as_deref()?.split_once('.'));
    part.is_some_and(|(_, part)| part.bytes().any(|digit| digit != b'0'))
}

/// Whether a block only sets something: a speed, a feed, a tool, a function of the machine. It
/// moves nothing, so a cycle that runs after every position (`MCALL`) does not run there.
fn only_sets(block: &[BlockLine]) -> bool {
    block
        .iter()
        .flat_map(|line| &line.tokens)
        .all(|token| match token.kind {
            Kind::Word => {
                let address = upper(token.address.as_deref().unwrap_or(""));
                let letter = address.trim_end_matches(|c: char| c.is_ascii_digit());
                ["S", "F", "M", "T", "D", "H"].contains(&letter)
            }
            Kind::Call | Kind::Unknown | Kind::ProgramMarker | Kind::Expression => false,
            Kind::Keyword => false,
            _ => true,
        })
}

/// The feed words of a block: `F`, Klartext `FU` and `FZ`.
pub struct Feeds {
    address: String,
    /// Heidenhain DIN/ISO, whose tool call is a `T` word.
    iso: bool,
}

impl Feeds {
    pub fn new(profile: &Json) -> Feeds {
        Feeds {
            address: feed_address(profile),
            iso: run::positions_unread(profile),
        }
    }

    /// Whether a word under this address is a feed.
    pub fn writes(&self, address: &str) -> bool {
        address == self.address || FEED_UNIT_ADDRESSES.contains(&address)
    }
}

impl<'a> Reader<'a> for Feeds {
    fn read(
        &mut self,
        block: &[BlockLine<'a, '_>],
        flags: &BlockFlags<'a>,
        _: &FeedModeTracker<'a>,
        _: &Program,
    ) -> Values {
        let mut out = Values::default();
        if flags.f_not_feed || flags.data_code.is_some() {
            return out;
        }
        let address = |token: &Token| upper(token.address.as_deref().unwrap_or(""));
        let tool_call = block.iter().flat_map(|line| &line.tokens).any(|token| {
            (token.kind == Kind::Keyword && address(token) == "TOOL CALL")
                || (self.iso && token.kind == Kind::Word && address(token) == "T")
        });
        for line in block {
            for (place, token) in line.tokens.iter().enumerate() {
                if token.kind != Kind::Word
                    || !self.writes(&address(token))
                    || flags.own_word_of(line.index, place).is_some()
                {
                    continue;
                }
                out.words.push(Word {
                    place: (line.index, token.start),
                    spindles: vec![None],
                    plain: false,
                    number: token.value.is_some(),
                    tool_call,
                    optional: false,
                    taken_by: Vec::new(),
                });
            }
        }
        out
    }

    fn feeds(&self) -> bool {
        true
    }
}

// -- the text of a tapping code ---------------------------------------------------------

fn upper(text: &str) -> String {
    text.to_uppercase()
}

fn all_digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

/// Two characters that are the same without case, the way `re.IGNORECASE` compares text.
pub(crate) fn same_letter(a: char, b: char) -> bool {
    a == b || a.to_lowercase().eq(b.to_lowercase()) || a.to_uppercase().eq(b.to_uppercase())
}

/// Whether a code is a name (`CYCLE840`), which is written as a call.
pub fn starts_like_a_name(code: &str) -> bool {
    let mut chars = code.chars();
    let letter = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphabetic() || c == '_');
    letter(chars.next()) && letter(chars.next())
}

/// One piece of a way the text could write a tapping code.
enum Piece {
    /// Text, compared without case.
    Text(Vec<char>),
    /// `\s*`
    Blanks,
    /// `\s+`
    Gap,
    /// `0*`
    Zeros,
}

fn piece_match(pieces: &[Piece], text: &[char], at: usize) -> bool {
    let piece = match pieces.first() {
        Some(piece) => piece,
        None => return true,
    };
    let rest = &pieces[1..];
    match piece {
        Piece::Text(wanted) => {
            at + wanted.len() <= text.len()
                && wanted
                    .iter()
                    .zip(&text[at..])
                    .all(|(a, b)| same_letter(*a, *b))
                && piece_match(rest, text, at + wanted.len())
        }
        Piece::Blanks | Piece::Gap | Piece::Zeros => {
            let fits = |c: char| match piece {
                Piece::Zeros => c == '0',
                _ => lex::py_isspace(c),
            };
            let least = usize::from(matches!(piece, Piece::Gap));
            let mut run = 0;
            while at + run < text.len() && fits(text[at + run]) {
                run += 1;
            }
            (least..=run)
                .rev()
                .any(|taken| piece_match(rest, text, at + taken))
        }
    }
}

/// Every way the text could write a tapping code, and with `threads` a threading code
/// (`tapping_spelling`): a superset on purpose. Empty when the database has none.
fn tapping_spelling(codes: &CodeEntries, threads: bool) -> Vec<Vec<Piece>> {
    spelling_of(codes, &|entry| {
        let read = codes.of(entry);
        let taps = read.tapping || read.tapping_elsewhere;
        let thread =
            || thread_words::is_thread(entry, codes) || thread_words::may_cut_an_arc(entry, codes);
        taps || threads && thread()
    })
}

/// How a program writes the codes that `wanted` picks.
fn spelling_of(codes: &CodeEntries, wanted: &dyn Fn(&Json) -> bool) -> Vec<Vec<Piece>> {
    let mut parts: Vec<Vec<Piece>> = Vec::new();
    for read in codes.iter() {
        let entry = read.json;
        if entry.as_obj().is_none() || !wanted(entry) {
            continue;
        }
        let mut spellings: Vec<&str> = Vec::new();
        spellings.extend(entry.get("code").as_str());
        spellings.extend(entry.get("aliases").items().iter().filter_map(Json::as_str));
        for code in spellings {
            if lex::py_strip(code).is_empty() {
                continue;
            }
            let mut pieces: Vec<Piece> = Vec::new();
            for (place, word) in code
                .split(lex::py_isspace)
                .filter(|w| !w.is_empty())
                .enumerate()
            {
                if place > 0 {
                    pieces.push(Piece::Gap);
                }
                // `^([A-Za-z]*)(\d+(?:\.\d+)?)?$`
                let letters = word.bytes().take_while(u8::is_ascii_alphabetic).count();
                let number = &word[letters..];
                let numeric = match number.split_once('.') {
                    Some((whole, frac)) => all_digits(whole) && all_digits(frac),
                    None => all_digits(number),
                };
                if !number.is_empty() && !numeric {
                    pieces.push(Piece::Text(word.chars().collect()));
                    continue;
                }
                if letters > 0 {
                    pieces.push(Piece::Text(word[..letters].chars().collect()));
                }
                if !number.is_empty() {
                    pieces.push(Piece::Blanks);
                    pieces.push(Piece::Zeros);
                    pieces.push(Piece::Text(number.chars().collect()));
                }
            }
            parts.push(pieces);
        }
    }
    parts
}

fn spelled_in(parts: &[Vec<Piece>], text: &[char]) -> bool {
    (0..text.len()).any(|at| parts.iter().any(|pieces| piece_match(pieces, text, at)))
}

/// The addresses that move an axis: the profile's axes and its incremental words.
fn axis_letters(profile: &Json) -> HashSet<String> {
    let mut letters: HashSet<String> = profile
        .get("addresses")
        .get("axes")
        .items()
        .iter()
        .filter_map(Json::as_str)
        .map(upper)
        .collect();
    letters.extend(
        modal::incremental_axes(profile)
            .into_iter()
            .map(|(word, _)| word),
    );
    letters
}

/// Whether the line writes a word under an axis address (`X20.`, `Z=-5`, `W-2.`).
fn moves_axis(tokens: &[Token], axes: &HashSet<String>) -> bool {
    tokens.iter().any(|token| {
        token.kind == Kind::Word && axes.contains(&upper(token.address.as_deref().unwrap_or("")))
    })
}

/// Whether the line writes a position, with its value: a word of `addresses`, or a polar one
/// (`PR+10`, `PA+30`). The `Z` of `TOOL CALL 5 Z` is none.
fn writes_position(tokens: &[Token], addresses: &HashSet<String>) -> bool {
    tokens.iter().any(|token| {
        let address = upper(token.address.as_deref().unwrap_or(""));
        token.kind == Kind::Word
            && !token.value_text.as_deref().unwrap_or("").is_empty()
            && (addresses.contains(&address) || address == "PR" || address == "PA")
    })
}

/// Whether `code` is another definition under the keyword that defined `armed`
/// (`CYCL DEF 7` after `CYCL DEF 207`).
fn another_definition(code: &str, armed: &str) -> bool {
    // `re.sub(r"\s+\d+(?:\.\d+)?$", "", armed)`
    let chars: Vec<char> = armed.chars().collect();
    let digits_before = |mut end: usize| {
        while end > 0 && chars[end - 1].is_ascii_digit() {
            end -= 1;
        }
        end
    };
    let blanks_before = |mut end: usize| {
        while end > 0 && lex::py_isspace(chars[end - 1]) {
            end -= 1;
        }
        end
    };
    let last = digits_before(chars.len());
    if last == chars.len() {
        return false;
    }
    let mut cut = None;
    if last > 0 && chars[last - 1] == '.' {
        let whole = digits_before(last - 1);
        if whole < last - 1 && blanks_before(whole) < whole {
            cut = Some(blanks_before(whole));
        }
    }
    if cut.is_none() && blanks_before(last) < last {
        cut = Some(blanks_before(last));
    }
    let prefix: String = match cut {
        Some(cut) => chars[..cut].iter().collect(),
        None => return false,
    };
    if code.is_empty() {
        return false;
    }
    code == prefix || code.starts_with(&format!("{} ", prefix))
}
