//! Check Program and the ways of a program: which findings a run can come to.
//!
//! The checks read the program from top to bottom. A finding that rests on something further up (the
//! `M5` in front of a cut, the `G41` in front of a `G28`) also says what it rests on ([`Gate`]).
//! Here the program is read along its jumps, loops and calls ([`Ways`]), and a finding stays only
//! where what it rests on reaches it. Where another cause of the same state does, it names that one. Behind a call of a program that is not in the text the spindle,
//! the tool offset, the cycle and the speed limit are not known ([`State::lost`]).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;

use crate::block::{self, BlockLine};
use crate::carried::{Carried, Effect};
use crate::code_entry::CodeEntries;
use crate::json::Json;
use crate::lex::{self, CompiledProfile, Kind, LineState};
use crate::modal::FeedModeTracker;
use crate::re::{Flags, Regex};
use crate::tap_words;
use crate::walker::unicode_spaces;
use crate::ways::{self, Ways, WaysReader};

/// The most later blocks kept for a finding that is reported once.
const LATER: usize = 10_000;

/// The most states that are followed. The findings beyond them are only asked whether a run comes to
/// their block.
const STATES: usize = 1024;

/// What a finding can rest on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum State {
    /// No spindle runs.
    Spindle,
    Radius,
    Length,
    Tcp,
    /// The modal cycle, and the one a word calls after every move (`MCALL`).
    Cycle,
    ModalCall,
    /// The tool offset is cancelled (lathe).
    Offset,
    /// A tapping move was left, and the speed is zero.
    ZeroSpeed,
    SpeedUnit,
    /// No speed limit is written yet.
    Limit,
    /// No cycle is defined yet.
    Defined,
    /// A code or a frame in force. What closes it depends on what else is open, so it is only asked
    /// whether a run comes from its line.
    Place,
}

impl State {
    /// A program that is not in the text may change it, and often does. The compensation, the
    /// frames and the tool centre point control are left as the program wrote them.
    fn lost(self) -> bool {
        use State::*;
        matches!(self, Spindle | Cycle | Offset | ZeroSpeed | Limit | Defined)
    }
}

/// Where a state was made.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Since {
    /// It holds from the start of the program.
    Start,
    Line(i64),
}

/// A code that made a state, as a finding names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cause {
    /// 0 for what holds from the start of the program.
    pub line: i64,
    pub name: String,
    /// The spindle stands because of a tool change.
    pub change: bool,
}

impl Cause {
    pub fn new(line: i64, name: &str) -> Cause {
        Cause {
            line,
            name: name.to_string(),
            change: false,
        }
    }

    fn since(&self) -> Since {
        if self.line > 0 {
            Since::Line(self.line)
        } else {
            Since::Start
        }
    }
}

/// How a finding names the cause.
pub type Says = Rc<dyn Fn(&Cause) -> String>;

/// `(G41, line 5)`, the usual way.
pub fn code_and_line(cause: &Cause) -> String {
    format!("({}, line {})", cause.name, cause.line)
}

/// What a finding rests on.
#[derive(Clone)]
pub struct Rests {
    pub state: State,
    since: Since,
    /// How the finding names a cause, and how it names this one.
    says: Option<Says>,
    pub said: String,
}

impl Rests {
    /// On what holds from the start of the program.
    pub fn on_start(state: State) -> Rests {
        Rests {
            state,
            since: Since::Start,
            says: None,
            said: String::new(),
        }
    }

    /// On the state made at a line the finding does not name.
    pub fn on_line(state: State, line: i64) -> Rests {
        Rests {
            since: Since::Line(line),
            ..Rests::on_start(state)
        }
    }

    pub fn on(state: State, cause: &Cause, says: impl Fn(&Cause) -> String + 'static) -> Rests {
        Rests {
            said: says(cause),
            says: Some(Rc::new(says)),
            since: cause.since(),
            state,
        }
    }

    fn fact(&self) -> Fact {
        (self.state, self.since)
    }
}

type Fact = (State, Since);

/// A finding that is only true where a run comes to it.
pub struct Gate {
    /// The first line of the block it is reported for.
    pub line: i64,
    /// `None` where it rests on nothing above it.
    pub rests: Option<Rests>,
    /// Its place in the rows, once it is one.
    pub row: Option<usize>,
    /// For a finding that is reported once: what stands behind the text of the block, and the later
    /// blocks it is true for as well.
    pub tail: String,
    pub later: Vec<i64>,
    /// The state from the start of the program is a cause too (the spindle, in a program that starts
    /// it somewhere).
    pub from_start: bool,
}

/// What becomes of a finding.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    Stays,
    Drops,
    /// It is true in another way than it was found.
    Changes {
        /// The first block it is true for, where that is a later one: its line and its text.
        block: Option<(i64, String)>,
        /// The cause that reaches the block, and how the finding names it.
        cause: Option<(Cause, String)>,
    },
}

/// What the walk writes down for the ways.
#[derive(Default)]
pub struct Trace {
    pub gates: Vec<Gate>,
    /// Whether the block of a line makes the state (`true`) or ends it, in the order of the lines.
    marks: BTreeMap<State, Vec<(i64, bool)>>,
    /// The codes that made each state.
    causes: BTreeMap<State, Vec<Cause>>,
}

impl Trace {
    /// The block at `line` makes the state, or ends it.
    pub fn mark(&mut self, state: State, line: i64, makes: bool) {
        let marks = self.marks.entry(state).or_default();
        match marks.last_mut().filter(|last| last.0 == line) {
            Some(last) => last.1 = makes,
            None => marks.push((line, makes)),
        }
    }

    /// The block at `line` makes the state, with the code `cause`.
    pub fn makes(&mut self, state: State, line: i64, cause: Cause) {
        self.mark(state, line, true);
        self.causes.entry(state).or_default().push(cause);
    }

    pub fn gate(&mut self, line: i64, rests: Option<Rests>, tail: String) -> usize {
        self.gates.push(Gate {
            line,
            rests,
            row: None,
            tail,
            later: Vec::new(),
            from_start: false,
        });
        self.gates.len() - 1
    }

    /// The finding is true for the block at `line` too.
    pub fn later(&mut self, gate: usize, line: i64) {
        let later = &mut self.gates[gate].later;
        if later.len() < LATER {
            later.push(line);
        }
    }

    /// What becomes of every finding, or `None` where they all stay: the program runs in the order
    /// it is written, or it has too many ways. `first` is the number of the first line of `lines`.
    pub fn verdicts(
        &self,
        cp: &CompiledProfile,
        codes: &Rc<CodeEntries>,
        axes: &HashSet<String>,
        lines: &[&str],
        first: i64,
    ) -> Option<Vec<Verdict>> {
        let program = Program::read(cp, codes, axes, lines);
        let carried = Carried::new(&program.ways);
        if carried.plain() && program.calls.is_empty() && !program.goes_away {
            return None;
        }
        let node = |line: i64| {
            let index = usize::try_from(line - first).ok()?;
            program.node_of.get(index).copied()
        };
        let noted = self.gates.iter().filter_map(|gate| gate.rests.as_ref());
        let noted = self.follow(noted.map(Rests::fact).collect(), &program, &carried, &node)?;
        let holds = |line: i64, rests: Option<&Rests>| {
            let Some(at) = node(line) else {
                return true;
            };
            let Some(fact) = rests.map(Rests::fact) else {
                return noted.comes(at);
            };
            // What the block itself made is in force there.
            let own = matches!(fact.1, Since::Line(line) if node(line) == Some(at));
            noted.holds(at, fact, own)
        };

        // Where the noted cause does not reach the block, another one may.
        let failed = self.gates.iter().filter_map(|gate| {
            let rests = gate.rests.as_ref()?;
            let other = rests.says.is_some() && !holds(gate.line, Some(rests));
            other.then_some(rests.state)
        });
        let failed: BTreeSet<State> = failed.collect();
        let causes = |state: State| self.causes.get(&state).into_iter().flatten();
        let mut others: Vec<Fact> = Vec::new();
        for state in &failed {
            others.push((*state, Since::Start));
            others.extend(causes(*state).map(|cause| (*state, cause.since())));
        }
        let others = self.follow(others, &program, &carried, &node)?;
        // The nearest one above the block, else the last one below it.
        let start = Cause::new(0, "");
        let other = |line: i64, gate: &Gate| {
            let rests = gate.rests.as_ref()?;
            let says = rests.says.as_ref()?;
            let at = node(line)?;
            let reaches = |cause: &&Cause| {
                let fact = (rests.state, cause.since());
                others.facts.binary_search(&fact).is_ok() && others.holds(at, fact, false)
            };
            let start = gate.from_start.then_some(&start);
            let found = causes(rests.state).chain(start).filter(reaches);
            let found = found.max_by_key(|cause| (cause.line < line, cause.line))?;
            Some((found.clone(), says(found)))
        };
        let verdict = |gate: &Gate| {
            let rests = gate.rests.as_ref();
            if holds(gate.line, rests) {
                return Verdict::Stays;
            }
            let lines_of = std::iter::once(&gate.line).chain(&gate.later);
            for line in lines_of {
                let own = holds(*line, rests);
                let cause = if own { None } else { other(*line, gate) };
                if own || cause.is_some() {
                    let moved = *line != gate.line;
                    let block = moved.then(|| (*line, program.text(node(*line), lines)));
                    return Verdict::Changes { block, cause };
                }
            }
            Verdict::Drops
        };
        Some(self.gates.iter().map(verdict).collect())
    }

    /// Where each of the facts holds, or `None` for a program with too many ways.
    fn follow(
        &self,
        mut facts: Vec<Fact>,
        program: &Program,
        carried: &Carried,
        node: &dyn Fn(i64) -> Option<usize>,
    ) -> Option<Followed> {
        facts.sort_unstable();
        facts.dedup();
        facts.truncate(STATES);
        let mut before: Vec<Vec<Option<u64>>> = Vec::new();
        for some in facts.chunks(64) {
            before.push(self.before(some, program, carried, node)?);
        }
        if before.is_empty() {
            before.push(carried.before(&HashMap::new(), 0)?);
        }
        Some(Followed { facts, before })
    }

    fn before(
        &self,
        facts: &[Fact],
        program: &Program,
        carried: &Carried,
        node: &dyn Fn(i64) -> Option<usize>,
    ) -> Option<Vec<Option<u64>>> {
        let mut effects: HashMap<usize, Effect> = HashMap::new();
        let (mut first, mut lost) = (0, 0);
        let mut of: BTreeMap<State, u64> = BTreeMap::new();
        for (place, (state, since)) in facts.iter().enumerate() {
            let bit = 1 << place;
            *of.entry(*state).or_default() |= bit;
            if state.lost() {
                lost |= bit;
            }
            match since {
                Since::Start => first |= bit,
                Since::Line(line) => {
                    if let Some(node) = node(*line) {
                        effects.entry(node).or_default().gives |= bit;
                    }
                }
            }
        }
        for (state, bits) in &of {
            for (line, _) in self.marks.get(state).into_iter().flatten() {
                if let Some(node) = node(*line) {
                    effects.entry(node).or_default().ends |= bits;
                }
            }
        }
        for node in &program.calls {
            effects.entry(*node).or_default().lost = lost;
        }
        for node in &program.optional {
            effects.entry(*node).or_default().optional = true;
        }
        carried.before(&effects, first)
    }
}

/// Where some facts hold.
struct Followed {
    /// In order, at most [`STATES`].
    facts: Vec<Fact>,
    /// The bits that can hold before a block, for each 64 facts; `None` where no run comes.
    before: Vec<Vec<Option<u64>>>,
}

impl Followed {
    /// Whether a run comes to the block.
    fn comes(&self, at: usize) -> bool {
        self.before[0][at].is_some()
    }

    /// Whether a run comes to the block with the fact, or with it made there (`own`). A fact that
    /// is not followed holds wherever a run comes.
    fn holds(&self, at: usize, fact: Fact, own: bool) -> bool {
        let Ok(place) = self.facts.binary_search(&fact) else {
            return self.comes(at);
        };
        let bits = self.before[place / 64][at];
        bits.is_some_and(|bits| own || bits & 1 << (place % 64) != 0)
    }
}

/// The program as its ways are read.
struct Program {
    ways: Ways,
    /// The block of every line.
    node_of: Vec<usize>,
    /// The blocks that call a program that is not in the text.
    calls: Vec<usize>,
    /// The blocks that may not run.
    optional: Vec<usize>,
    /// A jump goes to a block that is not in the text.
    goes_away: bool,
}

impl Program {
    fn read(
        cp: &CompiledProfile,
        codes: &Rc<CodeEntries>,
        axes: &HashSet<String>,
        lines: &[&str],
    ) -> Program {
        let mut tracker = FeedModeTracker::with_entries(Rc::clone(codes));
        block::power_on_state(&mut tracker, cp);
        let mut reader = WaysReader::new(cp);
        let files = calls_of_files(cp);
        let part_start = tap_words::part_start_of(&cp.profile);
        let mut node_of: Vec<usize> = Vec::with_capacity(lines.len());
        let mut calls: Vec<usize> = Vec::new();
        let mut optional: Vec<usize> = Vec::new();
        let mut jumps: HashSet<usize> = HashSet::new();
        let mut parts: Vec<usize> = Vec::new();
        let moves_only = MovesOnly::of(cp, axes);
        let mut state: Option<LineState> = None;
        let mut index = 0;
        let mut node = 0;
        while index < lines.len() {
            let mut moves = false;
            let mut block: Vec<BlockLine> = Vec::new();
            while let Some(text) = lines.get(index) {
                let head = lex::continues_block(text, cp);
                let open = state.is_some_and(|state| state.continuation);
                if !block.is_empty() && !open && !head {
                    break;
                }
                let known = !open && !head && !state.is_some_and(|state| state.comment);
                let number = known.then(|| moves_only.number_of(text)).flatten();
                let read = number.map_or(*text, |(number, _)| number);
                let (tokens, next) = lex::tokenize_line(read, cp, state);
                state = Some(next);
                index += 1;
                node_of.push(node);
                let mut line = BlockLine {
                    index: index - 1,
                    text: read,
                    tokens,
                    head,
                    entries: Vec::new(),
                    written: Vec::new(),
                    owners: HashMap::new(),
                };
                if let Some((_, axis)) = number {
                    moves = moves || axis;
                    block.push(line);
                    continue;
                }
                block::read_line(&mut tracker, &mut line, false, true);
                moves = moves
                    || line.tokens.iter().any(|t| {
                        t.kind == Kind::Word
                            && axes.contains(&t.address.as_deref().unwrap_or("").to_uppercase())
                    });
                if !files.is_empty() || part_start.is_some() {
                    let text: Vec<char> = text.chars().collect();
                    let masked: Vec<char> = lex::mask_chars(&text, cp).chars().collect();
                    if files.iter().any(|rule| rule.search(&masked).is_some()) {
                        calls.push(node);
                    }
                    if part_start
                        .as_ref()
                        .is_some_and(|rule| rule.search(&masked).is_some())
                    {
                        parts.push(node);
                    }
                }
                block.push(line);
            }
            if block
                .iter()
                .any(|line| ways::may_not_run_from(&line.tokens).is_some())
            {
                optional.push(node);
            }
            if block.iter().any(is_jump) {
                jumps.insert(node);
            }
            reader.add(&block, codes, moves);
            node += 1;
        }
        let mut ways = reader.finish(false);
        ways.add_parts(&parts);
        let open = (0..ways.end()).filter(|node| ways.open(*node));
        let (away, unread): (Vec<usize>, Vec<usize>) = open.partition(|node| jumps.contains(node));
        calls.extend(unread);
        Program {
            ways,
            node_of,
            calls,
            optional,
            goes_away: !away.is_empty(),
        }
    }

    /// The text of a block, its lines joined.
    fn text(&self, node: Option<usize>, lines: &[&str]) -> String {
        let of_block = self.node_of.iter().zip(lines);
        let of_block = of_block.filter(|(at, _)| Some(**at) == node);
        let parts: Vec<&str> = of_block.map(|(_, line)| lex::py_strip(line)).collect();
        parts.join(" ")
    }
}

/// Lines that only move the axes (`N20 G1 X10. Y-5. F100.`): most of a program, and nothing of them
/// but their number says where a run goes.
struct MovesOnly {
    /// The letters of an axis or a feed, which need a number behind them.
    letters: [bool; 128],
    feed: Option<u8>,
}

impl MovesOnly {
    fn of(cp: &CompiledProfile, axes: &HashSet<String>) -> MovesOnly {
        let feed = cp.profile.get("addresses").get("feed").as_str();
        MovesOnly::with(axes.iter().map(String::as_str), feed)
    }

    fn with<'n>(axes: impl Iterator<Item = &'n str>, feed: Option<&'n str>) -> MovesOnly {
        let mut letters = [false; 128];
        for name in axes.chain(feed) {
            if let [letter] = name.as_bytes() {
                letters[usize::from(letter & 127)] = letter.is_ascii_uppercase();
            }
        }
        for letter in *b"GN" {
            letters[usize::from(letter)] = false;
        }
        let feed = feed.and_then(|name| name.as_bytes().first().copied());
        MovesOnly { letters, feed }
    }

    /// The block number in front of such a line, or an empty text, and whether an axis moves; `None`
    /// for any other line.
    fn number_of<'l>(&self, text: &'l str) -> Option<(&'l str, bool)> {
        let bytes = text.as_bytes();
        let blanks = |mut at: usize| {
            while matches!(bytes.get(at), Some(b' ' | b'\t')) {
                at += 1;
            }
            at
        };
        let digits = |mut at: usize| {
            while bytes.get(at).is_some_and(u8::is_ascii_digit) {
                at += 1;
            }
            at
        };
        let mut at = blanks(0);
        let mut number = "";
        if bytes.get(at) == Some(&b'N') {
            let end = digits(at + 1);
            if end == at + 1 {
                return None;
            }
            number = &text[..end];
            at = blanks(end);
        }
        if bytes.get(at) == Some(&b'G') {
            let end = digits(at + 1);
            if !matches!(&bytes[at + 1..end], b"0" | b"1" | b"00" | b"01")
                || bytes.get(end) == Some(&b'.')
            {
                return None;
            }
            at = blanks(end);
        }
        let (mut words, mut moves) = (0, false);
        while let Some(letter) = bytes.get(at) {
            if !letter.is_ascii() || !self.letters[usize::from(*letter)] {
                return None;
            }
            let value = at + 1;
            at = value;
            while matches!(bytes.get(at), Some(b'0'..=b'9' | b'.' | b'+' | b'-')) {
                at += 1;
            }
            if at == value {
                return None;
            }
            words += 1;
            moves = moves || self.feed != Some(*letter);
            at = blanks(at);
        }
        (words > 0).then_some((number, moves))
    }
}

/// The calls of a program on another device (Fanuc `M198`): the ways leave them out.
fn calls_of_files(cp: &CompiledProfile) -> Vec<Regex> {
    let rules = cp.profile.get("numbering").get("calls").items().iter();
    let flags = Flags {
        ignore_case: false,
        ecma: false,
    };
    rules
        .filter(|rule| rule.get("external").is_true())
        .filter_map(|rule| rule.get("trigger").as_str())
        .filter_map(|trigger| Regex::new(&unicode_spaces(trigger), flags).ok())
        .collect()
}

/// A jump, with a condition or without. The code database does not know the ones of Heidenhain
/// DIN/ISO (`D09` to `D12`).
fn is_jump(line: &BlockLine) -> bool {
    let known = |entry: &&Json| entry.get("flow").as_str() == Some("jump");
    let written = line.written.iter().map(|(entry, _)| entry);
    let first = line
        .tokens
        .iter()
        .find(|t| !matches!(t.kind, Kind::Whitespace | Kind::BlockNumber | Kind::Skip));
    line.entries.iter().any(known)
        || written.into_iter().any(known)
        || first.is_some_and(|t| {
            let number = t
                .value_text
                .as_deref()
                .unwrap_or("")
                .trim_start_matches('0');
            t.address.as_deref() == Some("D") && ["9", "10", "11", "12"].contains(&number)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_that_only_moves_gives_its_number() {
        let lines = MovesOnly::with(["X", "Y", "Z", "IX"].into_iter(), Some("F"));
        for (text, number) in [
            ("G1 X10. Y-5.", Some(("", true))),
            ("N20 G01X.5F100.", Some(("N20", true))),
            (" N20 X+1 Z2", Some((" N20", true))),
            ("F100.", Some(("", false))),
            ("", None),
            ("N20", None),
            ("G2 X1.", None),
            ("G1.1 X1.", None),
            ("G10 X1.", None),
            ("N X1.", None),
            ("N20: X1.", None),
            ("/X1.", None),
            ("X1. M5", None),
            ("X#1", None),
            ("X=1", None),
            ("XY", None),
            ("X1. (A)", None),
            ("X1. \u{e9}", None),
            ("GOTO 20", None),
            ("L X1.", None),
        ] {
            assert_eq!(lines.number_of(text), number, "{text}");
        }
    }
}
