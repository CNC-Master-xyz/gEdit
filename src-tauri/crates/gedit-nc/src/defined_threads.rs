//! The speeds a thread cycle runs at that is defined first and called later (Heidenhain `CYCL DEF
//! 830`, `G830`, `G86`). The control cuts the thread at the speed in force where the cycle is called,
//! not where it is defined, so the two are looked for together, the way [`crate::tap_search`] does
//! it for a tap. A thread keeps no speed: the run scales it and says where.

use std::collections::{BTreeSet, HashMap};

use crate::code_entry::CodeEntries;
use crate::json::Json;
use crate::tap_search::{Effect, Pass, Search, Slot, Tap, Wanted, SLOTS};
use crate::tap_words::{Place, Word};
use crate::ways::{self, Ways};

/// The bit of [`Slot::Defined`].
const DEFINED: u64 = 1 << Slot::Defined as usize;
/// The definitions one walk through the program tells apart; the bit behind them is
/// [`ways::REACHED`].
const AT_ONCE: usize = 62;
/// The most definitions of one program that are searched one by one. The others share a search, and
/// then a speed names one thread it runs at, not each of them.
const MOST: usize = 2 * AT_ONCE;

/// Whether the code defines a cycle that cuts a thread and is no tap.
pub fn is_one(entry: &Json, codes: &CodeEntries) -> bool {
    let read = codes.of(entry);
    let taps = read.tapping || read.tapping_elsewhere;
    read.sets.text("cycle") == Some("define") && read.pitch_feed && !taps
}

/// A speed a thread cycle runs at.
#[derive(Clone, Debug)]
pub struct ThreadRun {
    /// The word.
    pub place: Place,
    /// The code that defines the cycle, and its line.
    pub code: String,
    pub line: i64,
    /// The line that calls the cycle, where the word stands behind the definition.
    pub at: Option<i64>,
    /// The line where the program ends or comes back with the cycle still defined: it calls the
    /// cycle nowhere, and the program that called it may.
    pub back: Option<i64>,
    /// No jump, call or condition stands between the word and the thread.
    pub sure: bool,
}

/// The thread cycles a program defines.
#[derive(Default)]
pub struct DefinedThreads {
    threads: Vec<Tap>,
    effects: HashMap<usize, Vec<Effect>>,
}

/// The program the search goes through.
pub struct Text<'t> {
    pub ways: &'t Ways,
    pub words: &'t HashMap<usize, Vec<Word>>,
    /// What can be in force before each block, the bits of the master spindles among them.
    pub held: &'t [u64],
    /// The blocks that choose the master spindle.
    pub masters: &'t HashMap<usize, (usize, bool)>,
    /// The blocks that call the cycle defined last.
    pub calls: &'t [usize],
    /// The line number of a block.
    pub number: &'t dyn Fn(usize) -> i64,
}

impl DefinedThreads {
    pub fn is_empty(&self) -> bool {
        self.threads.is_empty()
    }

    /// A block that defines a thread cycle.
    pub fn begins(&mut self, node: usize, code: &str, line: i64, optional: bool) {
        self.threads.push(Tap {
            node,
            code: code.to_string(),
            line,
            source: None,
            own_feed: false,
            turns: None,
            thread: true,
        });
        let tap = Some(self.threads.len() - 1);
        let effects = self.effects.entry(node).or_default();
        effects.push(Effect { tap, optional });
    }

    /// A block that defines another cycle.
    pub fn ends(&mut self, node: usize, optional: bool) {
        let effects = self.effects.entry(node).or_default();
        effects.push(Effect {
            tap: None,
            optional,
        });
    }

    /// The speeds the threads run at, in the order of the definitions.
    pub fn runs(&self, text: &Text) -> Vec<ThreadRun> {
        let mut out = Vec::new();
        let mut from = 0;
        while from < self.threads.len() {
            let alone = from < MOST;
            let to = match alone {
                true => self.threads.len().min(from + AT_ONCE),
                false => self.threads.len(),
            };
            self.runs_of(from, to, alone, text, &mut out);
            from = to;
        }
        out
    }

    /// The same for the definitions `from` to `to`, `alone` one by one.
    fn runs_of(&self, from: usize, to: usize, alone: bool, text: &Text, out: &mut Vec<ThreadRun>) {
        let bit = |tap: usize| match alone {
            true if (from..to).contains(&tap) => 1u64 << (tap - from),
            false if tap >= from => 1,
            _ => 0,
        };
        let through = |node: usize, before: u64| {
            let effects = self.effects.get(&node).into_iter().flatten();
            effects.fold(before, |bits, effect| {
                let kept = match effect.optional {
                    true => bits,
                    false => bits & ways::REACHED,
                };
                kept | effect.tap.map_or(0, bit)
            })
        };
        let on = text.ways.forward(0, &through);
        // The slot of the search says whether one of them is in force; the bits of the master spindles
        // stay.
        let held = |(node, held): (usize, &u64)| {
            let in_force = on[node] & !ways::REACHED != 0;
            held & !((1 << SLOTS.len()) - 1) | if in_force { DEFINED } else { 0 }
        };
        let held: Vec<u64> = text.held.iter().enumerate().map(held).collect();
        let effects: [HashMap<usize, Vec<Effect>>; SLOTS.len()] =
            std::array::from_fn(|slot| match slot == Slot::Defined as usize {
                true => self.effects.clone(),
                false => HashMap::new(),
            });
        for first in from..if alone { to } else { from + 1 } {
            let its = |tap: &Tap| match alone {
                true => std::ptr::eq(tap, &self.threads[first]),
                false => tap.node >= self.threads[from].node,
            };
            let reached = |nodes: &[usize]| {
                let mut runs: [Vec<usize>; SLOTS.len()] = Default::default();
                let here = |node: &usize| through(*node, on[*node]) & bit(first) != 0;
                let nodes: BTreeSet<usize> = nodes.iter().copied().filter(here).collect();
                runs[Slot::Defined as usize].extend(nodes);
                runs
            };
            let calls = reached(text.calls);
            // Nothing here calls it: the program that comes back may leave it to its caller.
            let doubtful = match calls.iter().all(Vec::is_empty) {
                true => reached(text.ways.returns()),
                false => Default::default(),
            };
            let (ways, words) = (text.ways, text.words);
            let mut search = Search::new(ways, words, &effects, &self.threads, &held, text.masters);
            search.run(&Pass {
                wanted: Wanted::Master,
                runs: &calls,
                alone: &[],
                doubtful: &doubtful,
                at: &|_| true,
                master: None,
                taps: &its,
            });
            for hit in search.finish().iter().filter(|hit| hit.word.number) {
                let Some(tap) = hit.tap.map(|tap| &self.threads[tap]) else {
                    continue;
                };
                out.push(ThreadRun {
                    place: hit.word.place,
                    code: tap.code.clone(),
                    line: tap.line,
                    at: hit.runs.map(text.number),
                    back: hit.doubt.map(text.number),
                    sure: hit.sure && !hit.lost,
                });
            }
        }
    }
}
