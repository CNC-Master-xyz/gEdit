//! The speeds and the feeds the taps of a program run at.
//!
//! A tap's feed follows from its speed and its pitch, so a command that changes one of the two
//! cuts another thread. A tap that writes both in its own block is easy to see. This module finds
//! the words that stand somewhere else: the word in force when the tap runs, in the written order
//! and along every jump, loop and subprogram call of the program ([`crate::ways`]).
//!
//! What a tap takes when it writes no feed is a question of the control. Where the manuals settle
//! it the answer stands at [`feed_of`] with its page; where they do not, the feed in force is a
//! tap's feed too and the finding says that gEdit does not know.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;

use crate::block::{self, BlockFlags, BlockLine, BlockReader};
use crate::code_entry::{params_of, CodeEntries};
use crate::json::Json;
use crate::lex::{self, CompiledProfile, Kind, Token};
use crate::modal::{self, py_str, FeedModeTracker};
use crate::re::{Flags, Regex};
use crate::run::{self, Program};
use crate::spindles;
use crate::thread_words::{self, Unsettled};
use crate::ways::{Body, Way, Ways, WaysReader};

/// Klartext words that are a feed and name its unit.
pub const FEED_UNIT_ADDRESSES: [&str; 2] = ["FU", "FZ"];

/// The place of a word: its line in [`Program::lines`] and the start of its token.
pub type Place = (usize, usize);

/// A speed or a feed the program writes.
#[derive(Clone, Debug)]
pub struct Word {
    pub place: Place,
    /// The spindle the word drives, `None` for the master spindle the machine starts with.
    pub spindle: Option<String>,
    /// The word is a number: one a command may change.
    pub number: bool,
    /// A feed in a tool call (Klartext `TOOL CALL 5 Z S500 F625`).
    pub tool_call: bool,
}

/// What a command reads off a block.
#[derive(Debug, Default)]
pub struct Values {
    pub words: Vec<Word>,
    /// The master spindle while the block runs, `None` for the one the machine starts with.
    pub master: Option<String>,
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
}

/// Why a word stays as written.
#[derive(Clone, Debug)]
pub struct Mark {
    /// The tapping code, or for [`How::Jump`] the jump as written.
    pub code: String,
    /// The line of the tapping block, or of the jump.
    pub line: i64,
    pub how: How,
    /// The program gives several spindles a speed and does not say which one taps.
    pub spindles: bool,
    pub source: Source,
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
    /// The feeds a thread or a tap writes in its own block, with its code, where threads keep
    /// their words ([`thread_words::kept_by`]).
    pub own_leads: HashMap<Place, String>,
    /// The first `M` code beside an `S` that the code file does not know, as written: it may start
    /// a spindle ([`Unsettled::UnknownCode`]).
    pub unknown_code: Option<String>,
}

// -- which words a tap looks for --------------------------------------------------

/// The kinds of word a way back through the program looks for.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Wanted {
    /// The speed of the master spindle the machine starts with: the plain `S`.
    Master,
    /// A speed of the spindle with this number or letter. Where the program names no master
    /// spindle this one may be it, until a plain `S` gives the master a new speed.
    MaybeMaster(String),
    /// A speed of the spindle with this number or letter.
    Spindle(String),
    /// Every speed that may belong to this spindle, where the spindles share the word `S`: also one
    /// written without a code that starts a spindle, which ends nothing.
    MaySpin(&'static str),
    Feed,
    ToolCallFeed,
}

impl Wanted {
    /// `(is one, ends the way)` for a word.
    fn judge(&self, word: &Word) -> (bool, bool) {
        let named = |name: &str| {
            let own = word.spindle.as_ref();
            own.is_some_and(|own| modal::same_spindle(own, name))
        };
        match self {
            Wanted::Master => (word.spindle.is_none(), word.spindle.is_none()),
            Wanted::MaybeMaster(name) => (named(name), named(name) || word.spindle.is_none()),
            Wanted::Spindle(name) => (named(name), named(name)),
            Wanted::MaySpin(name) => {
                let own = word.spindle.as_deref();
                let other = own.is_some_and(|own| spindles::GROUPS.contains(&own) && own != *name);
                (!other, own == Some(name))
            }
            Wanted::Feed => (true, true),
            Wanted::ToolCallFeed => (word.tool_call, word.tool_call),
        }
    }
}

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

/// The word a tapping block takes from the blocks before it.
#[derive(Clone, Debug)]
enum Need {
    Nothing,
    /// A speed, with the master spindle the program names there and the spindles whose speed the
    /// block writes itself.
    Speed {
        turns: Option<Option<&'static str>>,
        master: Option<String>,
        own: Vec<Option<String>>,
    },
    /// Any speed: these spindles turn in the program and share the word `S`.
    AnySpeed(Vec<&'static str>),
    Feed,
    ToolCallFeed,
}

impl Need {
    /// The words to look for: the first list that finds one is the answer. `spindles` are the
    /// numbers and letters of the program's speed words.
    fn wanted(&self, spindles: &[String]) -> Vec<Vec<Wanted>> {
        let (turns, master, own) = match self {
            Need::Nothing => return Vec::new(),
            Need::Feed => return vec![vec![Wanted::Feed]],
            Need::ToolCallFeed => return vec![vec![Wanted::ToolCallFeed]],
            Need::AnySpeed(names) => {
                return vec![names.iter().map(|name| Wanted::MaySpin(name)).collect()]
            }
            Need::Speed { turns, master, own } => (turns, master, own),
        };
        let writes = |name: &str| {
            own.iter()
                .flatten()
                .any(|own| modal::same_spindle(own, name))
        };
        // The plain `S` drives the master spindle, whichever one that is. Without a `SETMS(n)` the
        // machine decides, so a speed written after it for a spindle with a number may be the
        // master's as well.
        let mut open = vec![Wanted::Master];
        let others = spindles.iter().filter(|name| !writes(name));
        open.extend(others.cloned().map(Wanted::MaybeMaster));
        let named = master.as_deref().or(turns.flatten());
        match named {
            Some(name) if writes(name) => Vec::new(),
            Some(name) => vec![vec![Wanted::Spindle(name.to_string())], open],
            None if own.contains(&None) => Vec::new(),
            None if turns.is_some() => vec![vec![Wanted::Master], open],
            None => vec![open],
        }
    }
}

/// A tapping block and the word it needs.
struct Tap {
    node: usize,
    mark: Mark,
    need: Need,
}

// -- the way back -------------------------------------------------------------------

/// Goes back through the program from a block to the words in force there.
struct Search<'r> {
    ways: &'r Ways,
    /// The words of the blocks that write any, and whether the block may be left out.
    words: &'r HashMap<usize, (Vec<Word>, bool)>,
    seen: HashMap<Wanted, Vec<bool>>,
    bodies: HashSet<(Wanted, usize, Vec<usize>)>,
    count: usize,
}

impl Search<'_> {
    /// Takes the words of `node` that are wanted, the last one first; whether the way ends here.
    fn take(&self, wanted: &Wanted, node: usize, out: &mut Vec<Word>) -> bool {
        let Some((words, optional)) = self.words.get(&node) else {
            return false;
        };
        for word in words.iter().rev() {
            let (one, end) = wanted.judge(word);
            if one {
                out.push(word.clone());
            }
            if end {
                return !optional;
            }
        }
        false
    }

    /// The words in force behind the ways `from` that no search before this one has found.
    fn back(&mut self, wanted: &Wanted, from: Vec<Way>) -> Vec<Word> {
        let mut out = Vec::new();
        let mut open = from;
        while let Some(way) = open.pop() {
            if way.after {
                for body in self.ways.calls(way.node) {
                    self.behind_call(wanted, body, &mut out);
                }
            }
            let count = self.count;
            let seen = self.seen.entry(wanted.clone());
            let seen = seen.or_insert_with(|| vec![false; count]);
            if std::mem::replace(&mut seen[way.node], true) {
                continue;
            }
            if !self.take(wanted, way.node, &mut out) {
                open.extend(self.ways.before(way.node));
            }
        }
        out
    }

    /// The words a called program leaves in force when it comes back.
    fn behind_call(&mut self, wanted: &Wanted, body: &Body, out: &mut Vec<Word>) {
        let key = (wanted.clone(), body.start, body.ends.clone());
        if !self.bodies.insert(key) {
            return;
        }
        let mut seen: HashSet<usize> = HashSet::new();
        let mut open = body.ends.clone();
        let last = body.ends.iter().copied().max().unwrap_or(body.start);
        while let Some(node) = open.pop() {
            if !seen.insert(node) || self.take(wanted, node, out) {
                continue;
            }
            for way in self.ways.before(node) {
                // A repeat inside the program comes back to a block of it; what called the
                // program, or stands above it, is found by the search for the call.
                let inside = (body.start..=last).contains(&way.node);
                if !inside && (way.call || node == body.start) {
                    continue;
                }
                if way.after {
                    for inner in self.ways.calls(way.node) {
                        self.behind_call(wanted, inner, out);
                    }
                }
                open.push(way.node);
            }
        }
    }
}

/// Marks the words the taps of a program run at.
struct Finder<'r> {
    search: Search<'r>,
    spindles: &'r [String],
    /// The kinds of word a search has found, whichever tap asked first.
    hits: HashSet<Wanted>,
}

impl<'r> Finder<'r> {
    fn new(
        ways: &'r Ways,
        words: &'r HashMap<usize, (Vec<Word>, bool)>,
        spindles: &'r [String],
        count: usize,
    ) -> Finder<'r> {
        Finder {
            search: Search {
                ways,
                words,
                seen: HashMap::new(),
                bodies: HashSet::new(),
                count,
            },
            spindles,
            hits: HashSet::new(),
        }
    }

    /// Marks what is in force behind the ways `from` for a tap that needs `need`.
    fn look(&mut self, need: &Need, mark: &Mark, from: &[Way], marks: &mut HashMap<Place, Mark>) {
        for wanted in need.wanted(self.spindles) {
            let mut words: Vec<Word> = Vec::new();
            let mut hit = false;
            for one in wanted {
                let new = self.search.back(&one, from.to_vec());
                if !new.is_empty() {
                    self.hits.insert(one.clone());
                }
                hit = hit || self.hits.contains(&one);
                words.extend(new);
            }
            let first = words.first().map(|word| word.spindle.clone());
            let several = |word: &Word| first.as_ref() != Some(&word.spindle);
            let several = words.iter().any(several);
            for word in words.iter().filter(|word| word.number) {
                let mark = marks.entry(word.place).or_insert_with(|| mark.clone());
                mark.spindles = mark.spindles || several;
            }
            if hit {
                return;
            }
        }
    }
}

// -- the taps -------------------------------------------------------------------------

/// Whether the line asks a cycle for the feed of the tool call: `Q206=AUTO`, `Q206=FAUTO`.
fn asks_for_tool_feed(tokens: &[Token]) -> bool {
    tokens.iter().any(|token| {
        matches!(token.kind, Kind::Word | Kind::Unknown | Kind::Keyword)
            && ["AUTO", "FAUTO"].contains(&upper(lex::py_strip(&token.text)).as_str())
    })
}

/// Finds the words of `reader` that the taps of the program run at. The whole program is read: a
/// tap below a selection runs at a word in it.
pub fn find<'a>(
    program: &Program,
    cp: &CompiledProfile,
    codes: &Rc<CodeEntries<'a>>,
    reader: &mut dyn Reader<'a>,
) -> Taps {
    let mut taps = Taps::default();
    let all = &program.lines;
    // A tap is written with its code, so a program whose text names none cannot have one.
    let written = tapping_spelling(codes);
    let may_tap = !written.is_empty() && {
        let joined: Vec<char> = all.join("\n").chars().collect();
        spelled_in(&written, &joined)
    };
    // Mazak series T: its threads keep their words the way a tap does.
    let threads = thread_words::kept_by(codes);
    if !may_tap && !threads && program.iso.is_none() {
        return taps;
    }
    let mut tracker = FeedModeTracker::with_entries(Rc::clone(codes));
    block::power_on_state(&mut tracker, cp);
    let calls: Vec<&Regex> = cp
        .patterns
        .outline
        .iter()
        .filter(|(kind, _)| kind.as_str() == Some("subprogram-call"))
        .map(|(_, regex)| regex)
        .collect();
    let axes = axis_letters(&cp.profile);
    let mut positions = axes.clone();
    if run::positions_unread(&cp.profile) {
        // Heidenhain DIN/ISO writes a polar position with these; whether they are one here is
        // not known, and a tap under `M89` runs at it.
        positions.extend(["R", "H"].map(str::to_string));
    }
    // The line of a tapping cycle a keyword (`CYCL DEF 207`) or a word that only defines (`G207`)
    // has defined, its code, and whether it asks for the feed of the tool call, until another
    // cycle is defined.
    let mut armed: Option<(String, bool)> = None;
    // Whether a modal call (`M89`) runs the armed cycle at every position that follows.
    let mut at_positions = false;
    // The code while a modal call of a tapping call repeats.
    let mut repeat: Option<String> = None;

    let mut found: Vec<Tap> = Vec::new();
    let mut words: HashMap<usize, (Vec<Word>, bool)> = HashMap::new();
    let mut ways = WaysReader::new(cp);
    // The line of every block.
    let mut lines: Vec<usize> = Vec::new();
    let mut master = None;
    let part_start = part_start_of(&cp.profile).filter(|_| threads);
    // The blocks that start the part of a turret, and the spindles the program starts.
    let mut parts: Vec<usize> = Vec::new();
    let mut turning: BTreeSet<&'static str> = BTreeSet::new();
    // The spindle a block starts, where it starts exactly one.
    let mut starting: HashMap<usize, &'static str> = HashMap::new();
    // The block above writes an `S` and starts no spindle with it.
    let mut open_speed = false;

    let mut blocks = BlockReader::new(cp, None);
    let mut walk = blocks.blocks(all, 0);
    while let Some(mut block) = walk.next_block() {
        let node = lines.len();
        lines.push(block[0].index);
        let mut flags = BlockFlags::new(&tracker);
        let repeating = repeat.clone();
        let mut runs = false;
        // Whether the block writes a tapping code or moves an axis.
        let mut acts = false;
        let mut moves = false;
        let mut position = false;
        // A skipped block, or a word behind an `IF`: the value before may stay in force.
        let mut optional = false;
        let at_position = at_positions;
        // The block defines the armed cycle: its parameters may stand on lines of their own.
        let mut defines = false;
        for line in block.iter_mut() {
            block::read_line(&mut tracker, line, true, true);
            flags.add(&tracker, line);
            for (entry, kind) in &line.written {
                let code = entry.get("code").as_str().unwrap_or("");
                let cycle = codes.of(entry).sets.text("cycle");
                if matches!(cycle, Some("start") | Some("define")) {
                    let defined = (*kind == Kind::Keyword || cycle == Some("define"))
                        && !codes.of(entry).modal
                        && codes.of(entry).tapping;
                    armed = defined.then(|| (code.to_string(), false));
                    defines = defined;
                    at_positions = false;
                } else if entry.get("group").as_str() == Some("cycle") {
                    // Another definition under the keyword that defined the armed cycle is
                    // active on definition: it calls nothing.
                    if let Some((armed_code, _)) = &armed {
                        if *kind == Kind::Keyword && another_definition(code, armed_code) {
                            continue;
                        }
                    }
                    // A cycle word that calls nothing: `G62` sets a tolerance, `G420` measures.
                    if *kind == Kind::Word && cycle.is_none() {
                        continue;
                    }
                    runs = true;
                    match cycle {
                        Some("call-modal") => at_positions = true,
                        Some("call") => at_positions = false,
                        _ => {}
                    }
                }
            }
            if let Some((_, automatic)) = armed.as_mut().filter(|_| defines) {
                *automatic = *automatic || asks_for_tool_feed(&line.tokens);
            }
            let keywords = line.written.iter().any(|(entry, kind)| {
                *kind == Kind::Keyword
                    && codes.of(entry).sets.text("cycle") == Some("call-modal-next")
            });
            if keywords {
                // A new modal call replaces the one before it, whether it taps or not.
                repeat = line
                    .written
                    .iter()
                    .find(|(_, kind)| *kind == Kind::Call)
                    .filter(|(call, _)| codes.of(call).tapping)
                    .map(|(call, _)| match call.get("code") {
                        Json::Null | Json::Bool(false) => String::new(),
                        other => py_str(other),
                    });
            }
            // What a called program or program part does is not followed here: it may run the
            // armed cycle, and a position in it is a hole of the cycle in force.
            if (armed.is_some() && !runs || flags.tapping && !acts) && !calls.is_empty() {
                let text: Vec<char> = all[line.index].chars().collect();
                let masked: Vec<char> = lex::mask_chars(&text, cp).chars().collect();
                if calls.iter().any(|call| call.search(&masked).is_some()) {
                    runs = runs || armed.is_some();
                    acts = acts || flags.tapping;
                }
            }
            position = position || writes_position(&line.tokens, &positions);
            moves = moves || moves_axis(&line.tokens, &axes);
            acts =
                acts || moves
                    || line.written.iter().any(|(entry, _)| {
                        codes.of(entry).tapping || codes.of(entry).tapping_elsewhere
                    });
            optional = optional
                || line.tokens.iter().any(|token| {
                    token.kind == Kind::Skip
                        || (token.kind == Kind::Keyword
                            && token.address.as_deref().map(upper).as_deref() == Some("IF"))
                });
        }
        ways.add(&block);

        runs = runs || (at_position && at_positions && position && flags.data_code.is_none());

        let mut code: Option<String> = if acts {
            flags.tapping_code.clone()
        } else {
            None
        };
        if code.is_none() && acts {
            if let Some(ambiguous_code) = &flags.ambiguous_code {
                // A code that is a tap on the other kind of machine (`tappingElsewhere`).
                if tracker
                    .entry(ambiguous_code)
                    .is_some_and(|entry| codes.of(entry).tapping_elsewhere)
                {
                    code = Some(ambiguous_code.clone());
                }
            }
        }
        let mut automatic = false;
        if code.is_none() && runs {
            if let Some((armed_code, asks)) = &armed {
                code = Some(armed_code.clone());
                automatic = *asks;
            }
        }
        let mut repeated = false;
        if code.is_none() {
            repeated = repeating.is_some();
            code = repeating;
        }

        let mut thread = false;
        if threads && code.is_none() {
            code = thread_words::code_in(&flags, codes, moves);
            thread = code.is_some();
        }

        if threads {
            let written: Vec<&Json> = flags.written.iter().map(|(entry, _)| *entry).collect();
            let started = spindles::started(codes, &written);
            let unknown = unknown_m_code(&block, &flags, &tracker);
            let speed = writes_speed(&block, &flags);
            // `S200 M304`, or `S200` and `M304` in the next block.
            let beside = unknown.filter(|_| speed || open_speed);
            open_speed = speed && started.is_empty();
            if let (Some(one), 1, None) = (started.first(), started.len(), &beside) {
                starting.insert(node, one);
            }
            taps.unknown_code = taps.unknown_code.take().or(beside);
            turning.extend(started);
            let starts_part = part_start.as_ref().is_some_and(|start| {
                block.iter().any(|line| {
                    let text: Vec<char> = all[line.index].chars().collect();
                    let masked: Vec<char> = lex::mask_chars(&text, cp).chars().collect();
                    start.search(&masked).is_some()
                })
            });
            if starts_part {
                parts.push(node);
            }
        }

        let read = reader.read(&block, &flags, &tracker, program);
        master.clone_from(&read.master);
        if let Some(code) = code {
            taps.blocks.extend(block.iter().map(|line| line.index));
            let own = &read.words;
            if threads && reader.feeds() && acts {
                let places = own.iter().map(|word| word.place);
                taps.own_leads
                    .extend(places.map(|place| (place, code.clone())));
                for line in block.iter().filter(|_| code == "G34") {
                    // The change of the lead belongs to the thread too.
                    let is_change = |token: &&Token| {
                        token.kind == Kind::Word
                            && token.address.as_deref().map(upper).as_deref() == Some("K")
                    };
                    let places = line.tokens.iter().filter(is_change);
                    let places = places.map(|token| (line.index, token.start));
                    taps.own_leads
                        .extend(places.map(|place| (place, code.clone())));
                }
            }
            let mut mark = Mark {
                code,
                line: program.number(block[0].index),
                how: How::InForce,
                spindles: false,
                source: Source::Modal,
            };
            let mut mark_own = false;
            let mut need = Need::Nothing;
            if thread && reader.feeds() {
                let addresses: Vec<String> = block
                    .iter()
                    .flat_map(|line| &line.tokens)
                    .filter(|token| token.kind == Kind::Word)
                    .map(|token| upper(token.address.as_deref().unwrap_or("")))
                    .collect();
                mark.source = Source::Unsure;
                let lead = thread_words::writes_lead(tracker.entry(&mark.code), &addresses);
                if moves && own.is_empty() && !lead {
                    need = Need::Feed;
                }
            } else if reader.feeds() {
                // `M29 S500` above a `G84` is a tapping code without a feed: the cycle's counts.
                let cycle = flags.written.iter().map(|(entry, _)| *entry);
                let active = flags.active_cycle.as_deref();
                let entry = cycle
                    .chain(active.and_then(|cycle| tracker.entry(cycle)))
                    .find(|entry| codes.of(entry).tapping && codes.of(entry).pitch_feed)
                    .or_else(|| tracker.entry(&mark.code));
                let source = entry.and_then(|e| feed_of(e, codes, &cp.profile, automatic));
                if let Some(entry) = entry.filter(|_| !automatic) {
                    mark.code = py_str(entry.get("code"));
                }
                // The first block of a peck cycle (`G74 R1.`) writes no feed and drills nothing.
                let source = source.filter(|s| *s != Source::Elsewhere || moves);
                if let Some(source) = source {
                    mark.source = source;
                    // The feed of a block that runs a cycle written as a call is no word of the
                    // cycle, but the feed in force.
                    // A cycle that asks for the feed of the tool call takes neither.
                    mark_own =
                        source != Source::ToolCall && (repeated || starts_like_a_name(&mark.code));
                    if source == Source::ToolCall {
                        need = Need::ToolCallFeed;
                    } else if own.is_empty() {
                        need = Need::Feed;
                    }
                }
            } else {
                mark_own = true;
                need = Need::Speed {
                    turns: spindle_of(&mark.code),
                    master: read.master.clone(),
                    own: own.iter().map(|word| word.spindle.clone()).collect(),
                };
            }
            if mark_own {
                let mark = Mark {
                    how: How::Block,
                    ..mark.clone()
                };
                for word in own.iter().filter(|word| word.number) {
                    taps.marks.entry(word.place).or_insert_with(|| mark.clone());
                }
            }
            found.push(Tap { node, mark, need });
        }
        if !read.words.is_empty() {
            words.insert(node, (read.words, optional));
        }
    }

    // The spindles with a number or a letter of their own.
    let mut spindles: Vec<String> = Vec::new();
    for word in words.values().flat_map(|(words, _)| words) {
        if let Some(name) = word
            .spindle
            .as_ref()
            .filter(|name| !spindles.contains(name))
        {
            spindles.push(name.clone());
        }
    }
    spindles.sort();
    let mut ways = ways.finish();
    ways.add_parts(&parts);
    let mut unsettled = None;
    if !reader.feeds() {
        if parts.len() > 1 {
            unsettled = Some(Unsettled::Parts);
        }
        if taps.unknown_code.is_some() {
            turning.insert(spindles::UNKNOWN);
        }
        if turning.len() > 1 || taps.unknown_code.is_some() {
            unsettled = Some(match taps.unknown_code {
                Some(_) => Unsettled::UnknownCode,
                None => Unsettled::Spindles,
            });
            for (node, name) in &starting {
                for word in words.get_mut(node).iter_mut().flat_map(|(words, _)| words) {
                    word.spindle.get_or_insert_with(|| name.to_string());
                }
            }
            let names: Vec<&'static str> = turning.into_iter().collect();
            for tap in found.iter_mut() {
                tap.need = Need::AnySpeed(names.clone());
            }
        }
    }
    if let Some(why) = unsettled {
        for tap in found.iter_mut() {
            tap.mark.how = How::Unsettled(why);
        }
    }
    let mut finder = Finder::new(&ways, &words, &spindles, lines.len());
    for tap in &found {
        finder.look(
            &tap.need,
            &tap.mark,
            &ways.before(tap.node),
            &mut taps.marks,
        );
    }
    if parts.len() > 1 && !reader.feeds() {
        mark_other_parts(&found, &words, &parts, &ways.programs, &mut taps.marks);
    }
    // A jump that does not say where it goes can go to every tap it reaches.
    for jump in &ways.unknown {
        let from = Way {
            node: jump.node,
            after: true,
            call: false,
        };
        for tap in found.iter().filter(|tap| jump.reach.contains(&tap.node)) {
            let mark = Mark {
                code: jump.text.clone(),
                line: program.number(lines[jump.node]),
                how: How::Jump,
                ..tap.mark.clone()
            };
            finder.look(&tap.need, &mark, &[from], &mut taps.marks);
        }
    }
    if program.iso.is_some() {
        // The part below is not read: a tap of it may run at what is in force where it starts.
        let need = if reader.feeds() {
            Need::Feed
        } else {
            Need::Speed {
                turns: None,
                master,
                own: Vec::new(),
            }
        };
        let mark = Mark {
            code: String::new(),
            line: 0,
            how: How::InForce,
            spindles: false,
            source: Source::Unsure,
        };
        let mut at_iso = HashMap::new();
        let mut finder = Finder::new(&ways, &words, &spindles, lines.len());
        finder.look(&need, &mark, &ways.before(lines.len()), &mut at_iso);
        taps.at_iso = at_iso.into_keys().collect();
    }
    taps
}

/// `program.partStart` as a pattern; one that cannot be read starts no part.
pub fn part_start_of(profile: &Json) -> Option<Regex> {
    let written = profile.get("program").get("partStart").as_str()?;
    let flags = Flags {
        ignore_case: true,
        ecma: true,
    };
    Regex::new(written, flags).ok()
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

/// Where a block stands in a file with a part for each turret.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Region {
    /// Above the first part of its program: for every part.
    Common,
    /// In the part that starts at this block.
    Part(usize),
    /// In a program without a part of its own. Which turret calls it is not read.
    Called,
}

/// Marks the speeds that stand in the part of the other turret, above the tap or below it. Both
/// turrets can work on one spindle, and then the part of one of them has the `S` for both.
fn mark_other_parts(
    taps: &[Tap],
    words: &HashMap<usize, (Vec<Word>, bool)>,
    parts: &[usize],
    programs: &[usize],
    marks: &mut HashMap<Place, Mark>,
) {
    let region_of = |node: usize| {
        let next = programs.partition_point(|start| *start <= node);
        let first = next.checked_sub(1).map_or(0, |at| programs[at]);
        let end = programs.get(next).copied().unwrap_or(usize::MAX);
        let above = parts.partition_point(|start| *start <= node);
        match above.checked_sub(1).map(|at| parts[at]) {
            Some(start) if start >= first => Region::Part(start),
            _ if parts.get(above).is_some_and(|start| *start < end) => Region::Common,
            _ => Region::Called,
        }
    };
    // Two regions with a tap are enough: a speed stands in another one than one of them.
    let mut first: Vec<(Region, &Tap)> = Vec::new();
    for tap in taps {
        let region = region_of(tap.node);
        if first.iter().all(|(known, _)| *known != region) {
            first.push((region, tap));
        }
        if first.len() == 2 {
            break;
        }
    }
    for (node, (words, _)) in words {
        let region = region_of(*node);
        // What stands above the parts is above the tap too: the way back finds it.
        if region == Region::Common {
            continue;
        }
        let other = |known: Region| known != region || region == Region::Called;
        let Some((_, tap)) = first.iter().find(|(known, _)| other(*known)) else {
            continue;
        };
        for word in words.iter().filter(|word| word.number) {
            let mark = || Mark {
                how: How::Unsettled(Unsettled::Parts),
                ..tap.mark.clone()
            };
            marks.entry(word.place).or_insert_with(mark);
        }
    }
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
                    spindle: None,
                    number: token.value.is_some(),
                    tool_call,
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

/// Every way the text could write a tapping code (`tapping_spelling`): a superset on
/// purpose. Empty when the database has no tapping code.
fn tapping_spelling(codes: &CodeEntries) -> Vec<Vec<Piece>> {
    let mut parts: Vec<Vec<Piece>> = Vec::new();
    for read in codes.iter() {
        let entry = read.json;
        if entry.as_obj().is_none() || (!read.tapping && !read.tapping_elsewhere) {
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
