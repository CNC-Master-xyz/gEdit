//! The program checks: what a program does that the control or the machine will not like.
//!
//! The port of `program_checks.py`; see that file for the rules, the order of the checks and
//! the reason behind each of them. One report with a switch per check; the document is not
//! changed. Every check is driven by the profile, the code database and the effective
//! machine, and judges only what that data settles.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;

use crate::channels;
use crate::check_ways::{self, Cause, Once, Rests, State, Trace, Verdict};
use crate::code_entry::{CodeEntries, CodeEntry, OffsetInUse, WordConflict};
use crate::cycles;
use crate::data_entry::{DataEntry, Place};
use crate::decimal::{Context, Decimal, Rounding};
use crate::json::{float_repr, Json, Obj};
use crate::lex::{
    self, py_isspace, py_strip, CompiledProfile, Kind, LineState, NumericLiteral, Token,
};
use crate::machine::{self, Reading};
use crate::modal::{self, py_str, Definition, ModalInterpreter};
use crate::named_spindles::{self, NamedSpindles};
use crate::re::{Flags, Match, Regex};
use crate::run::{self, Scope};
use crate::script::{self, Outcome};
use crate::tap_words;
use crate::unread;
use crate::unseen::{Does, Unseen};

const TITLE: &str = "Program checks";

/// D7.7: the structure words of a control that starts them with `$`: what opens a structure, and
/// what closes it.
const FLOW_PAIRS: [(&str, &str); 5] = [
    ("$IF", "$ENDIF"),
    ("$SWITCH", "$ENDSWITCH"),
    ("$FOR", "$ENDFOR"),
    ("$WHILE", "$ENDWHILE"),
    ("$DO", "$ENDDO"),
];
/// The words that stand inside one structure only.
const FLOW_PARTS: [(&str, &str); 4] = [
    ("$ELSE", "$IF"),
    ("$ELSEIF", "$IF"),
    ("$CASE", "$SWITCH"),
    ("$DEFAULT", "$SWITCH"),
];

/// The most table rows the app takes from one report (`MAX_ROWS` in `apply.ts`).
const MAX_ROWS: usize = 5000;

/// `(id, label)` of every check, in the order a line's findings are listed.
const CHECKS: [(&str, &str); 35] = [
    ("programFrame", "Program frame"),
    ("spindleOff", "Spindle"),
    ("toolChangeSpindle", "Spindle after tool change"),
    ("toolChangeInCycle", "Tool change in a cycle"),
    ("offsetCancelCut", "Offset cancel"),
    ("speedAfterTapping", "Speed after tapping"),
    ("cssClamp", "Speed clamp"),
    ("threadUnderCss", "Thread under surface speed"),
    ("speedLimit", "Spindle speed limit"),
    ("travelLimit", "Travel"),
    ("stateConflicts", "Refused in this state"),
    ("requiredWords", "Missing word"),
    ("aloneInBlock", "Alone in its block"),
    ("rigidTapping", "Rigid tapping"),
    ("cycleUndefined", "Cycle call"),
    ("modalCallOpen", "Modal call"),
    ("languageSwitch", "Control language"),
    ("profileTargets", "Profile targets"),
    ("callInProfile", "Call in a profile"),
    ("passRepeat", "Pass repeated"),
    ("gcodeSystemC", "G-code system"),
    ("jumpTargets", "Jump target"),
    ("doEnd", "DO and END"),
    ("blockWords", "Words in a block"),
    ("toolWordFormat", "Tool word"),
    ("programNameBlock", "Program name"),
    ("sequenceSeparator", "Sequence name"),
    ("wordDigits", "Digits"),
    ("machineReading", "Machine reading"),
    ("tapeMarkerInComment", "Tape marker"),
    ("unclosedComments", "Comment"),
    ("brackets", "Brackets"),
    ("lowerCase", "Lower case"),
    ("characters", "Characters"),
    ("stops", "Stop"),
];

// The place of each check in `CHECKS`.
const PROGRAM_FRAME: usize = 0;
const SPINDLE_OFF: usize = 1;
const TOOL_CHANGE_SPINDLE: usize = 2;
const TOOL_CHANGE_IN_CYCLE: usize = 3;
const OFFSET_CANCEL_CUT: usize = 4;
const SPEED_AFTER_TAPPING: usize = 5;
const CSS_CLAMP: usize = 6;
const THREAD_UNDER_CSS: usize = 7;
const SPEED_LIMIT: usize = 8;
const TRAVEL_LIMIT: usize = 9;
const STATE_CONFLICTS: usize = 10;
const REQUIRED_WORDS: usize = 11;
const ALONE_IN_BLOCK: usize = 12;
const RIGID_TAPPING: usize = 13;
const CYCLE_UNDEFINED: usize = 14;
const MODAL_CALL_OPEN: usize = 15;
const LANGUAGE_SWITCH: usize = 16;
const PROFILE_TARGETS: usize = 17;
const CALL_IN_PROFILE: usize = 18;
const PASS_REPEAT: usize = 19;
const GCODE_SYSTEM_C: usize = 20;
const JUMP_TARGETS: usize = 21;
const DO_END: usize = 22;
const BLOCK_WORDS: usize = 23;
const TOOL_WORD_FORMAT: usize = 24;
const PROGRAM_NAME_BLOCK: usize = 25;
const SEQUENCE_SEPARATOR: usize = 26;
const WORD_DIGITS: usize = 27;
const MACHINE_READING: usize = 28;
const TAPE_MARKER_IN_COMMENT: usize = 29;
const UNCLOSED_COMMENTS: usize = 30;
const BRACKETS: usize = 31;
const LOWER_CASE: usize = 32;
const CHARACTERS: usize = 33;
const STOPS: usize = 34;

/// The place of a severity in the counts, and the most findings of it.
fn budget_of(severity: &str) -> (usize, usize) {
    match severity {
        "info" => (0, MAX_ROWS),
        "warning" => (1, 2 * MAX_ROWS),
        _ => (2, 2 * MAX_ROWS),
    }
}

/// How the finding on a condition that holds begins.
const REFUSED_WHILE: &str = "the control refuses it while ";

/// What a condition of `CodeEntry.conflicts` reads like in a finding.
fn condition_text(name: &str) -> &str {
    match name {
        "tcp" => "tool centre point control is on",
        "radiusComp" => "radius compensation is on",
        "lengthComp" => "a tool length offset is on",
        "cycle" => "a modal cycle is in force",
        "surfaceSpeed" => "constant surface speed is on",
        "feedNotPerMinute" => "the feed is not a feed per minute",
        other => other,
    }
}

/// The jump keywords whose direction the language fixes.
fn jump_direction(keyword: &str) -> Option<&'static str> {
    match keyword {
        "GOTOF" => Some("forward"),
        "GOTOB" => Some("backward"),
        _ => None,
    }
}

/// The jump that may miss its target without an alarm.
const JUMP_MAY_MISS: [&str; 1] = ["GOTOC"];
/// The extension of a file that holds a subprogram (M12.5 decision 9).
const SUBPROGRAM_EXTENSIONS: [&str; 1] = ["spf"];
/// The jumps that never fall through to the next block.
const UNCONDITIONAL_JUMPS: [&str; 3] = ["GOTOB", "GOTOF", "GOTO"];
/// The highest loop number where the profile does not say (`syntax.maxLoopNumber`).
const DO_NUMBERS: i64 = 3;
/// A word with this many characters or more is shortened in a finding.
const SHOW: usize = 40;

// ---------------------------------------------------------------------------
// Small helpers
// ---------------------------------------------------------------------------

fn upper(text: &str) -> String {
    text.to_uppercase()
}

fn chars_of(text: &str) -> Vec<char> {
    text.chars().collect()
}

fn text_of(chars: &[char], start: usize, end: usize) -> String {
    chars[start..end].iter().collect()
}

fn match_text(chars: &[char], found: &Match) -> String {
    text_of(chars, found.start(), found.end())
}

fn search(regex: &Regex, text: &str) -> bool {
    regex.search(&chars_of(text)).is_some()
}

/// A named group of a match, or `None` where the pattern has none or it took no part.
fn named_group(regex: &Regex, chars: &[char], found: &Match, name: &str) -> Option<String> {
    let (start, end) = found.group(regex.group_index(name)?)?;
    Some(text_of(chars, start, end))
}

/// `a or b` over two JSON values.
fn either<'j>(a: &'j Json, b: &'j Json) -> &'j Json {
    if a.truthy() {
        a
    } else {
        b
    }
}

/// `isinstance(value, int)`: a boolean is an integer to Python.
fn py_int(value: &Json) -> Option<i64> {
    match value {
        Json::Int(number) => Some(*number),
        Json::Bool(flag) => Some(*flag as i64),
        _ => None,
    }
}

/// A non-empty string member, upper case.
fn upper_text(value: &Json) -> Option<String> {
    value.as_str().filter(|text| !text.is_empty()).map(upper)
}

fn code_of(entry: Option<&Json>, fallback: &str) -> String {
    match entry.and_then(|entry| entry.get("code").as_str()) {
        Some(code) if !code.is_empty() => code.to_string(),
        _ => fallback.to_string(),
    }
}

fn head_of(code: &str) -> String {
    let head: String = code.chars().take_while(|c| c.is_alphabetic()).collect();
    upper(&head)
}

/// `text.split()`.
fn py_split(text: &str) -> Vec<&str> {
    text.split(py_isspace)
        .filter(|part| !part.is_empty())
        .collect()
}

fn shown(text: &str) -> String {
    let text = py_split(text).join(" ");
    if text.chars().count() <= SHOW {
        text
    } else {
        let mut cut: String = text.chars().take(SHOW - 1).collect();
        cut.push('\u{2026}');
        cut
    }
}

fn all_digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

/// `"%d" % int(text, 10)` for a run of digits of any length.
fn int_text(text: &str) -> String {
    let bare = text.trim_start_matches('0');
    if bare.is_empty() {
        "0".to_string()
    } else {
        bare.to_string()
    }
}

/// `value.strip().lstrip("0") or "0"`.
fn station_text(text: &str) -> String {
    int_text(py_strip(text))
}

/// The digits of a written number, leading zeros not counted.
fn digits_of(text: &str) -> usize {
    let raw = py_strip(text).trim_start_matches(['+', '-']);
    let (whole, frac) = raw.split_once('.').unwrap_or((raw, ""));
    whole.trim_start_matches('0').chars().count() + frac.chars().count()
}

fn plural(count: usize, one: &str, many: &str) -> String {
    format!("{} {}", count, if count == 1 { one } else { many })
}

fn unclosed(count: usize, bracket: &str) -> String {
    if count == 1 {
        format!("a {} is opened and not closed on its line", bracket)
    } else {
        format!(
            "{} {} are opened and not closed on its line",
            count, bracket
        )
    }
}

fn joined<S: AsRef<str>>(items: &[S], last: &str) -> String {
    let items: Vec<&str> = items.iter().map(AsRef::as_ref).collect();
    if items.len() <= 1 {
        return items.concat();
    }
    format!(
        "{}{}{}",
        items[..items.len() - 1].join(", "),
        last,
        items[items.len() - 1]
    )
}

/// `a`, `a and b`, `a, b and c`.
fn all_of<S: AsRef<str>>(items: &[S]) -> String {
    joined(items, " and ")
}

/// `a`, `a or b`, `a, b or c`.
fn listing<S: AsRef<str>>(items: &[S]) -> String {
    joined(items, " or ")
}

fn address_of(token: &Token) -> &str {
    token.address.as_deref().unwrap_or("")
}

fn value_text_of(token: &Token) -> &str {
    token.value_text.as_deref().unwrap_or("")
}

/// `(token.address or token.text)`.
fn name_of(token: &Token) -> &str {
    match token.address.as_deref() {
        Some(address) if !address.is_empty() => address,
        _ => &token.text,
    }
}

fn word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// `text` at `at`, without case; the long s is an `S` to Python's `re.IGNORECASE`.
fn folded_at(chars: &[char], at: usize, text: &str) -> bool {
    let wanted: Vec<char> = text.chars().collect();
    at + wanted.len() <= chars.len()
        && wanted.iter().enumerate().all(|(i, want)| {
            let c = chars[at + i];
            c.eq_ignore_ascii_case(want) || (*want == 'S' && c == '\u{17f}')
        })
}

/// `\b` behind a word character that ends at `at`.
fn boundary_at(chars: &[char], at: usize) -> bool {
    chars.get(at).is_none_or(|c| !word_char(*c))
}

/// `(?:^|[_.])SPF\b|^\s*(?:N\d+[ \t]+)?PROC\b`, without case: a start line that names a
/// subprogram or defines a procedure.
fn subprogram_start(text: &str) -> bool {
    let chars = chars_of(text);
    for at in 0..chars.len() {
        let from = if matches!(chars[at], '_' | '.') {
            Some(at + 1)
        } else {
            None
        };
        for start in [if at == 0 { Some(0) } else { None }, from]
            .into_iter()
            .flatten()
        {
            if folded_at(&chars, start, "SPF") && boundary_at(&chars, start + 3) {
                return true;
            }
        }
    }
    let mut at = 0;
    while at < chars.len() && py_isspace(chars[at]) {
        at += 1;
    }
    let mut starts = vec![at];
    if folded_at(&chars, at, "N") {
        let mut end = at + 1;
        while end < chars.len() && chars[end].is_ascii_digit() {
            end += 1;
        }
        if end > at + 1 {
            let digits = end;
            while end < chars.len() && matches!(chars[end], ' ' | '\t') {
                end += 1;
            }
            if end > digits {
                starts.insert(0, end);
            }
        }
    }
    starts
        .into_iter()
        .any(|start| folded_at(&chars, start, "PROC") && boundary_at(&chars, start + 4))
}

/// `^;%(?:_N_)?\w+_SPF\b`, without case: a subprogram header written as a comment.
fn commented_subprogram_header(text: &str) -> bool {
    let chars = chars_of(text);
    if chars.len() < 3 || chars[0] != ';' || chars[1] != '%' {
        return false;
    }
    let mut end = 2;
    while end < chars.len() && word_char(chars[end]) {
        end += 1;
    }
    // `\w+` takes at least one character and `_SPF` ends inside the run of word characters.
    (3..end.saturating_sub(3))
        .any(|at| at + 4 <= end && folded_at(&chars, at, "_SPF") && boundary_at(&chars, at + 4))
}

/// `^;?%_N_\d+_0*[1-9]\d*_MPF\b`, without case: a data section of a Sinumerik archive.
fn archive_data_start(text: &str) -> bool {
    let chars = chars_of(text);
    let mut at = usize::from(chars.first() == Some(&';'));
    if !folded_at(&chars, at, "%_N_") {
        return false;
    }
    at += 4;
    let first = at;
    while at < chars.len() && chars[at].is_ascii_digit() {
        at += 1;
    }
    if at == first || chars.get(at) != Some(&'_') {
        return false;
    }
    at += 1;
    let second = at;
    while at < chars.len() && chars[at].is_ascii_digit() {
        at += 1;
    }
    chars[second..at].iter().any(|c| *c != '0')
        && folded_at(&chars, at, "_MPF")
        && boundary_at(&chars, at + 4)
}

/// `str.isprintable` for one character, as far as it can be told without the Unicode
/// tables: no control, format, private-use or separator character but the space.
fn py_isprintable(c: char) -> bool {
    if c == ' ' {
        return true;
    }
    if c.is_control() || py_isspace(c) {
        return false;
    }
    let code = c as u32;
    !matches!(code,
        0xAD | 0x600..=0x605 | 0x61C | 0x6DD | 0x70F | 0x890 | 0x891 | 0x8E2 | 0x180E
        | 0x200B..=0x200F | 0x202A..=0x202E | 0x2060..=0x2064 | 0x2066..=0x206F | 0xFEFF
        | 0xFFF9..=0xFFFB | 0x110BD | 0x110CD | 0x13430..=0x1343F | 0x1BCA0..=0x1BCA3
        | 0x1D173..=0x1D17A | 0xE0001 | 0xE0020..=0xE007F
        | 0xE000..=0xF8FF | 0xF0000..=0xFFFFD | 0x100000..=0x10FFFD)
}

// ---------------------------------------------------------------------------
// What a block writes
// ---------------------------------------------------------------------------

/// One code a block writes: its text, its database entry, the token and the line.
struct Written<'a> {
    code: String,
    entry: Option<&'a Json>,
    /// The place of the token in the block's tokens.
    token: usize,
    kind: Kind,
    line: i64,
    facts: Option<Rc<Facts>>,
}

/// Every code a line writes, in written order, the way the modal interpreter reads them.
/// `tokens` are all the tokens of the line; `base` is the place its first token that is not
/// whitespace has in the block.
fn written_codes<'a>(
    tokens: &[Token],
    run: &mut Run<'a>,
    line: i64,
    base: usize,
) -> Vec<Written<'a>> {
    let mut out = Vec::new();
    let mut place = base;
    for (i, token) in tokens.iter().enumerate() {
        if token.kind == Kind::Whitespace {
            continue;
        }
        let at = place;
        place += 1;
        let code = match token.kind {
            Kind::Word => {
                let address = address_of(token);
                // `M3.S1` is the code M3 with the name of its spindle.
                let assigned = modal::is_assignment(token) && named_spindle(token).is_none();
                if address.is_empty() || assigned {
                    continue;
                }
                format!("{}{}", address, value_text_of(token))
            }
            Kind::Call => {
                let code = address_of(token);
                if code.is_empty() {
                    continue;
                }
                code.to_string()
            }
            Kind::Keyword => {
                let name = name_of(token);
                let mut number = token.value_text.as_deref();
                if number.is_none() {
                    if let Some(next) = tokens[i + 1..].iter().find(|t| t.kind != Kind::Whitespace)
                    {
                        if next.address.is_none() && next.value_text.is_some() {
                            number = next.value_text.as_deref();
                        }
                    }
                }
                let mut code = name.to_string();
                if let Some(number) = number {
                    let joined = format!("{} {}", name, number);
                    if run.interp.entry(&joined).is_some() {
                        code = joined;
                    } else if let Some((whole, part)) = number.split_once('.') {
                        let short = format!("{} {}", name, whole);
                        if all_digits(whole)
                            && all_digits(part)
                            && run.interp.entry(&short).is_some()
                        {
                            code = short;
                        }
                    }
                }
                code
            }
            _ => continue,
        };
        let entry = run.interp.entry(&code);
        let facts = run.facts_of(entry);
        out.push(Written {
            code,
            entry,
            token: at,
            kind: token.kind,
            line,
            facts,
        });
    }
    out
}

/// One line of a block.
struct BlockLine {
    text: String,
    masked: Vec<char>,
    /// Where its tokens stand in the block's tokens.
    first: usize,
    count: usize,
}

/// The lines of one NC block (a Klartext `~` list, an Okuma `$` line) and what they say.
struct Block<'a> {
    line: i64,
    lines: Vec<BlockLine>,
    /// Every token of the block that is not whitespace, and the line each stands on.
    tokens: Vec<Token>,
    token_lines: Vec<i64>,
    written: Vec<Written<'a>>,
    /// The modal cycle in force before the block's first line was applied.
    cycle_before: Option<String>,
    /// The frames open before the block's first line was applied, and the line of each; only where
    /// a rule names a frame.
    frames_before: Vec<(String, i64)>,
    /// A line of a data entry (Fanuc `G10 L52` … `G11`, without the end line): its words are
    /// parameter numbers and table values, so no check of a block applies.
    data: bool,
    /// Its words are the arguments of a macro, so a `T` or an `M6` among them changes no tool.
    to_macro: bool,
}

impl<'a> Block<'a> {
    fn entries(&self) -> Vec<&'a Json> {
        self.written.iter().filter_map(|w| w.entry).collect()
    }

    /// Which block of a two-block cycle this block is (`modal::block_cycle_of`).
    fn cycle_block(&self) -> Option<i64> {
        modal::block_cycle_of(&self.entries(), &self.tokens)
    }

    fn text(&self) -> String {
        let parts: Vec<&str> = self.lines.iter().map(|line| py_strip(&line.text)).collect();
        parts.join(" ")
    }

    fn line_tokens(&self, line: &BlockLine) -> &[Token] {
        &self.tokens[line.first..line.first + line.count]
    }
}

// ---------------------------------------------------------------------------
// The run
// ---------------------------------------------------------------------------

struct Row {
    line: i64,
    check: usize,
    severity: &'static str,
    message: String,
}

#[derive(Clone, Copy, PartialEq)]
enum StopKind {
    Never,
    Code,
    ToolChange,
}

/// What a rule of `numbering.references` finds on a line.
struct ReferenceHit<'r> {
    found: Option<Match>,
    addresses: &'r Vec<String>,
    /// The value names a block of this file (`own`, `file`, or a call of the program by its own number).
    local: bool,
    /// The targets stand in brackets behind the trigger (Fagor `#RPT [N1,N2]`).
    bracketed: bool,
    /// `program: "file"`: the block may stand in another part of the file.
    in_file: bool,
}

/// The program that holds the block a word names (`numbering.references`).
#[derive(Clone, Copy, PartialEq)]
enum Target {
    Own,
    /// D7.7: this program, or another part of the file (Fagor `#ABORT`).
    File,
    /// The program a `P` of the line names (Fanuc `M98 P1000 Q500`).
    Called,
    Elsewhere,
}

/// The lowest and the highest position of an axis in work coordinates.
struct WorkRange {
    lowest: Decimal,
    low_line: i64,
    low_word: String,
    highest: Decimal,
    high_line: i64,
    high_word: String,
    /// The line where the span first grew past the travel.
    line: Option<i64>,
}

type ClassKey = (String, Vec<usize>, Vec<usize>, String, bool, Option<i64>);
type ReadingKey = (String, bool, String, String);
/// What a literal is worth, or the readings to ask about (`machine::resolve_value`).
type Resolved = Rc<(Option<String>, Vec<Reading>)>;
/// The tapping call in force (code, line) and the first speed word or move written
/// behind it (line, what it is, the block).
type TapPending = (String, i64, Option<(i64, &'static str, String)>);
/// What the words of one block share when their numbers are read: the entries the
/// block writes, the entries in force, what the modes in force lend, and the block of
/// a two-block cycle.
type BlockReading<'a> = (Vec<&'a Json>, Vec<&'a Json>, Vec<Json>, Option<i64>);

/// One run of the program checks over a document or a selection.
struct Run<'a> {
    context: &'a Json,
    profile: &'a Json,
    cp: &'a CompiledProfile,
    codes: Vec<&'a Json>,
    interp: ModalInterpreter<'a>,
    machine: Json,
    enabled: Vec<bool>,
    first: i64,
    selection: bool,
    above: Vec<String>,
    from_start: bool,

    rows: Vec<(i64, usize, Row)>,
    dropped: usize,
    kept: [usize; 3],
    reading_rows: Vec<(i64, String)>,
    every_number: Option<(i64, String)>,
    readings_dropped: usize,
    last_tool: Option<String>,
    tool_lengths: HashMap<usize, (i64, usize)>,
    tool_mix_reported: bool,
    notes: Vec<Json>,
    noted: HashSet<&'static str>,
    facts: HashMap<usize, Rc<Facts>>,
    classes: HashMap<ClassKey, Option<String>>,
    readings: HashMap<ReadingKey, Resolved>,
    units: String,

    // -- the profile --
    lathe: bool,
    axes: HashSet<String>,
    speed_address: String,
    tool_address: Option<String>,
    main_spindle: Option<String>,
    feed_address: String,
    rapid_word: Option<String>,
    speed_limit_words: HashSet<String>,
    comment_rules: Vec<&'a Json>,
    paren_comments: bool,
    strings: bool,
    max_line: Option<i64>,
    max_digits: Option<i64>,
    max_m: Option<i64>,
    /// `syntax.keepUnreadBlocks`, as [`unread::axes_of`] reads it.
    unread_axes: Option<HashSet<String>>,
    sequence_names: bool,
    has_labels: bool,
    /// D7.7: a label is a name in brackets (Fagor `[HOLES]`), and so is a jump to it.
    bracket_labels: bool,
    /// `syntax.codeSuffix.address` and `syntax.macros`: words that may start or stop a spindle
    /// (Fagor `M3.S1`, a line that is `"NAME"`).
    suffix_address: Option<String>,
    /// D7.7 `syntax.blockNumber.targetMark`: the mark behind the number of a jump target (`N90:`).
    target_mark: Option<String>,
    macros: bool,
    /// D7.7: the control's structure words start with `$` and come in pairs (`FLOW_PAIRS`).
    flow_words: bool,
    end_record: bool,
    /// The profile knows the keyword `END PGM` (Klartext): the name of the last block in a finding.
    end_pgm: bool,
    /// `program.callsAfterEnd`: calls with a program number behind the end only list the
    /// programs a variable can call (Brother).
    calls_after_end: bool,
    /// `program.partStart`: a line that starts the part of another turret (Mazak `G109 L2`). The
    /// blocks behind the end of the part before it run.
    part_start: Option<Regex>,
    /// A part of a turret has started: the other part can start and stop the spindle of this one.
    in_part: bool,
    /// `syntax.maxLoopNumber`: the highest number of `DO` and `END`.
    max_loop_number: i64,
    main_needs_end: bool,
    subprogram_file: bool,
    untitled: bool,
    keywords: HashSet<String>,
    upper_only: bool,
    tool_trigger: Option<&'a Regex>,
    tool_ignore: Option<&'a Regex>,
    tool_pattern: Option<&'a Regex>,
    tool_from_before: bool,
    /// `toolCall.toolFrom` is `same-line-or-last`: a change without a tool word loads the
    /// one written before it.
    tool_from_last: bool,
    /// Of several tool words in a block the control takes the rightmost (Okuma machining centre:
    /// programming manual OSP-P11M p. 68), read off the profile's own `toolCall.tool`.
    rightmost_tool: bool,
    program_start: Vec<&'a Regex>,
    program_end: Vec<&'a Regex>,
    stop_patterns: Vec<&'a Regex>,
    end_patterns: Vec<&'a Regex>,
    call_patterns: Vec<&'a Regex>,
    references: Vec<(&'a Regex, Vec<String>, Target)>,
    /// D7.7 `numbering.references[].inBrackets`: the targets stand in the brackets behind the
    /// trigger (Fagor `#RPT [N30,N60,3]`), in the order of `references`.
    in_brackets: Vec<bool>,
    name_alone: bool,
    tape_marker: bool,
    trigger_reads_tool: bool,
    tool_form_of: HashMap<usize, usize>,
    tool_forms: bool,
    unit_system: bool,
    tool_word_variant: bool,
    gcode_systems: bool,
    tool_word_stated: bool,
    presets: Vec<&'a Json>,
    mark_lines: HashSet<i64>,
    /// The control is a Heidenhain TNC (its words hold `FUNCTION TCPM`): it takes no tool call while
    /// `M128` or `FUNCTION TCPM` is on ([`check_tool_under_tcp`]).
    tcp_signs: Option<TcpSigns>,
    /// The labels of a TNC ([`check_tnc_labels`]).
    label_signs: Option<LabelSigns>,

    // -- the database --
    has_spindle: bool,
    has_motion: bool,
    has_clamp: bool,
    has_exit_speed: bool,
    has_defined: bool,
    spindle_heads: HashSet<String>,
    tap_calls: HashSet<String>,
    tap_cycles: HashSet<String>,
    cancel_rule: bool,
    reads_numbers: bool,

    // -- the limits --
    has_limits: bool,
    spindle_limits: HashMap<String, Decimal>,
    travel_units: Option<String>,
    travel: HashMap<String, (Decimal, Decimal)>,
    check_speeds: bool,
    check_travel: bool,
    /// Why the travel is not checked, for the note at the end ([`run::program_refusal`]).
    travel_unread: Option<String>,
    has_surface: bool,
    has_rpm: bool,
    twins: HashSet<String>,
    diameter_words: HashSet<String>,
    angular: HashSet<String>,
    speed_missing: Vec<(String, i64)>,
    travel_missing: Vec<(String, i64)>,

    // -- the state of the program being read --
    running: HashSet<String>,
    /// The spindles of a control whose M functions name one (`syntax.codeSuffix`, Fagor `M3.S1`):
    /// they are followed here and not in `running`.
    named: Option<NamedSpindles>,
    spindle_known: bool,
    /// The machine has a turning spindle beside the milling spindle (Brother).
    has_turning: bool,
    /// Whether the turning spindle runs is known: from the start of a program, or since a code
    /// that selects or drives a spindle.
    turning_known: bool,
    /// ... and a code of the program says so. Until then a program that ends with `M99` may be
    /// called with the turning spindle running.
    turning_sure: bool,
    /// The program has an end that ends it (`M30`), so nothing calls it.
    main_program: bool,
    /// The cuts without a spindle where the turning spindle may run: kept for a main program.
    turning_rows: Vec<(usize, i64, String, usize)>,
    /// The work offset the program wrote last: its code, and the number written with it
    /// (`G54.1 P2`). `None` where it is not known.
    offset_in_use: Option<(String, Option<String>)>,
    spindle_ever: bool,
    stop: (StopKind, i64, String),
    stop_reported: bool,
    motion_modal: Option<&'static str>,
    motion_code: Option<String>,
    /// The radius compensations in force, the last one written at the end: the place of the group
    /// in `ModalInterpreter::comp_groups`, the code and its line. An Okuma machining centre has two
    /// at the same time (`G41` and `G44`).
    radius_comp: Vec<(usize, String, i64)>,
    length_comp: Option<(String, i64)>,
    /// The frames the block in hand opens a second time: the code, and the line that opened it
    /// before.
    again: Vec<(String, i64)>,
    /// The first block of the program, or the first one behind its end: a frame opened above it does
    /// not count as the first of two. `None` until that block is read.
    frames_from: Option<i64>,
    /// The last frame given in several blocks (`frameParts`): the code, the value that says so and
    /// the numbers of its blocks.
    frame_parts: Option<(String, String, Vec<String>)>,
    mcall: Option<(String, i64)>,
    in_contour: bool,
    cancelled: Option<(i64, String)>,
    cancel_reported: bool,
    tap_pending: Option<TapPending>,
    zero_speed: Option<(String, i64)>,
    clamp_reported: bool,
    css_thread_reported: bool,
    /// The findings of these two checks, which later blocks are true for as well.
    clamp_once: Once,
    css_thread_once: Once,
    defined_seen: bool,
    defined_known: bool,
    /// What the cycle defined last does with the spindle at its call (a TNC); `None` before one.
    called_cycle: Option<CalledCycle>,
    /// The file defined a cycle the code data describes. Before one, a call is not judged.
    described_seen: bool,
    pass_live: Option<(String, i64)>,
    system_c_reported: bool,
    iso_reported: bool,
    never_rows: Vec<(i64, String, usize)>,
    work_range: Vec<(String, WorkRange)>,
    /// The line whose `M128` or `FUNCTION TCPM` is on for certain ([`check_tool_under_tcp`]).
    tcp_sure: Option<i64>,
    /// A jump stands above in this program, so a label may be reached with another state.
    jumped: bool,
    /// What the program runs that does not stand where it runs (Fagor), and the number of the
    /// first line it was read from.
    unseen: Option<(Rc<Unseen>, i64)>,

    // -- the ways of the program --
    /// What the findings rest on that need a run to come to them.
    trace: Trace,
    /// The codes and the groups of frames that `conflicts` of the code database names, as `code:G68`
    /// and `frame:mirror`.
    places: HashSet<String>,
    /// The finding for the spindle stop in force, and the one for the cancelled offset.
    stop_gate: Option<usize>,
    /// The first finding of the program being read, among those of `trace`.
    program_gates: usize,
    cancel_gate: Option<usize>,
    /// The line that switched the constant surface speed on.
    surface_from: Option<i64>,
}

/// What makes the state of `M128` uncertain in a TNC program, on the masked line.
struct TcpSigns {
    /// `FN 9` to `FN 12` with their `GOTO`, and `D09` to `D12` of DIN/ISO.
    jump: Regex,
    /// A label (not label 0): `LBL 3`, `G98 L3`. A `CALL LBL` or a `GOTO LBL` is none.
    label: Regex,
    /// The last block of a DIN/ISO program under any number or none (`N1240 %PART G71 *`); the
    /// profile knows it as `N99999999`.
    closes: Regex,
    /// What runs a program or a cycle this run does not read, or another mode of the machine.
    other: Regex,
}

impl TcpSigns {
    fn new() -> Option<TcpSigns> {
        let regex = |source: &str| {
            let flags = Flags {
                ignore_case: true,
                ecma: true,
            };
            Regex::new(source, flags).ok()
        };
        Some(TcpSigns {
            jump: regex(r"(?<![A-Z_])(?:GOTO(?![A-Z_])|D(?:0?9|1[0-2])(?!\d))")?,
            label: regex(
                r"^\s*(?:\d+\s+)?(?:/\s*)?LBL(?![A-Z_])(?!\s*0(?![\d.]))|(?<![A-Z_])G98\s*L(?!\s*0(?![\d.]))",
            )?,
            closes: regex(r"^\s*(?:N\d+\s*)?%(?=\s?[^\s*;:]+\s+G7[01](?!\d))")?,
            other: regex(
                r"CYCL\s+DEF\s+12(?!\d)|(?<![A-Z_])G39(?!\d)|SEL\s+CYCLE|CALL\s+SELECTED|FUNCTION\s+MODE",
            )?,
        })
    }
}

/// How a TNC program writes its labels, on the line without its comment. The label is the group
/// `number` or `name`; a label in a parameter (`CALL LBL QS5`, `P03 Q5`) matches nothing.
///
/// iTNC 530 Klartext, NC SW 340490 (2010), p. 272-275; TNC 640 Klartext and DIN/ISO, p. 246-250
/// (labels) and p. 277-279 (the jumps); TNC 426 Klartext p. 372-373, DIN/ISO p. 258-259.
struct LabelSigns {
    /// `LBL 4`, `LBL "UP1"`; `G98 L4`, `G98 L "UP1"`.
    set: Regex,
    /// A label that `set` may not read (`G98` without a plain `L`).
    any_set: Regex,
    /// `CALL LBL 4 REP 3`; `L4,3`, `L "UP1",0`: `L` is the first word of the block.
    call: Regex,
    /// `FN 9: IF … GOTO LBL 5` to `FN 12`; `D09 … P03 5` to `D12`.
    jump: Regex,
}

impl LabelSigns {
    fn new(klartext: bool) -> Option<LabelSigns> {
        let regex = |source: &str| {
            let flags = Flags {
                ignore_case: true,
                ecma: true,
            };
            Regex::new(source, flags).ok()
        };
        const LABEL: &str = r#"\s*(?:(?<number>\d+)(?![\d.])|"(?<name>[^"]*)")"#;
        let block = if klartext {
            r"^\s*(?:/\s*)?(?:\d+\s+)?(?:/\s*)?"
        } else {
            r"^\s*(?:/\s*)?(?:N\d+\s*)?(?:/\s*)?"
        };
        Some(if klartext {
            LabelSigns {
                set: regex(&format!("{block}LBL{LABEL}"))?,
                any_set: regex(&format!("{block}LBL(?![A-Z_])"))?,
                call: regex(&format!(r"{block}CALL\s+LBL{LABEL}"))?,
                jump: regex(&format!(
                    r"{block}FN\s*(?:0?9|1[0-2])(?!\d).*GOTO\s*LBL{LABEL}"
                ))?,
            }
        } else {
            LabelSigns {
                set: regex(&format!(r"(?<![A-Z_])G98\s*L{LABEL}"))?,
                any_set: regex(r"(?<![A-Z_])G98(?![\d.])")?,
                // `G99 T1 L+0 R+5` is a tool, and so is no call.
                call: regex(&format!(r"{block}(?!.*(?<![A-Z_])G9[89](?![\d.]))L{LABEL}"))?,
                jump: regex(&format!(
                    r"{block}D(?:0?9|1[0-2])(?!\d).*(?<![A-Z_])P03(?!\d){LABEL}"
                ))?,
            }
        })
    }

    /// The label a match names: `4` (a number without its leading zeros) or `"UP1"`, as written.
    fn label(regex: &Regex, chars: &[char]) -> Option<String> {
        let found = regex.search(chars)?;
        match named_group(regex, chars, &found, "number") {
            Some(number) => Some(int_text(&number)),
            None => named_group(regex, chars, &found, "name").map(|name| format!("\"{name}\"")),
        }
    }
}

/// The labels of one TNC program and what goes to them.
#[derive(Default)]
struct TncLabels {
    /// Each label set, but label 0: its line, and whether the block can be skipped (`/`).
    set: BTreeMap<String, Vec<(i64, bool)>>,
    /// A label stands in the program that is not read.
    unread: bool,
    /// Each call, repeat and jump with its label.
    uses: Vec<LabelUse>,
}

struct LabelUse {
    label: String,
    line: i64,
    jump: bool,
    /// The block as the message shows it.
    text: String,
}

fn pattern_kind<'a>(cp: &'a CompiledProfile, kind: &str) -> Vec<&'a Regex> {
    cp.patterns
        .outline
        .iter()
        .filter(|(known, _)| known.as_str() == Some(kind))
        .map(|(_, regex)| regex)
        .collect()
}

impl<'a> Run<'a> {
    fn new(
        context: &'a Json,
        cp: &'a CompiledProfile,
        entries: Rc<CodeEntries<'a>>,
        scope: Scope,
    ) -> Run<'a> {
        let profile = context.get("profile");
        let all_codes = entries.json();
        let codes: Vec<&'a Json> = all_codes
            .iter()
            .filter(|code| code.as_obj().is_some())
            .collect();
        let interp = ModalInterpreter::with_entries(Some(cp), entries);
        let machine = machine::machine_params(context);

        let params = context.get("params");
        let enabled: Vec<bool> = CHECKS
            .iter()
            .map(|(id, _)| !params.get(id).is_false())
            .collect();

        let (first, selection) = (scope.first, scope.selection);
        let from_start = !scope.unprimed();
        let above = scope.preceding;

        let addresses = profile.get("addresses");
        let syntax = profile.get("syntax");
        let patterns = &cp.patterns;
        let mut run = Run {
            context,
            profile,
            cp,
            codes,
            interp,
            machine,
            enabled,
            first,
            selection,
            above,
            from_start,
            rows: Vec::new(),
            dropped: 0,
            kept: [0; 3],
            reading_rows: Vec::new(),
            every_number: None,
            readings_dropped: 0,
            last_tool: None,
            tool_lengths: HashMap::new(),
            tool_mix_reported: false,
            notes: Vec::new(),
            noted: HashSet::new(),
            facts: HashMap::new(),
            classes: HashMap::new(),
            readings: HashMap::new(),
            units: "mm".to_string(),

            lathe: modal::machine_type_of(profile) == "lathe",
            axes: addresses
                .get("axes")
                .items()
                .iter()
                .filter_map(upper_text)
                .collect(),
            speed_address: upper_text(addresses.get("spindle")).unwrap_or_else(|| "S".to_string()),
            tool_address: upper_text(addresses.get("tool")),
            main_spindle: addresses
                .get("mainSpindle")
                .as_str()
                .map(py_strip)
                .filter(|main| !main.is_empty())
                .map(str::to_string),
            feed_address: upper_text(addresses.get("feed")).unwrap_or_else(|| "F".to_string()),
            rapid_word: upper_text(addresses.get("rapid")),
            speed_limit_words: addresses
                .get("speedLimitWords")
                .items()
                .iter()
                .filter_map(|word| word.as_str().map(upper))
                .collect(),
            comment_rules: syntax.get("comments").items().iter().collect(),
            paren_comments: false,
            strings: syntax.get("strings").is_true(),
            max_line: py_int(syntax.get("maxLineLength")),
            max_digits: py_int(syntax.get("maxWordDigits")),
            max_m: py_int(syntax.get("maxMCodes")),
            unread_axes: unread::axes_of(profile),
            sequence_names: syntax.get("sequenceNames").is_true(),
            has_labels: syntax
                .get("labels")
                .as_str()
                .is_some_and(|text| !text.is_empty()),
            end_record: profile.get("program").get("endRecord").is_true(),
            end_pgm: syntax
                .get("keywords")
                .items()
                .iter()
                .any(|word| word.as_str().is_some_and(|word| upper(word) == "END PGM")),
            calls_after_end: profile.get("program").get("callsAfterEnd").is_true(),
            part_start: tap_words::part_start_of(profile),
            in_part: false,
            max_loop_number: syntax.get("maxLoopNumber").as_int().unwrap_or(DO_NUMBERS),
            main_needs_end: false,
            subprogram_file: false,
            untitled: false,
            keywords: syntax
                .get("keywords")
                .items()
                .iter()
                .filter_map(|word| word.as_str().map(upper))
                .collect(),
            // `syntax.keepNameCase`: names may differ by case only, and whether the control reads
            // its code in lower case is not stated.
            upper_only: profile.get("editing").get("forceUppercase").is_true()
                && !syntax.get("keepNameCase").is_true(),
            bracket_labels: lex::has_bracket_labels(cp),
            suffix_address: upper_text(syntax.get("codeSuffix").get("address")),
            target_mark: upper_text(syntax.get("blockNumber").get("targetMark")),
            macros: !syntax.get("macros").is_null(),
            flow_words: syntax
                .get("keywords")
                .items()
                .iter()
                .any(|word| word.as_str().is_some_and(|word| upper(word) == "$ENDIF")),
            tool_trigger: patterns.tool_trigger.as_ref(),
            tool_ignore: patterns.tool_ignore.as_ref(),
            tool_pattern: patterns.tool.as_ref(),
            tool_from_before: profile.get("toolCall").get("toolFrom").as_str()
                == Some("last-before"),
            tool_from_last: profile.get("toolCall").get("toolFrom").as_str()
                == Some("same-line-or-last"),
            rightmost_tool: false,
            program_start: patterns.program_start.iter().collect(),
            program_end: patterns.program_end.iter().collect(),
            stop_patterns: pattern_kind(cp, "stop"),
            end_patterns: pattern_kind(cp, "end"),
            call_patterns: pattern_kind(cp, "subprogram-call"),
            references: Vec::new(),
            in_brackets: Vec::new(),
            name_alone: false,
            tape_marker: false,
            trigger_reads_tool: false,
            tool_form_of: HashMap::new(),
            tool_forms: false,
            unit_system: false,
            tool_word_variant: false,
            gcode_systems: false,
            tool_word_stated: false,
            presets: Vec::new(),
            mark_lines: HashSet::new(),
            tcp_signs: syntax
                .get("keywords")
                .items()
                .iter()
                .any(|word| {
                    word.as_str()
                        .is_some_and(|word| upper(word) == "FUNCTION TCPM")
                })
                .then(TcpSigns::new)
                .flatten(),
            label_signs: None,

            has_spindle: false,
            has_motion: false,
            has_clamp: false,
            has_exit_speed: false,
            has_defined: false,
            spindle_heads: HashSet::new(),
            tap_calls: HashSet::new(),
            tap_cycles: HashSet::new(),
            cancel_rule: false,
            reads_numbers: false,

            has_limits: false,
            spindle_limits: HashMap::new(),
            travel_units: None,
            travel: HashMap::new(),
            check_speeds: false,
            check_travel: false,
            travel_unread: None,
            has_surface: false,
            has_rpm: false,
            twins: HashSet::new(),
            diameter_words: HashSet::new(),
            angular: HashSet::new(),
            speed_missing: Vec::new(),
            travel_missing: Vec::new(),

            running: HashSet::new(),
            named: None,
            spindle_known: false,
            has_turning: false,
            turning_known: false,
            turning_sure: false,
            main_program: false,
            turning_rows: Vec::new(),
            offset_in_use: None,
            spindle_ever: false,
            stop: (StopKind::Never, 0, String::new()),
            stop_reported: false,
            motion_modal: None,
            motion_code: None,
            radius_comp: Vec::new(),
            length_comp: None,
            again: Vec::new(),
            frames_from: None,
            frame_parts: None,
            mcall: None,
            in_contour: false,
            cancelled: None,
            cancel_reported: false,
            tap_pending: None,
            zero_speed: None,
            clamp_reported: false,
            css_thread_reported: false,
            clamp_once: Once::default(),
            css_thread_once: Once::default(),
            defined_seen: false,
            defined_known: false,
            called_cycle: None,
            described_seen: false,
            pass_live: None,
            system_c_reported: false,
            iso_reported: false,
            never_rows: Vec::new(),
            trace: Trace::default(),
            places: HashSet::new(),
            stop_gate: None,
            program_gates: 0,
            cancel_gate: None,
            surface_from: None,
            work_range: Vec::new(),
            tcp_sure: None,
            jumped: false,
            unseen: None,
        };
        run.read_profile();
        run.read_database();
        run.read_limits();
        run.reset_program();
        let mut units = run.interp.units().value.clone();
        if units != "mm" && units != "inch" {
            units = run
                .machine
                .get("params")
                .get("units")
                .as_str()
                .unwrap_or("")
                .to_string();
        }
        run.units = if units == "mm" || units == "inch" {
            units
        } else {
            "mm".to_string()
        };
        run
    }

    // -- what the profile and the database offer ------------------------------

    fn read_profile(&mut self) {
        if self.tcp_signs.is_some() && self.on(JUMP_TARGETS) {
            self.label_signs = LabelSigns::new(self.end_pgm);
        }
        let profile = self.profile;
        let syntax = profile.get("syntax");
        self.paren_comments = self
            .comment_rules
            .iter()
            .any(|rule| rule.get("start").as_str() == Some("("));
        let program = profile.get("program");
        let extensions: HashSet<String> = profile
            .get("files")
            .get("extensions")
            .items()
            .iter()
            .filter_map(|e| e.as_str().map(str::to_lowercase))
            .collect();
        // A main program has to end with an end code (`SUBPROGRAM_EXTENSIONS`).
        self.main_needs_end = SUBPROGRAM_EXTENSIONS
            .iter()
            .any(|e| extensions.contains(*e))
            && program.get("end").truthy();
        let document = self.context.get("document");
        let name = match document.get("name") {
            name @ Json::Str(_) => name,
            _ => document.get("path"),
        };
        // The document is a subprogram file by its extension.
        self.subprogram_file = name
            .as_str()
            .and_then(|name| name.rsplit_once('.'))
            .is_some_and(|(_, extension)| {
                SUBPROGRAM_EXTENSIONS.contains(&extension.to_lowercase().as_str())
            });
        // The document has never been saved (no path): no file name says what it holds.
        self.untitled = !document
            .get("path")
            .as_str()
            .is_some_and(|path| !path.is_empty());

        let raw_refs = profile.get("numbering").get("references").items();
        for ((trigger, addresses), raw) in self.cp.patterns.references.iter().zip(raw_refs) {
            // A jump inside its own program: rewritten by a renumber and naming a block of
            // the program it stands in.
            let own = match raw.as_obj().and_then(|raw| raw.get("program")) {
                None => true,
                Some(program) => program.as_str() == Some("own"),
            };
            let program = raw.as_obj().and_then(|raw| raw.get("program"));
            let target = if program.and_then(Json::as_str) == Some("called") {
                Target::Called
            } else if program.and_then(Json::as_str) == Some("file") {
                Target::File
            } else if !raw.get("rewrite").is_false() && own {
                Target::Own
            } else {
                Target::Elsewhere
            };
            self.in_brackets.push(raw.get("inBrackets").is_true());
            self.references.push((
                trigger,
                addresses.iter().map(|a| upper(a)).collect(),
                target,
            ));
        }

        // A program name has to stand alone where every start pattern ends the line.
        self.name_alone = !self.program_start.is_empty()
            && program
                .get("start")
                .items()
                .iter()
                .all(|source| py_str(source).trim_end_matches(py_isspace).ends_with('$'));

        // The tape marker: what a lone `%` is to this profile, when it has no file header.
        let has_header = syntax
            .get("header")
            .as_str()
            .is_some_and(|text| !text.is_empty());
        let (tokens, _) = lex::tokenize_line("%", self.cp, None);
        self.tape_marker =
            !has_header && tokens.len() == 1 && tokens[0].kind == Kind::ProgramMarker;

        // The forms of the tool word: the runs of lengths the tool rule describes.
        let word = |n: usize| format!("T{}", "1".repeat(n));
        self.trigger_reads_tool = self
            .tool_trigger
            .is_some_and(|trigger| (1..=10).any(|n| search(trigger, &word(n))));
        let lengths: Vec<usize> = (1..=10)
            .filter(|n| self.describes_tool_word(&word(*n)))
            .collect();
        let mut runs: Vec<Vec<usize>> = Vec::new();
        for n in lengths {
            match runs.last_mut() {
                Some(last) if *last.last().unwrap() == n - 1 => last.push(n),
                _ => runs.push(vec![n]),
            }
        }
        for (i, lengths) in runs.iter().enumerate() {
            for n in lengths {
                self.tool_form_of.insert(*n, i);
            }
        }
        self.tool_forms = runs.len() == 2;
        self.rightmost_tool = self
            .tool_address
            .as_ref()
            .zip(self.tool_pattern)
            .is_some_and(|(address, pattern)| {
                let two = chars_of(&format!("{address}1 {address}2"));
                pattern.search(&two).is_some_and(|found| {
                    named_group(pattern, &two, &found, "tool").as_deref() == Some("2")
                })
            });

        let decl = profile.get("machineParams");
        // A profile whose presets disagree about a number written with a point is a unit
        // system: every number depends on the machine, so `machineReading` says it once.
        if let Some(sample) = lex::parse_number("1.") {
            let (value, readings) =
                machine::resolve_value(&sample, Some("length"), &self.machine, profile, "mm");
            self.unit_system = value.is_none() && !readings.is_empty();
        }
        let has_variant = |id: &str| {
            decl.get("variants")
                .items()
                .iter()
                .any(|variant| variant.get("id").as_str() == Some(id))
        };
        self.tool_word_variant = has_variant("toolWord");
        self.gcode_systems = has_variant("gcodeSystem");
        self.tool_word_stated = self
            .machine
            .get("source")
            .get("variants")
            .get("toolWord")
            .as_str()
            == Some("machine");
        self.presets = decl
            .get("numberInput")
            .get("presets")
            .items()
            .iter()
            .collect();
        self.mark_lines = channels::sync_marks(self.context, None)
            .iter()
            .filter_map(|mark| mark.get("line").as_int())
            .collect();
    }

    fn read_database(&mut self) {
        let codes = &self.codes;
        let entries = &self.interp.entries;
        let sets_of = |entry: &'a Json| entries.of(entry).sets;
        let any_sets = |member: &str| codes.iter().any(|e| sets_of(e).has(member));
        self.has_spindle = any_sets("spindle") || any_sets("toolSpindle");
        self.has_turning = codes
            .iter()
            .any(|e| e.get("group").as_str() == Some("turningSpindle"));
        self.has_motion = codes
            .iter()
            .any(|e| matches!(sets_of(e).get("motion").as_str(), Some("rapid" | "feed")));
        self.has_clamp = codes.iter().any(|e| sets_of(e).get("speedLimit").is_true())
            || !self.speed_limit_words.is_empty();
        self.has_exit_speed = codes
            .iter()
            .any(|e| sets_of(e).get("exitSpeed").as_str() == Some("zero"));
        self.has_defined = codes
            .iter()
            .any(|e| sets_of(e).get("cycle").as_str() == Some("define"))
            && codes.iter().any(|e| {
                matches!(
                    sets_of(e).get("cycle").as_str(),
                    Some("call" | "call-modal")
                )
            });
        let mut places: HashSet<String> = HashSet::new();
        for entry in codes {
            let read = entries.of(entry);
            let rows = read.word_conflicts();
            let own = entry.get("conflicts").items().iter();
            let own = own.filter_map(Json::as_str);
            let words = rows.iter().flat_map(|row| &row.conflicts);
            for name in own.chain(words.map(String::as_str)) {
                if let Some(raw) = name.strip_prefix("code:") {
                    let code = upper(&code_of(self.interp.entry(raw), raw));
                    places.insert(format!("code:{code}"));
                } else if name.starts_with("frame:") {
                    places.insert(name.to_string());
                }
            }
        }
        self.places = places;
        self.spindle_heads = codes
            .iter()
            .filter(|e| {
                sets_of(e).get("spindle").truthy() || sets_of(e).get("toolSpindle").truthy()
            })
            .map(|e| head_of(&code_of(Some(e), "")))
            .collect();
        self.tap_calls = codes
            .iter()
            .filter(|e| {
                entries.of(e).tapping && !entries.of(e).modal && !sets_of(e).get("cycle").truthy()
            })
            .map(|e| upper(&code_of(Some(e), "")))
            .collect();
        self.tap_cycles = codes
            .iter()
            .filter(|e| {
                entries.of(e).tapping
                    && entries.of(e).modal
                    && sets_of(e).get("cycle").as_str() == Some("start")
            })
            .map(|e| upper(&code_of(Some(e), "")))
            .collect();
        // An offset cancel on a turret (`T0100`) is the tool rule's `ignore` on a lone tool word.
        self.cancel_rule = self.lathe
            && self.tool_ignore.is_some()
            && self.tool_address.is_some()
            && self.on(OFFSET_CANCEL_CUT);
        let chosen = self.machine.get("source").get("numberInput").as_str() == Some("machine");
        let number_input = self.machine.get("params").get("numberInput");
        let reading = if chosen {
            // A machine reads every literal one way unless a point decides (increments).
            number_input.get("mode").as_str() == Some("increment")
                || number_input.get("classes").as_obj().is_some_and(|classes| {
                    classes
                        .iter()
                        .any(|(_, class)| class.get("mode").as_str() == Some("increment"))
                })
        } else {
            self.presets.len() > 1
        };
        self.reads_numbers = (self.on(MACHINE_READING) && reading)
            || (self.on(WORD_DIGITS) && self.max_digits.is_some());
    }

    /// `speedLimit` and `travelLimit`: the machine's limits block (plan §6.4), as numbers.
    fn read_limits(&mut self) {
        let limits = cycles::machine_limits(self.context);
        self.has_limits = limits.is_some();
        let limits = limits.unwrap_or(&Json::Null);
        if let Some(spindle) = limits.get("spindle").as_obj() {
            for (key, value) in spindle.iter() {
                if let Some(number) = limit_number(value) {
                    if !key.is_empty() && number > Decimal::zero() {
                        let key = if key == "main" {
                            key.to_string()
                        } else {
                            upper(key)
                        };
                        self.spindle_limits.insert(key, number);
                    }
                }
            }
        }
        self.travel_units = limits
            .get("units")
            .as_str()
            .filter(|units| matches!(*units, "mm" | "inch"))
            .map(str::to_string);
        if let Some(travel) = limits.get("travel").as_obj() {
            for (key, span) in travel.iter() {
                if let (Some(low), Some(high)) =
                    (limit_number(span.get("min")), limit_number(span.get("max")))
                {
                    if !key.is_empty() && low < high {
                        self.travel.insert(upper(key), (low, high));
                    }
                }
            }
        }
        self.check_speeds = self.has_limits && self.on(SPEED_LIMIT);
        self.check_travel = self.has_limits && self.on(TRAVEL_LIMIT);
        let entries = &self.interp.entries;
        self.has_surface = self
            .codes
            .iter()
            .any(|e| entries.of(e).sets.text("speedUnit") == Some("surface"));
        self.has_rpm = self
            .codes
            .iter()
            .any(|e| entries.of(e).sets.text("speedUnit") == Some("rpm"));
        self.twins = modal::incremental_axes(self.profile)
            .into_iter()
            .map(|(word, _)| word)
            .collect();
        self.diameter_words = modal::diameter_axes(self.profile).into_iter().collect();
        self.angular = self
            .profile
            .get("addresses")
            .get("angular")
            .items()
            .iter()
            .filter_map(|a| a.as_str().map(upper))
            .collect();
    }

    /// The [`Facts`] of a database entry, worked out once.
    fn facts_of(&mut self, entry: Option<&'a Json>) -> Option<Rc<Facts>> {
        let entry = entry?;
        let key = entry as *const Json as usize;
        if let Some(facts) = self.facts.get(&key) {
            return Some(facts.clone());
        }
        let read = self.interp.entries.of(entry);
        let facts = Rc::new(Facts::new(read, &self.tap_calls, &self.tap_cycles));
        self.facts.insert(key, facts.clone());
        Some(facts)
    }

    // -- state ----------------------------------------------------------------

    /// The open frames and the line of each, where a rule of the dialect names a frame.
    fn frames_in_force(&self) -> Vec<(String, i64)> {
        if self.places.is_empty() {
            return Vec::new();
        }
        let frames = self.interp.open_frames().into_iter();
        frames.map(|f| (f.code, f.line)).collect()
    }

    /// The state at the start of a program (a start marker resets it).
    fn reset_program(&mut self) {
        self.flush_never();
        let known = self.from_start;
        self.running = HashSet::new();
        self.named = self.names_spindles().then(|| NamedSpindles::new(known));
        self.in_part = false;
        self.spindle_known = known;
        self.turning_known = known;
        self.turning_sure = !self.has_turning;
        self.main_program = false;
        self.offset_in_use = None;
        self.spindle_ever = false;
        self.stop = (StopKind::Never, 0, String::new());
        self.stop_reported = false;
        self.motion_modal = None;
        self.motion_code = None;
        self.radius_comp.clear();
        self.length_comp = None;
        self.frames_from = None;
        self.mcall = None;
        self.in_contour = false;
        self.cancelled = None;
        self.cancel_reported = false;
        self.tap_pending = None;
        self.zero_speed = None;
        self.clamp_reported = false;
        self.css_thread_reported = false;
        self.defined_seen = false;
        self.defined_known = known;
        self.called_cycle = None;
        self.pass_live = None;
        self.system_c_reported = false;
        self.iso_reported = false;
        self.never_rows = Vec::new();
        self.surface_from = None;
        self.tcp_sure = None;
        self.jumped = false;
        self.flush_work_travel();
        self.work_range = Vec::new();
    }

    /// The M functions of the control name a spindle (Fagor `M3.S1`).
    fn names_spindles(&self) -> bool {
        self.suffix_address.as_deref() == Some("M")
    }

    /// Whether a spindle may turn.
    fn turns(&self) -> bool {
        !self.running.is_empty() || self.named.as_ref().is_some_and(NamedSpindles::may_turn)
    }

    /// The first code after the end of a program or a subprogram: only a jump or a call comes
    /// here (`M98 Q1000`, `CALL LBL 1`), so what the lines above switched on or off does not
    /// hold.
    fn after_end(&mut self) {
        self.running = HashSet::new();
        self.named = self.names_spindles().then(|| NamedSpindles::new(false));
        self.spindle_known = false;
        self.turning_known = false;
        self.offset_in_use = None;
        self.stop = (StopKind::Never, 0, String::new());
        self.stop_reported = false;
        self.motion_modal = None;
        self.motion_code = None;
        self.radius_comp.clear();
        self.length_comp = None;
        self.frames_from = None;
        self.mcall = None;
        self.in_contour = false;
        self.cancelled = None;
        self.tap_pending = None;
        self.zero_speed = None;
        self.defined_known = false;
        self.called_cycle = None;
        self.pass_live = None;
        self.tcp_sure = None;
    }

    /// Reports the cuts before the first spindle start of a program that starts one.
    fn flush_never(&mut self) {
        for (check, line, message, gate) in std::mem::take(&mut self.turning_rows) {
            if self.main_program {
                self.add_gated(check, line, "warning", message, gate);
            }
        }
        let gates = self.trace.gates.len();
        let since = std::mem::replace(&mut self.program_gates, gates);
        if self.spindle_ever && self.from_start {
            for gate in &mut self.trace.gates[since..] {
                gate.from_start = gate
                    .rests
                    .as_ref()
                    .is_some_and(|r| r.state == State::Spindle);
            }
        }
        let rows = std::mem::take(&mut self.never_rows);
        if self.spindle_ever {
            for (line, message, gate) in rows {
                self.add_gated(SPINDLE_OFF, line, "warning", message, gate);
            }
        }
    }

    /// Reports, once per axis, the positions in work coordinates that span more than the
    /// axis's travel: no work offset brings them all inside (CODE-10).
    fn flush_work_travel(&mut self) {
        let found = std::mem::take(&mut self.work_range);
        let mut over: Vec<&(String, WorkRange)> = found
            .iter()
            .filter(|(_, kept)| kept.line.is_some())
            .collect();
        over.sort_by_key(|(_, kept)| kept.line);
        for (axis, kept) in over {
            let (low, high) = match self.travel.get(axis) {
                Some(span) => span.clone(),
                None => continue,
            };
            let ctx = Context::DEFAULT;
            let message = format!(
                "{} (line {}) to {} (line {}): the positions of {} in work coordinates span {}, more than the travel of this machine, {} ({}), so no work offset brings them all inside",
                kept.low_word,
                kept.low_line,
                kept.high_word,
                kept.high_line,
                axis_label(self, axis),
                span_text(self, axis, &kept.highest.sub(&kept.lowest, ctx)),
                travel_text(self, axis, &low, &high),
                span_text(self, axis, &high.sub(&low, ctx)),
            );
            self.add(TRAVEL_LIMIT, kept.line.unwrap_or(0), "warning", message);
        }
    }

    // -- output ---------------------------------------------------------------

    /// Adds a finding.
    fn add(&mut self, check: usize, line: i64, severity: &'static str, message: String) {
        if !self.enabled[check] || line < self.first {
            return;
        }
        let (slot, budget) = budget_of(severity);
        if self.kept[slot] >= budget {
            self.dropped += 1;
            return;
        }
        self.kept[slot] += 1;
        self.push(check, line, severity, message);
    }

    fn push(&mut self, check: usize, line: i64, severity: &'static str, message: String) {
        self.rows.push((
            line,
            check,
            Row {
                line,
                check,
                severity,
                message,
            },
        ));
    }

    /// Leaves out the findings above the budget, the later ones first. The findings that may go
    /// again ([`Run::add_gated`]) are counted here, once it is known which of them stay.
    fn keep_budget(&mut self) {
        let mut kept = [0; 3];
        let before = self.rows.len();
        self.rows.retain(|(_, _, row)| {
            let (slot, budget) = budget_of(row.severity);
            kept[slot] += 1;
            kept[slot] <= budget
        });
        self.dropped += before - self.rows.len();
    }

    /// A finding that stays only where a run comes to it with what it rests on
    /// ([`check_ways`](crate::check_ways)).
    fn add_gated(
        &mut self,
        check: usize,
        line: i64,
        severity: &'static str,
        message: String,
        gate: usize,
    ) {
        if self.enabled[check] && line >= self.first {
            self.push(check, line, severity, message);
            self.trace.gates[gate].row = Some(self.rows.len() - 1);
        }
    }

    /// A warning that is reported once, for the block at `line`: what the block has `written`, and
    /// the `tail` behind it. Answers its gate, for the later blocks it is true for.
    fn add_once(
        &mut self,
        check: usize,
        line: i64,
        written: String,
        tail: &str,
        rests: Option<Rests>,
    ) -> usize {
        let gate = self.trace.gate(line, rests, tail.to_string());
        self.add_gated(check, line, "warning", written + tail, gate);
        gate
    }

    /// [`Run::add_gated`] for a finding of the block at `line` that is reported wherever it is true.
    fn add_resting(
        &mut self,
        check: usize,
        line: i64,
        severity: &'static str,
        message: String,
        rests: Option<Rests>,
    ) {
        let gate = self.trace.gate(line, rests, String::new());
        self.add_gated(check, line, severity, message, gate);
    }

    /// Takes the findings away that no run comes to, once the whole text is read. A selection whose
    /// lines above or below are not known is judged as it is written.
    fn follow_ways(&mut self, above: &[String], lines: &[String]) {
        if self.trace.gates.iter().all(|gate| gate.row.is_none()) {
            return;
        }
        let below = if self.selection {
            match run::following_lines(self.context) {
                Some(below) if self.from_start => below,
                _ => return,
            }
        } else {
            Vec::new()
        };
        let texts = above.iter().chain(lines).chain(&below);
        let texts: Vec<&str> = texts.map(String::as_str).collect();
        let first = self.first - above.len() as i64;
        let trace = std::mem::take(&mut self.trace);
        let codes = &self.interp.entries;
        let Some(verdicts) = trace.verdicts(self.cp, codes, &self.axes, &texts, first) else {
            return;
        };
        let mut gone: HashSet<usize> = HashSet::new();
        for (gate, verdict) in trace.gates.iter().zip(verdicts) {
            let Some(row) = gate.row else {
                continue;
            };
            match verdict {
                Verdict::Stays => {}
                Verdict::Drops => {
                    gone.insert(row);
                }
                Verdict::Changes { block, cause } => {
                    let found = &mut self.rows[row];
                    if let Some((line, text)) = block {
                        found.0 = line;
                        found.2.line = line;
                        found.2.message = format!("{}{}", shown(&text), gate.tail);
                    }
                    let rests = gate.rests.as_ref();
                    let (Some((cause, says)), Some(rests)) = (cause, rests) else {
                        continue;
                    };
                    let message = &mut found.2.message;
                    if let Some(at) = message.rfind(&rests.said) {
                        message.replace_range(at..at + rests.said.len(), &says);
                    }
                    if rests.state == State::Spindle {
                        let check = stop_check(&cause);
                        (found.1, found.2.check) = (check, check);
                        if !self.enabled[check] {
                            gone.insert(row);
                        }
                    }
                }
            }
        }
        let mut place = 0;
        self.rows.retain(|_| {
            place += 1;
            !gone.contains(&(place - 1))
        });
    }

    fn note(&mut self, key: &'static str, line: i64, message: String, severity: &str) {
        if !self.noted.insert(key) {
            return;
        }
        let mut note = Obj::new();
        note.insert("line", Json::Int(line.max(self.first)));
        note.insert("severity", Json::from(severity));
        note.insert("message", Json::from(message));
        self.notes.push(Json::Obj(note));
    }

    /// The end of the program on a line, where it holds one. The last block of a DIN/ISO program
    /// under a number of its own reads like a first block with a number, so it is an end only
    /// behind other code (`after_code`).
    fn find_end(&self, masked: &[char], after_code: bool) -> Option<Match> {
        let signs = self.tcp_signs.as_ref();
        let closes = signs.filter(|_| after_code && !self.end_pgm);
        let known = self
            .program_end
            .iter()
            .find_map(|regex| regex.search(masked));
        known.or_else(|| closes?.closes.search(masked))
    }

    /// Whether a call here counts as a run of a cycle.
    fn call_counts(&self) -> bool {
        self.described_seen && self.interp.defined_cycle().is_some()
    }

    /// The cycle in force, the defined one under a modal call (`M89`) included.
    fn cycle_in_force(&self) -> Option<String> {
        let undefined = self.interp.defined_cycle().is_none();
        let active = self.interp.active_cycle();
        let active = active.filter(|_| undefined || self.call_counts());
        active.map(str::to_string)
    }

    fn on(&self, check: usize) -> bool {
        self.enabled[check]
    }

    /// A tool word (`T0101`) the effective tool rule describes: its trigger or its `ignore`
    /// matches it, or, where the trigger is another code (a tool changer's `M6`), its `tool`
    /// pattern reads the whole word.
    fn describes_tool_word(&self, text: &str) -> bool {
        let chars = chars_of(text);
        if self
            .tool_trigger
            .is_some_and(|trigger| trigger.search(&chars).is_some())
        {
            return true;
        }
        if self
            .tool_ignore
            .is_some_and(|ignore| ignore.search(&chars).is_some())
        {
            return true;
        }
        let pattern = match self.tool_pattern {
            Some(pattern) if !self.trigger_reads_tool => pattern,
            _ => return false,
        };
        match pattern.search(&chars) {
            Some(found) => {
                found.start() == 0
                    && found.end() == chars.len()
                    && named_group(pattern, &chars, &found, "tool")
                        .is_some_and(|tool| !tool.is_empty())
            }
            None => false,
        }
    }
}

// ---------------------------------------------------------------------------
// The walk
// ---------------------------------------------------------------------------

/// Every line in program order, the lines above a selection first (their state only).
fn walk<'a>(run: &mut Run<'a>, lines: &[String]) {
    let cp = run.cp;
    let above = std::mem::take(&mut run.above);
    let start = run.first - above.len() as i64;
    let mut state: Option<LineState> = None;
    let mut block: Option<Block<'a>> = None;
    let mut open_block = false;
    let texts = above.iter().chain(lines.iter()).map(String::as_str);
    run.unseen = Unseen::of(cp, texts).map(|unseen| (Rc::new(unseen), start));
    let mut doc = Document::new(run, lines);
    let mut data_entry = DataEntry::of(cp);
    // D7.7: the line of the `#COMMENT BEGIN` that is open.
    let mut comment_open: Option<i64> = None;
    for (number, text) in (start..).zip(above.iter().chain(lines.iter())) {
        let chars = chars_of(text);
        let in_comment = state.is_some_and(|state| state.comment);
        let (tokens, next) = lex::tokenize_chars(&chars, cp, state.take());
        state = Some(next);
        let masked = lex::mask_chars_in(&chars, cp, in_comment);
        if let Some(opens) = lex::comment_step_of(&chars, cp) {
            if opens {
                comment_open = comment_open.or(Some(number));
            } else if comment_open.take().is_none()
                && number >= run.first
                && run.on(UNCLOSED_COMMENTS)
            {
                run.add(
                    UNCLOSED_COMMENTS,
                    number,
                    "error",
                    format!("{}: no comment is open here", shown(text)),
                );
            }
        }
        let lead = lex::continues_block(text, cp);
        if block.is_some() && !(open_block || lead) {
            if let Some(done) = block.take() {
                finish_block(run, &done);
            }
        }
        let place = data_entry
            .as_mut()
            .map_or(Place::Outside, |entry| entry.step(&tokens));
        let current = block.get_or_insert_with(|| Block {
            line: number,
            lines: Vec::new(),
            tokens: Vec::new(),
            token_lines: Vec::new(),
            written: Vec::new(),
            cycle_before: run.cycle_in_force(),
            frames_before: run.frames_in_force(),
            data: place == Place::Data,
            to_macro: false,
        });
        run.interp.update(&tokens, number, &masked, Some(lead));
        current.to_macro |= run.interp.words_to_macro();
        // The blocks between `G66.1` and `G67` write arguments only.
        current.data |= run.interp.arguments_of(&tokens).is_some();
        let base = current.tokens.len();
        let written = written_codes(&tokens, run, number, base);
        open_block = tokens.iter().any(|t| t.kind == Kind::Continuation);
        let line_tokens: Vec<Token> = tokens
            .into_iter()
            .filter(|t| t.kind != Kind::Whitespace)
            .collect();
        let masked_chars = chars_of(&masked);
        if number >= run.first {
            line_checks(
                run,
                number,
                text,
                &masked,
                &masked_chars,
                &line_tokens,
                place,
                in_comment,
            );
        }
        doc.line(run, number, text, &masked_chars, &line_tokens, place);
        current.lines.push(BlockLine {
            text: text.clone(),
            masked: masked_chars,
            first: base,
            count: line_tokens.len(),
        });
        current
            .token_lines
            .extend(std::iter::repeat_n(number, line_tokens.len()));
        current.tokens.extend(line_tokens);
        current.written.extend(written);
    }
    if let Some(done) = block.take() {
        finish_block(run, &done);
    }
    run.above = above;
    if let Some(line) = comment_open.filter(|_| run.on(UNCLOSED_COMMENTS) && !run.selection) {
        run.add(
            UNCLOSED_COMMENTS,
            line,
            "error",
            "the comment that starts here is never closed; everything below it is comment"
                .to_string(),
        );
    }
    doc.finish(run);
    finish(run);
}

// ---------------------------------------------------------------------------
// Checks of one line
// ---------------------------------------------------------------------------

fn has_lower(text: &str) -> bool {
    text.bytes().any(|b| b.is_ascii_lowercase())
}

/// The checks that read one line as it is written.
#[allow(clippy::too_many_arguments)]
fn line_checks(
    run: &mut Run,
    number: i64,
    text: &str,
    masked: &str,
    masked_chars: &[char],
    tokens: &[Token],
    place: Place,
    in_comment: bool,
) {
    if run.on(STOPS) && !run.stop_patterns.is_empty() {
        // A pattern that reads the block from its start names the code by its `text` group, as the
        // map does.
        let found = run.stop_patterns.iter().find_map(|regex| {
            let found = regex.search(masked_chars)?;
            Some(match named_group(regex, masked_chars, &found, "text") {
                Some(code) if !code.is_empty() => code,
                _ => match_text(masked_chars, &found),
            })
        });
        if let Some(whole) = found {
            let written = py_strip(&whole);
            let label = run.interp.entry(written).map(|entry| entry.get("label"));
            let label = match label {
                Some(label) if label.truthy() => py_str(label),
                _ => "a stop".to_string(),
            };
            run.add(STOPS, number, "info", format!("{}: {}", written, label));
        }
    }

    if run.on(TAPE_MARKER_IN_COMMENT) && run.tape_marker && text.contains('%') {
        if let Some(token) = tokens
            .iter()
            .find(|t| t.kind == Kind::Comment && t.text.contains('%'))
        {
            run.add(
                TAPE_MARKER_IN_COMMENT,
                number,
                "error",
                format!(
                    "{}: a % inside a comment ends the program when it is read in from tape or a serial line",
                    shown(&token.text)
                ),
            );
        }
    }

    if run.on(UNCLOSED_COMMENTS) && !in_comment {
        for token in tokens.iter().filter(|t| t.kind == Kind::Comment) {
            let mut message = None;
            for rule in &run.comment_rules {
                let (start, end) = match (rule.get("start").as_str(), rule.get("end").as_str()) {
                    (Some(start), Some(end)) if !start.is_empty() && !end.is_empty() => {
                        (start, end)
                    }
                    _ => continue,
                };
                if token.text.starts_with(start) {
                    if !token.text.ends_with(end)
                        || token.text.chars().count() < start.chars().count() + end.chars().count()
                    {
                        message = Some(format!(
                            "{}: the comment is opened with {} and not closed with {} on its line",
                            shown(&token.text),
                            start,
                            end
                        ));
                    }
                    break;
                }
            }
            if let Some(message) = message {
                run.add(UNCLOSED_COMMENTS, number, "error", message);
            }
        }
    }

    if run.on(BRACKETS) && masked.contains(['(', ')', '[', ']', '"']) {
        check_brackets(run, number, masked);
    }

    if run.on(LOWER_CASE) && run.upper_only && has_lower(masked) {
        let mut lower = Vec::new();
        for token in tokens {
            if matches!(
                token.kind,
                Kind::Comment | Kind::String | Kind::Whitespace | Kind::Continuation
            ) {
                continue;
            }
            let part = if token.kind == Kind::Call {
                token.text.split('(').next().unwrap_or("")
            } else {
                token.text.as_str()
            };
            if has_lower(part) {
                lower.push(shown(&token.text));
            }
        }
        if !lower.is_empty() {
            lower.truncate(3);
            run.add(
                LOWER_CASE,
                number,
                "info",
                format!(
                    "{}: written in lower case; this control reads its addresses in upper case",
                    lower.join(", ")
                ),
            );
        }
    }

    if run.on(CHARACTERS) && !text.is_ascii() {
        for token in tokens {
            if matches!(token.kind, Kind::Comment | Kind::String) || token.text.is_ascii() {
                continue;
            }
            if let Some(ch) = token.text.chars().find(|c| (*c as u32) > 127) {
                let name = match script::name_of(ch) {
                    Some(name) => name.to_lowercase(),
                    // The byte order mark is outside the ranges the name table keeps, and
                    // it is the one such character a file is likely to carry.
                    None if ch == '\u{feff}' => "zero width no-break space".to_string(),
                    None => format!("U+{:04X}", ch as u32).to_lowercase(),
                };
                run.add(
                    CHARACTERS,
                    number,
                    "warning",
                    format!(
                        "{}: {} ({}) is not an ASCII character, outside a comment",
                        shown(&token.text),
                        ch,
                        name
                    ),
                );
                break;
            }
        }
    }
    if run.on(CHARACTERS) {
        if let Some(max_line) = run.max_line {
            let length = text.chars().count() as i64;
            if length > max_line {
                run.add(
                    CHARACTERS,
                    number,
                    "error",
                    format!(
                        "the block is {} characters long; the control takes at most {}",
                        length, max_line
                    ),
                );
            }
        }
    }

    if run.on(SEQUENCE_SEPARATOR) && run.sequence_names && !tokens.is_empty() {
        let head = if tokens[0].kind != Kind::Skip {
            Some(&tokens[0])
        } else {
            tokens.get(1)
        };
        if let Some(head) = head.filter(|head| matches!(head.kind, Kind::BlockNumber | Kind::Label))
        {
            if let Some(next) = tokens.iter().find(|t| t.start >= head.end) {
                if next.start == head.end
                    && matches!(
                        next.kind,
                        Kind::Word | Kind::Keyword | Kind::Call | Kind::Variable
                    )
                {
                    run.add(
                        SEQUENCE_SEPARATOR,
                        number,
                        "error",
                        format!(
                            "{}{}: the sequence name has to be followed by a space or a tab",
                            head.text,
                            shown(&next.text)
                        ),
                    );
                }
            }
        }
    }

    if run.on(TOOL_WORD_FORMAT)
        && run.tool_word_variant
        && run.tool_address.is_some()
        && run.tool_trigger.is_some()
        && !place.inside()
        && !run.interp.words_to_macro()
    {
        check_tool_words(run, number, tokens);
    }

    if run.on(PROGRAM_NAME_BLOCK) && run.name_alone && !tokens.is_empty() {
        let first = &tokens[0];
        if first.kind == Kind::Word
            && run
                .program_start
                .iter()
                .any(|regex| search(regex, &first.text))
        {
            let others = tokens[1..].iter().any(|t| t.kind != Kind::Comment);
            if others {
                run.add(
                    PROGRAM_NAME_BLOCK,
                    number,
                    "error",
                    format!(
                        "{}: the program name has to stand in a block of its own",
                        shown(py_strip(text))
                    ),
                );
            }
        }
    }
}

/// `toolWordFormat`: a tool word the effective tool rule does not describe, and tool words
/// of more than one length in a file (the machine's `toolWord` variant decides the form).
fn check_tool_words(run: &mut Run, number: i64, tokens: &[Token]) {
    for token in tokens {
        if token.kind != Kind::Word
            || Some(upper(address_of(token))) != run.tool_address
            || token.text.contains('=')
        {
            continue;
        }
        let digits = py_strip(value_text_of(token));
        if !all_digits(digits) {
            continue;
        }
        let length = digits.len();
        if !run.describes_tool_word(&token.text) {
            if !run.tool_word_stated {
                continue;
            }
            run.add(
                TOOL_WORD_FORMAT,
                number,
                "warning",
                format!(
                    "{}: not a tool word this machine's tool-word format describes ({} digits)",
                    token.text, length
                ),
            );
            continue;
        }
        // CODE-12: a word the rule describes only by its digits is of neither form.
        let form = match run.tool_form_of.get(&length) {
            Some(form) => *form,
            None => continue,
        };
        if run.tool_forms
            && !run.tool_lengths.is_empty()
            && !run.tool_lengths.contains_key(&form)
            && !run.tool_mix_reported
        {
            let (first_line, first_length) =
                run.tool_lengths.values().min().copied().unwrap_or((0, 0));
            run.add(
                TOOL_WORD_FORMAT,
                number,
                "warning",
                format!(
                    "{}: a {}-digit tool word after {}-digit ones (line {}); one file should keep to one form",
                    token.text, length, first_length, first_line
                ),
            );
            run.tool_mix_reported = true;
        }
        run.tool_lengths.entry(form).or_insert((number, length));
    }
}

/// Unbalanced `( )` (where they are syntax, not a comment), `[ ]` and `"`.
fn check_brackets(run: &mut Run, number: i64, masked: &str) {
    let (mut round, mut square) = (0usize, 0usize);
    let mut in_string = false;
    let mut problem: Option<String> = None;
    let chars = chars_of(masked);
    let mut string_end = 0;
    for (at, ch) in chars.iter().copied().enumerate() {
        if at < string_end {
            continue;
        }
        if ch == '"' && run.strings {
            let (end, closed) = lex::string_at(&chars, at, run.cp);
            string_end = end;
            in_string = !closed;
            continue;
        }
        if matches!(ch, '(' | ')') && run.paren_comments && square > 0 {
            continue;
        }
        match ch {
            '(' => {
                if !run.paren_comments {
                    round += 1;
                }
            }
            '[' => square += 1,
            ')' | ']' => {
                let (depth, opener) = if ch == ')' {
                    (&mut round, '(')
                } else {
                    (&mut square, '[')
                };
                if *depth == 0 {
                    if problem.is_none() {
                        problem = Some(format!("a {} with no {} before it", ch, opener));
                    }
                } else {
                    *depth -= 1;
                }
            }
            _ => {}
        }
    }
    if problem.is_none() {
        if run.strings && in_string {
            problem = Some("a string is opened with \" and not closed on its line".to_string());
        } else if round > 0 && !run.paren_comments {
            problem = Some(unclosed(round, "("));
        } else if square > 0 {
            problem = Some(unclosed(square, "["));
        }
    }
    if let Some(problem) = problem {
        run.add(
            BRACKETS,
            number,
            "error",
            format!("{}: {}", shown(py_strip(masked)), problem),
        );
    }
}

// ---------------------------------------------------------------------------
// Checks of one block
// ---------------------------------------------------------------------------

/// What the checks read off one database entry, worked out once per entry.
struct Facts {
    code: String,
    modal: bool,
    group: Option<String>,
    motion: Option<&'static str>,
    cycle: Option<String>,
    axis_words: Option<String>,
    conflicts: Vec<String>,
    /// The move ends at another place than the one written (`mayStopShort`: `G27`, `G45`): an offset
    /// in force changes the position, it does not refuse the word.
    ends_elsewhere: bool,
    /// The states that refuse single words of the code.
    word_conflicts: Vec<WordConflict>,
    /// The words that may not stand in the block of the code.
    refused_words: Vec<String>,
    /// The addresses of the parameters.
    params: HashSet<String>,
    requires: Vec<String>,
    alone: bool,
    /// The addresses of the parameters of a code that stands alone.
    own: HashSet<String>,
    data: bool,
    spindle: Option<(&'static str, bool)>,
    radius: Option<bool>,
    length: Option<bool>,
    exit_zero: bool,
    language_iso: bool,
    contour: Option<bool>,
    surface: bool,
    thread: bool,
    units: Option<&'static str>,
    mcall_keyword: bool,
    /// Defines a cycle that a call runs (or may run). A cycle that acts where it is defined
    /// (`CYCL DEF 14`, `G37`) is none.
    defines: bool,
    calls: bool,
    /// Stops the spindle at an angle where it is written (`M19`). A cycle does so at its call.
    orients: bool,
    /// A cycle that runs where it is written and turns the driven tool by itself (Okuma `G181`).
    turns_tool: bool,
    /// Its positions count from a point the machine builder sets (`M92`).
    builder_datum: bool,
    tap_call: bool,
    tap_cycle: bool,
    /// Switches the tool centre point control on or off.
    tcp: Option<bool>,
    /// Ends the cycle in force: a cancel, or a move of the motion group.
    ends_cycle: bool,
    /// Sets the unit of the speed.
    speed_unit: bool,
    /// Anything at all for the block checks besides the motion and the cycle.
    busy: bool,
}

fn on_off(value: &Json) -> Option<bool> {
    match value.as_str() {
        Some("on") => Some(true),
        Some("off") => Some(false),
        _ => None,
    }
}

impl Facts {
    fn new(read: CodeEntry, tap_calls: &HashSet<String>, tap_cycles: &HashSet<String>) -> Facts {
        let (entry, sets) = (read.json, read.sets);
        let code = code_of(Some(entry), "");
        let group = entry.get("group").as_str();
        let cycle = sets.get("cycle").as_str();
        let spindle = match on_off(sets.get("spindle")) {
            // Mazak series T: the second turning spindle runs and stops on its own.
            on if group == Some("spindle2") => Some(("second", on == Some(true))),
            // Brother with a turning spindle (M140X1 operation manual p. 250-252): `M303` to
            // `M305` drive it, `M142` selects it and stops the milling spindle (`spindle: off`),
            // `M141` selects the milling spindle and stops this one.
            Some(on) if group == Some("turningSpindle") => Some(("turning", on)),
            None if group == Some("workSpindle") => Some(("turning", false)),
            Some(on) => Some(("main", on)),
            None => on_off(sets.get("toolSpindle")).map(|on| ("tool", on)),
        };
        let language = matches!(sets.get("language").as_str(), Some("iso" | "native"));
        let calls = matches!(cycle, Some("call" | "call-modal"));
        let upper_code = upper(&code);
        let mut own: HashSet<String> = HashSet::new();
        if entry.get("alone").is_true() {
            let params = entry.get("params").items().iter();
            own.extend(params.filter_map(|param| upper_text(param.get("address"))));
            // `G81.1 Z10. Q-25. R5. F3000.`: the feed of the stroke is a word of the code.
            own.extend(entry.get("ownWords").items().iter().filter_map(upper_text));
        }
        let mut facts = Facts {
            own,
            modal: read.modal,
            group: group.map(str::to_string),
            motion: match sets.get("motion").as_str() {
                Some("rapid") => Some("rapid"),
                Some("feed") => Some("feed"),
                _ => None,
            },
            cycle: cycle.map(str::to_string),
            axis_words: modal::axis_words_of(entry).map(str::to_string),
            conflicts: entry
                .get("conflicts")
                .items()
                .iter()
                .filter_map(|c| c.as_str().filter(|c| !c.is_empty()).map(str::to_string))
                .collect(),
            ends_elsewhere: read.may_stop_short,
            word_conflicts: read.word_conflicts(),
            refused_words: read.refused_words(),
            params: crate::code_entry::addressed_params_of(entry)
                .filter_map(|param| upper_text(param.get("address")))
                .collect(),
            requires: entry
                .get("requires")
                .items()
                .iter()
                .filter_map(upper_text)
                .collect(),
            alone: entry.get("alone").is_true(),
            data: read.words_are_data,
            spindle,
            radius: on_off(sets.get("radiusComp")),
            length: on_off(sets.get("lengthComp")),
            exit_zero: sets.get("exitSpeed").as_str() == Some("zero"),
            language_iso: sets.get("language").as_str() == Some("iso"),
            contour: match entry.get("contour").as_str() {
                Some("open") => Some(true),
                Some("close") => Some(false),
                _ => None,
            },
            surface: sets.get("speedUnit").as_str() == Some("surface"),
            thread: read.pitch_feed
                && !read.tapping
                && (cycle == Some("start") || group == Some("motion")),
            units: match sets.get("units").as_str() {
                Some("mm") => Some("mm"),
                Some("inch") => Some("inch"),
                _ => None,
            },
            // The word that makes the call behind it modal (`MCALL CYCLE81(…)`).
            mcall_keyword: cycle == Some("call-modal-next"),
            calls,
            defines: group == Some("cycle") && !calls && !read.acts_at_definition,
            orients: read.own_spindle == Some("orients") && group != Some("cycle"),
            turns_tool: read.own_spindle == Some("starts") && cycle == Some("start"),
            builder_datum: read.builder_datum,
            tap_call: tap_calls.contains(&upper_code),
            tap_cycle: tap_cycles.contains(&upper_code),
            tcp: read.sets.tcp().map(|tcp| tcp == "on"),
            ends_cycle: cycle == Some("cancel")
                || group == Some("motion")
                    && read.modal
                    && read.keeps_cycle.is_none()
                    && !read.pitch_feed,
            speed_unit: sets.has("speedUnit"),
            busy: false,
            code,
        };
        facts.busy = !facts.conflicts.is_empty()
            || !facts.requires.is_empty()
            || !facts.refused_words.is_empty()
            || facts.alone
            || facts.spindle.is_some()
            || facts.radius.is_some()
            || facts.length.is_some()
            || facts.exit_zero
            || language
            || facts.contour.is_some()
            || facts.surface
            || facts.thread
            || facts.units.is_some()
            || facts.mcall_keyword
            || facts.calls
            || facts.defines
            || facts.orients
            || facts.turns_tool
            || facts.tap_call
            || facts.tap_cycle
            || facts.tcp.is_some()
            || facts.speed_unit;
        facts
    }
}

/// The facts of a written code that has any (every `busy` one has).
fn facts<'w>(w: &'w Written<'_>) -> &'w Facts {
    w.facts.as_deref().expect("a busy code has facts")
}

/// Every check that reads a whole block and the state it runs in.
fn finish_block<'a>(run: &mut Run<'a>, block: &Block<'a>) {
    if block.data {
        return;
    }
    forget_unseen(run, block);
    let emit = block.line >= run.first;
    let line = block.line;
    let tokens = &block.tokens;
    let words: Vec<usize> = (0..tokens.len())
        .filter(|i| tokens[*i].kind == Kind::Word)
        .collect();

    // -- the facts every check shares ---------------------------------------
    let moves = words.iter().any(|i| {
        let t = &tokens[*i];
        t.index.is_none()
            && !value_text_of(t).is_empty()
            && run.axes.contains(&upper(address_of(t)))
    });
    let mut data_or_machine = false;
    let mut own_motion: Option<&'static str> = None;
    let mut keyword_move = false;
    let mut starts_cycle = false;
    let mut calls_cycle = false;
    let mut contour_mark: Option<bool> = None;
    let mut busy: Vec<&Written<'a>> = Vec::new();
    let mut mcall_keyword = false;
    run.described_seen |= matches!(run.interp.block_definition(), Some(Definition::Known(_)));
    for w in &block.written {
        let f = match &w.facts {
            Some(f) => f,
            None => continue,
        };
        if f.axis_words.is_some() {
            data_or_machine = true;
        }
        if let Some(motion) = f.motion {
            if f.modal {
                run.motion_modal = Some(motion);
            } else {
                own_motion = Some(motion);
                if w.kind == Kind::Keyword {
                    keyword_move = true;
                }
            }
        }
        if f.modal && f.group.as_deref() == Some("motion") {
            let previous = run.motion_code.replace(f.code.clone());
            if run.has_exit_speed {
                if let Some(previous) = previous.filter(|previous| *previous != f.code) {
                    let entry = run.interp.entry(&previous);
                    let left = run.facts_of(entry);
                    if left.is_some_and(|left| left.exit_zero) && !f.exit_zero {
                        let cause = Cause::new(w.line, &previous);
                        run.trace.makes(State::ZeroSpeed, line, cause);
                        run.zero_speed = Some((previous, w.line));
                    }
                }
            }
        }
        if f.exit_zero {
            run.trace.taps(line);
        }
        if f.cycle.as_deref() == Some("start") {
            starts_cycle = true;
        } else if f.calls && run.call_counts() {
            calls_cycle = true;
        }
        if f.busy {
            busy.push(w);
            if f.mcall_keyword && w.kind == Kind::Keyword {
                mcall_keyword = true;
            }
            if f.contour.is_some() {
                contour_mark = f.contour;
            }
            if let Some(units) = f.units {
                run.units = units.to_string();
            }
        }
    }
    let mut rapid = false;
    if let Some(rapid_word) = &run.rapid_word {
        // The rapid word is `FMAX` or, written apart as a control takes it, `F MAX`: the
        // feed address with no value and the rest of the word behind it.
        let head = &run.feed_address;
        let tail: String = if !head.is_empty() && rapid_word.starts_with(&upper(head)) {
            rapid_word.chars().skip(head.chars().count()).collect()
        } else {
            String::new()
        };
        let mut previous: Option<&Token> = None;
        for t in tokens {
            if matches!(t.kind, Kind::Keyword | Kind::Word)
                && value_text_of(t).is_empty()
                && upper(name_of(t)) == *rapid_word
            {
                rapid = true;
                break;
            }
            if !tail.is_empty()
                && previous.is_some_and(|p| {
                    p.kind == Kind::Word
                        && upper(address_of(p)) == upper(head)
                        && value_text_of(p).is_empty()
                })
                && upper(&t.text) == tail
            {
                rapid = true;
                break;
            }
            previous = Some(t);
        }
    }
    if keyword_move && !moves {
        // A path keyword moves without an axis word only with words of its own (a polar
        // `LP PR+10 PA+45`); only the words in front of the first other statement keyword
        // of the block can move it.
        let codes: HashSet<usize> = block
            .written
            .iter()
            .filter(|w| w.entry.is_some())
            .map(|w| w.token)
            .collect();
        let rapid_word = run.rapid_word.clone().unwrap_or_default();
        let statements: HashSet<usize> = block
            .written
            .iter()
            .filter(|w| {
                w.kind == Kind::Keyword
                    && w.entry.is_some()
                    && w.facts.as_ref().is_none_or(|f| f.motion.is_none())
                    && upper(name_of(&tokens[w.token])) != rapid_word
            })
            .map(|w| w.token)
            .collect();
        keyword_move = false;
        for (i, t) in tokens.iter().enumerate() {
            if statements.contains(&i) {
                break;
            }
            if t.kind != Kind::Word || codes.contains(&i) {
                continue;
            }
            let address = upper(address_of(t));
            if !value_text_of(t).is_empty()
                && !address.is_empty()
                && address != run.feed_address
                && address != run.speed_address
                && address != "M"
            {
                keyword_move = true;
                break;
            }
        }
    }
    let motion = own_motion.or(run.motion_modal);
    let mut tool_change = is_tool_change(run, block);
    let tool_called = tool_change;
    if tool_change {
        let unread = names_unread_tool(run, block);
        let tool = if run.tool_from_before || unread {
            None
        } else {
            tool_of(run, block)
        };
        if let Some(tool) = tool {
            if run.last_tool.as_deref() == Some(tool.as_str()) {
                // The tool that is already in the spindle: a new speed or length, no change.
                tool_change = false;
            }
            run.last_tool = Some(tool);
        } else if run.tool_from_last || unread {
            // The change loads a tool written on an earlier line, or one gEdit cannot read:
            // the tool before it is not in the spindle any more.
            run.last_tool = None;
        }
    }

    if run.tcp_signs.is_some() {
        check_tool_under_tcp(run, block, tool_called, emit);
    }

    // The modal call written behind a keyword of the database's `cycle` group.
    let mut mcall_opened = false;
    if mcall_keyword {
        match block.written.iter().find(|w| w.kind == Kind::Call) {
            Some(call) => {
                let code = code_of(call.entry, &call.code);
                run.trace
                    .makes(State::ModalCall, line, Cause::new(line, &code));
                run.mcall = Some((code, line));
                mcall_opened = true;
            }
            None => {
                run.mcall = None;
                run.trace.mark(State::ModalCall, line, false);
            }
        }
    }

    let mut runs_cycle = (starts_cycle && !mcall_opened) || calls_cycle;
    if !runs_cycle
        && moves
        && !data_or_machine
        && (run.cycle_in_force().is_some() || (run.mcall.is_some() && !mcall_opened))
    {
        runs_cycle = true;
    }
    let feed_move = (moves || keyword_move) && !data_or_machine && !rapid && motion == Some("feed");
    // A contour definition describes a shape a later cycle cuts; its blocks do not move
    // the machine.
    let contour = run.in_contour || contour_mark == Some(true);
    if let Some(open) = contour_mark {
        run.in_contour = open;
    }
    let cut = (feed_move || runs_cycle) && !contour;

    // -- the spindle ---------------------------------------------------------
    if run.has_spindle && run.has_motion {
        // The cycle a call runs is the one defined last. Where it needs no `M3` (`CalledCycle`),
        // its run is no cut with a spindle that stands; a feed move of the same block still is.
        note_cycle(run, block);
        let runs = runs_cycle
            || block
                .written
                .iter()
                .any(|w| w.facts.as_ref().is_some_and(|f| f.calls));
        let called = run
            .called_cycle
            .filter(|_| runs)
            .unwrap_or(CalledCycle::Needs);
        let needs_spindle = cut && (feed_move || called == CalledCycle::Needs);
        spindle_cut_checks(run, block, &busy, needs_spindle, tool_change, emit);
        if matches!(called, CalledCycle::Orients | CalledCycle::Unread) {
            run.spindle_known = false;
            run.trace.mark(State::Spindle, line, false);
        }
    }

    // -- tool change inside a cycle -----------------------------------------
    if tool_change && emit && run.on(TOOL_CHANGE_IN_CYCLE) {
        let modal_call = run.mcall.is_some() && !mcall_opened;
        let active = run.cycle_in_force();
        let cycle = if active.is_some() && !modal_call {
            block.cycle_before.clone()
        } else {
            None
        };
        if let Some(cycle) = cycle {
            let cycle_line = if active.as_deref() == Some(cycle.as_str()) {
                run.interp.state().get("activeCycle").get("line").as_int()
            } else {
                None
            };
            let in_force = |cause: &Cause| format!("cycle {} (line {})", cause.name, cause.line);
            let since = cycle_line
                .filter(|at| *at > 0)
                .map(|at| Rests::on(State::Cycle, &Cause::new(at, &cycle), in_force));
            let at = match cycle_line {
                Some(cycle_line) if cycle_line > 0 => format!(" (line {})", cycle_line),
                _ => String::new(),
            };
            run.add_resting(
                TOOL_CHANGE_IN_CYCLE,
                line,
                "warning",
                format!(
                    "{}: a tool change while the cycle {}{} is in force",
                    shown(&block.text()),
                    cycle,
                    at
                ),
                since,
            );
        } else if modal_call {
            if let Some((code, at)) = run.mcall.clone() {
                run.add_resting(
                    TOOL_CHANGE_IN_CYCLE,
                    line,
                    "warning",
                    format!(
                        "{}: a tool change while the modal call of {} (line {}) is in force",
                        shown(&block.text()),
                        code,
                        at
                    ),
                    Some(Rests::on(
                        State::ModalCall,
                        &Cause::new(at, &code),
                        call_and_line,
                    )),
                );
            }
        }
    }

    // -- an offset cancel followed by a cut (lathe) -------------------------
    if run.cancel_rule {
        if cut && run.cancel_reported && run.cancelled.is_some() && emit {
            if let Some(gate) = run.cancel_gate {
                run.trace.later(gate, line, None);
            }
        }
        if cut && !run.cancel_reported && emit {
            if let Some((at, word)) = run.cancelled.clone() {
                let tail = format!(
                    ": a cut after {} cancelled the tool offset (line {}), with no tool call between",
                    word, at
                );
                let message = format!("{}{}", shown(&block.text()), tail);
                let cancelled = |cause: &Cause| {
                    format!(
                        "{} cancelled the tool offset (line {})",
                        cause.name, cause.line
                    )
                };
                let rests = Rests::on(State::Offset, &Cause::new(at, &word), cancelled);
                let gate = run.trace.gate(line, Some(rests), tail);
                run.add_gated(OFFSET_CANCEL_CUT, line, "warning", message, gate);
                run.cancel_gate = Some(gate);
                run.cancel_reported = true;
            }
        }
        for i in words.iter().filter(|_| !block.to_macro) {
            let t = &tokens[*i];
            if Some(upper(address_of(t))) != run.tool_address
                || t.value.is_none()
                || modal::is_assignment(t)
            {
                continue;
            }
            if run
                .tool_ignore
                .is_some_and(|ignore| search(ignore, &t.text))
                && station_of(run, &t.text).is_some_and(|station| station != "0")
            {
                let at = block.token_lines[*i];
                run.cancelled = Some((at, t.text.clone()));
                run.trace
                    .makes(State::Offset, line, Cause::new(at, &t.text));
                run.cancel_reported = false;
            } else if run
                .tool_trigger
                .is_some_and(|trigger| search(trigger, &t.text))
            {
                run.cancelled = None;
                run.trace.mark(State::Offset, line, false);
            }
        }
    }

    // -- the speed after leaving a tapping move (`exitSpeed`) ---------------
    if run.has_exit_speed {
        if words.iter().any(|i| writes_speed(run, &tokens[*i])) {
            run.zero_speed = None;
            run.trace.mark(State::ZeroSpeed, line, false);
        } else if cut {
            if let Some((code, at)) = run.zero_speed.take() {
                if emit {
                    let speed = run.speed_address.clone();
                    let says = move |Cause { name, line, .. }: &Cause| {
                        format!("a cut after {name} (left on line {line}) with no new {speed}; leaving {name} sets")
                    };
                    let message = format!(
                        "{}: {} the spindle speed to zero",
                        shown(&block.text()),
                        says(&Cause::new(at, &code))
                    );
                    run.add_resting(
                        SPEED_AFTER_TAPPING,
                        line,
                        "error",
                        message,
                        Some(Rests::on(State::ZeroSpeed, &Cause::new(at, &code), says)),
                    );
                }
            }
        }
    }

    // -- constant surface speed: the clamp and threads ----------------------
    let last = line + block.lines.len() as i64;
    let limited = run.interp.speed_limit().map(|limit| limit.line);
    if limited.is_some_and(|at| at >= line && at < last) {
        run.trace.mark(State::Limit, line, false);
    }
    if busy.iter().any(|w| facts(w).speed_unit) {
        let on = run.interp.speed_unit() == "surface";
        run.surface_from = on.then_some(line);
        if on {
            run.trace
                .makes(State::SpeedUnit, line, Cause::new(line, ""));
        } else {
            run.trace.mark(State::SpeedUnit, line, false);
        }
    }
    let surface = busy.iter().find(|w| facts(w).surface);
    if let Some(code) = surface {
        if run.has_clamp && run.from_start {
            let limited = run.interp.speed_limit().is_some();
            let written = shown(&tokens[code.token].text);
            if (limited || run.clamp_reported) && emit {
                // The clamp written above it may be jumped over.
                run.trace.quiet(&mut run.clamp_once, line, Some(written));
            } else if emit {
                let tail = ": constant surface speed with no spindle speed clamp before it; the spindle speeds up as the diameter shrinks";
                let rests = Some(Rests::on_start(State::Limit));
                let gate = run.add_once(CSS_CLAMP, line, written, tail, rests);
                run.trace.reported(&mut run.clamp_once, gate);
            }
            run.clamp_reported |= !limited;
        }
    }
    let surface_speed = run.interp.speed_unit() == "surface";
    if busy.iter().any(|w| facts(w).thread) && !(surface_speed && !run.css_thread_reported) {
        // The `G97` written above it may be jumped over.
        if emit {
            run.trace.quiet(&mut run.css_thread_once, line, None);
        }
    } else if busy.iter().any(|w| facts(w).thread) {
        if emit {
            let since = run.surface_from;
            let tail = ": a thread cut under constant surface speed; the speed changes with the diameter and the lead may not follow";
            let rests = since.map(|at| {
                let cause = Cause::new(at, "");
                Rests::on(State::SpeedUnit, &cause, |_| String::new())
            });
            let written = shown(&block.text());
            let gate = run.add_once(THREAD_UNDER_CSS, line, written, tail, rests);
            run.trace.reported(&mut run.css_thread_once, gate);
        }
        run.css_thread_reported = true;
    }
    if run.css_thread_reported && run.interp.speed_unit() != "surface" {
        run.css_thread_reported = false;
    }

    // -- radius and length compensation, as the block leaves them ------------
    for w in &busy {
        let f = facts(w);
        if let Some(on) = f.radius {
            note_radius(run, line, f, w.line, on);
        }
        match f.length {
            Some(true) => run.length_comp = Some((f.code.clone(), w.line)),
            Some(false) => run.length_comp = None,
            None => {}
        }
        for (state, on) in [(State::Length, f.length), (State::Tcp, f.tcp)] {
            match on {
                Some(true) => run.trace.makes(state, line, Cause::new(w.line, &f.code)),
                Some(false) => run.trace.mark(state, line, false),
                None => {}
            }
        }
    }
    note_opened(run, block);
    note_again(run, block);
    let cycle = run.interp.active_cycle_at();
    match cycle.map(|cycle| Cause::new(cycle.line, &cycle.code)) {
        Some(cause) if cause.line >= line && cause.line < last => {
            if mcall_opened {
                run.trace.is_modal_call(line);
            }
            run.trace.makes(State::Cycle, line, cause);
        }
        Some(_) => {}
        None => {
            let mut written = block.written.iter().filter_map(|w| w.facts.as_ref());
            if block.cycle_before.is_some() || written.any(|f| f.ends_cycle) {
                run.trace.mark(State::Cycle, line, false);
            }
        }
    }

    for w in &busy {
        let f = facts(w);
        // -- codes the control refuses in the state in force (`conflicts`) ----
        // The tool call of a TNC is judged by what it names (`check_tool_under_tcp`).
        let judged = run.tcp_signs.is_some() && f.group.as_deref() == Some("tool");
        if !f.conflicts.is_empty() && emit && !judged {
            if let Some((reason, rests)) =
                conflict_in_force(run, &code_of(w.entry, &w.code), w.line, &f.conflicts)
            {
                run.add_resting(
                    STATE_CONFLICTS,
                    w.line,
                    "warning",
                    format!("{}: {}", shown(&tokens[w.token].text), reason),
                    rests,
                );
            }
        }
        // -- the words a block has to carry (`requires`) ----------------------
        if !f.requires.is_empty() && emit && !run.mark_lines.contains(&w.line) {
            let present = tokens.iter().enumerate().any(|(i, t)| {
                matches!(t.kind, Kind::Word | Kind::Keyword)
                    && i != w.token
                    && f.requires.contains(&upper(name_of(t)))
            });
            if !present {
                run.add(
                    REQUIRED_WORDS,
                    w.line,
                    "error",
                    format!(
                        "{}: the block has to write {}",
                        f.code,
                        listing(&f.requires)
                    ),
                );
            }
        }
        // -- the words that may not stand in its block (`refusedWords`) --------
        if !f.refused_words.is_empty() && emit && !run.mark_lines.contains(&w.line) {
            check_refused_words(run, block, w);
        }
        // -- a code that has to stand alone (`alone`) -------------------------
        if f.alone && emit && !run.mark_lines.contains(&w.line) {
            check_alone(run, block, w);
        }
        // -- the control language ---------------------------------------------
        if f.language_iso && !run.iso_reported {
            if emit {
                run.add(
                    LANGUAGE_SWITCH,
                    w.line,
                    "warning",
                    format!(
                        "{}: from here the control reads the program in its ISO dialect; these checks read it as written for this profile",
                        f.code
                    ),
                );
            }
            run.iso_reported = true;
        }
    }

    // -- the words the control refuses in the state in force (`wordConflicts`) --
    note_offset(run, block);
    if emit {
        refused_words(run, block, moves && !data_or_machine);
    }

    // -- rigid tapping (`M29` before `G84`) ---------------------------------
    if !run.tap_calls.is_empty()
        && !run.tap_cycles.is_empty()
        && (!busy.is_empty() || run.tap_pending.is_some())
    {
        rigid_tapping(run, block, &busy, &words, moves, emit, tool_called);
    }

    // -- a call while no cycle is defined (Heidenhain) ----------------------
    if run.has_defined {
        for w in &busy {
            let f = facts(w);
            if f.calls {
                if run.defined_known && !run.defined_seen && emit {
                    run.add_resting(
                        CYCLE_UNDEFINED,
                        w.line,
                        "error",
                        format!(
                            "{}: a cycle call, and no cycle is defined before it",
                            shown(&tokens[w.token].text)
                        ),
                        Some(Rests::on_start(State::Defined)),
                    );
                }
            } else if f.defines && !works_where_defined(run, w) {
                run.defined_seen = true;
                run.defined_known = true;
            }
        }
        // `G300`: a cycle of the machine builder, or one gEdit does not know. Whether it is one to
        // call is not known either. (Klartext has the entry `CYCL DEF` for these; it counts as a
        // cycle that is defined.)
        let unknown = |w: &Written| w.entry.is_none() && head_of(&w.code) == "G";
        if block.written.iter().any(unknown) {
            run.defined_known = false;
        }
        // `SEL CYCLE` names a program that the next cycle call runs (TNC 640 cycles p. 66).
        if run.interp.block_definition() == Some(Definition::Program) {
            run.defined_seen = true;
            run.defined_known = true;
        }
        // Whether one that nobody knows (`CYCL DEF 892`, `G300`) defines a cycle is not known.
        let definition = run.interp.block_definition();
        if definition.is_some_and(|definition| definition != Definition::Unread) {
            run.trace.mark(State::Defined, line, false);
        }
        // A label or a program called here may define the cycle, and its blocks run before the
        // ones below: from here on nobody knows whether a cycle is defined.
        if run.defined_known && !run.defined_seen {
            let call = |line: &BlockLine| {
                run.call_patterns
                    .iter()
                    .any(|r| r.search(&line.masked).is_some())
            };
            if block.lines.iter().any(call) {
                run.defined_known = false;
            }
        }
    }

    // -- a single pass run again, a program in G-code system C (lathe) -------
    if run.gcode_systems && run.lathe && run.on(PASS_REPEAT) {
        check_pass_repeat(run, block, moves, emit);
    }
    if run.gcode_systems && run.lathe && run.on(GCODE_SYSTEM_C) && !run.system_c_reported {
        check_system_c(run, block, &words, emit);
    }

    // -- several S or T words, too many M codes ------------------------------
    if emit && !words.is_empty() && run.on(BLOCK_WORDS) {
        check_block_words(run, block, &words);
    }

    // -- the words whose reading depends on the machine, and their digits ----
    if emit && run.reads_numbers {
        read_numbers(run, block, &words);
    }

    // -- the machine's limits: top speeds and travel (plan §6.4) -------------
    if emit && !words.is_empty() && (run.check_speeds || run.check_travel) {
        if run.check_speeds {
            check_speeds(run, block, &words);
        }
        if run.check_travel && !contour {
            check_travel(run, block, &words);
        }
    }
}

/// `stateConflicts`, the tool call of a TNC while `M128` or `FUNCTION TCPM` is on: the control takes
/// no tool call then (TNC 426/430 Klartext p. 220, iTNC 530 error 2211, TNC 640 Klartext p. 444 and
/// 449, DIN/ISO p. 409 and 414). A call that names no tool (`TOOL CALL S3000`, `TOOL CALL DL+0.1`)
/// changes the speed or the allowance only and is allowed (TNC 640 Klartext p. 128).
///
/// Nothing is said where the state is not certain: behind a call, a jump, a label a jump may
/// reach, a cycle or an M function gEdit does not know, and where the block of the tool call
/// itself switches `M128` on or off (no page gives the order of the two).
fn check_tool_under_tcp(run: &mut Run, block: &Block, tool_called: bool, emit: bool) {
    let now = run.interp.tcp();
    if let (Some(line), Some(tcp)) = (run.tcp_sure, &now) {
        if tcp.line == line && emit && (tool_called || names_unread_tool(run, block)) {
            let says = |cause: &Cause| {
                let off = if upper(&cause.name).contains("TCPM") {
                    "FUNCTION RESET TCPM"
                } else {
                    "M129"
                };
                format!(
                    "({}, line {}); switch it off with {}",
                    cause.name, cause.line, off
                )
            };
            let cause = Cause::new(tcp.line, &tcp.code);
            let message = format!(
                "{}: the control refuses a tool call while tool centre point control is on {} before the tool call",
                shown(&block.text()),
                says(&cause)
            );
            let rests = Some(Rests::on(State::Tcp, &cause, says));
            run.add_resting(STATE_CONFLICTS, block.line, "warning", message, rests);
        }
    }

    let last = block.line + block.lines.len() as i64;
    let Some(signs) = &run.tcp_signs else {
        return;
    };
    let on_a_line = |regex: &Regex| -> bool {
        block
            .lines
            .iter()
            .any(|line| regex.search(&line.masked).is_some())
    };
    let jumps = on_a_line(&signs.jump);
    let jumped = run.jumped || jumps;
    let uncertain = jumps
        || (jumped && on_a_line(&signs.label))
        || on_a_line(&signs.other)
        || run.call_patterns.iter().any(|call| on_a_line(call))
        || block.written.iter().any(|w| match w.entry {
            // An M function of the machine builder, a cycle or a G code gEdit does not know.
            None => w.kind == Kind::Word && matches!(head_of(&w.code).as_str(), "M" | "G"),
            Some(_) => is_unknown_cycle(w),
        });
    let line = now.map(|tcp| tcp.line);
    run.tcp_sure = match line {
        Some(line) if line >= block.line && line < last => Some(line),
        Some(line) if !uncertain => run.tcp_sure.filter(|sure| *sure == line),
        _ => None,
    };
    run.jumped = jumped;
}

/// What the cycle that a call of a TNC runs does with the spindle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CalledCycle {
    /// It cuts, and the program starts the spindle for it.
    Needs,
    /// `ownSpindle: "starts"`: the control starts the spindle while the cycle runs.
    Starts,
    /// `ownSpindle: "orients"`: the control stops the spindle at an angle (291).
    Orients,
    /// A program (`CYCL DEF 12`, `G39`, `SEL CYCLE`) or a cycle of the machine builder: what it
    /// does with the spindle is not known.
    Unread,
}

/// The cycle the block defines, for the call that comes, as the interpreter reads it.
fn note_cycle(run: &mut Run, block: &Block) {
    if run.tcp_signs.is_none() {
        return;
    }
    // A G code the database does not have at all may be a cycle of the machine builder.
    let unknown = |w: &Written| w.entry.is_none() && head_of(&w.code) == "G";
    if block.written.iter().any(unknown) {
        run.called_cycle = Some(CalledCycle::Unread);
        return;
    }
    let defined = match run.interp.block_definition() {
        None => return,
        Some(Definition::Machining) => CalledCycle::Needs,
        Some(Definition::Program | Definition::Unread) => CalledCycle::Unread,
        // A program as the cycle, or the one that measures the machine (`numbered_cycle`).
        Some(Definition::Known(cycle))
            if ["CYCL DEF 12", "G39", "G238"].contains(&cycle.code.as_str()) =>
        {
            CalledCycle::Unread
        }
        Some(Definition::Known(cycle)) => {
            let entry = run.interp.entry(&cycle.code);
            match entry.and_then(|entry| run.interp.entries.of(entry).own_spindle) {
                Some("starts") => CalledCycle::Starts,
                Some("orients") => CalledCycle::Orients,
                _ => CalledCycle::Needs,
            }
        }
    };
    run.called_cycle = Some(defined);
}

/// A `CYCL DEF` the code data does not know, whose number says that no call runs it (cycle 270 and
/// others, `numbered_cycle` of the interpreter has the pages).
fn works_where_defined(run: &Run, w: &Written) -> bool {
    is_unknown_cycle(w) && run.interp.block_definition().is_none()
}

/// A `CYCL DEF` with a number the code data does not know: only the entry of the keyword itself is
/// found.
fn is_unknown_cycle(w: &Written) -> bool {
    w.kind == Kind::Keyword && w.code == "CYCL DEF"
}

// -- the single passes (manual-check fixes D5-5, D5-4) -------------------------

/// The modal single pass in force (`sets.path: 'cycle'` in the motion group), or `None`.
fn pass_entry<'a>(run: &Run<'a>) -> Option<&'a Json> {
    let code = run.motion_code.as_deref().filter(|code| !code.is_empty())?;
    let entry = run.interp.entry(code)?;
    (entry.as_obj().is_some()
        && run.interp.entries.of(entry).modal
        && run.interp.entries.of(entry).sets.text("path") == Some("cycle"))
    .then_some(entry)
}

/// `passRepeat` (warning): a block that moves nothing while a single pass is in force. The
/// control runs the pass again in it.
fn check_pass_repeat(run: &mut Run, block: &Block, moves: bool, emit: bool) {
    let entry = match pass_entry(run) {
        Some(entry) => entry,
        None => {
            run.pass_live = None;
            return;
        }
    };
    let code = code_of(Some(entry), "");
    for w in &block.written {
        let e = match w.entry {
            Some(e) => e,
            None => continue,
        };
        if e.get("group").as_str() == Some("nonmodal")
            || !run.interp.entries.of(e).sets.get("plane").is_null()
        {
            let dwell = e
                .get("params")
                .items()
                .iter()
                .any(|p| p.get("unit").as_str() == Some("dwell"));
            if !dwell {
                run.pass_live = None;
            }
            return;
        }
    }
    let lengths: HashSet<String> = entry
        .get("params")
        .items()
        .iter()
        .filter(|p| p.get("lengthAlong").truthy())
        .filter_map(|p| p.get("address").as_str().map(upper))
        .collect();
    let tokens = &block.tokens;
    let mut runs = moves
        || block.written.iter().any(|w| {
            w.facts
                .as_ref()
                .is_some_and(|f| f.modal && f.group.as_deref() == Some("motion"))
        });
    if !runs {
        runs = tokens.iter().any(|t| {
            t.kind == Kind::Word
                && lengths.contains(&upper(address_of(t)))
                && !value_text_of(t).is_empty()
        });
    }
    if runs {
        run.pass_live = Some((code, block.line));
        return;
    }
    let (live_code, live_line) = match &run.pass_live {
        Some(live) => live.clone(),
        None => return,
    };
    // NC-2: the modal codes the block writes (the database knows them, not one-shot codes).
    let modal_tokens: HashSet<usize> = block
        .written
        .iter()
        .filter(|w| {
            w.entry.is_some_and(|e| {
                run.interp.entries.of(e).modal && e.get("group").as_str() != Some("nonmodal")
            })
        })
        .map(|w| w.token)
        .collect();
    let mut commands: Vec<&str> = Vec::new();
    for (i, t) in tokens.iter().enumerate() {
        if matches!(t.kind, Kind::Whitespace | Kind::Comment | Kind::BlockNumber) {
            continue;
        }
        let address = upper(address_of(t));
        let allowed = address == "M"
            || address == run.speed_address
            || Some(&address) == run.tool_address.as_ref()
            || address == run.feed_address;
        if t.kind == Kind::Word
            && !modal::is_assignment(t)
            && !value_text_of(t).is_empty()
            && (allowed || modal_tokens.contains(&i))
        {
            commands.push(&t.text);
            continue;
        }
        return;
    }
    let ends = block.lines.iter().any(|line| {
        run.program_end
            .iter()
            .any(|pattern| pattern.search(&line.masked).is_some())
    });
    if emit {
        let what = if commands.is_empty() {
            "An empty block:".to_string()
        } else {
            format!("{}:", commands.join(" "))
        };
        run.add(
            PASS_REPEAT,
            block.line,
            "warning",
            format!(
                "{} the single pass {} is still in force (last pass on line {}), so the control runs that pass again here; write G00 or G01 before this block",
                what, live_code, live_line
            ),
        );
    }
    if ends {
        run.pass_live = None;
    }
}

/// `G70` for a `G` word whose number is 70 (`G070` too), else `None`.
fn g_number(token: &Token) -> Option<String> {
    if token.kind != Kind::Word || upper(address_of(token)) != "G" {
        return None;
    }
    let value = py_strip(value_text_of(token));
    all_digits(value).then(|| format!("G{}", int_text(value)))
}

/// `gcodeSystemC` (warning, once per program): a block written the way G-code system C
/// writes it, on a lathe profile that offers G-code systems.
fn check_system_c(run: &mut Run, block: &Block, words: &[usize], emit: bool) {
    let tokens = &block.tokens;
    let codes: Vec<String> = words.iter().filter_map(|i| g_number(&tokens[*i])).collect();
    let others: Vec<String> = words
        .iter()
        .map(|i| &tokens[*i])
        .filter(|t| !modal::is_assignment(t) && !value_text_of(t).is_empty())
        .map(|t| upper(address_of(t)))
        .filter(|a| a != "G" && a != "N")
        .collect();
    let unit = codes.iter().find(|c| matches!(c.as_str(), "G70" | "G71"));
    let passes = codes
        .iter()
        .find(|c| matches!(c.as_str(), "G20" | "G21" | "G24"));
    let mut found: Option<String> = None;
    if unit.is_some() && others.is_empty() {
        found = Some("written alone, as G-code system C writes inch or metric input".to_string());
    } else if let Some(passes) = passes {
        let positions: BTreeSet<&str> = others
            .iter()
            .map(String::as_str)
            .filter(|a| run.axes.contains(*a) || *a == "R")
            .collect();
        if !positions.is_empty() && others.contains(&run.feed_address) {
            let positions: Vec<&str> = positions.into_iter().collect();
            found = Some(format!(
                "{} written with {} and {}, as G-code system C writes a single pass",
                passes,
                all_of(&positions),
                run.feed_address
            ));
        }
    }
    let found = match found {
        Some(found) => found,
        None => return,
    };
    run.system_c_reported = true;
    if emit {
        run.add(
            GCODE_SYSTEM_C,
            block.line,
            "warning",
            format!(
                "{}: {}. This program may be written in G-code system C, which gEdit does not read; check the G-code system of the machine",
                shown(&block.text()),
                found
            ),
        );
    }
}

// -- the machine's limits (plan §6.4 rule 7) -------------------------------------

/// A number of the limits block as a decimal, or `None` (a bool is no number).
fn limit_number(value: &Json) -> Option<Decimal> {
    match value {
        Json::Int(number) => Some(Decimal::from_int(*number)),
        Json::Float(number) if number.is_finite() => Decimal::parse(&float_repr(*number)),
        _ => None,
    }
}

/// `600`, `-12.5`, `0`: a limit or a value as plain text, no exponent.
fn number_text(value: &Decimal) -> String {
    if value.is_zero() {
        "0".to_string()
    } else {
        value.normalize(Context::DEFAULT).to_plain()
    }
}

/// The number a word is written with and whether a value function makes it absolute
/// (`Some(true)`) or incremental (`Some(false)`), or `None` for anything else.
fn literal_of(token: &Token) -> Option<(NumericLiteral, Option<bool>)> {
    if let Some(value) = &token.value {
        return Some((value.clone(), None));
    }
    let text = py_strip(value_text_of(token));
    let open_at = text.find('(').filter(|at| *at > 0)?;
    if !text.ends_with(')') {
        return None;
    }
    let absolute = match upper(py_strip(&text[..open_at])).as_str() {
        "AC" => true,
        "IC" => false,
        _ => return None,
    };
    let literal = lex::parse_number(py_strip(&text[open_at + 1..text.len() - 1]))?;
    Some((literal, Some(absolute)))
}

fn spindle_text(key: &str) -> String {
    if key == "main" {
        "this machine".to_string()
    } else {
        format!("spindle {} on this machine", key)
    }
}

/// Which spindle a speed or clamp word is for: `(main | address, the limit keys to try)`, or
/// `None` for a word that names no spindle speed.
fn speed_target(run: &Run, token: &Token) -> Option<(String, Vec<String>)> {
    let speed = &run.speed_address;
    let address = upper(address_of(token));
    let index = token.index.as_deref();
    if index.is_none() && address == *speed {
        return Some(("main".to_string(), vec!["main".to_string(), speed.clone()]));
    }
    if modal::names_main_spindle(token, speed, run.main_spindle.as_deref()) {
        let exact = match index {
            Some(index) => format!("{}{}", speed, py_strip(index)),
            None => address,
        };
        return Some(("main".to_string(), vec![upper(&exact), "main".to_string()]));
    }
    if let Some(index) = index {
        if address == *speed && all_digits(py_strip(index)) {
            let key = format!("{}{}", speed, int_text(py_strip(index)));
            return Some((key.clone(), vec![key]));
        }
        return None;
    }
    if modal::is_assignment(token)
        && address.starts_with(speed.as_str())
        && all_digits(&address[speed.len()..])
    {
        return Some((address.clone(), vec![address]));
    }
    if run.spindle_limits.contains_key(&address) {
        return Some((address.clone(), vec![address]));
    }
    None
}

/// `speedLimit`: a speed in rpm or a clamp above the top speed of its spindle (warning).
fn check_speeds(run: &mut Run, block: &Block, words: &[usize]) {
    let (mut upper_bound, mut lower_bound) = (false, false);
    let mut clamp_code = String::new();
    for w in &block.written {
        match w.entry.and_then(modal::speed_limit_bound_of) {
            Some("upper") => {
                upper_bound = true;
                if clamp_code.is_empty() {
                    clamp_code = code_of(w.entry, &w.code);
                }
            }
            Some("lower") => lower_bound = true,
            _ => {}
        }
    }
    let dwell = block
        .entries()
        .iter()
        .any(|e| run.interp.entries.of(e).f_not_feed);
    for i in words {
        let t = &block.tokens[*i];
        let line = block.token_lines[*i];
        if address_of(t).is_empty() {
            continue;
        }
        let address = upper(address_of(t));
        let target: (String, Vec<String>);
        let clamp: bool;
        let mut written = t.text.clone();
        let mut unset = false;
        if run.speed_limit_words.contains(&address) {
            // `LIMS=3000`, `LIMS[2]=1800`: a clamp of the main spindle or of the indexed one.
            let main = match (&t.index, &run.main_spindle) {
                (None, _) => true,
                (Some(index), Some(main)) => modal::same_spindle(index, main),
                _ => false,
            };
            let index = t.index.as_deref().map(py_strip).unwrap_or("");
            if main {
                target = (
                    "main".to_string(),
                    vec!["main".to_string(), run.speed_address.clone()],
                );
            } else if all_digits(index) {
                let key = format!("{}{}", run.speed_address, int_text(index));
                target = (key.clone(), vec![key]);
            } else {
                continue;
            }
            clamp = true;
        } else {
            target = match speed_target(run, t) {
                Some(target) => target,
                None => continue,
            };
            let plain = target.0 == "main";
            if plain && dwell {
                continue; // a dwell's revolutions (`G4 S2`)
            }
            if plain && run.interp.spindle_position().is_some() {
                continue; // a position of the spindle (`G297`, `S90`)
            }
            if upper_bound || lower_bound {
                if !upper_bound {
                    continue; // a lower limit alone is neither a speed nor a clamp
                }
                clamp = true;
                if !clamp_code.is_empty() {
                    written = format!("{} {}", clamp_code, t.text);
                }
            } else {
                clamp = false;
                let unit = run.interp.speed_unit();
                if plain && run.has_surface && unit == "surface" {
                    continue; // a surface speed is no rpm
                }
                unset = plain && run.has_surface && run.has_rpm && unit != "rpm";
            }
        }
        let value = match &t.value {
            Some(literal) => lex::decimal_of(literal),
            None => continue,
        };
        let (key, tries) = target;
        let limit_key = match tries.iter().find(|k| run.spindle_limits.contains_key(*k)) {
            Some(limit_key) => limit_key,
            None => {
                if !run.speed_missing.iter().any(|(known, _)| *known == key) {
                    run.speed_missing.push((key, line));
                }
                continue;
            }
        };
        let limit = run.spindle_limits[limit_key].clone();
        if value <= limit {
            continue;
        }
        let place = spindle_text(if limit_key == "main" || *limit_key == run.speed_address {
            "main"
        } else {
            limit_key
        });
        let message = if clamp {
            format!(
                "{}: the speed clamp is above the top speed of {}, {} rpm",
                shown(&written),
                place,
                number_text(&limit)
            )
        } else {
            let mut message = format!(
                "{} is above the top speed of {}, {} rpm",
                t.text,
                place,
                number_text(&limit)
            );
            if unset {
                // Before the program sets the speed unit the spindle runs in its power-on
                // mode, a speed in rpm; the row says how it was read.
                message.push_str(" (read as rpm: no speed unit is set before it)");
            }
            message
        };
        run.add(SPEED_LIMIT, line, "warning", message);
    }
}

/// `X (diameter)` for a lathe's diameter X, else the axis.
fn axis_label(run: &Run, axis: &str) -> String {
    if axis == "X" && run.lathe && run.diameter_words.contains("X") {
        "X (diameter)".to_string()
    } else {
        axis.to_string()
    }
}

fn travel_text(run: &Run, axis: &str, low: &Decimal, high: &Decimal) -> String {
    if run.angular.contains(axis) {
        return format!(
            "{} {}\u{b0} to {}\u{b0}",
            axis_label(run, axis),
            number_text(low),
            number_text(high)
        );
    }
    format!(
        "{} {} to {} {}",
        axis_label(run, axis),
        number_text(low),
        number_text(high),
        run.travel_units.as_deref().unwrap_or("")
    )
}

/// The word as written, with ` (-650 mm)` behind it where its value is not the number it
/// says (an increment, an inch value against a travel in mm, a diameter read as a radius).
fn word_text(
    token: &Token,
    literal: &NumericLiteral,
    value: &Decimal,
    run: &Run,
    axis: &str,
) -> String {
    if lex::decimal_of(literal) == *value {
        return token.text.clone();
    }
    let quantized = |exp: i64| {
        value
            .quantize(exp, Rounding::HalfEven, Context::DEFAULT)
            .unwrap_or_else(|| value.clone())
    };
    if run.angular.contains(axis) {
        return format!("{} ({}\u{b0})", token.text, number_text(&quantized(-3)));
    }
    // A converted length to the tenth of a micrometre or the ten-thousandth of an inch.
    let places = if run.travel_units.as_deref() == Some("inch") {
        -4
    } else {
        -3
    };
    format!(
        "{} ({} {})",
        token.text,
        number_text(&quantized(places)),
        run.travel_units.as_deref().unwrap_or("")
    )
}

/// `travelLimit`: an absolute axis position outside the machine's travel.
fn check_travel<'a>(run: &mut Run<'a>, block: &Block<'a>, words: &[usize]) {
    if run.interp.other_system().is_some() {
        // Another work coordinate system for this block, or one gEdit cannot tell: neither
        // the program's positions nor the machine's.
        return;
    }
    // The code with its number (`G15 H0`) while every position is a machine position.
    let system = run
        .interp
        .machine_system()
        .map(|at| run.interp.machine_system_name(at));
    let mut machine_code: Option<String> = None;
    let mut declared: HashSet<String> = HashSet::new();
    for w in &block.written {
        let f = match &w.facts {
            Some(f) if f.axis_words.is_some() => f,
            _ => continue,
        };
        if f.builder_datum {
            // `M92` counts from a point at a distance from the machine datum that only the
            // machine knows (TNC 640 Klartext p. 371, TNC 426 Klartext p. 204).
            return;
        }
        if f.axis_words.as_deref() == Some("data") {
            return; // values, not positions (a coordinate set, a shift, a blank form)
        }
        if machine_code.is_none() {
            machine_code = Some(code_of(w.entry, &w.code));
        }
        if let Some(entry) = w.entry {
            for param in entry.get("params").items() {
                if let Some(address) = param.get("address").as_str() {
                    declared.insert(upper(address));
                }
            }
        }
    }
    let mut shared: Option<(Vec<&'a Json>, Vec<&'a Json>, Option<i64>)> = None;
    for i in words {
        let t = &block.tokens[*i];
        let line = block.token_lines[*i];
        let address = upper(address_of(t));
        if t.index.is_some()
            || !run.axes.contains(&address)
            || run.twins.contains(&address)
            || value_text_of(t).is_empty()
        {
            continue;
        }
        let (literal, function) = match literal_of(t) {
            Some(found) => found,
            None => continue,
        };
        let in_machine =
            system.is_some() || (machine_code.is_some() && !declared.contains(&address));
        if !in_machine && (run.interp.frame().is_some() || run.interp.tcp().is_some()) {
            continue; // a rotated or tilted frame, or the tool tip under TCP: no axis position
        }
        if t.incremental || function == Some(false) {
            continue;
        }
        if function != Some(true) {
            let distance = run.interp.distance().to_string();
            if distance == "incremental" {
                continue;
            }
            if distance != "absolute" {
                run.note(
                    "travel-distance",
                    line,
                    format!(
                        "Travel: at line {} it is not known whether the positions are absolute or incremental, so they are compared only where the program sets it.",
                        line
                    ),
                    "info",
                );
                continue;
            }
        }
        let (low, high) = match run.travel.get(&address) {
            Some(span) => span.clone(),
            None => {
                if !run
                    .travel_missing
                    .iter()
                    .any(|(known, _)| *known == address)
                {
                    run.travel_missing.push((address, line));
                }
                continue;
            }
        };
        if !run.angular.contains(&address) && run.travel_units.is_none() {
            continue;
        }
        let (entries, in_force, cycle_block) = shared.get_or_insert_with(|| {
            let cycle = run.interp.active_cycle().filter(|cycle| !cycle.is_empty());
            let in_force: Vec<&'a Json> = cycle
                .and_then(|cycle| run.interp.entry(cycle))
                .into_iter()
                .collect();
            (block.entries(), in_force, block.cycle_block())
        });
        let (entries, in_force, cycle_block) = (entries.clone(), in_force.clone(), *cycle_block);
        let mut value = match axis_value(run, t, &literal, &entries, &in_force, &[], cycle_block) {
            Some(value) => value,
            None => continue,
        };
        let ctx = Context::DEFAULT;
        if run.diameter_words.contains(&address) && run.lathe {
            match run.interp.diameter_reading(Some(&address)) {
                "radius" => value = value.mul(&Decimal::from_int(2), ctx),
                "diameter" => {}
                _ => continue,
            }
        }
        if !in_machine {
            let travel = high.sub(&low, ctx);
            work_position(run, &address, value, line, t, &literal, &travel);
            continue;
        }
        if low <= value && value <= high {
            continue;
        }
        let message = format!(
            "{} is outside the travel of this machine, {} (in machine coordinates, {})",
            word_text(t, &literal, &value, run, &address),
            travel_text(run, &address, &low, &high),
            machine_code.as_deref().or(system.as_deref()).unwrap_or("")
        );
        run.add(TRAVEL_LIMIT, line, "error", message);
    }
}

/// Keeps the lowest and the highest position of `axis` in work coordinates, and the line
/// where their span first grows past `travel` (the length of the axis's travel).
fn work_position(
    run: &mut Run,
    axis: &str,
    value: Decimal,
    line: i64,
    token: &Token,
    literal: &NumericLiteral,
    travel: &Decimal,
) {
    let word = word_text(token, literal, &value, run, axis);
    let kept = match run.work_range.iter_mut().find(|(known, _)| known == axis) {
        Some((_, kept)) => kept,
        None => {
            run.work_range.push((
                axis.to_string(),
                WorkRange {
                    lowest: value.clone(),
                    low_line: line,
                    low_word: word.clone(),
                    highest: value,
                    high_line: line,
                    high_word: word,
                    line: None,
                },
            ));
            return;
        }
    };
    if value < kept.lowest {
        kept.lowest = value;
        kept.low_line = line;
        kept.low_word = word;
    } else if value > kept.highest {
        kept.highest = value;
        kept.high_line = line;
        kept.high_word = word;
    }
    if kept.line.is_none() && kept.highest.sub(&kept.lowest, Context::DEFAULT) > *travel {
        kept.line = Some(line);
    }
}

/// A length of an axis in the travel's units (degrees for a rotary axis): `1000 mm`.
fn span_text(run: &Run, axis: &str, value: &Decimal) -> String {
    if run.angular.contains(axis) {
        return format!("{}\u{b0}", number_text(value));
    }
    format!(
        "{} {}",
        number_text(value),
        run.travel_units.as_deref().unwrap_or("")
    )
}

/// The number class of a word in its block, remembered per combination.
fn class_of<'a>(
    run: &mut Run<'a>,
    address: &str,
    entries: &[&'a Json],
    in_force: &[&'a Json],
    lent: &[Json],
    cycle_block: Option<i64>,
) -> Option<String> {
    let ids = |list: &[&Json]| -> Vec<usize> {
        list.iter().map(|e| *e as *const Json as usize).collect()
    };
    let feed_unit = run.interp.feed_unit().to_string();
    let pitch_feed = run.interp.pitch_feed();
    let mut all: Vec<&Json> = in_force.to_vec();
    all.extend(lent.iter());
    // What a mode lends is built anew for every block, so only a block without it is remembered.
    let key: Option<ClassKey> = lent.is_empty().then(|| {
        (
            address.to_string(),
            ids(entries),
            ids(in_force),
            feed_unit.clone(),
            pitch_feed,
            cycle_block,
        )
    });
    if let Some(known) = key.as_ref().and_then(|key| run.classes.get(key)) {
        return known.clone();
    }
    let class = machine::number_class_of(
        address,
        run.profile,
        &feed_unit,
        entries,
        pitch_feed,
        &all,
        cycle_block,
    );
    if let Some(key) = key {
        run.classes.insert(key, class.clone());
    }
    class
}

/// What a literal of a class is worth, or the readings to ask about, remembered.
fn reading_of(run: &mut Run, literal: &NumericLiteral, class: &str) -> Resolved {
    let key = (
        literal.raw.clone(),
        literal.has_point,
        class.to_string(),
        run.units.clone(),
    );
    if let Some(known) = run.readings.get(&key) {
        return known.clone();
    }
    let found = Rc::new(machine::resolve_value(
        literal,
        Some(class),
        &run.machine,
        run.profile,
        &run.units,
    ));
    run.readings.insert(key, found.clone());
    found
}

/// A feed the machine can count in steps (`numberInput.classes`, the choice "Point-less feeds").
fn is_feed(class: &str) -> bool {
    matches!(class, "feedPerMin" | "feedPerRev")
}

fn is_dimension(class: Option<&str>) -> bool {
    matches!(class, Some("length" | "angle"))
}

/// The value of an axis word in the travel's units (degrees for a rotary axis), or `None`
/// where the machine decides and none is chosen (`machineReading` says so).
fn axis_value<'a>(
    run: &mut Run<'a>,
    token: &Token,
    literal: &NumericLiteral,
    entries: &[&'a Json],
    in_force: &[&'a Json],
    lent: &[Json],
    cycle_block: Option<i64>,
) -> Option<Decimal> {
    let address = upper(address_of(token));
    let class = class_of(run, address_of(token), entries, in_force, lent, cycle_block)?;
    if !is_dimension(Some(&class)) {
        return None;
    }
    let found = reading_of(run, literal, &class);
    let mut value = Decimal::parse(found.0.as_deref()?)?;
    if class == "length" && !run.angular.contains(&address) {
        let inch = Decimal::parse("25.4")?;
        let ctx = Context::DEFAULT;
        match (run.units.as_str(), run.travel_units.as_deref()) {
            ("inch", Some("mm")) => value = value.mul(&inch, ctx),
            ("mm", Some("inch")) => value = value.div(&inch, ctx)?,
            _ => {}
        }
    }
    Some(value)
}

/// `aloneInBlock`: nothing else in the block (a call's arguments behind it excepted).
fn check_alone(run: &mut Run, block: &Block, w: &Written) {
    let f = facts(w);
    let letter = head_of(&w.code);
    let mut others: Vec<&str> = Vec::new();
    // `G7.1 H20.` on a machine whose `H` is no step of the C axis: it would be one with another
    // machine setting.
    let mut steps: Vec<&Token> = Vec::new();
    // 5h-20: a written end of block (`G8 P1;`, a comment behind it or not) is no word of the block.
    let written_end = |t: &Token| t.kind == Kind::Comment || t.text == ";";
    let words = block
        .tokens
        .iter()
        .rposition(|t| !written_end(t))
        .map_or(0, |last| last + 1);
    for (i, t) in block.tokens[..words].iter().enumerate() {
        if i == w.token
            || matches!(
                t.kind,
                Kind::BlockNumber | Kind::Skip | Kind::Label | Kind::Comment | Kind::Continuation
            )
        {
            continue;
        }
        if f.data && i > w.token {
            // The arguments of a call stand behind it; another code of its letter is not one.
            if t.kind == Kind::Word && upper(address_of(t)) == letter && !modal::is_assignment(t) {
                others.push(&t.text);
            }
            continue;
        }
        // The code's own words: its parameters, and the axes where they are data (`axisWords`).
        let address = upper(address_of(t));
        // `G7.1 H20.`: a step of the axis (`addresses.incremental`) is a word of that axis.
        let axis_data = f.axis_words.as_deref() == Some("data")
            && (run.axes.contains(&address) || run.twins.contains(&address));
        if t.kind == Kind::Word
            && !modal::is_assignment(t)
            && (f.own.contains(&address) || axis_data)
        {
            continue;
        }
        if t.kind == Kind::Word
            && !modal::is_assignment(t)
            && f.axis_words.as_deref() == Some("data")
        {
            steps.push(t);
        }
        others.push(&t.text);
    }
    if !others.is_empty() {
        let place = if f.data {
            format!("in front of it or another {} code", letter)
        } else {
            "besides it".to_string()
        };
        run.add(
            ALONE_IN_BLOCK,
            w.line,
            "error",
            format!(
                "{}: has to stand in a block of its own; the block writes {} {}{}",
                f.code,
                shown(&others.join(" ")),
                place,
                step_setting(run, &steps)
            ),
        );
    }
}

/// The machine setting that would make a word of `words` the step of an axis
/// (`addresses.incremental`), as the end of a finding, or nothing. The names are the ones the
/// machine page shows: the label of the setting and of its choice.
fn step_setting(run: &Run, words: &[&Token]) -> String {
    let variants = run.profile.get("machineParams").get("variants").items();
    for word in words {
        let address = upper(address_of(word));
        for variant in variants {
            for choice in variant.get("choices").items() {
                let steps = choice.get("overlay").get("addresses").get("incremental");
                let mut steps = steps.as_obj().into_iter().flat_map(|steps| steps.iter());
                let axis = steps.find(|(step, _)| upper(step) == address);
                let (Some(axis), Some(setting), Some(choice)) = (
                    axis.and_then(|(_, axis)| axis.as_str()),
                    variant.get("label").as_str(),
                    choice.get("label").as_str(),
                ) else {
                    continue;
                };
                return format!(
                    "; {} is a step of the {} axis only with the machine setting \"{}\" on \"{}\"",
                    shown(&word.text),
                    axis,
                    setting,
                    choice
                );
            }
        }
    }
    String::new()
}

/// `blockWords`, a word the control refuses in the block of the code (`refusedWords`): the alarm
/// PS0082 of a Fanuc for an `H` beside `G37`, and for a `T` on a lathe (B-64695EN p. 650). The
/// arguments of a macro call in the same block are no words of it.
fn check_refused_words(run: &mut Run, block: &Block, w: &Written) {
    let f = facts(w);
    let mut others = block.written.iter().filter(|other| other.token != w.token);
    if others.any(|other| other.facts.as_ref().is_some_and(|other| other.data)) {
        return;
    }
    let refused = |t: &&Token| {
        t.kind == Kind::Word
            && !modal::is_assignment(t)
            && !value_text_of(t).is_empty()
            && f.refused_words.contains(&upper(address_of(t)))
    };
    if let Some(word) = block.tokens.iter().find(refused) {
        run.add(
            BLOCK_WORDS,
            w.line,
            "error",
            format!(
                "{}: {} may not stand in the same block, the control gives an alarm; write it in a block before",
                f.code,
                shown(&word.text)
            ),
        );
    }
}

/// `blockWords`: two plain speed or tool words in a block, or more M codes than the control
/// takes (`syntax.maxMCodes`). A block whose words are data (a macro call) is left out.
fn check_block_words(run: &mut Run, block: &Block, words: &[usize]) {
    if block
        .written
        .iter()
        .any(|w| w.facts.as_ref().is_some_and(|f| f.data))
    {
        return;
    }
    // Text gEdit does not read may hold any letter, and in a formula no word of a block stands.
    if run
        .unread_axes
        .as_ref()
        .is_some_and(|axes| unread::has_unread_text(&block.tokens, axes))
    {
        return;
    }
    let (mut speed, mut tool, mut m_count) = (0i64, 0i64, 0i64);
    let mut tools: Vec<&Token> = Vec::new();
    for i in words {
        let t = &block.tokens[*i];
        if run.unread_axes.is_some() && unread::is_behind_operator(&block.tokens, *i) {
            continue;
        }
        let address = upper(address_of(t));
        if address.is_empty() || t.index.is_some() || t.text.contains('=') {
            continue;
        }
        if address == run.speed_address {
            speed += 1;
        } else if Some(&address) == run.tool_address.as_ref() {
            tool += 1;
            tools.push(t);
        } else if address == "M" {
            m_count += 1;
        }
    }
    if tool > 1 && run.rightmost_tool {
        check_last_tool(run, block, &tools);
        tool = 1;
    }
    if tool == 2 && two_tools_with_change(run, block) {
        // `T7 T8 M6`: the first word is the tool the change loads and the second the one
        // the magazine prepares; the tool rule takes the first.
        tool = 1;
    }
    let tool_address = run
        .tool_address
        .clone()
        .unwrap_or_else(|| "None".to_string());
    for (address, count) in [(run.speed_address.clone(), speed), (tool_address, tool)] {
        if count > 1 {
            run.add(
                BLOCK_WORDS,
                block.line,
                "error",
                format!(
                    "{}: {} {} words in one block",
                    shown(&block.text()),
                    count,
                    address
                ),
            );
        }
    }
    if let Some(max_m) = run.max_m {
        if m_count > max_m {
            run.add(
                BLOCK_WORDS,
                block.line,
                "error",
                format!(
                    "{}: {} M codes in one block; the control takes at most {}",
                    shown(&block.text()),
                    m_count,
                    max_m
                ),
            );
        }
    }
}

/// `blockWords` on a control that takes the rightmost of several tool words (Okuma machining
/// centre, OSP-P11M p. 68: the word furthest to the right of its kind runs, printed for
/// `M6 T1 T2`): `T1 M6 T2` puts T2 into the spindle and T1 is never fetched. The other tool words
/// have no effect whatever they were meant for, so this is a warning and no error. A number gEdit
/// cannot read gives no finding.
fn check_last_tool(run: &mut Run, block: &Block, tools: &[&Token]) {
    // The words behind a call are what the called program gets.
    let calls = |line: &BlockLine| {
        let mut patterns = run.call_patterns.iter();
        patterns.any(|call| call.search(&line.masked).is_some())
    };
    if block.lines.iter().any(calls) {
        return;
    }
    let numbers: Option<Vec<String>> = tools
        .iter()
        .map(|t| {
            let number = py_strip(value_text_of(t));
            all_digits(number).then(|| int_text(number))
        })
        .collect();
    let (Some(numbers), Some(address)) = (numbers, run.tool_address.clone()) else {
        return;
    };
    let Some((last, others)) = numbers.split_last() else {
        return;
    };
    let mut ignored: Vec<String> = Vec::new();
    for number in others.iter().filter(|number| *number != last) {
        let word = format!("{address}{number}");
        if !ignored.contains(&word) {
            ignored.push(word);
        }
    }
    if ignored.is_empty() {
        return;
    }
    let change = if is_tool_change(run, block) {
        format!("; the tool change brings {address}{last} into the spindle")
    } else {
        String::new()
    };
    run.add(
        BLOCK_WORDS,
        block.line,
        "warning",
        format!(
            "{}: {} tool numbers in one block; the control takes the last one ({}{}) and ignores {}{}",
            shown(&block.text()),
            tools.len(),
            address,
            last,
            all_of(&ignored),
            change
        ),
    );
}

/// `blockWords` (M12.5 decision 8): a block with two tool words is legal when it also
/// writes the tool-change code and the tool rule takes the first of the two words, or the
/// last one, where the control executes the rightmost word (Okuma machining centre).
fn two_tools_with_change(run: &Run, block: &Block) -> bool {
    let (trigger, tool_address) = match (run.tool_trigger, &run.tool_address) {
        (Some(trigger), Some(address)) => (trigger, address),
        _ => return false,
    };
    let mut first: Option<&Token> = None;
    let mut last: Option<&Token> = None;
    let mut change = false;
    for line in &block.lines {
        let mut blanked = line.masked.clone();
        for t in block.line_tokens(line) {
            if t.kind != Kind::Word || t.index.is_some() || t.text.contains('=') {
                continue;
            }
            let address = upper(address_of(t));
            if address == "M" && py_strip(value_text_of(t)).trim_start_matches('0') == "6" {
                change = true;
            }
            if address == *tool_address {
                if first.is_none() {
                    first = Some(t);
                }
                last = Some(t);
                for slot in blanked.iter_mut().take(t.end).skip(t.start) {
                    *slot = ' ';
                }
            }
        }
        if trigger.search(&blanked).is_some() {
            change = true;
        }
    }
    let (first, last) = match (first, last) {
        (Some(first), Some(last)) if change => (first, last),
        _ => return false,
    };
    let pattern = match run.tool_pattern {
        Some(pattern) => pattern,
        None => return true,
    };
    let Some(tool) = tool_of(run, block) else {
        return false;
    };
    [first, last].iter().any(|word| {
        let chars = chars_of(&word.text);
        pattern
            .search(&chars)
            .is_some_and(|found| station_text(&station_in(pattern, &chars, &found)) == tool)
    })
}

/// `match.groupdict().get("tool") or match.group(0)`.
fn station_in(pattern: &Regex, chars: &[char], found: &Match) -> String {
    match named_group(pattern, chars, found, "tool") {
        Some(tool) if !tool.is_empty() => tool,
        _ => match_text(chars, found),
    }
}

/// A tool line of the profile's tool rule (`toolCall.trigger`, not `toolCall.ignore`).
fn is_tool_change(run: &Run, block: &Block) -> bool {
    if block.to_macro {
        return false;
    }
    let trigger = match run.tool_trigger {
        Some(trigger) => trigger,
        None => return false,
    };
    block.lines.iter().any(|line| {
        if trigger.search(&line.masked).is_none() {
            return false;
        }
        // `G180 T0202`: not known to be a tool change, so no check speaks of one.
        let unsettled = modal::unread_tool(block.line_tokens(line), &line.masked, run.cp)
            .is_some_and(|unread| unread.station.is_some());
        if unsettled {
            return false;
        }
        let Some(ignore) = run.tool_ignore.filter(|_| !run.tool_from_before) else {
            return true;
        };
        // `T0000 TL=050607` on an Okuma lathe: the rules read the line as they read a number.
        ignore.search(&line.masked).is_none()
            || modal::unread_tool(block.line_tokens(line), &line.masked, run.cp)
                .is_some_and(|unread| ignore.search(&unread.probe).is_none())
    })
}

/// The tool a block's tool line names, as the profile's `toolCall.tool` reads it.
fn tool_of(run: &Run, block: &Block) -> Option<String> {
    let pattern = run.tool_pattern?;
    block.lines.iter().find_map(|line| {
        let found = pattern.search(&line.masked)?;
        Some(station_text(&station_in(pattern, &line.masked, &found)))
    })
}

/// Whether a line of the block writes a tool number gEdit cannot read (`T=VC1`, `T#5`).
fn names_unread_tool(run: &Run, block: &Block) -> bool {
    block
        .lines
        .iter()
        .any(|line| modal::unread_tool(block.line_tokens(line), &line.masked, run.cp).is_some())
}

/// The station a lone tool word names (`toolCall.tool`'s group), as its number, or `None`.
fn station_of(run: &Run, text: &str) -> Option<String> {
    let pattern = run.tool_pattern?;
    let chars = chars_of(text);
    let found = pattern.search(&chars)?;
    let station = named_group(pattern, &chars, &found, "tool")?;
    let station = py_strip(&station);
    all_digits(station).then(|| int_text(station))
}

/// A word that sets the main spindle's speed: the plain speed word, or `S1=` and `S[1]=`.
fn writes_speed(run: &Run, token: &Token) -> bool {
    if upper(address_of(token)) == run.speed_address && !modal::is_assignment(token) {
        return true;
    }
    modal::names_main_spindle(token, &run.speed_address, run.main_spindle.as_deref())
}

// -- what is not read where it runs (Fagor) -------------------------------------

/// What the program runs on a line that is not read there ([`Unseen`]).
fn unseen_at(run: &Run, line: i64) -> Option<Does> {
    let (unseen, first) = run.unseen.as_ref()?;
    let index = usize::try_from(line - first).ok()?;
    unseen.places.get(&index).map(|(_, does)| *does)
}

/// Behind a stored text, a call or a turned turret the state is not what the lines above left:
/// the motion always, the spindle and the rest where it may have changed.
fn forget_unseen(run: &mut Run, block: &Block) {
    for line in block.line..block.line + block.lines.len() as i64 {
        let Some(does) = unseen_at(run, line) else {
            continue;
        };
        run.motion_modal = None;
        if does.state {
            run.after_end();
        }
    }
}

/// `LL NAME` without a part `%L NAME` in the file (Fagor 8065, error 1160).
fn check_local_parts(run: &mut Run) {
    let Some((unseen, first)) = run.unseen.clone() else {
        return;
    };
    for (index, name) in &unseen.missing {
        run.add(
            JUMP_TARGETS,
            first + *index as i64,
            "error",
            format!(
                "LL {name}: no part %L {name} in this file. LL finds a part of the same file only; \
                 the control stops here with an error"
            ),
        );
    }
}

// -- the spindle ---------------------------------------------------------------

/// `spindleOff` and `toolChangeSpindle`: a cut while no spindle runs.
fn spindle_cut_checks(
    run: &mut Run,
    block: &Block,
    busy: &[&Written],
    cut: bool,
    tool_change: bool,
    emit: bool,
) {
    let running_before = run.turns();
    let known_before = run.spindle_known;
    // Whether the block starts a spindle, or whether nobody can tell behind it. Else a stop from
    // above it holds on: a tool change on a Brother leaves the turning spindle as it is.
    let mut ends = false;
    let mut stops = tool_change && !run.lathe;
    let mut stopped = false;
    // A tool change on a machining centre takes the tool out of the spindle: the spindle
    // stops. A turret indexes while the spindle turns, so on a lathe it changes nothing.
    if tool_change && !run.lathe {
        // The turning spindle of a Brother holds the workpiece and turns on.
        run.running.remove("main");
        if let Some(named) = &mut run.named {
            named.change_tool();
        }
        run.spindle_known = run.turning_known || !run.has_turning;
        run.stop = (StopKind::ToolChange, block.line, shown(&block.text()));
        run.stop_reported = false;
    }
    // `G112 M5`: the spindle codes of the block are for the other turret.
    let other_side = |w: &&Written| {
        w.entry
            .is_some_and(|entry| modal::rates_for(entry) == Some("other-side"))
    };
    let here = !block.written.iter().any(|w| other_side(&w));
    note_speeds(run, block);
    for w in busy.iter().filter(|_| here) {
        if facts(w).orients {
            // The spindle is held at an angle: a feed move into a groove is wanted (the examples
            // of cycle 18, TNC 426 p. 283, iTNC 530 DIN/ISO p. 359). Nothing is said until the
            // next M3, M4, M5 or tool call.
            run.spindle_known = false;
            ends = true;
        }
        if facts(w).turns_tool {
            // The cycle starts the driven tool after the positioning. Behind `G180` it turns on, as
            // after `M13` (OSP-P300 lathe, LG33-019-R22, p. 233). Behind a tap it may stand: the
            // synchronized ones stop it (p. 236), and a parameter makes `G184` and `G298` such a
            // one (p. 247). So behind a tap its state is not known, and an `M5` for the turning
            // spindle says nothing of it. Both are "no standing tool" here, until `M12`.
            run.running.insert("tool".to_string());
            ends = true;
        }
        if let Some((key, on)) = facts(w).spindle {
            let token = &block.tokens[w.token];
            let turned = if run.named.is_some() {
                named_spindle_event(run, block, token, on, w.line)
            } else {
                spindle_event(run, key.to_string(), on, w.line, &token.text);
                true
            };
            ends = ends || turned && on;
            stops = stops || turned;
            stopped = stopped || turned && !on;
        }
    }
    // `M3.POS`: what stands behind the code is no spindle's name. A string that is a macro may
    // hold any block.
    if block.tokens.iter().any(|t| match t.kind {
        Kind::Word => {
            t.index.is_some()
                && named_spindle(t).is_none()
                && run.suffix_address == Some(upper(address_of(t)))
        }
        Kind::String => run.macros,
        _ => false,
    }) {
        run.spindle_known = false;
        ends = true;
    }
    if !run.spindle_heads.is_empty() {
        for w in &block.written {
            if w.entry.is_none()
                && w.kind == Kind::Word
                && run.spindle_heads.contains(&head_of(&w.code))
            {
                // An M code the database does not know may start or stop a spindle.
                run.spindle_known = false;
                ends = true;
            }
        }
        // `M1=3`, `M2=4`: a spindle named by its number (an assignment of an `M` head).
        for (i, t) in block.tokens.iter().enumerate() {
            if t.kind != Kind::Word
                || t.index.is_some()
                || !t.text.contains('=')
                || !modal::is_assignment(t)
            {
                continue;
            }
            let address = upper(address_of(t));
            let head = head_of(&address);
            let number = address.strip_prefix(head.as_str()).unwrap_or("");
            if !run.spindle_heads.contains(&head) || !all_digits(number) {
                continue;
            }
            let entry = run
                .interp
                .entry(&format!("{}{}", head, py_strip(value_text_of(t))));
            let found = match run.facts_of(entry) {
                Some(found) => found,
                None => {
                    run.spindle_known = false;
                    ends = true;
                    continue;
                }
            };
            let on = match found.spindle {
                Some(("main", on)) => on,
                _ => continue,
            };
            let main = run
                .main_spindle
                .as_deref()
                .is_some_and(|main| modal::same_spindle(number, main));
            let key = if main {
                "main".to_string()
            } else {
                format!("n{}", number)
            };
            spindle_event(run, key, on, block.token_lines[i], &t.text);
            ends = ends || on;
            stops = true;
            stopped = stopped || !on;
        }
    }
    if ends {
        run.trace.mark(State::Spindle, block.line, false);
    } else if stops && !run.turns() && (run.spindle_known || stopped) {
        // Behind `M30` nobody knows whether the turning spindle of a Brother runs, but a run that
        // comes there from a call can stop here.
        let cause = stop_cause(&run.stop);
        run.trace.makes(State::Spindle, block.line, cause);
    }
    if !cut || !emit || run.in_part {
        return;
    }
    if running_before || run.turns() {
        return;
    }
    if !(known_before && run.spindle_known) {
        return;
    }
    if run.stop_reported {
        if let Some(gate) = run.stop_gate {
            run.trace.later(gate, block.line, None);
        }
        return;
    }
    let kind = run.stop.0;
    let cause = stop_cause(&run.stop);
    let check = stop_check(&cause);
    let rests = Rests::on(State::Spindle, &cause, stop_text);
    let tail = rests.said.clone();
    let message = format!("{}{}", shown(&block.text()), tail);
    let rests = Some(rests);
    let gate = run.trace.gate(block.line, rests, tail);
    run.stop_gate = Some(gate);
    if kind == StopKind::Never {
        run.never_rows.push((block.line, message, gate));
    } else if run.turning_sure {
        run.add_gated(check, block.line, "warning", message, gate);
    } else {
        run.turning_rows.push((check, block.line, message, gate));
    }
    run.stop_reported = true;
}

/// The stop in force, as a finding names it.
fn stop_cause((kind, line, text): &(StopKind, i64, String)) -> Cause {
    Cause {
        change: *kind == StopKind::ToolChange,
        ..Cause::new(*line, text)
    }
}

fn stop_check(cause: &Cause) -> usize {
    if cause.change {
        TOOL_CHANGE_SPINDLE
    } else {
        SPINDLE_OFF
    }
}

/// What a finding says behind the text of the cut.
fn stop_text(cause: &Cause) -> String {
    let Cause { line, name, change } = cause;
    if *line == 0 {
        ": a cut before the program starts a spindle".to_string()
    } else if *change {
        format!(": the first cut after the tool change on line {line} ({name}), and no spindle start between them")
    } else {
        format!(": a cut while the spindle is stopped ({name} on line {line})")
    }
}

/// How a finding names a modal call.
fn call_and_line(cause: &Cause) -> String {
    format!("modal call of {} (line {})", cause.name, cause.line)
}

/// The spindle an M function names behind a point (`M3.S1`, `M3.S`; Fagor 8065 programming
/// manual, Ref. 1309, p. 120): `1`, empty for `S`; `None` for a plain `M3` and for anything else
/// there.
fn named_spindle(token: &Token) -> Option<String> {
    let name = upper(token.index.as_deref()?);
    let number = name.strip_prefix('S')?;
    (token.text.contains('.') && named_spindles::place(number).is_some())
        .then(|| number.to_string())
}

/// The spindles whose speed stands in the block (`S1000`, `S2=500`), or `None` where the word may
/// be something else of a code beside it (`M19 S45`).
fn speeds_in(run: &Run, block: &Block) -> Option<Vec<u8>> {
    let mut found = Vec::new();
    for t in block.tokens.iter().filter(|t| t.kind == Kind::Word) {
        let plain = t.index.is_none() && upper(address_of(t)) == run.speed_address;
        let number = match run.interp.numbered_speed(t) {
            None if plain => String::new(),
            None => continue,
            Some(number) => number,
        };
        found.push(named_spindles::place(&number)?);
    }
    let owns = |w: &Written| {
        w.facts
            .as_ref()
            .is_some_and(|f| f.params.contains(&run.speed_address))
    };
    (found.is_empty() || !block.written.iter().any(owns)).then_some(found)
}

/// The speeds and the master spindle (`#MASTER S2`) that the block writes.
fn note_speeds(run: &mut Run, block: &Block) {
    if run.named.is_none() {
        return;
    }
    let speeds = speeds_in(run, block).unwrap_or_default();
    let master = run
        .interp
        .named_main()
        .filter(|(_, line)| (block.line..block.line + block.lines.len() as i64).contains(line))
        .map(|(name, _)| named_spindles::place(name));
    let Some(named) = &mut run.named else { return };
    if let Some(master) = master {
        named.name_master(master);
    }
    for spindle in speeds {
        named.speed(spindle);
    }
}

/// `M3`, `M3.S1`, `M5` of a control whose M functions name a spindle. The answer: a spindle started,
/// or one that turned may have stopped.
fn named_spindle_event(run: &mut Run, block: &Block, token: &Token, on: bool, line: i64) -> bool {
    let suffix = named_spindle(token);
    run.spindle_ever |= on;
    if suffix.is_none() && token.index.is_some() {
        return false; // `M3.POS`: the check takes the state for not known.
    }
    let target = suffix.as_deref().and_then(named_spindles::place);
    let speeds = speeds_in(run, block);
    let master_named = run.interp.named_main().is_some();
    let Some(named) = &mut run.named else {
        return false;
    };
    if on {
        run.spindle_known = true;
        if let Some(target) = target {
            named.start(target);
            return true;
        }
        // The spindles whose speed stands in the block and that have no M function of their own.
        let own: Vec<u8> = block
            .written
            .iter()
            .filter(|w| w.facts.as_ref().is_some_and(|f| f.spindle.is_some()))
            .filter_map(|w| named_spindles::place(&named_spindle(&block.tokens[w.token])?))
            .collect();
        let Some(mut speeds) = speeds else {
            run.spindle_known = false;
            return true;
        };
        speeds.retain(|spindle| !own.contains(spindle));
        for spindle in &speeds {
            match spindle {
                0 => named.start_plain(master_named),
                _ => named.start(*spindle),
            }
        }
        if speeds.is_empty() {
            named.start_master();
        }
        return true;
    }
    // A stop under a name says nothing of the others: it leaves open what was open.
    match target {
        Some(target) if !named.stop(target) => return false,
        Some(_) => {}
        None => {
            named.stop_master();
            run.spindle_known = true;
        }
    }
    if !named.may_turn() {
        run.stop = (StopKind::Code, line, token.text.clone());
        run.stop_reported = false;
    }
    true
}

fn spindle_event(run: &mut Run, key: String, on: bool, line: i64, text: &str) {
    // `M3` turns only with the milling spindle selected, and that stops the turning spindle.
    if key == "turning" || on {
        run.turning_known = true;
        run.turning_sure = true;
    }
    run.spindle_known = run.turning_known || !run.has_turning;
    if on {
        run.running.insert(key);
        run.spindle_ever = true;
    } else {
        run.running.remove(&key);
        if run.running.is_empty() {
            run.stop = (StopKind::Code, line, text.to_string());
            run.stop_reported = false;
        }
    }
}

// -- conflicts -----------------------------------------------------------------

/// The first condition of `conflicts` that holds for this code, as a sentence with what it rests
/// on, or `None`.
fn conflict_in_force(
    run: &Run,
    own: &str,
    at: i64,
    conflicts: &[String],
) -> Option<(String, Option<Rests>)> {
    for raw in conflicts {
        let (negate, name) = match raw.strip_prefix('!') {
            Some(name) => (true, name),
            None => (false, raw.as_str()),
        };
        let (holds, detail, rests) = match condition(run, own, at, name) {
            Some(found) => found,
            None => continue,
        };
        if holds == negate {
            continue;
        }
        if negate {
            let text = if let Some(group) = name.strip_prefix("frame:") {
                format!(
                    "the control takes it only while a frame of the group '{}' is open, and none is",
                    group
                )
            } else if let Some(code) = name.strip_prefix("code:") {
                // CODE-10: one code by name (`!code:G68`), never the raw condition text.
                format!(
                    "the control takes it only while {} is in force, and it is not",
                    code
                )
            } else {
                format!(
                    "the control takes it only while {}, and that is not so",
                    condition_text(name)
                )
            };
            return Some((text, None));
        }
        let text = match detail {
            Some(detail) if !detail.is_empty() => detail,
            _ => condition_text(name).to_string(),
        };
        return Some((format!("{}{}", REFUSED_WHILE, text), rests));
    }
    None
}

/// The code `f` on line `at`, of the block at `line`, switches a radius compensation `on` or off.
/// Which ones end there is the rule of the modal state. A code without a `group` (a user's own
/// code file) has a place of its own behind the groups, which every such code ends.
fn note_radius(run: &mut Run, line: i64, f: &Facts, at: i64, on: bool) {
    let groups = run.interp.comp_groups();
    let group = f.group.as_deref();
    let ends = |(_, other): &(usize, &String)| run.interp.ends_compensation(group, other);
    let mut ended: Vec<usize> = groups
        .iter()
        .enumerate()
        .filter(ends)
        .map(|g| g.0)
        .collect();
    let own = groups.iter().position(|other| group == Some(other));
    let place = own.unwrap_or(groups.len());
    ended.push(groups.len());
    run.radius_comp.retain(|(place, ..)| !ended.contains(place));
    for place in &ended {
        run.trace.mark(State::Radius(*place), line, false);
    }
    if on {
        run.radius_comp.push((place, f.code.clone(), at));
        run.trace
            .makes(State::Radius(place), line, Cause::new(at, &f.code));
    }
}

/// The codes and the frames of the block that a condition `code:` or `frame:` of `conflicts` names.
fn note_opened(run: &mut Run, block: &Block) {
    if run.places.is_empty() {
        return;
    }
    let mut frames = false;
    for w in &block.written {
        let Some(entry) = w.entry else {
            continue;
        };
        let key = format!("code:{}", upper(&code_of(Some(entry), &w.code)));
        if run.places.contains(&key) {
            let code = code_of(Some(entry), &w.code);
            run.trace.opens(key, Cause::new(w.line, &code));
        }
        let group = entry.get("group").as_str().unwrap_or("");
        frames = frames || run.places.contains(&format!("frame:{group}"));
    }
    if !frames {
        return;
    }
    for frame in run.interp.open_frames() {
        let entry = run.interp.entry(&frame.code);
        let group = entry.and_then(|entry| entry.get("group").as_str());
        let key = format!("frame:{}", group.unwrap_or(""));
        if frame.line >= block.line && run.places.contains(&key) {
            run.trace.opens(key, Cause::new(frame.line, &frame.code));
        }
    }
}

/// The frames the block opens although the same code has opened one before. The modal state keeps
/// a code once, so behind the block the first one is not there any more.
fn note_again(run: &mut Run, block: &Block) {
    run.again.clear();
    let from = *run.frames_from.get_or_insert(block.line);
    for w in &block.written {
        let Some(entry) = w.entry else {
            continue;
        };
        let code = code_of(Some(entry), &w.code);
        let goes_on = continues_frame(run, block, entry, &code);
        let frames = run.interp.open_frames();
        if goes_on || !frames.iter().any(|f| f.code == code && f.line == w.line) {
            continue;
        }
        // `G69 G68.2`: the first one ends in this block.
        let group = entry.get("group");
        let closes = |e: &Json| e.get("frame").as_str() == Some("close") && e.get("group") == group;
        if block.entries().into_iter().any(closes) {
            continue;
        }
        let mut before = block.frames_before.iter();
        let before = before.find(|(open, line)| *open == code && *line >= from);
        run.again.extend(before.cloned());
    }
}

/// Whether the block goes on with the frame that the blocks above it began (`frameParts`). The
/// same number a second time begins another one.
fn continues_frame(run: &mut Run, block: &Block, entry: &Json, code: &str) -> bool {
    let Some(parts) = run.interp.entries.of(entry).frame_parts else {
        return false;
    };
    let number_of = |address: &str| {
        let mut words = block.tokens.iter().filter(|t| t.kind == Kind::Word);
        let word = words.find(|t| upper(address_of(t)) == address)?;
        whole_number(word)
    };
    let said = number_of(parts.word);
    let said = said.filter(|said| parts.values.iter().any(|v| v.as_str() == Some(said)));
    let Some(said) = said else {
        run.frame_parts = None;
        return false;
    };
    let number = number_of(parts.number).unwrap_or_else(|| "0".to_string());
    if let Some((open, value, numbers)) = &mut run.frame_parts {
        if open == code && *value == said && !numbers.contains(&number) {
            numbers.push(number);
            return true;
        }
    }
    run.frame_parts = Some((code.to_string(), said, vec![number]));
    false
}

/// The work offset the block selects, for `offsetInUse`. A program that is called may select
/// another.
fn note_offset(run: &mut Run, block: &Block) {
    for w in &block.written {
        let (Some(entry), Some(f)) = (w.entry, &w.facts) else {
            continue;
        };
        if run.interp.entries.of(entry).call {
            run.offset_in_use = None;
        } else if f.group.as_deref() == Some("offset") {
            let named =
                |t: &&Token| t.kind == Kind::Word && f.params.contains(&upper(address_of(t)));
            run.offset_in_use = match block.tokens.iter().find(named) {
                None => Some((upper(&f.code), None)),
                Some(word) => whole_number(word).map(|n| (upper(&f.code), Some(n))),
            };
        }
    }
}

/// The value of a word that is a whole number without a sign, with no leading zeros.
fn whole_number(word: &Token) -> Option<String> {
    let text = value_text_of(word);
    all_digits(text).then(|| int_text(text))
}

/// `wordConflicts`: a word the control refuses in the state in force, on a code of the block or
/// on the motion in force (`X40. ,C2.` after a `G1`).
fn refused_words(run: &mut Run, block: &Block, moves: bool) {
    let mut judged: Vec<(Rc<Facts>, i64)> = Vec::new();
    for w in &block.written {
        judged.extend(w.facts.iter().map(|f| (f.clone(), w.line)));
    }
    let writes_motion = judged
        .iter()
        .any(|(f, _)| f.modal && f.group.as_deref() == Some("motion"));
    let written = judged.len();
    if moves && !writes_motion && run.interp.active_cycle().is_none() {
        let code = run.motion_code.clone().unwrap_or_default();
        let entry = run.interp.entry(&code);
        judged.extend(run.facts_of(entry).map(|f| (f, block.line)));
    }
    for (i, (f, line)) in judged.iter().enumerate() {
        // `G100 T2 L3 G2 …`: the word belongs to the other code.
        let elsewhere = |address: &str| {
            let others = judged[..written].iter().enumerate();
            others
                .filter(|(k, _)| *k != i)
                .any(|(_, (other, _))| other.params.contains(address))
        };
        let refused: Option<(String, Option<Rests>)> = f.word_conflicts.iter().find_map(|row| {
            let word = block.tokens.iter().find(|t| {
                let address = upper(address_of(t));
                t.kind == Kind::Word
                    && !value_text_of(t).is_empty()
                    && row.words.contains(&address)
                    && !elsewhere(&address)
                    && (row.values.is_empty()
                        || whole_number(t).is_some_and(|n| row.values.contains(&n)))
            })?;
            let offset = match &row.offset_in_use {
                None => String::new(),
                Some(named) => written_offset(run, block, named)?,
            };
            let (mut reason, rests) = conflict_in_force(run, &f.code, *line, &row.conflicts)?;
            // `G27` under a length offset (B-64694EN p.145): no refusal, another place is checked.
            if let Some(state) = reason
                .strip_prefix(REFUSED_WHILE)
                .filter(|_| f.ends_elsewhere)
            {
                reason = format!(
                    "{}, and the control adds it to this position, so it goes to another place",
                    state
                );
            }
            let message = format!("{} {}: {}{}", f.code, shown(&word.text), reason, offset);
            Some((message, rests))
        });
        if let Some((message, rests)) = refused {
            run.add_resting(STATE_CONFLICTS, *line, "warning", message, rests);
        }
    }
}

/// The words that say that the block writes the work offset in use; `None` when it writes
/// another one, or where that is not known.
fn written_offset(run: &Run, block: &Block, named: &OffsetInUse) -> Option<String> {
    let (code, number) = run.offset_in_use.as_ref()?;
    let mut words = block.tokens.iter().filter(|t| t.kind == Kind::Word);
    let word = words.find(|t| upper(address_of(t)) == named.word)?;
    let written = whole_number(word)?;
    let same = if named.codes.is_empty() {
        number.as_ref() == Some(&written)
    } else {
        let place = written.parse::<usize>().ok()?.checked_sub(1)?;
        number.is_none() && named.codes.get(place) == Some(code)
    };
    same.then(|| format!("; {} is the work offset in use", shown(&word.text)))
}

/// What one condition of `conflicts` says: whether it holds, the words that say so, and what it
/// rests on.
type Condition = (bool, Option<String>, Option<Rests>);

/// Whether one condition of `conflicts` of the code `own` on line `at` holds after the block.
/// `None` where nothing can be said.
fn condition(run: &Run, own: &str, at: i64, name: &str) -> Option<Condition> {
    let interp = &run.interp;
    const NOT: Option<Condition> = Some((false, None, None));
    let on =
        |text: String, rests: Rests| -> Option<Condition> { Some((true, Some(text), Some(rests))) };
    let named = check_ways::code_and_line;
    let opened = |key: &str, code: &str, line: i64, says: fn(&Cause) -> String| {
        let cause = Cause::new(line, code);
        let rests = (line > 0).then(|| Rests::on_open(key, &cause, says));
        Some((true, Some(says(&cause)), rests))
    };
    let in_force = |cause: &Cause| match cause.line {
        0 => format!("{} is in force", cause.name),
        line => format!("{} (line {line}) is in force", cause.name),
    };
    match name {
        "tcp" => match interp.tcp() {
            None => NOT,
            Some(tcp) => on(
                format!(
                    "tool centre point control is on ({}, line {})",
                    tcp.code, tcp.line
                ),
                Rests::on(State::Tcp, &Cause::new(tcp.line, &tcp.code), named),
            ),
        },
        "radiusComp" => match run.radius_comp.last() {
            None => NOT,
            Some((place, code, line)) => on(
                format!("radius compensation is on ({}, line {})", code, line),
                Rests::on(State::Radius(*place), &Cause::new(*line, code), named),
            ),
        },
        "lengthComp" => match &run.length_comp {
            None => NOT,
            // D6-3: an offset in force that is tool centre point control is judged by `tcp`.
            Some((code, _))
                if interp
                    .entry(code)
                    .is_some_and(|e| interp.entries.of(e).sets.text("tcp") == Some("on")) =>
            {
                NOT
            }
            Some((code, line)) => {
                // `G68.2`, not a check of the reference point (`G27`) or a grinding cycle.
                let plane = interp
                    .entry(own)
                    .is_some_and(|e| e.get("group").as_str() == Some("frame"));
                let unless = if plane {
                    ", unless your control allows a tilted plane under tool length compensation"
                } else {
                    ""
                };
                on(
                    format!(
                        "a tool length offset is on ({}, line {}){}",
                        code, line, unless
                    ),
                    Rests::on(State::Length, &Cause::new(*line, code), named),
                )
            }
        },
        "cycle" => {
            if let Some(cycle) = interp.active_cycle_at().filter(|cycle| cycle.code != own) {
                let text = format!("the cycle {} is in force", cycle.code);
                let cause = Cause::new(cycle.line, &cycle.code);
                let says = |cause: &Cause| format!("the cycle {} is", cause.name);
                return on(text, Rests::on(State::Cycle, &cause, says));
            }
            match &run.mcall {
                Some((code, line)) => {
                    let text = format!("the modal call of {} is in force", code);
                    let says = |cause: &Cause| format!("modal call of {} is", cause.name);
                    on(
                        text,
                        Rests::on(State::ModalCall, &Cause::new(*line, code), says),
                    )
                }
                None => NOT,
            }
        }
        "surfaceSpeed" => match interp.speed_unit() {
            "unknown" => None,
            unit => Some((unit == "surface", None, None)),
        },
        "feedNotPerMinute" => match interp.feed_unit() {
            "unknown" => None,
            unit => Some((
                unit != "per-minute",
                Some(format!(
                    "the feed is {}, not per minute",
                    unit.replace('-', " ")
                )),
                None,
            )),
        },
        _ => {
            if let Some(raw) = name.strip_prefix("code:") {
                let wanted = upper(&code_of(interp.entry(raw), raw));
                let key = format!("code:{wanted}");
                for frame in interp.open_frames().iter().rev() {
                    if frame.code == own && frame.line == at {
                        continue;
                    }
                    if upper(&code_of(interp.entry(&frame.code), &frame.code)) == wanted {
                        return opened(&key, &frame.code, frame.line, in_force);
                    }
                }
                for (_, value) in interp.groups() {
                    let code = &value.code;
                    if *code != own && upper(&code_of(interp.entry(code), code)) == wanted {
                        return opened(&key, code, value.line.max(0), in_force);
                    }
                }
                return NOT;
            }
            if let Some(group) = name.strip_prefix("frame:") {
                // `G17 G68 X0 Y0 R30.` names the plane of the rotation it opens (Brother C p. 68).
                let plane = interp
                    .entry(own)
                    .is_some_and(|e| interp.entries.of(e).sets.has("plane"));
                let of_group = |code: &str| {
                    let entry = interp.entry(code);
                    entry.is_some_and(|e| e.get("group").as_str() == Some(group))
                };
                let open = |cause: &Cause| {
                    format!("the frame of {} (line {}) is open", cause.name, cause.line)
                };
                for frame in interp.open_frames().iter().rev() {
                    if frame.line == at && (plane || frame.code == own) {
                        continue;
                    }
                    if of_group(&frame.code) {
                        return opened(name, &frame.code, frame.line, open);
                    }
                }
                let mut again = run.again.iter();
                return match again.find(|(code, _)| code == own && of_group(code)) {
                    Some((code, line)) => opened(name, code, *line, open),
                    None => NOT,
                };
            }
            None
        }
    }
}

// -- rigid tapping ---------------------------------------------------------------

/// The tapping call (`M29`) before its cycle: no speed word and no move between the two,
/// and never inside a running tapping cycle.
fn rigid_tapping(
    run: &mut Run,
    block: &Block,
    busy: &[&Written],
    words: &[usize],
    moves: bool,
    emit: bool,
    tool_called: bool,
) {
    let tap_call = busy
        .iter()
        .map(|w| facts(w))
        .find(|f| f.tap_call)
        .map(|f| f.code.clone());
    let starts_cycle = busy.iter().any(|w| facts(w).tap_cycle);
    if let Some(tap_call) = tap_call {
        if let Some(before) = block.cycle_before.as_deref() {
            if run.tap_cycles.contains(&upper(before)) && !starts_cycle {
                if emit {
                    run.add(
                        RIGID_TAPPING,
                        block.line,
                        "error",
                        format!(
                            "{}: written while the tapping cycle {} is in force",
                            shown(&block.text()),
                            before
                        ),
                    );
                }
                run.tap_pending = None;
                return;
            }
        }
        run.tap_pending = if starts_cycle {
            None
        } else {
            Some((tap_call, block.line, None))
        };
        return;
    }
    let (code, line, found) = match run.tap_pending.clone() {
        Some(pending) => pending,
        None => return,
    };
    if starts_cycle {
        if let Some((what_line, what, text)) = found {
            if emit {
                run.add(
                    RIGID_TAPPING,
                    what_line,
                    "error",
                    format!(
                        "{}: {} between {} (line {}) and the tapping cycle",
                        text, what, code, line
                    ),
                );
            }
        }
        run.tap_pending = None;
        return;
    }
    if tool_called {
        run.tap_pending = None;
        return;
    }
    if found.is_none() && emit {
        let speed = words.iter().any(|i| writes_speed(run, &block.tokens[*i]));
        if speed || moves {
            let what = if speed { "a spindle speed" } else { "a move" };
            run.tap_pending = Some((code, line, Some((block.line, what, shown(&block.text())))));
        }
    }
}

// -- numbers ---------------------------------------------------------------------

fn unit_text(number_class: &str, units: &str) -> &'static str {
    let inch = units == "inch";
    match number_class {
        "length" if inch => "in",
        "length" => "mm",
        "angle" => "\u{b0}",
        "feedPerMin" if inch => "in/min",
        "feedPerMin" => "mm/min",
        "feedPerRev" if inch => "in/rev",
        "feedPerRev" => "mm/rev",
        "dwell" => "s",
        _ => "",
    }
}

fn value_text(value: Option<&str>, number_class: &str, units: &str) -> String {
    let value = match value {
        Some(value) => value,
        None => return "no value".to_string(),
    };
    match unit_text(number_class, units) {
        "\u{b0}" => format!("{}\u{b0}", value),
        "" => value.to_string(),
        unit => format!("{} {}", value, unit),
    }
}

fn short_label(reading: &Reading) -> &str {
    let label = if reading.label.is_empty() {
        &reading.preset
    } else {
        &reading.label
    };
    py_strip(label.split(':').next().unwrap_or(""))
}

/// `machineReading` and `wordDigits`: what each written number is worth on this machine.
fn read_numbers<'a>(run: &mut Run<'a>, block: &Block<'a>, words: &[usize]) {
    let units = run.units.clone();
    let mut shared: Option<BlockReading<'a>> = None;
    let chosen = run.machine.get("source").get("numberInput").as_str() == Some("machine");
    let mut reading = run.on(MACHINE_READING) && (run.every_number.is_none() || !run.unit_system);
    let max_digits = run.max_digits.filter(|_| run.on(WORD_DIGITS));
    for i in words {
        let t = &block.tokens[*i];
        let line = block.token_lines[*i];
        let literal = match &t.value {
            Some(literal) if !address_of(t).is_empty() && !t.text.contains('=') => literal,
            _ => continue,
        };
        // Cheap tests first: a number with a point is read alike on every increment
        // machine, and a short number cannot have too many digits.
        let want_reading = reading && (!literal.has_point || run.unit_system);
        let want_digits = max_digits.is_some_and(|limit| {
            literal.int_part.trim_start_matches('0').chars().count() as i64 + 4 > limit
        });
        if !want_reading && !want_digits {
            continue;
        }
        let (entries, in_force, lent, cycle_block) = shared.get_or_insert_with(|| {
            let entries = block.entries();
            let cycle = run.interp.active_cycle().filter(|cycle| !cycle.is_empty());
            let in_force: Vec<&'a Json> = cycle
                .and_then(|cycle| run.interp.entry(cycle))
                .into_iter()
                .collect();
            // T120 / FB-2: under Fanuc `G43.5` (`G41.6`, `G42.6`) I, J and K are the tool
            // direction, a count, read alike on every machine.
            let mut groups = Obj::new();
            for (group, value) in run.interp.groups() {
                let mut held = Obj::new();
                held.insert("code", Json::from(value.code.as_str()));
                groups.insert(group.as_str(), Json::Obj(held));
            }
            let interp = &run.interp;
            let lent = machine::arc_centre_modes(
                &Json::Obj(groups),
                |code| interp.entry(code),
                run.profile,
                &entries,
            );
            (entries, in_force, lent, block.cycle_block())
        });
        let (entries, in_force, lent, cycle_block) = (
            entries.clone(),
            in_force.clone(),
            lent.clone(),
            *cycle_block,
        );
        let class = class_of(run, address_of(t), &entries, &in_force, &lent, cycle_block);
        if want_digits {
            check_digits(run, line, t, literal, class.as_deref(), &units, chosen);
        }
        let class = match class {
            Some(class) if want_reading && is_dimension(Some(&class)) => class,
            // The steps of a feed without a point are a choice of the machine: without one gEdit
            // assumes none of them and lists no reading.
            Some(class) if want_reading && chosen && is_feed(&class) => class,
            _ => continue,
        };
        if class == "feedPerMin" {
            // A thread lead is no feed per minute, whatever the feed mode in force says.
            let codes = &run.interp.entries;
            if entries
                .iter()
                .chain(&in_force)
                .any(|e| codes.of(e).pitch_feed)
            {
                continue;
            }
        }
        if chosen {
            if literal.has_point {
                continue;
            }
            let value = machine::value_of(literal, Some(&class), &run.machine, &units);
            let other = lex::parse_number(&format!("{}.", literal.raw)).and_then(|pointed| {
                machine::value_of(&pointed, Some(&class), &run.machine, &units)
            });
            if let (Some(value), Some(other)) = (value, other) {
                if value != other {
                    let name = run.machine.get("name");
                    let name = if name.truthy() {
                        py_str(name)
                    } else {
                        String::new()
                    };
                    run.add(
                        MACHINE_READING,
                        line,
                        "info",
                        format!(
                            "{}: {} on machine '{}'; {}. would be {}",
                            t.text,
                            value_text(Some(&value), &class, &units),
                            name,
                            t.text,
                            value_text(Some(&other), &class, &units)
                        ),
                    );
                }
            }
            continue;
        }
        let found = reading_of(run, literal, &class);
        if found.0.is_some() || found.1.is_empty() {
            continue;
        }
        if run.reading_rows.len() >= MAX_ROWS && !run.unit_system {
            // The list would be cut at the end anyway (`cap_rows`); do not build its text.
            run.readings_dropped += 1;
            continue;
        }
        let parts: Vec<String> = found
            .1
            .iter()
            .enumerate()
            .map(|(i, item)| {
                format!(
                    "{} by '{}'{}",
                    value_text(item.value.as_deref(), &class, &units),
                    short_label(item),
                    if i == 0 { " (the assumed default)" } else { "" }
                )
            })
            .collect();
        let text = format!("{}: read as {}; choose a machine", t.text, listing(&parts));
        if run.unit_system {
            if run.every_number.is_none() {
                run.every_number = Some((
                    line,
                    format!(
                        "the unit system decides every value, written with a point or without: {}",
                        text
                    ),
                ));
            }
            reading = false;
            continue;
        }
        run.reading_rows.push((line, text));
    }
}

/// `wordDigits`: a word with more digits than the control stores (`syntax.maxWordDigits`).
fn check_digits(
    run: &mut Run,
    line: i64,
    t: &Token,
    literal: &NumericLiteral,
    class: Option<&str>,
    units: &str,
    chosen: bool,
) {
    let limit = match run.max_digits {
        Some(limit) => limit,
        None => return,
    };
    let class = match class {
        Some(class) if class != "count" && class != "increment" => class,
        _ => {
            let count = digits_of(&literal.raw) as i64;
            if count > limit {
                run.add(
                    WORD_DIGITS,
                    line,
                    "error",
                    format!(
                        "{}: {} digits; the control takes at most {}",
                        t.text, count, limit
                    ),
                );
            }
            return;
        }
    };
    let own = run.machine.get("params").get("numberInput");
    // T083: a preset marked `digitCheck: false` (Fanuc IS-A) is left out.
    let mut inputs: Vec<&Json> = Vec::new();
    if !chosen {
        inputs = run
            .presets
            .iter()
            .filter(|preset| !preset.get("digitCheck").is_false())
            .map(|preset| preset.get("value"))
            .collect();
    }
    if inputs.is_empty() {
        inputs.push(own);
    }
    let mut least: Option<i64> = None;
    for number_input in inputs {
        let count = match increments_of(literal, class, number_input, units) {
            Some(count) => count as i64,
            None => return,
        };
        least = Some(least.map_or(count, |least| least.min(count)));
    }
    if let Some(least) = least.filter(|least| *least > limit) {
        run.add(
            WORD_DIGITS,
            line,
            "error",
            format!(
                "{}: {} digits once it is converted to increments; the control takes at most {}",
                t.text, least, limit
            ),
        );
    }
}

/// How many digits a word has once the control has converted it to increments, with the
/// number input `number_input`. `None` when the step of its class is no power of ten.
fn increments_of(
    literal: &NumericLiteral,
    class: &str,
    number_input: &Json,
    units: &str,
) -> Option<usize> {
    let entry = number_input.get("classes").get(class);
    let mode = either(entry.get("mode"), number_input.get("mode"));
    if mode.as_str() == Some("scale") || (mode.as_str() == Some("increment") && !literal.has_point)
    {
        return Some(digits_of(&literal.raw));
    }
    let step = if class == "angle" {
        either(
            entry.get("increment"),
            either(
                number_input.get("incrementDeg"),
                number_input.get("incrementMm"),
            ),
        )
    } else if class == "dwell" {
        either(
            entry.get("increment"),
            either(
                number_input.get("incrementSec"),
                number_input.get("incrementMm"),
            ),
        )
    } else if units == "inch" {
        either(
            entry.get("incrementInch"),
            number_input.get("incrementInch"),
        )
    } else {
        either(entry.get("increment"), number_input.get("incrementMm"))
    };
    let step = match step.as_str() {
        Some(step) => py_strip(step),
        None => return Some(digits_of(&literal.raw)),
    };
    // `^0*(?:\.(0*)1|1)$`: one, or a one behind the point and its zeros.
    let rest = step.trim_start_matches('0');
    let decimals = if rest == "1" {
        0
    } else {
        let zeros = rest.strip_prefix('.')?.strip_suffix('1')?;
        if !zeros.bytes().all(|b| b == b'0') {
            return None;
        }
        zeros.len() + 1
    };
    let mut frac: String = literal
        .frac_part
        .as_deref()
        .unwrap_or("")
        .chars()
        .take(decimals)
        .collect();
    while frac.chars().count() < decimals {
        frac.push('0');
    }
    let all = format!("{}{}", literal.int_part, frac);
    Some(all.trim_start_matches('0').chars().count())
}

// ---------------------------------------------------------------------------
// The program as a whole: the frame, the targets, the jumps, DO and END
// ---------------------------------------------------------------------------

struct Jump {
    line: i64,
    keyword: String,
    target: String,
    number: bool,
    /// The reference as written.
    written: String,
    /// D7.7: the block may stand in another part of the file (`program: "file"`).
    in_file: bool,
    /// D7.7: one of the values in a bracket (`#RPT [N30,N60]`).
    bracketed: bool,
}

/// One program of the document, from a start marker (or the top) to the next one.
#[derive(Default)]
struct Program {
    line: i64,
    start_text: Option<String>,
    /// The name the start line gives the program (the start pattern's `name` group).
    name: Option<String>,
    code_lines: usize,
    any_end: bool,
    /// The last code line is a jump that cannot fall through (`UNCONDITIONAL_JUMPS`).
    ends_in_jump: bool,
    hard_end: Option<(i64, String)>,
    after_end_reported: bool,
    /// The first code line after the end: (line, text, its block number).
    after_end: Option<(i64, String, Option<String>)>,
    numbers: HashMap<String, Vec<i64>>,
    labels: BTreeMap<String, Vec<i64>>,
    jumps: Vec<Jump>,
    profiles: Vec<(i64, Option<String>, Option<String>, String)>,
    calls: Vec<i64>,
    /// The last code line runs something that is not read and may end the program ([`Unseen`]).
    may_end: bool,
    dos: Vec<(String, i64)>,
    /// D7.7: every block number written with the mark of a jump target (`N90:`).
    marked: HashMap<String, Vec<i64>>,
    /// D7.7: the open structures (`FLOW_PAIRS`), and the line of each.
    flow: Vec<(&'static str, i64)>,
    /// The labels of a TNC program.
    tnc: TncLabels,
}

/// A block that is one unconditional jump (`GOTOB START`): the jump keyword is the first
/// keyword of the block and the block is not skipped (`/`).
fn ends_in_jump(tokens: &[Token]) -> bool {
    for t in tokens {
        match t.kind {
            Kind::Skip => return false,
            Kind::Keyword => return UNCONDITIONAL_JUMPS.contains(&upper(name_of(t)).as_str()),
            _ => {}
        }
    }
    false
}

/// A token that is part of a program's code: not a comment, a block number, a marker or a
/// run of control characters (the NUL leader of a punched tape).
fn is_code(token: &Token) -> bool {
    if matches!(
        token.kind,
        Kind::Comment
            | Kind::Continuation
            | Kind::BlockNumber
            | Kind::Skip
            | Kind::ProgramMarker
            | Kind::Whitespace
    ) {
        return false;
    }
    token
        .text
        .chars()
        .any(|c| py_isprintable(c) && !py_isspace(c))
}

/// What a TNC program lacks that ends with `M2` or `M30` only.
fn last_block_missing(run: &Run, start: &str, line: i64) -> String {
    let last_block = if run.end_pgm {
        "END PGM with its name"
    } else {
        "the block that repeats its name"
    };
    format!(
        "the last block of the program {} (line {}) is missing: {}",
        shown(start),
        line,
        last_block
    )
}

/// The checks that need the whole program: `programFrame`, `profileTargets`,
/// `callInProfile`, `jumpTargets`, `doEnd` and `modalCallOpen` at the end codes.
struct Document<'l> {
    /// The lines that are checked, from `Run::first`.
    lines: &'l [String],
    whole: bool,
    programs: Vec<Program>,
    tape: Vec<i64>,
    tape_closed: Option<i64>,
    after_tape_reported: bool,
    /// The last code line ends the program or a subprogram.
    ended: bool,
    first_code: Option<i64>,
    /// The last line of the document that holds any text (where an end check reports).
    last_text: Option<i64>,
    /// The first line of the document that holds any text.
    first_text: Option<String>,
}

impl<'l> Document<'l> {
    fn new(run: &Run, lines: &'l [String]) -> Document<'l> {
        Document {
            lines,
            whole: !run.selection,
            programs: vec![Program {
                line: run.first,
                ..Program::default()
            }],
            tape: Vec::new(),
            tape_closed: None,
            after_tape_reported: false,
            ended: false,
            first_code: None,
            last_text: None,
            first_text: None,
        }
    }

    /// Behind the line at `index` stands code, before another first or last block and the end of
    /// the file.
    fn code_follows(&self, index: i64) -> bool {
        let rest = self.lines.iter().skip(index as usize + 1);
        // A comment, a structure line (`* - …`), a bare number and a control character at the end of
        // the file are no code.
        rest.map(|text| {
            let text = py_strip(text);
            let numbered = text.strip_prefix(['N', 'n']).unwrap_or(text);
            let block = numbered.trim_start_matches(|c: char| c.is_ascii_digit());
            block.trim_start_matches(|c: char| c.is_whitespace() || c.is_control())
        })
        .find(|block| !block.is_empty() && !block.starts_with([';', '*']))
        .is_some_and(|block| !block.starts_with('%'))
    }

    fn current(&mut self) -> &mut Program {
        self.programs.last_mut().expect("a document has a program")
    }

    fn line(
        &mut self,
        run: &mut Run,
        number: i64,
        text: &str,
        masked: &[char],
        tokens: &[Token],
        place: Place,
    ) {
        if number < run.first {
            // Above a selection: only a new program and an end matter, for the state they
            // reset.
            if run.program_start.iter().any(|r| r.search(masked).is_some()) {
                self.ended = false;
                run.reset_program();
            } else if tokens.iter().any(is_code) {
                self.follow_end(run, masked, tokens, true);
            }
            return;
        }
        let stripped = py_strip(text);
        if !stripped.is_empty() {
            self.last_text = Some(number);
            if self.first_text.is_none() {
                self.first_text = Some(stripped.to_string());
            }
        }
        let has_code = tokens.iter().any(is_code);
        self.read_flow(run, number, tokens);
        let tape = run.tape_marker
            && tokens.len() == 1
            && tokens[0].kind == Kind::ProgramMarker
            && py_strip(&tokens[0].text) == "%";
        if tape {
            self.on_tape(run, number);
            return;
        }
        // Where the end names the program too, its name is read off the line as written: the
        // mask writes `_` for the letters of a name (`%PART`), and keeps the length of the line.
        let written: Vec<char> = if run.end_record {
            text.chars()
                .zip(masked)
                .map(|(raw, mask)| if *mask == '_' { raw } else { *mask })
                .collect()
        } else {
            masked.to_vec()
        };
        let names = written.as_slice();
        let start = run.program_start.iter().find_map(|regex| {
            regex
                .search(masked)
                .map(|found| named_group(regex, names, &found, "name"))
        });
        if has_code && self.whole && !self.after_tape_reported {
            if let Some(closed) = self.tape_closed {
                run.add(
                    PROGRAM_FRAME,
                    number,
                    "error",
                    format!(
                        "{}: after the closing % on line {}; the control never reads it",
                        shown(stripped),
                        closed
                    ),
                );
                self.after_tape_reported = true;
            }
        }
        // The last block of a DIN/ISO program without its number reads like a start. With code of
        // the program behind it, it is one: a program pasted twice.
        let start = start.filter(|name| {
            let runs_on = self.code_follows(number - run.first);
            let program = self.current();
            let same = |a: &Option<String>| a.as_deref().map(upper) == name.as_deref().map(upper);
            !(run.end_record
                && !run.end_pgm
                && !runs_on
                && program.start_text.is_some()
                && program.code_lines > 0
                && program.hard_end.is_none()
                && same(&program.name))
        });
        let started = start.is_some();
        if let Some(name) = start {
            self.on_start(run, number, stripped, name);
        } else if has_code {
            self.on_code(run, number, text, masked, names, tokens);
        }
        let has_labels = run.has_labels;
        let program = self.current();
        for (i, t) in tokens.iter().enumerate() {
            if t.kind == Kind::BlockNumber && all_digits(value_text_of(t)) {
                // In a data entry the number is data (a parameter number) and no jump target.
                if place.inside() {
                    continue;
                }
                if t.mark.is_some() {
                    program
                        .marked
                        .entry(int_text(value_text_of(t)))
                        .or_default()
                        .push(number);
                }
                program
                    .numbers
                    .entry(int_text(value_text_of(t)))
                    .or_default()
                    .push(number);
            } else if t.kind == Kind::Label && !address_of(t).is_empty() && defines_label(tokens, i)
            {
                program
                    .labels
                    .entry(upper(address_of(t)))
                    .or_default()
                    .push(number);
            }
        }
        if run.call_patterns.iter().any(|r| r.search(masked).is_some()) {
            program.calls.push(number);
        }
        self.read_references(run, number, masked, tokens, has_labels);
        self.read_do_end(run, number, tokens);
        self.read_tnc_labels(run, number, text, tokens);
        if has_code && !started && self.first_code.is_none() {
            self.first_code = Some(number);
        }
    }

    // -- the frame -------------------------------------------------------------

    fn on_tape(&mut self, run: &mut Run, number: i64) {
        self.tape.push(number);
        if self.tape.len() == 1 && self.first_code.is_none() {
            return;
        }
        let whole = self.whole;
        let closed = self.tape_closed.is_some();
        let program = self.current();
        if !closed && program.code_lines > 0 && !program.any_end && whole {
            let named = match &program.start_text {
                Some(start) if !start.is_empty() => {
                    format!(" {} (line {})", shown(start), program.line)
                }
                _ => String::new(),
            };
            run.add(
                PROGRAM_FRAME,
                number,
                "error",
                format!(
                    "%: the tape ends here, and the program{} has no end code",
                    named
                ),
            );
        }
        if self.tape_closed.is_none() {
            self.tape_closed = Some(number);
        }
    }

    /// Forgets the state behind an end that always ends: no `/` and no condition before it.
    fn follow_end(&mut self, run: &mut Run, masked: &[char], tokens: &[Token], after_code: bool) {
        if std::mem::take(&mut self.ended) {
            run.after_end();
        }
        run.main_program |= run.program_end.iter().any(|r| r.search(masked).is_some());
        let conditional = tokens.iter().any(|t| match t.kind {
            Kind::Skip => true,
            Kind::Keyword => ["IF", "ELSE", "$IF"].contains(&upper(name_of(t)).as_str()),
            _ => false,
        });
        let conditional = conditional || !self.current().flow.is_empty();
        let soft = run.end_patterns.iter().any(|r| r.search(masked).is_some());
        self.ended = !conditional && (soft || run.find_end(masked, after_code).is_some());
    }

    fn on_start(&mut self, run: &mut Run, number: i64, text: &str, name: Option<String>) {
        self.ended = false;
        let whole = self.whole;
        let program = self.current();
        if program.code_lines > 0 && !program.any_end && !program.may_end && whole {
            let named = match &program.start_text {
                Some(start) if !start.is_empty() => {
                    format!(" ({}, line {})", shown(start), program.line)
                }
                _ => String::new(),
            };
            run.add(
                PROGRAM_FRAME,
                number,
                "error",
                format!(
                    "{}: a new program starts, and the one before it{} has no end code",
                    shown(text),
                    named
                ),
            );
        } else if program.any_end && run.end_record && program.hard_end.is_none() && whole {
            // `M30`, the subprograms, and then the next program, also the same one pasted again:
            // a last block of a DIN/ISO program without its number does not come here (`line`).
            if let Some(start) = program.start_text.clone() {
                let line = program.line;
                run.add(
                    PROGRAM_FRAME,
                    number,
                    "warning",
                    format!(
                        "{}: a new program starts, and {}",
                        shown(text),
                        last_block_missing(run, &start, line)
                    ),
                );
            }
        }
        self.close(run);
        self.programs.push(Program {
            line: number,
            start_text: Some(text.to_string()),
            name,
            ..Program::default()
        });
        run.reset_program();
    }

    fn on_code(
        &mut self,
        run: &mut Run,
        number: i64,
        text: &str,
        masked: &[char],
        names: &[char],
        tokens: &[Token],
    ) {
        let after_code = self.current().code_lines > 0;
        self.follow_end(run, masked, tokens, after_code);
        let starts_part = run
            .part_start
            .as_ref()
            .is_some_and(|start| start.search(masked).is_some());
        run.in_part = run.in_part || starts_part;
        let whole = self.whole;
        let program = self.current();
        let hard = run.find_end(masked, after_code);
        let soft = hard.is_none() && run.end_patterns.iter().any(|r| r.search(masked).is_some());
        let conditional = hard.as_ref().is_some_and(|hard| {
            // D7.7: an end inside `$IF` … `$ENDIF` does not always end.
            !program.flow.is_empty()
                || tokens.iter().any(|t| t.kind == Kind::Skip)
                || tokens.iter().any(|t| {
                    t.kind == Kind::Keyword
                        && t.start < hard.start()
                        && !(t.start <= hard.start() && hard.start() < t.end)
                })
        });
        let stripped = py_strip(text);
        if program.hard_end.is_some() && program.after_end.is_none() && starts_part {
            // The part of the other turret starts here and has an end of its own. A block before
            // it that never runs keeps its finding.
            program.hard_end = None;
            program.after_end_reported = false;
        }
        if let Some((end_line, _)) = program
            .hard_end
            .clone()
            .filter(|_| whole && !program.after_end_reported)
            .filter(|_| !(run.calls_after_end && only_calls(run, tokens)))
        {
            if tokens.iter().any(|t| t.kind == Kind::Label) {
                // A label after the end is a jump target: what follows it can run.
                program.after_end_reported = true;
            } else if hard.is_some() && !conditional {
                run.add(
                    PROGRAM_FRAME,
                    number,
                    "warning",
                    format!(
                        "{}: the program end is written a second time (line {})",
                        shown(stripped),
                        end_line
                    ),
                );
                program.after_end_reported = true;
            } else {
                // Judged once the program is read: a jump may name this block's number.
                let block_number = tokens
                    .iter()
                    .find(|t| t.kind == Kind::BlockNumber && all_digits(value_text_of(t)))
                    .map(|t| int_text(value_text_of(t)));
                program.after_end = Some((number, shown(stripped), block_number));
                program.after_end_reported = true;
            }
        }
        program.code_lines += 1;
        program.ends_in_jump = ends_in_jump(tokens);
        program.may_end = unseen_at(run, number).is_some_and(|does| does.ends);
        if let (Some(hard), Some(name)) =
            (&hard, program.name.clone().filter(|name| !name.is_empty()))
        {
            if run.end_record && whole {
                // M12.5 decision 9: the closing record names the program as its start does
                // (`END PGM T MM` closes `BEGIN PGM T MM`).
                let after: String = names[hard.end()..].iter().collect();
                if let Some(closing) = py_split(&after).first() {
                    if upper(closing) != upper(&name) {
                        run.add(
                            PROGRAM_FRAME,
                            number,
                            "error",
                            format!(
                                "{}: the end names the program {}, and its start on line {} names it {}",
                                shown(stripped),
                                shown(closing),
                                program.line,
                                shown(&name)
                            ),
                        );
                    }
                }
            }
        }
        match &hard {
            Some(hard) if !conditional => {
                program.any_end = true;
                if program.hard_end.is_none() {
                    let whole_match = match_text(masked, hard);
                    let written = py_strip(&whole_match).to_string();
                    program.hard_end = Some((number, written.clone()));
                    if let Some((code, at)) = run.mcall.clone() {
                        run.add_resting(
                            MODAL_CALL_OPEN,
                            number,
                            "warning",
                            format!(
                                "{}: the modal call of {} (line {}) is still in force at the end of the program",
                                written, code, at
                            ),
                            Some(Rests::on(
                                State::ModalCall,
                                &Cause::new(at, &code),
                                call_and_line,
                            )),
                        );
                    }
                }
            }
            _ => {
                if soft || hard.is_some() {
                    program.any_end = true;
                }
            }
        }
    }

    fn on_end_of_file(&mut self, run: &mut Run) {
        if !self.whole {
            return;
        }
        self.check_end_at_end_of_file(run);
        if let (true, [only], Some(first_code)) =
            (run.tape_marker, self.tape.as_slice(), self.first_code)
        {
            let message = if *only < first_code {
                "%: the tape starts here and has no closing %; a transfer that reads to the closing % needs one"
            } else {
                "%: the tape ends here and has no opening % before the program; a transfer that starts at the first % needs one"
            };
            run.add(PROGRAM_FRAME, *only, "info", message.to_string());
        }
    }

    /// M12.5 decision 9: the file ends inside a program that has no end. Reported once, at
    /// the last line that holds text.
    fn check_end_at_end_of_file(&mut self, run: &mut Run) {
        let last_text = match self.last_text {
            Some(last_text) => last_text,
            None => return,
        };
        let many = self.programs.len() > 1;
        let first_text = self.first_text.clone();
        let program = self.current();
        let start = program.start_text.clone();
        if program.any_end && run.end_record && program.hard_end.is_none() {
            // Behind M2 or M30 stand the subprograms, and then the last block. The control stops
            // with an error where another program calls one without it (TNC 640 DIN/ISO p. 253,
            // Klartext p. 253, TNC 128 p. 169).
            if let Some(start) = start {
                let missing = last_block_missing(run, &start, program.line);
                run.add(
                    PROGRAM_FRAME,
                    last_text,
                    "warning",
                    format!(
                        "the file ends here, and {}; the file may be cut short, and a program that calls this one stops with an error",
                        missing
                    ),
                );
            }
            return;
        }
        if program.code_lines == 0 || program.any_end || program.may_end {
            return;
        }
        if run.end_record {
            if let Some(start) = start {
                run.add(
                    PROGRAM_FRAME,
                    last_text,
                    "error",
                    format!(
                        "the file ends here, and the program {} (line {}) has no end; the file may be cut short",
                        shown(&start),
                        program.line
                    ),
                );
            }
            return;
        }
        if !run.main_needs_end || run.subprogram_file || run.untitled {
            // An untitled document has no file name to say main program or subprogram.
            return;
        }
        if start.as_deref().is_some_and(subprogram_start) || program.ends_in_jump {
            return;
        }
        if !many
            && first_text
                .as_deref()
                .is_some_and(commented_subprogram_header)
        {
            return;
        }
        if many && start.as_deref().is_some_and(archive_data_start) {
            return;
        }
        let named = match &start {
            Some(start) if !start.is_empty() => {
                format!(" {} (line {})", shown(start), program.line)
            }
            _ => String::new(),
        };
        run.add(
            PROGRAM_FRAME,
            last_text,
            "error",
            format!(
                "the file ends here, and the main program{} has no end code; the file may be cut short",
                named
            ),
        );
    }

    /// The labels of a TNC, and the calls, repeats and jumps that name one. A label from a
    /// parameter and the `LBL` of another function (`BLK FORM ROTATION`, cycle 14) is not read.
    fn read_tnc_labels(&mut self, run: &Run, number: i64, text: &str, tokens: &[Token]) {
        let Some(signs) = &run.label_signs else {
            return;
        };
        // Cheap first: most blocks hold neither a label nor a call.
        let names_one = |t: &Token| {
            let address = upper(address_of(t));
            address.ends_with("LBL")
                || address == "P03"
                || address == "L" && t.kind == Kind::Word
                || address == "G" && int_text(value_text_of(t)) == "98"
        };
        if !tokens.iter().any(names_one) {
            return;
        }
        let comment = tokens.iter().find(|t| t.kind == Kind::Comment);
        let mut chars = chars_of(text);
        chars.truncate(comment.map_or(chars.len(), |t| t.start));
        let skipped = tokens.iter().any(|t| t.kind == Kind::Skip);
        let labels = &mut self.current().tnc;
        if let Some(label) = LabelSigns::label(&signs.set, &chars) {
            if label != "0" {
                labels.set.entry(label).or_default().push((number, skipped));
            }
            return;
        }
        if signs.any_set.search(&chars).is_some() {
            labels.unread = true;
            return;
        }
        let mut goes = |regex: &Regex, jump: bool| {
            if let Some(label) = LabelSigns::label(regex, &chars) {
                labels.uses.push(LabelUse {
                    label,
                    line: number,
                    jump,
                    text: shown(py_strip(text)),
                });
            }
        };
        goes(&signs.call, false);
        goes(&signs.jump, true);
    }

    // -- references and jumps -----------------------------------------------

    fn read_references(
        &mut self,
        run: &Run,
        number: i64,
        masked: &[char],
        tokens: &[Token],
        names: bool,
    ) {
        if run.references.is_empty() {
            return;
        }
        // A call of the program by its own number starts at a block of this program.
        let here = self
            .current()
            .name
            .as_deref()
            .filter(|name| all_digits(name))
            .map(int_text);
        let itself = here.is_some() && word_number(tokens, "P") == here;
        let hits: Vec<ReferenceHit> = run
            .references
            .iter()
            .zip(&run.in_brackets)
            .map(|((trigger, addresses, target), bracketed)| {
                let local = matches!(target, Target::Own | Target::File)
                    || (*target == Target::Called && itself);
                ReferenceHit {
                    found: trigger.search(masked),
                    addresses,
                    local,
                    bracketed: *bracketed,
                    in_file: *target == Target::File,
                }
            })
            .collect();
        let elsewhere: HashSet<&String> = hits
            .iter()
            .filter(|hit| hit.found.is_some() && !hit.local)
            .flat_map(|hit| hit.addresses.iter())
            .collect();
        let program = self.current();
        for hit in &hits {
            let addresses = hit.addresses;
            let found = match &hit.found {
                Some(found) if hit.local && !addresses.iter().any(|a| elsewhere.contains(a)) => {
                    found
                }
                _ => continue,
            };
            let whole = match_text(masked, found);
            if addresses.iter().any(|a| a == "P") && addresses.iter().any(|a| a == "Q") {
                program.profiles.push((
                    number,
                    word_number(tokens, "P"),
                    word_number(tokens, "Q"),
                    py_strip(&whole).to_string(),
                ));
                continue;
            }
            let keyword = py_split(&whole)
                .last()
                .map(|word| upper(word))
                .unwrap_or_default();
            if hit.bracketed {
                for (target, is_number) in bracket_targets(tokens, found.end()) {
                    program.jumps.push(Jump {
                        line: number,
                        keyword: keyword.clone(),
                        written: format!(
                            "{} {}{}",
                            keyword,
                            if is_number { "N" } else { "" },
                            target
                        ),
                        target,
                        number: is_number,
                        in_file: hit.in_file,
                        bracketed: true,
                    });
                }
                continue;
            }
            for address in addresses.iter() {
                let (target, is_number, as_written) =
                    match jump_target(tokens, address, found.end(), names, run.bracket_labels) {
                        Some(target) => target,
                        None => continue,
                    };
                let written = if address == "N"
                    || (*address != keyword && !upper(&as_written).starts_with(&keyword))
                {
                    format!("{} {}", keyword, as_written)
                } else {
                    as_written
                };
                if !program
                    .jumps
                    .iter()
                    .any(|j| j.line == number && j.target == target)
                {
                    program.jumps.push(Jump {
                        line: number,
                        keyword: keyword.clone(),
                        target,
                        number: is_number,
                        written,
                        in_file: hit.in_file,
                        bracketed: false,
                    });
                }
            }
        }
    }

    fn read_do_end(&mut self, run: &mut Run, number: i64, tokens: &[Token]) {
        if !run.on(DO_END) || !run.keywords.contains("DO") || !run.keywords.contains("END") {
            return;
        }
        for t in tokens {
            let name = upper(address_of(t));
            if t.kind != Kind::Keyword || (name != "DO" && name != "END") {
                continue;
            }
            let raw = py_strip(value_text_of(t));
            if !all_digits(raw) {
                continue;
            }
            let n = int_text(raw);
            let dos = &mut self.current().dos;
            if name == "DO" {
                if !n
                    .parse()
                    .is_ok_and(|n: i64| (1..=run.max_loop_number).contains(&n))
                {
                    run.add(
                        DO_END,
                        number,
                        "error",
                        format!(
                            "DO{}: a loop number has to be {}",
                            n,
                            loop_numbers(run.max_loop_number)
                        ),
                    );
                    continue;
                }
                if let Some((_, open)) = dos.iter().find(|(d, _)| *d == n) {
                    run.add(
                        DO_END,
                        number,
                        "error",
                        format!("DO{}: a DO{} is already open (line {})", n, n, open),
                    );
                    continue;
                }
                dos.push((n, number));
            } else {
                if !dos.iter().any(|(d, _)| *d == n) {
                    run.add(
                        DO_END,
                        number,
                        "error",
                        format!("END{}: closes no open DO{}", n, n),
                    );
                    continue;
                }
                if let Some((last, open)) = dos.last().filter(|(d, _)| *d != n) {
                    run.add(
                        DO_END,
                        number,
                        "error",
                        format!(
                            "END{}: the loop DO{} (line {}) is still open inside it; the loops cross",
                            n, last, open
                        ),
                    );
                }
                // The END closes its own DO; a loop it crossed stays open for its own END.
                if let Some(at) = dos.iter().rposition(|(d, _)| *d == n) {
                    dos.remove(at);
                }
            }
        }
    }

    /// D7.7: the structures of a control whose words start with `$` (`doEnd`). `$IF … $GOTO` in
    /// one block is a jump and takes no `$ENDIF`. Not judged in a selection, which may start or
    /// end inside one.
    fn read_flow(&mut self, run: &mut Run, number: i64, tokens: &[Token]) {
        if !run.flow_words || !self.whole {
            return;
        }
        let words: Vec<String> = tokens
            .iter()
            .filter(|t| t.kind == Kind::Keyword)
            .map(|t| upper(name_of(t)))
            .collect();
        let report = run.on(DO_END);
        let jumps = words.iter().any(|word| word == "$GOTO");
        let flow = &mut self.current().flow;
        let mut found: Vec<String> = Vec::new();
        for word in &words {
            let opened = flow.last().copied();
            if let Some((opens, _)) = FLOW_PAIRS.iter().find(|(opens, _)| opens == word) {
                if !(*opens == "$IF" && jumps) {
                    flow.push((opens, number));
                }
            } else if let Some((opens, _)) = FLOW_PAIRS.iter().find(|(_, closes)| closes == word) {
                match flow.iter().rposition(|(open, _)| open == opens) {
                    None => found.push(format!("{}: closes no open {}", word, opens)),
                    Some(at) => {
                        if let Some((open, line)) = opened.filter(|(open, _)| open != opens) {
                            found.push(format!(
                                "{}: the {} on line {} is still open inside it",
                                word, open, line
                            ));
                        }
                        // What it crossed is reported here and not once more at its own end.
                        flow.truncate(at);
                    }
                }
            } else if let Some((_, inside)) = FLOW_PARTS.iter().find(|(part, _)| part == word) {
                if opened.is_none_or(|(open, _)| open != *inside) {
                    found.push(format!("{}: stands in no open {}", word, inside));
                }
            }
        }
        if report {
            for message in found {
                run.add(DO_END, number, "error", message);
            }
        }
    }

    /// Closes the program being read: a DO without its END.
    fn close(&mut self, run: &mut Run) {
        let whole = self.whole;
        for (word, line) in std::mem::take(&mut self.current().flow) {
            let closes = FLOW_PAIRS.iter().find(|(opens, _)| *opens == word);
            if let Some((_, closes)) = closes.filter(|_| run.on(DO_END)) {
                run.add(
                    DO_END,
                    line,
                    "error",
                    format!("{}: no {} follows in the program", word, closes),
                );
            }
        }
        for (n, line) in std::mem::take(&mut self.current().dos) {
            if whole {
                run.add(
                    DO_END,
                    line,
                    "error",
                    format!("DO{}: no END{} follows in the program", n, n),
                );
            }
        }
    }

    fn finish(&mut self, run: &mut Run) {
        self.close(run);
        self.on_end_of_file(run);
        if !self.whole {
            if [
                PROGRAM_FRAME,
                PROFILE_TARGETS,
                CALL_IN_PROFILE,
                JUMP_TARGETS,
            ]
            .iter()
            .any(|c| run.on(*c))
            {
                run.note(
                    "whole",
                    run.first,
                    "The program frame, the jump targets and the profile targets need the whole program; they are not checked in a selection.".to_string(),
                    "info",
                );
            }
            return;
        }
        for program in &self.programs {
            check_after_end(run, program);
            check_profiles(run, program);
            check_jumps(run, program, &self.programs);
            check_tnc_labels(run, program);
        }
        check_local_parts(run);
    }
}

/// The line writes one subprogram call with its number and nothing else (`M98 P100`).
fn only_calls(run: &Run, tokens: &[Token]) -> bool {
    let words: Vec<&Token> = tokens
        .iter()
        .filter(|t| !matches!(t.kind, Kind::Whitespace | Kind::Comment | Kind::BlockNumber))
        .collect();
    let code = |t: &Token| {
        let address = t.address.as_deref().unwrap_or("");
        let written = format!("{}{}", address, t.value_text.as_deref().unwrap_or(""));
        run.interp.entry(&written)
    };
    let mut calls = words.iter().filter_map(|t| code(t));
    let call = match (calls.next(), calls.next()) {
        (Some(entry), None) if run.interp.entries.of(entry).calls() => entry,
        _ => return false,
    };
    let of_call = |t: &Token| {
        code(t).is_some()
            || t.value.is_some()
                && run::entry_params(Some(call)).iter().any(|param| {
                    let address = param.get("address").as_str().unwrap_or("");
                    t.address
                        .as_deref()
                        .is_some_and(|a| a.eq_ignore_ascii_case(address))
                })
    };
    words.len() > 1 && words.iter().all(|t| t.kind == Kind::Word && of_call(t))
}

/// `1, 2 or 3`, and `from 1 to 127` where there are more.
fn loop_numbers(highest: i64) -> String {
    if highest > DO_NUMBERS {
        return format!("from 1 to {}", highest);
    }
    let numbers: Vec<String> = (1..=highest).map(|n| n.to_string()).collect();
    listing(&numbers)
}

fn check_after_end(run: &mut Run, program: &Program) {
    let ((line, text, number), (end_line, end_text)) = match (&program.after_end, &program.hard_end)
    {
        (Some(after), Some(end)) => (after, end),
        _ => return,
    };
    if let Some(number) = number {
        if program
            .jumps
            .iter()
            .any(|j| j.number && int_text(&j.target) == *number)
        {
            return;
        }
    }
    run.add(
        PROGRAM_FRAME,
        *line,
        "error",
        format!(
            "{}: after the program end {} on line {}; it never runs",
            text, end_text, end_line
        ),
    );
}

fn check_profiles(run: &mut Run, program: &Program) {
    if !run.lathe {
        return;
    }
    let none: Vec<i64> = Vec::new();
    for (line, p, q, code) in &program.profiles {
        let lines_of = |n: &Option<String>| {
            n.as_ref()
                .and_then(|n| program.numbers.get(n))
                .unwrap_or(&none)
        };
        let (p_lines, q_lines) = (lines_of(p), lines_of(q));
        if let (Some(p), true) = (p, p_lines.is_empty()) {
            run.add(
                PROFILE_TARGETS,
                *line,
                "error",
                format!("{}: P{} names no block of this program", code, p),
            );
        }
        if let (Some(q), true) = (q, q_lines.is_empty()) {
            run.add(
                PROFILE_TARGETS,
                *line,
                "error",
                format!("{}: Q{} names no block of this program", code, q),
            );
        }
        if let (Some(p), Some(q), Some(start), Some(end)) = (p, q, p_lines.first(), q_lines.last())
        {
            if start > end {
                run.add(
                    PROFILE_TARGETS,
                    *line,
                    "error",
                    format!(
                        "{}: the block of P{} (line {}) stands after the block of Q{} (line {})",
                        code, p, start, q, end
                    ),
                );
                continue;
            }
            for call in &program.calls {
                if start <= call && call <= end {
                    run.add(
                        CALL_IN_PROFILE,
                        *call,
                        "error",
                        format!(
                            "a subprogram call inside the profile N{} to N{} that {} on line {} runs",
                            p, q, code, line
                        ),
                    );
                }
            }
        }
    }
}

/// The labels of a TNC program: one that is called and stands nowhere, one that is set twice, and
/// label 0, which only ends a subprogram.
///
/// The control refuses a label number that is set a second time and a call of label 0 (TNC 426
/// Klartext p. 372-373, TNC 640 p. 246-250) and stops at a call of a label that does not exist
/// (error 364 of the iTNC 530). Without the start line this is a part of a program: the label may
/// stand in the rest of it.
fn check_tnc_labels(run: &mut Run, program: &Program) {
    if program.start_text.is_none() {
        return;
    }
    let labels = &program.tnc;
    // The manuals do not say whether `LBL "up1"` is `LBL "UP1"`, or `LBL "4"` is `LBL 4`.
    let alike = |a: &str, b: &str| upper(a).trim_matches('"') == upper(b).trim_matches('"');
    for go in &labels.uses {
        let message = if go.label == "0" {
            let refused = if go.jump {
                "a jump cannot go to it"
            } else {
                "it cannot be called"
            };
            format!("{}: label 0 only ends a subprogram; {}", go.text, refused)
        } else if labels.unread || labels.set.keys().any(|label| alike(label, &go.label)) {
            continue;
        } else {
            format!("{}: no label {} in this program", go.text, go.label)
        };
        run.add(JUMP_TARGETS, go.line, "error", message);
    }
    for (label, lines) in &labels.set {
        // Of two blocks that can be skipped the program may mean one or the other.
        let sure: Vec<i64> = lines
            .iter()
            .filter(|(_, skipped)| !skipped)
            .map(|(line, _)| *line)
            .collect();
        if sure.len() > 1 {
            let listed: Vec<String> = sure.iter().map(i64::to_string).collect();
            run.add(
                JUMP_TARGETS,
                sure[1],
                "error",
                format!(
                    "label {} is set {} times in this program (lines {}); the control takes each label once",
                    label,
                    sure.len(),
                    listed.join(", ")
                ),
            );
        }
    }
}

fn check_jumps(run: &mut Run, program: &Program, all: &[Program]) {
    let mut targeted: HashSet<String> = HashSet::new();
    // Jumps to a name that no label has but that is the beginning of labels that exist
    // (`GOTOF TOOL` over `TOOL_1_0:`): the name may be built from a variable, so the check
    // says nothing about these jumps or about a label of that family written twice.
    let mut computed: HashSet<String> = HashSet::new();
    let none: Vec<i64> = Vec::new();
    for jump in &program.jumps {
        let written = &jump.written;
        let name = upper(&jump.target);
        let (lines, shown_target) = if jump.number {
            // Where a program marks its targets, a number without the mark is another block.
            let number = int_text(&jump.target);
            (
                program
                    .marked
                    .get(&number)
                    .or_else(|| program.numbers.get(&number))
                    .unwrap_or(&none),
                format!("N{}", jump.target),
            )
        } else {
            targeted.insert(name.clone());
            (
                program.labels.get(&name).unwrap_or(&none),
                py_split(written)
                    .last()
                    .map_or_else(|| jump.target.clone(), |word| word.to_string()),
            )
        };
        // D7.7: the number of the target with its mark in another part of the file (`#ABORT`).
        let elsewhere = (jump.in_file && jump.number)
            .then(|| int_text(&jump.target))
            .and_then(|number| {
                all.iter()
                    .find_map(|part| part.marked.get(&number)?.first())
            });
        if lines.is_empty() {
            // D7.7: the manual of the 8065 recommends to write the targets of `#ABORT` outside
            // the main program, which a file does in another part.
            if jump.in_file
                && (elsewhere.is_some()
                    || !jump.number && all.iter().any(|part| part.labels.contains_key(&name)))
            {
                continue;
            }
            if JUMP_MAY_MISS.contains(&jump.keyword.as_str()) {
                continue;
            }
            if !jump.number
                && program
                    .labels
                    .keys()
                    .any(|label| label.starts_with(&name) && *label != name)
            {
                computed.insert(name);
                continue;
            }
            run.add(
                JUMP_TARGETS,
                jump.line,
                "error",
                format!("{}: no block {} in this program", written, shown_target),
            );
            continue;
        }
        if let (true, Some(mark)) = (jump.number, run.target_mark.clone()) {
            if !program.marked.contains_key(&int_text(&jump.target)) {
                if let Some(marked) = elsewhere {
                    // The manuals do not say how the control reads the number that stands twice.
                    run.add(
                        JUMP_TARGETS,
                        jump.line,
                        "info",
                        format!(
                            "{}: {} stands in two parts of the file, as {}{} on line {} and without the \"{}\" on line {}",
                            written, shown_target, shown_target, mark, marked, mark, lines[0]
                        ),
                    );
                    continue;
                }
                // Where a program marks its targets, a block without the mark is no target. For
                // the repeat the manuals disagree, so it is only said.
                run.add(
                    JUMP_TARGETS,
                    jump.line,
                    if jump.bracketed { "info" } else { "error" },
                    if jump.bracketed {
                        format!(
                            "{}: {} on line {} has no \"{}\" behind it; the manuals do not agree whether a repeat needs it",
                            written, shown_target, lines[0], mark
                        )
                    } else {
                        format!(
                            "{}: {} on line {} has no \"{}\" behind it, and the target of a jump needs it ({}{})",
                            written, shown_target, lines[0], mark, shown_target, mark
                        )
                    },
                );
                continue;
            }
        }
        let direction = jump_direction(&jump.keyword);
        if direction == Some("forward") && lines.iter().all(|l| *l < jump.line) {
            run.add(
                JUMP_TARGETS,
                jump.line,
                "warning",
                format!(
                    "{}: jumps forward, and {} stands above it (line {})",
                    written, shown_target, lines[0]
                ),
            );
        } else if direction == Some("backward") && lines.iter().all(|l| *l > jump.line) {
            run.add(
                JUMP_TARGETS,
                jump.line,
                "warning",
                format!(
                    "{}: jumps back, and {} stands below it (line {})",
                    written, shown_target, lines[0]
                ),
            );
        }
        if lines.len() > 1 {
            let listed: Vec<String> = lines.iter().map(i64::to_string).collect();
            run.add(
                JUMP_TARGETS,
                jump.line,
                if jump.number { "warning" } else { "error" },
                format!(
                    "{}: {} stands on {} (lines {}){}",
                    written,
                    shown_target,
                    plural(lines.len(), "line", "lines"),
                    listed.join(", "),
                    if run.target_mark.is_some() {
                        "; the control stops with an alarm for a number or a label that stands twice"
                    } else {
                        ""
                    }
                ),
            );
        }
    }
    if run.has_labels {
        for (name, lines) in &program.labels {
            if lines.len() > 1
                && !targeted.contains(name)
                && !computed.iter().any(|c| name.starts_with(c.as_str()))
            {
                let listed: Vec<String> = lines.iter().map(i64::to_string).collect();
                run.add(
                    JUMP_TARGETS,
                    lines[1],
                    "error",
                    format!(
                        "{}: the label is defined twice (lines {})",
                        name,
                        listed.join(", ")
                    ),
                );
            }
        }
    }
}

/// A label at the head of its block defines it; one behind a jump names it.
fn defines_label(tokens: &[Token], label: usize) -> bool {
    tokens[..label]
        .iter()
        .all(|t| matches!(t.kind, Kind::Skip | Kind::BlockNumber | Kind::Whitespace))
}

/// A jump target written as an expression, which the check does not judge: a string, a
/// variable, or a name joined to something by an operator (`COUNT<<1`).
fn is_expression_target(rest: &[&Token]) -> bool {
    let code: Vec<&&Token> = rest
        .iter()
        .filter(|t| !matches!(t.kind, Kind::Whitespace | Kind::Comment))
        .collect();
    let head = match code.first() {
        Some(head) => head,
        None => return false,
    };
    if matches!(head.kind, Kind::String | Kind::Variable) {
        return true;
    }
    code.get(1)
        .is_some_and(|next| next.kind == Kind::Operator && next.text != ":")
        && matches!(head.kind, Kind::Unknown | Kind::Word | Kind::Label)
}

fn word_number(tokens: &[Token], address: &str) -> Option<String> {
    tokens
        .iter()
        .find(|t| {
            t.kind == Kind::Word && upper(address_of(t)) == address && all_digits(value_text_of(t))
        })
        .map(|t| int_text(value_text_of(t)))
}

/// `^[A-Z_][A-Z0-9_]*$` over a name in upper case.
fn is_name(text: &str) -> bool {
    let mut bytes = text.bytes();
    bytes
        .next()
        .is_some_and(|b| b.is_ascii_uppercase() || b == b'_')
        && bytes.all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
}

/// D7.7: a name in brackets, as a label is written (`[HOLES]`).
fn is_bracket_label(text: &str) -> bool {
    text.strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
        .is_some_and(|name| !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric()))
}

/// D7.7: the two block targets in the brackets behind a repeat (`#RPT [N30,N60,3]`), each with
/// whether it is a number. A target in any other form is not judged.
fn bracket_targets(tokens: &[Token], after: usize) -> Vec<(String, bool)> {
    let Some(list) = tokens
        .iter()
        .find(|t| t.start >= after && t.kind == Kind::Expression)
        .and_then(|t| t.text.strip_prefix('['))
        .map(|text| text.strip_suffix(']').unwrap_or(text))
    else {
        return Vec::new();
    };
    list.split(',')
        .take(2)
        .filter_map(|part| {
            let part = upper(py_strip(part));
            if is_bracket_label(&part) {
                return Some((part, false));
            }
            let digits = part.strip_prefix('N')?.trim_end_matches(':');
            let digits = py_strip(digits);
            all_digits(digits).then(|| (digits.to_string(), true))
        })
        .collect()
}

/// The target of a jump: `(text, whether it is a number, the jump as written)`, or `None`.
///
/// `address` is the reference rule's: `N` (the block number or label behind the jump
/// keyword) or an address whose value is the target (`GOTO` of `GOTO 100`, the `Q` of
/// `M98 Q20`).
fn jump_target(
    tokens: &[Token],
    address: &str,
    after: usize,
    names: bool,
    bracket_labels: bool,
) -> Option<(String, bool, String)> {
    if address == "N" {
        let rest: Vec<&Token> = tokens.iter().filter(|t| t.start >= after).collect();
        if names && is_expression_target(&rest) {
            return None;
        }
        for (i, t) in rest.iter().enumerate() {
            if t.kind == Kind::Label && !address_of(t).is_empty() {
                return Some((upper(address_of(t)), false, t.text.clone()));
            }
            if t.kind == Kind::BlockNumber && all_digits(value_text_of(t)) {
                return Some((value_text_of(t).to_string(), true, t.text.clone()));
            }
            if t.kind == Kind::Word && upper(address_of(t)) == "N" && all_digits(value_text_of(t)) {
                return Some((value_text_of(t).to_string(), true, t.text.clone()));
            }
            // D7.7: where a label stands in brackets, `NP1` is a calculated number and no name.
            if bracket_labels
                && t.kind == Kind::Word
                && upper(address_of(t)) == "N"
                && !value_text_of(t).is_empty()
            {
                return None;
            }
            if bracket_labels && t.kind == Kind::Expression && is_bracket_label(&t.text) {
                return Some((upper(&t.text), false, t.text.clone()));
            }
            if t.kind == Kind::Operator && t.text == ":" {
                if let Some(next) = rest.get(i + 1) {
                    if next.kind == Kind::Word
                        && next.address.is_none()
                        && all_digits(value_text_of(next))
                    {
                        return Some((
                            value_text_of(next).to_string(),
                            true,
                            format!(":{}", next.text),
                        ));
                    }
                }
            }
            if names && matches!(t.kind, Kind::Unknown | Kind::Word) && is_name(&upper(&t.text)) {
                return Some((upper(&t.text), false, t.text.clone()));
            }
            if t.kind == Kind::Comment {
                return None;
            }
        }
        return None;
    }
    tokens
        .iter()
        .find(|t| {
            upper(address_of(t)) == address
                && all_digits(py_strip(value_text_of(t)))
                && matches!(t.kind, Kind::Word | Kind::Keyword)
        })
        .map(|t| (py_strip(value_text_of(t)).to_string(), true, t.text.clone()))
}

// ---------------------------------------------------------------------------
// The end of the run
// ---------------------------------------------------------------------------

fn finish(run: &mut Run) {
    run.flush_never();
    if let Some((line, text)) = run.every_number.clone() {
        run.add(MACHINE_READING, line, "info", text);
    } else {
        for (line, text) in std::mem::take(&mut run.reading_rows) {
            run.add(MACHINE_READING, line, "info", text);
        }
        run.dropped += run.readings_dropped;
    }
    if run.selection && !run.from_start {
        run.note(
            "above",
            run.first,
            format!(
                "The lines above the selection were not sent, so the spindle, the cycles and the clamp in force at line {} are not known; those checks start judging where the selection sets them.",
                run.first
            ),
            "info",
        );
    }
    run.flush_work_travel();
    if run.check_speeds && !run.speed_missing.is_empty() {
        let line = run
            .speed_missing
            .iter()
            .map(|(_, line)| *line)
            .min()
            .unwrap_or(run.first);
        let text = if run.spindle_limits.is_empty() {
            "Spindle speed limit: no top spindle speed is set for this machine, so the speeds are not checked."
                .to_string()
        } else {
            let mut missing = run.speed_missing.clone();
            missing.sort_by_key(|(_, line)| *line);
            let names: Vec<String> = missing
                .iter()
                .map(|(key, _)| {
                    if key == "main" {
                        "the main spindle".to_string()
                    } else {
                        format!("spindle {}", key)
                    }
                })
                .collect();
            format!(
                "Spindle speed limit: no top speed is set for {} on this machine, so {} not checked.",
                all_of(&names),
                if names.len() == 1 { "its speeds are" } else { "their speeds are" }
            )
        };
        run.note("speed-missing", line, text, "info");
    }
    if run.check_travel && !run.travel_missing.is_empty() {
        let line = run
            .travel_missing
            .iter()
            .map(|(_, line)| *line)
            .min()
            .unwrap_or(run.first);
        let text = if run.travel.is_empty() {
            "Travel: no travel is set for this machine, so the positions are not checked."
                .to_string()
        } else {
            let mut missing = run.travel_missing.clone();
            missing.sort_by_key(|(_, line)| *line);
            let axes: Vec<&str> = missing.iter().map(|(axis, _)| axis.as_str()).collect();
            format!(
                "Travel: no travel is set for {} on this machine, so {} not checked.",
                all_of(&axes),
                if axes.len() == 1 {
                    "its positions are"
                } else {
                    "their positions are"
                }
            )
        };
        run.note("travel-missing", line, text, "info");
    }
    if let Some(unread) = run.travel_unread.take() {
        run.note(
            "travel-unread",
            run.first,
            format!("Travel is not checked: {}", unread),
            "info",
        );
    }
    if run.check_travel
        && !run.travel.is_empty()
        && run.travel_units.is_none()
        && run.travel.keys().any(|axis| !run.angular.contains(axis))
    {
        run.note(
            "travel-units",
            run.first,
            "Travel: the machine's travel has no units, so the linear positions are not checked."
                .to_string(),
            "info",
        );
    }
    if (run.on(SPINDLE_OFF) || run.on(TOOL_CHANGE_SPINDLE))
        && !(run.has_spindle && run.has_motion)
        && !run.codes.is_empty()
    {
        run.note(
            "spindle-data",
            run.first,
            "The code database does not say which codes start and stop the spindle and which moves are rapid, so cuts with the spindle stopped are not checked.".to_string(),
            "info",
        );
    }
}

/// Whether a feed without a point is a count of steps other than whole units.
fn counts_feeds(number_input: &Json) -> bool {
    ["feedPerMin", "feedPerRev"].iter().any(|class| {
        let class = number_input.get("classes").get(class);
        class.get("mode").as_str() == Some("increment")
            && class
                .get("increment")
                .as_str()
                .is_some_and(|step| step != "1")
    })
}

fn machine_sentence(run: &Run) -> String {
    let machine = &run.machine;
    let number_input = machine.get("params").get("numberInput");
    let head = match machine.get("name").as_str() {
        Some(name) if !name.is_empty() => format!("Machine '{}'", name),
        _ => "No machine chosen".to_string(),
    };
    if machine.get("source").get("numberInput").as_str() == Some("machine")
        && number_input.as_obj().is_some_and(|obj| !obj.is_empty())
    {
        let step = number_input.get("incrementMm").as_str();
        return match (number_input.get("mode").as_str(), step) {
            (Some("increment"), Some(step)) => {
                format!(
                    "{}: numbers without a point are increments of {} mm.",
                    head, step
                )
            }
            (Some("scale"), Some(step)) => {
                format!("{}: every number counts in units of {} mm.", head, step)
            }
            (Some("calculator"), _) if counts_feeds(number_input) => format!(
                "{}: every number is read as written, but a feed without a point is counted in steps.",
                head
            ),
            (Some("calculator"), _) => format!("{}: every number is read as written.", head),
            _ => format!("{}.", head),
        };
    }
    if run.presets.len() > 1 {
        return format!(
            "{}: where the presets read a number differently, the finding lists every reading.",
            head
        );
    }
    format!("{}.", head)
}

fn rank(severity: &str) -> usize {
    match severity {
        "error" => 0,
        "warning" => 1,
        _ => 2,
    }
}

/// At most `MAX_ROWS` rows of a report already in line order, and how many were left out.
/// Errors are kept before warnings and warnings before information; what is kept stays in
/// line order.
fn cap_rows(ordered: Vec<Row>) -> (Vec<Row>, usize) {
    if ordered.len() <= MAX_ROWS {
        return (ordered, 0);
    }
    let cut = ordered.len() - MAX_ROWS;
    let mut chosen: Vec<usize> = (0..ordered.len()).collect();
    chosen.sort_by_key(|i| (rank(ordered[*i].severity), *i));
    let kept: HashSet<usize> = chosen.into_iter().take(MAX_ROWS).collect();
    let rows = ordered
        .into_iter()
        .enumerate()
        .filter(|(i, _)| kept.contains(i))
        .map(|(_, row)| row)
        .collect();
    (rows, cut)
}

fn summary(run: &Run, rows: &[Row]) -> String {
    let lead = if rows.is_empty() {
        "No findings.".to_string()
    } else {
        let checks: HashSet<usize> = rows.iter().map(|row| row.check).collect();
        format!(
            "{} in {}.",
            plural(rows.len(), "finding", "findings"),
            plural(checks.len(), "check", "checks")
        )
    };
    format!("{} {}", lead, machine_sentence(run))
}

fn column(key: &str, label: &str) -> Json {
    let mut column = Obj::new();
    column.insert("key", Json::from(key));
    column.insert("label", Json::from(label));
    Json::Obj(column)
}

/// Runs the program checks over `lines` (the input, split at `\n`) with the script context
/// `context`, and answers what `program_checks.py` writes.
pub fn run(context: &Json, lines: &[String]) -> Outcome {
    let setup = match run::prepare(TITLE, context, lines, |_, _, _| Ok(())) {
        Ok(setup) => setup,
        Err(outcome) => return outcome,
    };
    let mut run = Run::new(context, &setup.cp, Rc::clone(&setup.codes), setup.scope);
    if run.check_travel {
        // The one check that needs the positions: left out, and said, where they are not read.
        let unread = run::program_refusal(context, lines);
        run.check_travel = unread.is_none();
        run.travel_unread = unread.filter(|_| !run.travel.is_empty());
    }
    if let Some((line, text)) = run::iso_above(context, lines) {
        run.add(LANGUAGE_SWITCH, line, "warning", text);
    }
    walk(&mut run, lines);
    let above = std::mem::take(&mut run.above);
    run.follow_ways(&above, lines);
    run.keep_budget();

    let mut found = std::mem::take(&mut run.rows);
    // The rows were added in order, so a stable sort keeps a line's findings of one check
    // in the order they were found.
    found.sort_by_key(|(line, order, _)| (*line, *order));
    let (rows, cut) = cap_rows(found.into_iter().map(|(_, _, row)| row).collect());
    let left_out = cut + run.dropped;
    if left_out > 0 {
        run.note(
            "rows-cut",
            run.first,
            format!(
                "{} not listed: the results list holds at most {} rows. Information was left out first, then warnings, and the rows kept are in line order. Choose a machine for this document, or untick a check, to make the list shorter.",
                plural(left_out, "finding is", "findings are"),
                MAX_ROWS
            ),
            "warning",
        );
    }
    let columns = [
        column("line", "Line"),
        column("check", "Check"),
        column("severity", "Severity"),
        column("message", "Finding"),
    ];
    let table: Vec<Json> = rows
        .iter()
        .map(|row| {
            let mut out = Obj::new();
            out.insert("line", Json::Int(row.line));
            // D7.7: a control with `$` words has no DO and END numbers to pair.
            let label = if row.check == DO_END && run.flow_words {
                "$ words in pairs"
            } else {
                CHECKS[row.check].1
            };
            out.insert("check", Json::from(label));
            out.insert("checkId", Json::from(CHECKS[row.check].0));
            out.insert("severity", Json::from(row.severity));
            out.insert("message", Json::from(row.message.as_str()));
            Json::Obj(out)
        })
        .collect();
    let message = summary(&run, &rows);
    Outcome::ok(&script::report(
        TITLE,
        &columns,
        &table,
        Some(&message),
        Some(&run.notes),
    ))
}
