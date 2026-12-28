//! What a block leaves in force, carried along the ways of a program ([`crate::ways`]).
//!
//! A state is one bit: "made at this block and not changed since". A block gives bits and ends
//! bits, whatever holds before it. [`Carried::before`] says which bits can hold before each block.
//!
//! [`Ways::forward`] joins all the calls of a program: a subprogram that touches no spindle would
//! carry the `M5` in front of one call to the block behind another call. Here every called program
//! is read once for what it gives and what it lets through, and each call gets back what it sent.

use std::collections::{BTreeSet, HashMap, HashSet};

use crate::ways::{Kin, Ways};

/// How often a block is read again on the average, before the program is given up.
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
    /// The bits nobody can tell behind the block: it runs a program that is not in the text.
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

/// The main programs as one (`body` is `None`), or a called program.
#[derive(Default)]
struct Part {
    body: Option<usize>,
    before: HashMap<usize, Passed>,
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
    calls: bool,
}

impl<'w> Carried<'w> {
    pub fn new(ways: &'w Ways) -> Carried<'w> {
        let mut out = Carried {
            ways,
            steps: HashMap::new(),
            elsewhere: HashMap::new(),
            written: Vec::new(),
            calls: false,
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
            }
        }
        out
    }

    /// The program runs its blocks in the order they are written, and nothing else.
    pub fn plain(&self) -> bool {
        self.steps.is_empty() && self.elsewhere.is_empty() && !self.calls
    }

    /// The bits that can hold before each block, `None` where no run comes. A run begins with
    /// `first`. `None` for a program with too many ways.
    pub fn before(&self, effects: &HashMap<usize, Effect>, first: u64) -> Option<Vec<Option<u64>>> {
        let ways = self.ways;
        let mut parts = vec![Part::default()];
        let mut part_of: HashMap<usize, usize> = HashMap::new();
        let mut open: Vec<(usize, usize)> = Vec::new();
        for entry in ways.entries().iter().rev() {
            parts[0].before.insert(*entry, (first, 0));
            open.push((0, *entry));
        }
        let own = |node: usize, before: Passed| -> (Passed, u64) {
            let Some(effect) = effects.get(&node) else {
                return (before, !0);
            };
            let keeps = if effect.optional { !0 } else { !effect.ends };
            let behind = (before.0 & keeps | effect.gives, before.1 & keeps);
            (behind, !effect.lost)
        };
        let mut steps = 0;
        let most = LEAST + PASSES * ways.end();
        while let Some((part, node)) = open.pop() {
            steps += 1;
            if steps > most {
                return None;
            }
            let (behind, known) = own(node, parts[part].before[&node]);
            let mut after = ways.passes(node).then_some(behind);
            let mut to: Vec<(usize, Passed)> = Vec::new();
            let none = Vec::new();
            let elsewhere = self.elsewhere.get(&node).unwrap_or(&none);
            let calls = ways.bodies(node).iter().map(|body| (*body, None));
            for (body, target) in calls.chain(elsewhere.iter().map(|(b, t)| (*b, Some(*t)))) {
                let called = *part_of.entry(body).or_insert_with(|| {
                    let start = ways.body(body).start;
                    parts.push(Part {
                        body: Some(body),
                        before: HashMap::from([(start, (0, !0))]),
                        ..Part::default()
                    });
                    open.push((parts.len() - 1, start));
                    parts.len() - 1
                });
                parts[called].callers.insert((part, node));
                let Some(back) = parts[called].back else {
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
                if !back || effects.get(&node).is_some_and(|effect| effect.optional) {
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
                let mut known = parts[part].before.get(&target).copied();
                if join(&mut known, bits) {
                    parts[part]
                        .before
                        .extend(known.map(|known| (target, known)));
                    open.push((part, target));
                }
            }
        }

        // What every called program is entered with.
        let mut entered = vec![0u64; parts.len()];
        let mut changed = true;
        while changed {
            changed = false;
            for part in 1..parts.len() {
                let mut bits = entered[part];
                for (caller, node) in &parts[part].callers {
                    let ((gives, lets), _) = own(*node, parts[*caller].before[node]);
                    bits |= gives | lets & entered[*caller];
                }
                changed = changed || bits != entered[part];
                entered[part] = bits;
            }
        }
        let mut out = vec![None; ways.end() + 1];
        for (part, entered) in parts.iter().zip(entered) {
            for (node, (gives, lets)) in &part.before {
                if let Some(bits) = out.get_mut(*node) {
                    *bits = Some(bits.unwrap_or(0) | gives | lets & entered);
                }
            }
        }
        Some(out)
    }
}
