//! The path walker: the path of a program through subprogram calls, rotary tilt and the
//! holes of drilling cycles, for Extents and the Backplot.
//!
//! A [`PathWalker`] owns the [`PathTracker`] and the [`RotaryState`] of one walk. Each line
//! goes through [`PathWalker::line`], which answers the tracker's [`Step`] with the holes a
//! drilling cycle makes there. After its own work for the line, the consumer asks
//! [`PathWalker::turn`] what the block did to the rotary axes and [`PathWalker::call`]
//! whether it calls a program: a program of the scope the walk follows is handed back as
//! its lines, any other call leaves every axis not known. What the walk is for (the ranges
//! of Extents, the segments of the Backplot) stays with the consumer.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;

use crate::brother_blocks::{self, Pattern};
use crate::code_entry::{CodeEntries, CodeEntry};
use crate::cycles::{self, CycleRefusal, Hole, PeckValues};
use crate::decimal::Decimal;
use crate::geom;
use crate::json::Json;
use crate::lex::{self, CompiledProfile, Kind, LineState, Token};
use crate::modal::{self, py_str, Rotary, RotaryState, Tool};
use crate::path::{self, Event, PathTracker, Step};
use crate::re::{Flags, Regex};
use crate::run;

/// The axes a drilling cycle's holes move.
const HOLE_AXES: [&str; 3] = ["X", "Y", "Z"];

/// One line walked: the tracker's step, and the holes of a drilling cycle run there (or why
/// they are refused).
pub struct Walked<'a> {
    pub state: LineState,
    pub step: Step<'a>,
    pub holes: Vec<Hole>,
    pub refusals: Vec<CycleRefusal>,
    /// The work offsets the line selects, each with its number.
    pub offsets: Vec<Offset>,
}

/// A work offset a block selects.
pub struct Offset {
    /// The code with its number word (`G54.1 P1`, `G15 H2`, `CYCL DEF 247 Q339=1`), so that
    /// two offsets that differ only in the number are not one.
    pub name: String,
    /// The line of the code.
    pub line: i64,
    /// The number is a variable: two such blocks are not known to select the same offset.
    pub variable: bool,
    /// The block writes values of its own beside the code (`G54 X10.` of a data code).
    pub values: bool,
}

/// An offset code whose number is on a line below it (Klartext `CYCL DEF 247 ~`).
struct Unnumbered {
    offset: Offset,
    address: String,
}

/// What a block did to the rotary axes.
pub struct Turn {
    /// Where the rotary axes stood before the block.
    pub before: BTreeMap<String, Rotary>,
    /// The block wrote a rotary axis (a data block's words write none).
    pub written: bool,
    /// Tool centre point control or a frame is on: no linear axis stands turned.
    pub resolved: bool,
}

/// What a block's call means for the walk.
#[derive(Debug, PartialEq)]
pub enum Call {
    /// The block calls no program.
    None,
    /// A program of the scope the walk follows: its lines, to walk from where the caller
    /// stands.
    Follow(Vec<(i64, String)>),
    /// A call the walk does not follow, as written: every axis is now not known.
    Lost(String),
}

/// One walk along the tool path, with a tracker of its own.
pub struct PathWalker<'a> {
    pub tracker: PathTracker<'a>,
    pub rotary: RotaryState,
    context: &'a Json,
    cp: &'a CompiledProfile,
    holes_on: bool,
    pecks: PeckValues,
    /// The lines of the scope and the programs in it, for the calls the walk follows.
    document: HashMap<i64, String>,
    programs: HashMap<String, Option<(i64, i64)>>,
    /// The offset code that waits for its number on a continuation line.
    unnumbered: Option<Unnumbered>,
    /// The program is for the control of [`brother_blocks`].
    brother: bool,
}

impl<'a> PathWalker<'a> {
    /// `reach` as for [`PathTracker::new`]; the tracker keeps its flow bookkeeping.
    pub fn new(context: &'a Json, cp: &'a CompiledProfile, reach: bool) -> PathWalker<'a> {
        PathWalker::with_entries(context, cp, run::entries_of(context), reach)
    }

    /// [`PathWalker::new`] with the context's code database already read (the run frame's).
    pub fn with_entries(
        context: &'a Json,
        cp: &'a CompiledProfile,
        entries: Rc<CodeEntries<'a>>,
        reach: bool,
    ) -> PathWalker<'a> {
        let tracker = PathTracker::with_entries(context, cp, entries, reach, true);
        let profile = tracker.profile;
        PathWalker {
            holes_on: modal::machine_type_of(profile) != "lathe" && !tracker.codes.is_empty(),
            pecks: PeckValues {
                retract: Some(Decimal::from_int(0)),
                clearance: Decimal::parse("0.001"),
            },
            rotary: RotaryState::new(profile),
            context,
            cp,
            document: HashMap::new(),
            programs: HashMap::new(),
            unnumbered: None,
            brother: brother_blocks::applies(profile),
            tracker,
        }
    }

    /// The holes of a line that writes a hole pattern under a drilling cycle (Brother `G36` to
    /// `G39`), as lines to walk in its place; `None` for any other line, and where a value or the
    /// place it starts from is not known. After the last line of a pattern that is not `ordered`
    /// the consumer calls [`PathWalker::lose_position`].
    pub fn pattern(&mut self, text: &str, state: Option<LineState>) -> Option<Pattern> {
        if !self.brother || !self.holes_on || !text.contains('3') {
            return None;
        }
        let (tokens, _) = lex::tokenize_line(text, self.cp, state);
        if !brother_blocks::is_pattern(&tokens, &self.tracker) {
            return None;
        }
        brother_blocks::pattern_of(&tokens, &mut self.tracker)
    }

    /// Where the pattern on line `number` leaves the tool is not known.
    pub fn lose_position(&mut self, number: i64) {
        self.tracker
            .forget_all(&format!("hole pattern (line {})", number));
    }

    /// One line: the tracker's step and, on a milling program, the holes of a drilling
    /// cycle. Asked on every line, the priming lines too: a definition, a `MCALL` line and a
    /// cycle block leave the values the later blocks run with.
    pub fn line(
        &mut self,
        text: &str,
        number: i64,
        state: Option<LineState>,
        record: bool,
    ) -> Walked<'a> {
        let text = if self.brother {
            brother_blocks::without_call_axes(text, self.cp, state)
        } else {
            Cow::Borrowed(text)
        };
        let (state, step) = self.tracker.line(&text, number, state, record);
        let (holes, refusals) = if self.holes_on {
            cycles::holes_of(&step, &mut self.tracker, &self.pecks, self.context)
        } else {
            (Vec::new(), Vec::new())
        };
        let offsets = self.offsets(&step, number, state.continuation);
        Walked {
            state,
            step,
            holes,
            refusals,
            offsets,
        }
    }

    /// The work offsets of one line, each named with its number: the word under the first
    /// parameter of the code's database entry. A number written on a later line of the same
    /// block gives the offset there.
    fn offsets(&mut self, step: &Step<'a>, line: i64, continues: bool) -> Vec<Offset> {
        let mut found = Vec::new();
        if let Some(mut waiting) = self.unnumbered.take() {
            match number_word(&step.tokens, &waiting.address) {
                Some((word, variable)) => {
                    waiting.offset.name = format!("{} {}", waiting.offset.name, word);
                    waiting.offset.variable = variable;
                    found.push(waiting.offset);
                }
                None if continues => self.unnumbered = Some(waiting),
                None => found.push(waiting.offset),
            }
        }
        for (entry, code, _) in &step.entries {
            if entry.get("group").as_str() != Some("offset") {
                continue;
            }
            let mut offset = Offset {
                name: code.clone(),
                line,
                variable: false,
                values: !step.moves.is_empty() && modal::axis_words_of(entry) == Some("data"),
            };
            let address = entry
                .get("params")
                .items()
                .first()
                .and_then(|param| param.get("address").as_str());
            if let Some(address) = address {
                match number_word(&step.tokens, address) {
                    Some((word, variable)) => {
                        offset.name = format!("{} {}", code, word);
                        offset.variable = variable;
                    }
                    None if continues => {
                        self.unnumbered = Some(Unnumbered {
                            offset,
                            address: address.to_string(),
                        });
                        continue;
                    }
                    None => {}
                }
            }
            found.push(offset);
        }
        found
    }

    /// Whether a drilling cycle is walked as its holes: on a milling program with a code
    /// database.
    pub fn holes_on(&self) -> bool {
        self.holes_on
    }

    /// The tool line `number` names, with the word that names it, when it names one.
    pub fn tool_named(&self, step: &Step, number: i64) -> Option<(Tool, String)> {
        let tool = self
            .tracker
            .interp
            .tool()
            .filter(|tool| tool.line == number)?;
        Some((tool.clone(), tool_word(&step.tokens, &step.masked, tool)))
    }

    // -- the rotary axes --------------------------------------------------------

    /// NC-10: feeds the block's rotary words to the rotary state.
    pub fn turn(&mut self, step: &Step<'a>, line: i64) -> Turn {
        let distance = self.tracker.interp.distance().to_string();
        let mut words: Vec<(String, Option<Decimal>, Option<bool>)> = Vec::new();
        for (axis, place) in &step.moves {
            if !self.rotary.rotary.contains(axis) {
                continue;
            }
            let token = &step.tokens[*place];
            let (literal, function) = path::literal_of(token);
            let address = token.address.as_deref().unwrap_or("").to_uppercase();
            let incremental = if self.rotary.twins.contains_key(&address)
                || token.incremental
                || function == Some("incremental")
            {
                Some(true)
            } else if function == Some("absolute") || distance == "absolute" {
                Some(false)
            } else if distance == "incremental" {
                Some(true)
            } else {
                None
            };
            words.push((
                address,
                literal.as_ref().map(|literal| lex::decimal_of(literal)),
                incremental,
            ));
        }
        let flags: Vec<Option<&str>> = step
            .entries
            .iter()
            .map(|(e, _, _)| modal::axis_words_of(e))
            .collect();
        let before = self.rotary.state.clone();
        let written = !words.is_empty() && !flags.contains(&Some("data"));
        if written {
            // A data block's words move no axis; a machine position moves it to a place the
            // program's frame does not state.
            let given: Vec<(&str, Option<&Decimal>, Option<bool>)> = words
                .iter()
                .map(|(address, value, incremental)| {
                    (address.as_str(), value.as_ref(), *incremental)
                })
                .collect();
            let machine =
                flags.contains(&Some("machine")) || self.tracker.interp.machine_system().is_some();
            self.rotary.update(&given, line, machine);
        }
        Turn {
            before,
            written,
            resolved: self.tracker.interp.tcp().is_some() || self.tracker.interp.frame().is_some(),
        }
    }

    /// For the linear axis `axis`: the rotary axes that turn it before or after the block of
    /// `turn`, and those still unwritten after it.
    pub fn blocking(&self, axis: &str, turn: &Turn) -> (BTreeSet<String>, BTreeSet<String>) {
        self.rotary
            .blocking(axis, &[&turn.before, &self.rotary.state])
    }

    // -- subprogram calls -------------------------------------------------------

    /// The programs of the scope: from the words behind the name on the line that starts one
    /// (`O500 G91`) to the line that ends it, which must write nothing else, with no other
    /// program start between. One that `M2` or `M30` ends does not come back to its caller.
    pub fn read_programs(&mut self, lines: &[String], first: i64) {
        let starts: Vec<Regex> = self.cp.patterns.program_start.clone();
        let ends: Vec<Regex> = self
            .cp
            .patterns
            .outline
            .iter()
            .filter(|(kind, _)| kind.as_str() == Some("end"))
            .map(|(_, regex)| regex.clone())
            .collect();
        let mut open_name: Option<String> = None;
        let mut open_at = 0i64;
        let is_end = |masked: &[char]| {
            ends.iter()
                .any(|regex: &Regex| regex.search(masked).is_some())
        };
        for (index, text) in lines.iter().enumerate() {
            let number = first + index as i64;
            self.document.insert(number, text.clone());
            let masked: Vec<char> = lex::mask_comments(text, self.cp).chars().collect();
            let mut name: Option<String> = None;
            let mut behind = 0;
            for regex in &starts {
                let found = match regex.search(&masked) {
                    Some(found) => found,
                    None => continue,
                };
                let whole: String = masked[found.start()..found.end()].iter().collect();
                if found.start() == 0 && !lex::py_strip(&whole).is_empty() {
                    behind = found.end();
                    let written = regex
                        .group_index("name")
                        .and_then(|group| found.group(group))
                        .map(|(a, b)| masked[a..b].iter().collect::<String>());
                    name = geom::number_of(written.as_deref()).or_else(|| {
                        Some(written.unwrap_or_default().to_uppercase()).filter(|n| !n.is_empty())
                    });
                    break;
                }
            }
            if let Some(name) = name {
                open_name = Some(name.clone());
                open_at = number + 1;
                let rest: String = masked[behind..].iter().collect();
                if !lex::py_strip(&rest).is_empty() {
                    // The words behind the name are the first block of the program.
                    open_at = number;
                    let blank = " ".repeat(behind);
                    let words: String = text.chars().skip(behind).collect();
                    self.document.insert(number, blank + &words);
                }
                let read = (!is_end(&masked[behind..])).then_some((open_at, -1));
                // Written twice: which one runs is not certain.
                self.programs
                    .entry(name)
                    .and_modify(|found| *found = None)
                    .or_insert(read);
                continue;
            }
            if let Some(open) = &open_name {
                if is_end(&masked) {
                    if self.programs.get(open) == Some(&Some((open_at, -1))) {
                        let (tokens, _) = lex::tokenize_line(text, self.cp, None);
                        let words: Vec<String> = tokens
                            .iter()
                            .filter(|t| {
                                !matches!(
                                    t.kind,
                                    Kind::Whitespace | Kind::Comment | Kind::BlockNumber
                                )
                            })
                            .map(|t| lex::normalize_code(&t.text))
                            .collect();
                        let returns = |word: &String| word != "M2" && word != "M30";
                        self.programs.insert(
                            open.clone(),
                            if words.len() == 1 && words.iter().all(returns) {
                                Some((open_at, number - 1))
                            } else {
                                None
                            },
                        );
                    }
                    open_name = None;
                }
            }
        }
        for found in self.programs.values_mut() {
            if matches!(found, Some((_, end)) if *end < 0) {
                *found = None;
            }
        }
    }

    /// The call of the block on line `number`. With `follow`, a program of the scope called
    /// once by its number (the profile's `numbering.calls` rule, not an external one: no
    /// repeat count, no jump into it, no number that packs a count), with no call of its own,
    /// is [`Call::Follow`]. Any other call leaves every axis not known.
    pub fn call(&mut self, step: &Step<'a>, number: i64, follow: bool) -> Call {
        if !geom::may_call(step, &mut self.tracker) {
            return Call::None;
        }
        let call = match geom::line_has_call_of(step, &mut self.tracker) {
            Some(call) => call,
            None => return Call::None,
        };
        if follow {
            if let Some((first, last)) = self.body_of(step) {
                return Call::Follow(
                    (first..=last)
                        .map(|line| (line, self.document.get(&line).cloned().unwrap_or_default()))
                        .collect(),
                );
            }
        }
        self.tracker
            .forget_all(&format!("{} (line {})", call, number));
        Call::Lost(call)
    }

    /// The lines of the program a block calls when the walk follows it, else `None`.
    fn body_of(&mut self, step: &Step<'a>) -> Option<(i64, i64)> {
        let entries: Vec<CodeEntry> = step
            .entries
            .iter()
            .map(|(e, _, _)| self.tracker.entries.of(e))
            .filter(CodeEntry::calls)
            .collect();
        if entries.len() != 1 || !step.calls.is_empty() || entries[0].words_are_data {
            return None;
        }
        let address: Option<String> = entries[0]
            .program_number
            .map(|p| py_str(p.get("address")).to_uppercase());
        let address = address.filter(|a| !a.is_empty())?;
        let token = step.word(&address)?;
        let digits = token.value_text.clone().unwrap_or_default();
        if token.value.is_none() || digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit())
        {
            return None;
        }
        let mut rule: Option<&Json> = None;
        for found in self.tracker.profile.get("numbering").get("calls").items() {
            let trigger = match found.get("trigger").as_str() {
                Some(trigger) => trigger,
                None => continue,
            };
            let named = if found.get("address").truthy() {
                py_str(found.get("address")).to_uppercase()
            } else {
                String::new()
            };
            if named != address {
                continue;
            }
            let regex = match Regex::new(
                &unicode_spaces(trigger),
                Flags {
                    ignore_case: false,
                    ecma: false,
                },
            ) {
                Ok(regex) => regex,
                Err(_) => return None,
            };
            let masked: Vec<char> = step.masked.chars().collect();
            if regex.search(&masked).is_some() {
                rule = Some(found);
                break;
            }
        }
        let rule = rule?;
        if rule.get("external").is_true() {
            // An external rule (Fanuc `M198`) runs a program from an external device or a
            // data server, not a program of this document of the same number.
            return None;
        }
        let most = match rule.get("maxDigits") {
            Json::Int(most) => Some(*most),
            Json::Bool(flag) => Some(i64::from(*flag)),
            _ => None,
        };
        if most.is_some_and(|most| digits.chars().count() as i64 > most) {
            return None; // the number packs a repeat count
        }
        for key in ["repeatAddress", "localAddress"] {
            if let Some(other) = rule.get(key).as_str() {
                if let Some(written) = step.word(&other.to_uppercase()) {
                    let text = written.value_text.as_deref().unwrap_or("");
                    if key == "localAddress" || text.trim_start_matches('0') != "1" {
                        return None;
                    }
                }
            }
        }
        let body = (*self
            .programs
            .get(&geom::number_of(Some(&digits)).unwrap_or_default())?)?;
        if self.jumps_out(body) {
            return None; // it can come back from another line than its first end
        }
        for line in body.0..=body.1 {
            let text = self.document.get(&line).cloned().unwrap_or_default();
            let masked: Vec<char> = lex::mask_comments(&text, self.cp).chars().collect();
            if geom::data(&mut self.tracker)
                .calls
                .iter()
                .any(|regex| regex.search(&masked).is_some())
            {
                return None; // a call of its own: not followed
            }
            let (tokens, _) = lex::tokenize_line(&text, self.cp, None);
            if tokens.iter().any(|t| t.kind == Kind::Call)
                || tokens.iter().any(|t| {
                    t.kind == Kind::Word
                        && self
                            .tracker
                            .interp
                            .code_entry(&format!(
                                "{}{}",
                                t.address.as_deref().unwrap_or(""),
                                t.value_text.as_deref().unwrap_or("")
                            ))
                            .is_some_and(|entry| entry.call)
                })
            {
                return None;
            }
        }
        Some(body)
    }

    /// A jump in the program of `body` goes to a block behind its first end (`IF[#1EQ0]GOTO9`
    /// over the `M99`), or to one the text does not say.
    fn jumps_out(&self, body: (i64, i64)) -> bool {
        let mut blocks: BTreeSet<String> = BTreeSet::new();
        let mut targets: BTreeSet<Option<String>> = BTreeSet::new();
        for line in body.0..=body.1 + 1 {
            let text = self.document.get(&line).map_or("", String::as_str);
            let (tokens, _) = lex::tokenize_line(text, self.cp, None);
            for token in &tokens {
                if token.kind == Kind::BlockNumber {
                    blocks.extend(geom::number_of(token.value_text.as_deref()));
                    continue;
                }
                let address = token.address.as_deref().unwrap_or("");
                let value = token.value_text.as_deref();
                let interp = &self.tracker.interp;
                // `GOTO9`, and a code that names the block in its first word (Haas `M96 P9`).
                let (entry, target) = match token.kind {
                    Kind::Keyword => (interp.entry(address), value),
                    Kind::Word => {
                        let entry = interp.entry(&format!("{}{}", address, value.unwrap_or("")));
                        let named = entry.map(|entry| entry.get("params").items());
                        let named = named.and_then(|params| params.first());
                        let word = named.and_then(|param| {
                            let named = param.get("address").as_str()?;
                            tokens.iter().find(|t| t.address.as_deref() == Some(named))
                        });
                        (entry, word.and_then(|word| word.value_text.as_deref()))
                    }
                    _ => continue,
                };
                if entry.is_some_and(|entry| entry.get("flow").as_str() == Some("jump")) {
                    targets.insert(geom::number_of(target));
                }
            }
        }
        targets
            .iter()
            .any(|target| target.as_ref().is_none_or(|name| !blocks.contains(name)))
    }
}

/// Whether the tracker's `event` is about where a cycle's holes take the tool (the plane and
/// the tool axis), which the holes say instead.
pub fn hole_event(event: &Event) -> bool {
    match event {
        Event::Reach(reach) => HOLE_AXES.contains(&reach.axis.as_str()),
        Event::Unknown(unknown) => {
            !unknown.axes.is_empty()
                && unknown
                    .axes
                    .iter()
                    .all(|axis| HOLE_AXES.contains(&axis.as_str()))
        }
    }
}

/// NC-9: the word of a tool line that names the tool (`T010101`, `T="ROUGH"`), or the text
/// the profile's pattern matched when no word of an address does (`TOOL CALL 1 Z`).
fn tool_word(tokens: &[Token], masked: &str, tool: &Tool) -> String {
    let written = lex::py_strip(&tool.written).to_string();
    let station = &tool.station;
    let at = if written.is_empty() {
        None
    } else {
        masked
            .find(&written)
            .map(|byte| masked[..byte].chars().count())
    };
    if let Some(at) = at {
        if !station.is_empty() {
            let width = written.chars().count();
            for token in tokens {
                if token.kind != Kind::Word
                    || token.address.as_deref().is_none_or(str::is_empty)
                    || token.start >= at + width
                    || token.end <= at
                {
                    continue;
                }
                if token.text.contains(station.as_str()) {
                    return lex::py_strip(&token.text).to_string();
                }
            }
        }
    }
    written
}

/// The number word under `address` on a line, as a report names it (`P1`, `Q339=2`), and
/// whether its value is a variable or a calculation. `+01` and `1` are one number.
fn number_word(tokens: &[Token], address: &str) -> Option<(String, bool)> {
    let words: Vec<&Token> = tokens
        .iter()
        .filter(|token| token.kind != Kind::Whitespace)
        .collect();
    let number = |token: &Token| match &token.value {
        Some(value) => (run::trim(&lex::decimal_of(value)), false),
        None => (token.value_text.clone().unwrap_or(token.text.clone()), true),
    };
    words.iter().enumerate().find_map(|(at, token)| {
        let is = |text: Option<&str>| text.is_some_and(|text| text.eq_ignore_ascii_case(address));
        if token.kind == Kind::Word && is(token.address.as_deref()) && token.value_text.is_some() {
            let (value, variable) = number(token);
            Some((format!("{}{}", address, value), variable))
        } else if token.kind == Kind::Variable
            && is(Some(&token.text))
            && words.get(at + 1).is_some_and(|next| next.text == "=")
        {
            // Klartext `Q339=+1`: the parameter is a variable the block assigns.
            let (value, variable) = number(words.get(at + 2)?);
            Some((format!("{}={}", address, value), variable))
        } else {
            None
        }
    })
}

/// A profile pattern the Python script compiles without `re.ASCII`: `\s` there is every
/// Unicode white space, which the ASCII matcher of `re.rs` does not know. Rewrites `\s` (and
/// `\S` outside a class) to the characters `str.isspace` reads as white space.
pub(crate) fn unicode_spaces(pattern: &str) -> String {
    const SPACES: &str = "\t\n\r\u{b}\u{c}\u{1c}\u{1d}\u{1e}\u{1f} \u{85}\u{a0}\u{1680}\u{2000}-\u{200a}\u{2028}\u{2029}\u{202f}\u{205f}\u{3000}";
    let chars: Vec<char> = pattern.chars().collect();
    let mut out = String::new();
    let mut in_class = false;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\\' && i + 1 < chars.len() {
            let next = chars[i + 1];
            match (next, in_class) {
                ('s', true) => out.push_str(SPACES),
                ('s', false) => {
                    out.push('[');
                    out.push_str(SPACES);
                    out.push(']');
                }
                ('S', false) => {
                    out.push_str("[^");
                    out.push_str(SPACES);
                    out.push(']');
                }
                _ => {
                    out.push(c);
                    out.push(next);
                }
            }
            i += 2;
            continue;
        }
        if c == '[' && !in_class {
            in_class = true;
        } else if c == ']' && in_class {
            in_class = false;
        }
        out.push(c);
        i += 1;
    }
    out
}
