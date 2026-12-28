//! What a program hands to a program of another file: the speeds and the feeds in force where it
//! calls one, and where it comes back to one with a tap that may still be on.
//!
//! gEdit cannot read that other program. A tap or a thread there that writes no `S` or no `F` of its
//! own takes the one in force, so a command that has changed it says so, once a run.

use std::collections::{HashMap, HashSet};

use crate::run::{quote, Findings};
use crate::tap_words::{Place, Word};
use crate::ways::{self, AfterMoves, Kin, Ways};

/// How a program of another file comes to run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leaves {
    /// The block calls it.
    Call,
    /// The block calls it at every move from there on (`G66`, `MCALL`).
    CallAfterMoves,
    /// A signal may start it at any time from there on (`M96 P9010`).
    Interrupt,
    /// The block comes back to it, and the modal tap of this line may still be on.
    Back(i64),
    /// No program of another file: the block starts data without an end code in a program that is
    /// called, so gEdit does not know what runs behind it. The text of the exit says it.
    Data,
}

/// A block where a program of another file takes over.
#[derive(Clone, Debug)]
pub struct Exit {
    pub node: usize,
    pub leaves: Leaves,
    /// The call or the return as it is written.
    pub text: String,
    /// What it calls is a cycle of the control the code data does not have (`CYCLE899`).
    pub cycle: bool,
}

/// The blocks where programs of other files take over, with what is in force there.
#[derive(Debug, Default)]
pub struct Outside {
    pub ways: Ways,
    pub words: HashMap<usize, Vec<Word>>,
    /// The line of every block, as the operator counts them.
    pub lines: Vec<i64>,
    pub exits: Vec<Exit>,
    /// The blocks that begin or end a call at every move, or end an interrupt program.
    pub standing: HashMap<usize, Standing>,
    /// The spindles that share the word `S` with others and surely stand still at an exit, by its
    /// block.
    pub still: HashMap<usize, Vec<String>>,
}

/// What a block does to the calls that run later than in their own block.
#[derive(Clone, Copy, Debug)]
pub struct Standing {
    /// `G66`, `G67`, `MCALL`.
    pub call: Option<AfterMoves>,
    /// `M97`.
    pub ends_interrupt: bool,
    /// The block may not run.
    pub optional: bool,
}

/// The bits of [`Outside::below`] for the number of calls that are on, none in the lowest one. The
/// calls and the interrupts themselves have the bits above.
const DEPTHS: u64 = 0b1_1111;
const NO_CALL: u64 = 1;
const FIRST_EXIT: usize = 5;
const LAST_EXIT: usize = 62;

/// The first of the blocks of one kind where a changed value is in force.
#[derive(Debug)]
pub struct Found {
    pub leaves: Leaves,
    pub text: String,
    pub cycle: bool,
    pub line: i64,
    /// The changed values in force there, in the order of the program; empty where there are too
    /// many ways to tell.
    pub values: Vec<Place>,
    /// How many more such blocks there are.
    pub more: usize,
}

/// What one word can end: a speed ends the one of the same spindle.
type Drives = (Vec<Option<String>>, bool);

fn drives(word: &Word) -> Drives {
    (word.spindles.clone(), word.tool_call)
}

/// How many facts one pass over the ways carries.
pub const FACTS: usize = 60;
/// How many ways [`Outside::values_at`] reads for all exits of a run. Beyond it every exit counts
/// that a changed value can come to by [`Ways::forward`].
const STEPS: usize = 2_000_000;

impl Outside {
    /// The place of every value.
    pub fn places(&self) -> impl Iterator<Item = Place> + '_ {
        self.words.values().flatten().map(|word| word.place)
    }

    /// The blocks where a value of `changed` is handed over: at most one for the calls, one for
    /// the unknown cycles of the control, one for the interrupts and one for the returns.
    pub fn find(&self, changed: &HashSet<Place>) -> Vec<Found> {
        if self.exits.is_empty() || changed.is_empty() {
            return Vec::new();
        }
        let mut kinds: Vec<Drives> = Vec::new();
        let mut nodes: Vec<&usize> = self.words.keys().collect();
        nodes.sort_unstable();
        for word in nodes.iter().flat_map(|node| &self.words[node]) {
            let own = drives(word);
            if !kinds.contains(&own) {
                kinds.push(own);
            }
        }
        let bit = |word: &Word| {
            let at = kinds.iter().position(|kind| *kind == drives(word));
            1u64 << at.unwrap_or(0).min(FACTS)
        };
        let through = |node: usize, before: u64| {
            let mut bits = before;
            for word in self.words.get(&node).into_iter().flatten() {
                if !word.optional {
                    bits &= !bit(word);
                }
                if changed.contains(&word.place) {
                    bits |= bit(word);
                }
            }
            bits
        };
        let before = self.ways.forward(0, &through);
        let below = self.below(&nodes, changed);
        let hands = |exit: &Exit| through(exit.node, before[exit.node]) & !ways::REACHED != 0;
        let mut steps = STEPS;
        let mut out: Vec<Found> = Vec::new();
        for exit in &self.exits {
            // The pass over the ways does not tell the calls of a program apart: `None` for no value.
            let handed = match hands(exit) {
                true => self.values_at(exit, &kinds, changed, &mut steps),
                false => None,
            };
            // A value written below the block counts as well while the call is on.
            let written = below.get(&exit.node).map(|place| vec![*place]);
            let Some(values) = handed.or(written) else {
                continue;
            };
            let known = out.iter_mut().find(|found| {
                let kind = |leaves: Leaves| match leaves {
                    Leaves::Call | Leaves::CallAfterMoves => 0,
                    Leaves::Interrupt => 1,
                    Leaves::Back(_) => 2,
                    Leaves::Data => 3,
                };
                kind(found.leaves) == kind(exit.leaves) && found.cycle == exit.cycle
            });
            match known {
                Some(found) => found.more += 1,
                None => out.push(Found {
                    leaves: exit.leaves,
                    text: exit.text.clone(),
                    cycle: exit.cycle,
                    line: self.lines[exit.node],
                    values,
                    more: 0,
                }),
            }
        }
        out
    }

    /// For each block that has a program run later (`G66 P9010`, `M96 P9010`): the first changed value
    /// that is written while it still can. `G67` and `M97` end it.
    fn below(&self, nodes: &[&usize], changed: &HashSet<Place>) -> HashMap<usize, Place> {
        let later =
            |exit: &&Exit| matches!(exit.leaves, Leaves::CallAfterMoves | Leaves::Interrupt);
        let exits: Vec<&Exit> = self.exits.iter().filter(later).collect();
        if exits.is_empty() {
            return HashMap::new();
        }
        let bit = |at: usize| 1u64 << (at + FIRST_EXIT).min(LAST_EXIT);
        let mut own: HashMap<usize, u64> = HashMap::new();
        let (mut calls, mut interrupts) = (0u64, 0u64);
        for (at, exit) in exits.iter().enumerate() {
            *own.entry(exit.node).or_default() |= bit(at);
            match exit.leaves {
                Leaves::Interrupt => interrupts |= bit(at),
                _ => calls |= bit(at),
            }
        }
        // A bit that both kinds share ends with neither.
        let (calls, interrupts) = (calls & !interrupts, interrupts & !calls);
        let through = |node: usize, before: u64| {
            let mut bits = before;
            if let Some(standing) = self.standing.get(&node) {
                let depth = bits & DEPTHS;
                let after = match standing.call {
                    None => depth,
                    Some(AfterMoves::On(true)) => {
                        bits &= !calls;
                        NO_CALL << 1
                    }
                    Some(AfterMoves::On(false)) => (depth << 1 | depth & !(DEPTHS >> 1)) & DEPTHS,
                    Some(AfterMoves::Off) => depth >> 1 | depth & NO_CALL,
                };
                if after == NO_CALL {
                    bits &= !calls;
                }
                if standing.ends_interrupt {
                    bits &= !interrupts;
                }
                bits = bits & !DEPTHS | after;
                if standing.optional {
                    bits |= before;
                }
            }
            bits | own.get(&node).copied().unwrap_or(0)
        };
        let before = self.ways.forward(NO_CALL, &through);
        let mut out = HashMap::new();
        for node in nodes {
            let words = self.words[*node].iter().map(|word| word.place);
            let Some(place) = words.clone().find(|place| changed.contains(place)) else {
                continue;
            };
            let on = through(**node, before[**node]);
            for (at, exit) in exits.iter().enumerate() {
                if on & bit(at) != 0 {
                    out.entry(exit.node).or_insert(place);
                }
            }
        }
        out
    }

    /// The changed values that can be in force at the block, in the order of the program: goes back
    /// from it, and out of a called program only to the block that called it. `None` where there is
    /// none, an empty list where `steps` do not reach.
    fn values_at(
        &self,
        exit: &Exit,
        kinds: &[Drives],
        changed: &HashSet<Place>,
        steps: &mut usize,
    ) -> Option<Vec<Place>> {
        let still = self.still.get(&exit.node).map_or(&[][..], Vec::as_slice);
        let mut found: Vec<Place> = Vec::new();
        for kind in kinds {
            // Of a spindle that stands still only the last `S` written counts: every later one
            // takes its place.
            let stands = |name: &Option<String>| name.as_ref().is_some_and(|n| still.contains(n));
            let last = !kind.0.is_empty() && kind.0.iter().all(stands);
            let mut walk = Back {
                outside: self,
                kind,
                last,
                changed,
                frames: vec![Asked::default()],
                of_body: HashMap::new(),
                seen: HashSet::new(),
                open: vec![(0, exit.node)],
                found: &mut found,
            };
            if !walk.go(steps) {
                return Some(Vec::new());
            }
        }
        found.sort_unstable();
        found.dedup();
        (!found.is_empty()).then_some(found)
    }
}

/// A called program on the way back, and the blocks that asked for what holds at its end.
#[derive(Default)]
struct Asked {
    body: Option<usize>,
    askers: Vec<(usize, usize)>,
    /// A way leads through it that writes no value.
    through: bool,
}

/// The way back from an exit for the values of one kind.
struct Back<'b> {
    outside: &'b Outside,
    kind: &'b Drives,
    last: bool,
    changed: &'b HashSet<Place>,
    /// The first one is the text with the exit, which can have been called from everywhere.
    frames: Vec<Asked>,
    of_body: HashMap<usize, usize>,
    seen: HashSet<(usize, usize)>,
    /// The blocks to read: what holds behind them is asked.
    open: Vec<(usize, usize)>,
    found: &'b mut Vec<Place>,
}

impl Back<'_> {
    /// Reads every way to its end; `false` when `steps` run out.
    fn go(&mut self, steps: &mut usize) -> bool {
        while let Some((frame, node)) = self.open.pop() {
            if *steps == 0 {
                return false;
            }
            *steps -= 1;
            if self.seen.insert((frame, node)) && !self.ends(node) {
                let read = self.back(frame, node);
                *steps = steps.saturating_sub(read);
            }
        }
        true
    }

    /// Takes the values the block writes, and says whether they end the ones above it.
    fn ends(&mut self, node: usize) -> bool {
        let words = self.outside.words.get(&node).map_or(&[][..], Vec::as_slice);
        for word in words.iter().rev() {
            let own = drives(word) == *self.kind;
            if own && self.changed.contains(&word.place) {
                self.found.push(word.place);
            }
            if (own || self.last) && !word.optional {
                return true;
            }
        }
        false
    }

    /// Goes on to the blocks before this one; the answer is how many ways lead here.
    fn back(&mut self, frame: usize, node: usize) -> usize {
        let ways = &self.outside.ways;
        let body = self.frames[frame].body;
        let first = body.is_some_and(|body| ways.body(body).start == node);
        if first && !std::mem::replace(&mut self.frames[frame].through, true) {
            self.open.extend(self.frames[frame].askers.iter().copied());
        }
        let before: Vec<ways::Way> = match first {
            true => ways.again(node).collect(),
            false => ways.before(node).collect(),
        };
        let count = before.len();
        for way in before {
            match way.kin {
                // The blocks that asked for the program go on by themselves.
                Kin::Call if frame != 0 => {}
                Kin::Call => self.open.push((frame, way.node)),
                Kin::Step => {
                    if ways.passes(way.node) {
                        self.open.push((frame, way.node));
                    }
                    for body in ways.bodies(way.node) {
                        self.ask(*body, (frame, way.node));
                    }
                }
                Kin::Through(body) => self.ask(body, (frame, way.node)),
            }
        }
        count
    }

    /// Goes back through a called program from its ends.
    fn ask(&mut self, body: usize, asker: (usize, usize)) {
        if let Some(asked) = self.of_body.get(&body) {
            let asked = &mut self.frames[*asked];
            asked.askers.push(asker);
            if asked.through {
                self.open.push(asker);
            }
            return;
        }
        let frame = self.frames.len();
        self.of_body.insert(body, frame);
        self.frames.push(Asked {
            body: Some(body),
            askers: vec![asker],
            through: false,
        });
        let ends = self.outside.ways.body(body).ends.iter();
        self.open.extend(ends.map(|end| (frame, *end)));
    }
}

/// The words a command has changed: the place of each, and the word as it was written with its line.
pub type Changed = HashMap<Place, (String, i64)>;

/// What a command calls the values it changes.
#[derive(Clone, Copy, Debug)]
pub struct Named {
    /// The letter of the word.
    pub word: &'static str,
    /// `speed` or `feed`.
    pub what: &'static str,
    /// `scaled` or `changed`.
    pub done: &'static str,
}

/// Names the blocks where a changed value is handed to a program of another file, one finding for
/// each kind of block.
pub fn report(outside: &Outside, changed: &Changed, named: Named, findings: &mut Findings) {
    for (line, text) in texts(outside, changed, named) {
        findings.add_kept(line, "warning", text);
    }
}

/// What [`report`] says, with the line of each finding.
pub fn texts(outside: &Outside, changed: &Changed, named: Named) -> Vec<(i64, String)> {
    let places: HashSet<Place> = changed.keys().copied().collect();
    let found = outside.find(&places).into_iter();
    found
        .map(|found| (found.line, text(&found, changed, named)))
        .collect()
}

fn text(found: &Found, changed: &Changed, named: Named) -> String {
    let Named { word, what, done } = named;
    let values: Vec<String> = found
        .values
        .iter()
        .filter_map(|place| changed.get(place))
        .map(|(word, line)| format!("{} (line {line})", quote(word)))
        .collect();
    let values = match values.as_slice() {
        [] => format!("The {what} in force there was {done}"),
        [one] => format!("{one} was {done} and is in force there"),
        [one, two] => format!("{one} and {two} were {done} and can be in force there"),
        [first, rest @ ..] => format!(
            "{first} and {} more {what}s were {done} and can be in force there",
            rest.len()
        ),
    };
    let runs = format!(
        "a tap or a thread that writes no {word} of its own runs at the new {what}: check it by hand."
    );
    let call = quote(&found.text);
    let more = |one: &str| match found.more {
        0 => String::new(),
        1 => format!(" The same holds for 1 more {one}."),
        more => format!(" The same holds for {more} more {one}s."),
    };
    match found.leaves {
        Leaves::Call | Leaves::CallAfterMoves if found.cycle => format!(
            "gEdit does not know what the cycle {call} does. {values}. If the cycle taps or cuts a \
             thread and has no {word} of its own, it runs at the new {what}: check it by hand.{}",
            more("cycle")
        ),
        Leaves::Call | Leaves::CallAfterMoves => format!(
            "{call} calls a program or a part that is not in this file. {values}. In what it \
             calls, {runs}{}",
            more("call")
        ),
        Leaves::Interrupt => format!(
            "{call} names a program that a signal can start at any time from here on, and a {what} \
             that can be in force then was {done}. In that program, {runs}{}",
            more("line")
        ),
        Leaves::Back(line) => format!(
            "The program can come back here to one of another file with the tapping code of line \
             {line} still on. {values}: a tap at the next position there runs at the new {what}. \
             Check it by hand.{}",
            more("return")
        ),
        Leaves::Data => format!(
            "T{}, so gEdit cannot see what the program does behind it. {values}. Behind it, {runs}{}",
            &found.text[1..],
            more("line")
        ),
    }
}
