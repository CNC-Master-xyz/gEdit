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

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::block::{self, BlockFlags, BlockLine, BlockReader};
use crate::code_entry::{params_of, CodeEntries};
use crate::json::Json;
use crate::lex::{self, CompiledProfile, Kind, Token};
use crate::modal::{self, py_str, FeedModeTracker};
use crate::re::Regex;
use crate::run::{self, Program};
use crate::tap_search::{self, Effect, Pass, Search, Slot, Tap, Wanted, SLOTS};
use crate::ways::{self, WaysReader};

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
    // A tap is written with its code, so a program whose text names none cannot have one.
    let written = tapping_spelling(codes);
    let may_tap = !written.is_empty() && {
        let joined: Vec<char> = all.join("\n").chars().collect();
        spelled_in(&written, &joined)
    };
    if !may_tap && program.iso.is_none() {
        return out;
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
    let feeds = reader.feeds();
    let reading = Reading::new(codes);

    let mut taps: Vec<Tap> = Vec::new();
    let mut effects: [HashMap<usize, Vec<Effect>>; SLOTS.len()] = Default::default();
    // The blocks that run what is in force in each slot.
    let mut runs: [Vec<usize>; SLOTS.len()] = Default::default();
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
    // The line of every block.
    let mut lines: Vec<usize> = Vec::new();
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
        // From which line and character on a word may not run.
        let mut optional: Option<(usize, usize)> = None;
        // The tap the block defines and the ones it runs alone.
        let mut own: Vec<usize> = Vec::new();
        let mut defines: Option<usize> = None;
        for line in block.iter_mut() {
            block::read_line(&mut tracker, line, true, true);
            flags.add(&tracker, line);
            if optional.is_none() {
                let from = ways::may_not_run_from(&line.tokens);
                optional = from.map(|from| (line.index, from));
            }
            let conditional = optional.is_some();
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
                            at_positions.insert(node, (true, conditional));
                        }
                        Some("call") => {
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
                call_line = calls.iter().any(|call| call.search(&masked).is_some());
            }
            let header = ways::heads_a_program(line.tokens.iter());
            position = position || writes_position(&line.tokens, &positions);
            moves = moves || moves_axis(&line.tokens, &axes);
            names = names || !header && line.tokens.iter().any(|token| token.kind == Kind::Call);
        }
        ways.add(&block, codes, moves || position || names && own.is_empty());

        // What the block's own taps take as their feed.
        if feeds {
            for tap in &own {
                let tap = &mut taps[*tap];
                let automatic = tap.source == Some(Source::ToolCall);
                let entry = tracker.entry(&tap.code);
                tap.source = entry.and_then(|e| feed_of(e, codes, &cp.profile, automatic));
                // The first block of a peck cycle (`G74 R1.`) writes no feed and drills nothing.
                if tap.source == Some(Source::Elsewhere) && !moves {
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
        if call_line {
            calling.push(node);
        }
        let repeats = effects[Slot::Repeat as usize].contains_key(&node);
        if !repeats && !only_sets(&block) {
            runs[Slot::Repeat as usize].push(node);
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
            word.optional = optional.is_some_and(|from| word.place >= from);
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

    let ways = ways.finish(program.iso.is_some());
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
    let holds = |slot: Slot, node: usize| held[node] & (1 << slot as usize) != 0;
    for node in &holes {
        if held[*node] & AT_POSITIONS != 0 && at_positions.get(node).is_none_or(|(on, _)| *on) {
            runs[Slot::Defined as usize].push(*node);
        }
    }
    for node in &calling {
        if ways.bodies(*node).is_empty() || ways.open(*node) {
            for slot in [Slot::Defined, Slot::Modal, Slot::Mode] {
                runs[slot as usize].push(*node);
            }
        }
    }
    for node in ways.returns() {
        // The program that called this one may run the cycle it defines or repeats.
        if held[*node] & ways::REACHED != 0 {
            runs[Slot::Defined as usize].push(*node);
            runs[Slot::Repeat as usize].push(*node);
        }
    }
    for (slot, runs) in SLOTS.iter().zip(&mut runs) {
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

    for node in runs.iter().flatten() {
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
            at: &everywhere,
            master: None,
            taps: &modal,
        });
        let called = |tap: &Tap| tap.source == Some(Source::ToolCall);
        search.run(&Pass {
            wanted: Wanted::ToolCallFeed,
            runs: &runs,
            alone: &alone,
            at: &everywhere,
            master: None,
            taps: &called,
        });
    } else {
        let at = |node: usize| masters.of(held[node]);
        // The plain `S` drives the master spindle, whichever one that is. Without a `SETMS(n)`
        // the machine decides, so a speed written after it for a spindle with a number may be the
        // master's as well.
        let first = |node: usize| at(node).contains(&None);
        let free = |tap: &Tap| tap.turns.is_none();
        for wanted in &open {
            search.run(&Pass {
                wanted: wanted.clone(),
                runs: &runs,
                alone: &alone,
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
            let wanted = Wanted::Spindle(name.clone());
            // A way without a speed for this spindle: it may be the one the machine starts with.
            if search
                .run(&Pass {
                    wanted,
                    runs: &runs,
                    alone: &alone,
                    at: &own,
                    master,
                    taps: &free,
                })
                .unset
            {
                search.run(&Pass {
                    wanted: Wanted::Master,
                    runs: &runs,
                    alone: &alone,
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
        let mark = out.marks.entry(place).or_insert_with(|| Mark {
            code: hit
                .jump
                .map_or(tap.code.clone(), |jump| ways.text(jump).to_string()),
            line: hit
                .jump
                .or(hit.runs)
                .map_or(tap.line, |node| program.number(lines[node])),
            how: match hit.jump {
                Some(_) => How::Jump,
                None if hit.own => How::Block,
                None => How::InForce,
            },
            sure: hit.sure,
            spindles: false,
            source: tap.source.unwrap_or(Source::Modal),
        });
        mark.spindles = mark.spindles || (several && !known);
    }
    out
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
