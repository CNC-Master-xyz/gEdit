//! What a block leaves in force, carried along the ways of a program ([`crate::ways`]).
//!
//! A state is one bit: "made at this block and not changed since". A block gives bits and ends
//! bits, whatever holds before it. [`Carried::before`] says which bits can hold before each block.
//!
//! [`Ways::forward`] joins all the calls of a program: a subprogram that touches no spindle would
//! carry the `M5` in front of one call to the block behind another call. Here every called program
//! is read once for what it gives and what it lets through, and each call gets back what it sent.

use std::cell::Cell;
use std::collections::{BTreeSet, HashMap, HashSet};

use crate::ways::{Kin, Ways};

/// How often a block is read on the average, for all the bits together, before the program is given
/// up: thousands of programs that call each other in a ring.
const PASSES: usize = 60;
/// The steps a short program has at least.
const LEAST: usize = 1_000_000;

/// What a block does to the bits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Effect {
    /// The bits that end here.
    pub ends: u64,
    /// The bits that hold from here on.
    pub gives: u64,
    /// The block may not run (`/`, `IF`): what holds before it can hold behind it too.
    pub optional: bool,
    /// The bits nobody can tell behind the block: it runs a program that is not in the text. Where
    /// the block may not run they are still known.
    pub lost: u64,
}

/// What a way brings: the bits given since the called program started, and the ones of the call
/// that still pass.
type Passed = (u64, u64);

fn join(into: &mut Option<Passed>, more: Passed) -> bool {
    let old = *into;
    let (gives, lets) = old.unwrap_or_default();
    *into = Some((gives | more.0, lets | more.1));
    *into != old
}

/// `then` behind `first`.
fn through(first: Passed, then: Passed) -> Passed {
    (then.0 | first.0 & then.1, first.1 & then.1)
}

/// What can hold before the blocks a run comes to. The main programs come to most blocks, a called
/// one to a few.
enum Before {
    Most(Vec<Option<Passed>>),
    Few(HashMap<usize, Passed>),
}

impl Default for Before {
    fn default() -> Before {
        Before::Few(HashMap::new())
    }
}

impl Before {
    fn get(&self, node: usize) -> Option<Passed> {
        match self {
            Before::Most(all) => all.get(node).copied().flatten(),
            Before::Few(some) => some.get(&node).copied(),
        }
    }

    /// Adds what a way brings, and answers whether it is new.
    fn join(&mut self, node: usize, more: Passed) -> bool {
        match self {
            Before::Most(all) => {
                if node >= all.len() {
                    all.resize(node + 1, None);
                }
                join(&mut all[node], more)
            }
            Before::Few(some) => {
                let mut known = some.get(&node).copied();
                let new = join(&mut known, more);
                some.extend(known.filter(|_| new).map(|known| (node, known)));
                new
            }
        }
    }

    fn each(&self, mut take: impl FnMut(usize, Passed)) {
        match self {
            Before::Most(all) => {
                for (node, known) in all.iter().enumerate() {
                    if let Some(known) = known {
                        take(node, *known);
                    }
                }
            }
            Before::Few(some) => some.iter().for_each(|(node, known)| take(*node, *known)),
        }
    }
}

/// The main programs as one (`body` is `None`), or a called program.
#[derive(Default)]
struct Part {
    body: Option<usize>,
    before: Before,
    /// What holds where it comes back; `None` until it does.
    back: Option<Passed>,
    callers: BTreeSet<(usize, usize)>,
}

pub struct Carried<'w> {
    ways: &'w Ways,
    /// The jumps from a block, and the blocks a called program comes back to elsewhere.
    steps: HashMap<usize, Vec<usize>>,
    elsewhere: HashMap<usize, Vec<(usize, usize)>>,
    /// Whether the written order leads to a block. Where it only counts because nothing else
    /// leads there (behind `M30` or a jump), no run comes.
    written: Vec<bool>,
    /// The blocks that only go to the next one: no jump, no call, no return.
    straight: Vec<bool>,
    calls: bool,
    /// The blocks that run what they call several times.
    repeats: &'w HashSet<usize>,
    /// The steps taken so far.
    steps_taken: Cell<usize>,
}

impl<'w> Carried<'w> {
    pub fn new(ways: &'w Ways, repeats: &'w HashSet<usize>) -> Carried<'w> {
        let mut out = Carried {
            ways,
            steps: HashMap::new(),
            elsewhere: HashMap::new(),
            written: Vec::new(),
            straight: vec![true; ways.end() + 1],
            calls: false,
            repeats,
            steps_taken: Cell::new(0),
        };
        // The places no block stands at are found from the blocks they lead to.
        let mut places: Vec<usize> = Vec::new();
        let mut known: HashSet<usize> = HashSet::new();
        let mut node = 0;
        loop {
            let at = if node <= ways.end() {
                node += 1;
                node - 1
            } else {
                match places.pop() {
                    Some(place) => place,
                    None => break,
                }
            };
            let mut found: Vec<usize> = Vec::new();
            for way in ways.again(at) {
                match way.kin {
                    Kin::Step => out.steps.entry(way.node).or_default().push(at),
                    Kin::Through(body) => {
                        let back = out.elsewhere.entry(way.node).or_default();
                        back.push((body, at));
                        found.push(ways.body(body).start);
                        found.extend(ways.body(body).ends.iter());
                    }
                    Kin::Call => {}
                }
                found.push(way.node);
            }
            for body in ways.bodies(at) {
                out.calls = true;
                found.push(ways.body(*body).start);
                found.extend(ways.body(*body).ends.iter());
            }
            places.extend(
                found
                    .into_iter()
                    .filter(|node| ways.is_place(*node) && known.insert(*node)),
            );
            if at <= ways.end() {
                let above = ways.before(at).last();
                out.written.push(above.is_some_and(|way| way.sure));
                out.straight[at] &= ways.bodies(at).is_empty();
            }
            for body in ways.bodies(at) {
                for end in ways.body(*body).ends.iter() {
                    out.straight
                        .get_mut(*end)
                        .into_iter()
                        .for_each(|s| *s = false);
                }
            }
        }
        for node in out.steps.keys().chain(out.elsewhere.keys()) {
            out.straight
                .get_mut(*node)
                .into_iter()
                .for_each(|s| *s = false);
        }
        for body in out.elsewhere.values().flatten().map(|(body, _)| *body) {
            for end in ways.body(body).ends.iter() {
                out.straight
                    .get_mut(*end)
                    .into_iter()
                    .for_each(|s| *s = false);
            }
        }
        out
    }

    /// The program runs its blocks in the order they are written, and nothing else.
    pub fn plain(&self) -> bool {
        self.steps.is_empty() && self.elsewhere.is_empty() && !self.calls
    }

    /// The bits that can hold before each block, `None` where no run comes. A run begins with
    /// `first`. `None` for a program with too many ways: the steps of all calls count together.
    pub fn before(&self, effects: &HashMap<usize, Effect>, first: u64) -> Option<Vec<Option<u64>>> {
        let ways = self.ways;
        let mut parts = vec![Part {
            before: Before::Most(vec![None; ways.end() + 1]),
            ..Part::default()
        }];
        // The effect of each block, by its place in `known`; 0 for none.
        let mut effect_of: Vec<u32> = vec![0; ways.end() + 1];
        let mut known: Vec<Effect> = vec![Effect::default()];
        for (node, effect) in effects {
            if let Some(place) = effect_of.get_mut(*node) {
                *place = known.len() as u32;
                known.push(*effect);
            }
        }
        let effects = known;
        // A program that is only called by itself, from a block no run comes to, or by a call that
        // does not say which program it runs (`M98 P#1`), still runs when it is chosen: then a run
        // begins there too.
        let mut starts = ways.programs().iter();
        let mut called: HashSet<usize> = HashSet::new();
        let mut part_of: HashMap<usize, usize> = HashMap::new();
        let mut open: Vec<(usize, usize)> = Vec::new();
        for entry in ways.entries().iter().rev() {
            parts[0].before.join(*entry, (first, 0));
            open.push((0, *entry));
        }
        let own = |node: usize, before: Passed| -> (Passed, u64) {
            let effect = match effect_of.get(node) {
                None | Some(0) => return (before, !0),
                Some(place) => &effects[*place as usize],
            };
            let keeps = if effect.optional { !0 } else { !effect.ends };
            let behind = (before.0 & keeps | effect.gives, before.1 & keeps);
            (behind, if effect.optional { !0 } else { !effect.lost })
        };
        let optional = |node: usize| {
            let place = effect_of.get(node).copied().unwrap_or(0);
            effects[place as usize].optional
        };
        let mut steps = self.steps_taken.get();
        let most = LEAST + PASSES * ways.end();
        loop {
            let Some((part, mut node)) = open.pop() else {
                let reached =
                    |start: &usize| called.contains(start) || parts[0].before.get(*start).is_some();
                let Some(start) = starts.find(|start| !reached(start)) else {
                    break;
                };
                parts[0].before.join(*start, (first, 0));
                open.push((0, *start));
                continue;
            };
            let Some(mut before) = parts[part].before.get(node) else {
                continue;
            };
            // Down to the next block that goes somewhere else.
            while self.straight.get(node) == Some(&true) {
                steps += 1;
                let ((gives, lets), known) = own(node, before);
                before = (gives & known, lets & known);
                if self.written.get(node + 1) != Some(&true)
                    || !parts[part].before.join(node + 1, before)
                {
                    break;
                }
                node += 1;
                before = parts[part].before.get(node).unwrap_or(before);
            }
            steps += 1;
            if steps > most {
                return None;
            }
            if self.straight.get(node) == Some(&true) {
                continue;
            }
            let (behind, known) = own(node, before);
            let mut after = ways.passes(node).then_some(behind);
            let mut to: Vec<(usize, Passed)> = Vec::new();
            let none = Vec::new();
            let elsewhere = self.elsewhere.get(&node).unwrap_or(&none);
            let calls = ways.bodies(node).iter().map(|body| (*body, None));
            for (body, target) in calls.chain(elsewhere.iter().map(|(b, t)| (*b, Some(*t)))) {
                if !ways.is_unknown(node) {
                    called.insert(ways.body(body).start);
                }
                let part_called = *part_of.entry(body).or_insert_with(|| {
                    let start = ways.body(body).start;
                    parts.push(Part {
                        body: Some(body),
                        before: Before::Few(HashMap::from([(start, (0, !0))])),
                        ..Part::default()
                    });
                    open.push((parts.len() - 1, start));
                    parts.len() - 1
                });
                parts[part_called].callers.insert((part, node));
                let Some(back) = parts[part_called].back else {
                    continue;
                };
                match target {
                    None => {
                        join(&mut after, through(behind, back));
                    }
                    Some(target) => {
                        let (gives, lets) = through(behind, back);
                        to.push((target, (gives & known, lets & known)));
                    }
                }
            }
            if let Some((gives, lets)) = after {
                let after = (gives & known, lets & known);
                let body = parts[part].body.map(|body| ways.body(body));
                let back = body.is_some_and(|body| body.ends.contains(&node));
                if back && join(&mut parts[part].back, after) {
                    open.extend(parts[part].callers.iter().copied());
                }
                // A return behind a skip mark or an `IF` may not run.
                if !back || optional(node) {
                    to.extend(
                        self.steps
                            .get(&node)
                            .into_iter()
                            .flatten()
                            .map(|n| (*n, after)),
                    );
                    if self.written.get(node + 1) == Some(&true) {
                        to.push((node + 1, after));
                    }
                }
            }
            for (target, bits) in to {
                if parts[part].before.join(target, bits) {
                    open.push((part, target));
                }
            }
        }

        // What every called program is entered with.
        let mut entered = vec![0u64; parts.len()];
        let mut calls_of: Vec<Vec<(usize, u64, u64)>> = vec![Vec::new(); parts.len()];
        for (called, part) in parts.iter().enumerate().skip(1) {
            for (caller, node) in &part.callers {
                let before = parts[*caller].before.get(*node).unwrap_or_default();
                let ((gives, lets), _) = own(*node, before);
                calls_of[*caller].push((called, gives, lets));
                // The second time it starts with what it left the first time.
                if let Some(back) = part.back.filter(|_| self.repeats.contains(node)) {
                    let (gives, lets) = through((gives, lets), back);
                    calls_of[*caller].push((called, gives, lets));
                }
            }
        }
        let mut open: Vec<usize> = (0..parts.len()).collect();
        while let Some(caller) = open.pop() {
            steps += calls_of[caller].len();
            if steps > most {
                return None;
            }
            for (called, gives, lets) in &calls_of[caller] {
                let bits = entered[*called] | gives | lets & entered[caller];
                if bits != entered[*called] {
                    entered[*called] = bits;
                    open.push(*called);
                }
            }
        }
        self.steps_taken.set(steps);
        let mut out: Vec<Option<u64>> = vec![None; ways.end() + 1];
        for (part, entered) in parts.iter().zip(entered) {
            part.before.each(|node, (gives, lets)| {
                if let Some(bits) = out.get_mut(node) {
                    *bits = Some(bits.unwrap_or(0) | gives | lets & entered);
                }
            });
        }
        Some(out)
    }
}
