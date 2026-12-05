//! Regular expressions with the semantics of Python's `re`, for the subset the profiles use.
//!
//! Profile patterns live in the common subset of ECMAScript and Python `re` (plan AD-11), and
//! the Python scripts compile them with `re.ASCII` (plus `re.IGNORECASE` unless the profile
//! is case sensitive) after `to_py_regex` rewrote `\s`, `\S` and `.` to what ECMAScript
//! means by them. This module is that compiled pattern: a backtracking matcher, as `re` is,
//! so the leftmost match, greedy and lazy repeats and the order of alternatives all come
//! out the same.
//!
//! What it reads: literals, `.`, classes with ranges and `\d \w \s` (and their negations),
//! `^ $ \A \Z \b \B`, groups (capturing, `(?:…)`, named `(?<name>…)` and `(?P<name>…)`),
//! lookahead `(?=…)` `(?!…)`, lookbehind of a fixed width `(?<=…)` `(?<!…)`, the repeats
//! `* + ? {m} {m,} {m,n}` and their lazy forms, alternation, and the back references `\1`
//! to `\9`. Anything else is an error at compile time, never a silent misreading.
//!
//! Text is a slice of `char`, and every position is an index into it: the offsets are the
//! ones Python reports (code points), not bytes.

use std::fmt;

/// How a pattern is compiled.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Flags {
    /// `re.IGNORECASE` under `re.ASCII`: only the ASCII letters fold.
    pub ignore_case: bool,
    /// The pattern is a profile pattern (`to_py_regex`): `\s` and `\S` mean ECMAScript's
    /// white space, and `.` stops at `\r`, U+2028 and U+2029 as well as at `\n`. Without it
    /// `\s` is `[ \t\n\r\f\v]` and `.` stops at `\n` only (`re.ASCII`).
    pub ecma: bool,
}

/// A pattern that does not compile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error(pub String);

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

fn err<T>(message: impl Into<String>) -> Result<T, Error> {
    Err(Error(message.into()))
}

// ---------------------------------------------------------------------------
// The syntax tree
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
enum ClassItem {
    Range(char, char),
    Digit(bool),
    Word(bool),
    Space(bool),
}

#[derive(Clone, Debug)]
struct Class {
    negated: bool,
    items: Vec<ClassItem>,
}

#[derive(Clone, Debug)]
enum Node {
    Empty,
    Char(char),
    Any,
    Set(Class),
    Start,
    End,
    EndAbsolute,
    WordBoundary(bool),
    Group(Box<Node>, Option<usize>),
    Concat(Vec<Node>),
    Alt(Vec<Node>),
    Repeat {
        node: Box<Node>,
        min: u32,
        max: Option<u32>,
        greedy: bool,
    },
    Look {
        node: Box<Node>,
        ahead: bool,
        negated: bool,
    },
    Backref(usize),
}

/// The largest count a `{m,n}` may carry (Python allows more; no profile comes near it).
const MAX_REPEAT: u32 = 1000;
/// The largest compiled program: a guard against `(a{1000}){1000}`.
const MAX_PROGRAM: usize = 200_000;

struct Parser<'a> {
    src: &'a [char],
    at: usize,
    groups: usize,
    names: Vec<(String, usize)>,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<char> {
        self.src.get(self.at).copied()
    }

    fn peek_at(&self, offset: usize) -> Option<char> {
        self.src.get(self.at + offset).copied()
    }

    fn eat(&mut self, c: char) -> bool {
        if self.peek() == Some(c) {
            self.at += 1;
            true
        } else {
            false
        }
    }

    fn starts_with(&self, text: &str) -> bool {
        text.chars()
            .enumerate()
            .all(|(i, c)| self.src.get(self.at + i) == Some(&c))
    }

    fn alternation(&mut self) -> Result<Node, Error> {
        let mut branches = vec![self.concat()?];
        while self.eat('|') {
            branches.push(self.concat()?);
        }
        Ok(if branches.len() == 1 {
            branches.pop().unwrap()
        } else {
            Node::Alt(branches)
        })
    }

    fn concat(&mut self) -> Result<Node, Error> {
        let mut items: Vec<Node> = Vec::new();
        while let Some(c) = self.peek() {
            if c == '|' || c == ')' {
                break;
            }
            let atom = self.atom()?;
            items.push(self.repeat(atom)?);
        }
        Ok(match items.len() {
            0 => Node::Empty,
            1 => items.pop().unwrap(),
            _ => Node::Concat(items),
        })
    }

    /// `{m}`, `{m,}`, `{m,n}` or `{,n}` at the cursor (which stands on the `{`), as
    /// `(min, max, length)`; `None` when the braces are no repeat and stay literal text.
    fn braces(&self) -> Option<(u32, Option<u32>, usize)> {
        let mut i = self.at + 1;
        let read = |i: &mut usize| -> Option<Option<u32>> {
            let from = *i;
            let mut value: u32 = 0;
            while let Some(d) = self.src.get(*i).and_then(|c| c.to_digit(10)) {
                value = value.checked_mul(10)?.checked_add(d)?;
                *i += 1;
            }
            Some(if *i == from { None } else { Some(value) })
        };
        let low = read(&mut i)?;
        if self.src.get(i) == Some(&'}') {
            let n = low?;
            return Some((n, Some(n), i + 1 - self.at));
        }
        if self.src.get(i) != Some(&',') {
            return None;
        }
        i += 1;
        let high = read(&mut i)?;
        if self.src.get(i) != Some(&'}') {
            return None;
        }
        if low.is_none() && high.is_none() {
            return None;
        }
        Some((low.unwrap_or(0), high, i + 1 - self.at))
    }

    fn repeat(&mut self, atom: Node) -> Result<Node, Error> {
        let (min, max) = match self.peek() {
            Some('*') => {
                self.at += 1;
                (0, None)
            }
            Some('+') => {
                self.at += 1;
                (1, None)
            }
            Some('?') => {
                self.at += 1;
                (0, Some(1))
            }
            Some('{') => match self.braces() {
                Some((min, max, length)) => {
                    self.at += length;
                    (min, max)
                }
                None => return Ok(atom),
            },
            _ => return Ok(atom),
        };
        if let Some(max) = max {
            if max < min {
                return err("min repeat greater than max repeat");
            }
        }
        if min > MAX_REPEAT || max.is_some_and(|m| m > MAX_REPEAT) {
            return err("repeat count too large");
        }
        let greedy = !self.eat('?');
        if matches!(self.peek(), Some('*') | Some('+') | Some('?'))
            || (self.peek() == Some('{') && self.braces().is_some())
        {
            return err("multiple repeat");
        }
        Ok(Node::Repeat {
            node: Box::new(atom),
            min,
            max,
            greedy,
        })
    }

    fn group_name(&mut self) -> Result<String, Error> {
        let from = self.at;
        while let Some(c) = self.peek() {
            if c == '>' {
                break;
            }
            self.at += 1;
        }
        if self.peek() != Some('>') {
            return err("missing >, unterminated name");
        }
        let name: String = self.src[from..self.at].iter().collect();
        self.at += 1;
        let mut chars = name.chars();
        let valid = match chars.next() {
            Some(c) => {
                (c.is_ascii_alphabetic() || c == '_')
                    && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
            }
            None => false,
        };
        if !valid {
            return err(format!("bad character in group name '{}'", name));
        }
        if self.names.iter().any(|(known, _)| *known == name) {
            return err(format!("redefinition of group name '{}'", name));
        }
        Ok(name)
    }

    fn close(&mut self) -> Result<(), Error> {
        if self.eat(')') {
            Ok(())
        } else {
            err("missing ), unterminated subpattern")
        }
    }

    fn atom(&mut self) -> Result<Node, Error> {
        let c = self.peek().expect("atom() is called with a character left");
        match c {
            '(' => {
                self.at += 1;
                if self.starts_with("?:") {
                    self.at += 2;
                    let inner = self.alternation()?;
                    self.close()?;
                    return Ok(Node::Group(Box::new(inner), None));
                }
                for (lead, ahead, negated) in [
                    ("?=", true, false),
                    ("?!", true, true),
                    ("?<=", false, false),
                    ("?<!", false, true),
                ] {
                    if self.starts_with(lead) {
                        self.at += lead.chars().count();
                        let inner = self.alternation()?;
                        self.close()?;
                        if !ahead && width_of(&inner).is_none() {
                            return err("look-behind requires fixed-width pattern");
                        }
                        return Ok(Node::Look {
                            node: Box::new(inner),
                            ahead,
                            negated,
                        });
                    }
                }
                let named = if self.starts_with("?P<") {
                    self.at += 3;
                    true
                } else if self.starts_with("?<") {
                    self.at += 2;
                    true
                } else if self.peek() == Some('?') {
                    return err("unknown extension in a group");
                } else {
                    false
                };
                self.groups += 1;
                let index = self.groups;
                if named {
                    let name = self.group_name()?;
                    self.names.push((name, index));
                }
                let inner = self.alternation()?;
                self.close()?;
                Ok(Node::Group(Box::new(inner), Some(index)))
            }
            '[' => {
                self.at += 1;
                Ok(Node::Set(self.class()?))
            }
            '.' => {
                self.at += 1;
                Ok(Node::Any)
            }
            '^' => {
                self.at += 1;
                Ok(Node::Start)
            }
            '$' => {
                self.at += 1;
                Ok(Node::End)
            }
            '*' | '+' | '?' => err("nothing to repeat"),
            '\\' => {
                self.at += 1;
                self.escape()
            }
            _ => {
                self.at += 1;
                Ok(Node::Char(c))
            }
        }
    }

    fn hex(&mut self, digits: usize) -> Result<char, Error> {
        let mut value: u32 = 0;
        for _ in 0..digits {
            match self.peek().and_then(|c| c.to_digit(16)) {
                Some(d) => {
                    value = value * 16 + d;
                    self.at += 1;
                }
                None => return err("incomplete escape"),
            }
        }
        match char::from_u32(value) {
            Some(c) => Ok(c),
            None => err("bad escape: not a character"),
        }
    }

    /// The escape behind a backslash that names one character, in a class or outside one.
    fn char_escape(&mut self, c: char) -> Result<Option<char>, Error> {
        Ok(Some(match c {
            'n' => '\n',
            'r' => '\r',
            't' => '\t',
            'f' => '\x0c',
            'v' => '\x0b',
            'a' => '\x07',
            '0' => '\0',
            'x' => self.hex(2)?,
            'u' => self.hex(4)?,
            _ if c.is_ascii_alphanumeric() => return Ok(None),
            _ => c,
        }))
    }

    fn escape(&mut self) -> Result<Node, Error> {
        let c = match self.peek() {
            Some(c) => c,
            None => return err("bad escape (end of pattern)"),
        };
        self.at += 1;
        Ok(match c {
            'd' => Node::Set(Class {
                negated: false,
                items: vec![ClassItem::Digit(false)],
            }),
            'D' => Node::Set(Class {
                negated: false,
                items: vec![ClassItem::Digit(true)],
            }),
            'w' => Node::Set(Class {
                negated: false,
                items: vec![ClassItem::Word(false)],
            }),
            'W' => Node::Set(Class {
                negated: false,
                items: vec![ClassItem::Word(true)],
            }),
            's' => Node::Set(Class {
                negated: false,
                items: vec![ClassItem::Space(false)],
            }),
            'S' => Node::Set(Class {
                negated: false,
                items: vec![ClassItem::Space(true)],
            }),
            'b' => Node::WordBoundary(true),
            'B' => Node::WordBoundary(false),
            'A' => Node::Start,
            'Z' => Node::EndAbsolute,
            '1'..='9' => {
                let index = c.to_digit(10).unwrap() as usize;
                if index > self.groups {
                    return err(format!("invalid group reference {}", index));
                }
                Node::Backref(index)
            }
            _ => match self.char_escape(c)? {
                Some(literal) => Node::Char(literal),
                None => return err(format!("bad escape \\{}", c)),
            },
        })
    }

    /// One member of a class: a character, or a class escape.
    fn class_member(&mut self) -> Result<Result<char, ClassItem>, Error> {
        let c = self
            .peek()
            .expect("class_member() is called with a character left");
        self.at += 1;
        if c != '\\' {
            return Ok(Ok(c));
        }
        let e = match self.peek() {
            Some(e) => e,
            None => return err("bad escape (end of pattern)"),
        };
        self.at += 1;
        Ok(match e {
            'd' => Err(ClassItem::Digit(false)),
            'D' => Err(ClassItem::Digit(true)),
            'w' => Err(ClassItem::Word(false)),
            'W' => Err(ClassItem::Word(true)),
            's' => Err(ClassItem::Space(false)),
            'S' => Err(ClassItem::Space(true)),
            'b' => Ok('\x08'),
            _ => match self.char_escape(e)? {
                Some(literal) => Ok(literal),
                None => return err(format!("bad escape \\{}", e)),
            },
        })
    }

    /// The class behind a `[`. As in ECMAScript, the first `]` that is not escaped closes it.
    fn class(&mut self) -> Result<Class, Error> {
        let negated = self.eat('^');
        let mut items: Vec<ClassItem> = Vec::new();
        loop {
            match self.peek() {
                None => return err("unterminated character set"),
                Some(']') => {
                    self.at += 1;
                    break;
                }
                Some(_) => {}
            }
            let low = match self.class_member()? {
                Err(item) => {
                    items.push(item);
                    continue;
                }
                Ok(c) => c,
            };
            // A range, unless the `-` is the last member or stands in front of a class escape.
            if self.peek() == Some('-') && self.peek_at(1).is_some_and(|c| c != ']') {
                let rewind = self.at;
                self.at += 1;
                match self.class_member()? {
                    Ok(high) => {
                        if high < low {
                            return err(format!("bad character range {}-{}", low, high));
                        }
                        items.push(ClassItem::Range(low, high));
                        continue;
                    }
                    Err(_) => self.at = rewind,
                }
            }
            items.push(ClassItem::Range(low, low));
        }
        if items.is_empty() && !negated {
            return err("empty character set");
        }
        Ok(Class { negated, items })
    }
}

/// How many characters `node` matches, when that is the same for every match.
fn width_of(node: &Node) -> Option<usize> {
    match node {
        Node::Empty
        | Node::Start
        | Node::End
        | Node::EndAbsolute
        | Node::WordBoundary(_)
        | Node::Look { .. } => Some(0),
        Node::Char(_) | Node::Any | Node::Set(_) => Some(1),
        Node::Group(inner, _) => width_of(inner),
        Node::Concat(items) => {
            let mut total = 0;
            for item in items {
                total += width_of(item)?;
            }
            Some(total)
        }
        Node::Alt(branches) => {
            let first = width_of(&branches[0])?;
            for branch in &branches[1..] {
                if width_of(branch)? != first {
                    return None;
                }
            }
            Some(first)
        }
        Node::Repeat { node, min, max, .. } => {
            if Some(*min) != *max {
                return None;
            }
            Some(width_of(node)? * (*min as usize))
        }
        Node::Backref(_) => None,
    }
}

/// True when `node` can match without taking a character.
fn nullable(node: &Node) -> bool {
    match node {
        Node::Empty
        | Node::Start
        | Node::End
        | Node::EndAbsolute
        | Node::WordBoundary(_)
        | Node::Look { .. } => true,
        Node::Char(_) | Node::Any | Node::Set(_) => false,
        Node::Group(inner, _) => nullable(inner),
        Node::Concat(items) => items.iter().all(nullable),
        Node::Alt(branches) => branches.iter().any(nullable),
        Node::Repeat { node, min, .. } => *min == 0 || nullable(node),
        Node::Backref(_) => true,
    }
}

// ---------------------------------------------------------------------------
// The program
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
enum Inst {
    Char(char),
    Any,
    Set(usize),
    Start,
    End,
    EndAbsolute,
    WordBoundary(bool),
    /// Try the first target, then the second.
    Split(usize, usize),
    Jump(usize),
    Save(usize),
    /// A lookaround: its body follows and ends with `Accept`; `next` is where the pattern
    /// goes on. `behind` is the width of a lookbehind.
    Look {
        negated: bool,
        behind: Option<usize>,
        next: usize,
    },
    Backref(usize),
    /// Remember the position in a register (a slot), at the top of a loop body.
    Mark(usize),
    /// Fail when the position is still the one the register holds: a loop body that matched
    /// nothing does not go round again.
    Moved(usize),
    Accept,
}

struct Compiler {
    program: Vec<Inst>,
    classes: Vec<Class>,
    slots: usize,
}

impl Compiler {
    fn emit(&mut self, inst: Inst) -> Result<usize, Error> {
        if self.program.len() >= MAX_PROGRAM {
            return err("pattern too large");
        }
        self.program.push(inst);
        Ok(self.program.len() - 1)
    }

    fn node(&mut self, node: &Node) -> Result<(), Error> {
        match node {
            Node::Empty => {}
            Node::Char(c) => {
                self.emit(Inst::Char(*c))?;
            }
            Node::Any => {
                self.emit(Inst::Any)?;
            }
            Node::Set(class) => {
                self.classes.push(class.clone());
                self.emit(Inst::Set(self.classes.len() - 1))?;
            }
            Node::Start => {
                self.emit(Inst::Start)?;
            }
            Node::End => {
                self.emit(Inst::End)?;
            }
            Node::EndAbsolute => {
                self.emit(Inst::EndAbsolute)?;
            }
            Node::WordBoundary(wanted) => {
                self.emit(Inst::WordBoundary(*wanted))?;
            }
            Node::Group(inner, None) => self.node(inner)?,
            Node::Group(inner, Some(index)) => {
                self.emit(Inst::Save(index * 2))?;
                self.node(inner)?;
                self.emit(Inst::Save(index * 2 + 1))?;
            }
            Node::Concat(items) => {
                for item in items {
                    self.node(item)?;
                }
            }
            Node::Alt(branches) => {
                let mut exits: Vec<usize> = Vec::new();
                for (i, branch) in branches.iter().enumerate() {
                    if i + 1 < branches.len() {
                        let split = self.emit(Inst::Split(0, 0))?;
                        self.node(branch)?;
                        exits.push(self.emit(Inst::Jump(0))?);
                        let next = self.program.len();
                        self.program[split] = Inst::Split(split + 1, next);
                    } else {
                        self.node(branch)?;
                    }
                }
                let end = self.program.len();
                for exit in exits {
                    self.program[exit] = Inst::Jump(end);
                }
            }
            Node::Repeat {
                node,
                min,
                max,
                greedy,
            } => {
                for _ in 0..*min {
                    self.node(node)?;
                }
                match max {
                    None => self.star(node, *greedy)?,
                    Some(max) => {
                        // `x{m,n}`: n - m optional copies, each inside the one before it.
                        let mut splits: Vec<usize> = Vec::new();
                        for _ in *min..*max {
                            splits.push(self.emit(Inst::Split(0, 0))?);
                            self.node(node)?;
                        }
                        let end = self.program.len();
                        for split in splits {
                            self.program[split] = if *greedy {
                                Inst::Split(split + 1, end)
                            } else {
                                Inst::Split(end, split + 1)
                            };
                        }
                    }
                }
            }
            Node::Look {
                node,
                ahead,
                negated,
            } => {
                let behind = if *ahead { None } else { width_of(node) };
                let look = self.emit(Inst::Look {
                    negated: *negated,
                    behind,
                    next: 0,
                })?;
                self.node(node)?;
                self.emit(Inst::Accept)?;
                let next = self.program.len();
                self.program[look] = Inst::Look {
                    negated: *negated,
                    behind,
                    next,
                };
            }
            Node::Backref(index) => {
                self.emit(Inst::Backref(*index))?;
            }
        }
        Ok(())
    }

    fn star(&mut self, node: &Node, greedy: bool) -> Result<(), Error> {
        let split = self.emit(Inst::Split(0, 0))?;
        if nullable(node) {
            let register = self.slots;
            self.slots += 1;
            self.emit(Inst::Mark(register))?;
            self.node(node)?;
            self.emit(Inst::Moved(register))?;
        } else {
            self.node(node)?;
        }
        self.emit(Inst::Jump(split))?;
        let end = self.program.len();
        self.program[split] = if greedy {
            Inst::Split(split + 1, end)
        } else {
            Inst::Split(end, split + 1)
        };
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Matching
// ---------------------------------------------------------------------------

const NONE: usize = usize::MAX;

/// ECMAScript's white space and line terminators (`_JS_SPACE` of `_nc_lex.py`).
fn is_ecma_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\x0b' | '\x0c' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202f}'
                | '\u{205f}'
                | '\u{3000}'
                | '\u{feff}'
    )
}

fn is_ascii_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0b' | '\x0c')
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn swap_case(c: char) -> char {
    if c.is_ascii_lowercase() {
        c.to_ascii_uppercase()
    } else if c.is_ascii_uppercase() {
        c.to_ascii_lowercase()
    } else {
        c
    }
}

/// A compiled pattern.
#[derive(Clone, Debug)]
pub struct Regex {
    source: String,
    flags: Flags,
    program: Vec<Inst>,
    classes: Vec<Class>,
    /// Two slots per group (group 0 is the match), then the loop registers.
    slots: usize,
    groups: usize,
    names: Vec<(String, usize)>,
    /// The pattern can only match at the start of the text (it begins with `^`).
    anchored: bool,
}

/// One match: where it and its groups stand in the text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Match {
    spans: Vec<usize>,
}

impl Match {
    pub fn start(&self) -> usize {
        self.spans[0]
    }

    pub fn end(&self) -> usize {
        self.spans[1]
    }

    /// The span of a group, or `None` when the group took no part in the match.
    pub fn group(&self, index: usize) -> Option<(usize, usize)> {
        let start = *self.spans.get(index * 2)?;
        let end = *self.spans.get(index * 2 + 1)?;
        if start == NONE || end == NONE {
            None
        } else {
            Some((start, end))
        }
    }
}

struct Machine<'t> {
    text: &'t [char],
    slots: Vec<usize>,
    /// What a slot held before it was written, so a backtrack can put it back.
    undo: Vec<(usize, usize)>,
    /// The alternatives still open: where to go on, at which position, and how much of
    /// `undo` existed then.
    stack: Vec<(usize, usize, usize)>,
}

impl Regex {
    /// Compiles `pattern`.
    pub fn new(pattern: &str, flags: Flags) -> Result<Regex, Error> {
        let src: Vec<char> = pattern.chars().collect();
        let mut parser = Parser {
            src: &src,
            at: 0,
            groups: 0,
            names: Vec::new(),
        };
        let tree = parser.alternation()?;
        if parser.at < src.len() {
            return err("unbalanced parenthesis");
        }
        let groups = parser.groups;
        let mut compiler = Compiler {
            program: Vec::new(),
            classes: Vec::new(),
            slots: (groups + 1) * 2,
        };
        compiler.emit(Inst::Save(0))?;
        compiler.node(&tree)?;
        compiler.emit(Inst::Save(1))?;
        compiler.emit(Inst::Accept)?;
        let anchored = starts_anchored(&tree);
        Ok(Regex {
            source: pattern.to_string(),
            flags,
            program: compiler.program,
            classes: compiler.classes,
            slots: compiler.slots,
            groups,
            names: parser.names,
            anchored,
        })
    }

    /// The pattern as it was written.
    pub fn source(&self) -> &str {
        &self.source
    }

    /// The number of a named group (`groupindex`).
    pub fn group_index(&self, name: &str) -> Option<usize> {
        self.names
            .iter()
            .find(|(known, _)| known == name)
            .map(|(_, index)| *index)
    }

    pub fn group_count(&self) -> usize {
        self.groups
    }

    /// Python's `pattern.match(text, pos)`: a match that starts exactly at `pos`. `^` still
    /// means the start of the text, and a lookbehind sees what stands in front of `pos`.
    pub fn match_at(&self, text: &[char], pos: usize) -> Option<Match> {
        if pos > text.len() || (self.anchored && pos > 0) {
            return None;
        }
        let mut machine = Machine {
            text,
            slots: vec![NONE; self.slots],
            undo: Vec::new(),
            stack: Vec::new(),
        };
        self.run(&mut machine, 0, pos)?;
        Some(Match {
            spans: machine.slots[..(self.groups + 1) * 2].to_vec(),
        })
    }

    /// Python's `pattern.search(text, pos)`: the leftmost match that starts at or behind `pos`.
    pub fn search_from(&self, text: &[char], pos: usize) -> Option<Match> {
        if self.anchored {
            return if pos == 0 {
                self.match_at(text, 0)
            } else {
                None
            };
        }
        let mut machine = Machine {
            text,
            slots: vec![NONE; self.slots],
            undo: Vec::new(),
            stack: Vec::new(),
        };
        for start in pos..=text.len() {
            if self.run(&mut machine, 0, start).is_some() {
                return Some(Match {
                    spans: machine.slots[..(self.groups + 1) * 2].to_vec(),
                });
            }
            machine.undo.clear();
            for slot in machine.slots.iter_mut() {
                *slot = NONE;
            }
        }
        None
    }

    /// Python's `pattern.search(text)`.
    pub fn search(&self, text: &[char]) -> Option<Match> {
        self.search_from(text, 0)
    }

    /// True when the pattern matches somewhere in `text`.
    pub fn is_match(&self, text: &[char]) -> bool {
        self.search(text).is_some()
    }

    fn char_eq(&self, a: char, b: char) -> bool {
        a == b
            || (self.flags.ignore_case
                && a.is_ascii()
                && b.is_ascii()
                && a.eq_ignore_ascii_case(&b))
    }

    fn in_items(&self, class: &Class, c: char) -> bool {
        class.items.iter().any(|item| match item {
            ClassItem::Range(low, high) => *low <= c && c <= *high,
            ClassItem::Digit(negated) => c.is_ascii_digit() != *negated,
            ClassItem::Word(negated) => is_word(c) != *negated,
            ClassItem::Space(negated) => {
                (if self.flags.ecma {
                    is_ecma_space(c)
                } else {
                    is_ascii_space(c)
                }) != *negated
            }
        })
    }

    fn in_class(&self, class: &Class, c: char) -> bool {
        let mut inside = self.in_items(class, c);
        if !inside && self.flags.ignore_case {
            let other = swap_case(c);
            inside = other != c && self.in_items(class, other);
        }
        inside != class.negated
    }

    fn any(&self, c: char) -> bool {
        if self.flags.ecma {
            !matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
        } else {
            c != '\n'
        }
    }

    /// Runs the program from `pc` at `pos` until it accepts; the end position, or `None`.
    /// The slots keep what the accepting path wrote; on `None` they are as they were.
    fn run(&self, m: &mut Machine, mut pc: usize, mut pos: usize) -> Option<usize> {
        let base = m.stack.len();
        let undo_base = m.undo.len();
        let text = m.text;
        loop {
            let ok = match &self.program[pc] {
                Inst::Char(c) => {
                    if pos < text.len() && self.char_eq(text[pos], *c) {
                        pos += 1;
                        pc += 1;
                        true
                    } else {
                        false
                    }
                }
                Inst::Any => {
                    if pos < text.len() && self.any(text[pos]) {
                        pos += 1;
                        pc += 1;
                        true
                    } else {
                        false
                    }
                }
                Inst::Set(index) => {
                    if pos < text.len() && self.in_class(&self.classes[*index], text[pos]) {
                        pos += 1;
                        pc += 1;
                        true
                    } else {
                        false
                    }
                }
                Inst::Start => {
                    pc += 1;
                    pos == 0
                }
                Inst::End => {
                    pc += 1;
                    pos == text.len() || (pos + 1 == text.len() && text[pos] == '\n')
                }
                Inst::EndAbsolute => {
                    pc += 1;
                    pos == text.len()
                }
                Inst::WordBoundary(wanted) => {
                    let before = pos > 0 && is_word(text[pos - 1]);
                    let after = pos < text.len() && is_word(text[pos]);
                    pc += 1;
                    (before != after) == *wanted
                }
                Inst::Split(first, second) => {
                    m.stack.push((*second, pos, m.undo.len()));
                    pc = *first;
                    true
                }
                Inst::Jump(target) => {
                    pc = *target;
                    true
                }
                Inst::Save(slot) | Inst::Mark(slot) => {
                    m.undo.push((*slot, m.slots[*slot]));
                    m.slots[*slot] = pos;
                    pc += 1;
                    true
                }
                Inst::Moved(slot) => {
                    pc += 1;
                    m.slots[*slot] != pos
                }
                Inst::Look {
                    negated,
                    behind,
                    next,
                } => {
                    let from = match behind {
                        None => Some(pos),
                        Some(width) => pos.checked_sub(*width),
                    };
                    let mark = m.undo.len();
                    let found = match from {
                        Some(from) => self.run(m, pc + 1, from).is_some(),
                        None => false,
                    };
                    if found && *negated {
                        // What a negative lookaround captured is never seen.
                        restore(m, mark);
                    }
                    pc = *next;
                    found != *negated
                }
                Inst::Backref(index) => {
                    let (start, end) = (m.slots[index * 2], m.slots[index * 2 + 1]);
                    if start == NONE || end == NONE {
                        false
                    } else {
                        let length = end - start;
                        if pos + length <= text.len()
                            && (0..length).all(|i| self.char_eq(text[pos + i], text[start + i]))
                        {
                            pos += length;
                            pc += 1;
                            true
                        } else {
                            false
                        }
                    }
                }
                Inst::Accept => {
                    m.stack.truncate(base);
                    return Some(pos);
                }
            };
            if !ok {
                if m.stack.len() > base {
                    let (to, at, mark) = m.stack.pop().unwrap();
                    restore(m, mark);
                    pc = to;
                    pos = at;
                } else {
                    restore(m, undo_base);
                    return None;
                }
            }
        }
    }
}

fn restore(m: &mut Machine, mark: usize) {
    while m.undo.len() > mark {
        let (slot, old) = m.undo.pop().unwrap();
        m.slots[slot] = old;
    }
}

/// True when every match of `node` has to start at the start of the text.
fn starts_anchored(node: &Node) -> bool {
    match node {
        Node::Start => true,
        Node::Group(inner, _) => starts_anchored(inner),
        Node::Concat(items) => items.first().is_some_and(starts_anchored),
        Node::Alt(branches) => branches.iter().all(starts_anchored),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chars(text: &str) -> Vec<char> {
        text.chars().collect()
    }

    fn re(pattern: &str) -> Regex {
        Regex::new(
            pattern,
            Flags {
                ignore_case: true,
                ecma: true,
            },
        )
        .unwrap()
    }

    fn found(pattern: &str, text: &str) -> Option<(usize, usize)> {
        re(pattern)
            .search(&chars(text))
            .map(|m| (m.start(), m.end()))
    }

    #[test]
    fn literals_classes_and_repeats() {
        assert_eq!(found("G0*1(?![\\d.])", "N10 g01 X5"), Some((4, 7)));
        assert_eq!(found("G0*1(?![\\d.])", "N10 G10 X5"), None);
        assert_eq!(found("T\\d{1,3}?", "T1234"), Some((0, 2)));
        assert_eq!(found("T\\d{2,3}", "T1234"), Some((0, 4)));
        assert_eq!(found("a{2}", "aaa"), Some((0, 2)));
        assert_eq!(found("a{,2}b", "aab"), Some((0, 3)));
        assert_eq!(found("x{", "ax{"), Some((1, 3)));
    }

    #[test]
    fn lookbehind_sees_in_front_of_the_start() {
        let pattern = re("(?<![A-Z])T(?<tool>\\d+)");
        let text = chars("XT12 T7");
        assert_eq!(pattern.match_at(&text, 1), None);
        let m = pattern.search_from(&text, 1).unwrap();
        assert_eq!((m.start(), m.end()), (5, 7));
        assert_eq!(m.group(pattern.group_index("tool").unwrap()), Some((6, 7)));
    }

    #[test]
    fn a_caret_is_the_start_of_the_text_only() {
        let pattern = re("^N\\d+");
        let text = chars("N1 N2");
        assert!(pattern.match_at(&text, 0).is_some());
        assert!(pattern.match_at(&text, 3).is_none());
        assert!(pattern.search_from(&text, 3).is_none());
    }

    #[test]
    fn alternatives_are_tried_in_order() {
        assert_eq!(found("(?:2|30)", "M30"), Some((1, 3)));
        assert_eq!(found("M(?:3|30)", "M30"), Some((0, 2)));
        assert_eq!(
            found(
                "\\d{2}(?=\\d{3}(?!\\d))|\\d{1,2}?(?=\\d{2}(?!\\d))|\\d{1,2}(?!\\d)",
                "0101"
            ),
            Some((0, 2))
        );
    }

    #[test]
    fn an_empty_loop_body_ends_the_loop() {
        assert_eq!(found("(?:a*)*b", "aab"), Some((0, 3)));
        assert_eq!(found("(?:)*x", "x"), Some((0, 1)));
        assert_eq!(found("(?:a|)+$", "aa"), Some((0, 2)));
    }

    #[test]
    fn ecma_space_and_dot() {
        assert_eq!(found("S\\s*=", "S\u{a0}=1"), Some((0, 3)));
        assert_eq!(found("[\\S,]+", " a,b "), Some((1, 4)));
        assert_eq!(found("[^\\S,]+", "a ,b"), Some((1, 2)));
        assert_eq!(found("a.c", "a\rc"), None);
        let plain = Regex::new("\\s+", Flags::default()).unwrap();
        assert!(plain.search(&chars("\u{a0}")).is_none());
    }

    #[test]
    fn only_ascii_letters_fold() {
        assert_eq!(found("k", "\u{212a}"), None);
        assert_eq!(found("[a-z]+", "ABC"), Some((0, 3)));
        assert_eq!(found("[^a]", "A"), None);
    }

    #[test]
    fn what_does_not_compile() {
        for pattern in [
            "(", ")", "a**", "[", "(?<=a+)b", "\\k<x>", "(?i)a", "*a", "a{3,2}", "\\2(a)",
        ] {
            assert!(
                Regex::new(pattern, Flags::default()).is_err(),
                "{}",
                pattern
            );
        }
    }

    #[test]
    fn groups_and_back_references() {
        let pattern = re("(a)(b)?\\1");
        let m = pattern.search(&chars("aa")).unwrap();
        assert_eq!(m.group(1), Some((0, 1)));
        assert_eq!(m.group(2), None);
        assert_eq!(m.end(), 2);
    }

    #[test]
    fn a_long_line_does_not_overflow_the_stack() {
        let text: Vec<char> = std::iter::repeat_n('a', 200_000)
            .chain("\"b\"".chars())
            .collect();
        assert!(
            re("^(?:[^\"]*\"[^\"]*\")*[^\"]*?(?<![A-Z0-9_$])M0*6(?![\\d.]|\\s*=)")
                .search(&text)
                .is_none()
        );
        assert!(re(".*b").search(&text).is_some());
    }
}
