//! A random comparison for the position commands (Translate, Mirror, Rotate, Address Arithmetic).
//!
//! Short programs are written by a generator, a command changes them (or a selection of them), and
//! a small simulator runs the program before and after: with every skip switch on and off, with a
//! few values of the variables, through jumps, loops and calls. The judge compares the two paths:
//! every move of the selection has to be the moved, mirrored or turned one, and every move outside
//! has to end where it did. The simulator reads the text on its own. It uses nothing of the
//! crate's path tracker or modal interpreter, so that it does not share their faults.
//!
//! The comparison itself is ignored by default. In `src-tauri/crates/gedit-nc`:
//!
//! ```text
//! COMPARE_OUT=/tmp/branch.tsv COMPARE_RUNS=60000 \
//!     cargo test --locked --profile replay --test position_compare -- --ignored --nocapture
//! python3 ../../../tests/gen/compare_positions.py /tmp/branch.tsv            # what is wrong
//! python3 ../../../tests/gen/compare_positions.py /tmp/base.tsv /tmp/branch.tsv
//! ```
//!
//! For the second form run the same file in the tree to compare with: copy it to `tests/` of an
//! older tree of the crate. It needs only `commands::run`, `Json` and the resolved fixtures, and
//! the same settings write the same programs there.
//!
//! | Variable | Meaning (default) |
//! |---|---|
//! | `COMPARE_OUT` | The file with the answers (`position_compare.tsv` in the system's temporary folder) |
//! | `COMPARE_RUNS` | About how many runs, shared by the dialects (60000) |
//! | `COMPARE_SEED` | The first seed (1) |
//! | `COMPARE_THREADS` | Threads, 1 to 4 (4) |
//! | `COMPARE_DIALECTS` | Of `fanuc,fanuc-t,haas,mazak,mazak-t,brother,okuma,okuma-t,sinumerik,sinumerik-t,klartext` (all) |
//! | `COMPARE_FAMILIES` | The shapes beside plain contours: `zero,retract,cycles,skip,jumps,loops,calls,frame,inc,arcs,vars,rotary` (all; `plain` for none) |
//! | `COMPARE_COMMANDS` | Of `tx,ty,tz,mx,my,mz,r90,r37,ax,az` (all) |
//! | `COMPARE_SHRINK` | So many wrong runs per dialect, command and cause are made short (2) |
//! | `COMPARE_SHOW` | One run per line, by its id (`fanuc:17:r90:3-6`) or with a program of your own (`fanuc:r90:G17 G90 G0 X5. Y5. \| [G0 X9.] \| M30`): print it and end |
//!
//! The classes: `refused` (nothing changed, with a reason), `unchanged` (nothing to do), `left`
//! (changed, with blocks left and listed), `right`, `warned` (the path is not the wanted one, and a
//! finding says so), `behind` (the selection is right, but a move behind it starts from its end, which
//! has moved, and nothing says so), `wrong` (the selection is not right, without a word), `panic`.
//!
//! What the simulator does not know: tool radius compensation, planes other than G17 (G18 on a
//! lathe), units, scaling and mirror codes, polar and FK moves, `G66`, lathe cycles, the setting of
//! a machine. An axis it cannot place is not judged. Every zero point has an offset of its own, so
//! a value taken over from another zero point is another place.
//!
//! What it takes for given: `G28` and `G30` without an axis move every axis to a machine position,
//! so does `G20 HP=`; a turned rotary axis makes every change of the selection wrong (but a shift
//! along Y); the end of the program starts it again only behind `M99` or `RET`. A first cut from an
//! unmoved start whose block writes all its words is not `wrong`, the cause column has `lead-in`.

// An axis is an index all through this file.
#![allow(clippy::needless_range_loop)]

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use gedit_nc::commands;
use gedit_nc::json::{Json, Obj};

// -- dialects ------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum D {
    Fanuc,
    FanucT,
    Haas,
    Mazak,
    MazakT,
    Brother,
    Okuma,
    OkumaT,
    Sinumerik,
    SinumerikT,
    Klartext,
}

const DIALECTS: [(D, &str, &str); 11] = [
    (D::Fanuc, "fanuc", "fanuc-gcode/defaults"),
    (D::FanucT, "fanuc-t", "fanuc-lathe/defaults"),
    (D::Haas, "haas", "haas/defaults"),
    (D::Mazak, "mazak", "mazak/defaults"),
    (D::MazakT, "mazak-t", "mazak-t/defaults"),
    (D::Brother, "brother", "brother/defaults"),
    (D::Okuma, "okuma", "okuma-osp-mill/preset-okuma-real"),
    (D::OkumaT, "okuma-t", "okuma-osp/preset-okuma-1mm"),
    (D::Sinumerik, "sinumerik", "sinumerik-mill/defaults"),
    (D::SinumerikT, "sinumerik-t", "sinumerik/defaults"),
    (D::Klartext, "klartext", "heidenhain-klartext/defaults"),
];

impl D {
    fn row(self) -> (D, &'static str, &'static str) {
        *DIALECTS.iter().find(|row| row.0 == self).expect("a row")
    }
    fn name(self) -> &'static str {
        self.row().1
    }
    fn named(name: &str) -> D {
        let found = DIALECTS.iter().find(|row| row.1 == name);
        found.unwrap_or_else(|| panic!("no dialect {name}")).0
    }
    fn lathe(self) -> bool {
        matches!(self, D::FanucT | D::MazakT | D::OkumaT | D::SinumerikT)
    }
    /// Distances are `U` and `W`; there is no `G90` and `G91`.
    fn uw(self) -> bool {
        matches!(self, D::FanucT | D::MazakT)
    }
    fn siemens(self) -> bool {
        matches!(self, D::Sinumerik | D::SinumerikT)
    }
    fn okuma(self) -> bool {
        matches!(self, D::Okuma | D::OkumaT)
    }
    /// `#1`, `M98`, `WHILE[..]DO1`.
    fn fanuc_like(self) -> bool {
        !self.siemens() && !self.okuma() && self != D::Klartext
    }
}

const FAMILIES: [&str; 12] = [
    "zero", "retract", "cycles", "skip", "jumps", "loops", "calls", "frame", "inc", "arcs", "vars",
    "rotary",
];

// -- the program as the simulator reads it ----------------------------------------------------

/// `v0 * sign + k`: a number, or a variable (`#1` is 0).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Num {
    var: Option<(u8, f64)>,
    k: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum How {
    Modal,
    Abs,
    Inc,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Motion {
    Rapid,
    Feed,
    /// Clockwise, or not.
    Arc(bool),
}

#[derive(Clone, Debug)]
struct Cond {
    var: u8,
    op: &'static str,
    value: f64,
}

#[derive(Clone, Debug, Default)]
enum Flow {
    #[default]
    Next,
    Goto(String),
    While,
    EndWhile,
    /// `FOR R2=1 TO 3`.
    For(u8, f64, f64),
    EndFor,
    Call(String, u32),
    /// `CALL LBL 1 REP 2`: back to the label, so many times.
    Repeat(String, u32),
    Return,
    End,
    Set(u8, Num),
}

/// A line that takes the axis words for itself.
#[derive(Clone, Debug, Default, PartialEq)]
enum Takes {
    #[default]
    Move,
    /// To the reference point; without an axis word all axes go.
    Home,
    /// `G52`, `TRANS`: the shift of the axes that are written; `true` clears the others.
    Shift(bool),
    /// `ATRANS`.
    ShiftMore,
    /// `G92`: the point the tool stands at gets these values.
    SetHere,
    /// `G10 L2 P1`.
    SetZero(usize),
    /// The frame turns by the angle about the written point; `true`: the point is a shift too.
    Turn(f64, bool),
    /// The level a drilling cycle returns to (Okuma `G71 Z50`).
    ReturnLevel,
    Nothing,
}

#[derive(Clone, Debug, PartialEq)]
enum Cycle {
    /// `G81 X Y Z R`.
    Iso,
    /// `CYCLE81(RTP, RFP, SDIS, DP)`; with `MCALL`.
    Levels([f64; 4], bool),
    /// `CYCL DEF 200`: `Q200, Q201, Q203, Q204`.
    Q([f64; 4]),
}

#[derive(Clone, Debug, Default)]
struct Line {
    /// The skip switch of the line: 1 is the first.
    skip: Option<u8>,
    label: Option<String>,
    /// The head of a program or subprogram.
    head: Option<String>,
    cond: Option<Cond>,
    flow: Flow,
    motion: Option<Motion>,
    abs: Option<bool>,
    zero: Option<usize>,
    takes: Takes,
    /// Ends the turned frame.
    unturn: bool,
    /// Ends the programmable shift.
    unshift: bool,
    /// Polar or cylinder mode of a lathe: on, off.
    polar: Option<bool>,
    tool: bool,
    machine: bool,
    cycle: Option<Cycle>,
    cycle_off: bool,
    /// `G99`, Okuma `M54`: back to R; `Some(2)`: to the level of `G71`; `Some(0)`: to the start.
    back: Option<u8>,
    call_cycle: bool,
    words: [Option<(How, Num)>; 3],
    b: Option<(How, Num)>,
    r: Option<f64>,
    ij: [Option<f64>; 2],
    pole: bool,
    repeat: u32,
    /// The text belongs to the block above.
    joined: bool,
}

fn number(text: &str) -> Option<f64> {
    let text = text.strip_prefix('+').unwrap_or(text);
    text.parse::<f64>().ok()
}

/// `5.`, `-3`, `#1`, `-R1`, `+Q1`, `R1+1`, `#1+1.`.
fn value(text: &str) -> Option<Num> {
    if let Some(k) = number(text) {
        return Some(Num { var: None, k });
    }
    let (sign, rest) = match text.strip_prefix('-') {
        Some(rest) => (-1.0, rest),
        None => (1.0, text.strip_prefix('+').unwrap_or(text)),
    };
    let rest = rest.strip_prefix(['#', 'R', 'V', 'Q'])?;
    let digit = rest.chars().next()?.to_digit(10)? as u8;
    let more = rest[1..].trim();
    let k = match more {
        "" => 0.0,
        _ => number(&more.replace(' ', "").replace("++", "+"))?,
    };
    (digit >= 1).then_some(Num {
        var: Some((digit - 1, sign)),
        k,
    })
}

fn cond(text: &str) -> Option<Cond> {
    let ops = [
        ("EQU", "="),
        ("EQ", "="),
        ("NE", "!"),
        ("LT", "<"),
        ("GT", ">"),
        ("==", "="),
        ("<", "<"),
        (">", ">"),
    ];
    for (written, op) in ops {
        if let Some((left, right)) = text.split_once(written) {
            let var = value(left.trim())?.var?.0;
            let value = number(right.trim())?;
            return Some(Cond { var, op, value });
        }
    }
    None
}

/// The address words of a block: `X5.`, `X=IC(5)`, `RPL=30`, `ROT+30`.
fn address_words(text: &str) -> Option<Vec<(String, String)>> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut at = 0;
    while at < chars.len() {
        if chars[at] == ' ' {
            at += 1;
            continue;
        }
        let from = at;
        while at < chars.len() && chars[at].is_ascii_alphabetic() {
            at += 1;
        }
        if at == from {
            return None;
        }
        let key: String = chars[from..at].iter().collect();
        if at < chars.len() && chars[at] == '=' {
            at += 1;
        }
        let start = at;
        let mut depth = 0;
        while at < chars.len() {
            let c = chars[at];
            depth += i32::from(c == '(') - i32::from(c == ')');
            let variable = at == start || (at == start + 1 && !chars[start].is_ascii_digit());
            let part = c.is_ascii_digit()
                || "+-.#(),=".contains(c)
                || depth > 0
                || (variable && at > start - 1 && chars[start - 1] == '=');
            if !part {
                break;
            }
            at += 1;
        }
        out.push((key, chars[start..at].iter().collect()));
    }
    Some(out)
}

fn motion_of(code: i32) -> Option<Motion> {
    match code {
        0 => Some(Motion::Rapid),
        10 => Some(Motion::Feed),
        20 => Some(Motion::Arc(true)),
        30 => Some(Motion::Arc(false)),
        _ => None,
    }
}

const AXES: [&str; 3] = ["X", "Y", "Z"];

/// One line of a G-code dialect. `None`: the simulator cannot read it.
fn read_iso(d: D, text: &str) -> Option<Line> {
    let mut line = Line {
        repeat: 1,
        ..Line::default()
    };
    let mut rest = text.trim();
    if let Some(more) = rest.strip_prefix('/') {
        let digit = more.chars().next().and_then(|c| c.to_digit(10));
        // Sinumerik: `/` is `/0`, the first of the levels; `/1` is the second (840D sl NC
        // programming 2019, p. 53). Elsewhere `/` is `/1`.
        let first = if d.siemens() { 0 } else { 1 };
        line.skip = Some(match digit {
            Some(digit) => digit as u8 + 1 - first,
            None => 1,
        });
        rest = more[usize::from(digit.is_some())..].trim_start();
    }
    if d.siemens() {
        if let Some(name) = rest.strip_prefix("PROC ") {
            line.head = Some(name.trim_end_matches(" SAVE").to_string());
            line.takes = Takes::Nothing;
            return Some(line);
        }
    } else if let Some(number) = rest.strip_prefix('O') {
        if number.parse::<u32>().is_ok() {
            line.head = Some(number.to_string());
            line.takes = Takes::Nothing;
            return Some(line);
        }
    }
    if let Some(more) = rest.strip_prefix('N') {
        let (number, more) = more.split_once(' ').unwrap_or((more, ""));
        number.parse::<u32>().ok()?;
        line.label = Some(number.to_string());
        rest = more;
    }
    let count = |text: &str| -> Option<(String, u32)> {
        let mut parts = text.split_whitespace();
        let name = parts.next()?.to_string();
        let times = match parts.next() {
            Some(times) => times[1..].parse().ok()?,
            None => 1,
        };
        Some((name, times))
    };
    if d.siemens() {
        if let Some(more) = rest.strip_prefix("IF ") {
            let (test, to) = more.split_once(" GOTO")?;
            line.cond = Some(cond(test)?);
            line.flow = Flow::Goto(to[1..].trim().trim_start_matches('N').to_string());
            return Some(line);
        }
        if let Some(more) = rest.strip_prefix("WHILE ") {
            line.cond = Some(cond(more)?);
            line.flow = Flow::While;
            return Some(line);
        }
        if let Some(more) = rest.strip_prefix("FOR ") {
            let (from, to) = more.split_once(" TO ")?;
            let (var, from) = from.split_once('=')?;
            line.flow = Flow::For(value(var)?.var?.0, number(from)?, number(to)?);
            return Some(line);
        }
        line.flow = match rest {
            "ENDWHILE" => Flow::EndWhile,
            "ENDFOR" => Flow::EndFor,
            "RET" | "M17" => Flow::Return,
            _ if rest.starts_with("GOTO") => {
                Flow::Goto(rest[5..].trim().trim_start_matches('N').to_string())
            }
            _ if rest.starts_with("SUB") || rest.starts_with("L9") => {
                let (name, times) = count(rest)?;
                Flow::Call(name, times)
            }
            _ => Flow::Next,
        };
    } else if d.okuma() {
        if let Some(more) = rest.strip_prefix("IF[") {
            let (test, to) = more.split_once(']')?;
            line.cond = Some(cond(test)?);
            line.flow = Flow::Goto(to.trim().strip_prefix('N')?.to_string());
            return Some(line);
        }
        line.flow = match rest {
            "RTS" => Flow::Return,
            _ if rest.starts_with("GOTO N") => Flow::Goto(rest[6..].to_string()),
            _ if rest.starts_with("CALL O") => {
                let (name, times) = count(&rest[6..])?;
                Flow::Call(name, times)
            }
            _ => Flow::Next,
        };
    } else {
        if let Some(more) = rest.strip_prefix("IF[") {
            let (test, to) = more.split_once(']')?;
            line.cond = Some(cond(test)?);
            match to.strip_prefix("GOTO") {
                Some(to) => {
                    line.flow = Flow::Goto(to.trim().to_string());
                    return Some(line);
                }
                None => rest = to.strip_prefix("THEN ")?,
            }
        } else if let Some(more) = rest.strip_prefix("WHILE[") {
            line.cond = Some(cond(more.split_once(']')?.0)?);
            line.flow = Flow::While;
            return Some(line);
        } else if rest.starts_with("END") {
            line.flow = Flow::EndWhile;
        } else if let Some(to) = rest.strip_prefix("GOTO") {
            line.flow = Flow::Goto(to.trim().to_string());
        } else if rest == "M99" {
            line.flow = Flow::Return;
        } else if let Some(call) = rest.strip_prefix("M98 P") {
            let (name, times) = count(call)?;
            line.flow = Flow::Call(name, times);
        } else if let Some(call) = rest.strip_prefix("M97 P") {
            let (name, times) = count(call)?;
            line.flow = Flow::Call(format!("N{name}"), times);
        }
    }
    if !matches!(line.flow, Flow::Next) {
        return Some(line);
    }
    // `#1=#1+1`.
    if rest.starts_with(['#', 'R', 'V']) {
        if let Some((left, right)) = rest.split_once('=') {
            if let (Some(var), Some(num)) = (value(left).and_then(|v| v.var), value(right)) {
                line.flow = Flow::Set(var.0, num);
                return Some(line);
            }
        }
    }
    if d.siemens() {
        let (modal, call) = match rest.strip_prefix("MCALL") {
            Some(call) => (true, call.trim()),
            None => (false, rest),
        };
        if modal && call.is_empty() {
            line.cycle_off = true;
            return Some(line);
        }
        if let Some(list) = call.strip_prefix("CYCLE81(") {
            let list = list.strip_suffix(')')?.split(',').map(number);
            let list: Vec<f64> = list.collect::<Option<_>>()?;
            line.cycle = Some(Cycle::Levels(list.try_into().ok()?, modal));
            return Some(line);
        }
    }
    let words = address_words(rest)?;
    let find = |key: &str| words.iter().find(|(k, _)| k == key);
    let first = |key: &str| find(key).and_then(|(_, text)| number(text));
    for (key, text) in &words {
        let code = || -> Option<i32> { Some((number(text)? * 10.0).round() as i32) };
        match key.as_str() {
            "G" => {
                let code = code()?;
                if let Some(motion) = motion_of(code) {
                    line.motion = Some(motion);
                    continue;
                }
                match code {
                    900 | 910 if !d.uw() => line.abs = Some(code == 900),
                    150 if d.okuma() => line.zero = Some(first("H")? as usize),
                    540..=590 if !d.okuma() && code % 10 == 0 => {
                        line.zero = Some((code / 10 - 53) as usize)
                    }
                    541 => line.zero = Some(100 + first("P")? as usize),
                    1540 if d == D::Haas => line.zero = Some(100 + first("P")? as usize),
                    5000 if d.siemens() => line.zero = Some(0),
                    5050..=5990 if d.siemens() => line.zero = Some(code as usize / 10 - 500),
                    520 if d.fanuc_like() => line.takes = Takes::Shift(false),
                    920 if !d.lathe() && !d.siemens() => line.takes = Takes::SetHere,
                    500 if d.uw() || d == D::OkumaT => line.takes = Takes::SetHere,
                    100 if d.okuma() => line.unturn = true,
                    110 if d == D::Okuma => line.takes = Takes::Turn(first("P")?, true),
                    100 => {
                        (first("L")? == 2.0).then_some(())?;
                        line.takes = Takes::SetZero(first("P")? as usize);
                    }
                    280 | 300 if !d.siemens() => line.takes = Takes::Home,
                    200 if d == D::OkumaT => line.takes = Takes::Home,
                    740 | 750 if d.siemens() => line.takes = Takes::Home,
                    530 if !d.okuma() => line.machine = true,
                    680 if !d.lathe() => line.takes = Takes::Turn(first("R")?, false),
                    690 if !d.lathe() => line.unturn = true,
                    121 | 131 if d.uw() => line.polar = Some(code == 121),
                    1370 | 1360 if d == D::OkumaT => line.polar = Some(code == 1370),
                    800 => line.cycle_off = true,
                    810..=830 if !d.lathe() => line.cycle = Some(Cycle::Iso),
                    980 | 990 if !d.lathe() => line.back = Some(u8::from(code == 990)),
                    710 if d == D::Okuma => line.takes = Takes::ReturnLevel,
                    1000 if d == D::Brother => line.tool = true,
                    170 | 180 | 210 | 710 | 40 | 400 | 490 => {}
                    430 if !d.okuma() => {}
                    560 if d.okuma() => {}
                    _ => return None,
                }
            }
            "M" => match text.as_str() {
                "6" => line.tool = true,
                "30" | "02" | "2" => line.flow = Flow::End,
                "53" if d == D::Okuma => line.back = Some(2),
                "54" if d == D::Okuma => line.back = Some(1),
                "3" | "8" | "9" | "1" => {}
                _ => return None,
            },
            "SUPA" => line.machine = true,
            "TRANS" => {
                line.takes = Takes::Shift(true);
                line.unturn = true;
            }
            "ATRANS" => line.takes = Takes::ShiftMore,
            "ROT" => {
                line.unshift = true;
                match first("RPL") {
                    Some(angle) => line.takes = Takes::Turn(angle, false),
                    None => line.unturn = true,
                }
            }
            "TRANSMIT" => line.polar = Some(true),
            "TRAFOOF" => line.polar = Some(false),
            "X" | "Y" | "Z" | "B" => {
                let how = match text.get(..3) {
                    Some("IC(") => How::Inc,
                    Some("AC(") => How::Abs,
                    _ => How::Modal,
                };
                let text = match how {
                    How::Modal => text.as_str(),
                    _ => text[3..].strip_suffix(')')?,
                };
                if key == "B" {
                    line.b = Some((how, value(text)?));
                    continue;
                }
                let axis = AXES.iter().position(|axis| axis == key)?;
                // `G74 Z1=0`: the machine axis.
                let text = text.strip_prefix("1=").unwrap_or(text);
                line.words[axis] = Some((how, value(text)?));
            }
            "U" | "W" if d.uw() => {
                let axis = if key == "U" { 0 } else { 2 };
                line.words[axis] = Some((How::Inc, value(text)?));
            }
            "I" | "J" => line.ij[usize::from(key == "J")] = Some(number(text)?),
            "R" | "CR" => line.r = Some(number(text)?),
            "K" | "L" if line.cycle.is_some() => line.repeat = number(text)? as u32,
            "C" | "F" | "S" | "T" | "H" | "D" | "P" | "L" | "Q" | "RPL" | "HP" => {}
            _ => return None,
        }
    }
    let written = line.words.iter().any(Option::is_some);
    if line.takes == Takes::Shift(true) && !written {
        line.unshift = true;
        line.takes = Takes::Nothing;
    }
    Some(line)
}

fn read_klartext(lines: &[String]) -> Option<Vec<Line>> {
    let mut out: Vec<Line> = Vec::new();
    let mut open: Option<usize> = None;
    for text in lines {
        let mut line = Line {
            repeat: 1,
            ..Line::default()
        };
        let mut rest = text.trim();
        if let Some(at) = open {
            // A line of the cycle above: `Q203=+0 ;SURFACE ~`.
            line.joined = true;
            let q = rest.split([' ', ';']).next()?;
            let (name, value) = q.split_once('=')?;
            let slot = match name {
                "Q200" => Some(0),
                "Q201" => Some(1),
                "Q203" => Some(2),
                "Q204" => Some(3),
                _ => None,
            };
            if let (Some(slot), Some(Cycle::Q(q))) = (slot, &mut out[at].cycle) {
                q[slot] = number(value)?;
            }
            if !rest.ends_with('~') {
                open = None;
            }
            out.push(line);
            continue;
        }
        if let Some(more) = rest.strip_prefix('/') {
            line.skip = Some(1);
            rest = more.trim_start();
        }
        let words: Vec<&str> = rest.split_whitespace().collect();
        let set = |line: &mut Line, words: &[&str]| -> Option<()> {
            for word in words {
                let (how, word) = match word.strip_prefix('I') {
                    Some(word) => (How::Inc, word),
                    None => (How::Abs, *word),
                };
                match word.split_at(1) {
                    ("X" | "Y" | "Z", text) => {
                        let axis = AXES.iter().position(|axis| word.starts_with(axis))?;
                        line.words[axis] = Some((how, value(text)?));
                    }
                    ("B", text) => line.b = Some((how, value(text)?)),
                    ("R", "0") => {}
                    ("R", text) => line.r = Some(number(text)?),
                    ("F", _) => {}
                    ("D", text) => line.motion = Some(Motion::Arc(text == "R-")),
                    ("M", "91") => line.machine = true,
                    ("M", "99") => line.call_cycle = true,
                    ("M", "30") => line.flow = Flow::End,
                    ("M", "3" | "8" | "9") => {}
                    _ => return None,
                }
            }
            Some(())
        };
        match words.as_slice() {
            ["BEGIN", ..] => line.head = Some("0".to_string()),
            ["END", ..] => line.flow = Flow::End,
            ["M30"] => line.flow = Flow::End,
            ["TOOL", "CALL", ..] => line.tool = true,
            ["LBL", "0"] => line.flow = Flow::Return,
            ["LBL", name] => line.label = Some(name.to_string()),
            ["CALL", "LBL", name] => line.flow = Flow::Call(name.to_string(), 1),
            ["CALL", "LBL", name, "REP", times] => {
                line.flow = Flow::Repeat(name.to_string(), times.parse().ok()?)
            }
            ["CALL", "PGM", name] => line.flow = Flow::Call(name.to_string(), 1),
            ["FN", _, "IF", left, op, right, "GOTO", "LBL", name] => {
                line.cond = Some(cond(&format!("{left} {op} {right}"))?);
                line.flow = Flow::Goto(name.to_string());
            }
            ["FN", _, var, "=", rest @ ..] => {
                let num = value(&rest.concat())?;
                line.flow = Flow::Set(value(var)?.var?.0, num);
            }
            ["CYCL", "DEF", "247", .., datum] => {
                line.zero = Some(number(datum.strip_prefix("Q339=")?)? as usize)
            }
            ["CYCL", "DEF", "7.0", ..] | ["CYCL", "DEF", "10.0", ..] => {}
            ["CYCL", "DEF", part, word] if part.starts_with("7.") => {
                set(&mut line, &[word])?;
                line.takes = Takes::Shift(false);
            }
            ["CYCL", "DEF", "10.1", word] => {
                let angle = number(word.strip_prefix("ROT")?)?;
                match angle == 0.0 {
                    true => line.unturn = true,
                    false => line.takes = Takes::Turn(angle, false),
                }
            }
            ["CYCL", "DEF", "200", ..] => {
                line.cycle = Some(Cycle::Q([0.0; 4]));
                open = Some(out.len());
            }
            ["CYCL", "CALL"] => line.call_cycle = true,
            ["L", "M140", "MB", "MAX"] => {
                line.takes = Takes::Home;
                line.words[2] = Some((How::Abs, Num { var: None, k: 0.0 }));
            }
            ["CC", rest @ ..] => {
                set(&mut line, rest)?;
                line.pole = true;
            }
            ["L", rest @ ..] => {
                line.motion = Some(match rest.contains(&"FMAX") {
                    true => Motion::Rapid,
                    false => Motion::Feed,
                });
                set(&mut line, rest)?;
            }
            ["C" | "CR", rest @ ..] => set(&mut line, rest)?,
            _ => return None,
        }
        out.push(line);
    }
    open.is_none().then_some(out)
}

/// The program, or `None` where the simulator cannot read a line or a loop has no end.
fn read(d: D, lines: &[String]) -> Option<Vec<Line>> {
    let out = match d {
        D::Klartext => read_klartext(lines)?,
        _ => {
            let read = lines.iter().map(|line| read_iso(d, line));
            read.collect::<Option<Vec<Line>>>()?
        }
    };
    let mut open = 0i32;
    let mut ended = true;
    for line in &out {
        // A program that runs into the next one is no program.
        if line.head.is_some() && !ended {
            return None;
        }
        ended = matches!(line.flow, Flow::End | Flow::Return)
            && line.skip.is_none()
            && line.cond.is_none();
        open += match line.flow {
            Flow::While | Flow::For(..) => 1,
            Flow::EndWhile | Flow::EndFor => -1,
            _ => 0,
        };
        let end = matches!(line.flow, Flow::End | Flow::Return);
        if open < 0 || (open > 0 && end && line.skip.is_none() && line.cond.is_none()) {
            return None;
        }
    }
    let last = out.last()?;
    let ends = matches!(last.flow, Flow::End | Flow::Return) && last.skip.is_none();
    (open == 0 && ends).then_some(out)
}

// -- the simulator ----------------------------------------------------------------------------

/// Where the value of an axis comes from.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Tag {
    /// A word of the program.
    Program,
    /// The reference point or a position in machine coordinates.
    Machine,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Move(Motion),
    Drill,
    Home,
}

/// One move, in machine coordinates.
#[derive(Clone, Debug)]
struct Step {
    /// From 0.
    line: usize,
    kind: Kind,
    from: [f64; 3],
    from_tag: [Tag; 3],
    to: [f64; 3],
    tag: [Tag; 3],
    wrote: [bool; 3],
    distance: [bool; 3],
    /// The zero point with its shifts.
    base: [f64; 3],
    turned: bool,
    rotary: bool,
    centre: Option<[f64; 2]>,
    /// An arc without a radius and a centre: the control stops with an alarm.
    alarm: bool,
    /// The levels of a drilling cycle, and whether they are positions.
    levels: Vec<f64>,
    absolute_levels: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct Env {
    /// The switches that are on: such a line is passed over.
    skip: [bool; 3],
    vars: [f64; 3],
    start: usize,
}

struct State {
    at: [f64; 3],
    tag: [Tag; 3],
    abs: bool,
    motion: Motion,
    zero: usize,
    offsets: HashMap<usize, [f64; 3]>,
    shift: [f64; 3],
    here: [f64; 3],
    /// Angle, and the point the frame turns about.
    turn: Option<(f64, [f64; 2])>,
    polar: bool,
    b: f64,
    cycle: Option<Cycle>,
    levels: [Option<(bool, f64)>; 2],
    start_z: f64,
    back: u8,
    return_level: f64,
    pole: Option<[f64; 2]>,
}

/// The place of a zero point on the machine: each one is another place.
fn offset_of(zero: usize) -> [f64; 3] {
    let k = zero as f64;
    [
        -310.37 - 41.31 * k,
        -205.19 + 17.73 * k,
        -402.83 + 9.17 * (k % 7.0),
    ]
}

/// The point an external program leaves the tool at.
const ELSEWHERE: [f64; 3] = [-333.77, -166.61, -380.21];
const MAX_STEPS: usize = 400;

impl State {
    fn new() -> State {
        State {
            at: [-3.3, -4.4, -5.5],
            tag: [Tag::Unknown; 3],
            abs: true,
            motion: Motion::Rapid,
            zero: 1,
            offsets: HashMap::new(),
            shift: [0.0; 3],
            here: [0.0; 3],
            turn: None,
            polar: false,
            b: 0.0,
            cycle: None,
            levels: [None; 2],
            start_z: 0.0,
            back: 0,
            return_level: 0.0,
            pole: None,
        }
    }

    fn base(&self) -> [f64; 3] {
        let offset = self.offsets.get(&self.zero);
        let offset = offset.copied().unwrap_or_else(|| offset_of(self.zero));
        [0, 1, 2].map(|a| offset[a] + self.shift[a] + self.here[a])
    }

    /// A point of the program in machine coordinates.
    fn out(&self, p: [f64; 3]) -> [f64; 3] {
        let base = self.base();
        let mut p = p;
        if let Some((angle, centre)) = self.turn {
            let (x, y) = turned((p[0] - centre[0], p[1] - centre[1]), angle);
            p = [centre[0] + x, centre[1] + y, p[2]];
        }
        [0, 1, 2].map(|a| base[a] + p[a])
    }

    fn back_in(&self, m: [f64; 3]) -> [f64; 3] {
        let base = self.base();
        let mut p = [0, 1, 2].map(|a| m[a] - base[a]);
        if let Some((angle, centre)) = self.turn {
            let (x, y) = turned((p[0] - centre[0], p[1] - centre[1]), -angle);
            p = [centre[0] + x, centre[1] + y, p[2]];
        }
        p
    }
}

fn turned((x, y): (f64, f64), angle: f64) -> (f64, f64) {
    let (sin, cos) = angle.to_radians().sin_cos();
    (x * cos - y * sin, x * sin + y * cos)
}

fn holds(cond: &Cond, vars: &[f64; 3]) -> bool {
    let left = vars[cond.var as usize % 3];
    match cond.op {
        "=" => left == cond.value,
        "!" => left != cond.value,
        "<" => left < cond.value,
        _ => left > cond.value,
    }
}

fn count(num: Num, vars: &[f64; 3]) -> f64 {
    num.k + num.var.map_or(0.0, |(v, sign)| sign * vars[v as usize % 3])
}

/// The path of the program in one environment.
fn simulate(d: D, program: &[Line], env: &Env) -> Vec<Step> {
    let mut steps: Vec<Step> = Vec::new();
    let mut s = State::new();
    let mut vars = env.vars;
    let mut stack: Vec<(usize, usize, u32)> = Vec::new(); // back to, head, passes left
    let mut repeats: HashMap<usize, u32> = HashMap::new();
    let mut inside: HashSet<usize> = HashSet::new(); // the `FOR` that runs
    let mut at = env.start;
    let mut again = true;
    let mut blocks = 0;
    while at < program.len() && steps.len() < MAX_STEPS && blocks < 1500 {
        blocks += 1;
        let line = &program[at];
        let here = at;
        at += 1;
        let passed = line.skip.is_some_and(|n| env.skip[(n as usize).min(3) - 1]);
        if passed || line.joined {
            continue;
        }
        let met = line.cond.as_ref().is_none_or(|cond| holds(cond, &vars));
        let close = |from: usize| {
            let mut open = 0;
            (from..program.len()).find(|&i| {
                match program[i].flow {
                    Flow::While | Flow::For(..) => open += 1,
                    Flow::EndWhile | Flow::EndFor => open -= 1,
                    _ => {}
                }
                open == 0
            })
        };
        let head_of = |from: usize| {
            let mut open = 0;
            (0..=from).rev().find(|&i| {
                match program[i].flow {
                    Flow::While | Flow::For(..) => open -= 1,
                    Flow::EndWhile | Flow::EndFor => open += 1,
                    _ => {}
                }
                open == 0
            })
        };
        // The head and the end of the program or subprogram this block stands in.
        let own = (0..=here).rev().find(|&i| program[i].head.is_some());
        let own = own.unwrap_or(0);
        let next = (here + 1..program.len()).find(|&i| program[i].head.is_some());
        let next = next.unwrap_or(program.len());
        let label = |name: &str| {
            (own..next).find(|&i| program[i].label.as_deref() == Some(name) && !program[i].joined)
        };
        match &line.flow {
            Flow::Next => {}
            Flow::Goto(name) => {
                if met {
                    match label(name) {
                        Some(to) => at = to,
                        None => break,
                    }
                }
                continue;
            }
            Flow::While => {
                if !met {
                    at = close(here).map_or(program.len(), |end| end + 1);
                }
                continue;
            }
            Flow::EndWhile | Flow::EndFor => {
                at = head_of(here).unwrap_or(program.len());
                continue;
            }
            Flow::For(var, from, to) => {
                let slot = *var as usize % 3;
                if inside.insert(here) {
                    vars[slot] = *from;
                } else {
                    vars[slot] += 1.0;
                }
                if vars[slot] > *to {
                    inside.remove(&here);
                    at = close(here).map_or(program.len(), |end| end + 1);
                }
                continue;
            }
            Flow::Set(var, num) => {
                vars[*var as usize % 3] = count(*num, &vars);
                continue;
            }
            Flow::Repeat(name, times) => {
                let left = repeats.entry(here).or_insert(*times);
                if *left > 0 {
                    *left -= 1;
                    match label(name) {
                        Some(to) => at = to,
                        None => break,
                    }
                } else {
                    repeats.remove(&here);
                }
                continue;
            }
            Flow::Call(name, times) => {
                let to = match (d, name.strip_prefix('N')) {
                    (D::Klartext, _) => label(name),
                    (_, Some(number)) => label(number),
                    _ => program
                        .iter()
                        .position(|line| line.head.as_deref() == Some(name)),
                };
                match to {
                    Some(to) if stack.len() < 4 => {
                        stack.push((at, to, times - 1));
                        at = to;
                    }
                    Some(_) => break,
                    None => {
                        s.at = ELSEWHERE;
                        s.tag = [Tag::Program; 3];
                    }
                }
                continue;
            }
            Flow::Return => {
                match stack.last_mut() {
                    Some((_, head, left)) if *left > 0 => {
                        *left -= 1;
                        at = *head;
                    }
                    Some((back, _, _)) => {
                        at = *back;
                        stack.pop();
                    }
                    // `LBL 0` outside a call is passed.
                    None if d == D::Klartext => {}
                    // A program that nothing calls in the file, called twice from elsewhere.
                    None if again => {
                        again = false;
                        at = env.start;
                    }
                    None => break,
                }
                continue;
            }
            Flow::End => {}
        }
        if !met {
            continue;
        }
        run_block(d, line, here, &vars, &mut s, &mut steps);
        if matches!(line.flow, Flow::End) {
            break;
        }
    }
    steps
}

fn run_block(
    d: D,
    line: &Line,
    here: usize,
    vars: &[f64; 3],
    s: &mut State,
    steps: &mut Vec<Step>,
) {
    if let Some(abs) = line.abs {
        s.abs = abs;
    }
    if let Some(motion) = line.motion {
        s.motion = motion;
        if s.cycle == Some(Cycle::Iso) && line.cycle.is_none() {
            s.cycle = None;
        }
    }
    if line.unturn {
        s.turn = None;
    }
    if line.unshift {
        s.shift = [0.0; 3];
        s.turn = None;
    }
    if let Some(zero) = line.zero {
        s.zero = zero;
    }
    if let Some(polar) = line.polar {
        s.polar = polar;
    }
    if let Some(back) = line.back {
        s.back = back;
    }
    if line.cycle_off {
        s.cycle = None;
    }
    let written = [0, 1, 2].map(|a| line.words[a].map(|(how, num)| (how, count(num, vars))));
    let from = s.at;
    let from_tag = s.tag;
    let step = |s: &State, kind: Kind| Step {
        line: here,
        kind,
        from,
        from_tag,
        to: s.at,
        tag: s.tag,
        wrote: [false; 3],
        distance: [false; 3],
        base: s.base(),
        turned: s.turn.is_some() || s.polar,
        rotary: s.b != 0.0,
        centre: None,
        alarm: false,
        levels: Vec::new(),
        absolute_levels: false,
    };
    // A tool change takes a mill to its change position along Z.
    if line.tool && !d.lathe() {
        s.at[2] = 0.0;
        s.tag[2] = Tag::Machine;
        let home = step(s, Kind::Home);
        steps.push(home);
        return;
    }
    match &line.takes {
        Takes::Move => {}
        Takes::Nothing => return,
        Takes::Home => {
            let all = written.iter().all(Option::is_none) && line.b.is_none();
            if line.b.is_some() {
                s.b = 0.0;
            }
            for a in 0..3 {
                if all || written[a].is_some() {
                    s.at[a] = 0.0;
                    s.tag[a] = Tag::Machine;
                }
            }
            let home = step(s, Kind::Home);
            steps.push(home);
            return;
        }
        Takes::Shift(clear) => {
            for a in 0..3 {
                match written[a] {
                    Some((_, value)) => s.shift[a] = value,
                    None if *clear => s.shift[a] = 0.0,
                    None => {}
                }
            }
            return;
        }
        Takes::ShiftMore => {
            for a in 0..3 {
                s.shift[a] += written[a].map_or(0.0, |(_, value)| value);
            }
            return;
        }
        Takes::SetHere => {
            let now = s.back_in(s.at);
            for a in 0..3 {
                if let Some((_, value)) = written[a] {
                    s.here[a] += now[a] - value;
                }
            }
            return;
        }
        Takes::SetZero(zero) => {
            let mut offset = s.offsets.get(zero).copied();
            let offset = offset.get_or_insert_with(|| offset_of(*zero));
            for a in 0..3 {
                if let Some((_, value)) = written[a] {
                    offset[a] = value + if s.abs { 0.0 } else { offset[a] };
                }
            }
            let offset = *offset;
            s.offsets.insert(*zero, offset);
            return;
        }
        Takes::Turn(angle, shift) => {
            let point = [0, 1].map(|a| written[a].map_or(0.0, |(_, value)| value));
            if *shift {
                s.shift[0] += point[0];
                s.shift[1] += point[1];
            }
            s.turn = Some((*angle, if *shift { [0.0; 2] } else { point }));
            return;
        }
        Takes::ReturnLevel => {
            s.return_level = written[2].map_or(0.0, |(_, value)| value);
            return;
        }
    }
    if line.pole {
        let now = s.back_in(s.at);
        s.pole = Some([0, 1].map(|a| written[a].map_or(now[a], |(_, value)| value)));
        return;
    }
    if let Some((how, num)) = line.b {
        let value = count(num, vars);
        s.b = match how {
            How::Inc => s.b + value,
            How::Modal if !s.abs => s.b + value,
            _ => value,
        };
    }
    match &line.cycle {
        Some(Cycle::Levels(_, false)) | None => {}
        Some(Cycle::Iso) => {
            // The level a cycle returns to is the one at which the first of a row starts.
            if s.cycle.is_none() {
                s.start_z = s.at[2];
            }
            s.levels = [None; 2];
            s.cycle = Some(Cycle::Iso);
        }
        cycle => s.cycle = cycle.clone(),
    }
    let mut to = s.back_in(s.at);
    let mut wrote = [false; 3];
    let mut distance = [false; 3];
    let mut tag = s.tag;
    let iso = s.cycle == Some(Cycle::Iso);
    for a in 0..3 {
        if iso && a == 2 {
            continue;
        }
        let Some((how, value)) = written[a] else {
            continue;
        };
        let inc = how == How::Inc || (how == How::Modal && !s.abs);
        wrote[a] = true;
        distance[a] = inc;
        if inc {
            to[a] += value;
            if tag[a] != Tag::Program {
                tag[a] = Tag::Unknown;
            }
        } else {
            to[a] = value;
            tag[a] = Tag::Program;
        }
    }
    let base = s.base();
    let mut target = s.out(to);
    for a in 0..3 {
        // A turned frame moves both axes; an axis nobody wrote stands still otherwise.
        if !wrote[a] && (s.turn.is_none() || a == 2) {
            target[a] = s.at[a];
        }
        if line.machine && wrote[a] {
            // Under G91 a Sinumerik goes on by the distance; elsewhere G53 is for G90.
            if !distance[a] {
                target[a] = to[a];
                tag[a] = Tag::Machine;
            } else if !d.siemens() {
                tag[a] = Tag::Unknown;
            }
        }
    }
    if iso {
        let inc = !s.abs;
        for (slot, word) in [
            (0, line.r.map(|r| (inc, r))),
            (1, written[2].map(|(_, value)| (inc, value))),
        ] {
            if word.is_some() {
                s.levels[slot] = word;
            }
        }
        let any = wrote[0] || wrote[1] || written[2].is_some() || line.r.is_some();
        let (Some((r_inc, r)), Some((z_inc, z)), true) = (s.levels[0], s.levels[1], any) else {
            return;
        };
        for pass in 0..line.repeat.min(5) {
            let from = s.at;
            let from_tag = s.tag;
            if pass > 0 {
                for a in 0..2 {
                    if distance[a] {
                        target[a] += to[a] - s.back_in(steps[steps.len() - 1].from)[a];
                    }
                }
            }
            let r_level = if r_inc { s.start_z + r } else { base[2] + r };
            let depth = if z_inc { r_level + z } else { base[2] + z };
            let (end, end_tag) = match s.back {
                0 => (s.start_z, s.tag[2]),
                1 => (r_level, Tag::Program),
                _ => (base[2] + s.return_level, Tag::Program),
            };
            s.at = [target[0], target[1], end];
            s.tag = [tag[0], tag[1], end_tag];
            let mut hole = step(s, Kind::Drill);
            hole.from = from;
            hole.from_tag = from_tag;
            hole.wrote = [wrote[0], wrote[1], false];
            hole.distance = distance;
            hole.levels = vec![r_level, depth];
            hole.absolute_levels = !r_inc && !z_inc;
            steps.push(hole);
        }
        return;
    }
    if wrote.iter().any(|w| *w) {
        s.at = target;
        s.tag = tag;
        // A move to a machine position is a retract.
        let kind = match line.machine {
            true => Kind::Home,
            false => Kind::Move(s.motion),
        };
        let mut moved = step(s, kind);
        moved.wrote = wrote;
        moved.distance = distance;
        if let Motion::Arc(clockwise) = s.motion {
            let start = s.back_in(from);
            let chord = (to[0] - start[0]).hypot(to[1] - start[1]);
            moved.centre = match (line.r, line.ij, s.pole) {
                (Some(r), _, _) if chord < 1e-6 || chord > 2.0 * r.abs() => None,
                (Some(r), _, _) => Some(centre_of(start, to, r, clockwise)),
                (_, [None, None], Some(pole)) => Some(pole),
                (_, [None, None], None) => None,
                (_, [i, j], _) => Some([start[0] + i.unwrap_or(0.0), start[1] + j.unwrap_or(0.0)]),
            };
            moved.alarm = moved.centre.is_none() && line.r.is_none() && d != D::OkumaT;
            moved.centre = moved.centre.map(|c| [c[0] + base[0], c[1] + base[1]]);
        }
        steps.push(moved);
    }
    let here_cycle = match &line.cycle {
        Some(Cycle::Levels(levels, false)) => Some(Cycle::Levels(*levels, false)),
        _ => None,
    };
    let called = match (&s.cycle, here_cycle) {
        (_, Some(cycle)) => Some(cycle),
        (Some(Cycle::Levels(levels, true)), _) if wrote.iter().any(|w| *w) => {
            Some(Cycle::Levels(*levels, true))
        }
        (Some(Cycle::Q(q)), _) if line.call_cycle => Some(Cycle::Q(*q)),
        _ => None,
    };
    let (levels, end) = match called {
        Some(Cycle::Levels([rtp, rfp, sdis, dp], _)) => (vec![rfp + sdis, dp], rtp),
        Some(Cycle::Q([q200, q201, q203, q204])) => (vec![q203 + q200, q203 + q201], q203 + q204),
        _ => return,
    };
    let before = s.at;
    let before_tag = s.tag;
    s.at[2] = base[2] + end;
    s.tag[2] = Tag::Program;
    let mut hole = step(s, Kind::Drill);
    hole.from = before;
    hole.from_tag = before_tag;
    hole.levels = levels.iter().map(|level| base[2] + level).collect();
    hole.absolute_levels = true;
    steps.push(hole);
}

fn centre_of(from: [f64; 3], to: [f64; 3], r: f64, clockwise: bool) -> [f64; 2] {
    let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
    let chord = dx.hypot(dy).max(1e-9);
    let height = (r * r - chord * chord / 4.0).max(0.0).sqrt();
    let side = if clockwise == (r > 0.0) { -1.0 } else { 1.0 };
    [
        from[0] + dx / 2.0 - side * height * dy / chord,
        from[1] + dy / 2.0 + side * height * dx / chord,
    ]
}

/// Every environment the program can run in: its switches, its variables, its first blocks.
fn environments(d: D, program: &[Line]) -> Vec<Env> {
    let marks: HashSet<u8> = program.iter().filter_map(|line| line.skip).collect();
    let mut used: HashSet<u8> = HashSet::new();
    let mut called: HashSet<&str> = HashSet::new();
    for line in program {
        used.extend(line.cond.iter().map(|cond| cond.var));
        let words = line.words.iter().flatten().chain(line.b.iter());
        used.extend(words.filter_map(|(_, num)| num.var.map(|v| v.0)));
        if let Flow::Call(name, _) = &line.flow {
            called.insert(name);
        }
    }
    let mut starts = vec![0];
    if d != D::Klartext {
        let heads = program.iter().enumerate().skip(1);
        let lone = heads.filter(|(_, line)| {
            line.head
                .as_deref()
                .is_some_and(|name| !called.contains(name))
        });
        starts.extend(lone.map(|(at, _)| at));
    }
    let mut out = Vec::new();
    for start in starts {
        for skip in 0..8u8 {
            let on = [1, 2, 3].map(|n| skip & (1 << (n - 1)) != 0);
            if (0..3).any(|n| on[n] && !marks.contains(&(n as u8 + 1))) {
                continue;
            }
            for first in [1.0, 0.0] {
                for second in [0.0, 5.0] {
                    let extra_first = first != 1.0 && !used.contains(&0);
                    let extra_second = second != 0.0 && !used.contains(&1);
                    if extra_first || extra_second {
                        continue;
                    }
                    out.push(Env {
                        skip: on,
                        vars: [first, second, 0.0],
                        start,
                    });
                }
            }
        }
    }
    out
}

// -- the commands and the judge ----------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
enum Change {
    Shift([f64; 3]),
    /// About X, Y or Z at the value.
    Mirror(usize, f64),
    Turn(f64, [f64; 2]),
    /// Address Arithmetic: the axis, plus the value.
    Add(usize, f64),
}

const COMMANDS: [&str; 10] = ["tx", "ty", "tz", "mx", "my", "mz", "r90", "r37", "ax", "az"];

fn fits(d: D, command: &str) -> bool {
    match command {
        "ty" | "mx" | "my" | "r90" | "r37" => !d.lathe(),
        "mz" => d.lathe(),
        _ => true,
    }
}

/// The change, the command of the crate and its form. `odd`: the centre is not the zero point.
fn change_of(command: &str, odd: bool) -> (Change, &'static str, Json) {
    let text = |members: &[(&str, &str)]| {
        let members = members
            .iter()
            .map(|(key, value)| (*key, Json::from(*value)));
        object(members.collect())
    };
    let at = if odd { 3.0 } else { 0.0 };
    let at_text = if odd { "3" } else { "0" };
    let mirror = |about: &str| {
        text(&[
            ("about", about),
            ("px", at_text),
            ("py", at_text),
            ("z0", at_text),
            ("angle", "0"),
        ])
    };
    let turn = |angle: &str| text(&[("cx", at_text), ("cy", "0"), ("angle", angle)]);
    let shift = |x: &str, y: &str, z: &str| text(&[("dx", x), ("dy", y), ("dz", z)]);
    let add = |axis: &str| {
        let mut form = text(&[("operation", "add"), ("operand", "1"), ("decimals", "keep")]);
        if let Json::Obj(form) = &mut form {
            form.insert("addresses", Json::Arr(vec![Json::from(axis)]));
        }
        form
    };
    match command {
        "tx" => (
            Change::Shift([1.0, 0.0, 0.0]),
            "translate",
            shift("1", "", ""),
        ),
        "ty" => (
            Change::Shift([0.0, 1.0, 0.0]),
            "translate",
            shift("", "1", ""),
        ),
        "tz" => (
            Change::Shift([0.0, 0.0, 1.0]),
            "translate",
            shift("", "", "1"),
        ),
        "mx" => (Change::Mirror(0, at), "mirror", mirror("y-axis")),
        "my" => (Change::Mirror(1, at), "mirror", mirror("x-axis")),
        "mz" => (Change::Mirror(2, at), "mirror", mirror("auto")),
        "r90" => (Change::Turn(90.0, [at, 0.0]), "rotate", turn("90")),
        "r37" => (Change::Turn(37.0, [at, 0.0]), "rotate", turn("37")),
        "ax" => (Change::Add(0, 1.0), "address_arithmetic", add("X")),
        "az" => (Change::Add(2, 1.0), "address_arithmetic", add("Z")),
        _ => panic!("no command {command}"),
    }
}

impl Change {
    fn point(self, p: [f64; 3]) -> [f64; 3] {
        match self {
            Change::Shift(by) => [0, 1, 2].map(|a| p[a] + by[a]),
            Change::Mirror(axis, about) => {
                let mut p = p;
                p[axis] = 2.0 * about - p[axis];
                p
            }
            Change::Turn(angle, c) => {
                let (x, y) = turned((p[0] - c[0], p[1] - c[1]), angle);
                [c[0] + x, c[1] + y, p[2]]
            }
            Change::Add(..) => p,
        }
    }
    fn tolerance(self) -> f64 {
        match self {
            Change::Turn(angle, _) if angle % 90.0 != 0.0 => 0.02,
            _ => 1e-6,
        }
    }
    /// Where a point of the original has to be, in machine coordinates; an axis nobody can tell
    /// is `None`.
    fn wanted(self, to: [f64; 3], tag: [Tag; 3], base: [f64; 3]) -> [Option<f64>; 3] {
        let moved = self.point([0, 1, 2].map(|a| to[a] - base[a]));
        let plain = |a: usize| match tag[a] {
            Tag::Program => Some(base[a] + moved[a]),
            Tag::Machine => Some(to[a]),
            Tag::Unknown => None,
        };
        match self {
            Change::Turn(angle, _) => {
                let known = [tag[0] == Tag::Program, tag[1] == Tag::Program];
                let plane = match known {
                    [true, true] => [Some(base[0] + moved[0]), Some(base[1] + moved[1])],
                    [x, y] if angle == 90.0 => [
                        y.then_some(base[0] + moved[0]),
                        x.then_some(base[1] + moved[1]),
                    ],
                    _ => [None, None],
                };
                [plane[0], plane[1], plain(2)]
            }
            _ => [plain(0), plain(1), plain(2)],
        }
    }
}

/// One place where the changed path is not the wanted one.
#[derive(Clone, Debug, PartialEq)]
struct Miss {
    cause: &'static str,
    line: usize,
    note: String,
}

struct Seen<'a> {
    d: D,
    change: Change,
    selection: (usize, usize),
    before: &'a [String],
    after: &'a [String],
    /// The lines with a finding (from 0).
    listed: &'a HashSet<usize>,
}

fn off(a: f64, b: f64, tolerance: f64) -> bool {
    (a - b).abs() > tolerance
}

/// The path of the changed program against the path of the original, in one environment.
fn judge(seen: &Seen, old: &[Step], new: &[Step], misses: &mut Vec<Miss>, notes: &mut Vec<Miss>) {
    let eps = seen.change.tolerance();
    let mill = !seen.d.lathe();
    let mut miss = |cause: &'static str, step: &Step, other: &Step| {
        let show = |s: &Step| {
            let p = [0, 1, 2].map(|a| s.to[a] - s.base[a]);
            let q = [0, 1, 2].map(|a| s.from[a] - s.base[a]);
            format!(
                "({:.2} {:.2} {:.2})>({:.2} {:.2} {:.2})",
                q[0], q[1], q[2], p[0], p[1], p[2]
            )
        };
        let note = format!("{:?} {} is {}", step.kind, show(step), show(other));
        let found = Miss {
            cause,
            line: step.line,
            note,
        };
        let list = if cause == "lead-in" {
            &mut *notes
        } else {
            &mut *misses
        };
        if !list
            .iter()
            .any(|m| m.cause == cause && m.line == found.line)
        {
            list.push(found);
        }
    };
    let (from, to) = seen.selection;
    // The height at which the program comes into the selection.
    let mut entry: Option<f64> = None;
    let mut base = None;
    for (o, n) in old.iter().zip(new) {
        if o.line != n.line || std::mem::discriminant(&o.kind) != std::mem::discriminant(&n.kind) {
            miss("flow", o, n);
            return;
        }
        let selected = (from..=to).contains(&o.line);
        if !selected {
            entry = None;
        } else if entry.is_none() || base != Some(o.base) {
            // Behind another zero point only what goes down there counts: a cut from a place of the
            // one zero point to a place of the other is as the program has it.
            entry = Some(n.from[2]);
        }
        base = Some(o.base);
        if o.kind == Kind::Home {
            // The height in front of a cut is counted from the last retract.
            if selected && n.to[2] != n.from[2] {
                entry = Some(n.to[2]);
            }
            continue;
        }
        let edited = seen.before[o.line] != seen.after[o.line];
        // Along Y the way is the same with a table that turns about it.
        let along_y = matches!(seen.change, Change::Shift([0.0, _, 0.0]));
        if selected && (o.turned || (o.rotary && !along_y)) {
            if edited {
                miss(if o.turned { "frame" } else { "rotary" }, o, n);
            }
            continue;
        }
        if let Change::Add(axis, by) = seen.change {
            if selected {
                judge_add(seen, o, n, axis, by, edited, &mut miss);
            }
            continue;
        }
        let wanted = match selected {
            true => seen.change.wanted(o.to, o.tag, o.base),
            false => [0, 1, 2].map(|a| (o.tag[a] != Tag::Unknown).then_some(o.to[a])),
        };
        let bad = [0, 1, 2].map(|a| wanted[a].is_some_and(|w| off(w, n.to[a], eps)));
        let still = |s: &Step| !off(s.from[0], s.to[0], eps) && !off(s.from[1], s.to[1], eps);
        let along_z = mill && still(o) && still(n);
        let height_known = o.from_tag[2] != Tag::Unknown && o.tag[2] != Tag::Unknown;
        let down = n.to[2] < n.from[2] - 1e-9 && height_known;
        let feed = matches!(o.kind, Kind::Move(Motion::Feed | Motion::Arc(_)));
        let drill = o.kind == Kind::Drill;
        let plane = bad[0] || bad[1] || (bad[2] && !mill);
        if selected {
            if plane && along_z && !drill && !bad[2] {
                if feed && down {
                    miss("plunge", o, n);
                }
                continue;
            }
            if plane || bad[2] {
                let a = (0..3).find(|&a| bad[a]).expect("an axis");
                let turn = matches!(seen.change, Change::Turn(..)) && a < 2;
                let full = |w: [bool; 3]| if turn { w[0] && w[1] } else { w[a] };
                let distance = if turn {
                    o.distance[0] || o.distance[1]
                } else {
                    o.distance[a]
                };
                let cause = if drill && plane && !(o.wrote[0] || o.wrote[1]) {
                    "drill"
                } else if distance {
                    "distance"
                } else if full(o.wrote) {
                    "end"
                } else if turn && (o.wrote[0] || o.wrote[1]) {
                    "one-word"
                } else if a == 2 && drill {
                    "return-height"
                } else if feed {
                    "unmoved-cut"
                } else {
                    "unmoved"
                };
                miss(cause, o, n);
                continue;
            }
        } else if plane || bad[2] {
            let distance = (0..3).any(|a| bad[a] && o.distance[a]);
            if plane && along_z && !drill {
                if feed && down {
                    miss("behind-plunge", o, n);
                }
            } else if plane && drill {
                miss("behind-drill", o, n);
            } else if plane {
                miss(
                    if distance {
                        "behind-distance"
                    } else {
                        "behind"
                    },
                    o,
                    n,
                );
            } else if feed || distance {
                miss("behind-z", o, n);
            }
            if !plane && drill && levels_off(o, n, 0.0, eps) {
                miss("behind-z", o, n);
            }
            continue;
        }
        if drill {
            let by = match (selected, seen.change) {
                (true, Change::Shift(by)) => by[2],
                _ => 0.0,
            };
            if levels_off(o, n, by, eps) {
                miss(if selected { "level" } else { "behind-z" }, o, n);
            }
            continue;
        }
        let start = seen.change.wanted(o.from, o.from_tag, o.base);
        let start_off = |a: usize| start[a].is_some_and(|w| off(w, n.from[a], eps));
        if let (Kind::Move(Motion::Arc(clockwise)), Kind::Move(Motion::Arc(now))) = (o.kind, n.kind)
        {
            let flips = selected && matches!(seen.change, Change::Mirror(..));
            if (clockwise != flips) != now {
                // An arc behind the selection that takes its G2 or G3 from there.
                miss(if selected { "arc-side" } else { "behind-side" }, o, n);
                continue;
            }
            let known = o.from_tag[0] != Tag::Unknown && o.from_tag[1] != Tag::Unknown;
            if let (Some(c), Some(m), true) = (o.centre, n.centre, mill && known) {
                let centre = [c[0], c[1], o.base[2]];
                let centre = match selected {
                    true => seen.change.wanted(centre, [Tag::Program; 3], o.base),
                    false => centre.map(Some),
                };
                let eps = eps.max(1e-4) * 8.0;
                if (0..2).any(|a| off(centre[a].unwrap_or(m[a]), m[a], eps)) {
                    miss(if selected { "arc" } else { "behind-arc" }, o, n);
                    continue;
                }
            }
        }
        if !selected || !feed {
            continue;
        }
        if mill && still(o) && !still(n) && down {
            miss("ramp", o, n);
        } else if (start_off(0) || start_off(1) || start_off(2)) && !still(n) {
            let low = entry.is_some_and(|z| n.from[2] < z - 1e-9);
            let unturned = start_off(0) || start_off(1);
            miss(
                if mill && low && unturned {
                    "rapid-plunge"
                } else {
                    "lead-in"
                },
                o,
                n,
            );
        }
    }
    if old.len() != new.len() {
        if let (Some(o), Some(n)) = (old.last(), new.last()) {
            miss("flow", o, n);
        }
    }
}

fn levels_off(o: &Step, n: &Step, by: f64, eps: f64) -> bool {
    o.levels
        .iter()
        .zip(&n.levels)
        .any(|(a, b)| off(a + by, *b, eps))
}

/// Address Arithmetic changes the written words only: a position word by the value, a distance not
/// at all, and what it leaves it lists.
fn judge_add(
    seen: &Seen,
    o: &Step,
    n: &Step,
    axis: usize,
    by: f64,
    edited: bool,
    miss: &mut dyn FnMut(&'static str, &Step, &Step),
) {
    let listed = seen.listed.contains(&o.line);
    let delta = |s: &Step, a: usize| s.to[a] - s.base[a];
    for a in 0..3 {
        if !o.wrote[a] {
            continue;
        }
        if o.distance[a] {
            let (old, new) = (o.to[a] - o.from[a], n.to[a] - n.from[a]);
            if off(old, new, 1e-6) {
                miss("distance", o, n);
            }
            continue;
        }
        let want = if a == axis && o.tag[a] == Tag::Program {
            by
        } else {
            0.0
        };
        let got = delta(n, a) - delta(o, a);
        if off(got, want, 1e-6) && !(listed && !edited) {
            miss(if edited { "end" } else { "left-silent" }, o, n);
        }
    }
    if o.kind == Kind::Drill && o.absolute_levels {
        let want = if axis == 2 { by } else { 0.0 };
        if levels_off(o, n, want, 1e-6) && !(listed && !edited) {
            miss("level", o, n);
        }
    }
}

fn object(members: Vec<(&str, Json)>) -> Json {
    let mut out = Obj::new();
    for (key, value) in members {
        out.insert(key, value);
    }
    Json::Obj(out)
}

fn load(path: PathBuf) -> Json {
    let text =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {}", path.display(), e));
    Json::parse(&text).unwrap_or_else(|e| panic!("{}: {}", path.display(), e))
}

/// The contexts of one dialect, one per command: only the input changes from run to run.
struct Bench {
    d: D,
    contexts: BTreeMap<(String, bool), (Change, &'static str, Json)>,
}

/// What a run gave.
#[derive(Clone, Debug)]
struct Verdict {
    class: &'static str,
    cause: String,
    line: usize,
    note: String,
    reasons: String,
    /// The lines of the run as the command wrote them.
    text: Vec<String>,
    says: String,
}

impl Bench {
    fn new(d: D, commands: &[&str]) -> Bench {
        let resolved =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../tests/fixtures/resolved");
        let effective = load(resolved.join(format!("effective/{}.json", d.row().2)));
        let codes = effective.get("codes").as_str().expect("codes");
        let codes = load(resolved.join(format!("codes/{codes}.json")));
        let mut contexts = BTreeMap::new();
        for command in commands.iter().filter(|command| fits(d, command)) {
            for odd in [false, true] {
                let (change, name, params) = change_of(command, odd);
                let context = object(vec![
                    ("contract", Json::Int(2)),
                    ("params", params),
                    ("profile", effective.get("profile").clone()),
                    ("codes", codes.get("codes").clone()),
                    ("machine", effective.get("machine").clone()),
                ]);
                contexts.insert((command.to_string(), odd), (change, name, context));
            }
        }
        Bench { d, contexts }
    }

    /// Runs the command over the lines `from` to `to` (from 1), or the whole program.
    fn run(
        &mut self,
        (command, odd): (&str, bool),
        case: &Case,
        selection: Option<(usize, usize)>,
    ) -> Verdict {
        let program = &case.lines;
        let (from, to) = selection.unwrap_or((1, program.len()));
        let texts = |lines: &[String]| {
            Json::Arr(lines.iter().map(|line| Json::from(line.as_str())).collect())
        };
        let mut input = vec![
            ("startLine", Json::Int(from as i64)),
            ("endLine", Json::Int(to as i64)),
        ];
        if selection.is_some() {
            input.push(("scope", Json::from("selection")));
            if from > 1 {
                input.push(("precedingLines", texts(&program[..from - 1])));
            }
            input.push(("followingLines", texts(&program[to..])));
        } else {
            input.push(("scope", Json::from("document")));
        }
        let key = (command.to_string(), odd);
        let (change, name, context) = self.contexts.get_mut(&key).expect("a command");
        if let Json::Obj(context) = context {
            context.insert("input", object(input));
        }
        let lines = program[from - 1..to].to_vec();
        let (change, name, context) = (*change, *name, &*context);
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            commands::run(name, context, &lines).expect("a command")
        }));
        let mut verdict = Verdict {
            class: "panic",
            cause: String::new(),
            line: 0,
            note: String::new(),
            reasons: String::new(),
            text: lines.clone(),
            says: String::new(),
        };
        let Ok(outcome) = outcome else {
            return verdict;
        };
        if outcome.code != 0 {
            verdict.class = "refused";
            verdict.reasons = outcome.stderr.chars().take(80).collect();
            return verdict;
        }
        let result = Json::parse(&outcome.stdout).expect("a result");
        verdict.text = result
            .get("text")
            .as_str()
            .expect("a text")
            .split('\n')
            .map(str::to_string)
            .collect();
        let mut findings: Vec<(usize, String, String, String)> = Vec::new();
        for finding in result.get("findings").items() {
            let text = |key: &str| finding.get(key).as_str().unwrap_or("").to_string();
            let line = finding.get("line").as_int().unwrap_or(0) as usize;
            findings.push((line, text("reason"), text("severity"), text("message")));
        }
        let mut reasons: Vec<&str> = findings.iter().map(|f| f.1.as_str()).collect();
        reasons.retain(|reason| !matches!(*reason, "climb-milling" | "tool-nose" | "word-added"));
        reasons.dedup();
        verdict.reasons = reasons.join(",");
        verdict.says = findings
            .iter()
            .map(|f| format!("{} {}: {}", f.0, f.1, f.3))
            .collect::<Vec<_>>()
            .join(" / ");
        judge_run(self.d, change, case, (from, to), &findings, &mut verdict);
        verdict
    }
}

/// The class of a run whose text is in `verdict.text`.
fn judge_run(
    d: D,
    change: Change,
    case: &Case,
    (from, to): (usize, usize),
    findings: &[(usize, String, String, String)],
    verdict: &mut Verdict,
) {
    let program = &case.lines;
    let same = verdict.text == program[from - 1..to];
    let add = matches!(change, Change::Add(..));
    let refusal = |f: &(usize, String, String, String)| f.2 == "error" || (add && f.2 == "warning");
    if same && findings.iter().any(refusal) {
        verdict.class = "refused";
        return;
    }
    let mut after = program.clone();
    after.splice(from - 1..to, verdict.text.iter().cloned());
    let listed = findings.iter().map(|f| f.0 - 1).collect::<HashSet<_>>();
    let mut misses = Vec::new();
    let mut notes = Vec::new();
    let read_after = (after.len() == program.len())
        .then(|| read(d, &after))
        .flatten();
    match read_after {
        Some(read_after) => {
            let seen = Seen {
                d,
                change,
                selection: (from - 1, to - 1),
                before: program,
                after: &after,
                listed: &listed,
            };
            for (env, old) in &case.paths {
                let new = simulate(d, &read_after, env);
                judge(&seen, old, &new, &mut misses, &mut notes);
            }
        }
        None => misses.push(Miss {
            cause: "unreadable",
            line: from - 1,
            note: "the simulator cannot read the answer".to_string(),
        }),
    }
    let said = |reason: &str| findings.iter().any(|f| f.1 == reason);
    let named = |miss: &Miss| match miss.cause {
        cause if cause.starts_with("behind") => said("move-behind"),
        "ramp" => said("sideways"),
        "end" | "flow" | "unreadable" | "frame" | "rotary" | "level" | "arc-side" => {
            said("program-again") && miss.cause != "end"
        }
        _ if add => false,
        _ => {
            said("start-unwritten")
                || said("program-again")
                || (said("shift-above") && verdict.says.contains("leaves open"))
        }
    };
    // A fault in the selection counts before one behind it.
    let mut open: Vec<&Miss> = misses.iter().filter(|miss| !named(miss)).collect();
    open.sort_by_key(|miss| miss.cause.starts_with("behind"));
    let loud = open.first().copied();
    let behind = loud.is_some_and(|miss| miss.cause.starts_with("behind"));
    let note = loud.or(misses.first()).or(notes.first());
    if let Some(miss) = note {
        verdict.cause = miss.cause.to_string();
        verdict.line = miss.line + 1;
        verdict.note = miss.note.clone();
    }
    verdict.class = if same {
        // Nothing was changed and nothing was said: what the path would have needed.
        match loud {
            Some(miss) if !add && idle(change, case, (from, to)) => {
                verdict.cause = format!("idle-{}", miss.cause);
                "unchanged"
            }
            Some(_) => "wrong",
            None => "unchanged",
        }
    } else if behind {
        "behind"
    } else if loud.is_some() {
        "wrong"
    } else if !misses.is_empty() {
        "warned"
    } else if add && findings.iter().any(|f| f.2 != "info" || f.1 != "rounded") {
        "left"
    } else {
        "right"
    };
}

/// No block of the selection writes a position the command has to change (distances, returns and
/// moves along the other axes only).
fn idle(change: Change, case: &Case, (from, to): (usize, usize)) -> bool {
    let touched = |step: &Step| {
        let axes: &[usize] = match change {
            Change::Shift(by) => &[0, 1, 2][(0..3).find(|&a| by[a] != 0.0).unwrap_or(0)..],
            Change::Mirror(axis, _) => &[0, 1, 2][axis..],
            _ => &[0, 1],
        };
        let axes = match change {
            Change::Turn(..) => axes,
            _ => &axes[..1],
        };
        axes.iter().any(|&a| step.wrote[a] && !step.distance[a])
    };
    let inside = |step: &&Step| (from - 1..to).contains(&step.line) && step.kind != Kind::Home;
    let mut steps = case.paths.iter().flat_map(|(_, path)| path).filter(inside);
    !steps.any(touched)
}

// -- the generator -------------------------------------------------------------------------------

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() >> 11) as usize % n
    }
    /// So many times in a hundred.
    fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }
    fn pick<T: Copy>(&mut self, list: &[T]) -> T {
        list[self.below(list.len())]
    }
}

/// A program with its paths.
struct Case {
    lines: Vec<String>,
    paths: Vec<(Env, Vec<Step>)>,
}

impl Case {
    fn new(d: D, lines: Vec<String>) -> Option<Case> {
        let program = read(d, &lines)?;
        let envs = environments(d, &program);
        let paths = envs.into_iter().map(|env| {
            let path = simulate(d, &program, &env);
            (env, path)
        });
        let paths: Vec<(Env, Vec<Step>)> = paths.collect();
        let alarm = paths
            .iter()
            .any(|(_, path)| path.iter().any(|step| step.alarm));
        (!alarm).then_some(Case { lines, paths })
    }
}

struct Gen {
    d: D,
    r: Rng,
    /// The shapes of this program.
    on: Vec<&'static str>,
    abs: bool,
    motion: Option<u8>,
    fed: bool,
    /// The point as the written order leaves it, for the arcs.
    at: [Option<f64>; 2],
    lines: Vec<(String, bool)>,
    label: Option<u32>,
    next_label: u32,
    subs: Vec<u32>,
    loops: u32,
    deep: u32,
}

const X: [f64; 7] = [0.0, 5.0, 9.0, 20.0, 30.0, 50.0, -10.0];
const Y: [f64; 6] = [0.0, 5.0, 7.0, 10.0, 20.0, 40.0];
const UP: [f64; 4] = [50.0, 30.0, 10.0, 2.0];
const DOWN: [f64; 3] = [-3.0, -5.0, -10.0];

impl Gen {
    fn has(&self, family: &str) -> bool {
        self.on.contains(&family)
    }

    fn number(&self, value: f64) -> String {
        match self.d {
            D::Klartext => format!("{}{}", if value < 0.0 { "" } else { "+" }, value),
            _ if self.d.siemens() => format!("{value}"),
            _ if value.fract() == 0.0 => format!("{value:.0}."),
            _ => format!("{value}"),
        }
    }

    fn variable(&self, n: u32) -> String {
        match self.d {
            D::Klartext => format!("Q{n}"),
            _ if self.d.siemens() => format!("R{n}"),
            _ if self.d.okuma() => format!("V{n}"),
            _ => format!("#{n}"),
        }
    }

    /// Writes a line; `free`: a skip mark may stand in front of it.
    fn put(&mut self, text: impl Into<String>, free: bool) {
        let mut text = text.into();
        if let Some(label) = self.label.take() {
            if self.d == D::Klartext {
                self.lines.push((format!("LBL {label}"), false));
            } else {
                text = format!("N{label} {text}");
            }
        }
        self.lines.push((text, free));
    }

    /// The text of a move, with the codes the lines above do not give.
    fn text_of(&mut self, motion: u8, words: &[(usize, String)], inc: bool, tail: &str) -> String {
        let d = self.d;
        if d == D::Klartext {
            let words = words.iter().map(|(axis, value)| {
                let sign = if inc { "I" } else { "" };
                format!("{sign}{}{value}", AXES[*axis])
            });
            let words: Vec<String> = words.collect();
            let end = if motion == 0 { "R0 FMAX" } else { "F100" };
            return format!("L {} {end}{tail}", words.join(" "));
        }
        let mut parts: Vec<String> = Vec::new();
        let own = d.siemens() && inc && self.abs && self.r.chance(40);
        if !d.uw() && !own && self.abs == inc {
            parts.push(if inc { "G91" } else { "G90" }.to_string());
            self.abs = !inc;
        }
        if self.motion != Some(motion) || self.r.chance(35) {
            parts.push(format!("G{motion}"));
            self.motion = Some(motion);
        }
        for (axis, value) in words {
            let variable = value.trim_start_matches('-').starts_with(['R', 'V']);
            parts.push(match () {
                _ if own => format!("{}=IC({value})", AXES[*axis]),
                _ if d.uw() && inc => format!("{}{value}", if *axis == 0 { "U" } else { "W" }),
                _ if variable => format!("{}={value}", AXES[*axis]),
                _ => format!("{}{value}", AXES[*axis]),
            });
        }
        if motion != 0 && !self.fed {
            parts.push(
                if d.lathe() { "F0.2" } else { "F100." }
                    .trim_end_matches('.')
                    .to_string(),
            );
            self.fed = true;
        }
        let point = if d.siemens() || d.okuma() { "" } else { "." };
        let text = parts.join(" ") + tail;
        match text.strip_suffix("F100") {
            Some(text) => format!("{text}F100{point}"),
            None => text,
        }
    }

    fn go(&mut self, motion: u8, words: &[(usize, f64)], inc: bool) {
        for (axis, value) in words.iter().filter(|(axis, _)| *axis < 2) {
            self.at[*axis] = match (inc, self.at[*axis]) {
                (false, _) => Some(*value),
                (true, Some(at)) => Some(at + value),
                _ => None,
            };
        }
        let words: Vec<(usize, String)> = words
            .iter()
            .map(|(axis, value)| (*axis, self.number(*value)))
            .collect();
        let text = self.text_of(motion, &words, inc, "");
        self.put(text, true);
    }

    fn x(&mut self) -> (usize, f64) {
        (0, self.r.pick(&X))
    }
    /// Y, or Z on a lathe.
    fn y(&mut self) -> (usize, f64) {
        match self.d.lathe() {
            true => (2, self.r.pick(&[5.0, 0.0, -7.0, -20.0, 2.0])),
            false => (1, self.r.pick(&Y)),
        }
    }
    fn plane(&mut self) -> Vec<(usize, f64)> {
        match self.r.below(4) {
            0 => vec![self.x()],
            1 => vec![self.y()],
            _ => vec![self.x(), self.y()],
        }
    }

    /// A move or a few: the plain shape of every program.
    fn contour(&mut self) {
        let lathe = self.d.lathe();
        match self.r.below(if lathe { 4 } else { 8 }) {
            0 => {
                let words = self.plane();
                self.go(0, &words, false);
            }
            1 => {
                let words = self.plane();
                self.go(1, &words, false);
            }
            2 | 3 if lathe => {
                let words = [self.x(), self.y()];
                self.go(0, &words, false);
                let words = [self.y()];
                self.go(1, &words, false);
                if self.r.chance(50) {
                    let words = [self.x()];
                    self.go(1, &words, false);
                }
            }
            2 => {
                let z = self.r.pick(&UP);
                self.go(0, &[(2, z)], false);
            }
            3 => {
                let z = if self.r.chance(60) {
                    self.r.pick(&DOWN)
                } else {
                    self.r.pick(&UP)
                };
                self.go(1, &[(2, z)], false);
            }
            4 => {
                let z = self.r.pick(&DOWN);
                self.go(0, &[(2, z)], false);
            }
            5 => {
                let mut words = vec![self.x(), self.y()];
                words.push((2, self.r.pick(&UP)));
                self.go(0, &words, false);
            }
            _ => {
                let words = self.plane();
                self.go(0, &words, false);
                let z = self.r.pick(&DOWN);
                self.go(1, &[(2, z)], false);
                for _ in 0..1 + self.r.below(2) {
                    let words = self.plane();
                    self.go(1, &words, false);
                }
                if self.r.chance(70) {
                    let z = self.r.pick(&UP);
                    self.go(0, &[(2, z)], false);
                }
            }
        }
    }

    fn zero(&mut self) {
        let k = self.r.below(3);
        let d = self.d;
        let n = |g: &Gen, v: f64| g.number(v);
        let second = if d.lathe() { "Z" } else { "Y" };
        let (x, y) = (
            self.r.pick(&[0.0, 5.0, 10.0]),
            self.r.pick(&[0.0, 5.0, 3.0]),
        );
        let zero = match d {
            D::Klartext => format!("CYCL DEF 247 DATUM SETTING Q339=+{}", k + 1),
            _ if d.okuma() => format!("G15 H{}", k + 1),
            _ if d.siemens() => self.r.pick(&["G54", "G55", "G500", "G505"]).to_string(),
            D::Haas if self.r.chance(30) => format!("G154 P{}", k + 1),
            _ if self.r.chance(20) => format!("G54.1 P{}", k + 1),
            _ => format!("G{}", 54 + k),
        };
        match self.r.below(10) {
            0..=4 => self.put(zero, true),
            5 | 6 if d != D::Klartext => {
                let words = self.plane();
                let mut texts: Vec<(usize, String)> = Vec::new();
                for (axis, value) in words {
                    texts.push((axis, self.number(value)));
                }
                let motion = u8::from(self.r.chance(20));
                let text = self.text_of(motion, &texts, false, "");
                self.at = [None; 2];
                self.put(format!("{zero} {text}"), true);
            }
            _ => match d {
                D::Klartext => {
                    self.put("CYCL DEF 7.0 DATUM SHIFT", false);
                    self.put(format!("CYCL DEF 7.1 X{}", n(self, x)), false);
                    self.put(format!("CYCL DEF 7.2 Y{}", n(self, y)), false);
                }
                _ if d.siemens() => {
                    let text = match self.r.below(3) {
                        0 => "TRANS".to_string(),
                        1 => format!("ATRANS X{} {second}{}", n(self, x), n(self, y)),
                        _ => format!("TRANS X{} {second}{}", n(self, x), n(self, y)),
                    };
                    self.put(text, true);
                }
                _ => {
                    let set = if d.lathe() { "G50" } else { "G92" };
                    let head = match self.r.below(3) {
                        _ if d.okuma() => set,
                        0 => set,
                        1 => "G10 L2 P1",
                        _ => "G52",
                    };
                    self.put(
                        format!("{head} X{} {second}{}", n(self, x), n(self, y)),
                        true,
                    );
                }
            },
        }
    }

    fn retract(&mut self) {
        let mill = !self.d.lathe();
        if mill && self.r.chance(30) {
            let z = self.r.pick(&DOWN);
            self.go(1, &[(2, z)], false);
        }
        let from = self.lines.len();
        self.way_out();
        let klartext = self.d == D::Klartext;
        if self.has("skip") && self.r.chance(40) && (!klartext || self.lines[from].1) {
            self.lines[from].0.insert(0, '/');
        }
        if self.r.chance(50) {
            // Back to the part: the plane first, then down.
            let words = [self.x(), self.y()];
            let count = 1 + self.r.below(2);
            self.go(0, &words[..count], false);
            if mill {
                let z = self.r.pick(&[2.0, -3.0, -5.0, -10.0]);
                let motion = u8::from(self.r.chance(60));
                self.go(motion, &[(2, z)], false);
            }
            let words = self.plane();
            self.go(1, &words, false);
        }
    }

    fn way_out(&mut self) {
        let d = self.d;
        let both = self.r.chance(30);
        match d {
            D::Klartext => {
                let line =
                    self.r
                        .pick(&["L M140 MB MAX", "L Z+0 R0 FMAX M91", "TOOL CALL 2 Z S3000"]);
                self.put(line, true);
                if self.r.chance(50) {
                    let z = self.r.pick(&UP);
                    self.go(0, &[(2, z)], false);
                }
                return;
            }
            _ if d.siemens() => {
                let lines: &[&str] = match d {
                    D::Sinumerik => &[
                        "G74 Z1=0",
                        "G75 Z1=0",
                        "SUPA G0 Z0",
                        "G53 G0 Z0",
                        "T2 M6",
                        "G74 X1=0 Y1=0",
                    ],
                    _ => &[
                        "G74 X1=0 Z1=0",
                        "G74 Z1=0",
                        "G75 X1=0",
                        "SUPA G0 Z0",
                        "T2 D1",
                    ],
                };
                let line = self.r.pick(lines);
                self.put(line, true);
                self.motion = None;
            }
            _ if d.uw() => {
                let line = self.r.pick(&[
                    "G28 U0 W0",
                    "G28 U0",
                    "G28 W0",
                    "G30 P2 W0",
                    "T0202",
                    "G53 X0. Z0.",
                ]);
                self.put(line, true);
                self.motion = None;
            }
            D::OkumaT => {
                let line = self.r.pick(&["G20 HP=1", "T0202"]);
                self.put(line, true);
                self.motion = None;
            }
            D::Okuma => {
                let line = self.r.pick(&["G30 P1", "T2 M6"]);
                self.put(line, true);
                self.motion = None;
            }
            _ => match self.r.below(8) {
                0..=3 => {
                    let home = self
                        .r
                        .pick(&["G28 Z0.", "G28 Z0.", "G30 P2 Z0.", "G28 X0. Y0."]);
                    if self.abs || self.r.chance(50) {
                        self.put(format!("G91 {home}"), true);
                    } else {
                        self.put(home, true);
                    }
                    self.abs = false;
                    if both {
                        self.put("G90", false);
                        self.abs = true;
                    }
                }
                4 => {
                    let bare = self.r.pick(&["G28", "G30 P2"]);
                    self.put(bare, true);
                }
                5 => self.put("G53 G0 Z0.", true),
                6 if d == D::Brother => self.put("G100 T2", true),
                _ => self.put("T2 M6", true),
            },
        }
        self.at = [None; 2];
        if !d.lathe() && self.r.chance(35) {
            let z = self.number(50.0);
            let code = match d {
                D::Okuma => "G56 H2",
                D::Sinumerik => "D1",
                _ => "G43 H2",
            };
            let mode = if self.abs { "" } else { "G90 " };
            self.abs = true;
            self.motion = Some(0);
            self.put(format!("{mode}G0 {code} Z{z}"), true);
        }
    }

    fn cycles(&mut self) {
        let d = self.d;
        let point = |g: &mut Gen| {
            let words = match g.d.lathe() {
                true => vec![g.x()],
                false => g.plane(),
            };
            let texts = words.iter().map(|(a, v)| (*a, g.number(*v)));
            texts.collect::<Vec<_>>()
        };
        if d == D::Klartext {
            let depth = self.r.pick(&DOWN);
            let surface = self.r.pick(&[0.0, 5.0]);
            for line in [
                "CYCL DEF 200 DRILLING ~".to_string(),
                "Q200=2 ;SET-UP CLEARANCE ~".to_string(),
                format!("Q201={depth} ;DEPTH ~"),
                "Q206=150 ;FEED RATE FOR PLNGNG ~".to_string(),
                "Q202=5 ;PLUNGING DEPTH ~".to_string(),
                format!("Q203=+{surface} ;SURFACE COORDINATE ~"),
                "Q204=50 ;2ND SET-UP CLEARANCE".to_string(),
            ] {
                self.put(line, false);
            }
            if self.r.chance(45) {
                let z = if self.r.chance(65) {
                    self.r.pick(&DOWN)
                } else {
                    self.r.pick(&UP)
                };
                self.go(0, &[(2, z)], false);
            }
            for _ in 0..1 + self.r.below(3) {
                let words = point(self);
                let motion = u8::from(self.r.chance(40));
                let inc = self.has("inc") && self.r.chance(30);
                let text = self.text_of(motion, &words, inc, " M99");
                self.put(text, true);
            }
            self.at = [None; 2];
            return;
        }
        if d.siemens() {
            let depth = self.r.pick(&DOWN);
            if self.r.chance(30) && !d.lathe() {
                self.go(0, &[(2, depth)], false);
            }
            if self.r.chance(20) {
                self.put(format!("CYCLE81(50,0,2,{depth})"), true);
                return;
            }
            self.put(format!("MCALL CYCLE81(50,0,2,{depth})"), true);
            for _ in 0..1 + self.r.below(3) {
                let words = point(self);
                let motion = u8::from(self.r.chance(40));
                let inc = self.has("inc") && self.r.chance(30);
                let text = self.text_of(motion, &words, inc, "");
                self.put(text, true);
            }
            self.at = [None; 2];
            if self.r.chance(90) {
                self.put("MCALL", true);
            }
            return;
        }
        if d.lathe() {
            return self.contour();
        }
        let code = self.r.pick(&["G81", "G82", "G83"]);
        let mut words = Vec::new();
        if d == D::Okuma {
            if self.r.chance(60) {
                self.put("G71 Z50.", true);
            }
        } else if self.r.chance(60) {
            words.push(self.r.pick(&["G98", "G99"]).to_string());
        }
        let inc = self.has("inc") && self.r.chance(30);
        if self.abs == inc {
            words.push(if inc { "G91" } else { "G90" }.to_string());
            self.abs = !inc;
        }
        words.push(code.to_string());
        if self.r.chance(75) {
            for (axis, value) in point(self) {
                words.push(format!("{}{value}", AXES[axis]));
            }
        }
        let depth = self.r.pick(&DOWN);
        words.push(format!("Z{}", self.number(depth)));
        words.push(if inc { "R-40." } else { "R2." }.to_string());
        if code == "G83" {
            words.push("Q1.".to_string());
        }
        words.push("F100.".to_string());
        if d == D::Okuma {
            words.push(self.r.pick(&["M53", "M54"]).to_string());
        }
        self.put(words.join(" "), true);
        for _ in 0..self.r.below(3) {
            let words = point(self);
            let mut text = String::new();
            for (axis, value) in words {
                let _ = write!(
                    text,
                    "{}{}{value}",
                    if text.is_empty() { "" } else { " " },
                    AXES[axis]
                );
            }
            self.put(text, true);
        }
        self.put("G80", true);
        self.motion = None;
        self.at = [None; 2];
    }

    fn test(&mut self, n: u32, op: &str, value: u32) -> String {
        let var = self.variable(n);
        match self.d {
            D::Klartext => {
                let op = if op == "EQ" { "EQU" } else { op };
                format!("IF +{var} {op} +{value}")
            }
            _ if self.d.siemens() => {
                let op = if op == "EQ" { "==" } else { "<" };
                format!("{var}{op}{value}")
            }
            _ if self.d.okuma() => format!("[{var} {op} {value}]"),
            _ => format!("[{var}{op}{value}]"),
        }
    }

    fn jump_to(&mut self, test: &str, op: &str, label: u32, back: bool) -> String {
        match self.d {
            D::Klartext => format!(
                "FN {}: {test} GOTO LBL {label}",
                if op == "EQ" { 9 } else { 12 }
            ),
            _ if self.d.siemens() => {
                format!("IF {test} GOTO{} N{label}", if back { "B" } else { "F" })
            }
            _ if self.d.okuma() => format!("IF{test}N{label}"),
            _ => format!("IF{test}GOTO{label}"),
        }
    }

    fn new_label(&mut self) -> u32 {
        self.next_label += 10;
        self.next_label
    }

    fn forget(&mut self) {
        self.at = [None; 2];
        if self.r.chance(80) {
            self.motion = None;
        }
    }

    fn jumps(&mut self) {
        let d = self.d;
        if d.fanuc_like() && d != D::MazakT && self.r.chance(25) {
            let test = self.test(1, "EQ", 1);
            let was = (self.abs, self.motion);
            self.motion = None;
            let words = self.plane();
            let texts: Vec<(usize, String)> =
                words.iter().map(|(a, v)| (*a, self.number(*v))).collect();
            let mut text = self.text_of(0, &texts, false, "");
            if self.has("frame") && self.r.chance(40) && !d.lathe() {
                text = "G69".to_string();
            }
            self.motion = None;
            self.abs = was.0;
            self.put(format!("IF{test}THEN {text}"), true);
            self.at = [None; 2];
            return;
        }
        let label = self.new_label();
        let test = self.test(1, "EQ", 1);
        let line = self.jump_to(&test, "EQ", label, false);
        self.put(line, true);
        self.body(1);
        self.finish_label();
        self.label = Some(label);
        self.forget();
        let words = self.plane();
        if self.has("inc") && self.r.chance(40) {
            self.go(0, &words, true);
        } else {
            self.contour();
        }
        self.finish_label();
    }

    /// A label that no line has taken yet.
    fn finish_label(&mut self) {
        if self.label.is_some() {
            let idle = if self.d == D::Klartext {
                "L Z+50 R0 FMAX"
            } else {
                "M8"
            };
            self.put(idle, false);
        }
    }

    fn loops(&mut self) {
        let d = self.d;
        let var = self.variable(2);
        self.finish_label();
        let step = match d {
            D::Klartext => format!("FN 1: {var} = +{var} + +1"),
            _ => format!("{var}={var}+1"),
        };
        let start = match d {
            D::Klartext => format!("FN 0: {var} = +0"),
            _ => format!("{var}=0"),
        };
        if self.r.chance(50) {
            self.put(start, false);
        }
        let by_head = !d.okuma() && self.loops == 0 && self.r.chance(60);
        self.loops += 1;
        if by_head && d != D::Klartext {
            let test = self.test(2, "LT", 3);
            let (head, end) = match () {
                _ if d.siemens() && self.r.chance(30) => {
                    (format!("FOR {var}=1 TO 3"), "ENDFOR".to_string())
                }
                _ if d.siemens() => (format!("WHILE {test}"), "ENDWHILE".to_string()),
                _ => (format!("WHILE{test}DO1"), "END1".to_string()),
            };
            let counted = head.starts_with("FOR");
            self.put(head, false);
            self.forget();
            self.body(2);
            self.finish_label();
            if !counted {
                self.put(step, false);
            }
            self.put(end, false);
        } else {
            let label = self.new_label();
            self.label = Some(label);
            self.forget();
            self.body(2);
            self.finish_label();
            if by_head {
                self.put(format!("CALL LBL {label} REP 2"), true);
            } else {
                self.put(step, false);
                let test = self.test(2, "LT", 3);
                let line = self.jump_to(&test, "LT", label, true);
                self.put(line, false);
            }
        }
        self.forget();
    }

    fn calls(&mut self) {
        let d = self.d;
        let elsewhere = self.r.chance(20);
        let id = match self.subs.last() {
            Some(id) if self.r.chance(50) => *id,
            _ if elsewhere => 900,
            _ => {
                let id = self.subs.len() as u32 + 2;
                self.subs.push(id);
                id
            }
        };
        let times = if self.r.chance(35) { 2 } else { 1 };
        let text = match d {
            D::Klartext if id == 900 => "CALL PGM TNC:\\X.H".to_string(),
            D::Klartext => format!("CALL LBL {id}"),
            _ if d.siemens() && id == 900 => "L900".to_string(),
            _ if d.siemens() && times > 1 => format!("SUB{id} P{times}"),
            _ if d.siemens() => format!("SUB{id}"),
            _ if d.okuma() && times > 1 => format!("CALL O{id} Q{times}"),
            _ if d.okuma() => format!("CALL O{id}"),
            _ if times > 1 => format!("M98 P{id} L{times}"),
            _ => format!("M98 P{id}"),
        };
        self.put(text, true);
        self.forget();
    }

    fn frame(&mut self) {
        let (on, off): (&[&str], &str) = match self.d {
            D::Klartext => (
                &["CYCL DEF 10.0 ROTATION", "CYCL DEF 10.1 ROT+30"],
                "CYCL DEF 10.0 ROTATION\nCYCL DEF 10.1 ROT+0",
            ),
            D::Sinumerik => (&["ROT RPL=30"], "ROT"),
            D::SinumerikT => (&["TRANSMIT"], "TRAFOOF"),
            D::Okuma => (&["G11 X5. Y5. P30"], "G10"),
            D::OkumaT => (&["G137 C0"], "G136"),
            D::FanucT | D::MazakT => (&["G12.1"], "G13.1"),
            _ => (&["G68 X0. Y0. R30."], "G69"),
        };
        let free = on.len() == 1;
        for line in on {
            self.put(*line, free);
        }
        let points = self.r.below(3);
        for _ in 0..points {
            let words = self.plane();
            self.go(0, &words, false);
        }
        if self.r.chance(92) {
            for line in off.split('\n') {
                self.put(line, free);
            }
        }
        self.at = [None; 2];
    }

    fn arc(&mut self) {
        let d = self.d;
        let clockwise = self.r.chance(50);
        let motion = if clockwise { 2 } else { 3 };
        let by_centre = !d.lathe() && self.r.chance(50);
        if let (true, [Some(x), Some(y)]) = (by_centre, self.at) {
            // A half circle to the right.
            let end = [x + 20.0, y];
            if d == D::Klartext {
                let (cx, cy) = (self.number(x + 10.0), self.number(y));
                self.put(format!("CC X{cx} Y{cy}"), false);
                let side = if clockwise { "-" } else { "+" };
                let (ex, ey) = (self.number(end[0]), self.number(end[1]));
                self.put(format!("C X{ex} Y{ey} DR{side} F100"), true);
            } else {
                let words = [(0, self.number(end[0])), (1, self.number(end[1]))];
                let tail = format!(" I{} J{}", self.number(10.0), self.number(0.0));
                self.fed = true;
                let text = self.text_of(motion, &words, false, &tail);
                self.put(text, true);
            }
            self.at = end.map(Some);
            return;
        }
        let words = [self.x(), self.y()];
        if !d.lathe() {
            let same = |(a, v): &(usize, f64)| self.at[*a] == Some(*v);
            if words.iter().all(same) {
                return;
            }
        }
        let texts: Vec<(usize, String)> =
            words.iter().map(|(a, v)| (*a, self.number(*v))).collect();
        let text = match d {
            D::Klartext => {
                let side = if clockwise { "-" } else { "+" };
                format!("CR X{} Y{} R+60 DR{side} F100", texts[0].1, texts[1].1)
            }
            _ => {
                let tail = match () {
                    _ if d.siemens() => " CR=60".to_string(),
                    _ if d == D::OkumaT => " L60.".to_string(),
                    _ => " R60.".to_string(),
                };
                self.fed = true;
                self.text_of(motion, &texts, false, &tail)
            }
        };
        self.put(text, true);
        self.at = [None; 2];
        if !d.lathe() {
            self.at = [Some(words[0].1), Some(words[1].1)];
        }
    }

    fn step(&mut self) {
        let switch = !self.d.lathe() && self.d != D::Klartext && self.abs;
        if switch && (self.has("skip") || self.has("jumps")) && self.r.chance(30) {
            return self.mode_one_way();
        }
        let motion = u8::from(self.r.chance(50));
        let words = match self.r.below(5) {
            0 if !self.d.lathe() => vec![(2, self.r.pick(&[5.0, -5.0, 20.0, -20.0]))],
            _ => self.plane(),
        };
        self.go(motion, &words, true);
        if self.r.chance(60) && !self.d.uw() && self.d != D::Klartext && !self.abs {
            self.put("G90", true);
            self.abs = true;
        }
    }

    /// A `G91` that one way to the next move does not pass, and a move along Z behind it.
    fn mode_one_way(&mut self) {
        if self.has("jumps") && (!self.has("skip") || self.r.chance(50)) {
            let label = self.new_label();
            let test = self.test(1, "EQ", 1);
            let line = self.jump_to(&test, "EQ", label, false);
            self.put(line, false);
            self.put("G91", false);
            self.label = Some(label);
        } else {
            self.put("/G91", false);
        }
        let z = self.number(5.0);
        self.put(format!("G1 Z{z} F{}", self.number(100.0)), true);
        self.motion = Some(1);
        self.abs = false;
        let words = [self.x(), self.y()];
        self.go(0, &words, false);
    }

    fn with_variable(&mut self) {
        let var = self.variable(1);
        let sign = if self.d == D::Klartext { "+" } else { "" };
        let mut words: Vec<(usize, String)> = Vec::new();
        let axis = if self.d.lathe() {
            self.r.pick(&[0, 2])
        } else {
            self.r.pick(&[0, 1, 0, 1, 2])
        };
        words.push((axis, format!("{sign}{var}")));
        let (other, value) = if axis == 0 { self.y() } else { self.x() };
        if self.r.chance(60) {
            words.push((other, self.number(value)));
        }
        words.sort();
        let text = self.text_of(0, &words, false, "");
        self.put(text, true);
        self.at = [None; 2];
    }

    fn rotary(&mut self) {
        let value = self.r.pick(&[0.0, 0.0, 30.0]);
        let text = match self.d {
            D::Klartext => format!("L B{} R0 FMAX", self.number(value)),
            _ => {
                self.motion = Some(0);
                let mode = if self.abs || self.d.uw() { "" } else { "G90 " };
                self.abs = true;
                format!("{mode}G0 B{}", self.number(value))
            }
        };
        self.put(text, true);
    }

    fn body(&mut self, items: usize) {
        self.deep += 1;
        for _ in 0..items {
            if self.lines.len() > 22 {
                break;
            }
            let shape = match self.on.is_empty() || self.r.chance(45) {
                true => "",
                false => {
                    let at = self.r.below(self.on.len());
                    self.on[at]
                }
            };
            match shape {
                "zero" => self.zero(),
                "retract" => self.retract(),
                "cycles" => self.cycles(),
                "jumps" if self.deep < 4 => self.jumps(),
                "loops" if self.deep < 4 && self.loops < 2 => self.loops(),
                "calls" => self.calls(),
                "frame" => self.frame(),
                "inc" => self.step(),
                "arcs" => self.arc(),
                "vars" => self.with_variable(),
                "rotary" => self.rotary(),
                _ => self.contour(),
            }
        }
        self.deep -= 1;
    }

    fn program(&mut self) -> Vec<String> {
        let d = self.d;
        if !d.siemens() && d != D::Klartext {
            self.put("O1", false);
        }
        if d == D::Klartext {
            self.put("BEGIN PGM A MM", false);
            self.put("TOOL CALL 1 Z S3000", false);
        }
        let zero = self.r.chance(if self.has("zero") { 60 } else { 25 });
        let whole = self.r.chance(88);
        let start = [self.x(), self.y()];
        let mut words: Vec<(usize, String)> =
            start.iter().map(|(a, v)| (*a, self.number(*v))).collect();
        if !d.lathe() {
            words.push((2, self.number(50.0)));
        }
        if d == D::Klartext {
            if whole {
                let text = self.text_of(0, &words, false, "");
                self.put(text, false);
            }
        } else {
            let plane = if d.lathe() { "G18" } else { "G17" };
            let mode = if d.uw() { "" } else { " G90" };
            let zero = match () {
                _ if !zero => "",
                _ if d.okuma() => " G15 H1",
                _ => " G54",
            };
            let head = format!("{plane}{mode}{zero}");
            if whole {
                let text = self.text_of(0, &words, false, "");
                self.put(format!("{head} {text}"), false);
            } else {
                self.put(head, false);
            }
        }
        if whole {
            self.at = [Some(start[0].1), (!d.lathe()).then_some(start[1].1)];
        }
        let items = 2 + self.r.below(5);
        self.body(items);
        if self.has("calls") && self.subs.is_empty() && self.r.chance(70) {
            self.subs.push(2);
        }
        self.finish_label();
        let end = match d {
            D::Klartext => "L Z+100 R0 FMAX M30",
            _ if d.okuma() => "M02",
            _ => "M30",
        };
        self.put(end, false);
        let mut done = 0;
        while done < self.subs.len() {
            let id = self.subs[done];
            done += 1;
            self.motion = None;
            self.at = [None; 2];
            match d {
                D::Klartext => self.put(format!("LBL {id}"), false),
                _ if d.siemens() => self.put(format!("PROC SUB{id}"), false),
                _ => self.put(format!("O{id}"), false),
            }
            let room = self.lines.len();
            let on = self.on.clone();
            if room > 16 {
                self.on.clear();
            }
            let items = 1 + self.r.below(3);
            self.body(items);
            self.finish_label();
            self.on = on;
            let end = match d {
                D::Klartext => "LBL 0",
                _ if d.siemens() => "RET",
                _ if d.okuma() => "RTS",
                _ => "M99",
            };
            self.put(end, false);
        }
        if d == D::Klartext {
            self.put("END PGM A MM", false);
        }
        if self.has("skip") {
            let free: Vec<usize> = (0..self.lines.len()).filter(|&i| self.lines[i].1).collect();
            let count = 1 + self.r.below(3);
            for _ in 0..count {
                if free.is_empty() {
                    break;
                }
                let at = free[self.r.below(free.len())];
                if self.lines[at].0.starts_with('/') {
                    continue;
                }
                let mark = match d {
                    D::Klartext | D::Brother | D::OkumaT => "/",
                    _ if d.siemens() => self.r.pick(&["/", "/", "/", "/1", "/0"]),
                    _ => self.r.pick(&["/", "/", "/", "/2"]),
                };
                let space = if mark.len() > 1 { " " } else { "" };
                self.lines[at].0 = format!("{mark}{space}{}", self.lines[at].0);
            }
        }
        std::mem::take(&mut self.lines)
            .into_iter()
            .map(|line| line.0)
            .collect()
    }
}

/// The program of a seed, with its shapes.
fn generate(d: D, seed: u64, families: &[&'static str]) -> (Vec<String>, String, Rng) {
    let place = DIALECTS.iter().position(|row| row.0 == d).expect("a row") as u64;
    let mut r = Rng(seed.wrapping_mul(1_000_003) ^ (place << 40));
    r.next();
    let mut on: Vec<&'static str> = Vec::new();
    if !families.is_empty() {
        for _ in 0..1 + r.below(3) {
            let family = r.pick(families);
            if !on.contains(&family) {
                on.push(family);
            }
        }
    }
    let shapes = if on.is_empty() {
        "plain".to_string()
    } else {
        on.join("+")
    };
    let mut g = Gen {
        d,
        r,
        on,
        abs: true,
        motion: None,
        fed: false,
        at: [None; 2],
        lines: Vec::new(),
        label: None,
        next_label: 0,
        subs: Vec::new(),
        loops: 0,
        deep: 0,
    };
    let lines = g.program();
    (lines, shapes, g.r)
}

/// The selections of a program: `None` is the whole of it.
fn selections(case: &Case, r: &mut Rng) -> Vec<Option<(usize, usize)>> {
    let moves: HashSet<usize> = case
        .paths
        .iter()
        .flat_map(|(_, path)| path.iter().map(|step| step.line + 1))
        .collect();
    let mut moves: Vec<usize> = moves.into_iter().collect();
    moves.sort_unstable();
    // A selection that begins with a move along Z starts where the lines above leave the tool.
    let mut along: Vec<usize> = case
        .paths
        .iter()
        .flat_map(|(_, path)| path.iter())
        .filter(|step| step.wrote == [false, false, true])
        .map(|step| step.line + 1)
        .collect();
    along.sort_unstable();
    along.dedup();
    let moving: HashSet<usize> = moves.iter().copied().collect();
    let mut out = vec![None];
    for _ in 0..4 {
        if moves.is_empty() {
            break;
        }
        let first = !along.is_empty() && r.chance(30);
        let mut from = r.pick(if first { &along } else { &moves });
        if r.chance(25) {
            // With the lines above that do not move, a cycle definition for example.
            while from > 1 && !moving.contains(&(from - 1)) {
                from -= 1;
            }
        }
        let to = (from + r.below(6)).min(case.lines.len());
        let back = from - r.below(3).min(from - 1);
        let selection = Some((if r.chance(30) { back } else { from }, to));
        if !out.contains(&selection) {
            out.push(selection);
        }
    }
    if r.chance(40) && out.len() > 2 {
        out.remove(0);
    }
    out
}

fn hash(lines: &[String]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for byte in lines.join("\n").bytes() {
        h = (h ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
    }
    h
}

fn span(selection: Option<(usize, usize)>) -> String {
    selection.map_or("all".to_string(), |(from, to)| format!("{from}-{to}"))
}

fn bad(class: &str) -> bool {
    matches!(class, "wrong" | "behind")
}

/// Takes lines out of a wrong run as long as it stays wrong for the same cause.
fn shrink(
    bench: &mut Bench,
    command: (&str, bool),
    lines: &[String],
    selection: Option<(usize, usize)>,
    cause: &str,
) -> (Vec<String>, Option<(usize, usize)>, Verdict) {
    let mut lines = lines.to_vec();
    let mut selection = selection;
    let case = Case::new(bench.d, lines.clone()).expect("a program");
    let mut verdict = bench.run(command, &case, selection);
    let mut again = true;
    while again {
        again = false;
        let mut at = lines.len();
        while at > 0 {
            for width in [3, 2, 1] {
                if at < width || at > lines.len() || lines.len() <= width + 1 {
                    continue;
                }
                let first = at - width + 1;
                let mut fewer = lines.clone();
                fewer.drain(first - 1..at);
                let part = match selection {
                    None => None,
                    Some((from, to)) => {
                        let gone = |line: usize| (first..=at).filter(|l| *l < line).count();
                        let end = to + 1 - gone(to + 1);
                        let begin = from - gone(from);
                        if end <= begin {
                            continue;
                        }
                        Some((begin, end - 1))
                    }
                };
                let Some(case) = Case::new(bench.d, fewer.clone()) else {
                    continue;
                };
                let answer = bench.run(command, &case, part);
                if bad(answer.class) && answer.cause == cause {
                    (lines, selection, verdict) = (fewer, part, answer);
                    again = true;
                    break;
                }
            }
            at = at.min(lines.len() + 1) - 1;
        }
        // Words, where no line can go any more.
        for at in 0..if again { 0 } else { lines.len() } {
            let mut word = 0;
            while word < lines[at].split(' ').count() && lines[at].contains(' ') {
                let mut words: Vec<&str> = lines[at].split(' ').collect();
                words.remove(word);
                let mut fewer = lines.clone();
                fewer[at] = words.join(" ");
                let answer = Case::new(bench.d, fewer.clone())
                    .map(|case| bench.run(command, &case, selection))
                    .filter(|answer| bad(answer.class) && answer.cause == cause);
                match answer {
                    Some(answer) => (lines, verdict) = (fewer, answer),
                    None => word += 1,
                }
            }
        }
        // A shorter selection too.
        while let Some((from, to)) = selection.filter(|(from, to)| from < to) {
            let case = Case::new(bench.d, lines.clone()).expect("a program");
            let shorter = [(from, to - 1), (from + 1, to)]
                .into_iter()
                .find_map(|part| {
                    let answer = bench.run(command, &case, Some(part));
                    (bad(answer.class) && answer.cause == cause).then_some((part, answer))
                });
            let Some((part, answer)) = shorter else {
                break;
            };
            selection = Some(part);
            verdict = answer;
        }
    }
    (lines, selection, verdict)
}

/// The lines of a program with the selection in brackets, on one line.
fn shown(lines: &[String], selection: Option<(usize, usize)>) -> String {
    let mut out = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        let open = selection.is_some_and(|(from, _)| from == at + 1);
        let close = selection.is_some_and(|(_, to)| to == at + 1);
        out.push(format!(
            "{}{line}{}",
            if open { "[" } else { "" },
            if close { "]" } else { "" }
        ));
    }
    out.join(" | ")
}

fn setting(name: &str, other: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| other.to_string())
}

fn list<T>(text: &str, all: &[T], name: impl Fn(&T) -> &'static str) -> Vec<T>
where
    T: Copy,
{
    if text.is_empty() || text == "all" {
        return all.to_vec();
    }
    let find = |wanted: &str| {
        let found = all.iter().find(|item| name(item) == wanted);
        *found.unwrap_or_else(|| panic!("no {wanted}"))
    };
    text.split(',')
        .filter(|part| *part != "plain")
        .map(find)
        .collect()
}

/// `fanuc:17:r90:3-6` of the generator, or `fanuc:r90:O1 | [G0 X5. | X3.] | M30`.
fn show(id: &str, families: &[&'static str]) {
    let parts: Vec<&str> = id.splitn(4, ':').collect();
    let d = D::named(parts[0]);
    let own = COMMANDS.contains(&parts[1]);
    let seed: u64 = if own {
        1
    } else {
        parts[1].parse().expect("a seed")
    };
    let (lines, shapes, selection) = if own {
        let text = id.splitn(3, ':').nth(2).expect("a program");
        let lines: Vec<&str> = text.split(" | ").collect();
        let from = lines.iter().position(|line| line.starts_with('['));
        let to = lines
            .iter()
            .position(|line| line.ends_with(']') && !line.contains("=["));
        let clean = |line: &&str| {
            let line = line.strip_prefix('[').unwrap_or(line);
            match line.matches(']').count() > line.matches('[').count() {
                true => line[..line.len() - 1].to_string(),
                false => line.to_string(),
            }
        };
        let selection = from.map(|from| (from + 1, to.expect("an end") + 1));
        (lines.iter().map(clean).collect(), String::new(), selection)
    } else {
        let (lines, shapes, _) = generate(d, seed, families);
        let selection = parts[3].split_once('-');
        let line = |text: &str| text.parse::<usize>().expect("a line");
        (lines, shapes, selection.map(|(a, b)| (line(a), line(b))))
    };
    let Some(case) = Case::new(d, lines.clone()) else {
        return println!("{id}\n  not judged: a word the simulator does not know, or an alarm");
    };
    let command = if own { parts[1] } else { parts[2] };
    if !fits(d, command) {
        return println!("{id}\n  not a command of this dialect here");
    }
    let mut bench = Bench::new(d, &[command]);
    let verdict = bench.run((command, seed.is_multiple_of(3)), &case, selection);
    println!("{id} {shapes}");
    for (env, path) in &case.paths {
        println!(
            "skip {:?}, variables {:?}, from line {}: {} moves",
            env.skip,
            env.vars,
            env.start + 1,
            path.len()
        );
    }
    let from = selection.map_or(1, |s| s.0);
    for (at, line) in lines.iter().enumerate() {
        let new = (at + 1).checked_sub(from).and_then(|i| verdict.text.get(i));
        match new {
            Some(new) if new != line => println!("{:3}  {line:40} -> {new}", at + 1),
            Some(_) => println!("{:3}  {line}", at + 1),
            None => println!("{:3}   {line}", at + 1),
        }
    }
    println!(
        "{} {} line {}: {}",
        verdict.class, verdict.cause, verdict.line, verdict.note
    );
    println!("{}", verdict.says.replace(" / ", "\n"));
}

#[test]
#[ignore = "a comparison by hand: see the top of the file"]
fn compare() {
    let families = list(&setting("COMPARE_FAMILIES", "all"), &FAMILIES, |f| f);
    let families = match setting("COMPARE_FAMILIES", "all").as_str() {
        "plain" => Vec::new(),
        _ => families,
    };
    if let Ok(ids) = std::env::var("COMPARE_SHOW") {
        return ids.lines().for_each(|id| show(id, &families));
    }
    let whole = |name: &str, other: &str| -> usize {
        setting(name, other)
            .parse()
            .unwrap_or_else(|_| panic!("{name} is no number"))
    };
    let dialects = list(&setting("COMPARE_DIALECTS", "all"), &DIALECTS, |row| row.1);
    let commands = list(&setting("COMPARE_COMMANDS", "all"), &COMMANDS, |c| c);
    let runs = whole("COMPARE_RUNS", "60000");
    let first = whole("COMPARE_SEED", "1") as u64;
    let threads = whole("COMPARE_THREADS", "4").clamp(1, 4);
    let shrinks = whole("COMPARE_SHRINK", "2");
    let out = std::env::var("COMPARE_OUT").map(PathBuf::from);
    let out = out.unwrap_or_else(|_| std::env::temp_dir().join("position_compare.tsv"));
    let clock = std::time::Instant::now();
    // The panic of a run is counted, not printed.
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    const PART: usize = 200;
    // A lathe has no Rotate and no Mirror in X.
    let mut dialects = dialects;
    dialects.retain(|row| commands.iter().any(|command| fits(row.0, command)));
    let each = runs / dialects.len().max(1);
    let done: Vec<AtomicUsize> = dialects.iter().map(|_| AtomicUsize::new(0)).collect();
    let total = AtomicUsize::new(0);
    let next = AtomicUsize::new(0);
    // By part, so that the file is the same for every number of threads.
    type Part = (String, usize, Vec<Wrong>);
    let parts: Mutex<BTreeMap<(usize, usize), Part>> = Mutex::new(BTreeMap::new());
    struct Wrong {
        id: String,
        command: String,
        odd: bool,
        lines: Vec<String>,
        selection: Option<(usize, usize)>,
        cause: String,
    }
    let failed = std::thread::scope(|scope| {
        let work = || {
            let mut benches: HashMap<usize, Bench> = HashMap::new();
            loop {
                let ticket = next.fetch_add(1, Ordering::Relaxed);
                let (part, place) = (ticket / dialects.len(), ticket % dialects.len());
                if done
                    .iter()
                    .all(|count| count.load(Ordering::Relaxed) >= each)
                {
                    break;
                }
                if done[place].load(Ordering::Relaxed) >= each {
                    continue;
                }
                let d = dialects[place].0;
                let bench = benches
                    .entry(place)
                    .or_insert_with(|| Bench::new(d, &commands));
                let mut text = String::new();
                let mut count = 0;
                let mut wrong = Vec::new();
                let mut seed = first + (part * 1000) as u64;
                while count < PART {
                    seed += 1;
                    if seed > first + (part * 1000 + 999) as u64 {
                        break;
                    }
                    let (lines, shapes, mut r) = generate(d, seed, &families);
                    let Some(case) = Case::new(d, lines.clone()) else {
                        let _ = writeln!(
                            text,
                            "X\t{}:{seed}\t{shapes}\t{}",
                            d.name(),
                            lines.join(" | ")
                        );
                        continue;
                    };
                    let _ = writeln!(
                        text,
                        "P\t{}:{seed}\t{shapes}\t{}",
                        d.name(),
                        lines.join(" | ")
                    );
                    let odd = seed.is_multiple_of(3);
                    let own: Vec<&&str> = commands.iter().filter(|c| fits(d, c)).collect();
                    for selection in selections(&case, &mut r) {
                        for _ in 0..3 {
                            let command = **r.pick(&own.iter().collect::<Vec<_>>());
                            let v = bench.run((command, odd), &case, selection);
                            let id = format!("{}:{seed}:{command}:{}", d.name(), span(selection));
                            if text.contains(&format!("R\t{id}\t")) {
                                continue;
                            }
                            count += 1;
                            let full = matches!(v.class, "wrong" | "behind" | "warned" | "panic");
                            let _ = writeln!(
                                text,
                                "R\t{id}\t{}\t{:016x}\t{}\t{}\t{}\t{}\t{}",
                                v.class,
                                hash(&v.text),
                                v.cause,
                                v.line,
                                v.reasons,
                                if full { v.note.as_str() } else { "" },
                                if full {
                                    v.text.join(" | ")
                                } else {
                                    String::new()
                                },
                            );
                            if bad(v.class) {
                                wrong.push(Wrong {
                                    id,
                                    command: command.to_string(),
                                    odd,
                                    lines: lines.clone(),
                                    selection,
                                    cause: v.cause,
                                });
                            }
                        }
                    }
                }
                done[place].fetch_add(count, Ordering::Relaxed);
                let before = total.fetch_add(count, Ordering::Relaxed);
                if before / 10_000 != (before + count) / 10_000 {
                    eprintln!(
                        "{} runs, {:.0} s",
                        before + count,
                        clock.elapsed().as_secs_f64()
                    );
                }
                parts
                    .lock()
                    .unwrap()
                    .insert((place, part), (text, count, wrong));
            }
        };
        let workers: Vec<_> = (0..threads).map(|_| scope.spawn(work)).collect();
        let ended: Vec<bool> = workers.into_iter().map(|w| w.join().is_err()).collect();
        ended.contains(&true)
    });
    // The threads take parts in no fixed order at the end: keep the parts every order has.
    let parts = parts.into_inner().unwrap();
    let mut text = String::new();
    let mut classes: BTreeMap<String, usize> = BTreeMap::new();
    let mut wrong: BTreeMap<(usize, String, String), Vec<Wrong>> = BTreeMap::new();
    let mut kept: HashMap<usize, usize> = HashMap::new();
    let mut count = 0;
    for ((place, _), (part, runs, hits)) in parts {
        let kept = kept.entry(place).or_default();
        if *kept >= each {
            continue;
        }
        *kept += runs;
        count += runs;
        for row in part.lines().filter(|row| row.starts_with('R')) {
            *classes
                .entry(row.split('\t').nth(2).unwrap_or("").to_string())
                .or_default() += 1;
        }
        text.push_str(&part);
        for hit in hits {
            let key = (place, hit.command.clone(), hit.cause.clone());
            wrong.entry(key).or_default().push(hit);
        }
    }
    let seconds = clock.elapsed().as_secs_f64();
    // The shortest of each kind, made shorter.
    let mut hits: Vec<(usize, Wrong)> = Vec::new();
    for ((place, _, _), mut list) in wrong {
        list.sort_by_key(|hit| (hit.lines.len(), hit.id.clone()));
        hits.extend(list.into_iter().take(shrinks).map(|hit| (place, hit)));
    }
    let hits = Mutex::new(hits.into_iter());
    let short: Mutex<Vec<String>> = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                let mut benches: HashMap<usize, Bench> = HashMap::new();
                loop {
                    let Some((place, hit)) = hits.lock().unwrap().next() else {
                        break;
                    };
                    let d = dialects[place].0;
                    let bench = benches
                        .entry(place)
                        .or_insert_with(|| Bench::new(d, &commands));
                    let command = (hit.command.as_str(), hit.odd);
                    let (lines, selection, v) =
                        shrink(bench, command, &hit.lines, hit.selection, &hit.cause);
                    short.lock().unwrap().push(format!(
                        "S\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                        hit.id,
                        hit.cause,
                        shown(&lines, selection),
                        v.text.join(" | "),
                        v.line,
                        v.note,
                        v.reasons
                    ));
                }
            });
        }
    });
    std::panic::set_hook(hook);
    let mut short = short.into_inner().unwrap();
    short.sort();
    text.extend(short);
    std::fs::write(&out, text).expect("the file");
    println!(
        "{count} runs in {seconds:.0} s, {classes:?}, in {}",
        out.display()
    );
    assert!(!failed, "a thread of the comparison failed");
}

// -- the simulator and the judge themselves --------------------------------------------------------

fn lines_of(text: &str) -> Vec<String> {
    text.lines().map(|line| line.trim().to_string()).collect()
}

/// The path in the coordinates of the zero point in force: `5 feed 20 0 -5`, `h` for an axis at a
/// machine position, `?` for one nobody knows.
fn path(d: D, text: &str, skip: [bool; 3], vars: [f64; 3]) -> Vec<String> {
    let program = read(d, &lines_of(text)).expect("a program the simulator reads");
    let env = Env {
        skip,
        vars,
        start: 0,
    };
    let round = |value: f64| (value * 100.0).round() / 100.0 + 0.0;
    let say = |step: &Step| {
        let kind = match step.kind {
            Kind::Move(Motion::Rapid) => "rapid",
            Kind::Move(Motion::Feed) => "feed",
            Kind::Move(Motion::Arc(true)) => "right",
            Kind::Move(Motion::Arc(false)) => "left",
            Kind::Drill => "hole",
            Kind::Home => "home",
        };
        let place = |a: usize| match step.tag[a] {
            Tag::Program => round(step.to[a] - step.base[a]).to_string(),
            Tag::Machine => "h".to_string(),
            Tag::Unknown => "?".to_string(),
        };
        let mut out = format!(
            "{} {kind} {} {} {}",
            step.line + 1,
            place(0),
            place(1),
            place(2)
        );
        for level in &step.levels {
            let _ = write!(out, " {}", round(level - step.base[2]));
        }
        out
    };
    simulate(d, &program, &env).iter().map(say).collect()
}

const OFF: [bool; 3] = [false; 3];

#[test]
fn the_simulator_follows_a_program_of_every_dialect() {
    let mill = "O1
        G17 G90 G54 G0 X0. Y0. Z50.
        #2=0
        WHILE[#2LT2]DO1
        G91 G1 X5. F100.
        #2=#2+1
        END1
        /G90 X1.
        G90 Y7.
        IF[#1EQ1]GOTO10
        G0 X90.
        N10 G99 G81 X20. Z-5. R2. F100.
        Y9.
        G91 G28 Z0.
        G90 G0 X3.
        M98 P2 L2
        M30
        O2
        G91 G0 X1.
        G90
        M99";
    let on = path(D::Fanuc, mill, OFF, [1.0, 0.0, 0.0]);
    let expected = [
        "2 rapid 0 0 50",
        "5 feed 5 0 50",
        "5 feed 10 0 50",
        "8 feed 1 0 50",
        "9 feed 1 7 50",
        "12 hole 20 7 2 2 -5",
        "13 hole 20 9 2 2 -5",
        "14 home 20 9 h",
        "15 rapid 3 9 h",
        "19 rapid 4 9 h",
        "19 rapid 5 9 h",
    ];
    assert_eq!(on, expected);
    for d in [D::Haas, D::Mazak, D::Brother] {
        assert_eq!(path(d, mill, OFF, [1.0, 0.0, 0.0]), expected, "{d:?}");
    }
    // The switch is on: the block is passed. The other value of the variable: no jump.
    let off = path(D::Fanuc, mill, [true, false, false], [0.0; 3]);
    assert_eq!(
        off[3..6],
        ["9 feed 10 7 50", "11 rapid 90 7 50", "12 hole 20 7 2 2 -5"]
    );

    let lathe = "O1
        G18 G54 G0 X60. Z5.
        G1 W-10. F0.2
        U-20. Z-7.
        G28 U0
        G0 X10.
        G55 Z5.
        M30";
    let expected = [
        "2 rapid 60 ? 5",
        "3 feed 60 ? -5",
        "4 feed 40 ? -7",
        "5 home h ? -7",
        "6 rapid 10 ? -7",
        "7 rapid 51.31 ? 5",
    ];
    for d in [D::FanucT, D::MazakT] {
        assert_eq!(path(d, lathe, OFF, [0.0; 3]), expected, "{d:?}");
    }

    let okuma = "O1
        G17 G90 G15 H1 G0 X0. Y0. Z50.
        N10 G91 G0 X5.
        V2=V2+1
        IF[V2 LT 2]N10
        G71 Z40.
        G90 G81 X20. Z-5. R2. F100. M53
        Y5. M54
        G80
        CALL O2 Q2
        M02
        O2
        G0 X1. Y1.
        RTS";
    let expected = [
        "2 rapid 0 0 50",
        "3 rapid 5 0 50",
        "3 rapid 10 0 50",
        "7 hole 20 0 40 2 -5",
        "8 hole 20 5 2 2 -5",
        "13 rapid 1 1 2",
        "13 rapid 1 1 2",
    ];
    assert_eq!(path(D::Okuma, okuma, OFF, [0.0; 3]), expected);
    let okuma = "O1
        G18 G90 G0 X60. Z5.
        IF[V1 EQ 1]N20
        G1 Z-5. F0.2
        N20 G91 G0 X-10.
        M02";
    let expected = ["2 rapid 60 ? 5", "5 rapid 50 ? 5"];
    assert_eq!(path(D::OkumaT, okuma, OFF, [1.0, 0.0, 0.0]), expected);

    let sinumerik = "G17 G90 G54 G0 X0 Y0 Z50
        / G0 X5
        /1 G0 X7
        FOR R2=1 TO 2
        X=IC(3)
        ENDFOR
        MCALL CYCLE81(40,0,2,-5)
        G1 X20 F100
        MCALL
        TRANS X10
        G0 X1
        SUB2 P2
        G74 Z1=0
        IF R1==1 GOTOF N20
        X90
        N20 X2
        M30
        PROC SUB2
        G0 Y=IC(1)
        RET";
    let expected = [
        "1 rapid 0 0 50",
        "3 rapid 7 0 50",
        "5 rapid 10 0 50",
        "5 rapid 13 0 50",
        "8 feed 20 0 50",
        "8 hole 20 0 40 2 -5",
        "11 rapid 1 0 40",
        "19 rapid 1 1 40",
        "19 rapid 1 2 40",
        "13 home 1 2 h",
        "16 rapid 2 2 h",
    ];
    let first = [true, false, false];
    for d in [D::Sinumerik, D::SinumerikT] {
        assert_eq!(
            path(d, sinumerik, first, [1.0, 0.0, 0.0]),
            expected,
            "{d:?}"
        );
    }
    // `/0` is the switch of `/`.
    let marks = "G90 G0 X0 Y0 Z0\n/0 X5\n/ Y5\n/1 Z5\nM30";
    let expected = ["1 rapid 0 0 0", "4 rapid 0 0 5"];
    assert_eq!(path(D::Sinumerik, marks, first, [0.0; 3]), expected);
    // `G53` under `G91` goes on by the distance.
    let machine = "G90 G0 X0 Y0 Z50\nG91 G53 Z0\nX1\nG90 G53 Z0\nM30";
    let expected = [
        "1 rapid 0 0 50",
        "2 home 0 0 50",
        "3 rapid 1 0 50",
        "4 home 1 0 h",
    ];
    assert_eq!(path(D::Sinumerik, machine, OFF, [0.0; 3]), expected);

    let klartext = "BEGIN PGM A MM
        TOOL CALL 1 Z S3000
        L X+0 Y+0 Z+50 R0 FMAX
        LBL 10
        L IX+5 F100
        CALL LBL 10 REP 2
        CYCL DEF 200 DRILLING ~
        Q200=2 ;SET-UP CLEARANCE ~
        Q201=-5 ;DEPTH ~
        Q203=+1 ;SURFACE COORDINATE ~
        Q204=20 ;2ND SET-UP CLEARANCE
        L X+30 R0 FMAX M99
        CALL LBL 2
        CYCL DEF 247 DATUM SETTING Q339=+2
        L Y+1 R0 FMAX
        L M140 MB MAX
        FN 9: IF +Q1 EQU +1 GOTO LBL 20
        L X+90 R0 FMAX
        LBL 20
        CC X+0 Y+1
        C X+4 Y+1 DR-
        L Z+100 R0 FMAX M30
        LBL 2
        L Y+3 R0 FMAX
        LBL 0
        END PGM A MM";
    let expected = [
        "2 home ? ? h",
        "3 rapid 0 0 50",
        "5 feed 5 0 50",
        "5 feed 10 0 50",
        "5 feed 15 0 50",
        "12 rapid 30 0 50",
        "12 hole 30 0 21 3 -4",
        "24 rapid 30 3 21",
        "15 rapid 71.31 1 11.83",
        "16 home 71.31 1 h",
        "21 right 4 1 h",
        "22 rapid 4 1 100",
    ];
    assert_eq!(path(D::Klartext, klartext, OFF, [1.0, 0.0, 0.0]), expected);
}

/// What the judge says of `answer`, the lines of the selection as a command could have written them.
fn judged(command: &str, d: D, text: &str, selection: (usize, usize), answer: &str) -> String {
    let case = Case::new(d, lines_of(text)).expect("a program");
    let mut verdict = Verdict {
        class: "",
        cause: String::new(),
        line: 0,
        note: String::new(),
        reasons: String::new(),
        text: lines_of(answer),
        says: String::new(),
    };
    let change = change_of(command, false).0;
    judge_run(d, change, &case, selection, &[], &mut verdict);
    format!("{} {}", verdict.class, verdict.cause)
        .trim()
        .to_string()
}

#[test]
fn the_judge_names_a_path_that_is_not_the_wanted_one() {
    let mill = "O1
        G17 G90 G54 G0 X30. Y10. Z50.
        G0 X5. Y7.
        G1 Z-5. F100.
        X20.
        G0 Z50.
        X0. Y0.
        M30";
    let of = |command: &str, selection, answer| judged(command, D::Fanuc, mill, selection, answer);
    let right = "G0 X-7. Y5.\nG1 Z-5. F100.\nX-7. Y20.\nG0 Z50.";
    assert_eq!(of("r90", (3, 6), right), "right");
    // One word changed.
    let changed = "G0 X-7. Y5.\nG1 Z-5. F100.\nX-7. Y21.\nG0 Z50.";
    assert_eq!(of("r90", (3, 6), changed), "wrong one-word");
    let missing = "G0 X-7. Y5.\nG1 Z-5. F100.\nY20.\nG0 Z50.";
    assert_eq!(of("r90", (3, 6), missing), "right");
    assert_eq!(
        of("tx", (3, 5), "G0 X6. Y7.\nG1 Z-5. F100.\nX20."),
        "wrong end"
    );
    // The plunge stays at the unmoved point.
    assert_eq!(
        of("r90", (4, 6), "G1 Z-5. F100.\nX-7. Y20.\nG0 Z50."),
        "wrong plunge"
    );
    assert_eq!(
        of("mx", (4, 6), "G1 Z-5. F100.\nX-20.\nG0 Z50."),
        "wrong plunge"
    );
    // The first cut runs at the unmoved X; the move behind starts from a moved one.
    let first = "O1\nG90 G0 X30. Y10. Z-5.\nG1 Y20. F100.\nX5.\nY9.\nM30";
    let of = |selection, answer| judged("tx", D::Fanuc, first, selection, answer);
    assert_eq!(of((3, 4), "G1 Y20. F100.\nX6."), "wrong unmoved-cut");
    assert_eq!(of((3, 4), "G1 X31. Y20. F100.\nX6."), "behind behind");
    // Two ways to one block: right for one of them only.
    let ways = "O1\nG90 G0 X0. Y0. Z50.\n/G91\nG0 X5.\nG90 X9.\nM30";
    assert_eq!(
        judged("mx", D::Fanuc, ways, (4, 5), "G0 X-5.\nG90 X-9."),
        "right"
    );
    let beside = ways.replace("X0.", "X30.");
    let answer = "G0 X-5.\nG90 X-9.";
    assert_eq!(
        judged("mx", D::Fanuc, &beside, (4, 5), answer),
        "wrong distance"
    );
    // The frame is on where `/ ROT` is passed and `/1 ROT RPL=30` runs.
    let levels = "G17 G90 G0 X0 Y0 Z50\n/1 ROT RPL=30\n/ ROT\nG0 X20 Y3\nM30";
    assert_eq!(
        judged("tx", D::Sinumerik, levels, (4, 4), "G0 X21 Y3"),
        "wrong frame"
    );
    // The value of another zero point.
    let zero = "O1\nG90 G54 G0 X5. Y5.\nG55\nG0 X20.\nM30";
    let answer = "O1\nG90 G54 G0 X-5. Y5.\nG55\nG0 X-5. Y20.\nM30";
    assert_eq!(
        judged("r90", D::Fanuc, zero, (1, 5), answer),
        "wrong one-word"
    );
    // A drilling depth, a Klartext cycle at the end of a cut, a lathe.
    let holes = "O1\nG90 G0 X0. Y0. Z50.\nG99 G81 X5. Y5. Z-5. R2. F100.\nG80\nM30";
    let of = |answer| judged("tz", D::Haas, holes, (2, 4), answer);
    assert_eq!(
        of("G90 G0 X0. Y0. Z51.\nG99 G81 X5. Y5. Z-4. R3. F100.\nG80"),
        "right"
    );
    assert_eq!(
        of("G90 G0 X0. Y0. Z51.\nG99 G81 X5. Y5. Z-5. R3. F100.\nG80"),
        "wrong level"
    );
    let turning = "O1\nG0 X60. Z5.\nG1 Z-20. F0.2\nU5. W-2.\nM30";
    let of = |answer| judged("mz", D::FanucT, turning, (2, 4), answer);
    assert_eq!(of("G0 X60. Z-5.\nG1 Z20. F0.2\nU5. W2."), "right");
    assert_eq!(of("G0 X60. Z-5.\nG1 Z20. F0.2\nU5. W-2."), "wrong distance");
    // Address Arithmetic leaves a distance alone.
    let of = |answer| judged("ax", D::Fanuc, ways, (4, 5), answer);
    assert_eq!(of("G0 X6.\nG90 X10."), "wrong distance");
    // Rapid down at the unturned point, then a cut.
    let down = "O1\nG90 G0 X30. Y10. Z50.\nG0 Z-5.\nG1 X50. Y40. F100.\nM30";
    let of = |answer| judged("r90", D::Fanuc, down, (3, 4), answer);
    assert_eq!(of("G0 Z-5.\nG1 X-40. Y50. F100."), "wrong rapid-plunge");
    // The same without a word to change: the point is as wrong.
    let origin = "O1\nG90 G0 X30. Y10. Z50.\nG1 Z-5. F100.\nX0. Y40.\nM30";
    let answer = "G1 Z-5. F100.\nX0. Y40.";
    assert_eq!(
        judged("mx", D::Fanuc, origin, (3, 4), answer),
        "wrong plunge"
    );
    // An arc behind the selection that takes its G2 from there.
    let arcs = "O1\nG90 G0 X9. Y0. Z50.\nG2 X20. Y0. R60. F100.\nX5. Y10. R60.\nM30";
    let answer = "G90 G0 X9. Y0. Z50.\nG3 X20. Y0. R60. F100.";
    assert_eq!(
        judged("my", D::Fanuc, arcs, (2, 3), answer),
        "behind behind-side"
    );
    // A cut from a place of one zero point to a place of the other, both turned.
    let across = "O1\nG90 G54 G0 X5. Y7. Z50.\nG55\nG1 X20. Y9. F100.\nM30";
    let of = |answer| judged("r90", D::Fanuc, across, (2, 4), answer);
    assert_eq!(
        of("G90 G54 G0 X-7. Y5. Z50.\nG55\nG1 X-9. Y20. F100."),
        "right lead-in"
    );
}

#[test]
fn every_dialect_gives_programs_and_runs() {
    for (d, name, _) in DIALECTS {
        let mut bench = Bench::new(d, &["tx", "ax"]);
        let mut classes = HashSet::new();
        for seed in 0..12 {
            let (lines, _, _) = generate(d, seed, &FAMILIES);
            let case = Case::new(d, lines.clone());
            let case = case.unwrap_or_else(|| panic!("{name} {seed}: {lines:?}"));
            for command in ["tx", "ax"] {
                classes.insert(bench.run((command, false), &case, None).class);
            }
        }
        assert!(
            classes.len() > 1 && !classes.contains("panic"),
            "{name}: {classes:?}"
        );
    }
}
