//! Check Program and the ways of a program: which findings a run can come to.
//!
//! The checks read the program from top to bottom. A finding that rests on something further up (the
//! `M5` in front of a cut, the `G41` in front of a `G28`) also says what it rests on ([`Gate`]).
//! Here the program is read along its jumps, loops and calls ([`Ways`]), and a finding stays only
//! where what it rests on reaches it. Where another cause of the same state does, it names that one.
//! Behind a call of a program that is not in the text the spindle, the tool offset, the cycle and
//! the speed limit are not known ([`State::lost`]).
//!
//! A finding goes only where it is sure that no run brings its state to the block. A program with
//! branches the ways do not read ([`Signs::unread`]) is judged as it is written.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

use crate::block::{self, BlockLine};
use crate::carried::{Carried, Effect};
use crate::code_entry::CodeEntries;
use crate::json::Json;
use crate::lex::{self, CompiledProfile, Kind, LineState, Token};
use crate::modal::{FeedModeTracker, Touched, Watch};
use crate::re::{Flags, Regex};
use crate::tap_words;
use crate::walker::unicode_spaces;
use crate::ways::{self, Ways, WaysReader};

/// The most later blocks kept for a finding that is reported once.
const LATER: usize = 10_000;

/// The most states that are followed. A finding that rests on one beyond them stays as it is, where a
/// run comes to its block.
const STATES: usize = 1024;

/// What a finding can rest on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum State {
    /// No spindle runs.
    Spindle,
    /// A radius compensation, by the place of its group in `ModalInterpreter::comp_groups`: `G43`
    /// of an Okuma machining centre ends `G44` and leaves `G41` on.
    /// The place behind the last group is for codes without one.
    Radius(usize),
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
    /// A code or a frame in force, by its part of the [`Watch`]: the modal state says which lines
    /// open and end it ([`Trace::touches`]).
    Open(usize),
    /// That part is not open. A program that is not in the text may have ended it.
    Closed(usize),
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

/// The code or the frame in force a finding is about, as `conflicts` names it (`code:G68`,
/// `frame:tilted-plane`), the code that opens it and the code the finding is for. The two are the
/// same where a frame is opened twice: then the frame has to be open on every way to the block.
#[derive(Clone, PartialEq, Eq, Hash)]
struct Opened {
    condition: String,
    by: String,
    own: String,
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
    opened: Option<Opened>,
}

impl Rests {
    /// On what holds from the start of the program.
    pub fn on_start(state: State) -> Rests {
        Rests {
            state,
            since: Since::Start,
            says: None,
            said: String::new(),
            opened: None,
        }
    }

    /// On a code or a frame in force, which the `condition` of the code `own` names.
    pub fn on_open(
        condition: &str,
        own: &str,
        cause: &Cause,
        says: impl Fn(&Cause) -> String + 'static,
    ) -> Rests {
        Rests {
            opened: Some(Opened {
                condition: condition.to_string(),
                by: cause.name.clone(),
                own: own.to_string(),
            }),
            ..Rests::on(State::Open(0), cause, says)
        }
    }

    /// The same code has opened the frame before. Where a way is in doubt, nothing is said.
    fn twice(&self) -> bool {
        self.opened.as_ref().is_some_and(|o| o.by == o.own)
    }

    pub fn on(state: State, cause: &Cause, says: impl Fn(&Cause) -> String + 'static) -> Rests {
        Rests {
            said: says(cause),
            says: Some(Rc::new(says)),
            since: cause.since(),
            state,
            opened: None,
        }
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
    pub later: Vec<Later>,
    /// The state from the start of the program is a cause too (the spindle, in a program that starts
    /// it somewhere).
    pub from_start: bool,
}

/// Another block a finding is true for as well.
pub struct Later {
    pub line: i64,
    /// What the finding names there; `None` for the text of the block.
    pub names: Option<String>,
}

/// A check that reports once: its last finding, and the blocks above the first one where it can
/// stand too.
#[derive(Default)]
pub struct Once {
    gate: Option<usize>,
    above: Vec<Later>,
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
    /// The codes that open what a condition names.
    opened: HashMap<String, Vec<Cause>>,
    /// The parts of each code of the [`Watch`], and what the lines do to them.
    parts: HashMap<String, Vec<usize>>,
    touched: Vec<(i64, Touched)>,
    opens: HashSet<(usize, i64)>,
    /// The blocks whose cycle runs after every move (`MCALL`). A program of another file runs with
    /// it and leaves it in force (840D sl NC programming, SW 4.94, p. 528).
    modal_calls: HashSet<i64>,
    /// The blocks with a tapping move whose end leaves the speed at zero.
    taps: Vec<i64>,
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

    /// The frames and the codes in force that are followed.
    pub fn watches(&mut self, watch: &Watch) {
        self.parts = watch.parts_of_codes();
    }

    /// What `line` does to the parts of the [`Watch`].
    pub fn touches(&mut self, line: i64, touched: Touched) {
        let opens = touched.opens.iter().map(|part| (*part, line));
        self.opens.extend(opens);
        self.touched.push((line, touched));
    }

    /// The cause opens what the `condition` names.
    pub fn opened(&mut self, condition: String, cause: Cause) {
        self.opened.entry(condition).or_default().push(cause);
    }

    /// The cycle that is made at `line` runs after every move.
    pub fn is_modal_call(&mut self, line: i64) {
        self.modal_calls.insert(line);
    }

    pub fn taps(&mut self, line: i64) {
        self.taps.push(line);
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
    pub fn later(&mut self, gate: usize, line: i64, names: Option<String>) {
        let later = &mut self.gates[gate].later;
        if later.len() < LATER {
            later.push(Later { line, names });
        }
    }

    /// A block where a check that reports once finds nothing, because of what is written above it.
    /// A run can come there another way.
    pub fn quiet(&mut self, once: &mut Once, line: i64, names: Option<String>) {
        match once.gate {
            Some(gate) => self.later(gate, line, names),
            None if once.above.len() < LATER => once.above.push(Later { line, names }),
            None => {}
        }
    }

    /// The check has reported `gate`.
    pub fn reported(&mut self, once: &mut Once, gate: usize) {
        self.gates[gate].later = std::mem::take(&mut once.above);
        once.gate = Some(gate);
    }

    /// The codes a finding can rest on instead of the noted one, with the state each of them makes:
    /// one radius compensation can take the place of another.
    fn causes(&self, rests: &Rests) -> Vec<(State, &Cause)> {
        if let Some(opened) = &rests.opened {
            let causes = self.opened.get(&opened.condition).into_iter().flatten();
            return causes.map(|cause| (rests.state, cause)).collect();
        }
        let radius = |state: &State| matches!(state, State::Radius(_));
        let alike = |state: &State| *state == rests.state || radius(state) && radius(&rests.state);
        let states = self.causes.iter().filter(|(state, _)| alike(state));
        let causes = states.map(|(state, causes)| causes.iter().map(|cause| (*state, cause)));
        causes.flatten().collect()
    }

    /// The facts one of which has to hold for a finding that rests on the state `state`, made by
    /// the code `name` at `since`.
    fn facts(&self, rests: &Rests, state: State, name: &str, since: Since) -> Vec<Fact> {
        let (Some(_), Since::Line(line)) = (&rests.opened, since) else {
            return vec![(state, since)];
        };
        let parts = self.parts.get(name).into_iter().flatten();
        let parts = parts.filter(|part| self.opens.contains(&(**part, line)));
        parts.map(|part| (State::Open(*part), since)).collect()
    }

    /// The facts none of which may hold as well: `name` has opened the frame of the code `own`
    /// before, and on another way it is not open.
    fn against(&self, rests: &Rests, name: &str) -> Vec<Fact> {
        let opened = rests.opened.as_ref().filter(|opened| opened.own == name);
        let parts = opened.and_then(|_| self.parts.get(name));
        let parts = parts.into_iter().flatten();
        parts
            .map(|part| (State::Closed(*part), Since::Start))
            .collect()
    }

    /// All findings stay where the ways are not read, but one of a frame that is opened twice.
    fn unread(&self) -> Option<Vec<Verdict>> {
        let twice = |gate: &Gate| gate.rests.as_ref().is_some_and(Rests::twice);
        if !self.gates.iter().any(twice) {
            return None;
        }
        let verdicts = self.gates.iter().map(|gate| match twice(gate) {
            true => Verdict::Drops,
            false => Verdict::Stays,
        });
        Some(verdicts.collect())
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
        let Some(program) = Program::read(cp, codes, axes, lines) else {
            return self.unread();
        };
        let carried = Carried::new(&program.ways, &program.repeats);
        if carried.plain() && program.calls.is_empty() && !program.goes_away {
            // Only a block that may not run (`/G68.2`) leaves two ways.
            let mut verdicts = self.unread().filter(|_| !program.optional.is_empty())?;
            if let Some(read) = self.along(&program, &carried, lines, first) {
                for ((gate, read), out) in self.gates.iter().zip(read).zip(&mut verdicts) {
                    if gate.rests.as_ref().is_some_and(Rests::twice) {
                        *out = read;
                    }
                }
            }
            return Some(verdicts);
        }
        self.along(&program, &carried, lines, first)
            .or_else(|| self.unread())
    }

    /// The verdicts along the ways of a program; `None` where it has too many.
    fn along(
        &self,
        program: &Program,
        carried: &Carried,
        lines: &[&str],
        first: i64,
    ) -> Option<Vec<Verdict>> {
        let node = |line: i64| {
            let index = usize::try_from(line - first).ok()?;
            program.node_of.get(index).copied()
        };
        let named = |rests: &Rests| {
            rests
                .opened
                .as_ref()
                .map_or("", |o| o.by.as_str())
                .to_string()
        };
        let mut facts: Vec<Fact> = Vec::new();
        for rests in self.gates.iter().filter_map(|gate| gate.rests.as_ref()) {
            facts.extend(self.facts(rests, rests.state, &named(rests), rests.since));
            facts.extend(self.against(rests, &named(rests)));
        }
        let noted = self.follow(facts, program, carried, &node)?;
        let holds = |line: i64, rests: Option<&Rests>| {
            let Some(at) = node(line) else {
                return true;
            };
            let Some(rests) = rests else {
                return noted.comes(at);
            };
            // What the block itself made is in force there.
            let own = matches!(rests.since, Since::Line(line) if node(line) == Some(at));
            let name = named(rests);
            let facts = self.facts(rests, rests.state, &name, rests.since);
            noted.brings(at, &facts, &self.against(rests, &name), own)
        };

        // Where the noted cause does not reach the block, another one may.
        let start = Cause::new(0, "");
        let mut others: Vec<Fact> = Vec::new();
        let mut asked: HashSet<(State, Option<(&str, &str)>)> = HashSet::new();
        for gate in &self.gates {
            let Some(rests) = gate.rests.as_ref().filter(|rests| rests.says.is_some()) else {
                continue;
            };
            let about = rests.opened.as_ref();
            let about = about.map(|o| (o.condition.as_str(), o.own.as_str()));
            if !holds(gate.line, Some(rests)) && asked.insert((rests.state, about)) {
                others.push((rests.state, Since::Start));
                for (state, cause) in self.causes(rests) {
                    others.extend(self.facts(rests, state, &cause.name, cause.since()));
                    others.extend(self.against(rests, &cause.name));
                }
            }
        }
        let others = self.follow(others, program, carried, &node)?;
        let taps = self.taps.iter().filter_map(|line| node(*line));
        let tapping = taps.into_iter().any(|at| noted.comes(at));
        let other = |line: i64, gate: &Gate| -> Other {
            let (Some(rests), Some(at)) = (gate.rests.as_ref(), node(line)) else {
                return Other::None;
            };
            let Some(says) = rests.says.as_ref().filter(|_| noted.comes(at)) else {
                return Other::None;
            };
            let start = gate.from_start.then_some((rests.state, &start));
            let causes = self.causes(rests).into_iter().chain(start);
            let causes = causes.filter(|(_, cause)| cause.since() != rests.since);
            let mut found: Vec<&Cause> = Vec::new();
            for (state, cause) in causes {
                let facts = self.facts(rests, state, &cause.name, cause.since());
                let against = self.against(rests, &cause.name);
                if !facts.iter().all(|fact| others.follows(*fact)) {
                    if against.is_empty() {
                        return Other::Unread;
                    }
                    continue;
                }
                // No frame is the first of two for the block that opens it.
                let itself = rests.opened.is_some() && node(cause.line) == Some(at);
                if !itself && others.brings(at, &facts, &against, false) {
                    found.push(cause);
                }
            }
            // The nearest one above the block, else the last one below it.
            let nearest = found
                .iter()
                .max_by_key(|cause| (cause.line < line, cause.line));
            nearest.map_or(Other::None, |cause| {
                Other::Cause((*cause).clone(), says(cause))
            })
        };
        let verdict = |gate: &Gate| {
            let rests = gate.rests.as_ref();
            if holds(gate.line, rests) {
                return Verdict::Stays;
            }
            // Which move leaves the tapping is another one on every way.
            if rests.is_some_and(|rests| rests.state == State::ZeroSpeed) && tapping {
                return Verdict::Stays;
            }
            let blocks = gate.later.iter();
            let blocks = blocks.map(|later| (later.line, Some(later)));
            for (line, later) in std::iter::once((gate.line, None)).chain(blocks) {
                let cause = match holds(line, rests) {
                    true => None,
                    false => match other(line, gate) {
                        Other::None => continue,
                        Other::Unread if rests.is_some_and(Rests::twice) => continue,
                        Other::Unread => return Verdict::Stays,
                        Other::Cause(cause, said) => Some((cause, said)),
                    },
                };
                let block = later.map(|later| {
                    let text = || program.text(node(line), lines);
                    (line, later.names.clone().unwrap_or_else(text))
                });
                return Verdict::Changes { block, cause };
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
        let modal_call = |fact: &Fact| match fact {
            (State::Cycle, Since::Line(line)) => self.modal_calls.contains(line),
            _ => false,
        };
        let mut of: BTreeMap<State, u64> = BTreeMap::new();
        for (place, fact) in facts.iter().enumerate() {
            let (state, since) = fact;
            let bit = 1 << place;
            *of.entry(*state).or_default() |= bit;
            if state.lost() && !modal_call(fact) {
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
        let bits_of = |state: State| of.get(&state).copied().unwrap_or(0);
        let mut closed = 0;
        for (state, bits) in &of {
            if matches!(state, State::Closed(_)) {
                closed |= bits;
            }
        }
        for (line, touched) in &self.touched {
            let Some(node) = node(*line) else {
                continue;
            };
            let effect = effects.entry(node).or_default();
            for part in &touched.ends {
                effect.ends |= bits_of(State::Open(*part));
                if !touched.opens.contains(part) {
                    effect.gives |= bits_of(State::Closed(*part));
                }
            }
            for part in &touched.opens {
                effect.ends |= bits_of(State::Closed(*part));
            }
        }
        for node in &program.calls {
            let effect = effects.entry(*node).or_default();
            effect.lost = lost;
            effect.gives |= closed;
        }
        for node in &program.optional {
            effects.entry(*node).or_default().optional = true;
        }
        carried.before(&effects, first)
    }
}

/// What a finding can rest on where the noted cause does not reach the block.
enum Other {
    None,
    /// A cause and how the finding names it.
    Cause(Cause, String),
    /// There may be one, and which one is not read.
    Unread,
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

    fn follows(&self, fact: Fact) -> bool {
        self.facts.binary_search(&fact).is_ok()
    }

    /// Whether a run comes to the block with one of the facts, and none with the facts `against` it.
    fn brings(&self, at: usize, facts: &[Fact], against: &[Fact], own: bool) -> bool {
        let sure = |fact: &Fact| {
            let closed = |part: usize| (State::Closed(part), Since::Start);
            let part = match fact.0 {
                State::Open(part) if !against.is_empty() => part,
                _ => return true,
            };
            self.follows(closed(part)) && !self.holds(at, closed(part), false)
        };
        let mut facts = facts.iter();
        facts.any(|fact| self.holds(at, *fact, own) && sure(fact))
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
    /// The blocks that run what they call several times.
    repeats: HashSet<usize>,
    /// A jump goes to a block that is not in the text.
    goes_away: bool,
}

impl Program {
    /// `None` for a program with a branch the ways do not read.
    fn read(
        cp: &CompiledProfile,
        codes: &Rc<CodeEntries>,
        axes: &HashSet<String>,
        lines: &[&str],
    ) -> Option<Program> {
        let mut tracker = FeedModeTracker::with_entries(Rc::clone(codes));
        block::power_on_state(&mut tracker, cp);
        let mut reader = WaysReader::new(cp);
        let files = calls_of_files(cp);
        let signs = Signs::of(cp);
        let part_start = tap_words::part_start_of(&cp.profile);
        let mut node_of: Vec<usize> = Vec::with_capacity(lines.len());
        let mut calls: Vec<usize> = Vec::new();
        // The blocks whose call goes to another file unless the program is in this one, and the
        // blocks with a call or a selection that runs no program of another file.
        let mut named: Vec<usize> = Vec::new();
        let mut inside: HashSet<usize> = HashSet::new();
        let mut selected: Vec<usize> = Vec::new();
        let mut repeats: HashSet<usize> = HashSet::new();
        let mut optional: Vec<usize> = Vec::new();
        let mut jumps: HashSet<usize> = HashSet::new();
        let mut parts: Vec<usize> = Vec::new();
        // The labels in the text, and the parts between two labels that a block calls.
        let mut labels: HashSet<String> = HashSet::new();
        let mut called_parts = Vec::new();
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
                let chars: Vec<char> = text.chars().collect();
                let masked: Vec<char> = lex::mask_chars(&chars, cp).chars().collect();
                if signs.unread(&line, &masked) {
                    return None;
                }
                match signs.part_of(&line) {
                    Some(part) => called_parts.push(part),
                    None if signs.names => {
                        let label = line.tokens.iter().filter(|t| t.kind == Kind::Label);
                        labels.extend(label.map(name_of_label));
                    }
                    None => {}
                }
                if signs.may_repeat(&line, &masked) {
                    repeats.insert(node);
                }
                if block.is_empty() {
                    match signs.call_of(&line, &masked) {
                        Some(Runs::Another) => calls.push(node),
                        Some(Runs::Named) => named.push(node),
                        Some(Runs::Selects) => selected.push(node),
                        Some(Runs::Here) => drop(inside.insert(node)),
                        None => {}
                    }
                }
                if !files.is_empty() || part_start.is_some() {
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
        // `SEL PGM` runs nothing yet. Where it names a program of this file, the ways lead through
        // that one here and not at the block that runs it.
        if selected.iter().any(|node| !ways.bodies(*node).is_empty()) {
            return None;
        }
        // `CALL BLOCK START TO ENDE` with the labels in variables runs a part of this program, and
        // nobody knows which (840D sl NC programming, SW 4.94, p. 531-532).
        let alone = ways.programs().len() < 2;
        let here = |label: &Option<String>| label.as_ref().is_some_and(|l| labels.contains(l));
        let lost = |(part, elsewhere): &([Option<String>; 2], bool)| {
            !part.iter().all(here) && !(*elsewhere && alone)
        };
        if called_parts.iter().any(lost) {
            return None;
        }
        inside.extend(selected);
        let open = (0..ways.end()).filter(|node| ways.open(*node));
        let (away, unread): (Vec<usize>, Vec<usize>) = open.partition(|node| jumps.contains(node));
        if signs.names {
            let elsewhere = |node: &usize| ways.open(*node) || ways.bodies(*node).is_empty();
            calls.extend(named.into_iter().filter(elsewhere));
        } else {
            calls.extend(unread.into_iter().filter(|node| !inside.contains(node)));
        }
        Some(Program {
            ways,
            node_of,
            calls,
            optional,
            repeats,
            goes_away: !away.is_empty(),
        })
    }

    /// The text of a block, its lines joined.
    fn text(&self, node: Option<usize>, lines: &[&str]) -> String {
        let of_block = self.node_of.iter().zip(lines);
        let of_block = of_block.filter(|(at, _)| Some(**at) == node);
        let parts: Vec<&str> = of_block.map(|(_, line)| lex::py_strip(line)).collect();
        parts.join(" ")
    }
}

/// What a block runs, as far as its own words say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Runs {
    /// A program that is not in the text.
    Another,
    /// The program of a name or a number, which may be in the text.
    Named,
    /// A part of this text only.
    Here,
    /// Nothing yet: it says which program a later block runs.
    Selects,
}

/// The words that say what a block runs and where it goes, beyond what the ways read of them.
struct Signs {
    /// A name runs a program (`syntax.calls`, Sinumerik).
    names: bool,
    klartext: bool,
    /// A `%` in front of a name can run a program: Heidenhain DIN/ISO, and Fagor as the ways read it.
    percent: bool,
    /// `L5` runs a part of this program (Heidenhain DIN/ISO).
    labels: bool,
    /// The branches, loops, jumps and calls the ways do not read.
    branch: Vec<Regex>,
}

impl Signs {
    fn of(cp: &CompiledProfile) -> Signs {
        let syntax = cp.profile.get("syntax");
        let names = syntax.get("calls").is_true();
        let words = syntax.get("keywords").items().iter();
        let has = |name: &str| words.clone().any(|word| word.as_str() == Some(name));
        let klartext = has("SEL PGM");
        // Fagor leaves the positions unread too, and its `L NAME` runs another file.
        let fagor = syntax.get("statements").as_str().is_some();
        let percent = crate::run::positions_unread(&cp.profile);
        let mut branch = vec![if names {
            // Back to the start of the program, and a text that is run as a block (840D sl NC
            // programming, SW 4.94, p. 1241-1275). `RETB` comes back to a block of the caller as
            // `RET` does (p. 513-520), and a target put together with `<<` is not read.
            concat!(
                r"(?<![A-Z_$])(?:GOTOS|EXECSTRING|RETB)(?![A-Z0-9_])",
                r"|(?<![A-Z_$])RET\s*\([^)]*<<",
            )
        } else {
            // Fanuc: a branch over several blocks and the jump to a label (0i-F Plus, B-64694EN,
            // p. 461-462). Fagor 8065: all jumps, branches and repeats.
            concat!(
                r"(?<![A-Z_])(?:(?:ELSE|ELSEIF|ENDIF|LGOTO)(?![A-Z0-9_])|LBL\s*\[|THEN\s*;?\s*$)",
                r"|\$(?:GOTO|IF|ELSE|ELSEIF|ENDIF|SWITCH|CASE|BREAK|DEFAULT|ENDSWITCH|FOR)(?![A-Z0-9_])",
                r"|\$(?:CONTINUE|ENDFOR|WHILE|ENDWHILE|DO|ENDDO)(?![A-Z0-9_])",
                r"|#(?:RPT|ABORT|EXBLK)(?![A-Z0-9_])",
            )
        }];
        if fagor {
            // A call of a part (`LL NAME`, `#CALL`): what it leaves in force is not read.
            branch.push(r"(?<![A-Z0-9_.$#])LL(?![A-Z0-9_])|#[PM]?CALL(?![A-Z0-9_])");
        }
        if !names && !klartext && !percent && !has("WHILE") {
            // Okuma: `WHILE [V1 LT 5] DO1` ... `END1` (OSP-P300, LG32-164-R30, p. 655-660).
            branch.push(r"(?<![A-Z_])(?:WHILE(?![A-Z0-9_])|(?:DO|END)\s*\d)");
        }
        if !names && !klartext && !percent {
            // Fanuc `M98 P2 Q#1`, Mazak `M98 P2 H#1`: one of the program and the block it starts at
            // is not known (30i-B, B-64484EN, p. 332-333).
            branch.push(concat!(
                r"^(?=.*(?<![A-Z])M\s*0*98(?!\d))(?=.*(?<![A-Z])[QH]\s*[\d#\[])",
                r".*(?<![A-Z])[PQH]\s*[#\[]",
            ));
        }
        let flags = Flags {
            ignore_case: true,
            ecma: false,
        };
        Signs {
            names,
            klartext,
            percent,
            labels: percent && !fagor,
            branch: branch
                .into_iter()
                .map(|words| Regex::new(words, flags).expect("the words of a branch"))
                .collect(),
        }
    }

    /// Whether the line has a branch the ways do not read.
    fn unread(&self, line: &BlockLine, masked: &[char]) -> bool {
        let may = line.tokens.iter().any(|t| match t.kind {
            Kind::Whitespace | Kind::BlockNumber | Kind::Comment | Kind::Skip => false,
            Kind::Word => t.value.is_none(),
            _ => true,
        });
        may && self
            .branch
            .iter()
            .any(|branch| branch.search(masked).is_some())
    }

    /// The labels a `CALL BLOCK` names, and whether it names the program they stand in; `None` for
    /// any other line.
    fn part_of(&self, line: &BlockLine) -> Option<([Option<String>; 2], bool)> {
        let named = |name: &str| {
            let mut tokens = line.tokens.iter();
            tokens.position(|t| {
                t.address
                    .as_deref()
                    .is_some_and(|a| a.eq_ignore_ascii_case(name))
            })
        };
        let at =
            named("BLOCK").filter(|at| self.names && named("CALL").is_some_and(|c| c < *at))?;
        let mut labels = line.tokens[at + 1..].iter();
        let mut label = || {
            labels
                .find(|t| matches!(t.kind, Kind::Unknown | Kind::Label))
                .map(name_of_label)
        };
        let program = line.tokens[..at].iter().any(|t| t.kind == Kind::String);
        Some(([label(), label()], program))
    }

    /// Whether a call in the line may run several times: `M98 P2 L3`, `M98 P30100`, `SUB1 P3`,
    /// `CALL O2 Q3`, `L5,2`, `CALL LBL 1 REP 2`. Any other word that looks like one does no harm:
    /// more findings stay.
    fn may_repeat(&self, line: &BlockLine, masked: &[char]) -> bool {
        if self.labels {
            // `L5` and `L5,0` run it once, `L5,2` and `L5,Q1` may repeat it: the 5 is the label.
            let comma = masked.iter().rposition(|c| *c == ',');
            return comma.is_some_and(|at| {
                let times: String = masked[at + 1..].iter().collect();
                let times = times.trim_start().split([' ', '*', ';']).next();
                !times.is_some_and(|times| !times.is_empty() && times.chars().all(|c| c == '0'))
            });
        }
        let word = |t: &Token| {
            let address = t.address.as_deref().unwrap_or("").to_uppercase();
            let value = t.value_text.as_deref().unwrap_or("");
            match address.as_str() {
                "REP" => true,
                "L" | "Q" => !self.names && value != "1",
                "P" => self.names || value.len() > 4,
                _ => false,
            }
        };
        line.tokens.iter().any(word)
    }

    /// What the first line of a block runs; `None` where the ways say it, or where it is no call.
    fn call_of(&self, line: &BlockLine, masked: &[char]) -> Option<Runs> {
        let blank = |t: &&Token| {
            let blank = matches!(
                t.kind,
                Kind::Whitespace | Kind::BlockNumber | Kind::Skip | Kind::Comment
            );
            !blank
        };
        let mut words = line.tokens.iter().filter(blank).peekable();
        let first = *words.peek()?;
        let address = |t: &Token| t.address.as_deref().unwrap_or("").to_uppercase();
        if self.klartext {
            // TNC 640 Klartext, NC-SW 34059x-10, p. 255.
            return match address(first).as_str() {
                "CALL LBL" => Some(Runs::Here),
                "SEL PGM" => Some(Runs::Selects),
                _ => {
                    let text: String = masked.iter().collect();
                    let front = |c: char| c.is_ascii_digit() || c.is_whitespace() || c == '/';
                    let text = text.trim_start_matches(front);
                    let mut words = text.split_whitespace();
                    let two = (words.next(), words.next());
                    (two == (Some("CALL"), Some("SELECTED"))).then_some(Runs::Another)
                }
            };
        }
        if self.percent {
            if self.labels && first.kind == Kind::Word && address(first) == "L" {
                return Some(Runs::Here);
            }
            let front = |c: &char| c.is_ascii_digit() || c.is_whitespace() || "N/".contains(*c);
            let text: String = masked.iter().skip_while(|c| front(c)).collect();
            // `%:PGM:` selects, `%<>%` runs it. Elsewhere the sign is a part of a text
            // (`#MSG ["LOAD 100%"]`).
            let here = text.contains('%') && !text.starts_with('%') && address(first) != "L";
            return if here {
                Some(Runs::Here)
            } else {
                text.starts_with("%:PGM:").then_some(Runs::Selects)
            };
        }
        if !self.names {
            return None;
        }
        while words.next_if(|t| t.kind == Kind::Label).is_some() {}
        let first = words.next()?;
        let next = words.next();
        let name = match first.kind {
            Kind::Keyword => {
                return match address(first).as_str() {
                    "CALL" | "PCALL" | "EXTCALL" | "ISOCALL" => next.map(|_| Runs::Named),
                    "MCALL" => next
                        .filter(|t| self.is_program(line, t))
                        .map(|_| Runs::Named),
                    _ => None,
                }
            }
            Kind::Word if address(first) == "L" => {
                let number = first.value_text.as_deref().unwrap_or("");
                let number = !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit());
                return (number && !first.text.contains('=')).then_some(Runs::Named);
            }
            Kind::Call | Kind::Unknown => first,
            _ => return None,
        };
        // `TAPSUB P3` runs it three times.
        let whole = next.is_none_or(|t| address(t) == "P") && words.next().is_none();
        (whole && self.is_program(line, name)).then_some(Runs::Named)
    }

    /// Whether the name is one of a program: no word of the control and none the code database has.
    fn is_program(&self, line: &BlockLine, token: &Token) -> bool {
        let name = match token.kind {
            Kind::Call => token.address.as_deref().unwrap_or("").to_uppercase(),
            Kind::Unknown | Kind::String => token.text.to_uppercase(),
            _ => return false,
        };
        let known = line.written.iter().any(|(_, kind)| *kind == Kind::Call);
        !known && !crate::sinumerik_words::is_word(&name)
    }
}

fn name_of_label(token: &Token) -> String {
    let text = lex::py_strip(&token.text).trim_end_matches(':');
    lex::py_strip(text).to_uppercase()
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
