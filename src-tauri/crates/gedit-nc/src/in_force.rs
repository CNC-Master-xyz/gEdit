//! What is in force at a block when the program comes to it another way than from the block
//! written above it: over a jump, at the start of a loop that runs again, in a called program,
//! behind a block that may be skipped.
//!
//! The position commands judge a program in written order. [`InForce::read`] follows every other
//! way ([`crate::ways`]) from where it leaves the text until the same is in force as in written
//! order, and keeps what differs in between ([`InForce::at`]). A command asks there before it
//! changes a block: one that would be left alone with what another way brings must not change.
//!
//! Kept beside the modal state is whether a rotary axis stands turned. A code the database does not
//! know is no state, because nobody can say when it ends: [`InForce::unknown_to`] only tells
//! whether the program can come from such a code to a block. A jump whose target the text does not
//! say is in [`InForce::lost`].

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::rc::Rc;

use crate::block::{self, BlockLine};
use crate::code_entry::{self, CodeEntries, CodeEntry};
use crate::data_entry::DataEntry;
use crate::decimal::Decimal;
use crate::geom;
use crate::json::Json;
use crate::lex::{self, CompiledProfile, Kind, LineState, Token};
use crate::modal::{self, FeedModeTracker, ModalInterpreter, Rotary, RotaryState};
use crate::path;
use crate::run;
use crate::ways::{self, Kin, Way, Ways, WaysReader};

/// The blocks a run reads again on other ways, beside twice its length.
const READS: usize = 60_000;
/// The blocks a run passes on other ways, beside ten times its length.
const STEPS: usize = 2_000_000;
/// The blocks [`InForce::stands`] looks at in one run; behind that it answers `None`.
const SEARCH: usize = 400_000;
/// The blocks one [`InForce::back`] or [`InForce::ahead`] looks at.
const WALK: usize = 20_000;
/// A state that is longer by this than every one of the written order grows with each pass: the
/// program is given up, or the walk would never come to an end.
const GROWN: usize = 4_000;
/// How deep macro calls can stand in each other, modal ones counted (0i-F, B-64604EN, p. 356); a
/// loop that switches one on with every pass stops the control there.
const CALLS: usize = 5;

/// What is in force at one point of the program, as far as a position command asks.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Held {
    pub distance: String,
    pub units: String,
    pub plane: String,
    pub diameter: String,
    /// The codes of the open frames, the innermost last.
    pub frames: Vec<String>,
    /// The code that selected the machine's coordinate system, or one nobody can tell.
    pub system: Option<String>,
    pub tcp: bool,
    /// The cycle that runs at every position.
    pub cycle: Option<String>,
    /// The codes that call a macro behind every position (`G66`, Okuma `MODIN`), the last one last.
    pub called: Vec<String>,
    pub rotary: BTreeMap<String, Rotary>,
    /// A code turned the rotary axes to an angle it computes (`CYCLE800`, `PLANE … TURN`).
    pub swung: bool,
    /// The arc direction (`G2`), while one is in force.
    pub arc: Option<String>,
    /// The side of the radius compensation (`G41`), while one is in force.
    pub side: Option<String>,
}

impl Held {
    /// The rotary axes that stand turned, or whose angle is not known.
    pub fn turned(&self) -> impl Iterator<Item = &str> {
        let turned = |state: &Rotary| matches!(state, Rotary::Turned | Rotary::Unknown);
        self.rotary
            .iter()
            .filter(move |(_, state)| turned(state))
            .map(|(axis, _)| axis.as_str())
    }
}

impl Held {
    /// The values that differ from the ones of `other`, a bit for each.
    fn unlike(&self, other: &Held) -> u16 {
        let turned = |held: &Held| -> Vec<String> { held.turned().map(str::to_string).collect() };
        let bits = [
            self.distance != other.distance,
            self.units != other.units,
            self.plane != other.plane,
            self.diameter != other.diameter,
            self.frames != other.frames,
            self.system != other.system,
            self.tcp != other.tcp,
            self.cycle != other.cycle,
            turned(self) != turned(other),
            self.swung != other.swung,
            self.arc != other.arc,
            self.side != other.side,
            self.called != other.called,
        ];
        let bits = bits.iter().enumerate();
        bits.fold(0, |out, (at, bit)| out | (u16::from(*bit) << at))
    }
}

/// A code the database does not know, and its line.
pub type Unknown = (String, i64);

/// The states before and behind a block on another way, the block that way leaves the text at, and
/// whether it is there only if the program starts again.
#[derive(Clone, Copy, Debug)]
struct Seen {
    before: u32,
    after: u32,
    from: u32,
    again: bool,
}

/// What is in force at a block the program reaches another way.
#[derive(Clone, Debug)]
pub struct Other {
    /// Where the program comes from, for a message: `line 5 (IF[#1EQ1]GOTO9)`.
    pub origin: String,
    /// Before the block and after its own codes.
    pub before: Rc<Held>,
    pub after: Rc<Held>,
    /// A program that nothing in the file calls ends in `M99` with this in force. Nobody can tell
    /// whether it starts again, is called from another file, or runs once.
    pub again: bool,
}

/// A jump whose target the text does not say.
#[derive(Clone, Debug)]
pub struct Lost {
    pub line: i64,
    pub text: String,
    /// The lines it may go to.
    pub reach: std::ops::RangeInclusive<i64>,
}

/// The program on its other ways.
#[derive(Default)]
pub struct InForce<'a> {
    first: i64,
    /// The block of every line, while the program has another way than the written order.
    blocks: Vec<u32>,
    /// By block: the states before and after it, and the block the way leaves the text at.
    others: HashMap<u32, Vec<Seen>>,
    states: Vec<Rc<Held>>,
    main: Vec<(u32, u32)>,
    starts: Vec<i64>,
    /// The text of a line the program leaves.
    texts: HashMap<i64, String>,
    arrivals: Arrivals,
    pub lost: Vec<Lost>,
    /// The program has too many ways to follow them all.
    pub gave_up: bool,
    /// The codes the database does not know.
    codes: Vec<Unknown>,
    /// The lines that start with a word that may be such a code (`FUNCTION`).
    keywords: Vec<i64>,
    /// The lines the written order does not lead to, in a program without another way.
    cuts: Vec<i64>,
    ways: Ways,
    next: Next,
    /// By line: a block the text above it does not lead to (behind `M30`, behind `ELSE`), and what
    /// is in force where the program first comes to it. The walk of a command takes the modes from
    /// there ([`ModalInterpreter::restore_modes`]), as the written order does here.
    pub enters: HashMap<i64, ModalInterpreter<'a>>,
    /// The lines of [`InForce::enters`] where something else is in force than the lines above say.
    pub misread: BTreeSet<i64>,
    /// By block, and how many blocks [`InForce::stands`] has looked at.
    moves: Vec<Moves>,
    searched: Cell<usize>,
}

impl<'a> InForce<'a> {
    /// Reads `lines`, the whole program as far as it is known; the first one has the number
    /// `first`.
    pub fn read(
        cp: &'a CompiledProfile,
        entries: &Rc<CodeEntries<'a>>,
        lines: &[&str],
        first: i64,
    ) -> InForce<'a> {
        if let Some(plain) = in_order(cp, entries, lines, first) {
            return plain;
        }
        let mut reader = Reader::new(cp, entries, lines, first);
        reader.read();
        reader.follow();
        reader.finish()
    }

    /// The program has no other way than the one written.
    pub fn is_plain(&self) -> bool {
        self.blocks.is_empty()
    }

    /// The other ways to the block of `line` on which something else is in force there than in
    /// written order.
    pub fn at(&self, line: i64) -> Vec<Other> {
        let place = usize::try_from(line - self.first).ok();
        let Some(node) = place.and_then(|at| self.blocks.get(at)) else {
            return Vec::new();
        };
        let found = self.others.get(node).map_or(&[][..], Vec::as_slice);
        found
            .iter()
            .map(|seen| Other {
                origin: self.origin(self.starts[seen.from as usize]),
                before: Rc::clone(&self.states[seen.before as usize]),
                after: Rc::clone(&self.states[seen.after as usize]),
                again: seen.again,
            })
            .collect()
    }

    /// What is in force in written order: before the block of `line`, and after its codes.
    pub fn written(&self, line: i64) -> Option<(&Held, &Held)> {
        let place = usize::try_from(line - self.first).ok()?;
        let (before, after) = self.main[*self.blocks.get(place)? as usize];
        Some((
            self.states[before as usize].as_ref(),
            self.states[after as usize].as_ref(),
        ))
    }

    /// The warning where a run changes the block of `line`, and a program that may start again would
    /// bring something else to it ([`Other::again`]).
    pub fn again_note(&self, line: i64, other: &Other) -> String {
        let here = self.written(line);
        let (_, here) = here.unzip();
        let there = &other.after;
        let still = |codes: &[String]| codes.last().map(|code| format!("with {code} still on"));
        let what = here.and_then(|here| {
            if there.distance != here.distance {
                let code = match there.distance.as_str() {
                    "incremental" => "under G91",
                    "absolute" => "under G90",
                    _ => "in another distance mode",
                };
                return Some(code.to_string());
            }
            if there.frames != here.frames && !there.frames.is_empty() {
                return still(&there.frames);
            }
            if there.called != here.called && !there.called.is_empty() {
                return still(&there.called);
            }
            if there.cycle != here.cycle {
                if let Some(cycle) = &there.cycle {
                    return Some(format!("with {cycle} still on"));
                }
            }
            if there.plane != here.plane {
                return Some(format!("in the plane {}", there.plane));
            }
            if there.units != here.units {
                let units = if there.units == "inch" {
                    "in inches"
                } else {
                    "in millimetres"
                };
                return Some(units.to_string());
            }
            let turned = there
                .turned()
                .find(|axis| !here.turned().any(|turned| turned == *axis));
            turned.map(|axis| format!("with {axis} turned"))
        });
        let what = what.unwrap_or_else(|| "with other modes than the lines above have".to_string());
        format!(
            "The program that holds this block ends in {} {what}, and nothing in this file calls it. If it starts again there, or is called again from another file, this block runs that way, others of this run may too, and the change may be wrong there. If that can happen, set the modes at the start of the program.",
            other.origin
        )
    }

    /// Behind the codes of the block of `line` the same modes, plane, units and frame are in force
    /// on the way `other` as in written order, and with `cycles` the same running cycle: it
    /// decides what a word on the tool axis is.
    pub fn same_modes(&self, line: i64, other: &Other, cycles: bool) -> bool {
        self.written(line).is_none_or(|(_, after)| {
            let other = &other.after;
            after.distance == other.distance
                && after.units == other.units
                && after.plane == other.plane
                && after.diameter == other.diameter
                && after.frames == other.frames
                && after.system == other.system
                && after.tcp == other.tcp
                && after.called == other.called
                && (!cycles || after.cycle == other.cycle)
        })
    }

    /// The first of the rotary `axes` that stands turned (or at an angle nobody knows) at the
    /// block of `line` on the way `other`, and does not in written order.
    pub fn turned_on(&self, line: i64, other: &Other, axes: &BTreeSet<String>) -> Option<String> {
        let (before, after) = self.written(line)?;
        let turned = |held: &Held, axis: &str| held.turned().any(|turned| turned == axis);
        let new = |axis: &&String| {
            let there = turned(&other.before, axis) || turned(&other.after, axis);
            let swung = other.before.swung && !before.swung;
            // Turned in written order too: the command has judged that, except where tool centre
            // point control is on there and off here.
            let judged = !after.tcp && (turned(before, axis) || turned(after, axis));
            (there || swung) && !judged
        };
        axes.iter().find(new).cloned()
    }

    /// The arc direction (for an arc) or the side of the radius compensation in force at the block
    /// of `line` on the way `other`, where it is not the one of the written order.
    pub fn swapped_on(&self, line: i64, other: &Other, arc: bool) -> Option<String> {
        let (_, after) = self.written(line)?;
        if arc && other.after.arc != after.arc {
            return other.after.arc.clone().or_else(|| after.arc.clone());
        }
        if other.after.side != after.side {
            return other.after.side.clone().or_else(|| after.side.clone());
        }
        None
    }

    /// Reads the lines that start with a word the lexer has no code for (`FUNCTION PARAXMODE`), so
    /// that [`InForce::unknown_to`] knows the ones the database does not.
    pub fn read_keywords(
        &mut self,
        context: &'a Json,
        cp: &'a CompiledProfile,
        entries: &Rc<CodeEntries<'a>>,
        lines: &[&str],
    ) {
        if self.keywords.is_empty() {
            return;
        }
        let entries = Rc::clone(entries);
        let mut tracker = path::PathTracker::with_entries(context, cp, entries, false, false);
        geom::ensure_data(&mut tracker);
        let mut known: HashMap<&str, Option<String>> = HashMap::new();
        for number in std::mem::take(&mut self.keywords) {
            let text = lines[(number - self.first) as usize].trim();
            let found = known.entry(text).or_insert_with(|| {
                let (_, step) = tracker.line(text, number, None, false);
                geom::unknown_code(&step, &tracker)
            });
            if let Some(word) = found {
                if !self.codes.iter().any(|(_, line)| *line == number) {
                    self.codes.push((word.clone(), number));
                }
            }
        }
    }

    /// The first code outside the selection `from` to `to` that the database does not know and that
    /// is read before one of the changed `lines`: gEdit cannot tell when such a code ends. One
    /// above a program end does not count, nor one in another program, unless a call or a jump
    /// leads from there to the line. `seen` are the codes the command has found itself.
    pub fn unknown_to(
        &self,
        seen: &[Unknown],
        (from, to): (i64, i64),
        lines: &[i64],
    ) -> Option<Unknown> {
        let own = self
            .codes
            .iter()
            .filter(|(_, line)| !seen.iter().any(|(_, known)| known == line));
        let mut codes: Vec<&Unknown> = seen.iter().chain(own).collect();
        codes.retain(|(_, line)| *line < from || *line > to);
        codes.sort_by_key(|(_, line)| *line);
        self.leads_from(&codes, lines)
    }

    /// The first of the `codes`, in the order of their lines, that the program runs before one of the
    /// `lines`.
    pub fn leads_from(&self, codes: &[&Unknown], lines: &[i64]) -> Option<Unknown> {
        if self.is_plain() {
            let reaches = |code: i64, line: i64| {
                let cut = self.cuts.partition_point(|cut| *cut <= code);
                code < line && self.cuts.get(cut).is_none_or(|cut| *cut > line)
            };
            let code = codes
                .iter()
                .find(|code| lines.iter().any(|line| reaches(code.1, *line)));
            return code.map(|code| (*code).clone());
        }
        let node = |line: i64| {
            let place = usize::try_from(line - self.first).ok()?;
            self.blocks.get(place).map(|node| *node as usize)
        };
        let wanted: HashSet<usize> = lines.iter().filter_map(|line| node(*line)).collect();
        let mut passed: HashSet<(usize, bool)> = HashSet::new();
        for code in codes {
            let Some(at) = node(code.1) else {
                continue;
            };
            if self.next.leads_to(&self.ways, at, &wanted, &mut passed) {
                return Some((*code).clone());
            }
        }
        None
    }

    /// The jump without a known target that may go to the lines `from` to `to`, or to a line
    /// above them from which the program runs on into them.
    pub fn lost_into(&self, from: i64, to: i64) -> Option<&Lost> {
        self.lost
            .iter()
            .find(|lost| *lost.reach.start() <= to && *lost.reach.end() >= from)
    }

    /// The block at `line` that sends the program somewhere else, for a message.
    pub fn origin(&self, line: i64) -> String {
        match self.texts.get(&line) {
            Some(text) => format!("line {} ({})", line, text),
            None => format!("line {}", line),
        }
    }

    /// Where the program comes from when the block of `line` writes positions in one distance mode
    /// in written order and in another one on that way: what stands behind it depends on the way.
    pub fn two_distances(&self, line: i64) -> Option<String> {
        if self.is_plain() {
            return None;
        }
        let (_, here) = self.written(line)?;
        let others = self.at(line).into_iter();
        let mut others = others.filter(|other| !other.again);
        let other = others.find(|other| other.after.distance != here.distance);
        other.map(|other| other.origin)
    }

    /// The blocks that write the position `axis` has when the program comes to `line` by a jump, a
    /// loop or a call, `from` to `to` being the selection. A distance in the selection moves with
    /// it, so the search goes on behind it. With `both` a block of the selection that writes `X` or
    /// `Y` gets the other one too. The command has `added` a word of an axis on these lines. `None`
    /// where the text does not say.
    pub fn stands(
        &self,
        line: i64,
        axis: &str,
        (from, to): (i64, i64),
        both: bool,
        added: &BTreeSet<(i64, &str)>,
    ) -> Option<Sources> {
        let bit = bit_of(axis);
        let count = self.moves.len();
        let node = *self.blocks.get(usize::try_from(line - self.first).ok()?)? as usize;
        let mut out = Sources::default();
        let mut seen: HashSet<(usize, bool)> = HashSet::new();
        // Blocks behind which the position is asked for; with `true` behind their own words and
        // before the program they call.
        let mut open: Vec<(usize, bool)> = Vec::new();
        let ends = |body: usize, open: &mut Vec<(usize, bool)>| {
            open.extend(self.ways.body(body).ends.iter().map(|end| (*end, false)));
        };
        let behind = |way: Way, open: &mut Vec<(usize, bool)>| match way.kin {
            Kin::Through(body) => ends(body, open),
            kin => open.push((way.node, kin == Kin::Call)),
        };
        for way in self.ways.again(node) {
            if !self.next.starts_again(way.node, node) {
                behind(way, &mut open);
            }
        }
        while let Some((at, calling)) = open.pop() {
            if !seen.insert((at, calling)) {
                continue;
            }
            self.searched.set(self.searched.get() + 1);
            if self.searched.get() > SEARCH || self.ways.is_unknown(at) {
                return None;
            }
            if !calling && at < count && !self.ways.bodies(at).is_empty() {
                // The program it calls has come back.
                for body in self.ways.bodies(at) {
                    ends(*body, &mut open);
                }
                if !self.ways.passes(at) {
                    continue;
                }
            }
            if at < count {
                let moves = self.moves[at];
                let line = self.starts[at];
                let inside = (from..=to).contains(&line);
                if moves.unread || self.ways.open(at) || !self.is_simple(at, moves.cycle, axis) {
                    return None;
                }
                let plane = both && inside && bit != bit_of("Z") && moves.words & 3 != 0;
                let new = moves.words & bit == 0 && added.contains(&(line, axis));
                if new {
                    out.inside.insert(line);
                    if !moves.optional {
                        continue;
                    }
                } else if moves.words & bit != 0 || plane {
                    let by = moves.by & bit != 0 || self.is_by(at)?;
                    match (by, inside) {
                        (true, false) => return None,
                        (true, true) => out.by = true,
                        (false, true) => {
                            out.inside.insert(line);
                        }
                        (false, false) => {
                            out.outside.insert(line);
                        }
                    }
                    if !by && !moves.optional {
                        continue;
                    }
                }
                if moves.shifts {
                    return None;
                }
                if at == 0 || self.ways.is_entry(at) {
                    out.start = true;
                }
            }
            let mut before = self.ways.before(at).peekable();
            if before.peek().is_none() && at < count {
                out.start = true;
            }
            for way in before {
                if !self.next.starts_again(way.node, at) {
                    behind(way, &mut open);
                }
            }
        }
        Some(out)
    }

    /// Walks back from the block of `line` over every way the program comes to it, the written order
    /// too. `visit` gets the line of each block, or `None` at the start of a program, with the
    /// state it has been reached in, and gives the states to walk on in, none where the way is at its
    /// end. A call whose program stands in the file is visited in front of that program. Answers
    /// whether every way was walked.
    pub fn back(
        &self,
        line: i64,
        state: usize,
        visit: &mut dyn FnMut(Option<i64>, usize) -> Vec<usize>,
    ) -> bool {
        let Some(node) = self.node_of(line) else {
            return false;
        };
        let count = self.moves.len();
        let mut seen: HashSet<(usize, bool, usize)> = HashSet::new();
        // Blocks to visit; with `true` before the program they call.
        let mut open: Vec<(usize, bool, usize)> = Vec::new();
        let before = |node: usize, state: usize, open: &mut Vec<(usize, bool, usize)>| {
            let mut some = false;
            for way in self.ways.before(node) {
                some = true;
                if self.next.starts_again(way.node, node) {
                    continue;
                }
                match way.kin {
                    Kin::Through(body) => {
                        let ends = self.ways.body(body).ends.iter();
                        open.extend(ends.map(|end| (*end, false, state)));
                    }
                    kin => open.push((way.node, kin == Kin::Call, state)),
                }
            }
            some && !(node < count && self.ways.is_entry(node))
        };
        if !before(node, state, &mut open) {
            visit(None, state);
        }
        while let Some((at, calling, state)) = open.pop() {
            if !seen.insert((at, calling, state)) {
                continue;
            }
            if seen.len() > WALK || self.ways.is_unknown(at) {
                return false;
            }
            if at >= count {
                before(at, state, &mut open);
                continue;
            }
            if !calling && !self.ways.bodies(at).is_empty() {
                for body in self.ways.bodies(at) {
                    let ends = self.ways.body(*body).ends.iter();
                    open.extend(ends.map(|end| (*end, false, state)));
                }
                if !self.ways.passes(at) {
                    continue;
                }
            }
            for state in visit(Some(self.starts[at]), state) {
                if !before(at, state, &mut open) {
                    visit(None, state);
                }
            }
        }
        true
    }

    /// Walks on from the block of `line` over every way the program goes on, as
    /// [`InForce::back`] walks back. A called program may come back to each of its callers.
    pub fn ahead(
        &self,
        line: i64,
        state: usize,
        visit: &mut dyn FnMut(i64, usize) -> Vec<usize>,
    ) -> bool {
        let Some(node) = self.node_of(line) else {
            return false;
        };
        let count = self.moves.len();
        let below = |node: usize| {
            let written = self.next.written.get(node + 1);
            written.is_some_and(|written| *written).then_some(node + 1)
        };
        let steps = |node: usize| self.next.steps.get(&node).into_iter().flatten().copied();
        let through = |node: usize| self.next.through.get(&node).into_iter().flatten().copied();
        let on = |node: usize, state: usize, open: &mut Vec<(usize, usize)>| {
            let bodies = self.ways.bodies(node).iter().copied();
            let bodies = bodies.chain(through(node).map(|(body, _)| body));
            open.extend(bodies.map(|body| (self.ways.body(body).start, state)));
            if self.ways.passes(node) {
                open.extend(steps(node).chain(below(node)).map(|to| (to, state)));
            }
            for start in self.next.ends.get(&node).into_iter().flatten() {
                for caller in self.next.callers.get(start).into_iter().flatten() {
                    let back = steps(*caller).chain(below(*caller));
                    let back = back.chain(through(*caller).map(|(_, to)| to));
                    // A place calls for the block that leads to it, and is an end of its own.
                    let back = back.chain((*caller >= count).then_some(*caller));
                    open.extend(back.map(|to| (to, state)));
                }
            }
        };
        let mut seen: HashSet<(usize, usize)> = HashSet::new();
        let mut open: Vec<(usize, usize)> = Vec::new();
        on(node, state, &mut open);
        while let Some((at, state)) = open.pop() {
            if !seen.insert((at, state)) {
                continue;
            }
            if seen.len() > WALK {
                return false;
            }
            if at >= count {
                on(at, state, &mut open);
                continue;
            }
            for state in visit(self.starts[at], state) {
                on(at, state, &mut open);
            }
        }
        true
    }

    fn node_of(&self, line: i64) -> Option<usize> {
        let place = usize::try_from(line - self.first).ok()?;
        self.blocks.get(place).map(|node| *node as usize)
    }

    /// Whether the block of `line` writes distances on every way (`Some(true)`), on none, or on some
    /// (`None`).
    pub fn writes_distances(&self, line: i64) -> Option<bool> {
        self.is_by(self.node_of(line)?)
    }

    /// Whether the block of `line` writes X or Y: `Some(true)` where it always runs.
    pub fn moves_plane(&self, line: i64) -> Option<bool> {
        let moves = self.moves[self.node_of(line)?];
        (moves.words & 3 != 0).then_some(!moves.optional)
    }

    /// Whether the block of `line` calls a program that this text does not have.
    pub fn calls_away(&self, line: i64) -> bool {
        self.node_of(line).is_some_and(|node| self.ways.open(node))
    }

    /// Whether the block of `line` changes the zero point.
    pub fn sets_zero(&self, line: i64) -> bool {
        self.node_of(line)
            .is_some_and(|node| self.moves[node].shifts)
    }

    /// Nothing is in force at the block on any way that puts the tool elsewhere than its words say.
    /// A `cycle` leaves the tool at another height, over the same point of the plane.
    fn is_simple(&self, node: usize, cycle: bool, axis: &str) -> bool {
        self.held_at(node).all(|held| {
            let over = axis != "Z" && held.plane == "XY";
            (over || !(cycle || held.cycle.is_some()))
                && held.frames.is_empty()
                && held.system.is_none()
                && held.called.is_empty()
        })
    }

    /// Whether the block writes distances; `None` when that depends on the way.
    fn is_by(&self, node: usize) -> Option<bool> {
        let mut by = self
            .held_at(node)
            .map(|held| held.distance == "incremental");
        let first = by.next()?;
        by.all(|other| other == first).then_some(first)
    }

    /// What is in force behind the codes of a block, on every way to it.
    fn held_at(&self, node: usize) -> impl Iterator<Item = &Held> {
        let others = self.others.get(&(node as u32)).into_iter().flatten();
        let states = others.filter(|seen| !seen.again).map(|seen| seen.after);
        std::iter::once(self.main[node].1)
            .chain(states)
            .map(|state| self.states[state as usize].as_ref())
    }

    /// The lines the program does not only come to in written order.
    pub fn joins(&self) -> HashSet<i64> {
        // A jump whose target the program does not have leads nowhere.
        let lines = self.arrivals.to.keys().copied();
        lines
            .filter(|line| self.arrives(*line, i64::MAX, i64::MAX).is_some())
            .collect()
    }

    /// The first line outside `from` to `to` that sends the program to `line`.
    pub fn arrives(&self, line: i64, from: i64, to: i64) -> Option<i64> {
        let outside = |lines: &Vec<i64>| {
            let below = lines.partition_point(|at| *at <= to);
            let first = lines.first().filter(|at| **at < from);
            first.or_else(|| lines.get(below)).copied()
        };
        let (own, places) = self.arrivals.to.get(&line)?;
        let places = places.iter().filter_map(|at| self.arrivals.places.get(at));
        std::iter::once(own).chain(places).filter_map(outside).min()
    }
}

/// The lines that send the program to a line.
#[derive(Debug, Default)]
struct Arrivals {
    /// By line: the lines that name it, and the places many jumps to it go through.
    to: HashMap<i64, (Vec<i64>, Vec<usize>)>,
    /// By place: the lines that go there.
    places: HashMap<usize, Vec<i64>>,
}

/// Whether the word can move an axis.
fn is_axis_word(token: &Token) -> bool {
    let address = token.address.as_deref().unwrap_or("");
    let first = address.bytes().next().map(|b| b.to_ascii_uppercase());
    token.kind == Kind::Word
        && first.is_some_and(|b| b"XYZABCUVW".contains(&b))
        && address[1..].bytes().all(|b| b.is_ascii_digit())
}

/// The words that cannot change what is in force: they only move and give values.
fn plain_letters(cp: &CompiledProfile) -> [bool; 256] {
    let mut plain = [false; 256];
    let rotary = RotaryState::new(&cp.profile);
    for letter in b'A'..=b'Z' {
        let name = (letter as char).to_string();
        let moves = matches!(
            letter,
            b'X' | b'Y'
                | b'Z'
                | b'I'
                | b'J'
                | b'K'
                | b'R'
                | b'F'
                | b'S'
                | b'E'
                | b'U'
                | b'V'
                | b'W'
        );
        if moves && rotary.axis_of(&name).is_none() {
            plain[letter as usize] = true;
            plain[letter.to_ascii_lowercase() as usize] = true;
        }
    }
    for sign in b" \t0123456789.+-" {
        plain[*sign as usize] = true;
    }
    plain
}

/// `N100` in front of a line, and what stands behind it.
fn behind_number(text: &str) -> &str {
    let bare = text.trim_start();
    match bare.strip_prefix(['N', 'n']) {
        Some(rest) => rest.trim_start_matches(|c: char| c.is_ascii_digit()),
        None => bare,
    }
}

/// The start of a line that does more than move by `G0` to `G3`.
fn is_move(text: &str, plain: &[bool; 256]) -> bool {
    let mut rest = behind_number(text).as_bytes();
    if let [b'G' | b'g', tail @ ..] = rest {
        let digits = tail.iter().take_while(|b| b.is_ascii_digit()).count();
        let code = &tail[..digits];
        if !matches!(
            code,
            b"0" | b"1" | b"2" | b"3" | b"00" | b"01" | b"02" | b"03"
        ) || tail.get(digits) == Some(&b'.')
        {
            return false;
        }
        rest = &tail[digits..];
    }
    rest.iter().all(|byte| plain[*byte as usize])
}

/// The answer for a program without a jump, a loop, a call or a block that may be skipped: a first
/// look that reads only the lines that could hold one.
fn in_order<'a>(
    cp: &'a CompiledProfile,
    entries: &Rc<CodeEntries<'a>>,
    lines: &[&str],
    first: i64,
) -> Option<InForce<'a>> {
    let plain = plain_letters(cp);
    let heads = code_letters(entries);
    let mut tracker = FeedModeTracker::with_entries(Rc::clone(entries));
    let mut ways = WaysReader::new(cp);
    let mut state: Option<LineState> = None;
    let mut codes: Vec<Unknown> = Vec::new();
    let mut keywords: Vec<i64> = Vec::new();
    // The lines that are read, by their place among them.
    let mut read: Vec<usize> = Vec::new();
    for (index, text) in lines.iter().enumerate() {
        let open = state.is_some_and(|state| state.continuation || state.comment);
        if !open && is_move(text, &plain) {
            continue;
        }
        let (tokens, next) = lex::tokenize_line(text, cp, state);
        state = Some(next);
        if tokens.iter().any(|token| token.kind == Kind::Skip) {
            return None;
        }
        let mut line = line_of(index, text, tokens, false, &tracker);
        block::read_line(&mut tracker, &mut line, false, false);
        let code = unknown_of(&line, &heads, &tracker);
        codes.extend(code.map(|code| (code, first + index as i64)));
        if geom::may_be_keyword(&line.tokens) {
            keywords.push(first + index as i64);
        }
        ways.add(&[line], entries, false);
        read.push(index);
    }
    let ways = ways.finish(false);
    if (0..=ways.end()).any(|node| ways.again(node).next().is_some()) {
        return None;
    }
    // Behind a program end no line but the first one of another program is left.
    let cut = |node: &usize| ways.before(*node).next().is_none_or(|way| !way.sure);
    let cuts = (1..=read.len()).filter(cut);
    Some(InForce {
        first,
        codes,
        keywords,
        cuts: cuts.map(|node| first + read[node - 1] as i64 + 1).collect(),
        ..InForce::default()
    })
}

/// The lines of a whole program that it does not only come to in written order
/// ([`InForce::joins`]), without what is in force there.
pub fn joins(
    cp: &CompiledProfile,
    entries: &Rc<CodeEntries<'_>>,
    lines: &[&str],
    first: i64,
) -> HashSet<i64> {
    if in_order(cp, entries, lines, first).is_some() {
        return HashSet::new();
    }
    let mut tracker = FeedModeTracker::with_entries(Rc::clone(entries));
    let mut ways = WaysReader::new(cp);
    let mut state: Option<LineState> = None;
    for (index, text) in lines.iter().enumerate() {
        let (tokens, next) = lex::tokenize_line(text, cp, state);
        state = Some(next);
        let mut line = line_of(index, text, tokens, false, &tracker);
        block::read_line(&mut tracker, &mut line, false, false);
        ways.add(&[line], entries, false);
    }
    let ways = ways.finish(false);
    let joins = (0..lines.len()).filter(|node| ways.again(*node).next().is_some());
    joins.map(|node| first + node as i64).collect()
}

/// The letters of the codes that move (`G`): an unknown one may change how the positions after it
/// are read. An unknown `M` code is one of the machine's own functions, also where a tool change
/// (`M6`) counts as a move.
fn code_letters(entries: &CodeEntries<'_>) -> HashSet<String> {
    let codes = entries.json().iter();
    codes
        .filter(|entry| entry.get("group").as_str() == Some("motion"))
        .filter_map(|entry| {
            let code = entry.get("code").as_str()?.to_uppercase();
            let head: String = code.chars().take_while(|c| c.is_alphabetic()).collect();
            let rest = &code[head.len()..];
            let word = !head.is_empty() && rest.starts_with(|c: char| c.is_ascii_digit());
            (word && head != "M").then_some(head)
        })
        .collect()
}

/// The code of a line that the database does not know, where it may change how positions are read.
fn unknown_of(
    line: &BlockLine,
    heads: &HashSet<String>,
    tracker: &FeedModeTracker<'_>,
) -> Option<String> {
    line.tokens.iter().find_map(|token| {
        let address = token.address.as_deref()?.to_uppercase();
        let value = token.value_text.as_deref().unwrap_or("");
        let code = token.kind == Kind::Word
            && heads.contains(&address)
            && !value.is_empty()
            && !modal::is_assignment(token)
            && tracker.entry(&format!("{address}{value}")).is_none();
        code.then(|| lex::py_strip(&token.text).to_string())
    })
}

fn line_of<'a, 'l>(
    index: usize,
    text: &'l str,
    tokens: Vec<Token>,
    head: bool,
    tracker: &FeedModeTracker<'a>,
) -> BlockLine<'a, 'l> {
    BlockLine {
        index,
        text,
        entries: block::block_entries(&tokens, tracker),
        tokens,
        head,
        written: Vec::new(),
        owners: HashMap::new(),
    }
}

/// What a block does to the position, a bit each for `X`, `Y` and `Z`.
#[derive(Clone, Copy, Debug, Default)]
struct Moves {
    /// The axes it writes, and those it writes as a distance (`U5.`, `IX+5`).
    words: u8,
    by: u8,
    /// Where the tool stands behind it is not in the text: a return to the reference point, a
    /// pattern of holes, a program of another file.
    unread: bool,
    /// It defines or calls a cycle, which ends over the point it was called at.
    cycle: bool,
    /// The coordinates count from another point behind it (`G55`).
    shifts: bool,
    /// It may not run (`/`, behind an `IF`).
    optional: bool,
}

/// The bit of an axis in [`Moves`].
fn bit_of(axis: &str) -> u8 {
    match axis {
        "X" => 1,
        "Y" => 2,
        "Z" => 4,
        _ => 0,
    }
}

/// Reads the axis words of `text`, a line without its comments. `twins` are the letters that write
/// a distance (`U` for `X`).
fn moves_in(text: &str, twins: &[(u8, u8)], out: &mut Moves) {
    let bytes = text.as_bytes();
    let letter = |at: usize| bytes.get(at).map_or(0, |b| b.to_ascii_uppercase());
    let word = |at: usize| letter(at).is_ascii_alphabetic() || letter(at) == b'_';
    let mut quoted = false;
    for at in 0..bytes.len() {
        quoted ^= letter(at) == b'"';
        // `WHILE`, `UNTIL`: a word, not the axis `W` or `U`.
        let named = letter(at + 1).is_ascii_alphabetic() && letter(at + 2).is_ascii_alphabetic();
        if quoted || named {
            continue;
        }
        let twin = twins.iter().find(|(twin, _)| *twin == letter(at));
        let bit = match letter(at) {
            b'X' => 1,
            b'Y' => 2,
            b'Z' => 4,
            _ => twin.map_or(0, |(_, bit)| *bit),
        };
        // `IX+5`: a distance. `MAX`: no axis.
        let mut by = at > 0 && letter(at - 1) == b'I' && !(at > 1 && word(at - 2));
        if bit == 0 || (at > 0 && word(at - 1) && !by) {
            continue;
        }
        let mut next = at + 1;
        while letter(next) == b' ' {
            next += 1;
        }
        match letter(next) {
            b'0'..=b'9' | b'+' | b'-' | b'.' | b'#' | b'[' => {}
            b'=' => {
                // `X=IC(5)`, `X=AC(5)`: the function says how the value counts.
                let rest = text[next + 1..].trim_start();
                let named = rest.starts_with(|c: char| c.is_ascii_alphabetic());
                let own =
                    rest.starts_with(['R', 'V']) && !rest[1..].starts_with(char::is_alphabetic);
                by |= rest.starts_with("IC(");
                out.unread |= named && !own && !by && !rest.starts_with("AC(");
            }
            _ => out.unread = true,
        }
        out.words |= bit;
        if by || twin.is_some() {
            out.by |= bit;
        }
    }
    // Klartext polar words; `X1=` may be another axis than `X`.
    let upper = text.to_ascii_uppercase();
    let polar = [
        "PR+", "PR-", "PA+", "PA-", "LP ", "CP ", "CC ", "AP=", "RP=",
    ];
    out.unread |= polar.iter().any(|word| upper.contains(word));
    let numbered = |at: usize| {
        b"XYZ".contains(&letter(at)) && {
            let mut next = at + 1;
            while letter(next).is_ascii_digit() {
                next += 1;
            }
            next > at + 1 && letter(next) == b'='
        }
    };
    out.unread |= (0..bytes.len()).any(numbered);
}

/// Whether a block with this code leaves the tool somewhere the axis words do not say. A code with
/// words that are data (`G4 X2.`) moves nothing.
fn is_unread(entry: &CodeEntry<'_>) -> bool {
    let sets = |key: &&str| !entry.sets.get(key).is_null();
    let own = |key: &&str| !entry.json.get(key).is_null();
    // `G0` to `G3` of some controls end a frame (`G12.1` of Mazak, Brother, Okuma) and go to the
    // point they write. A block above, inside that frame, is not read ([`InForce::is_simple`]).
    let motion = entry.json.get("group").as_str() == Some("motion");
    let ends = motion && modal::frame_of(entry.json) == Some("close");
    if own(&"frame") && !ends {
        return true;
    }
    let keys = ["frameWithoutValues", "shift", "pole", "positionsRotary"];
    keys.iter().any(own)
        || ["home"].iter().any(sets)
        || entry.may_stop_short
        || entry.axis_words == Some("machine")
        || entry.json.get("group").as_str() == Some("contour")
        || (is_cycle(entry) && leaves_point(entry))
}

/// Whether the code defines or calls a cycle.
fn is_cycle(entry: &CodeEntry<'_>) -> bool {
    let sets = |key: &&str| !entry.sets.get(key).is_null();
    ["cycle", "callAfterMoves"].iter().any(sets)
        || entry.json.get("group").as_str() == Some("cycle")
}

/// Whether a cycle can end beside the point it is called at, as the walk of a program has it: a
/// circle or a row of holes, a circular pocket.
fn leaves_point(entry: &CodeEntry<'_>) -> bool {
    code_entry::addressed_params_of(entry.json).any(|param| {
        param.get("lengthAlong").as_str() == Some("plane")
            || modal::position_of(param) == Some("other")
    })
}

/// The blocks a position comes from ([`InForce::stands`]).
#[derive(Debug, Default)]
pub struct Sources {
    /// The lines that write it, outside the selection and in it.
    pub outside: BTreeSet<i64>,
    pub inside: BTreeSet<i64>,
    /// A block of the selection moves on from there by a distance.
    pub by: bool,
    /// The program starts without having written it.
    pub start: bool,
}

/// One block of the program.
struct Node {
    moves: Moves,
    /// Its first line and the number of its lines.
    line: usize,
    count: usize,
    state: Option<LineState>,
    /// Nothing in it changes what is in force.
    plain: bool,
    /// The block has a number or a label a jump can name.
    named: bool,
    /// The block may be skipped (`/`).
    skipped: bool,
    /// Its skip mark ([`mark_of`]).
    mark: Option<u8>,
    /// The block stands behind a skip mark or an `IF`: it may not run.
    optional: bool,
    /// The program that starts here gives the modes back at its end (`PROC TASCHE SAVE`).
    saves: bool,
}

/// The block stands on no other way, or the way it stands on brings what the text above says.
const WRITTEN: u32 = u32::MAX;

/// The ways of the program from a block on.
#[derive(Debug, Default)]
struct Next {
    /// The jumps, without the block below.
    steps: HashMap<usize, Vec<usize>>,
    /// Where the program a block calls comes back to, when it is not the block below: the called
    /// program ([`Ways::body`]) and the block.
    through: HashMap<usize, Vec<(usize, usize)>>,
    /// The written order leads to the block.
    written: Vec<bool>,
    /// By block: the first blocks of the called programs that come back from there.
    ends: HashMap<usize, Vec<usize>>,
    /// By place: the jumps without a known target that go through it.
    lost: BTreeMap<usize, Vec<usize>>,
    /// By the first block of a called program: the blocks that call it.
    callers: HashMap<usize, Vec<usize>>,
    /// The `M99` of a program nothing in the file calls, and the block that program starts with.
    again: Vec<(usize, usize)>,
}

impl Next {
    /// Whether the way from `end` to `start` is one of [`Next::again`].
    fn starts_again(&self, end: usize, start: usize) -> bool {
        self.again.contains(&(end, start))
    }

    /// Whether the program can come from block `code` to one of the blocks `wanted`. The blocks
    /// `passed` are known not to lead there; with `true` a call has led to them, which comes back
    /// to where it was made.
    fn leads_to(
        &self,
        ways: &Ways,
        code: usize,
        wanted: &HashSet<usize>,
        passed: &mut HashSet<(usize, bool)>,
    ) -> bool {
        let below = |node: usize| {
            let below = node + 1;
            self.written
                .get(below)
                .is_some_and(|written| *written)
                .then_some(below)
        };
        let steps = |node: usize| self.steps.get(&node).into_iter().flatten().copied();
        let through = |node: usize| self.through.get(&node).into_iter().flatten().copied();
        let mut open = vec![(code, false)];
        while let Some((node, called)) = open.pop() {
            if !passed.insert((node, called)) {
                continue;
            }
            if node != code && wanted.contains(&node) {
                return true;
            }
            for body in ways.bodies(node) {
                open.push((ways.body(*body).start, true));
            }
            for (body, to) in through(node) {
                open.push((ways.body(body).start, true));
                open.push((to, called));
            }
            open.extend(steps(node).chain(below(node)).map(|to| (to, called)));
            let again = self.again.iter().filter(|(end, _)| *end == node);
            open.extend(again.map(|(_, start)| (*start, called)));
            if called {
                continue;
            }
            for start in self.ends.get(&node).into_iter().flatten() {
                for caller in self.callers.get(start).into_iter().flatten() {
                    let back = steps(*caller).chain(below(*caller));
                    let back = back.chain(through(*caller).map(|(_, to)| to));
                    open.extend(back.map(|to| (to, false)));
                    // A place calls for the block that leads to it, and is an end of its own.
                    open.extend((*caller >= self.written.len()).then_some((*caller, false)));
                }
            }
        }
        false
    }
}

/// One run of a called program: its first block and what is in force there.
struct Called {
    start: usize,
    state: u32,
    /// The blocks that call it, each with what is in force behind its codes.
    from: Vec<Point>,
    /// The blocks it comes back from, with what is in force there.
    back: Vec<(usize, u32)>,
}

/// A point the program comes to.
#[derive(Clone, Copy)]
struct Point {
    /// The run of a called program, or 0.
    run: u32,
    node: usize,
    state: u32,
    /// The block at which the program left the text, or [`WRITTEN`].
    from: u32,
    /// The block that led here, and what was not as in written order behind it ([`Held::unlike`]).
    by: u32,
    unlike: u16,
    /// The skip mark that has decided on this way, and whether its blocks run.
    switch: Switch,
}

/// A skip mark (`/` is `/1`) and whether the blocks that carry it run; `None` while none has
/// mattered. The blocks of one mark run together or not at all: a frame that is opened and closed
/// behind it is closed on both ways.
type Switch = Option<(u8, bool)>;

/// The skip mark in front of a block, where it has exactly one.
fn mark_of(tokens: &[Token]) -> Option<u8> {
    let front = |kind: Kind| matches!(kind, Kind::Whitespace | Kind::BlockNumber | Kind::Skip);
    let mut marks = tokens.iter().filter(|token| token.kind == Kind::Skip);
    let mark = marks.next().filter(|_| marks.next().is_none())?;
    let ahead = tokens.iter().take_while(|token| front(token.kind));
    if !ahead.into_iter().any(|token| token.kind == Kind::Skip) {
        return None;
    }
    let level = mark.text.trim().get(1..)?.trim();
    if level.is_empty() {
        return Some(1);
    }
    level.parse().ok()
}

/// A target a jump writes in full.
enum Target {
    /// A block number, without the zeros in front.
    Number(String),
    /// A Klartext label: a number or a name in quotes.
    Label(String),
    /// A Sinumerik label, or a text variable that holds one.
    Name(String),
}

/// The target of `GOTO 900`, `GOTOB N20`, `CALL LBL 7`; `None` for one that is computed or that
/// can be a variable (`GOTO#1`, `GOTOF NAME`).
fn plain_target(masked: &str) -> Option<Target> {
    if let Some((_, name)) = masked.rsplit_once("LBL") {
        let name = name.split_whitespace().next()?;
        let quoted = name.len() > 2 && name.starts_with('"') && name.ends_with('"');
        let plain = quoted || name.chars().all(|c| c.is_ascii_digit());
        return plain.then(|| Target::Label(name.to_string()));
    }
    let number = |digits: &str| Target::Number(digits.trim_start_matches('0').to_string());
    if let Some((_, name)) = masked.rsplit_once("M97") {
        // Haas `M97 P900 L2`.
        let (_, name) = name.split_once('P')?;
        let name = name.trim_start();
        let digits = name.len() - name.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        let whole = !name[digits..].starts_with(['.', '#', '[']);
        return (digits > 0 && whole).then(|| number(&name[..digits]));
    }
    let (_, name) = masked.rsplit_once("GOTO")?;
    let name = name.trim().trim_end_matches(';').trim_end();
    let kind = name.starts_with(['F', 'B', 'C']);
    let name = name.strip_prefix(['F', 'B', 'C']).unwrap_or(name).trim();
    let digits = name.strip_prefix('N').unwrap_or(name);
    if !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()) {
        return Some(number(digits));
    }
    let word = name.starts_with(|c: char| c.is_alphabetic() || c == '_')
        && name.chars().all(|c| c.is_alphanumeric() || c == '_');
    (kind && word).then(|| Target::Name(name.to_string()))
}

/// One state the program can be in.
#[derive(Clone)]
struct State<'a> {
    interp: ModalInterpreter<'a>,
    rotary: RotaryState,
    swung: bool,
    /// [`Held::called`].
    called: Vec<String>,
}

struct Reader<'a, 'l> {
    cp: &'a CompiledProfile,
    lines: &'l [&'l str],
    first: i64,
    tracker: FeedModeTracker<'a>,
    /// The letters of [`code_letters`], and the codes under them the database does not know.
    heads: HashSet<String>,
    codes: Vec<Unknown>,
    /// The lines that start with a word that may be such a code (`FUNCTION`).
    keywords: Vec<i64>,
    nodes: Vec<Node>,
    states: Vec<State<'a>>,
    held: Vec<Rc<Held>>,
    index: HashMap<String, u32>,
    /// By block: the states before and after it in written order.
    main: Vec<(u32, u32)>,
    next: Next,
    ways: Ways,
    /// (block, state before) -> the state after.
    done: HashMap<(u32, u32), u32>,
    seen: HashSet<(u32, u32, u32, Switch)>,
    others: HashMap<u32, Vec<Seen>>,
    /// The runs of the called programs; the first one is the program itself.
    runs: Vec<Called>,
    run_of: HashMap<(usize, u32), u32>,
    open: VecDeque<Point>,
    /// (state behind the last block, state before the call) -> the state with the modes of the
    /// second one.
    saved: HashMap<(u32, u32), u32>,
    /// What is in force where the program first comes to a block the text above does not lead to,
    /// and those of them with other modes than the text above.
    arrived: BTreeMap<usize, u32>,
    enters: BTreeMap<usize, u32>,
    misread: BTreeSet<i64>,
    /// The blocks that start a program after the first one: nobody knows the angles there.
    heads_of: HashSet<usize>,
    reads: usize,
    /// The longest state of the written order, and the longest one at all, as text.
    longest: (usize, usize),
    /// [`CALLS`], more in a test.
    deepest: usize,
    steps: usize,
    gave_up: bool,
    /// The walk follows the programs that may start again at their `M99`.
    starting_again: bool,
    /// The states at the ends of those programs.
    ended: Vec<(usize, u32)>,
}

impl<'a, 'l> Reader<'a, 'l> {
    fn new(
        cp: &'a CompiledProfile,
        entries: &Rc<CodeEntries<'a>>,
        lines: &'l [&'l str],
        first: i64,
    ) -> Reader<'a, 'l> {
        // The reader asks for the data entries itself and leaves their lines out of the states.
        let mut interp = ModalInterpreter::with_entries(Some(cp), Rc::clone(entries));
        interp.ignore_data_entry();
        let start = State {
            interp,
            rotary: RotaryState::new(&cp.profile),
            swung: false,
            called: Vec::new(),
        };
        let mut reader = Reader {
            cp,
            lines,
            first,
            tracker: FeedModeTracker::with_entries(Rc::clone(entries)),
            heads: code_letters(entries),
            codes: Vec::new(),
            keywords: Vec::new(),
            nodes: Vec::new(),
            states: Vec::new(),
            held: Vec::new(),
            index: HashMap::new(),
            main: Vec::new(),
            next: Next::default(),
            ways: Ways::default(),
            done: HashMap::new(),
            seen: HashSet::new(),
            others: HashMap::new(),
            runs: Vec::new(),
            run_of: HashMap::new(),
            open: VecDeque::new(),
            saved: HashMap::new(),
            arrived: BTreeMap::new(),
            enters: BTreeMap::new(),
            misread: BTreeSet::new(),
            heads_of: HashSet::new(),
            reads: 0,
            longest: (0, 0),
            deepest: CALLS,
            steps: 0,
            gave_up: false,
            starting_again: false,
            ended: Vec::new(),
        };
        reader.place(&start);
        reader
    }

    /// The number of a state; one in which the same is in force has the same number.
    fn place(&mut self, state: &State<'a>) -> u32 {
        let held = held_of(state);
        // A mode the program has written is another one than the same mode at power on, which the
        // commands do not trust.
        let interp = &state.interp;
        let assumed = interp.groups().iter().filter(|(_, value)| value.assumed);
        let mut assumed: Vec<&str> = assumed.map(|(group, _)| group.as_str()).collect();
        assumed.sort_unstable();
        let settings = (
            interp.units().assumed,
            interp.diameter().is_some_and(|setting| setting.assumed),
        );
        let key = format!(
            "{}|{:?}|{:?}|{:?}|{}|{:?}|{:?}|{:?}",
            state.interp.fingerprint().dump(),
            assumed,
            settings,
            held.rotary,
            held.swung,
            held.arc,
            held.side,
            held.called
        );
        if let Some(known) = self.index.get(&key) {
            return *known;
        }
        self.longest.1 = self.longest.1.max(key.len());
        let number = self.states.len() as u32;
        self.states.push(state.clone());
        self.held.push(Rc::new(held));
        self.index.insert(key, number);
        number
    }

    /// Reads the blocks in written order: their ways and what is in force at each.
    fn read(&mut self) {
        let plain = plain_letters(self.cp);
        let twins = modal::incremental_axes(&self.cp.profile);
        let twins: Vec<(u8, u8)> = twins
            .iter()
            .filter(|(twin, axis)| twin.len() == 1 && bit_of(axis) != 0)
            .map(|(twin, axis)| (twin.as_bytes()[0], bit_of(axis)))
            .collect();
        let mut ways = WaysReader::new(self.cp);
        let entries = Rc::clone(&self.states[0].interp.entries);
        let mut feeds = FeedModeTracker::with_entries(Rc::clone(&entries));
        let mut data = DataEntry::of(self.cp);
        let mut state: Option<LineState> = None;
        let mut now = self.states[0].clone();
        let mut number = 0u32;
        // The motion code of the last block that was read, when it was only a move.
        let mut motion: Option<u8> = None;
        let mut programs = 0;
        let mut line = 0;
        while line < self.lines.len() {
            let before = state;
            let quiet = !before.is_some_and(|state| state.continuation || state.comment)
                && !data.as_ref().is_some_and(DataEntry::is_open);
            if quiet && self.repeats(line, &plain, motion) {
                // It writes no name, no code and no jump: only its place in the program counts.
                ways.add(&[], &entries, true);
                state = Some(LineState::default());
                self.main.push((number, number));
                let mut moves = Moves::default();
                moves_in(self.lines[line], &twins, &mut moves);
                self.nodes.push(Node {
                    moves,
                    line,
                    count: 1,
                    state: before,
                    plain: !is_coded(self.lines[line]),
                    named: false,
                    skipped: false,
                    mark: None,
                    optional: false,
                    saves: false,
                });
                line += 1;
                continue;
            }
            let mut block: Vec<BlockLine<'a, 'l>> = Vec::new();
            let mut moves_only = true;
            loop {
                let text = self.lines[line + block.len()];
                let head = lex::continues_block(text, self.cp);
                let (tokens, next) = lex::tokenize_line(text, self.cp, state);
                state = Some(next);
                moves_only = moves_only && is_move(text, &plain) && !is_coded(text);
                let mut read = line_of(line + block.len(), text, tokens, head, &self.tracker);
                block::read_line(&mut feeds, &mut read, false, false);
                block.push(read);
                let below = self.lines.get(line + block.len());
                let goes_on = next.continuation
                    || below.is_some_and(|below| lex::continues_block(below, self.cp));
                if below.is_none() || !goes_on {
                    break;
                }
            }
            let moves = block
                .iter()
                .any(|line| line.tokens.iter().any(is_axis_word));
            ways.add(&block, &entries, moves);
            let (mut moved, mut is_data) = (Moves::default(), false);
            for line in &block {
                let text = lex::mask_comments(line.text, self.cp);
                moves_in(&text, &twins, &mut moved);
                let unknown = unknown_of(line, &self.heads, &self.tracker).is_some();
                moved.unread |= unknown;
                for entry in &line.entries {
                    let code = entry.get("code").as_str().unwrap_or("");
                    if let Some(entry) = self.tracker.code_entry(code) {
                        moved.unread |= is_unread(&entry);
                        moved.cycle |= is_cycle(&entry);
                        is_data |= entry.axis_words == Some("data");
                    }
                }
                let mut groups = line.entries.iter().map(|entry| entry.get("group"));
                moved.shifts |= groups.any(|group| group.as_str() == Some("offset"));
                moved.optional |= line.tokens.iter().any(|token| token.kind == Kind::Skip)
                    || ways::may_not_run_from(&line.tokens).is_some();
            }
            if is_data {
                (moved.words, moved.by) = (0, 0);
            }
            let mut inside = false;
            if let Some(entry) = &mut data {
                // Every line of the block is stepped, also behind the first one inside.
                for line in &block {
                    inside |= entry.step(&line.tokens).inside();
                }
            }
            if !moves_only && !inside {
                for line in &block {
                    let code = unknown_of(line, &self.heads, &self.tracker);
                    let number = self.first + line.index as i64;
                    self.codes.extend(code.map(|code| (code, number)));
                    if geom::may_be_keyword(&line.tokens) {
                        self.keywords.push(number);
                    }
                }
            }
            moved.unread |= inside;
            let node = Node {
                moves: moved,
                line,
                count: block.len(),
                state: before,
                plain: moves_only || inside,
                named: block.iter().any(|line| is_named(&line.tokens)),
                skipped: block
                    .iter()
                    .any(|line| line.tokens.iter().any(|token| token.kind == Kind::Skip)),
                mark: block.first().and_then(|line| mark_of(&line.tokens)),
                optional: block
                    .iter()
                    .any(|line| ways::may_not_run_from(&line.tokens).is_some()),
                saves: !moves_only
                    && block.iter().any(|line| {
                        let saves = |token: &Token| token.text.trim().eq_ignore_ascii_case("SAVE");
                        ways::heads_a_program(line.tokens.iter()) && line.tokens.iter().any(saves)
                    }),
            };
            let head = |line: &BlockLine| modal::program_start_of(line.text, self.cp).is_some();
            if !moves_only && block.iter().any(head) {
                programs += 1;
                if programs > 1 {
                    self.heads_of.insert(self.nodes.len());
                    number = self.without_angles(number);
                    now = self.states[number as usize].clone();
                }
            }
            let at = number;
            // The same `G1` again changes nothing here. On another way it may (it ends a cycle),
            // so the block does not count as plain.
            let moves = block.len() == 1 && is_move(block[0].text, &plain);
            let code = moves.then(|| motion_of(block[0].text)).flatten();
            if !node.plain && (code.is_none() || code != motion) {
                for line in &block {
                    self.apply(&mut now, line);
                }
                number = self.place(&now);
                motion = code;
            }
            self.main.push((at, number));
            line += node.count;
            self.nodes.push(node);
        }
        self.ways = ways.finish(false);
    }

    /// `state` at the start of a program after the first one, as [`path::PathTracker`] takes it: no
    /// axis is known there until the program writes it.
    fn without_angles(&mut self, state: u32) -> u32 {
        let mut now = self.states[state as usize].clone();
        now.rotary = RotaryState::new(&self.cp.profile);
        now.swung = false;
        self.place(&now)
    }

    /// Whether line `at` is a block of its own that only moves, without a number, and writes no
    /// motion code but the one the block above it has.
    fn repeats(&self, at: usize, plain: &[bool; 256], motion: Option<u8>) -> bool {
        let text = self.lines[at];
        let first = text.trim_start().bytes().next();
        let bare = first.is_some_and(|b| b.is_ascii_alphabetic() && !b.eq_ignore_ascii_case(&b'n'));
        bare && is_move(text, plain)
            && (!is_coded(text) || (motion.is_some() && motion_of(text) == motion))
            && !lex::continues_block(text, self.cp)
            && !(self.lines.get(at + 1)).is_some_and(|below| lex::continues_block(below, self.cp))
    }

    /// Whether the jump or the call at `node` names a block that is not there (`GOTO 900`,
    /// `CALL LBL 7`, `M97 P900`, `GOTOF NOWHERE`) although blocks `named` have names. The control stops with an alarm: no way.
    /// A target the text does not say in full is not missing, only not known.
    fn misses(&self, node: usize, named: &[usize]) -> bool {
        let chars: Vec<char> = self.lines[self.nodes[node].line].chars().collect();
        let Some(name) = plain_target(&lex::mask_chars(&chars, self.cp).to_uppercase()) else {
            return false;
        };
        if let Target::Name(name) = &name {
            // A name the program writes nowhere else is no label, nor a variable it sets.
            let word = |c: char| !(c.is_alphanumeric() || c == '_');
            let writes = |text: &&str| {
                let text = text.to_uppercase();
                !text.contains("GOTO") && text.split(word).any(|word| word == name)
            };
            return !self.lines.iter().any(writes);
        }
        !named.iter().any(|node| {
            let text = self.lines[self.nodes[*node].line].to_uppercase();
            match &name {
                Target::Number(number) => {
                    let text = text.trim_start_matches(|c: char| c == '/' || c.is_whitespace());
                    let text = text.trim_start_matches(['N', ':', ' ']);
                    let digits: String = text.chars().take_while(char::is_ascii_digit).collect();
                    digits.trim_start_matches('0') == number
                }
                Target::Name(_) => false,
                Target::Label(label) => text.split_once("LBL").is_some_and(|(front, behind)| {
                    let call = front.chars().any(char::is_alphabetic);
                    !call && behind.split_whitespace().next() == Some(label)
                }),
            }
        })
    }

    /// Puts one line of a block into `state`.
    fn apply(&self, state: &mut State<'a>, line: &BlockLine<'a, '_>) {
        let number = self.first + line.index as i64;
        state
            .interp
            .update(&line.tokens, number, "", Some(line.head));
        for entry in &line.entries {
            let read = state.interp.entries.of(entry);
            let code = || entry.get("code").as_str().unwrap_or("").to_string();
            match read.sets.text("callAfterMoves") {
                Some("on") if state.called.len() >= self.deepest => {}
                Some("on") => state.called.push(code()),
                // The calls nest, and a code ends the last one of its own group: the `G100` and
                // `G300` of Okuma end no `MODIN` (`end_modal_program` in `modal.rs`).
                Some(_) => {
                    let group = entry.get("group").as_str();
                    let last = state.called.iter().rposition(|code| {
                        let call = state.interp.entry(code);
                        call.is_some_and(|call| call.get("group").as_str() == group)
                    });
                    if let Some(last) = last {
                        state.called.remove(last);
                    }
                }
                // `G66 P9010` and `G66.1 P9010`, and `G67`: the calls nest, and each `G67` ends
                // the last one (0i-F Plus, B-64694EN, p. 483-484 and 487). As deep as the control
                // goes nobody knows which one it ends: from there on the call stays.
                None if read.modal && entry.get("group").as_str() == Some("macro") => {
                    if state.called.len() >= self.deepest {
                    } else if read.words_are_data {
                        state.called.push(code());
                    } else {
                        state.called.pop();
                    }
                }
                None => {}
            }
        }
        if state.rotary.rotary.is_empty() {
            return;
        }
        let entries = &state.interp.entries;
        let kinds: Vec<Option<&str>> = line
            .entries
            .iter()
            .map(|entry| modal::axis_words_of(entry))
            .collect();
        let turns = line.entries.iter();
        let mut turns = turns.filter(|entry| entry.get("positionsRotary").is_true());
        if let Some(turning) = turns.next() {
            // `PLANE RESET TURN` and `CYCLE800()` turn the axes back. A Klartext cycle 19 without
            // values only ends the tilt.
            let bare = !turning.get("frameEmptyCloses").is_null()
                && !line.tokens.iter().any(|token| {
                    token.kind == Kind::Word
                        && !token.value_text.as_deref().unwrap_or("").is_empty()
                });
            if state.interp.frame().is_some() {
                state.swung = true;
            } else if !bare {
                state.swung = false;
            }
        }
        let distance = state.interp.distance();
        let mut words: Vec<(String, Option<Decimal>, Option<bool>)> = Vec::new();
        for token in line.tokens.iter().filter(|t| t.kind == Kind::Word) {
            let address = token.address.as_deref().unwrap_or("").to_uppercase();
            let empty = token.value_text.as_deref().unwrap_or("").is_empty();
            if address.is_empty() || empty || state.rotary.axis_of(&address).is_none() {
                continue;
            }
            let (literal, function) = path::literal_of(token);
            let by_word = state.rotary.twins.contains_key(&address) || token.incremental;
            let incremental = match (function, distance) {
                _ if by_word => Some(true),
                (Some(mode), _) => Some(mode == "incremental"),
                (None, "absolute") => Some(false),
                (None, "incremental") => Some(true),
                _ => None,
            };
            words.push((
                address,
                literal.map(|literal| lex::decimal_of(&literal)),
                incremental,
            ));
        }
        if words.is_empty() || kinds.contains(&Some("data")) {
            return;
        }
        let machine = kinds.contains(&Some("machine")) || state.interp.machine_system().is_some();
        debug_assert!(!entries.json().is_empty());
        let given: Vec<(&str, Option<&Decimal>, Option<bool>)> = words
            .iter()
            .map(|(address, value, incremental)| (address.as_str(), value.as_ref(), *incremental))
            .collect();
        state.rotary.update(&given, number, machine);
        state.swung = false;
    }

    /// The state behind block `node` when `state` is in force before it.
    fn after(&mut self, node: usize, state: u32) -> u32 {
        if self.nodes[node].plain {
            return state;
        }
        if self.main[node].0 == state {
            return self.main[node].1;
        }
        let key = (node as u32, state);
        if let Some(known) = self.done.get(&key) {
            return *known;
        }
        self.reads += 1;
        let mut now = self.states[state as usize].clone();
        let (first, count) = (self.nodes[node].line, self.nodes[node].count);
        let mut mode = self.nodes[node].state;
        for index in first..first + count {
            let text = self.lines[index];
            let (tokens, next) = lex::tokenize_line(text, self.cp, mode);
            mode = Some(next);
            let head = lex::continues_block(text, self.cp);
            let line = line_of(index, text, tokens, head, &self.tracker);
            self.apply(&mut now, &line);
        }
        let number = self.place(&now);
        self.done.insert(key, number);
        number
    }

    /// Whether the way from `end` to `start` is the `M99` of a program that nothing in the file
    /// calls: a control starts a main program again there, a subprogram of another file goes back.
    fn may_start_again(&self, end: usize, start: usize) -> bool {
        let named = || {
            let node = &self.nodes[end];
            let lines = &self.lines[node.line..node.line + node.count];
            let texts = lines.iter().map(|line| lex::mask_comments(line, self.cp));
            // `M99 P1` says where it goes.
            let mut texts = texts.map(|text| text.to_uppercase());
            texts.any(|text| text.contains('P'))
        };
        self.ways.returns().contains(&end) && self.ways.programs().contains(&start) && !named()
    }

    /// Turns the ways around: from the blocks before a block to the ones after it.
    fn turn_around(&mut self) {
        let count = self.nodes.len();
        let mut next = Next::default();
        let mut open: Vec<usize> = Vec::new();
        let mut known: HashSet<usize> = HashSet::new();
        let mut targets: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for node in 0..count {
            let extra = self.ways.again(node).count();
            let above = self.ways.before(node).nth(extra);
            next.written.push(above.is_some_and(|way| way.sure));
            if extra > 0 || !self.ways.bodies(node).is_empty() {
                open.push(node);
            }
            while let Some(to) = open.pop() {
                if !known.insert(to) {
                    continue;
                }
                let through = self.ways.again(to).filter_map(|way| match way.kin {
                    Kin::Through(body) => Some(body),
                    _ => None,
                });
                for body in self.ways.bodies(to).iter().copied().chain(through) {
                    let body = self.ways.body(body);
                    for end in body.ends.iter() {
                        let starts = next.ends.entry(*end).or_default();
                        if !starts.contains(&body.start) {
                            starts.push(body.start);
                        }
                    }
                    next.callers.entry(body.start).or_default().push(to);
                    let places = body.ends.iter().chain([&body.start]);
                    open.extend(places.filter(|node| **node > count));
                }
                for way in self.ways.again(to) {
                    if way.node > count {
                        open.push(way.node);
                    }
                    let jump = way.node < count && way.kin == Kin::Step;
                    match way.kin {
                        Kin::Through(body) => {
                            let through = next.through.entry(way.node).or_default();
                            through.push((body, to));
                        }
                        Kin::Step if jump && self.ways.is_unknown(to) => {
                            next.lost.entry(to).or_default().push(way.node);
                        }
                        Kin::Step if self.ways.is_unknown(way.node) && to < count => {
                            targets.entry(way.node).or_default().push(to);
                        }
                        Kin::Step if self.may_start_again(way.node, to) => {
                            next.again.push((way.node, to));
                        }
                        Kin::Step => next.steps.entry(way.node).or_default().push(to),
                        Kin::Call => {}
                    }
                }
            }
        }
        // A jump that does not say where to may go to every block with a name.
        for (place, jumps) in &mut next.lost {
            let mut named = targets.remove(place).unwrap_or_default();
            named.retain(|node| self.nodes[*node].named);
            jumps.retain(|node| !named.is_empty() && !self.misses(*node, &named));
            if !jumps.is_empty() {
                named.sort_unstable();
                next.steps.insert(*place, named);
            }
            for jump in jumps.iter() {
                next.steps.entry(*jump).or_default().push(*place);
            }
        }
        next.lost.retain(|_, jumps| !jumps.is_empty());
        for (place, to) in targets {
            next.steps.entry(place).or_default().extend(to);
        }
        for steps in next.steps.values_mut() {
            steps.sort_unstable();
            steps.dedup();
        }
        self.next = next;
    }

    /// Follows every way from where a run of the program can begin.
    fn follow(&mut self) {
        self.longest.0 = self.longest.1;
        self.turn_around();
        self.follow_all();
        for (node, state) in std::mem::take(&mut self.arrived) {
            let mut now = self.states[self.main[node].0 as usize].clone();
            now.interp
                .restore_modes(&self.states[state as usize].interp);
            if self.place(&now) != self.main[node].0 {
                let read = self.main[node].0 as usize;
                if self.held[state as usize] != self.held[read] {
                    self.misread
                        .insert(self.first + self.nodes[node].line as i64);
                }
                self.enters.insert(node, state);
            }
        }
        let Some((first, _)) = self.enters.first_key_value() else {
            return;
        };
        if self.gave_up {
            return;
        }
        // The text below such a block is read again with the modes the program brings there.
        let first = *first;
        let mut state = self.main[first].0;
        for node in first..self.nodes.len() {
            if node > first && self.heads_of.contains(&node) {
                state = self.without_angles(state);
            }
            if let Some(from) = self.enters.get(&node).copied() {
                let mut now = self.states[state as usize].clone();
                now.interp.restore_modes(&self.states[from as usize].interp);
                state = self.place(&now);
            }
            let after = self.after(node, state);
            self.main[node] = (state, after);
            state = after;
        }
        self.seen.clear();
        self.others.clear();
        self.runs.clear();
        self.run_of.clear();
        self.follow_all();
    }

    fn follow_all(&mut self) {
        self.runs.push(Called {
            start: usize::MAX,
            state: 0,
            from: Vec::new(),
            back: Vec::new(),
        });
        // A block no way leads to counts with what the text above it says.
        for node in 0..self.nodes.len() {
            let alone = !self.next.written[node] && self.ways.again(node).next().is_none();
            if node == 0 || alone || self.ways.is_entry(node) {
                self.open.push_back(Point {
                    run: 0,
                    node,
                    state: self.main[node].0,
                    from: WRITTEN,
                    by: node as u32,
                    unlike: 0,
                    switch: None,
                });
                self.run();
                if self.gave_up {
                    return;
                }
            }
        }
        // Then the programs that may start again, with what their end leaves on.
        self.starting_again = true;
        let mut done: HashSet<(usize, u32)> = HashSet::new();
        while let Some((end, state)) = self.ended.pop() {
            if self.gave_up || !done.insert((end, state)) {
                continue;
            }
            let starts = self.next.again.iter().filter(|(from, _)| *from == end);
            let starts: Vec<usize> = starts.map(|(_, start)| *start).collect();
            for start in starts {
                self.open.push_back(Point {
                    run: 0,
                    node: start,
                    state,
                    from: end as u32,
                    by: end as u32,
                    unlike: 0,
                    switch: None,
                });
            }
            self.run();
        }
        self.ended.clear();
        self.starting_again = false;
    }

    /// Runs on from the points that are open.
    fn run(&mut self) {
        while let Some(mut point) = self.open.pop_front() {
            while let Some(next) = self.step(point) {
                point = next;
            }
            if self.gave_up {
                self.open.clear();
            }
        }
    }

    /// What differs between two states ([`Held::unlike`]).
    fn unlike(&self, state: u32, other: u32) -> u16 {
        if state == other {
            return 0;
        }
        self.held[state as usize].unlike(&self.held[other as usize])
    }

    fn note(&mut self, node: usize, before: u32, after: u32, from: u32) {
        if from == WRITTEN || self.main[node] == (before, after) {
            return;
        }
        let known = self.others.entry(node as u32).or_default();
        if !known
            .iter()
            .any(|seen| (seen.before, seen.after) == (before, after))
        {
            known.push(Seen {
                before,
                after,
                from,
                again: self.starting_again,
            });
        }
    }

    fn spent(&mut self) -> bool {
        self.steps += 1;
        let count = self.nodes.len();
        let grown = self.longest.1 > self.longest.0 + GROWN;
        if grown || self.steps > 10 * count + STEPS || self.reads > 2 * count + READS {
            self.gave_up = true;
        }
        self.gave_up
    }

    /// Takes the block at `point`, opens every other way behind it and gives the block below.
    fn step(&mut self, point: Point) -> Option<Point> {
        let Point {
            run,
            node,
            state,
            mut from,
            by,
            unlike,
            mut switch,
        } = point;
        let count = self.nodes.len();
        if node == count {
            return None;
        }
        let place = node > count;
        let mark = (!place).then(|| self.nodes[node].mark).flatten();
        // The mark has kept a block above from running on this way.
        let idle = mark.is_some_and(|mark| switch == Some((mark, false)));
        if idle && !self.next.ends.contains_key(&node) {
            if self.spent() || !self.seen.insert((run, node as u32, state, switch)) {
                return None;
            }
            let below = self.below(node)?;
            return Some(Point {
                node: below,
                ..point
            });
        }
        if !place {
            if !self.next.written[node] && node > 0 {
                self.arrived.entry(node).or_insert(state);
            }
            if self.main[node].0 == state {
                from = WRITTEN;
            } else if from == WRITTEN || self.unlike(state, self.main[node].0) & !unlike != 0 {
                // The block that led here brings what the text above does not say.
                from = by;
            }
        }
        if self.spent() || !self.seen.insert((run, node as u32, state, switch)) {
            return None;
        }
        let after = if place || idle {
            state
        } else {
            self.after(node, state)
        };
        // For a place it is the jump that goes through it that leads on.
        let (by, unlike) = if place {
            (by, unlike)
        } else {
            if !idle {
                self.note(node, state, after, from);
            }
            if self.next.again.iter().any(|(end, _)| *end == node) {
                self.ended.push((node, after));
            }
            (node as u32, self.unlike(after, self.main[node].1))
        };
        let left = from;
        // Where a called program comes back.
        let start = self.runs[run as usize].start;
        let ended = self.next.ends.get(&node);
        let ended = ended.is_some_and(|starts| starts.contains(&start));
        if ended && !self.runs[run as usize].back.contains(&(node, after)) {
            self.runs[run as usize].back.push((node, after));
            for at in 0..self.runs[run as usize].from.len() {
                let caller = self.runs[run as usize].from[at];
                self.comes_back(start, node, after, caller);
            }
        }
        let bodies: Vec<usize> = self.ways.bodies(node).to_vec();
        let mut starts: Vec<usize> = bodies.iter().map(|b| self.ways.body(*b).start).collect();
        if let Some(through) = self.next.through.get(&node) {
            starts.extend(through.iter().map(|(body, _)| self.ways.body(*body).start));
        }
        starts.sort_unstable();
        starts.dedup();
        for start in starts {
            let caller = Point {
                run,
                node,
                state: after,
                from: left,
                by,
                unlike,
                switch,
            };
            self.call(start, caller);
        }
        let runs = mark.is_some_and(|mark| switch == Some((mark, true)));
        let skipped = !place && self.nodes[node].skipped && after != state && !runs;
        if skipped {
            switch = mark.map(|mark| (mark, true));
            if let Some(below) = self.below(node) {
                self.open.push_back(Point {
                    run,
                    node: below,
                    state,
                    from: left,
                    by,
                    unlike: 0,
                    switch: mark.map(|mark| (mark, false)),
                });
            }
        }
        if !self.ways.passes(node) {
            return None;
        }
        let goes_on = !ended || (!place && self.nodes[node].optional);
        if ended {
            // The next pass of a repeated call starts with what the end of the one before gives.
            let before = self.runs[run as usize].state;
            let given = self.given_back(start, after, before);
            for target in self.next.steps.get(&node).into_iter().flatten() {
                self.open.push_back(Point {
                    run,
                    node: *target,
                    state: if *target == start { given } else { after },
                    from: left,
                    by,
                    unlike,
                    switch,
                });
            }
        } else {
            for target in self.next.steps.get(&node).into_iter().flatten() {
                self.open.push_back(Point {
                    run,
                    node: *target,
                    state: after,
                    from: left,
                    by,
                    unlike,
                    switch,
                });
            }
        }
        let below = self.below(node).filter(|_| goes_on && !place)?;
        Some(Point {
            run,
            node: below,
            state: after,
            from,
            by,
            unlike,
            switch,
        })
    }

    /// The block below, where the written order leads to it.
    fn below(&self, node: usize) -> Option<usize> {
        let below = node + 1;
        (*self.next.written.get(below)?).then_some(below)
    }

    /// Block `caller` calls the program that starts at `start`.
    fn call(&mut self, start: usize, caller: Point) {
        let state = caller.state;
        let known = self.run_of.get(&(start, state)).copied();
        let run = known.unwrap_or_else(|| {
            let run = self.runs.len() as u32;
            self.runs.push(Called {
                start,
                state,
                from: Vec::new(),
                back: Vec::new(),
            });
            self.run_of.insert((start, state), run);
            self.open.push_back(Point {
                run,
                node: start,
                ..caller
            });
            run
        });
        let called = &mut self.runs[run as usize];
        called.from.push(caller);
        for (end, state) in called.back.clone() {
            self.comes_back(start, end, state, caller);
        }
    }

    /// What is in force behind the end of the program that starts at `start`, with `state` behind
    /// its last block and `before` in force where it was called.
    fn given_back(&mut self, start: usize, state: u32, before: u32) -> u32 {
        if state == before || !self.nodes.get(start).is_some_and(|node| node.saves) {
            return state;
        }
        if let Some(known) = self.saved.get(&(state, before)) {
            return *known;
        }
        let mut now = self.states[state as usize].clone();
        let before_it = &self.states[before as usize].interp;
        now.interp.restore_modes(before_it);
        now.interp.restore_frame(before_it);
        let given = self.place(&now);
        self.saved.insert((state, before), given);
        given
    }

    /// The program that starts at `start` comes back from block `end` to its caller.
    fn comes_back(&mut self, start: usize, end: usize, state: u32, caller: Point) {
        let (node, before) = (caller.node, caller.state);
        let state = self.given_back(start, state, before);
        let ends_here = |body: &usize| {
            let body = self.ways.body(*body);
            body.start == start && body.ends.binary_search(&end).is_ok()
        };
        // What the called program changes is changed by the call.
        let changed = state != before && node < self.nodes.len();
        let from = if changed { node as u32 } else { caller.from };
        let mut to: Vec<usize> = Vec::new();
        if self.ways.bodies(node).iter().any(ends_here) {
            to.extend(self.below(node));
            to.extend(self.next.steps.get(&node).into_iter().flatten());
        }
        let through = self.next.through.get(&node).into_iter().flatten();
        to.extend(
            through
                .filter(|(body, _)| ends_here(body))
                .map(|(_, to)| *to),
        );
        for node in to {
            self.open.push_back(Point {
                node,
                state,
                from,
                ..caller
            });
        }
    }

    fn finish(self) -> InForce<'a> {
        let count = self.nodes.len();
        let number = |node: usize| self.first + self.nodes[node].line as i64;
        let mut blocks = Vec::with_capacity(self.lines.len());
        for (at, node) in self.nodes.iter().enumerate() {
            blocks.extend(std::iter::repeat_n(at as u32, node.count));
        }
        let text = |node: usize| run::quote(self.lines[self.nodes[node].line]);
        let mut texts = HashMap::new();
        for seen in self.others.values().flatten() {
            let from = seen.from as usize;
            texts.entry(number(from)).or_insert_with(|| text(from));
        }
        let mut arrivals = Arrivals::default();
        let mut open: Vec<usize> = Vec::new();
        for node in 0..count {
            let (mut own, mut places) = (Vec::new(), Vec::new());
            for way in self.ways.again(node) {
                if self.next.starts_again(way.node, node) {
                    continue;
                }
                if way.node < count {
                    own.push(number(way.node));
                    texts
                        .entry(number(way.node))
                        .or_insert_with(|| text(way.node));
                } else if way.node > count {
                    places.push(way.node);
                }
            }
            if own.is_empty() && places.is_empty() {
                continue;
            }
            own.sort_unstable();
            open.extend(&places);
            arrivals.to.insert(number(node), (own, places));
        }
        while let Some(place) = open.pop() {
            if arrivals.places.contains_key(&place) {
                continue;
            }
            let lost = self.next.lost.get(&place);
            let mut lines: Vec<i64> = Vec::new();
            for way in self.ways.again(place).filter(|way| way.node < count) {
                let jump = way.kin == Kin::Step && self.ways.is_unknown(place);
                if jump && !lost.is_some_and(|jumps| jumps.contains(&way.node)) {
                    continue;
                }
                lines.push(number(way.node));
                texts
                    .entry(number(way.node))
                    .or_insert_with(|| text(way.node));
            }
            lines.sort_unstable();
            arrivals.places.insert(place, lines);
        }
        let mut lost: Vec<Lost> = Vec::new();
        for (place, jumps) in &self.next.lost {
            let Some(first) = self.next.steps.get(place).and_then(|to| to.first()) else {
                continue;
            };
            let below = self.ways.programs().iter().find(|start| *start > first);
            let last = below.map_or(count, |start| *start) - 1;
            let last = number(last) + self.nodes[last].count as i64 - 1;
            lost.extend(jumps.iter().map(|jump| Lost {
                line: number(*jump),
                text: self.ways.text(*jump).to_string(),
                reach: number(*first)..=last,
            }));
        }
        lost.sort_by_key(|lost| lost.line);
        let enters = self.enters.iter();
        let enters = enters.map(|(node, state)| {
            let interp = &self.states[*state as usize].interp;
            (number(*node), interp.clone())
        });
        let enters = enters.collect();
        InForce {
            first: self.first,
            lost,
            blocks,
            starts: (0..count).map(number).collect(),
            texts,
            arrivals,
            others: self.others,
            states: self.held,
            main: self.main,
            gave_up: self.gave_up,
            codes: self.codes,
            cuts: Vec::new(),
            keywords: self.keywords,
            ways: self.ways,
            next: self.next,
            enters,
            misread: self.misread,
            moves: self.nodes.iter().map(|node| node.moves).collect(),
            searched: Cell::new(0),
        }
    }
}

/// The `0` to `3` of the motion code a line of moves writes.
fn motion_of(text: &str) -> Option<u8> {
    let rest = behind_number(text).strip_prefix(['G', 'g'])?;
    rest.bytes().take_while(u8::is_ascii_digit).last()
}

/// A line of moves that writes `G0` to `G3`.
fn is_coded(text: &str) -> bool {
    text.contains(['G', 'g'])
}

/// The block has a number or a label.
fn is_named(tokens: &[Token]) -> bool {
    let first = tokens
        .iter()
        .find(|token| !matches!(token.kind, Kind::Whitespace | Kind::Skip));
    first.is_some_and(|token| {
        let address = token.address.as_deref().unwrap_or("");
        matches!(
            token.kind,
            Kind::BlockNumber | Kind::Label | Kind::ProgramMarker
        ) || (token.kind == Kind::Keyword && address.eq_ignore_ascii_case("LBL"))
    })
}

fn held_of(state: &State<'_>) -> Held {
    let interp = &state.interp;
    let code = |at: Option<&modal::CodeAt>| at.map(|at| at.code.clone());
    let mut held = Held {
        distance: interp.distance().to_string(),
        units: interp.units().value.clone(),
        plane: interp.plane().to_string(),
        diameter: interp
            .diameter()
            .map_or(String::new(), |setting| setting.value.clone()),
        frames: interp
            .open_frames()
            .into_iter()
            .map(|frame| frame.code)
            .collect(),
        system: code(interp.machine_system()).or_else(|| code(interp.unknown_system())),
        tcp: interp.tcp().is_some(),
        cycle: interp.active_cycle().map(str::to_string),
        called: state.called.clone(),
        rotary: state.rotary.state.clone(),
        swung: state.swung,
        arc: None,
        side: None,
    };
    for (_, value) in interp.groups() {
        let Some(entry) = interp.entry(&value.code) else {
            continue;
        };
        if modal::comp_side_of(entry).is_some() {
            held.side = Some(value.code.clone());
        } else if modal::arc_direction_of(entry).is_some() {
            held.arc = Some(value.code.clone());
        }
    }
    held
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the walk over `lines` answers. `prepare` comes between the written order and the other
    /// ways.
    fn walked<'a, T>(
        (profile, codes): (&str, &str),
        lines: &'a [&'a str],
        prepare: impl Fn(&mut Reader),
        answer: impl Fn(&Reader) -> T,
    ) -> T {
        let read = |path: &str| {
            let root = concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../../tests/fixtures/resolved/"
            );
            let text = std::fs::read_to_string(format!("{root}{path}")).expect("a fixture");
            Json::parse(&text).expect("JSON")
        };
        let profile = read(&format!("profiles/{profile}.json"));
        let cp = lex::compile_profile(&profile).expect("a profile");
        let codes = read(&format!("codes/{codes}.json"));
        let known = FeedModeTracker::new(codes.get("codes").items());
        let entries = Rc::clone(known.entries());
        let mut reader = Reader::new(&cp, &entries, lines, 1);
        prepare(&mut reader);
        reader.read();
        reader.follow();
        answer(&reader)
    }

    /// Whatever makes the state longer with every pass, the walk gives up soon: at 2,288 blocks,
    /// and not at [`READS`].
    #[test]
    fn a_state_that_grows_with_every_pass_ends_the_walk() {
        let lines = [
            "O1",
            "G90 G0 X0. Y0.",
            "WHILE[#1LT3]DO1",
            "X20.",
            "G66 P9 A1.",
            "END1",
            "M30",
        ];
        for (deepest, gives_up, most) in [(CALLS, false, 100), (usize::MAX, true, 5_000)] {
            let (gave_up, reads) = walked(
                ("brother", "brother"),
                &lines,
                |reader| reader.deepest = deepest,
                |reader| (reader.gave_up, reader.reads),
            );
            assert_eq!(gave_up, gives_up);
            assert!(reads < most, "{reads} blocks");
        }
    }

    /// Every mix of modes behind nine skip marks is another state. The work until the walk gives up
    /// is counted, not timed: seconds say how fast the machine is. The limits stand here again, so
    /// that a higher one shows; from the start a debug build needs a minute to get there.
    #[test]
    fn a_walk_that_reaches_its_limit_ends_there() {
        assert_eq!((READS, STEPS), (60_000, 2_000_000));
        let modes = "G91 G90 G18 G17 G20 G21 G68X0.Y0.R30. G69 G43.4H1 G49 G41D1 G40 G16 G15 \
                     G51.1X0. G50.1 G66P1 G67 G2X1.Y1.R9. G1 G81Z-3.R2. G80";
        let skipped = modes.split_whitespace().enumerate();
        let skipped: Vec<String> = skipped
            .map(|(at, code)| format!("/{} {code}", at % 9 + 1))
            .collect();
        let mut lines = vec![
            "O1",
            "G17 G90 G0 X0. Y0. Z5.",
            "WHILE[#1LT3]DO1",
            "X20. Y3.",
        ];
        lines.extend(skipped.iter().map(String::as_str));
        lines.extend(["END1", "M30"]);
        let count = lines.len();
        let near = |reads: usize, steps: usize| {
            walked(
                ("fanuc-gcode", "fanuc"),
                &lines,
                move |reader| (reader.reads, reader.steps) = (reads, steps),
                |reader| (reader.gave_up, reader.reads, reader.steps),
            )
        };
        let (gave_up, _, steps) = near(0, STEPS - 1_000);
        assert!(gave_up && steps <= 10 * count + STEPS + 1, "{steps} blocks");
        let (gave_up, reads, _) = near(READS - 1_000, 0);
        assert!(gave_up && reads <= 2 * count + READS + 1, "{reads} blocks");
    }
}
