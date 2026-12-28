//! Goes back through a program from the blocks that cut what is active to the tap they cut and to
//! the speed or the feed in force there.
//!
//! The two are looked for together, because the same block can run more than once: a drill and a
//! tap that share a hole pattern call it with a cycle and a speed each, and only the pairs that
//! meet on one way belong together. A called program comes back to the block that called it, so
//! what happens inside one is worked out once per program and handed to every caller. Nothing here
//! calls itself, however deep the programs of the text call one another.

use std::collections::{HashMap, HashSet, VecDeque};

use crate::modal;
use crate::tap_words::{Source, Word};
use crate::ways::{self, Kin, Ways};

/// A mechanism of a control that keeps a cycle until something ends it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Slot {
    /// A modal code of the cycles or the moves (`G84`, `G331`).
    Modal,
    /// A modal code of another group (Fanuc `G63`).
    Mode,
    /// A cycle that is defined and called (`CYCL DEF 207`, `G207`).
    Defined,
    /// A cycle that runs after every position (`MCALL CYCLE84(...)`).
    Repeat,
    /// A threading move or cycle that goes on until another one ends it (`G32`, `G92`).
    Thread,
}

pub const SLOTS: [Slot; 5] = [
    Slot::Modal,
    Slot::Mode,
    Slot::Defined,
    Slot::Repeat,
    Slot::Thread,
];

/// The bit of the master spindle a machine starts with, behind those of the slots and of `M89`.
pub const FIRST: usize = SLOTS.len() + 1;

/// The most steps one search takes before it stops telling the ways apart: from there on every
/// word it can meet counts as a tap's. A long program gets [`STEPS_A_BLOCK`] for each block.
const STEPS: usize = 5_000_000;
const STEPS_A_BLOCK: usize = 8;

/// A block that changes what is in force in a slot.
#[derive(Clone, Debug)]
pub struct Effect {
    /// The tap it puts in force, `None` for the end of the one before.
    pub tap: Option<usize>,
    /// It may not run, so what was in force before may stay.
    pub optional: bool,
}

/// A tapping code the program writes.
#[derive(Clone, Debug)]
pub struct Tap {
    pub node: usize,
    pub code: String,
    pub line: i64,
    /// Why the feed in force is its feed, `None` where it is not.
    pub source: Option<Source>,
    /// The block writes a feed of its own.
    pub own_feed: bool,
    /// The spindle that turns, where the code says it.
    pub turns: Option<Option<&'static str>>,
    /// It cuts a thread and taps nothing (`G32`, `G92`).
    pub thread: bool,
}

/// The kinds of word a way back through the program looks for.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Wanted {
    /// The speed of the master spindle the machine starts with: the plain `S`.
    Master,
    /// A speed of the spindle with this number or letter. Where the program names no master
    /// spindle this one may be it, until a plain `S` gives the master a new speed.
    MaybeMaster(String),
    /// A speed of the spindle with this number or letter.
    Spindle(String),
    /// The same for the spindle the machine is normally set up with. Where the program chooses it
    /// by its number (`SETMS(1)`), a plain `S` from before the choice was its speed as well, unless
    /// this machine starts with another one: behind such an `S` the word only can be the speed.
    Main(String),
    /// That plain `S`, up to a speed the program writes for the number. `true` where there is one
    /// above, so either can be in force.
    MainPlain(String, bool),
    /// Every speed that may belong to this spindle, where the spindles share the word `S`: also one
    /// written without a code that starts a spindle, which ends nothing (Mazak series T).
    /// Behind it the spindles whose speeds are surely not those of this one.
    MaySpin(String, Vec<String>),
    /// A speed of another spindle that was in force when this one started without its own
    /// ([`Word::taken_by`]).
    Taken(String),
    Feed,
    ToolCallFeed,
}

impl Wanted {
    /// `(is one, ends the way)` for a word.
    fn judge(&self, word: &Word) -> (bool, bool) {
        let is = |own: &Option<String>, name: &str| {
            own.as_ref()
                .is_some_and(|own| modal::same_spindle(own, name))
        };
        let spindles = &word.spindles;
        let (one, end) = match self {
            Wanted::Master => (
                spindles.iter().any(Option::is_none),
                spindles.iter().all(Option::is_none),
            ),
            Wanted::MaybeMaster(name) => (
                spindles.iter().any(|own| is(own, name)),
                spindles.iter().all(|own| own.is_none() || is(own, name)),
            ),
            Wanted::Spindle(name) | Wanted::Main(name) => (
                spindles.iter().any(|own| is(own, name)),
                spindles.iter().all(|own| is(own, name)),
            ),
            Wanted::MainPlain(name, _) => (
                spindles.iter().any(Option::is_none),
                spindles.iter().all(|own| own.is_none() || is(own, name)),
            ),
            Wanted::MaySpin(name, others) => {
                let other =
                    |own: &Option<String>| own.as_ref().is_some_and(|own| others.contains(own));
                (
                    !spindles.iter().all(other),
                    spindles
                        .iter()
                        .all(|own| own.as_deref() == Some(name.as_str())),
                )
            }
            Wanted::Taken(name) => (
                word.taken_by.contains(name),
                spindles
                    .iter()
                    .all(|own| own.as_deref() == Some(name.as_str())),
            ),
            Wanted::Feed => (true, true),
            Wanted::ToolCallFeed => (word.tool_call, word.tool_call),
        };
        (one, end && !word.optional)
    }

    /// Whether nothing the way back finds behind this word is certain any more.
    fn doubts(&self, word: &Word) -> bool {
        matches!(self, Wanted::Main(_)) && word.spindles.iter().any(Option::is_none)
    }
}

/// One search: which word, from which blocks, for which taps.
pub struct Pass<'p> {
    pub wanted: Wanted,
    /// The blocks that cut what is in force in each slot.
    pub runs: &'p [Vec<usize>; SLOTS.len()],
    /// The blocks that run a tap of their own.
    pub alone: &'p [(usize, usize)],
    /// The blocks that may run what is in force there, though nothing they write says so. They are
    /// asked last: a block that surely taps says more.
    pub doubtful: &'p [Vec<usize>; SLOTS.len()],
    /// Which of these blocks count.
    pub at: &'p dyn Fn(usize) -> bool,
    /// The master spindle these blocks tap with, by its bit: a way back that meets the choice of
    /// another one is no way to them. `None` where it does not matter.
    pub master: Option<usize>,
    pub taps: &'p dyn Fn(&Tap) -> bool,
}

impl Pass<'_> {
    /// Whether the wanted word is the speed of the spindle these blocks tap with, not the one of
    /// another spindle that may be the same.
    fn wants_its_spindle(&self) -> bool {
        match self.wanted {
            Wanted::Master => self.master == Some(FIRST),
            Wanted::Spindle(_) | Wanted::Main(_) => true,
            _ => false,
        }
    }
}

/// What a search has found.
#[derive(Clone, Copy, Debug, Default)]
pub struct Outcome {
    /// A word.
    pub found: bool,
    /// A way back to the start of the program without one.
    pub unset: bool,
}

impl Outcome {
    fn add(&mut self, other: Outcome) {
        self.found |= other.found;
        self.unset |= other.unset;
    }
}

/// A word a tap runs at, or, without a tap, one in force at the end of the text.
pub struct Hit<'r> {
    /// The block the word stands in.
    pub node: usize,
    pub word: &'r Word,
    pub tap: Option<usize>,
    /// The block that runs the tap, where the word stands behind the definition of it.
    pub runs: Option<usize>,
    /// The jump without a known target the way goes through.
    pub jump: Option<usize>,
    pub sure: bool,
    /// The word stands in the block that taps.
    pub own: bool,
    /// The block that may run the tap in force ([`Pass::doubtful`]).
    pub doubt: Option<usize>,
    /// The search gave up: any tap may belong to the word.
    pub lost: bool,
}

/// How a way came here.
#[derive(Clone, Copy, Debug)]
struct Path {
    sure: bool,
    jump: Option<usize>,
    own: bool,
    /// The block that runs the tap, once the way has come to where that is known.
    runs: Option<usize>,
    /// The word was met before the tap, so it stands behind the definition of it.
    late: bool,
    /// The block where the way began, when it only may tap ([`Pass::doubtful`]).
    doubt: Option<usize>,
    /// The search gave up on this way.
    lost: bool,
}

impl Path {
    const HERE: Path = Path {
        sure: true,
        jump: None,
        own: false,
        runs: None,
        late: false,
        doubt: None,
        lost: false,
    };

    /// The start of a way: the block that runs what is in force.
    fn from(node: usize) -> Path {
        Path {
            own: true,
            runs: Some(node),
            ..Path::HERE
        }
    }

    /// This way back, and then the one `other`.
    fn and(self, other: Path) -> Path {
        Path {
            sure: self.sure && other.sure,
            jump: self.jump.or(other.jump),
            own: self.own || other.own,
            runs: self.runs.or(other.runs),
            late: self.late || other.late,
            doubt: self.doubt.or(other.doubt),
            lost: self.lost || other.lost,
        }
    }
}

/// A word or a tap that is found, or the one the caller of this program has found.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Known<T> {
    Here(T),
    Callers,
}

/// A word: its block and its place in it.
type At = (usize, usize);

/// What is still to be found.
#[derive(Clone, Copy, Debug)]
enum Fact {
    Both(Chosen),
    /// The tap for this word.
    Tap(Known<At>),
    /// The word for this tap, `None` for the end of the text.
    Word(Known<Option<usize>>, Chosen),
}

/// Whether the way back has met the block that chose the master spindle.
type Chosen = bool;

/// [`Fact`] as far as two ways differ by it: of the taps that wait for a word one is enough.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Key {
    Both(Chosen),
    Tap(Known<At>),
    Word(bool, Chosen),
}

impl Fact {
    fn key(&self) -> Key {
        match self {
            Fact::Both(chosen) => Key::Both(*chosen),
            Fact::Tap(word) => Key::Tap(*word),
            Fact::Word(tap, chosen) => Key::Word(*tap == Known::Callers, *chosen),
        }
    }
}

/// What a called program is asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Ask {
    Both(Chosen),
    Tap,
    Word(Chosen),
}

/// Who asked: the frame, the block that calls, and what it had found.
#[derive(Clone, Copy, Debug)]
struct Asker {
    frame: usize,
    node: usize,
    /// The block the program comes back to stands somewhere else (`M99 P100`): nothing to do here.
    fact: Fact,
    path: Path,
}

/// A program that was called for one question, or the whole text (frame 0).
struct Frame {
    body: Option<usize>,
    /// A block that runs what the program leaves in force: the first way that asked.
    runs: Option<usize>,
    askers: Vec<Asker>,
    /// What is still to be found at the start of the program.
    exits: Vec<(Fact, Path)>,
    /// The first tap in it, for a caller that has a word.
    tap: Option<(usize, Path)>,
    /// The words in it, for a caller that has a tap.
    words: Vec<(At, Path)>,
}

/// Goes back through a program.
pub struct Search<'r> {
    ways: &'r Ways,
    words: &'r HashMap<usize, Vec<Word>>,
    effects: &'r [HashMap<usize, Vec<Effect>>; SLOTS.len()],
    taps: &'r [Tap],
    /// What can be in force before each block; a bit per slot says that a tap can.
    held: &'r [u64],
    /// The blocks that choose the master spindle: its bit, and whether they may not run.
    masters: &'r HashMap<usize, (usize, bool)>,
    hits: Vec<(At, Option<usize>, Path)>,
    marked: HashSet<(At, bool)>,
}

/// One pass of a [`Search`] in one slot.
struct Walk<'s, 'r, 'p> {
    search: &'s mut Search<'r>,
    pass: &'p Pass<'p>,
    slot: Option<Slot>,
    frames: Vec<Frame>,
    asked: HashMap<(usize, Ask), usize>,
    seen: HashSet<(usize, usize, Key)>,
    /// The blocks to go on from: what holds behind them is to be found.
    open: Vec<(usize, usize, Fact, Path)>,
    /// The same, through a jump without a known target: after every other way.
    later: VecDeque<(usize, usize, Fact, Path)>,
    outcome: Outcome,
    steps: usize,
}

impl<'r> Search<'r> {
    pub fn new(
        ways: &'r Ways,
        words: &'r HashMap<usize, Vec<Word>>,
        effects: &'r [HashMap<usize, Vec<Effect>>; SLOTS.len()],
        taps: &'r [Tap],
        held: &'r [u64],
        masters: &'r HashMap<usize, (usize, bool)>,
    ) -> Search<'r> {
        Search {
            ways,
            words,
            effects,
            taps,
            held,
            masters,
            hits: Vec::new(),
            marked: HashSet::new(),
        }
    }

    /// Finds the words of one kind.
    pub fn run(&mut self, pass: &Pass) -> Outcome {
        let mut outcome = Outcome::default();
        self.run_slots(pass, pass.runs, false, &mut outcome);
        let mut walk = Walk::new(self, pass, None);
        for (node, tap) in pass.alone.iter().filter(|(node, _)| (pass.at)(*node)) {
            if (pass.taps)(&walk.search.taps[*tap]) {
                let fact = Fact::Word(Known::Here(Some(*tap)), pass.master.is_none());
                walk.arrive(0, *node, fact, Path::from(*node));
                walk.go();
            }
        }
        walk.go_on();
        outcome.add(walk.outcome);
        self.run_slots(pass, pass.doubtful, true, &mut outcome);
        outcome
    }

    /// Goes back from the blocks that cut what is in force in each slot.
    fn run_slots(
        &mut self,
        pass: &Pass,
        runs: &[Vec<usize>; SLOTS.len()],
        doubtful: bool,
        outcome: &mut Outcome,
    ) {
        for (slot, runs) in SLOTS.iter().zip(runs) {
            if runs.is_empty() {
                continue;
            }
            let mut walk = Walk::new(self, pass, Some(*slot));
            for node in runs.iter().filter(|node| (pass.at)(**node)) {
                let fact = Fact::Both(pass.master.is_none());
                let path = Path {
                    doubt: doubtful.then_some(*node),
                    ..Path::from(*node)
                };
                walk.arrive(0, *node, fact, path);
                walk.go();
            }
            walk.go_on();
            outcome.add(walk.outcome);
        }
    }

    /// Finds the words of one kind that are in force at the end of the text.
    pub fn at_end(&mut self, wanted: &Wanted) {
        let runs = Default::default();
        let pass = Pass {
            wanted: wanted.clone(),
            runs: &runs,
            alone: &[],
            doubtful: &runs,
            at: &|_| true,
            master: None,
            taps: &|_| true,
        };
        let end = self.ways.end();
        let mut walk = Walk::new(self, &pass, None);
        walk.open
            .push((0, end, Fact::Word(Known::Here(None), true), Path::HERE));
        walk.go();
        walk.go_on();
    }

    /// What was found, in the order of the search.
    pub fn finish(self) -> Vec<Hit<'r>> {
        let (words, taps) = (self.words, self.taps);
        // A word below the code of the tap is in force where the tap runs again, not at the code.
        let below = |tap: Option<usize>, node: usize| tap.is_some_and(|tap| taps[tap].node < node);
        let hits = self.hits.into_iter();
        hits.map(|((node, place), tap, path)| Hit {
            node,
            word: &words[&node][place],
            tap,
            runs: path.runs.filter(|_| path.late || below(tap, node)),
            jump: path.jump,
            sure: path.sure && path.jump.is_none(),
            own: path.own,
            doubt: path.doubt,
            lost: path.lost,
        })
        .collect()
    }
}

impl<'s, 'r, 'p> Walk<'s, 'r, 'p> {
    fn new(search: &'s mut Search<'r>, pass: &'p Pass<'p>, slot: Option<Slot>) -> Walk<'s, 'r, 'p> {
        Walk {
            search,
            pass,
            slot,
            frames: vec![Frame::new(None, None)],
            asked: HashMap::new(),
            seen: HashSet::new(),
            open: Vec::new(),
            later: VecDeque::new(),
            outcome: Outcome::default(),
            steps: 0,
        }
    }

    /// Takes every open way to its end.
    fn go(&mut self) {
        while let Some((frame, node, fact, path)) = self.open.pop() {
            self.back(frame, node, fact, path);
        }
    }

    /// The ways through jumps without a known target.
    fn go_on(&mut self) {
        while let Some((frame, node, fact, path)) = self.later.pop_front() {
            self.back(frame, node, fact, path);
            self.go();
        }
    }

    /// Whether a tap can be in force before the block.
    fn holds(&self, node: usize) -> bool {
        let bit = self.slot.map_or(0, |slot| 1u64 << slot as usize);
        self.search.held[node] & bit != 0
    }

    /// Goes back from a block: `fact` is what is to be found before it runs.
    fn back(&mut self, frame: usize, node: usize, fact: Fact, path: Path) {
        if matches!(fact, Fact::Both(_) | Fact::Tap(_)) && !self.holds(node) {
            return;
        }
        if !self.seen.insert((frame, node, fact.key())) {
            return;
        }
        self.steps += 1;
        let ways = self.search.ways;
        let body = self.frames[frame].body;
        let first = body.is_some_and(|body| ways.body(body).start == node);
        if first {
            self.leave(frame, fact, path);
        }
        if let Fact::Word(_, chosen) = fact {
            // Only the machine's own master spindle needs no choice.
            let started = chosen || self.pass.master == Some(FIRST);
            if frame == 0 && started && ways.is_entry(node) {
                self.outcome.unset = true;
            }
        }
        let again: Vec<_>;
        let before: Vec<_>;
        let from = if first {
            again = ways.again(node).collect();
            &again
        } else {
            before = ways.before(node).collect();
            &before
        };
        for way in from {
            let mut path = path;
            path.sure = path.sure && way.sure;
            if ways.is_unknown(node) && !ways.is_place(way.node) {
                path.jump = path.jump.or(Some(way.node));
            }
            match way.kin {
                // What called the program is asked by the search for the call itself.
                Kin::Call if frame != 0 => {}
                Kin::Call if ways.is_unknown(way.node) => {
                    self.later.push_back((frame, way.node, fact, path));
                }
                Kin::Call => {
                    if ways.open(way.node) {
                        // The block does not say which program it calls.
                        path.jump = path.jump.or(Some(way.node));
                    }
                    self.arrive(frame, way.node, fact, path);
                }
                Kin::Step if ways.is_unknown(way.node) && ways.bodies(way.node).is_empty() => {
                    self.later.push_back((frame, way.node, fact, path));
                }
                Kin::Step => {
                    if ways.bodies(way.node).is_empty() {
                        self.arrive(frame, way.node, fact, path);
                        continue;
                    }
                    path.sure = false;
                    if ways.passes(way.node) {
                        self.arrive(frame, way.node, fact, path);
                    }
                    for body in ways.bodies(way.node) {
                        self.ask(frame, *body, way.node, fact, path);
                    }
                }
                Kin::Through(body) => {
                    path.sure = false;
                    self.ask(frame, body, way.node, fact, path);
                }
            }
        }
    }

    /// Asks a called program what holds where it comes back.
    fn ask(&mut self, frame: usize, body: usize, node: usize, fact: Fact, path: Path) {
        let ask = match fact {
            Fact::Both(chosen) => Ask::Both(chosen),
            Fact::Tap(_) => Ask::Tap,
            Fact::Word(_, chosen) => Ask::Word(chosen),
        };
        let asker = Asker {
            frame,
            node,
            fact,
            path,
        };
        let known = self.asked.get(&(body, ask)).copied();
        let asked = known.unwrap_or_else(|| {
            let runs = path.runs.or(self.frames[frame].runs);
            self.frames.push(Frame::new(Some(body), runs));
            self.asked.insert((body, ask), self.frames.len() - 1);
            self.frames.len() - 1
        });
        self.frames[asked].askers.push(asker);
        if known.is_none() {
            let fact = match ask {
                Ask::Both(chosen) => Fact::Both(chosen),
                Ask::Tap => Fact::Tap(Known::Callers),
                Ask::Word(chosen) => Fact::Word(Known::Callers, chosen),
            };
            let ways = self.search.ways;
            for end in ways.body(body).ends.iter() {
                self.arrive(asked, *end, fact, Path::HERE);
            }
            return;
        }
        // It was asked before: the answers so far. The later ones reach every asker.
        for (fact, path) in self.frames[asked].exits.clone() {
            self.answer(asker, fact, path);
        }
        if let Some((tap, path)) = self.frames[asked].tap {
            self.found_tap(asker, tap, path);
        }
        if self.frames[asked].askers.len() == 1 {
            for (word, path) in self.frames[asked].words.clone() {
                self.found_word(asker, word, path);
            }
        }
    }

    /// The start of a called program: what is still to be found was in force at every call.
    fn leave(&mut self, frame: usize, fact: Fact, path: Path) {
        self.frames[frame].exits.push((fact, path));
        for asker in self.frames[frame].askers.clone() {
            self.answer(asker, fact, path);
        }
    }

    /// Goes on at the block that called a program with what the program did not settle.
    fn answer(&mut self, asker: Asker, fact: Fact, path: Path) {
        let fact = match (fact, asker.fact) {
            (Fact::Word(Known::Callers, chosen), Fact::Word(tap, _)) => Fact::Word(tap, chosen),
            (Fact::Tap(Known::Callers), asked) => asked,
            (other, _) => other,
        };
        let path = asker.path.and(path);
        self.arrive(asker.frame, asker.node, fact, path);
    }

    /// A tap for the word the caller has.
    fn found_tap(&mut self, asker: Asker, tap: usize, path: Path) {
        if let Fact::Tap(word) = asker.fact {
            self.hit(
                asker.frame,
                word,
                Known::Here(Some(tap)),
                asker.path.and(path),
            );
        }
    }

    /// A word for the tap the caller has.
    fn found_word(&mut self, asker: Asker, word: At, path: Path) {
        if let Fact::Word(tap, _) = asker.fact {
            self.hit(asker.frame, Known::Here(word), tap, asker.path.and(path));
        }
    }

    /// A word and a tap that belong together.
    fn hit(&mut self, frame: usize, word: Known<At>, tap: Known<Option<usize>>, path: Path) {
        self.outcome.found = true;
        // Up through the calls until both are known; one step per call.
        let mut open = vec![(frame, word, tap, path)];
        while let Some((frame, word, tap, path)) = open.pop() {
            match (word, tap) {
                (Known::Here(word), Known::Here(tap)) => {
                    if self.search.marked.insert((word, tap.is_some())) {
                        let path = Path {
                            runs: path.runs.or(self.frames[frame].runs),
                            ..path
                        };
                        self.search.hits.push((word, tap, path));
                    }
                }
                (Known::Callers, Known::Here(Some(tap))) => {
                    if self.frames[frame].tap.is_some() {
                        continue;
                    }
                    self.frames[frame].tap = Some((tap, path));
                    for asker in &self.frames[frame].askers {
                        if let Fact::Tap(word) = asker.fact {
                            let path = asker.path.and(path);
                            open.push((asker.frame, word, Known::Here(Some(tap)), path));
                        }
                    }
                }
                (Known::Here(word), Known::Callers) => {
                    if self.frames[frame]
                        .words
                        .iter()
                        .any(|(known, _)| *known == word)
                    {
                        continue;
                    }
                    self.frames[frame].words.push((word, path));
                    // One tap is enough for a word: the first caller's.
                    if let Some(asker) = self.frames[frame].askers.first() {
                        if let Fact::Word(tap, _) = asker.fact {
                            let path = asker.path.and(path);
                            open.push((asker.frame, Known::Here(word), tap, path));
                        }
                    }
                }
                _ => {}
            }
        }
    }

    /// The words of the block that are wanted, the last one first, and whether they end the way.
    fn words_at(&self, node: usize, chosen: Chosen) -> (Vec<(At, bool)>, bool) {
        let mut out = Vec::new();
        let words = self.search.words.get(&node).map_or(&[][..], Vec::as_slice);
        for (place, word) in words.iter().enumerate().rev() {
            let (one, end) = if word.plain && !chosen {
                // No choice stands between here and the tap: this is the speed of its spindle.
                (self.pass.wants_its_spindle(), !word.optional)
            } else {
                self.pass.wanted.judge(word)
            };
            if one {
                out.push(((node, place), !word.optional));
            }
            if end {
                return (out, true);
            }
        }
        (out, false)
    }

    /// Whether a word of the block leaves open which one is in force ([`Wanted::Main`]).
    fn doubts(&self, node: usize, chosen: Chosen) -> bool {
        let mut words = self.search.words.get(&node).into_iter().flatten();
        chosen && words.any(|word| self.pass.wanted.doubts(word))
    }

    /// The taps the block puts in force, the last one first, and whether one before it is over.
    fn taps_at(&mut self, node: usize) -> (Vec<(usize, bool)>, bool) {
        let mut out = Vec::new();
        let Some(slot) = self.slot else {
            return (out, true);
        };
        let effects = self.search.effects[slot as usize].get(&node);
        for effect in effects.into_iter().flatten().rev() {
            if let Some(tap) = effect.tap {
                if (self.pass.taps)(&self.search.taps[tap]) {
                    out.push((tap, !effect.optional));
                }
            }
            if !effect.optional {
                return (out, true);
            }
        }
        (out, false)
    }

    /// Whether the block leaves what is in force alone. One that may not run (`/G80`) does not.
    fn keeps(&self, node: usize) -> bool {
        let effects = |slot: Slot| &self.search.effects[slot as usize];
        !self
            .slot
            .is_some_and(|slot| effects(slot).contains_key(&node))
    }

    /// The master spindle on the way back from the block: whether it is settled behind it, and
    /// before it. `None` when the block chooses another one, so the way does not lead to the tap.
    fn chosen(&self, node: usize, chosen: Chosen, own: bool) -> Option<Chosen> {
        let Some(master) = self.pass.master.filter(|_| !chosen && !own) else {
            return Some(chosen);
        };
        match self.search.masters.get(&node) {
            Some((bit, _)) if *bit == master => Some(true),
            Some((_, false)) => None,
            _ => Some(false),
        }
    }

    /// Whether a word of the block can be in force when the tap runs with its master spindle.
    fn fits(&self, node: usize, chosen: Chosen) -> bool {
        // A block that nothing reaches has none: the one the machine starts with.
        let held = (self.search.held[node] & !ways::REACHED) >> FIRST;
        let has = |master: usize| held == 0 || held & (1 << (master - FIRST)) != 0;
        chosen || self.pass.master.is_none_or(has)
    }

    /// Reads a block on the way back: `fact` is what is to be found when it has run.
    fn arrive(&mut self, frame: usize, node: usize, fact: Fact, path: Path) {
        let either = matches!(self.pass.wanted, Wanted::MainPlain(_, true));
        let with = |sure: bool| Path {
            sure: path.sure && sure && !either,
            ..path
        };
        let behind = Path { own: false, ..path };
        let most = STEPS.max(self.search.ways.end() * STEPS_A_BLOCK);
        let lost = self.steps > most;
        let fact = match fact {
            Fact::Tap(_) => fact,
            Fact::Both(chosen) | Fact::Word(_, chosen) => {
                let Some(chosen) = self.chosen(node, chosen, path.own) else {
                    return;
                };
                match fact {
                    Fact::Word(tap, _) => Fact::Word(tap, chosen),
                    _ => Fact::Both(chosen),
                }
            }
        };
        match fact {
            Fact::Both(chosen) => {
                let (mut words, set) = self.words_at(node, chosen);
                words.retain(|_| self.fits(node, chosen));
                let (taps, over) = self.taps_at(node);
                for (word, word_sure) in &words {
                    let word = Known::Here(*word);
                    for (tap, tap_sure) in &taps {
                        let path = with(*word_sure && *tap_sure);
                        self.hit(frame, word, Known::Here(Some(*tap)), path);
                    }
                    if !over {
                        let path = with(*word_sure && self.keeps(node));
                        self.open.push((frame, node, Fact::Tap(word), path));
                    }
                }
                if !set {
                    if let Some((tap, sure)) = taps.first() {
                        let fact = Fact::Word(Known::Here(Some(*tap)), chosen);
                        let path = Path {
                            own: false,
                            ..with(*sure && words.is_empty())
                        };
                        self.open.push((frame, node, fact, path));
                    }
                }
                if !set && !over {
                    let sure = words.is_empty() && self.keeps(node) && !self.doubts(node, chosen);
                    let path = Path {
                        sure: behind.sure && sure,
                        ..behind
                    };
                    self.open.push((frame, node, fact, path));
                }
            }
            Fact::Tap(word) => {
                let with = |sure: bool| Path {
                    late: true,
                    ..with(sure)
                };
                let (taps, over) = self.taps_at(node);
                if let Some((tap, sure)) = taps.first() {
                    self.hit(frame, word, Known::Here(Some(*tap)), with(*sure));
                } else if lost {
                    // Too many ways: any tap may belong to the word.
                    let any = self
                        .search
                        .taps
                        .iter()
                        .position(|tap| (self.pass.taps)(tap));
                    if let Some(tap) = any {
                        let path = Path {
                            lost: true,
                            ..with(false)
                        };
                        self.hit(frame, word, Known::Here(Some(tap)), path);
                    }
                    return;
                }
                if !over {
                    let path = with(self.keeps(node));
                    self.open.push((frame, node, fact, path));
                }
            }
            Fact::Word(tap, chosen) => {
                let (mut words, set) = self.words_at(node, chosen);
                words.retain(|_| self.fits(node, chosen));
                for (word, sure) in &words {
                    self.hit(frame, Known::Here(*word), tap, with(*sure));
                }
                if !set {
                    let path = Path {
                        sure: behind.sure && words.is_empty() && !self.doubts(node, chosen),
                        ..behind
                    };
                    self.open.push((frame, node, fact, path));
                }
            }
        }
    }
}

impl Frame {
    fn new(body: Option<usize>, runs: Option<usize>) -> Frame {
        Frame {
            body,
            runs,
            askers: Vec::new(),
            exits: Vec::new(),
            tap: None,
            words: Vec::new(),
        }
    }
}
