//! Which spindle turns, on a control whose M functions name one (Fagor CNC 8065: `M3.S1`, `M5.S`).
//!
//! The spindles are `S` and `S1` to `S9`. Without a name `M3` and `M4` start those whose speed
//! stands in the block, else the master spindle, and `M5` stops the master (8065 programming
//! manual, Ref. 1309, p. 120-126 and 130). Which one is the master is a parameter of the machine
//! until `#MASTER` names it (p. 115-117), and no page says which spindle holds the tool. So every
//! answer to both is followed at the same time: a spindle is known to stand where none turns in
//! any of them.

use std::collections::BTreeSet;

/// The spindles by number: bit 0 is `S`, bit 1 `S1`.
type Set = u16;
/// `S9` is the last name.
const NAMES: u8 = 10;
/// More answers than this are none.
const MOST: usize = 1000;

/// One answer: the master, and what turns with it.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Way {
    master: u8,
    on: Set,
    /// Those that went on turning at a tool change: they do not hold the tool.
    kept: Set,
}

#[derive(Default)]
pub struct NamedSpindles {
    ways: BTreeSet<Way>,
    /// The spindles with a speed of the program, or `None` where a speed may have been written
    /// that is not read (a call, a selection).
    speeds: Option<Set>,
}

fn bit(spindle: u8) -> Set {
    1 << spindle
}

/// The place of a spindle: `""` is `S`, `"1"` is `S1`.
pub fn place(number: &str) -> Option<u8> {
    let number = match number {
        "" => 0,
        _ => number.parse().ok()?,
    };
    (number < NAMES).then_some(number)
}

impl NamedSpindles {
    /// Nothing turns, and the machine has the master it has.
    pub fn new(speeds_read: bool) -> NamedSpindles {
        let way = |master| Way {
            master,
            on: 0,
            kept: 0,
        };
        NamedSpindles {
            ways: (0..NAMES).map(way).collect(),
            speeds: speeds_read.then_some(0),
        }
    }

    /// Whether a spindle turns, for all that is known.
    pub fn may_turn(&self) -> bool {
        self.ways.iter().any(|way| way.on != 0)
    }

    pub fn speed(&mut self, spindle: u8) {
        self.speeds = self.speeds.map(|speeds| speeds | bit(spindle));
    }

    /// `#MASTER S2`; `None` for a name that is not read.
    pub fn name_master(&mut self, master: Option<u8>) {
        self.each(|way, next| match master {
            Some(master) => next.push(Way { master, ..way }),
            None => next.extend((0..NAMES).map(|master| Way { master, ..way })),
        });
    }

    /// `M3.S1`, or `M3` with `S1=` in the block.
    pub fn start(&mut self, spindle: u8) {
        self.each(|way, next| {
            next.push(Way {
                on: way.on | bit(spindle),
                ..way
            })
        });
    }

    /// `S1000 M3`. The plain `S` is the speed of the spindle `S`; once `#MASTER` has named another
    /// one, it may be meant for that.
    pub fn start_plain(&mut self, master_named: bool) {
        self.each(|way, next| {
            let on = |spindle| Way {
                on: way.on | bit(spindle),
                ..way
            };
            next.push(on(0));
            if master_named {
                next.push(on(way.master));
            }
        });
    }

    /// `M3` alone. It starts a spindle that has a speed, where one of them can be the master.
    pub fn start_master(&mut self) {
        if let Some(speeds) = self.speeds {
            self.prefer(|way| speeds & bit(way.master) != 0);
        }
        self.each(|way, next| {
            next.push(Way {
                on: way.on | bit(way.master),
                ..way
            })
        });
    }

    /// `M5.S1`. The answer: it may have stopped one.
    pub fn stop(&mut self, spindle: u8) -> bool {
        let turned = self.ways.iter().any(|way| way.on & bit(spindle) != 0);
        self.each(|way, next| next.push(without(way, bit(spindle))));
        turned
    }

    /// `M5`: it is written for a spindle that turns, where one that does can be the master.
    pub fn stop_master(&mut self) {
        self.prefer(|way| way.on & bit(way.master) != 0);
        self.each(|way, next| next.push(without(way, bit(way.master))));
    }

    /// A tool change stops the spindle that holds the tool: one that turns.
    pub fn change_tool(&mut self) {
        self.each(|way, next| {
            let can: Vec<u8> = (0..NAMES)
                .filter(|spindle| way.on & !way.kept & bit(*spindle) != 0)
                .collect();
            if can.is_empty() {
                next.push(way);
            }
            next.extend(can.into_iter().map(|spindle| {
                let left = without(way, bit(spindle));
                Way {
                    kept: left.on,
                    ..left
                }
            }));
        });
    }

    /// Drops the answers that do not hold `with`, if one does.
    fn prefer(&mut self, with: impl Fn(&Way) -> bool) {
        if self.ways.iter().any(&with) {
            self.ways.retain(with);
        }
    }

    fn each(&mut self, step: impl Fn(Way, &mut Vec<Way>)) {
        let mut next = Vec::new();
        for way in &self.ways {
            step(*way, &mut next);
        }
        self.ways = next.into_iter().collect();
        if self.ways.len() > MOST {
            // One spindle that turns on and on: nothing is said.
            let on = Set::MAX;
            self.ways = (0..NAMES)
                .map(|master| Way {
                    master,
                    on,
                    kept: on,
                })
                .collect();
        }
    }
}

fn without(way: Way, spindle: Set) -> Way {
    Way {
        on: way.on & !spindle,
        kept: way.kept & !spindle,
        ..way
    }
}
