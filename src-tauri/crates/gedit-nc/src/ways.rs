//! The ways a program can run: the order of its blocks as they are written, and every jump, loop
//! and subprogram call that leaves this order.
//!
//! A command that has to know which value is in force at a block asks here for the blocks that can
//! run before it ([`Ways::before`]). The written order always counts as a way, also behind a jump
//! or a program end: a block too many before another one leaves a value as written that could have
//! been changed, a block too few changes a value that must stay.
//!
//! Followed are the jumps the code database knows (`flow`), the block numbers and labels a
//! profile's `numbering` names, loops, `IF` / `ELSE` / `ENDIF`, and calls of a label or of a
//! program that stands in the same file. A jump whose target the text does not say is in
//! [`Ways::unknown`]. A program of another file is not read.

use std::collections::HashMap;

use crate::block::BlockLine;
use crate::json::Json;
use crate::lex::{self, CompiledProfile, Kind, Token};
use crate::re::{Flags, Regex};
use crate::run;
use crate::walker::unicode_spaces;

/// How much of a jump a finding quotes.
const QUOTE_LENGTH: usize = 40;

/// A block that can run directly before another one.
#[derive(Clone, Copy, Debug)]
pub struct Way {
    pub node: usize,
    /// The other block runs after the programs this block calls have come back.
    pub after: bool,
    /// The block calls the program that starts at the other one.
    pub call: bool,
}

/// A called program: its first block, and the blocks it comes back from.
#[derive(Clone, Debug)]
pub struct Body {
    pub start: usize,
    pub ends: Vec<usize>,
}

/// A jump or a call whose target the text does not say.
#[derive(Clone, Debug)]
pub struct Unknown {
    pub node: usize,
    pub text: String,
    /// The blocks it may go to: those of its program for a jump, all for a call.
    pub reach: std::ops::Range<usize>,
}

/// The ways of a program, block by block (counted from 0).
#[derive(Debug, Default)]
pub struct Ways {
    extra: HashMap<usize, Vec<Way>>,
    calls: HashMap<usize, Vec<Body>>,
    /// The first block of every program of the text.
    pub programs: Vec<usize>,
    pub unknown: Vec<Unknown>,
}

impl Ways {
    /// The blocks that can run directly before `node`.
    pub fn before(&self, node: usize) -> Vec<Way> {
        let mut out: Vec<Way> = self.extra.get(&node).cloned().unwrap_or_default();
        if let Some(above) = node.checked_sub(1) {
            out.push(Way {
                node: above,
                after: true,
                call: false,
            });
        }
        out
    }

    /// The program parts of the turrets start at the blocks `starts` (`program.partStart`). What
    /// stands above the first one counts for each of them, so a part also follows that text and
    /// every part before it. The written order stays a way.
    pub fn add_parts(&mut self, starts: &[usize]) {
        for (place, start) in starts.iter().enumerate().skip(1) {
            for end in starts[..place].iter().filter_map(|at| at.checked_sub(1)) {
                self.extra.entry(*start).or_default().push(Way {
                    node: end,
                    after: true,
                    call: false,
                });
            }
        }
    }

    /// The programs the block calls that stand in this text.
    pub fn calls(&self, node: usize) -> &[Body] {
        self.calls.get(&node).map_or(&[], Vec::as_slice)
    }
}

/// Where a block goes besides the next one.
#[derive(Clone, Debug)]
enum Go {
    /// A jump to a label or a block number of the same program.
    To(String),
    /// The return of a called program to a block of its caller (`M99 P100`).
    Back(String),
    /// A call of a label or a block number of the same program.
    Local(String),
    /// A call of a program under one of these names, at a block number of it or at its start.
    Program(Vec<String>, Option<String>),
    /// A repeat of a part of the program, from its label to an end label where there is one.
    Repeat(String, Option<String>),
    /// A jump or a call that does not say where to.
    Unknown(Reach),
}

/// How far a jump or a call without a known target can go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reach {
    /// To a block of its own program.
    Own,
    /// To a block of the program that called this one.
    Caller,
    /// To another program.
    Program,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Nest {
    Open,
    Close,
    If,
    Else,
    EndIf,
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
    /// The end of a program part with a label (`LBL 0`, `G98 L0`).
    label_end: bool,
    text: String,
}

/// A rule of `numbering.calls`: a word that names a program by its number.
struct CallRule {
    trigger: Regex,
    address: String,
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

/// Reads the blocks of a program in order, then makes its [`Ways`].
pub struct WaysReader<'c> {
    cp: &'c CompiledProfile,
    calls: Vec<CallRule>,
    locals: Vec<LocalRule>,
    names: bool,
    iso: bool,
    sites: Vec<Site>,
    /// The first block of every program and its name.
    programs: Vec<(usize, String)>,
    count: usize,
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

fn label_name(text: &str) -> String {
    upper(lex::py_strip(lex::py_strip(text).trim_end_matches(':')))
}

/// The name of a program as calls and headers are compared: digits without leading zeros.
fn program_name(text: &str) -> String {
    let text = upper(unquoted(text));
    digits(&text).map(str::to_string).unwrap_or(text)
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
            None | Some("M" | "L" | "D" | "P" | "O" | "H" | "T") => false,
            Some("G") => value(token).parse::<f64>().is_ok_and(|code| code < 60.0),
            Some(_) => true,
        },
        _ => false,
    })
}

impl<'c> WaysReader<'c> {
    pub fn new(cp: &'c CompiledProfile) -> WaysReader<'c> {
        let numbering = cp.profile.get("numbering");
        let compiled = |rule: &Json| {
            let flags = Flags {
                ignore_case: false,
                ecma: false,
            };
            Regex::new(&unicode_spaces(rule.get("trigger").as_str()?), flags).ok()
        };
        let text = |rule: &Json, key: &str| rule.get(key).as_str().map(upper);
        let calls = numbering.get("calls").items().iter();
        let calls = calls
            // A program of another device is not in this file, and nobody knows when an interrupt
            // program runs.
            .filter(|rule| !rule.get("external").is_true() && !rule.get("interrupt").is_true())
            .filter_map(|rule| {
                Some(CallRule {
                    trigger: compiled(rule)?,
                    address: text(rule, "address")?,
                    local: text(rule, "localAddress"),
                    most: rule.get("maxDigits").as_int().map(|most| most as usize),
                })
            })
            .collect();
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
                        trigger: compiled(rule).filter(|_| single)?,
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
            locals,
            names: cp.profile.get("syntax").get("calls").is_true(),
            iso: run::positions_unread(&cp.profile),
            sites: Vec::new(),
            programs: Vec::new(),
            count: 0,
        }
    }

    /// Takes the next block, read ([`crate::block::read_line`]) with its code entries.
    pub fn add(&mut self, block: &[BlockLine]) {
        let node = self.count;
        self.count += 1;
        let mut site = Site {
            node,
            ..Site::default()
        };
        for line in block {
            self.line(line, &mut site);
        }
        let found = !site.names.is_empty()
            || !site.goes.is_empty()
            || site.nest.is_some()
            || site.end
            || site.label_end;
        if found {
            self.sites.push(site);
        }
    }

    fn line(&mut self, line: &BlockLine, site: &mut Site) {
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
        let chars: Vec<char> = line.text.chars().collect();
        let masked = upper(&lex::mask_chars(&chars, self.cp));
        let text: Vec<char> = masked.chars().collect();
        if let Some(name) = self.program_start(&text) {
            self.programs.push((site.node, name));
        }
        site.end = site.end
            || self
                .cp
                .patterns
                .outline
                .iter()
                .any(|(kind, end)| kind.as_str() == Some("end") && end.search(&text).is_some());
        self.labels(tokens, site);
        let goes = site.goes.len();
        self.flow(line, tokens, &text, site);
        self.program_calls(tokens, &text, site);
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
                    let mut labels = tokens.iter().skip(1).filter_map(|token| {
                        let named = matches!(token.kind, Kind::Label | Kind::Unknown);
                        named.then(|| label_name(&token.text))
                    });
                    match labels.next() {
                        Some(from) => site.goes.push(Go::Repeat(from, labels.next())),
                        None => nest = Some(Nest::Open),
                    }
                }
                _ => {}
            }
        }
        let keyword = |name: &str| {
            let found = |t: &&Token| t.kind == Kind::Keyword && address(t) == name;
            tokens.iter().position(found)
        };
        if self.names && tokens.iter().any(|token| address(token) == "GOTOS") {
            site.goes.push(Go::Program(vec!["\u{0}".to_string()], None));
        }
        let mut jumped = false;
        if jumps && keyword("FN").is_some() {
            // `FN 9: IF +Q1 EQU +Q3 GOTO LBL 5`
            let target = keyword("LBL").and_then(|at| label_of(tokens.get(at + 1)));
            site.goes
                .push(target.map_or(Go::Unknown(Reach::Own), Go::To));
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
                    .push(target.map_or(Go::Unknown(Reach::Own), Go::To));
            }
        }
        for rule in &self.locals {
            if rule.trigger.search(text).is_none() {
                continue;
            }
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
        // `IF R1==1 GOTOF MARK1` opens nothing.
        site.nest = nest
            .filter(|nest| !(jumped && *nest == Nest::If))
            .or(site.nest);
    }

    /// The programs and program parts a line calls.
    fn program_calls(&self, tokens: &[&Token], text: &[char], site: &mut Site) {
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
                        site.goes.push(Go::Program(names, at));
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
                            site.goes.push(Go::Program(vec![program_name(&name)], at));
                        }
                    }
                }
            }
        }
        let first = tokens[0];
        let next = tokens.get(1);
        if first.kind == Kind::Keyword {
            match address(first).as_str() {
                "CALL LBL" => {
                    site.goes
                        .push(label_of(next).map_or(Go::Unknown(Reach::Own), Go::Local));
                }
                "CALL PGM" | "SEL PGM" => {
                    if let Some(next) = next {
                        // `TNC:\WORK\TAP.H`: the name without its folder and its type.
                        let file = unquoted(&next.text);
                        let file = file.rsplit(['\\', '/', ':']).next().unwrap_or(file);
                        let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
                        site.goes.push(Go::Program(vec![program_name(stem)], None));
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
                    .push(named.map_or(Go::Unknown(Reach::Own), Go::Local));
            } else if let Some(at) = text.iter().position(|c| *c == '%') {
                let line: String = text[at + 1..].iter().collect();
                let name = line.trim_start_matches(":PGM").trim_start_matches(':');
                let name = lex::py_strip(name)
                    .split([' ', '*', ';'])
                    .next()
                    .unwrap_or("");
                site.goes.push(Go::Program(vec![program_name(name)], None));
            }
            return;
        }
        for (at, token) in tokens.iter().enumerate() {
            let name = match token.kind {
                // Okuma `CALL O100`, `MODIN OTAP`.
                Kind::ProgramMarker if at > 0 => {
                    let written = upper(&token.text);
                    program_name(written.strip_prefix('O').unwrap_or(&written))
                }
                Kind::Call if self.names => address(token),
                Kind::Word if self.names && address(token) == "L" => upper(&token.text),
                Kind::Unknown | Kind::String if self.names && at > 0 => {
                    if address(tokens[at - 1]) == "PROC" {
                        continue;
                    }
                    program_name(&token.text)
                }
                _ => continue,
            };
            site.goes.push(Go::Program(vec![name], None));
        }
    }

    /// The ways of the program that was read.
    pub fn finish(self) -> Ways {
        let count = self.count;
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
        let mut named: HashMap<(usize, &str), Vec<usize>> = HashMap::new();
        for site in &self.sites {
            for name in &site.names {
                let nodes = named.entry((place(site.node), name)).or_default();
                if nodes.last() != Some(&site.node) {
                    nodes.push(site.node);
                }
            }
        }
        let ends: Vec<usize> = self
            .sites
            .iter()
            .filter(|s| s.end)
            .map(|s| s.node)
            .collect();
        let label_ends: Vec<usize> = self
            .sites
            .iter()
            .filter(|site| site.label_end)
            .map(|site| site.node)
            .collect();
        // The first of the blocks `found` from `start` on, inside the program.
        let first_from = |found: &[usize], start: usize| {
            let node = *found.get(found.partition_point(|node| *node < start))?;
            range(place(start)).contains(&node).then_some(node)
        };

        let mut ways = Ways {
            programs: starts.iter().map(|(node, _)| *node).collect(),
            ..Ways::default()
        };
        let mut callers: HashMap<usize, Vec<usize>> = HashMap::new();
        let mut back: Vec<(usize, &str)> = Vec::new();
        for site in &self.sites {
            let node = site.node;
            let program = place(node);
            let own = |name: &str| named.get(&(program, name)).cloned().unwrap_or_default();
            let mut go = |target: usize, call: bool| {
                ways.extra.entry(target).or_default().push(Way {
                    node,
                    after: !call,
                    call,
                });
            };
            let unknown = |reach: Reach| Unknown {
                node,
                text: site.text.clone(),
                reach: match reach {
                    Reach::Own => range(program),
                    Reach::Caller | Reach::Program => 0..count,
                },
            };
            for what in &site.goes {
                match what {
                    Go::To(name) => {
                        let targets = own(name);
                        if targets.is_empty() {
                            ways.unknown.push(unknown(Reach::Own));
                        }
                        for target in targets {
                            go(target, false);
                        }
                    }
                    Go::Back(name) => back.push((node, name)),
                    Go::Local(name) => {
                        let targets = own(name);
                        if targets.is_empty() {
                            ways.unknown.push(unknown(Reach::Own));
                        }
                        let ends = if name.starts_with("LBL ") {
                            &label_ends
                        } else {
                            &ends
                        };
                        for start in targets {
                            go(start, true);
                            // A label called again from below repeats the lines between.
                            let end = first_from(ends, start);
                            if let Some(end) = end.filter(|end| !(start..=*end).contains(&node)) {
                                ways.calls.entry(node).or_default().push(Body {
                                    start,
                                    ends: vec![end],
                                });
                            }
                        }
                    }
                    Go::Repeat(from, to) => {
                        for start in own(from) {
                            go(start, true);
                            let to = to.as_deref().unwrap_or("ENDLABEL");
                            let end = own(to).into_iter().find(|end| *end >= start);
                            if let Some(end) = end {
                                ways.calls.entry(node).or_default().push(Body {
                                    start,
                                    ends: vec![end],
                                });
                            }
                        }
                    }
                    Go::Program(names, at) => {
                        if names[0] == "\u{0}" {
                            go(starts[program].0, false); // `GOTOS`: the start of the program.
                            continue;
                        }
                        for (called, (start, name)) in starts.iter().enumerate() {
                            if name.is_empty() || !names.contains(name) {
                                continue;
                            }
                            let start = match at {
                                None => Some(*start),
                                Some(at) => named
                                    .get(&(called, at.as_str()))
                                    .and_then(|nodes| nodes.first().copied()),
                            };
                            let Some(start) = start else { continue };
                            go(start, true);
                            callers.entry(called).or_default().push(node);
                            let inside = range(called);
                            let mut out: Vec<usize> = ends
                                .iter()
                                .copied()
                                .filter(|end| *end >= start && inside.contains(end))
                                .collect();
                            if out.is_empty() {
                                out.push(inside.end - 1);
                            }
                            ways.calls
                                .entry(node)
                                .or_default()
                                .push(Body { start, ends: out });
                        }
                    }
                    // `M98 P#5` in a file with one program: a program of another file.
                    Go::Unknown(Reach::Program) if starts.len() < 2 => {}
                    Go::Unknown(reach) => ways.unknown.push(unknown(*reach)),
                }
            }
        }
        for (node, name) in back {
            // `M99 P100` comes back to block 100 of the caller; in a main program it jumps there.
            let program = place(node);
            let from = callers.get(&program).cloned().unwrap_or_default();
            let into = |node: usize| place(node);
            for caller in &from {
                for target in named.get(&(into(*caller), name)).into_iter().flatten() {
                    ways.extra.entry(*target).or_default().push(Way {
                        node: *caller,
                        after: true,
                        call: false,
                    });
                }
            }
            if from.is_empty() {
                for target in named.get(&(program, name)).into_iter().flatten() {
                    ways.extra.entry(*target).or_default().push(Way {
                        node,
                        after: true,
                        call: false,
                    });
                }
            }
        }
        // Loops and branches: from the end of a loop to its start, and past what may not run.
        let mut open: Vec<(usize, Nest)> = Vec::new();
        for site in &self.sites {
            let node = site.node;
            let mut link = |to: usize, from: usize| {
                ways.extra.entry(to).or_default().push(Way {
                    node: from,
                    after: true,
                    call: false,
                });
            };
            match site.nest {
                Some(nest @ (Nest::Open | Nest::If)) => open.push((node, nest)),
                Some(Nest::Else) => {
                    if let Some((from, _)) = open.pop() {
                        link(node, from);
                    }
                    open.push((node, Nest::Else));
                }
                Some(Nest::EndIf) => {
                    if let Some((from, _)) = open.pop() {
                        link(node, from);
                    }
                }
                Some(Nest::Close) => {
                    if let Some((from, _)) = open.pop() {
                        link(from, node);
                        link(node, from);
                    }
                }
                None => {}
            }
        }
        ways
    }
}
