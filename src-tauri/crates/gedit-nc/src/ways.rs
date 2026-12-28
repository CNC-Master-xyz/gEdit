//! The ways a program can run: the order of its blocks as they are written, and every jump, loop
//! and subprogram call that leaves this order.
//!
//! A command that has to know what is in force at a block asks here for the blocks that can run
//! before it ([`Ways::before`]) and for the programs a block calls ([`Ways::bodies`]). A block too
//! many before another one leaves a value as written that could have been changed, a block too few
//! changes a value that must stay. So the written order counts as a way wherever the text does not
//! rule it out: only behind a program end or a jump without a condition, and only where another way
//! leads to the block, it is none.
//!
//! Followed are the jumps the code database knows (`flow`), the block numbers and labels a
//! profile's `numbering` names, loops, `IF` / `ELSE` / `ENDIF`, calls of a label or of a program
//! that stands in the same file, and calls that run after every move (`G66`, `MCALL`, `MODIN`). A
//! jump whose target the text does not say may go to every block it can name. A program of another
//! file is not read ([`Ways::open`]).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

use crate::block::BlockLine;
use crate::code_entry::CodeEntries;
use crate::control_names::{control_name, is_action_word, ControlName};
use crate::data_entry::DataEntry;
use crate::json::Json;
use crate::lex::{self, CompiledProfile, Kind, Token};
use crate::re::{Flags, Regex};
use crate::run;
use crate::walker::unicode_spaces;

/// How much of a jump a finding quotes.
const QUOTE_LENGTH: usize = 40;

/// How many blocks are read in all to find where the called programs come back. Beyond it every
/// return of the program counts.
const RETURN_STEPS: usize = 4_000_000;

/// The most ways from the calls without a known program, before the programs that write one share
/// a single place for the program it may be.
const ANY_WAYS: usize = 100_000;

/// The bit of [`Ways::forward`] that says a run can come to a block. It does not pass where only
/// the written order leads on behind the end of a program.
pub const REACHED: u64 = 1 << 63;

/// How one block comes to run before another one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kin {
    /// The next block, or a jump: the programs the first block calls have come back.
    Step,
    /// The first block calls the program that starts at the other one.
    Call,
    /// The first block calls this program ([`Ways::body`]), which comes back to the other one.
    Through(usize),
}

/// A block that can run directly before another one.
#[derive(Clone, Copy, Debug)]
pub struct Way {
    pub node: usize,
    pub kin: Kin,
    /// The first block is certain to run just before the other one when its turn comes: the
    /// written order, where neither a condition nor a jump stands between the two.
    pub sure: bool,
}

/// A called program: its first block, and the blocks it comes back from.
#[derive(Clone, Debug)]
pub struct Body {
    pub start: usize,
    pub ends: Rc<[usize]>,
}

/// Whether the name is a statement of the control or a word of a synchronized action.
fn calls_nothing(name: &str, cp: &CompiledProfile) -> bool {
    let name = lex::py_strip(name);
    is_action_word(name, cp) || control_name(name, cp) == ControlName::Setting
}

/// Whether the written order leads to a block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Written {
    Sure,
    /// Behind a program end or a jump, where no other way leads to the block.
    Open,
    No,
}

/// The ways of a program, block by block (counted from 0). The block after the last one is
/// [`Ways::end`]; the numbers above it are places no block stands at, through which the jumps
/// without a known target go.
#[derive(Debug, Default)]
pub struct Ways {
    count: usize,
    nodes: usize,
    written: Vec<Written>,
    /// The first blocks of the programs of this text.
    programs: Vec<usize>,
    /// The first blocks of the programs that nothing in this text calls.
    entries: Vec<usize>,
    /// The blocks where these programs come back to a program of another text.
    returns: Vec<usize>,
    before: HashMap<usize, Vec<Way>>,
    next: HashMap<usize, Vec<(usize, Kin)>>,
    bodies: Vec<Body>,
    calls: HashMap<usize, Vec<usize>>,
    callers: HashMap<usize, Vec<usize>>,
    /// Blocks that call a program and may run on without it.
    passes: HashSet<usize>,
    /// Blocks that run a part of this text again in which they stand themselves.
    repeats: HashSet<usize>,
    /// Blocks that call a program this text does not have, or may not have.
    open: HashSet<usize>,
    /// The blocks of [`Ways::open`] that only jump: to a target that is not here or not known.
    lost: HashSet<usize>,
    texts: HashMap<usize, String>,
    /// The places that stand for one name written at many blocks.
    named: HashSet<usize>,
}

impl Ways {
    /// The place behind the last block.
    pub fn end(&self) -> usize {
        self.count
    }

    /// The blocks that can run directly before `node`, the written order last.
    pub fn before(&self, node: usize) -> impl Iterator<Item = Way> + '_ {
        let extra = self.before.get(&node).into_iter().flatten().copied();
        extra.chain(self.above(node))
    }

    /// The block written above `node`, where the written order leads from it to `node`.
    fn above(&self, node: usize) -> Option<Way> {
        let written = *self.written.get(node)?;
        (node > 0 && written != Written::No).then(|| Way {
            node: node - 1,
            kin: Kin::Step,
            sure: written == Written::Sure,
        })
    }

    /// [`Ways::before`] without the block above: what can lead to the first block of a program
    /// again while it runs.
    pub fn again(&self, node: usize) -> impl Iterator<Item = Way> + '_ {
        self.before.get(&node).into_iter().flatten().copied()
    }

    pub fn body(&self, body: usize) -> &Body {
        &self.bodies[body]
    }

    /// The program parts of the turrets start at the blocks `starts` (`program.partStart`). What
    /// stands above the first one counts for each of them, so a part also follows that text and
    /// every part before it. The written order stays a way.
    pub fn add_parts(&mut self, starts: &[usize]) {
        for (place, start) in starts.iter().enumerate().skip(1) {
            for end in starts[..place].iter().filter_map(|at| at.checked_sub(1)) {
                self.before.entry(*start).or_default().push(Way {
                    node: end,
                    kin: Kin::Step,
                    sure: false,
                });
                let next = self.next.entry(end).or_default();
                next.push((*start, Kin::Step));
            }
        }
    }

    /// The programs the block calls that stand in this text.
    pub fn bodies(&self, node: usize) -> &[usize] {
        self.calls.get(&node).map_or(&[], Vec::as_slice)
    }

    /// Whether the block may be followed by the next one without a program of this text between.
    pub fn passes(&self, node: usize) -> bool {
        self.bodies(node).is_empty() || self.passes.contains(&node)
    }

    /// Whether the block runs a part of this text again in which it stands itself (`CALL LBL 1 REP2`
    /// below `LBL 1`): it has no [`Ways::bodies`], and nothing is missing.
    pub fn repeats(&self, node: usize) -> bool {
        self.repeats.contains(&node)
    }

    /// Whether the block calls a program that this text does not have.
    pub fn open(&self, node: usize) -> bool {
        self.open.contains(&node)
    }

    /// Whether the block may call a program or a part that this text does not have. A jump stays in
    /// its own program (`GOTO #1`), so its block is [`Ways::open`] and calls nothing.
    pub fn calls_away(&self, node: usize) -> bool {
        self.open(node) && !self.lost.contains(&node)
    }

    /// Whether the number is a place no block stands at.
    pub fn is_place(&self, node: usize) -> bool {
        node > self.count
    }

    /// Whether the place is one the jumps and the calls without a known target go through.
    pub fn is_unknown(&self, node: usize) -> bool {
        self.is_place(node) && !self.named.contains(&node)
    }

    /// Whether a run can begin at the block.
    pub fn is_entry(&self, node: usize) -> bool {
        self.entries.binary_search(&node).is_ok()
    }

    /// The first blocks of the programs of this text.
    pub fn programs(&self) -> &[usize] {
        &self.programs
    }

    /// The first blocks of the programs that nothing in this text calls.
    pub fn entries(&self) -> &[usize] {
        &self.entries
    }

    /// The blocks where a program that nothing in this text calls comes back to its caller.
    pub fn returns(&self) -> &[usize] {
        &self.returns
    }

    /// The jump or the call as it is written.
    pub fn text(&self, node: usize) -> &str {
        self.texts.get(&node).map_or("", String::as_str)
    }

    /// Carries what is in force along the ways: `first` holds where a run begins, `through` gives
    /// what holds behind a block for what holds before it. The answer is what can hold before each
    /// block. Which call a program was entered by is not kept apart.
    pub fn forward(&self, first: u64, through: &dyn Fn(usize, u64) -> u64) -> Vec<u64> {
        let mut before = vec![0u64; self.nodes];
        let mut behind = vec![0u64; self.nodes];
        let mut out = vec![0u64; self.bodies.len()];
        let mut ends: HashMap<usize, Vec<usize>> = HashMap::new();
        for (body, one) in self.bodies.iter().enumerate() {
            for end in one.ends.iter() {
                ends.entry(*end).or_default().push(body);
            }
        }
        let mut onto: HashMap<usize, Vec<usize>> = HashMap::new();
        for (target, ways) in &self.before {
            for way in ways {
                if let Kin::Through(body) = way.kin {
                    onto.entry(body).or_default().push(*target);
                }
            }
        }
        for entry in &self.entries {
            before[*entry] = first | REACHED;
        }
        let mut open: Vec<usize> = (0..self.nodes).rev().collect();
        let mut waits = vec![true; self.nodes];
        while let Some(node) = open.pop() {
            waits[node] = false;
            let bits = if node < self.count {
                through(node, before[node])
            } else {
                before[node]
            };
            if bits & !behind[node] == 0 {
                continue;
            }
            behind[node] |= bits;
            let mut to: Vec<(usize, u64)> = Vec::new();
            let after = |node: usize, bits: u64, to: &mut Vec<(usize, u64)>| {
                match self.written.get(node + 1) {
                    Some(Written::Sure) => to.push((node + 1, bits)),
                    Some(Written::Open) => to.push((node + 1, bits & !REACHED)),
                    _ => {}
                }
                for (target, kin) in self.next.get(&node).into_iter().flatten() {
                    if *kin == Kin::Step {
                        to.push((*target, bits));
                    }
                }
            };
            for (target, kin) in self.next.get(&node).into_iter().flatten() {
                if *kin == Kin::Call {
                    to.push((*target, bits));
                }
            }
            if self.passes(node) {
                after(node, bits, &mut to);
            } else {
                for body in self.bodies(node) {
                    after(node, out[*body], &mut to);
                }
            }
            for body in ends.get(&node).into_iter().flatten() {
                if bits & !out[*body] == 0 {
                    continue;
                }
                out[*body] |= bits;
                for caller in self.callers.get(body).into_iter().flatten() {
                    after(*caller, bits, &mut to);
                }
                for target in onto.get(body).into_iter().flatten() {
                    to.push((*target, bits));
                }
            }
            for (target, bits) in to {
                if bits & !before[target] != 0 {
                    before[target] |= bits;
                    if !std::mem::replace(&mut waits[target], true) {
                        open.push(target);
                    }
                }
            }
        }
        before
    }
}

/// Where a block goes besides the next one.
#[derive(Clone, Debug)]
enum Go {
    /// A jump to a label or a block number of the same program.
    To(String),
    /// The return of a called program to a block of its caller (`M99 P100`, `RET("LAB9")`).
    Back(String),
    /// A call of a label or a block number of the same program.
    Local(String),
    /// A call of a program under one of these names, at a block number of it or at its start.
    Program {
        names: Vec<String>,
        at: Option<String>,
        /// The block is a call, whether its program stands in this text or not.
        certain: bool,
    },
    /// A repeat of a part of the program, from its label to an end label where there is one.
    Repeat(String, Option<String>),
    /// A repeat of the one block with this label (`REPEATB`).
    RepeatBlock(String),
    /// A part of a program between two labels (`CALL "SUB" BLOCK LAB1 TO LAB2`).
    Part(Option<String>, String, String),
    /// Back to the start of the program (`GOTOS`).
    Start,
    /// A jump or a call that does not say where to.
    Unknown(Reach),
}

/// How far a jump or a call without a known target can go.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Reach {
    /// To a block with a label or a number of its own program.
    Own,
    /// To a block of its own program that is named, but not found in this text.
    Missing,
    /// To a label of its own program (`LBL`).
    Label,
    /// To a call of one of those labels.
    LabelCall,
    /// To a block of the program that called this one.
    Caller,
    /// To another program.
    Program,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Nest {
    Open,
    /// The start of a loop that runs once at least (`REPEAT` ... `UNTIL`).
    Once,
    Close,
    If,
    Else,
    EndIf,
}

/// A call that runs after every move that follows, until a block ends it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AfterMoves {
    /// Whether a new call takes the place of the one before (`MCALL`) or runs besides it.
    On(bool),
    Off,
}

/// What the ways need to know about one block.
#[derive(Debug, Default)]
struct Site {
    node: usize,
    names: Vec<String>,
    goes: Vec<Go>,
    nest: Option<Nest>,
    /// The end of a program (`M30`, `M99`, `RET`).
    end: bool,
    /// The end is one of the whole run (`M30`, `M2`).
    ends_all: bool,
    /// The end is the return of a called program that a main program starts again with (`M99`).
    again: bool,
    /// The end of a program part with a label (`LBL 0`, `G98 L0`).
    label_end: bool,
    after_moves: Option<AfterMoves>,
    /// The block calls its program more than once (`M98 P100 L3`), or may do so.
    repeats: bool,
    /// The block stands behind a skip mark or an `IF`: it may not run.
    optional: bool,
    /// The block jumps, and nothing on it is a condition.
    jumps: bool,
    text: String,
    /// The block names a program that is not looked for in this file, and a signal starts it
    /// (`M96 P9010`) or the block does (`M198 P100`).
    away: Option<Away>,
}

/// How a program that is not looked for in this file is started.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Away {
    Call,
    Interrupt,
}

/// A rule of `numbering.calls`: a word that names a program by its number.
struct CallRule {
    trigger: Regex,
    address: String,
    count: String,
    local: Option<String>,
    most: Option<usize>,
}

/// A rule of `numbering.references` for a word that names a block by its number alone.
struct LocalRule {
    trigger: Regex,
    address: String,
    /// The block is one of the program that called this one (`program: "caller"`).
    caller: bool,
}

/// Where a jump or a call goes that leaves the program of its block.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Return {
    /// To the end of a program, or of a part called by a block number.
    Program,
    /// To the end of a part with a label.
    Label,
}

/// Reads the blocks of a program in order, then makes its [`Ways`].
pub struct WaysReader<'c> {
    cp: &'c CompiledProfile,
    calls: Vec<CallRule>,
    /// The rules for the programs that are not looked for here: trigger, address, how they start.
    away: Vec<(Regex, String, Away)>,
    locals: Vec<LocalRule>,
    names: bool,
    iso: bool,
    data: Option<DataEntry>,
    sites: Vec<Site>,
    /// The first block of every program and its name.
    programs: Vec<(usize, String)>,
    /// The blocks that move an axis.
    moves: Vec<bool>,
}

fn upper(text: &str) -> String {
    text.to_uppercase()
}

fn address(token: &Token) -> String {
    upper(token.address.as_deref().unwrap_or(""))
}

fn value(token: &Token) -> &str {
    lex::py_strip(token.value_text.as_deref().unwrap_or(""))
}

fn digits(text: &str) -> Option<&str> {
    let whole = !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    whole.then(|| match text.trim_start_matches('0') {
        "" => "0",
        bare => bare,
    })
}

/// `N100` for a block number, written `0100` too.
fn number_name(text: &str) -> Option<String> {
    digits(text).map(|number| format!("N{number}"))
}

fn unquoted(text: &str) -> &str {
    lex::py_strip(lex::py_strip(text).trim_matches('"'))
}

/// Where in a line the words start that may not run: behind a skip mark (`/N20 S500`, and on a
/// Fanuc control also inside a block: 16i/18i-MB, B-63534EN-02, p. 202) or behind an `IF`.
pub fn may_not_run_from(tokens: &[Token]) -> Option<usize> {
    let mark = |token: &Token| match token.kind {
        Kind::Skip => true,
        Kind::Operator => lex::py_strip(&token.text) == "/",
        Kind::Keyword => address(token) == "IF",
        _ => false,
    };
    tokens.iter().find(|token| mark(token)).map(|t| t.start)
}

/// The text without the blanks between a letter and a digit.
fn closed_up(text: &[char]) -> Vec<char> {
    let mut out: Vec<char> = Vec::with_capacity(text.len());
    for (at, one) in text.iter().enumerate() {
        let blank = |c: char| c == ' ' || c == '\t';
        if blank(*one) && out.last().is_some_and(|c| c.is_ascii_alphabetic()) {
            let next = text[at..].iter().find(|c| !blank(**c));
            if next.is_some_and(char::is_ascii_digit) {
                continue;
            }
        }
        out.push(*one);
    }
    out
}

fn label_name(text: &str) -> String {
    upper(lex::py_strip(lex::py_strip(text).trim_end_matches(':')))
}

/// The name of a program as calls and headers are compared: digits without leading zeros, and a
/// Sinumerik file without its folder, its `_N_` and its type (`/_N_SPF_DIR/_N_TAPSUB_SPF`).
fn program_name(text: &str) -> String {
    let text = upper(unquoted(text));
    let file = text.rsplit('/').next().unwrap_or(&text);
    let types = ["_SPF", "_MPF", ".SPF", ".MPF"];
    let stem = types.iter().find_map(|kind| file.strip_suffix(kind));
    let stem = stem.unwrap_or(file);
    let stem = stem.strip_prefix("_N_").unwrap_or(stem);
    match digits(stem) {
        Some(number) => number.to_string(),
        None if stem.is_empty() => text,
        None => stem.to_string(),
    }
}

/// Whether the line names a program without calling it.
pub fn heads_a_program<'t>(mut tokens: impl Iterator<Item = &'t Token>) -> bool {
    let first = tokens.find(|token| !matches!(token.kind, Kind::Whitespace | Kind::BlockNumber));
    first.is_some_and(|token| {
        let text = upper(lex::py_strip(&token.text));
        ["PROC", "EXTERN"].contains(&text.as_str())
    })
}

/// The label behind `LBL`, `CALL LBL` or `L`: a number or a name; `None` for a variable.
fn label_of(token: Option<&&Token>) -> Option<String> {
    let token = token?;
    match token.kind {
        Kind::String => Some(format!("LBL {}", upper(unquoted(&token.text)))),
        Kind::Word if token.address.is_none() => {
            digits(value(token)).map(|label| format!("LBL {label}"))
        }
        _ => None,
    }
}

/// A line that can only move and set: no jump, no label, no call and no end stands in it.
fn is_plain(tokens: &[&Token]) -> bool {
    const MOVES: [&str; 12] = [
        "L", "LN", "LP", "C", "CC", "CP", "CR", "CT", "CTP", "RND", "CHF", "FMAX",
    ];
    tokens.iter().all(|token| match token.kind {
        Kind::BlockNumber | Kind::Operator | Kind::Variable | Kind::Expression => true,
        Kind::Keyword => MOVES.contains(&address(token).as_str()),
        Kind::Word => match token.address.as_deref().map(upper).as_deref() {
            // `CALL SELECTED PGM` is no keyword of a profile.
            None | Some("M" | "L" | "D" | "P" | "O" | "H" | "T" | "CALL") => false,
            Some("G") => value(token).parse::<f64>().is_ok_and(|code| code < 60.0),
            Some(_) => true,
        },
        _ => false,
    })
}

/// `TNC:\WORK\TAP.H`: the name of the program without its folder and its type.
fn name_in_path(path: &str) -> String {
    let file = unquoted(path);
    let file = file.rsplit(['\\', '/', ':']).next().unwrap_or(file);
    let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
    program_name(stem)
}

/// DIN/ISO `%:CNT NAME` selects a contour, `%:TAB:` and `%:PAT:` a table (iTNC 530,
/// DIN/ISO, NC software 340490-04, p. 361, 434, 462): no program is called.
pub fn selects_a_file(text: &[char]) -> bool {
    let start: String = text.iter().take(5).collect();
    start.starts_with("%:") && upper(&start) != "%:PGM"
}

/// A call as Klartext writes it, also in a DIN/ISO program: the path behind `CALL PGM`, or `None` for
/// `CALL SELECTED PGM`, which runs the program a `SEL PGM` above has chosen.
fn klartext_call(block: &[char]) -> Option<Option<String>> {
    let line: String = block.iter().collect();
    let line = line.split(['*', ';']).next()?;
    // `CALL  PGM  B.H`: more than one blank between the words.
    let mut words = line.split_whitespace();
    if !words.next()?.eq_ignore_ascii_case("CALL") {
        return None;
    }
    let second = words.next()?;
    if second.eq_ignore_ascii_case("SELECTED") {
        return words.next()?.eq_ignore_ascii_case("PGM").then_some(None);
    }
    let path: Vec<&str> = words.collect();
    (second.eq_ignore_ascii_case("PGM") && !path.is_empty()).then(|| Some(path.join(" ")))
}

/// The trigger of a rule of `numbering.calls` or `numbering.references`.
fn trigger_of(rule: &Json) -> Option<Regex> {
    let flags = Flags {
        ignore_case: false,
        ecma: false,
    };
    Regex::new(&unicode_spaces(rule.get("trigger").as_str()?), flags).ok()
}

/// The triggers of `numbering.calls`, those of programs that are not looked for in the file too.
pub fn call_triggers(profile: &Json) -> Vec<Regex> {
    let rules = profile.get("numbering").get("calls").items().iter();
    rules.filter_map(trigger_of).collect()
}

impl<'c> WaysReader<'c> {
    pub fn new(cp: &'c CompiledProfile) -> WaysReader<'c> {
        let numbering = cp.profile.get("numbering");
        let text = |rule: &Json, key: &str| rule.get(key).as_str().map(upper);
        let calls = numbering.get("calls").items().iter();
        let calls = calls
            // A program of another device is not in this file, and nobody knows when an interrupt
            // program runs.
            .filter(|rule| !rule.get("external").is_true() && !rule.get("interrupt").is_true())
            .filter_map(|rule| {
                Some(CallRule {
                    trigger: trigger_of(rule)?,
                    address: text(rule, "address")?,
                    count: text(rule, "repeatAddress").unwrap_or_else(|| "L".to_string()),
                    local: text(rule, "localAddress"),
                    most: rule.get("maxDigits").as_int().map(|most| most as usize),
                })
            })
            .collect();
        let away = numbering.get("calls").items().iter();
        let away = away.filter_map(|rule| {
            let how = match rule.get("interrupt").is_true() {
                true => Away::Interrupt,
                false => rule.get("external").is_true().then_some(Away::Call)?,
            };
            Some((trigger_of(rule)?, text(rule, "address")?, how))
        });
        let away = away.collect();
        let locals = numbering.get("references").items().iter();
        let locals = locals
            // The block of a called program is the call rule's; a contour a cycle names between two
            // blocks (`G71 P Q`) is no way.
            .filter(|rule| rule.get("program").as_str() != Some("called"))
            .filter_map(|rule| match rule.get("addresses").items() {
                [one] => {
                    let address = upper(one.as_str()?);
                    let single = address.chars().count() == 1 && address != "N";
                    Some(LocalRule {
                        trigger: trigger_of(rule).filter(|_| single)?,
                        address,
                        caller: rule.get("program").as_str() == Some("caller"),
                    })
                }
                _ => None,
            })
            .collect();
        WaysReader {
            cp,
            calls,
            away,
            locals,
            names: cp.profile.get("syntax").get("calls").is_true(),
            iso: run::positions_unread(&cp.profile),
            data: DataEntry::of(cp),
            sites: Vec::new(),
            programs: Vec::new(),
            moves: Vec::new(),
        }
    }

    /// Takes the next block, read ([`crate::block::read_line`]) with its code entries. `moves` says
    /// whether it moves an axis. Returns whether the program ends or comes back here.
    pub fn add(&mut self, block: &[BlockLine], codes: &CodeEntries, moves: bool) -> bool {
        let node = self.moves.len();
        self.moves.push(moves);
        let mut site = Site {
            node,
            ..Site::default()
        };
        for line in block {
            // A line of a data entry (Fanuc `G10 L52` … `G11`) names no block and goes nowhere: its
            // `N` is a parameter number.
            let data = self.data.as_mut();
            if data.is_some_and(|data| data.step(&line.tokens).inside()) {
                continue;
            }
            self.line(line, codes, &mut site);
        }
        let found = !site.names.is_empty()
            || !site.goes.is_empty()
            || site.nest.is_some()
            || site.end
            || site.label_end
            || site.after_moves.is_some()
            || site.away.is_some();
        let ends = site.end;
        if found {
            self.sites.push(site);
        }
        ends
    }

    /// How the block added last starts a program that is not looked for in this file.
    pub fn away(&self) -> Option<Away> {
        self.site()?.away
    }

    /// What the block added last does to the calls that run at every move from there on.
    pub fn call_at_moves(&self) -> Option<AfterMoves> {
        self.site()?.after_moves
    }

    /// Whether the block ends the interrupt program (`M97`): a modal code of the group of `M96` that
    /// names none, where the control has such programs.
    pub fn ends_interrupt(&self, block: &[BlockLine], codes: &CodeEntries) -> bool {
        let interrupts = self.away.iter().any(|(_, _, how)| *how == Away::Interrupt);
        let mut written = block.iter().flat_map(|line| &line.written);
        let mut ends = || {
            written.any(|(entry, _)| {
                codes.of(entry).modal && entry.get("group").as_str() == Some("program")
            })
        };
        interrupts && self.away() != Some(Away::Interrupt) && ends()
    }

    /// What the block added last does, `None` where that is nothing.
    fn site(&self) -> Option<&Site> {
        let last = self.sites.last()?;
        Some(last).filter(|site| site.node + 1 == self.moves.len())
    }

    fn line(&mut self, line: &BlockLine, codes: &CodeEntries, site: &mut Site) {
        let written: Vec<&Token> = line
            .tokens
            .iter()
            .filter(|token| {
                !matches!(
                    token.kind,
                    Kind::Whitespace | Kind::Comment | Kind::Continuation | Kind::Skip
                )
            })
            .collect();
        let mut tokens = written.as_slice();
        if let Some(first) = tokens.first().filter(|t| t.kind == Kind::BlockNumber) {
            site.names.extend(number_name(value(first)));
            tokens = &tokens[1..];
        }
        if tokens.is_empty() || is_plain(tokens) {
            return;
        }
        site.optional = site.optional || may_not_run_from(&line.tokens).is_some();
        let chars: Vec<char> = line.text.chars().collect();
        let masked = upper(&lex::mask_chars(&chars, self.cp));
        let text: Vec<char> = masked.chars().collect();
        // `M 99`: a blank between an address and its number says nothing.
        let close: Vec<char> = closed_up(&text);
        // An archive writes the start of a program behind a semicolon too (`;%_N_TAPSUB_SPF`).
        let marker = tokens[0].kind == Kind::ProgramMarker && text.first() == Some(&';');
        let start = self.program_start(&text);
        let start = start.or_else(|| self.program_start(text.get(1..).filter(|_| marker)?));
        let starts = start.is_some();
        if let Some(name) = start {
            // `PROC TAPSUB` below the header of the same program.
            let again = |(node, known): &(usize, String)| {
                *known == name && !self.sites.iter().rev().any(|s| s.end && s.node >= *node)
            };
            if name.is_empty() || !self.programs.last().is_some_and(again) {
                self.programs.push((site.node, name));
            }
        }
        let mut outline = self.cp.patterns.outline.iter();
        let ends = outline.any(|(kind, end)| {
            kind.as_str() == Some("end")
                && (end.search(&text).is_some() || end.search(&close).is_some())
        });
        site.end = site.end || ends;
        site.ends_all = site.ends_all
            || tokens.iter().any(|token| {
                let number = digits(value(token));
                token.kind == Kind::Word
                    && address(token) == "M"
                    && ["2", "30"].map(Some).contains(&number)
            });
        self.labels(tokens, site);
        let goes = site.goes.len();
        self.flow(line, tokens, &text, site);
        // `PROC TAPSUB(REAL DEPTH)` heads a program and `EXTERN TAPSUB(REAL)` makes one known: the
        // name behind them is no call (840D sl NC programming, SW 4.94, p. 497).
        // Heidenhain DIN/ISO names the program in its first and its last line: `%TAP G71 *`.
        let heads = self.names && heads_a_program(tokens.iter().copied());
        if !heads && !(self.iso && (starts || ends)) {
            self.program_calls(line, tokens, &text, site);
        }
        for (trigger, named, how) in &self.away {
            let names = |t: &&Token| t.kind == Kind::Word && address(t) == *named;
            if trigger.search(&text).is_some() && tokens.iter().any(names) {
                site.away = site.away.or(Some(*how));
            }
        }
        site.repeats = site.repeats || site.goes.len() > goes && self.counts(tokens, &text);
        self.after_moves(line, codes, site.goes.len() > goes, site);
        if site.goes.len() > goes && site.text.is_empty() {
            let from = masked
                .find(|c: char| c.is_ascii_digit() || c.is_alphabetic())
                .unwrap_or(0);
            let quoted = match written.first().filter(|t| t.kind == Kind::BlockNumber) {
                Some(number) => text[number.end.min(text.len())..].iter().collect(),
                None => masked[from..].to_string(),
            };
            site.text = lex::py_strip(&quoted).chars().take(QUOTE_LENGTH).collect();
        }
    }

    /// Whether the call of the line runs its program more than once. A count nobody can read
    /// (`L#1`, `P=R1`) may be one.
    fn counts(&self, tokens: &[&Token], text: &[char]) -> bool {
        let several = |count: &str| !["0", "1"].map(Some).contains(&digits(count));
        let word = |name: &str| {
            let mut found = tokens
                .iter()
                .filter(|t| t.kind == Kind::Word && address(t) == name);
            found.any(|t| several(value(t)))
        };
        if self.iso {
            // `L5,2`: the part with the label 5, then two more times.
            let line: String = text.iter().collect();
            let count = line.rsplit_once(',').map(|(_, count)| count);
            let end = |c: char| [' ', '*', ';'].contains(&c);
            let count = count.map(|c| lex::py_strip(c).split(end).next().unwrap_or(""));
            return count.is_some_and(|count| digits(count) != Some("0"));
        }
        let rules = self
            .calls
            .iter()
            .filter(|r| r.trigger.search(text).is_some());
        for rule in rules {
            // `M98 P30100`: three times.
            let number = tokens.iter().find(|t| address(t) == rule.address);
            let number = number.and_then(|t| digits(value(t)).map(|_| value(t)));
            let before = number.zip(rule.most).and_then(|(number, most)| {
                let count = number.len().checked_sub(most)?;
                Some(&number[..count]).filter(|count| !count.is_empty())
            });
            // The `K` of `G65` is an argument.
            let subprogram = tokens.iter().any(|t| address(t) == "M");
            if before.is_some_and(several) || word(&rule.count) || subprogram && word("K") {
                return true;
            }
        }
        if !self.calls.is_empty() {
            // Haas `M97 P100 L3`
            return word("L");
        }
        if self.names {
            // `TAPSUB P3` runs a program three times (840D sl NC programming, SW 4.94, p. 527-528).
            return word("P");
        }
        // Klartext `CALL LBL 1 REP 2`, Okuma `CALL O100 Q3`.
        let rep = tokens.iter().position(|t| address(t) == "REP");
        let rep = rep.map(|at| tokens.get(at + 1).map_or("", |t| value(t)));
        rep.is_some_and(|count| digits(count) != Some("0")) || word("Q")
    }

    /// The calls that run after every move from here on, and what ends them.
    fn after_moves(&self, line: &BlockLine, codes: &CodeEntries, calls: bool, site: &mut Site) {
        for (entry, _) in &line.written {
            let read = codes.of(entry);
            let macros = read.modal && entry.get("group").as_str() == Some("macro");
            site.after_moves = match read.sets.text("callAfterMoves") {
                Some("on") if calls => Some(AfterMoves::On(false)),
                Some("off") => Some(AfterMoves::Off),
                Some(_) => site.after_moves,
                // `MCALL TAPSUB`, and `MCALL` alone; `MCALL CYCLE84(...)` repeats a cycle.
                None if read.sets.text("cycle") == Some("call-modal-next") => Some(if calls {
                    AfterMoves::On(true)
                } else {
                    AfterMoves::Off
                }),
                // `G66 P9010`, `G67`.
                None if macros && calls => Some(AfterMoves::On(false)),
                None if macros => Some(AfterMoves::Off),
                None => site.after_moves,
            };
        }
    }

    /// The name of the program that starts in the line, empty where it is not named.
    fn program_start(&self, text: &[char]) -> Option<String> {
        self.cp.patterns.program_start.iter().find_map(|regex| {
            let found = regex.search(text).filter(|found| found.start() == 0)?;
            let name = regex.group_index("name").and_then(|at| found.group(at));
            let name: String = name.map_or(String::new(), |(a, b)| text[a..b].iter().collect());
            Some(program_name(&name))
        })
    }

    fn labels(&self, tokens: &[&Token], site: &mut Site) {
        let first = tokens[0];
        if first.kind == Kind::Label {
            site.names.push(label_name(&first.text));
        }
        let mut label = |token: Option<&&Token>| match label_of(token) {
            Some(name) if name == "LBL 0" => site.label_end = true,
            Some(name) => site.names.push(name),
            None => {}
        };
        if first.kind == Kind::Keyword && address(first) == "LBL" {
            label(tokens.get(1));
        }
        if self.iso {
            // `G98 L5` sets a label, `G98 L0` ends the program part.
            let set = tokens.iter().position(|token| {
                token.kind == Kind::Word
                    && address(token) == "G"
                    && digits(value(token)) == Some("98")
            });
            if let Some(word) = set.and_then(|at| tokens.get(at + 1)) {
                if word.kind == Kind::Word && address(word) == "L" {
                    match digits(value(word)) {
                        Some("0") => site.label_end = true,
                        Some(number) => site.names.push(format!("LBL {number}")),
                        None => label(tokens.iter().find(|t| t.kind == Kind::String)),
                    }
                }
            }
        }
    }

    /// The jumps and the loops of a line.
    fn flow(&self, line: &BlockLine, tokens: &[&Token], text: &[char], site: &mut Site) {
        let mut jumps = false;
        let mut nest = None;
        for entry in &line.entries {
            match entry.get("flow").as_str() {
                Some("jump") => jumps = true,
                Some("loop") => nest = Some(Nest::Open),
                Some("loop-end") => nest = Some(Nest::Close),
                Some("branch") => nest = Some(Nest::If),
                Some("else") => nest = Some(Nest::Else),
                Some("branch-end") => nest = Some(Nest::EndIf),
                Some("repeat") => {
                    let one = entry.get("code").as_str() == Some("REPEATB");
                    let mut labels = tokens.iter().skip(1).filter_map(|token| {
                        let named = matches!(token.kind, Kind::Label | Kind::Unknown);
                        named.then(|| label_name(&token.text))
                    });
                    match labels.next() {
                        Some(from) if one => site.goes.push(Go::RepeatBlock(from)),
                        Some(from) => site.goes.push(Go::Repeat(from, labels.next())),
                        None => nest = Some(Nest::Once),
                    }
                }
                _ => {}
            }
        }
        let keyword = |name: &str| {
            let found = |t: &&Token| t.kind == Kind::Keyword && address(t) == name;
            tokens.iter().position(found)
        };
        // `GOTOS`, alone or behind an `IF`: the next block stays a way, because a signal of the
        // machine can switch the jump off (840D sl/828D Arbeitsvorbereitung, 2013, p. 96-97).
        let mut jumped = self.names
            && tokens.iter().any(|token| {
                matches!(token.kind, Kind::Call | Kind::Unknown | Kind::Keyword)
                    && upper(lex::py_strip(&token.text)) == "GOTOS"
            });
        if jumped {
            site.goes.push(Go::Start);
        }
        if jumps && keyword("FN").is_some() {
            // `FN 9: IF +Q1 EQU +Q3 GOTO LBL 5`
            let target = keyword("LBL").and_then(|at| label_of(tokens.get(at + 1)));
            site.goes
                .push(target.map_or(Go::Unknown(Reach::Label), Go::To));
            jumped = true;
        } else if jumps {
            let target = |token: Option<&&Token>, last: bool| -> Option<String> {
                let token = token?;
                match token.kind {
                    Kind::Label => Some(label_name(&token.text)),
                    Kind::Word | Kind::BlockNumber if address(token) == "N" => {
                        number_name(value(token))
                    }
                    // `GOTOF "MARK1"`; a name put together (`"MA"<<R1`) is not known.
                    Kind::String if last => Some(label_name(unquoted(&token.text))),
                    _ => None,
                }
            };
            for (at, token) in tokens.iter().enumerate() {
                if token.kind != Kind::Keyword || !address(token).starts_with("GOTO") {
                    continue;
                }
                let named = number_name(value(token))
                    .or_else(|| target(tokens.get(at + 1), at + 2 == tokens.len()));
                jumped = true;
                site.goes
                    .push(named.map_or(Go::Unknown(Reach::Own), Go::To));
                site.jumps = keyword("IF").is_none() && keyword("CASE").is_none();
            }
            if let Some(at) = keyword("IF").filter(|_| !jumped) {
                // Okuma `IF [V1 EQ 1] N100`.
                if let Some(name) = tokens[at..].iter().find_map(|t| target(Some(t), false)) {
                    site.goes.push(Go::To(name));
                    jumped = true;
                }
            }
        }
        if self.iso {
            // `D09 P01 +Q1 P02 +Q3 P03 5`: the label is `P03` (TNC 640 DIN/ISO, NC-SW 34059x-10,
            // p. 279). The code database does not know the function as a jump.
            let jump = tokens[0].kind == Kind::Word
                && address(tokens[0]) == "D"
                && digits(value(tokens[0])).is_some_and(|n| ["9", "10", "11", "12"].contains(&n));
            if jump {
                let at = tokens.iter().position(|token| address(token) == "P03");
                let target = at.and_then(|at| {
                    digits(value(tokens[at]))
                        .map(|number| format!("LBL {number}"))
                        .or_else(|| label_of(tokens.get(at + 1).filter(|t| t.kind == Kind::String)))
                });
                site.goes
                    .push(target.map_or(Go::Unknown(Reach::Label), Go::To));
            }
        }
        for rule in &self.locals {
            if rule.trigger.search(text).is_none() {
                continue;
            }
            site.again = site.again || rule.caller;
            let Some(word) = tokens
                .iter()
                .find(|t| t.kind == Kind::Word && address(t) == rule.address)
            else {
                continue;
            };
            let name = number_name(value(word));
            // Haas `M96` jumps; `M97 P100` and `M98 Q100` call a block of the same program.
            site.goes.push(match name {
                Some(name) if rule.caller => Go::Back(name),
                Some(name) if jumps => Go::To(name),
                Some(name) => Go::Local(name),
                None if rule.caller => Go::Unknown(Reach::Caller),
                None => Go::Unknown(Reach::Own),
            });
        }
        if self.names && address(tokens[0]) == "RET" && tokens.len() > 1 {
            // `RET("LAB9")` comes back to a label of the caller (840D sl NC programming, SW 4.94,
            // p. 513-515).
            let label = tokens.get(2).filter(|t| t.kind == Kind::String);
            let named = |t: &&Token| Go::Back(label_name(unquoted(&t.text)));
            site.goes
                .push(label.map_or(Go::Unknown(Reach::Caller), named));
        }
        // `IF R1==1 GOTOF MARK1` opens nothing.
        site.nest = nest
            .filter(|nest| !(jumped && *nest == Nest::If))
            .or(site.nest);
    }

    /// The programs and program parts a line calls.
    fn program_calls(&self, line: &BlockLine, tokens: &[&Token], text: &[char], site: &mut Site) {
        let program = |names: Vec<String>, at: Option<String>, certain: bool| Go::Program {
            names,
            at,
            certain,
        };
        for rule in &self.calls {
            if rule.trigger.search(text).is_none() {
                continue;
            }
            let word = |address_of: &str| {
                let found = |t: &&&Token| t.kind == Kind::Word && address(t) == address_of;
                tokens.iter().find(found)
            };
            let local = rule.local.as_deref().and_then(word);
            let at = local.and_then(|word| number_name(value(word)));
            match word(&rule.address).map(|word| value(word)) {
                Some(number) => match digits(number) {
                    Some(whole) => {
                        let mut names = vec![whole.to_string()];
                        if let Some(most) = rule.most.filter(|most| number.len() > *most) {
                            // `M98 P30100`: the program 0100, three times.
                            names
                                .extend(digits(&number[number.len() - most..]).map(str::to_string));
                        }
                        site.goes.push(program(names, at, true));
                    }
                    None => site.goes.push(Go::Unknown(Reach::Program)),
                },
                None => {
                    // `M98 <DRILL>`
                    let open = text.iter().position(|c| *c == '<');
                    let shut = text.iter().position(|c| *c == '>');
                    if let (Some(open), Some(shut)) = (open, shut) {
                        if open < shut {
                            let name: String = text[open + 1..shut].iter().collect();
                            site.goes.push(program(vec![program_name(&name)], at, true));
                        }
                    }
                }
            }
        }
        let first = tokens[0];
        let next = tokens.get(1);
        let klartext = klartext_call(&text[first.start..]);
        if klartext == Some(None) {
            site.goes.push(Go::Unknown(Reach::Program));
            return;
        }
        if first.kind == Kind::Keyword {
            match address(first).as_str() {
                "CALL LBL" => {
                    site.goes
                        .push(label_of(next).map_or(Go::Unknown(Reach::LabelCall), Go::Local));
                }
                "CALL PGM" | "SEL PGM" => {
                    if let Some(next) = next {
                        site.goes
                            .push(program(vec![name_in_path(&next.text)], None, true));
                    }
                }
                _ => {}
            }
        }
        if self.iso {
            if first.kind == Kind::Word && address(first) == "L" {
                // `L5,2`: the part with the label 5, then two more times.
                let written = match value(first) {
                    "" => next.map_or("", |token| lex::py_strip(&token.text)),
                    written => written,
                };
                let label = written.rsplit_once(',').map_or(written, |(label, _)| label);
                let label = lex::py_strip(label);
                let named = match digits(label) {
                    Some(number) => Some(format!("LBL {number}")),
                    None if label.starts_with('"') => {
                        Some(format!("LBL {}", upper(unquoted(label))))
                    }
                    None => None,
                };
                site.goes
                    .push(named.map_or(Go::Unknown(Reach::LabelCall), Go::Local));
            } else if let Some(Some(path)) = klartext {
                site.goes
                    .push(program(vec![name_in_path(&path)], None, true));
            } else if let Some(at) = text.iter().position(|c| *c == '%') {
                let line: String = text[at + 1..].iter().collect();
                if selects_a_file(&text[at..]) {
                    return;
                }
                let name = line.trim_start_matches(":PGM").trim_start_matches(':');
                let name = lex::py_strip(name)
                    .split([' ', '*', ';'])
                    .next()
                    .unwrap_or("");
                site.goes
                    .push(program(vec![program_name(name)], None, true));
            }
            return;
        }
        const CALLS: [&str; 5] = ["CALL", "PCALL", "MCALL", "EXTCALL", "ISOCALL"];
        let call = first.kind == Kind::Keyword && CALLS.contains(&address(first).as_str());
        if self.names && call && address(first) == "CALL" {
            let named = |t: &&&Token| matches!(t.kind, Kind::Unknown | Kind::Label);
            let part = tokens.iter().position(|t| address(t) == "BLOCK");
            if let Some(at) = part {
                // `CALL "TAPSUB" BLOCK LAB1 TO LAB2` (840D sl NC programming, SW 4.94, p. 531-532).
                let program = next.filter(|t| t.kind == Kind::String);
                let program = program.map(|t| program_name(&t.text));
                let mut labels = tokens[at + 1..].iter().filter(named);
                let mut label = || labels.next().map(|t| label_name(&t.text));
                site.goes.push(match (label(), label()) {
                    (Some(from), Some(to)) => Go::Part(program, from, to),
                    _ => Go::Unknown(Reach::Program),
                });
                return;
            }
            // `CALL NAME1` and `CALL ("TAP"<<"SUB")` call the program a text variable names
            // (p. 530-531).
            let text = next.is_some_and(|t| t.kind == Kind::String);
            if !text && !tokens.iter().any(|t| t.kind == Kind::Call) {
                site.goes.push(Go::Unknown(Reach::Program));
                return;
            }
        }
        // A cycle or a function of the control.
        let known = line.written.iter().any(|(_, kind)| *kind == Kind::Call);
        for (at, token) in tokens.iter().enumerate() {
            // `DO MYCYC`: what stands behind the `DO` of a synchronized action begins there.
            let begins = at == 0 || is_action_word(lex::py_strip(&tokens[at - 1].text), self.cp);
            let mut certain = begins || call;
            let name = match token.kind {
                // Okuma `CALL O100`, `MODIN OTAP`.
                Kind::ProgramMarker if at > 0 => {
                    certain = true;
                    let written = upper(&token.text);
                    program_name(written.strip_prefix('O').unwrap_or(&written))
                }
                Kind::Call if self.names => {
                    let name = address(token);
                    certain = certain && !known;
                    program_name(&name)
                }
                Kind::Word if self.names && address(token) == "L" => upper(&token.text),
                // `TAPSUB P3` runs a program three times (840D sl NC programming, SW 4.94,
                // p. 527-528).
                // `DO`, and a statement of the control behind it (`DO DELDTG`), call none.
                Kind::Unknown if self.names && calls_nothing(&token.text, self.cp) => continue,
                Kind::Unknown | Kind::String if self.names => program_name(&token.text),
                _ => continue,
            };
            site.goes.push(program(vec![name], None, certain));
        }
    }

    /// The ways of the program that was read. With `more` the reading ends above a part of the
    /// program: a jump or a call to a target that is not here may go there.
    pub fn finish(self, more: bool) -> Ways {
        let count = self.moves.len();
        // The blocks of every program: from its start to the next one. Blocks above the first
        // start are a program of their own.
        let mut starts: Vec<(usize, String)> = self.programs;
        if starts.first().is_none_or(|(node, _)| *node > 0) {
            starts.insert(0, (0, String::new()));
        }
        let place = |node: usize| starts.partition_point(|(start, _)| *start <= node) - 1;
        let range = |program: usize| {
            let end = starts.get(program + 1).map_or(count, |(next, _)| *next);
            starts[program].0..end
        };
        let sites = &self.sites;
        let mut named: HashMap<(usize, &str), Vec<usize>> = HashMap::new();
        for site in sites {
            for name in &site.names {
                let nodes = named.entry((place(site.node), name)).or_default();
                if nodes.last() != Some(&site.node) {
                    nodes.push(site.node);
                }
            }
        }
        let own = |program: usize, name| nodes_of(&named, program, name);

        let mut map = Map {
            ways: Ways {
                count,
                nodes: count + 1,
                written: vec![Written::Sure; count + 1],
                programs: starts.iter().map(|(start, _)| *start).collect(),
                ..Ways::default()
            },
            unknown: BTreeMap::new(),
            names: HashMap::new(),
        };

        // The jumps, and what each block calls.
        let mut calls: Vec<(usize, Call)> = Vec::new();
        let mut back: Vec<(usize, Option<&str>)> = Vec::new();
        for site in sites {
            let node = site.node;
            let program = place(node);
            if !site.goes.is_empty() {
                map.ways.texts.insert(node, site.text.clone());
            }
            let (mut found, mut missing) = (false, false);
            for what in &site.goes {
                match what {
                    Go::Start => map.step(node, starts[program].0),
                    Go::To(name) => {
                        let targets = own(program, name);
                        map.jump(node, (program, name), targets);
                        if targets.is_empty() {
                            map.anywhere(node, program, Reach::Missing);
                            missing = true;
                        }
                    }
                    Go::Back(name) => back.push((node, Some(name))),
                    Go::Local(name) => {
                        let kind = if name.starts_with("LBL ") {
                            Return::Label
                        } else {
                            Return::Program
                        };
                        let targets = own(program, name);
                        for start in targets {
                            calls.push((node, Call::Local(*start, kind)));
                        }
                        if targets.is_empty() {
                            map.anywhere(node, program, Reach::Missing);
                            missing = true;
                        }
                    }
                    Go::Repeat(from, to) => {
                        let to = to.as_deref().unwrap_or("ENDLABEL");
                        for start in own(program, from) {
                            let end = own(program, to).iter().find(|end| *end >= start);
                            match end {
                                Some(end) => calls.push((node, Call::Part(*start, *end))),
                                // From the label to the repeat itself.
                                None => {
                                    map.step(node, *start);
                                    map.ways.repeats.insert(node);
                                }
                            }
                        }
                    }
                    Go::RepeatBlock(name) => {
                        for start in own(program, name) {
                            calls.push((node, Call::Part(*start, *start)));
                        }
                    }
                    Go::Part(name, from, to) => {
                        let mut parts = 0;
                        for (called, (_, known)) in starts.iter().enumerate() {
                            let here = match name {
                                Some(name) => known == name,
                                None => called == program,
                            };
                            let start = own(called, from).first().filter(|_| here);
                            let end = own(called, to).iter();
                            let end = start.and_then(|start| end.clone().find(|e| *e >= start));
                            if let (Some(start), Some(end)) = (start, end) {
                                calls.push((node, Call::Part(*start, *end)));
                                parts += 1;
                            }
                        }
                        missing = missing || parts == 0;
                    }
                    Go::Program { names, at, certain } => {
                        let mut here = false;
                        for (called, (start, name)) in starts.iter().enumerate() {
                            if name.is_empty() || !names.contains(name) {
                                continue;
                            }
                            let start = match at {
                                None => Some(*start),
                                Some(at) => own(called, at).first().copied(),
                            };
                            if let Some(start) = start {
                                calls.push((node, Call::Program(start)));
                                here = true;
                            }
                        }
                        found = found || here;
                        missing = missing || (*certain && !here);
                    }
                    Go::Unknown(Reach::Caller) => back.push((node, None)),
                    Go::Unknown(Reach::Program) => {
                        calls.push((node, Call::Unknown(program, Return::Program)));
                        missing = true;
                    }
                    Go::Unknown(Reach::LabelCall) => {
                        calls.push((node, Call::Unknown(program, Return::Label)));
                        missing = true;
                    }
                    Go::Unknown(reach) => {
                        map.anywhere(node, program, *reach);
                        missing = true;
                    }
                }
            }
            if missing && !found {
                map.ways.open.insert(node);
                let jump = |go: &Go| {
                    use Reach::{Label, Missing, Own};
                    matches!(go, Go::To(_) | Go::Unknown(Own | Missing | Label))
                };
                if site.goes.iter().all(jump) {
                    map.ways.lost.insert(node);
                }
                map.ways.passes.insert(node);
                if more {
                    map.link(node, count, Kin::Call, false);
                }
            }
            if site.optional {
                map.ways.passes.insert(node);
            }
        }

        // Loops and branches: from the end of a loop to its start, and past what may not run.
        let stops = |node: usize| {
            let site = sites.binary_search_by_key(&node, |site| site.node).ok();
            site.is_some_and(|at| (sites[at].end || sites[at].jumps) && !sites[at].optional)
        };
        let mut open: Vec<(usize, Nest)> = Vec::new();
        for site in sites {
            let node = site.node;
            match site.nest {
                Some(nest @ (Nest::Open | Nest::Once | Nest::If)) => open.push((node, nest)),
                Some(Nest::Else) => match open.pop() {
                    Some((from, Nest::If)) => {
                        map.step(from, node);
                        map.ways.written[node] = Written::No;
                        open.push((node, Nest::Else));
                    }
                    other => open.extend(other),
                },
                Some(Nest::EndIf) => match open.pop() {
                    Some((from, Nest::Else)) => {
                        // Past the `ELSE` part, from the block above it.
                        let last = from.checked_sub(1).filter(|last| !stops(*last));
                        if let Some(last) = last {
                            map.step(last, node);
                        }
                    }
                    Some((from, _)) => map.step(from, node),
                    None => {}
                },
                Some(Nest::Close) => {
                    if let Some((from, nest)) = open.pop() {
                        map.step(node, from);
                        if nest != Nest::Once {
                            map.step(from, node);
                        }
                    }
                }
                None => {}
            }
        }

        // The jumps without a known target go to every block they can name.
        map.unknown_jumps(sites, &place, &range);

        // The called programs and where they come back.
        let mut returns = Returns {
            sites,
            range: &range,
            place: &place,
            known: HashMap::new(),
            steps: 0,
        };
        let mut moved: BTreeMap<Vec<(usize, usize)>, Vec<usize>> = BTreeMap::new();
        let mut any: HashMap<(Option<usize>, Return), Option<usize>> = HashMap::new();
        let mut any_ways = 0;
        let mut again: HashSet<usize> = HashSet::new();
        let mut callers: HashMap<usize, Vec<(usize, usize)>> = HashMap::new();
        let mut at = 0;
        while at < calls.len() {
            let node = calls[at].0;
            let from = at;
            while at < calls.len() && calls[at].0 == node {
                at += 1;
            }
            let site = &sites[sites.partition_point(|site| site.node < node)];
            let later = matches!(site.after_moves, Some(AfterMoves::On(_)));
            let mut key: Vec<(usize, usize)> = Vec::new();
            for (_, call) in &calls[from..at] {
                let body = match call {
                    Call::Part(start, end) => map.body(*start, vec![*end]),
                    Call::Program(start) => {
                        let found = returns.of(&map.ways, *start, Return::Program);
                        let body = map.body_of(&found);
                        callers
                            .entry(place(*start))
                            .or_default()
                            .push((node, *start));
                        body
                    }
                    Call::Unknown(program, kind) => {
                        // Beyond so many ways the programs that call one share the answer.
                        let own = any.contains_key(&(Some(*program), *kind));
                        let shared = *kind == Return::Program && any_ways > ANY_WAYS && !own;
                        let key = ((!shared).then_some(*program), *kind);
                        let known = any.get(&key).copied();
                        let body = known.unwrap_or_else(|| {
                            let targets: Vec<usize> = match kind {
                                Return::Program => {
                                    let others = starts.iter().enumerate();
                                    let others =
                                        others.filter(|(called, _)| Some(*called) != key.0);
                                    others.map(|(_, (start, _))| *start).collect()
                                }
                                Return::Label => {
                                    let label = |site: &&Site| {
                                        let mut names = site.names.iter();
                                        place(site.node) == *program
                                            && names.any(|name| name.starts_with("LBL "))
                                    };
                                    sites.iter().filter(label).map(|site| site.node).collect()
                                }
                            };
                            any_ways += targets.len();
                            let mut bodies = Vec::new();
                            for start in targets {
                                let found = returns.of(&map.ways, start, *kind);
                                bodies.push(map.body_of(&found));
                            }
                            let body = (!bodies.is_empty()).then(|| map.any_of(&bodies));
                            any.insert(key, body);
                            body
                        });
                        let Some(body) = body else {
                            continue;
                        };
                        body
                    }
                    Call::Local(start, kind) => {
                        let found = returns.of(&map.ways, *start, *kind);
                        if (*start..=returns.first(*start, *kind)).contains(&node) {
                            // A label called again from below repeats the lines between.
                            map.step(node, *start);
                            map.ways.passes.insert(node);
                            map.ways.repeats.insert(node);
                            continue;
                        }
                        map.body_of(&found)
                    }
                };
                if site.repeats && again.insert(body) {
                    // The end of one pass leads to the start of the next one.
                    let Body { start, ends } = map.ways.bodies[body].clone();
                    for end in ends.iter() {
                        map.step(*end, start);
                    }
                }
                key.push((body, map.ways.bodies[body].start));
            }
            if later {
                moved.entry(key).or_default().push(node);
            } else {
                let mut known: HashSet<usize> = HashSet::new();
                key.retain(|(body, _)| known.insert(*body));
                for (body, _) in key {
                    map.call(node, body);
                }
            }
        }

        for (node, name) in back {
            // `M99 P100` comes back to block 100 of the caller; in a main program it jumps there.
            let program = place(node);
            let from = callers.get(&program).cloned().unwrap_or_default();
            if from.is_empty() {
                match name {
                    Some(name) => {
                        for target in own(program, name) {
                            map.step(node, *target);
                        }
                    }
                    None => map.anywhere(node, program, Reach::Own),
                }
                continue;
            }
            let Some(name) = name else {
                // To a block of the caller nobody can name.
                let mut programs: Vec<usize> = from.iter().map(|(node, _)| place(*node)).collect();
                programs.sort_unstable();
                programs.dedup();
                for program in programs {
                    map.anywhere(node, program, Reach::Own);
                }
                continue;
            };
            for (caller, start) in &from {
                let targets = own(place(*caller), name);
                if !targets.is_empty() {
                    let body = map.body(*start, vec![node]);
                    for target in targets {
                        map.link(*caller, *target, Kin::Through(body), false);
                    }
                }
            }
        }
        for site in sites.iter().filter(|site| site.again && site.end) {
            // A main program that ends in `M99` starts again (0i-F Plus, B-64694EN, p. 277).
            let program = place(site.node);
            let goes = site.goes.iter().any(|go| matches!(go, Go::Back(_)));
            if !goes && !callers.contains_key(&program) {
                map.step(site.node, starts[program].0);
            }
        }
        map.unknown_jumps(sites, &place, &range);

        // The written order leads nowhere behind the end of a program or a jump without a
        // condition. Where no other way leads to the block below, it still counts. The end of a
        // label goes back to its call (`LBL 0`; TNC 320 Klartext, NC-SW 340551-04, p. 209): a run
        // goes on below it only where it comes there without a call.
        let ended: Vec<usize> = sites.iter().map(|s| s.node).filter(|n| stops(*n)).collect();
        map.cut_below(&ended);
        let called = map.ways.bodies.iter().flat_map(|body| body.ends.iter());
        let called: HashSet<usize> = called.copied().collect();
        let free = map.uncalled_from(starts.iter().map(|(start, _)| *start));
        let label_ends = sites.iter().filter(|site| site.label_end).map(|s| s.node);
        let only_called = label_ends.filter(|node| called.contains(node) && !free[*node]);
        let ended: Vec<usize> = ended.into_iter().chain(only_called).collect();
        map.cut_below(&ended);

        // The calls that run after every move.
        let (_, outside) = map.runs_from(sites, &starts, &stops);
        let behind = AfterCall::new(&map.ways, sites, &self.moves, &moved, outside);
        let mut later: Vec<(usize, usize)> = Vec::new();
        for (bodies, from) in &moved {
            for node in behind.moves(from) {
                later.extend(bodies.iter().map(|(body, _)| (node, *body)));
            }
        }
        for (node, body) in later {
            map.ways.passes.insert(node);
            if !map.ways.bodies(node).contains(&body) {
                map.call(node, body);
            }
        }
        map.cut_below(&ended);
        let (entries, returns) = map.runs_from(sites, &starts, &stops);
        map.ways.returns = returns;
        map.ways.entries = entries;
        map.ways
    }
}

/// The blocks of a program with this name.
fn nodes_of<'n>(
    named: &'n HashMap<(usize, &'n str), Vec<usize>>,
    program: usize,
    name: &'n str,
) -> &'n [usize] {
    named.get(&(program, name)).map_or(&[], Vec::as_slice)
}

/// What a block calls.
enum Call {
    /// The program that starts here.
    Program(usize),
    /// The part of its own program from here to its return.
    Local(usize, Return),
    /// Any other program than this one, or any label of it.
    Unknown(usize, Return),
    /// The blocks from the first to the second one.
    Part(usize, usize),
}

/// The [`Ways`] while they are made.
struct Map<'n> {
    ways: Ways,
    /// The jumps to a block that is not known, by the program they stay in.
    unknown: BTreeMap<(usize, Reach), Vec<usize>>,
    /// The places of the names that many blocks have.
    names: HashMap<(usize, &'n str), usize>,
}

impl<'n> Map<'n> {
    fn link(&mut self, from: usize, to: usize, kin: Kin, sure: bool) {
        let ways = self.ways.before.entry(to).or_default();
        if ways
            .iter()
            .rev()
            .take(8)
            .any(|w| w.node == from && w.kin == kin)
        {
            return;
        }
        ways.push(Way {
            node: from,
            kin,
            sure,
        });
        if !matches!(kin, Kin::Through(_)) {
            self.ways.next.entry(from).or_default().push((to, kin));
        }
    }

    /// The blocks a run from one of the blocks `from` comes to while no program and no label that it
    /// calls runs.
    fn uncalled_from(&self, from: impl Iterator<Item = usize>) -> Vec<bool> {
        let ways = &self.ways;
        let mut through: HashMap<usize, Vec<usize>> = HashMap::new();
        for (target, before) in &ways.before {
            for way in before {
                if matches!(way.kin, Kin::Through(_)) {
                    through.entry(way.node).or_default().push(*target);
                }
            }
        }
        let mut free = vec![false; ways.nodes];
        let mut open: Vec<usize> = from.collect();
        while let Some(node) = open.pop() {
            if std::mem::replace(&mut free[node], true) {
                continue;
            }
            if ways.written.get(node + 1) == Some(&Written::Sure) {
                open.push(node + 1);
            }
            let next = ways.next.get(&node).into_iter().flatten();
            open.extend(next.filter(|(_, kin)| *kin == Kin::Step).map(|(to, _)| *to));
            open.extend(through.get(&node).into_iter().flatten());
        }
        free
    }

    fn cut_below(&mut self, ended: &[usize]) {
        for node in ended {
            let below = node + 1;
            if self.ways.written[below] != Written::No {
                let reached = self.ways.before.contains_key(&below);
                self.ways.written[below] = if reached { Written::No } else { Written::Open };
            }
        }
    }

    fn step(&mut self, from: usize, to: usize) {
        self.link(from, to, Kin::Step, false);
    }

    /// A new place no block stands at.
    fn place(&mut self) -> usize {
        self.ways.nodes += 1;
        self.ways.nodes - 1
    }

    /// The block jumps to the blocks with a name of its program.
    fn jump(&mut self, node: usize, name: (usize, &'n str), targets: &[usize]) {
        /// From here on the jumps to the name share one place.
        const MANY: usize = 8;
        if targets.len() < MANY {
            for target in targets {
                self.step(node, *target);
            }
            return;
        }
        let hub = match self.names.get(&name) {
            Some(hub) => *hub,
            None => {
                let hub = self.place();
                self.ways.named.insert(hub);
                self.names.insert(name, hub);
                for target in targets {
                    self.step(hub, *target);
                }
                hub
            }
        };
        self.step(node, hub);
    }

    /// The programs or the parts a block calls that does not say which one, as one program: a
    /// place that calls each of them, and the place behind it.
    fn any_of(&mut self, bodies: &[usize]) -> usize {
        let (start, end) = (self.place(), self.place());
        for body in bodies {
            self.ways.callers.entry(*body).or_default().push(start);
            let first = self.ways.bodies[*body].start;
            self.link(start, first, Kin::Call, false);
        }
        self.ways.calls.insert(start, bodies.to_vec());
        self.step(start, end);
        self.body(start, vec![end])
    }

    fn call(&mut self, node: usize, body: usize) {
        let start = self.ways.bodies[body].start;
        self.ways.calls.entry(node).or_default().push(body);
        self.ways.callers.entry(body).or_default().push(node);
        self.link(node, start, Kin::Call, false);
    }

    fn body(&mut self, start: usize, ends: Vec<usize>) -> usize {
        self.ways.bodies.push(Body {
            start,
            ends: ends.into(),
        });
        self.ways.bodies.len() - 1
    }

    /// The body a program or a part has for every block that calls it.
    fn body_of(&mut self, found: &Found) -> usize {
        if let Some(body) = found.body.get() {
            return body;
        }
        self.ways.bodies.push(found.as_body());
        let body = self.ways.bodies.len() - 1;
        found.body.set(Some(body));
        body
    }

    /// The block jumps somewhere into the program.
    fn anywhere(&mut self, node: usize, program: usize, reach: Reach) {
        self.unknown.entry((program, reach)).or_default().push(node);
    }

    /// The first blocks of the programs that nothing in this text calls, and the blocks where they
    /// come back to a program of another text.
    fn runs_from(
        &self,
        sites: &[Site],
        starts: &[(usize, String)],
        stops: &dyn Fn(usize) -> bool,
    ) -> (Vec<usize>, Vec<usize>) {
        let uncalled = |start: &usize| {
            let mut ways = self.ways.again(*start);
            *start == 0 || !ways.any(|way| way.kin == Kin::Call)
        };
        let entries: Vec<usize> = starts.iter().map(|(s, _)| *s).filter(uncalled).collect();
        let outside = |node: &usize| {
            let program = starts.partition_point(|(start, _)| start <= node) - 1;
            entries.binary_search(&starts[program].0).is_ok()
        };
        let comes_back = sites.iter().filter(|site| site.end && !site.ends_all);
        let below = starts.iter().skip(1).map(|(start, _)| *start);
        let lasts = below
            .chain([self.ways.count])
            .filter_map(|below| below.checked_sub(1));
        let returns = comes_back.map(|site| site.node);
        let returns = returns.chain(lasts.filter(|node| !stops(*node)));
        let free = self.uncalled_from(entries.iter().copied());
        // A part of the program that is only called comes back to its call.
        let returns = returns.filter(|node| outside(node) && free[*node]);
        let returns = returns.collect();
        (entries, returns)
    }

    /// Links the jumps without a known target to the blocks they can go to, through one place.
    fn unknown_jumps(
        &mut self,
        sites: &[Site],
        place: &dyn Fn(usize) -> usize,
        place_range: &dyn Fn(usize) -> std::ops::Range<usize>,
    ) {
        for ((program, reach), from) in std::mem::take(&mut self.unknown) {
            let hub = self.place();
            let names = |site: &&Site| {
                place(site.node) == program
                    && site
                        .names
                        .iter()
                        .any(|name| reach != Reach::Label || name.starts_with("LBL "))
            };
            let blocks = place_range(program);
            let mut named = sites.iter().filter(names).map(|site| site.node).peekable();
            if reach == Reach::Missing || named.peek().is_none() {
                // Nobody knows where the block stands.
                for node in blocks {
                    self.step(hub, node);
                }
            } else {
                for node in named {
                    self.step(hub, node);
                }
            }
            for node in from {
                self.step(node, hub);
            }
        }
    }
}

/// Finds the blocks a call after every move runs its program at.
struct AfterCall<'m> {
    ways: &'m Ways,
    sites: &'m [Site],
    moves: &'m [bool],
    /// The programs that come back at a block, and where a return to a block of its own leads.
    ends: HashMap<usize, Vec<usize>>,
    onto: HashMap<usize, Vec<usize>>,
    /// The blocks that come back to a program of another text.
    outside: HashSet<usize>,
    /// The programs a call after every move runs, by the block that begins it.
    inner: HashMap<usize, Vec<usize>>,
}

/// A place on the way from the block that begins such a call.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Behind {
    node: usize,
    /// How many more of these calls were begun since.
    depth: usize,
    /// The way came here through a call, whose return leads back to where it went on.
    called: bool,
}

impl<'m> AfterCall<'m> {
    fn new(
        ways: &'m Ways,
        sites: &'m [Site],
        moves: &'m [bool],
        moved: &BTreeMap<Vec<(usize, usize)>, Vec<usize>>,
        outside: Vec<usize>,
    ) -> AfterCall<'m> {
        let mut out = AfterCall {
            ways,
            sites,
            moves,
            ends: HashMap::new(),
            onto: HashMap::new(),
            outside: outside.into_iter().collect(),
            inner: HashMap::new(),
        };
        if moved.is_empty() {
            return out;
        }
        for (body, one) in ways.bodies.iter().enumerate() {
            for end in one.ends.iter() {
                out.ends.entry(*end).or_default().push(body);
            }
        }
        for (target, before) in &ways.before {
            for way in before {
                if let Kin::Through(body) = way.kin {
                    out.onto.entry(body).or_default().push(*target);
                }
            }
        }
        for (bodies, from) in moved {
            for node in from {
                let starts = bodies.iter().map(|(_, start)| *start);
                out.inner.entry(*node).or_default().extend(starts);
            }
        }
        out
    }

    /// The blocks that may be followed by `at`.
    fn next(&self, at: Behind, open: &mut Vec<Behind>) {
        let written = self.ways.written.get(at.node + 1);
        if written.is_some_and(|w| *w != Written::No) {
            open.push(Behind {
                node: at.node + 1,
                ..at
            });
        }
        for (node, kin) in self.ways.next.get(&at.node).into_iter().flatten() {
            open.push(Behind {
                node: *node,
                called: at.called || *kin == Kin::Call,
                ..at
            });
        }
    }

    /// Whether the block calls a program this text does not have.
    fn leaves(&self, site: &Site) -> bool {
        let program = |go: &Go| {
            matches!(
                go,
                Go::Program { .. } | Go::Part(..) | Go::Unknown(Reach::Program)
            )
        };
        self.ways.open(site.node) && site.after_moves.is_none() && site.goes.iter().any(program)
    }

    /// The blocks that move an axis, or may do so in another text, while a call is in force that
    /// one of the blocks `from` began. A call begun in a subprogram goes on behind the return:
    /// `MCALL` works across the program levels (840D sl NC programming, SW 4.94, p. 528). For `G66`
    /// and `MODIN` the manuals want the end of the call in the program that begins it (0i-F Plus,
    /// B-64694EN, p. 484; OSP-P200M, MG33-018-R11, p. 190) and do not say what holds without one.
    fn moves(&self, from: &[usize]) -> Vec<usize> {
        /// How deep such calls nest: Okuma `MODIN` in `MODIN`.
        const DEPTH: usize = 8;
        let ways = self.ways;
        let mut out: Vec<usize> = Vec::new();
        let mut seen: HashSet<Behind> = HashSet::new();
        let mut open: Vec<Behind> = Vec::new();
        for node in from {
            let start = Behind {
                node: *node,
                depth: 0,
                called: false,
            };
            self.next(start, &mut open);
            self.back(start, &mut open, &mut out);
        }
        while let Some(at) = open.pop() {
            if !seen.insert(at) {
                continue;
            }
            let Behind { node, depth, .. } = at;
            if node >= ways.count {
                if ways.is_place(node) {
                    self.next(at, &mut open);
                    self.back(at, &mut open, &mut out);
                }
                continue;
            }
            let site = self.sites.binary_search_by_key(&node, |site| site.node);
            let site = site.ok().map(|at| &self.sites[at]);
            let depth = match site.and_then(|site| site.after_moves) {
                Some(AfterMoves::On(true)) => continue,
                Some(AfterMoves::On(false)) => {
                    // The moves of the program it calls run the one begun before it (0i-F Plus,
                    // B-64694EN, p. 483).
                    let inner = self.inner.get(&node).into_iter().flatten();
                    open.extend(inner.map(|start| Behind {
                        node: *start,
                        depth: 0,
                        called: true,
                    }));
                    (depth + 1).min(DEPTH)
                }
                Some(AfterMoves::Off) if depth == 0 => {
                    if !site.is_some_and(|site| site.optional) {
                        continue;
                    }
                    depth
                }
                Some(AfterMoves::Off) => depth - 1,
                None => depth,
            };
            if self.moves[node] || site.is_some_and(|site| self.leaves(site)) {
                out.push(node);
            }
            let at = Behind { depth, ..at };
            self.next(at, &mut open);
            self.back(at, &mut open, &mut out);
        }
        out.sort_unstable();
        out.dedup();
        out
    }

    /// Goes on behind the calls of a program that ends at the block.
    fn back(&self, at: Behind, open: &mut Vec<Behind>, out: &mut Vec<usize>) {
        if at.called {
            return;
        }
        if self.outside.contains(&at.node) {
            // The moves that follow stand in the program that called this one.
            out.push(at.node);
        }
        for body in self.ends.get(&at.node).into_iter().flatten() {
            for caller in self.ways.callers.get(body).into_iter().flatten() {
                self.next(
                    Behind {
                        node: *caller,
                        ..at
                    },
                    open,
                );
            }
            for node in self.onto.get(body).into_iter().flatten() {
                open.push(Behind { node: *node, ..at });
            }
        }
    }
}

/// The returns of one program or part.
struct Found {
    start: usize,
    ends: Rc<[usize]>,
    body: std::cell::Cell<Option<usize>>,
}

impl Found {
    fn as_body(&self) -> Body {
        Body {
            start: self.start,
            ends: Rc::clone(&self.ends),
        }
    }
}

/// Finds where the called programs come back.
struct Returns<'s> {
    sites: &'s [Site],
    range: &'s dyn Fn(usize) -> std::ops::Range<usize>,
    place: &'s dyn Fn(usize) -> usize,
    known: HashMap<(usize, Return), Rc<Found>>,
    steps: usize,
}

impl Returns<'_> {
    /// The first end written below `start`, or the last block of the program.
    fn first(&self, start: usize, kind: Return) -> usize {
        let inside = (self.range)((self.place)(start));
        let from = self.sites.partition_point(|site| site.node < start);
        let below = self.sites[from..].iter();
        let mut below = below.take_while(|site| inside.contains(&site.node));
        let end = below.find(|site| match kind {
            Return::Label => site.label_end,
            Return::Program => site.end,
        });
        end.map_or(inside.end - 1, |site| site.node)
    }

    fn of(&mut self, ways: &Ways, start: usize, kind: Return) -> Rc<Found> {
        if let Some(found) = self.known.get(&(start, kind)) {
            return Rc::clone(found);
        }
        let inside = (self.range)((self.place)(start));
        let last = inside.end - 1;
        let mut ends: Vec<usize> = Vec::new();
        let mut region: HashSet<usize> = HashSet::new();
        let mut open = vec![start];
        while let Some(node) = open.pop() {
            if ways.is_place(node) {
                let next = ways.next.get(&node).into_iter().flatten();
                open.extend(next.map(|(to, _)| *to));
                continue;
            }
            if !inside.contains(&node) || !region.insert(node) {
                continue;
            }
            self.steps += 1;
            if self.steps > RETURN_STEPS {
                break;
            }
            let site = self.sites.binary_search_by_key(&node, |site| site.node);
            let site = site.ok().map(|at| &self.sites[at]);
            let is_end = |site: &&Site| match kind {
                Return::Label => site.label_end,
                Return::Program => site.end,
            };
            if let Some(site) = site.filter(is_end) {
                // `M99 P100` comes back to another block than the one behind the call.
                let elsewhere = |go: &Go| matches!(go, Go::Back(_) | Go::Unknown(Reach::Caller));
                if !site.goes.iter().any(elsewhere) {
                    ends.push(node);
                }
                if !site.optional {
                    continue;
                }
            }
            let stops = site.is_some_and(|site| (site.end || site.jumps) && !site.optional);
            if node == last && !stops {
                ends.push(node);
            }
            if !stops && ways.written[node + 1] != Written::No {
                open.push(node + 1);
            }
            let next = ways.next.get(&node).into_iter().flatten();
            open.extend(next.filter(|(_, kin)| *kin == Kin::Step).map(|(to, _)| *to));
        }
        if self.steps > RETURN_STEPS {
            // Every return of the program.
            let all = self.sites.iter().filter(|site| inside.contains(&site.node));
            let all = all.filter(|site| site.end || site.label_end);
            ends = all.map(|site| site.node).chain([last]).collect();
        }
        ends.sort_unstable();
        ends.dedup();
        let found = Rc::new(Found {
            start,
            ends: ends.into(),
            body: std::cell::Cell::new(None),
        });
        self.known.insert((start, kind), Rc::clone(&found));
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::{self, BlockReader};
    use crate::modal::FeedModeTracker;

    /// A computed call may run every program of the text. The calls of one program share a place for
    /// that, and beyond [`ANY_WAYS`] all calls of the text do. The ways are counted, not timed: with
    /// ways of its own for every call the text below has 400 x 400 more in the first program alone.
    #[test]
    fn computed_calls_share_the_ways_to_the_programs() {
        let read = |path: &str| {
            let root = concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../../tests/fixtures/resolved/"
            );
            let text = std::fs::read_to_string(format!("{root}{path}")).expect("a fixture");
            Json::parse(&text).expect("JSON")
        };
        let cp = lex::compile_profile(&read("profiles/fanuc-gcode.json")).expect("a profile");
        let codes = read("codes/fanuc.json");
        let count = |lines: &[String]| -> usize {
            let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
            let mut tracker = FeedModeTracker::new(codes.get("codes").items());
            let entries = Rc::clone(tracker.entries());
            let mut reader = WaysReader::new(&cp);
            let mut blocks = BlockReader::new(&cp, None);
            let mut walk = blocks.blocks(&lines, 0);
            while let Some(mut block) = walk.next_block() {
                for line in block.iter_mut() {
                    block::read_line(&mut tracker, line, false, false);
                }
                reader.add(&block, &entries, false);
            }
            let ways = reader.finish(false);
            assert_eq!(ways.end(), lines.len());
            ways.before.values().map(Vec::len).sum()
        };
        let programs = |many: usize, body: &str| -> Vec<String> {
            let one = |at: usize| [format!("O{}", at + 2), body.to_string(), "M99".to_string()];
            (0..many).flat_map(one).collect()
        };
        let call = || "M98 P#1".to_string();
        let mut lines = vec!["O1".to_string()];
        lines.extend((0..400).map(|_| call()));
        lines.push("M30".to_string());
        lines.extend(programs(400, "X10."));
        let ways = count(&lines);
        assert!((800..10 * 400).contains(&ways), "{ways} ways");
        // Every program has a call: a place each, until there are too many ways.
        assert_eq!(ANY_WAYS, 100_000);
        let ways = count(&programs(1_000, &call()));
        assert!((1_000..3 * ANY_WAYS).contains(&ways), "{ways} ways");
    }
}
