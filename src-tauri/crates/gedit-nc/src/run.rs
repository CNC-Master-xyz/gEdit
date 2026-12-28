//! The run frame: the start and the end of every built-in command, and the plane run of rotate
//! and mirror (`_nc_run.py`).
//!
//! Two parts:
//!
//! 1. **The frame** (every command, and the Backplot for its start). The start: the profile
//!    check, the compiled profile, the form and the code database ([`prepare`]); the scope of
//!    the run and the lines above a selection ([`Scope`]); the walks over the channels of a
//!    document ([`channel_groups`]). The end: the findings, at most as many as the command
//!    lists ([`Findings`]); the machine sentence, in the command's own words ([`machine_note`]);
//!    the refusal of a selection whose lines above were not sent ([`unprimed_envelope`]). And
//!    the form values, the edits written into a line ([`splice`]) and the small text helpers.
//! 2. **The plane run** of rotate and mirror ([`PlaneRun`], [`plane_main`]): one walk with the
//!    path tracker, every block judged with [`crate::geom`] and rewritten in memory, the arc
//!    check after rounding, the findings and the message.
//!
//! A command calls [`prepare`] with its name and a builder of its form, and hands the frame its
//! own words as data: its machine sentence ([`MachineWords`]) and its findings cap. Rotate and
//! mirror call [`plane_main`], which does the same.

#![allow(clippy::too_many_arguments)]

use std::borrow::Borrow;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;

use crate::channels;
use crate::code_entry::{self, CodeEntries};
use crate::data_entry::{self, Unclosed};
use crate::decimal::{Context, Decimal, Rounding};
use crate::geom::{self, Op, Refusal, WordRole, Wrote};
use crate::height::{self, Across, Drill, Kept, Lift, Rig, Trace, ZWord};
use crate::in_force::{self, InForce};
use crate::json::{float_repr, py_repr, Json, Obj};
use crate::lex::{self, CompiledProfile, Kind, LineState, Token};
use crate::machine;
use crate::modal;
use crate::path::{self, OrdMap, PathTracker, Positions, Step};
use crate::re::Regex;
use crate::script::{self, Outcome};

// ===========================================================================
// 1. The frame
// ===========================================================================

const D28: Context = Context::DEFAULT;

/// One inch in millimetres, exactly.
pub fn inch() -> Decimal {
    path::inch()
}

pub const QUOTE_LENGTH: usize = geom::QUOTE_LENGTH;

static NULL: Json = Json::Null;

/// `as_dict`: the value when it is an object, else null (whose `get` is null too).
pub fn as_dict(value: &Json) -> &Json {
    if value.as_obj().is_some() {
        value
    } else {
        &NULL
    }
}

// -- text ------------------------------------------------------------------------

/// A number as the message shows it: `90`, `-12.5`, `0`; never in exponent form.
pub fn trim(value: &Decimal) -> String {
    geom::trim(value)
}

/// `1,234` for `1234` (`"{:,}".format`).
pub fn thousands(count: i64) -> String {
    let digits = count.unsigned_abs().to_string();
    let mut out = String::new();
    if count < 0 {
        out.push('-');
    }
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// `count_text(count, singular, plural)`: `1 block`, `1,200 blocks`; an empty plural is the
/// singular with an `s`.
pub fn count_text(count: i64, singular: &str, plural: Option<&str>) -> String {
    let noun = if count == 1 {
        singular.to_string()
    } else {
        match plural.filter(|plural| !plural.is_empty()) {
            Some(plural) => plural.to_string(),
            None => format!("{}s", singular),
        }
    };
    format!("{} {}", thousands(count), noun)
}

/// `K`, `I or K`, `I, J or K`: the readings of a number, the words of a finding.
pub fn or_list<S: Borrow<str>>(parts: &[S]) -> String {
    match parts {
        [] => String::new(),
        [one] => one.borrow().to_string(),
        [head @ .., last] => format!("{} or {}", head.join(", "), last.borrow()),
    }
}

/// A block or a word as written, its runs of blanks made one, cut to a length a finding can
/// carry.
pub fn quote(text: &str) -> String {
    geom::quote(text)
}

/// `Feed on the way in` → `feed on the way in`, for the middle of a sentence.
pub fn lower_first(label: &str) -> String {
    let mut chars = label.chars();
    let first = match chars.next() {
        Some(first) => first,
        None => return String::new(),
    };
    if chars.next().is_some_and(char::is_lowercase) {
        let rest: String = label.chars().skip(1).collect();
        format!("{}{}", first.to_lowercase(), rest)
    } else {
        label.to_string()
    }
}

// -- form values -----------------------------------------------------------------

/// A form value as an exact decimal string, as written: a JSON number, or a string the lexer
/// reads as a number (blanks around it dropped). `None` for anything else.
pub fn decimal_string(value: &Json) -> Option<String> {
    match value {
        Json::Int(number) => Some(number.to_string()),
        Json::Float(number) => {
            if !number.is_finite() {
                return None;
            }
            Decimal::parse(&float_repr(*number)).map(|number| number.to_plain())
        }
        Json::Str(text) => {
            let text = lex::py_strip(text);
            lex::parse_number(text).map(|_| text.to_string())
        }
        _ => None,
    }
}

/// A form value as a decimal: a JSON number as the user typed it, or a numeric string, a
/// comma read as the point; `None` for anything else.
pub fn decimal_value(value: &Json) -> Option<Decimal> {
    match value {
        Json::Int(number) => Some(Decimal::from_int(*number)),
        Json::Float(number) => {
            if !number.is_finite() {
                return None;
            }
            Decimal::parse(&float_repr(*number))
        }
        Json::Str(text) if !lex::py_strip(text).is_empty() => {
            Decimal::parse(&lex::py_strip(text).replace(',', "."))
        }
        _ => None,
    }
}

/// One numeric form value as a decimal string ([`decimal_string`]). An unusable value is an
/// error, not a guess.
pub fn decimal_param(
    values: &Json,
    key: &str,
    label: &str,
    default: Option<&str>,
) -> Result<Option<String>, String> {
    let value = values.get(key);
    if value.is_null() || value.as_str() == Some("") {
        return Ok(default.map(str::to_string));
    }
    match decimal_string(value) {
        Some(text) => Ok(Some(text)),
        None => Err(format!("{}: {} is not a number.", label, py_repr(value))),
    }
}

/// How many decimals a run writes: as the value had them, or a fixed count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decimals {
    Keep,
    Count(i64),
}

/// `'keep'` or a decimal count from 0 to 10; `default` when the field is empty. Anything else
/// is an error.
pub fn decimals_param(value: &Json, default: Decimals) -> Result<Decimals, String> {
    if value.is_null() || value.as_str() == Some("") {
        return Ok(default);
    }
    if value.as_str() == Some("keep") {
        return Ok(Decimals::Keep);
    }
    let refuse = || {
        Err(format!(
            "Decimal places: {} is not a number of decimals.",
            py_repr(value)
        ))
    };
    let count = match value {
        Json::Int(count) => *count,
        Json::Str(text) => {
            let digits = lex::py_strip(text);
            if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
                return refuse();
            }
            match digits.parse::<i64>() {
                Ok(count) => count,
                Err(_) => {
                    // More digits than an `i64` holds: far outside the range, as written.
                    return Err(format!(
                        "Decimal places: {} is outside 0 to 10.",
                        digits.trim_start_matches('0')
                    ));
                }
            }
        }
        _ => return refuse(),
    };
    if !(0..=10).contains(&count) {
        return Err(format!("Decimal places: {} is outside 0 to 10.", count));
    }
    Ok(Decimals::Count(count))
}

/// An `auto` / `yes` / `no` option, from the form or from an older context.
pub fn choice_param<'v>(value: &'v Json, default: &'v str) -> &'v str {
    match value {
        Json::Bool(true) => "yes",
        Json::Bool(false) => "no",
        Json::Str(text) if matches!(text.as_str(), "auto" | "yes" | "no") => text,
        _ => default,
    }
}

/// The parameter rows of a database entry, the malformed left out.
pub fn entry_params(entry: Option<&Json>) -> Vec<&Json> {
    entry.map_or_else(Vec::new, |entry| code_entry::params_of(entry).collect())
}

/// `text` with every `(start, end, new)` edit written in (character places), in the order of
/// their starts; the edits do not overlap.
pub fn splice(text: &str, edits: &[(usize, usize, String)]) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut sorted: Vec<&(usize, usize, String)> = edits.iter().collect();
    sorted.sort();
    let mut out = String::new();
    let mut at = 0usize;
    for (start, end, new) in sorted {
        let from = at.min(chars.len());
        let to = (*start).min(chars.len()).max(from);
        out.extend(&chars[from..to]);
        out.push_str(new);
        at = *end;
    }
    out.extend(&chars[at.min(chars.len())..]);
    out
}

// -- the scope -------------------------------------------------------------------

/// What the run is over (`context.input`).
#[derive(Clone, Debug)]
pub struct Scope {
    /// The document line of the first input line (`input.startLine`, at least 1).
    pub first: i64,
    /// The input is a selection.
    pub selection: bool,
    /// A selection that does not start at line 1: a fragment of a modal language.
    pub fragment: bool,
    /// The document lines above a fragment, when the context carries all of them.
    pub preceding: Vec<String>,
}

impl Scope {
    /// A fragment whose lines above were not sent: what is in force there is not known.
    pub fn unprimed(&self) -> bool {
        self.fragment && self.preceding.is_empty()
    }
}

pub fn scope_of(context: &Json) -> Scope {
    let scope = as_dict(context.get("input"));
    let first = match scope.get("startLine") {
        Json::Int(start) if *start >= 1 => *start,
        _ => 1,
    };
    let selection = scope.get("scope").as_str() == Some("selection");
    let fragment = selection && first > 1;
    let preceding = if fragment {
        script::preceding_lines(context)
    } else {
        Vec::new()
    };
    Scope {
        first,
        selection,
        fragment,
        preceding,
    }
}

/// The document lines below a selection (`input.followingLines`), or `None` when the run did
/// not get them.
pub fn following_lines(context: &Json) -> Option<Vec<String>> {
    let scope = as_dict(context.get("input"));
    if scope.get("scope").as_str() != Some("selection") {
        return None;
    }
    let lines = match scope.get("followingLines") {
        Json::Arr(lines) => lines,
        _ => return None,
    };
    lines
        .iter()
        .map(|line| line.as_str().map(str::to_string))
        .collect()
}

/// The input with the lines around it. A command that has to know what the program does with a
/// value reads the whole program; a selection only limits the lines it may change.
#[derive(Clone, Debug)]
pub struct Program<'l> {
    /// The lines above a selection, the input and the lines below, as far as gEdit reads them.
    pub lines: Vec<&'l str>,
    /// The places of the input lines in `lines`.
    pub input: std::ops::Range<usize>,
    /// The document line of `lines[0]`.
    pub first: i64,
    /// A selection whose lines below were not sent.
    pub below_missing: bool,
    /// Where the reading ended below a selection: a part in the ISO dialect of a Siemens control.
    pub iso: Option<IsoBelow>,
}

/// The first part in the ISO dialect below a selection: the `G291` above it, or (`above`) the
/// first `G290` of its program, below it. `code` is `None` in a program without a `G290` on a
/// machine that starts in ISO mode; `line` is then the first line of the part.
#[derive(Clone, Debug)]
pub struct IsoBelow {
    pub code: Option<String>,
    pub line: i64,
    pub above: bool,
}

impl IsoBelow {
    /// What says that the part is there, for a text: `G291 in line 6`.
    pub fn named(&self) -> String {
        match &self.code {
            Some(code) => format!("{code} in line {}", self.line),
            None => format!("line {}, on a machine that starts in ISO mode", self.line),
        }
    }
}

impl Program<'_> {
    /// The document line of `lines[index]`.
    pub fn number(&self, index: usize) -> i64 {
        self.first + index as i64
    }
}

/// The program around `lines`, the input of a run with `scope`; `below` are its
/// [`following_lines`].
pub fn whole_program<'l>(
    context: &Json,
    scope: &'l Scope,
    lines: &'l [String],
    below: Option<&'l [String]>,
) -> Program<'l> {
    let above = scope.preceding.len();
    let input = above..above + lines.len();
    let all = scope.preceding.iter().chain(lines);
    let all: Vec<&String> = all.chain(below.unwrap_or(&[])).collect();
    let first = scope.first - above as i64;
    let mut iso = None;
    let mut read = all.len();
    if scope.selection {
        let (parts, _) = iso_parts(context, &all);
        for part in parts {
            // The first line with something of the ISO dialect in it, counted from 0.
            let Some(block) = part.block.map(|block| (block - 1) as usize) else {
                continue;
            };
            if block >= input.end {
                read = block;
                iso = Some(IsoBelow {
                    code: part.code,
                    line: part.line - 1 + first,
                    above: part.above,
                });
                break;
            }
        }
    }
    Program {
        lines: all[..read].iter().map(|line| line.as_str()).collect(),
        input,
        first,
        below_missing: scope.selection && below.is_none(),
        iso,
    }
}

// -- the channels ----------------------------------------------------------------

/// What a grouped report calls the lines outside every channel.
pub const OUTSIDE_NAME: &str = "Outside the channels";

/// One walk of a run: the lines of one channel of a `single-file` document, or the lines
/// outside every channel.
#[derive(Clone, Debug)]
pub struct Group<'l> {
    /// The channel's place among the channels of the context (those with an id); `None` for
    /// the lines outside every channel.
    pub index: Option<usize>,
    /// The channel id; `None` for the lines outside every channel.
    pub channel: Option<String>,
    pub name: String,
    /// The document line number of each of `lines`.
    pub numbers: Vec<i64>,
    pub lines: Vec<&'l str>,
    /// The lines above a selection that belong to this channel, in document order.
    pub preceding: Vec<&'l str>,
}

impl<'l> Group<'l> {
    /// One walk over all of `lines`, the first of them document line `first`.
    pub fn whole(lines: &'l [String], first: i64) -> Group<'l> {
        Group {
            index: None,
            channel: None,
            name: String::new(),
            numbers: (0..lines.len() as i64).map(|i| first + i).collect(),
            lines: lines.iter().map(String::as_str).collect(),
            preceding: Vec::new(),
        }
    }
}

/// The context's channels over the whole document from line 1, whatever its input is: for the
/// lines above a selection, and for the Backplot, which draws the whole document.
pub fn document_view(context: &Json) -> Json {
    let mut input = Obj::new();
    input.insert("scope", Json::from("document"));
    input.insert("startLine", Json::Int(1));
    input.insert("endLine", Json::Int(0));
    let mut view = Obj::new();
    view.insert("channels", context.get("channels").clone());
    view.insert("input", Json::Obj(input));
    Json::Obj(view)
}

fn channel_name(entry: &Json, id: &str) -> String {
    entry
        .get("name")
        .as_str()
        .filter(|name| !name.is_empty())
        .unwrap_or(id)
        .to_string()
}

/// One [`Group`] per channel of a `single-file` document that has lines in the input, then
/// the lines outside every channel. `lines` start at document line `first`, `preceding` are
/// the lines above them. `None` when the context has no sections to group by.
pub fn channel_groups<'l>(
    context: &Json,
    lines: &'l [String],
    first: i64,
    preceding: &'l [String],
) -> Option<Vec<Group<'l>>> {
    let member = channels::channels(context);
    if member.get("layout").as_str() != Some("single-file") {
        return None;
    }
    let above = (!preceding.is_empty()).then(|| document_view(context));
    let pick = |numbers: &[i64]| -> Vec<&'l str> {
        numbers
            .iter()
            .map(|n| lines[(n - first) as usize].as_str())
            .collect()
    };
    let mut groups: Vec<Group<'l>> = Vec::new();
    let mut index = 0usize;
    for entry in member.get("list").items() {
        let id = match entry.get("id").as_str() {
            Some(id) => id,
            None => continue,
        };
        index += 1;
        let numbers = channels::channel_line_numbers(context, lines.len(), id);
        if numbers.is_empty() {
            continue;
        }
        let primed = match &above {
            Some(above) => channels::channel_line_numbers(above, preceding.len(), id)
                .iter()
                .map(|n| preceding[(n - 1) as usize].as_str())
                .collect(),
            None => Vec::new(),
        };
        groups.push(Group {
            index: Some(index - 1),
            channel: Some(id.to_string()),
            name: channel_name(entry, id),
            lines: pick(&numbers),
            numbers,
            preceding: primed,
        });
    }
    if groups.is_empty() {
        return None;
    }
    let numbers = channels::outside_line_numbers(context, lines.len());
    if !numbers.is_empty() {
        groups.push(Group {
            index: None,
            channel: None,
            name: OUTSIDE_NAME.to_string(),
            lines: pick(&numbers),
            numbers,
            preceding: Vec::new(),
        });
    }
    Some(groups)
}

/// The names of the channels of a `single-file` document (those with an id), in their order.
pub fn channel_names(context: &Json) -> Vec<String> {
    let member = channels::channels(context);
    if member.get("layout").as_str() != Some("single-file") {
        return Vec::new();
    }
    member
        .get("list")
        .items()
        .iter()
        .filter_map(|entry| entry.get("id").as_str().map(|id| channel_name(entry, id)))
        .collect()
}

/// The name of the channel this document is, for a one-file-per-channel machine.
pub fn own_channel(context: &Json) -> Option<String> {
    let member = channels::channels(context);
    if member.get("layout").as_str() != Some("multi-file") {
        return None;
    }
    let own = member.get("self").as_str()?;
    Some(
        member
            .get("list")
            .items()
            .iter()
            .find(|entry| entry.get("id").as_str() == Some(own))
            .map_or_else(|| own.to_string(), |entry| channel_name(entry, own)),
    )
}

// -- the start -------------------------------------------------------------------

/// The profile of the context, or `None` when it has none (or an empty one).
pub fn profile_of(context: &Json) -> Option<&Json> {
    let profile = context.get("profile");
    profile
        .as_obj()
        .is_some_and(|obj| !obj.is_empty())
        .then_some(profile)
}

/// The code database of the context as written, empty when the run has none.
pub fn codes_of(context: &Json) -> &[Json] {
    context.get("codes").items()
}

/// The code database of the context read into code entries, one time for the whole run: the
/// commands, the path walker and the Backplot share it.
pub fn entries_of(context: &Json) -> Rc<CodeEntries<'_>> {
    Rc::new(CodeEntries::read(codes_of(context)))
}

/// What [`prepare`] hands a command: the context, the input lines, the profile and its
/// compiled form, the checked form, the code database read into code entries (empty when the
/// run has none) and the scope.
pub struct Setup<'c, P> {
    pub context: &'c Json,
    pub lines: &'c [String],
    pub profile: &'c Json,
    pub cp: CompiledProfile,
    pub params: P,
    pub codes: Rc<CodeEntries<'c>>,
    pub scope: Scope,
    /// [`Setup::unclosed_data`], read once.
    open: std::cell::OnceCell<data_entry::Open>,
}

impl<P> Setup<'_, P> {
    /// The input as one text.
    pub fn text(&self) -> String {
        self.lines.join("\n")
    }

    /// The walks over the channels of the input ([`channel_groups`]); `lines` are the input
    /// lines the command walks (without a trailing empty one, where it drops that).
    pub fn channel_groups<'l>(&'l self, lines: &'l [String]) -> Option<Vec<Group<'l>>> {
        channel_groups(self.context, lines, self.scope.first, &self.scope.preceding)
    }

    /// The data entries without their end code in the input and right below it
    /// ([`data_entry::unclosed`]).
    pub fn unclosed_data(&self) -> &data_entry::Open {
        self.open.get_or_init(|| {
            let scope = &self.scope;
            let below = match scope.selection {
                true => following_lines(self.context),
                false => Some(Vec::new()),
            };
            let below = below.as_deref();
            data_entry::unclosed(&self.cp, &scope.preceding, self.lines, below, scope.first)
        })
    }

    /// The answer of a command that changes a program, where a line of a data entry without its
    /// end code stands in the scope: nothing is changed ([`unclosed_envelope`]).
    pub fn unclosed_refusal(&self, note: &str) -> Option<Json> {
        let open = &self.unclosed_data().inside;
        (!open.is_empty()).then(|| unclosed_envelope(&self.text(), open, note))
    }

    /// The lines below a selection a command can rely on: `None` where they were not sent, and
    /// where a data entry without its end code stands below in the same program. Behind it the
    /// program may do anything, which is the state of lines that were not sent.
    pub fn known_below(&self) -> Option<Vec<String>> {
        following_lines(self.context).filter(|_| self.unclosed_data().ahead.is_none())
    }
}

/// `syntax.positionsUnread`: gEdit does not read the positions of this dialect's programs.
pub fn positions_unread(profile: &Json) -> bool {
    profile.get("syntax").get("positionsUnread").is_true()
}

/// Why a command that needs the positions does not run under `profile`, or `None` when it may.
pub fn positions_refusal(profile: &Json) -> Option<String> {
    positions_unread(profile).then(|| {
        let name = or_json(profile.get("name"), profile.get("id"));
        format!(
            "gEdit does not yet read the positions of programs for {}.",
            name.as_str().unwrap_or("this dialect")
        )
    })
}

/// Why a command that changes spindle speeds does not run under `profile`, or `None` when it may
/// (`syntax.speedsUnread`, D7.7: a dialect where `S` is not always a speed and gEdit does not
/// tell the two apart yet).
pub fn speeds_refusal(profile: &Json) -> Option<String> {
    profile
        .get("syntax")
        .get("speedsUnread")
        .is_true()
        .then(|| {
            let name = or_json(profile.get("name"), profile.get("id"));
            format!(
                "gEdit does not yet read the spindle speeds of programs for {}.",
                name.as_str().unwrap_or("this dialect")
            )
        })
}

/// One part of a program in the ISO dialect of a Siemens control. The lines are the document's.
struct IsoPart {
    /// The word that says so, as written, and its line: the `G291` above the part, or (`above`)
    /// the first `G290` of the program, below it. `None`, with the first line of the part: the
    /// machine starts in ISO mode and the program has no `G290`.
    code: Option<String>,
    line: i64,
    above: bool,
    /// The lines of the part: from the `G291` on, or from the first line of the program on.
    first: i64,
    last: i64,
    /// The first line with a block or a comment of the ISO dialect; `None` when the part holds
    /// nothing but program ends.
    block: Option<i64>,
}

impl IsoPart {
    fn until(self, last: i64) -> IsoPart {
        IsoPart { last, ..self }
    }
}

/// What a line of an ISO part holds.
#[derive(PartialEq)]
enum Holds {
    Block,
    /// A comment in round brackets and no code.
    Comment,
    /// Nothing, or a block that means the same in both languages: the program end or the return
    /// (`M30`, `M02`, `M17`, `RET`, `M99` without a `P`), a tape mark, a program number.
    Nothing,
}

/// `line` as ISO mode reads it, without the comments in round brackets (nested ones too) and
/// behind a `;`, and whether there is a comment in round brackets.
fn iso_reading(line: &str) -> (String, bool) {
    let (mut code, mut depth, mut bracket) = (String::new(), 0usize, false);
    for c in line.chars() {
        match c {
            ';' if depth == 0 => break,
            '(' => {
                depth += 1;
                bracket = true;
            }
            _ if depth == 0 => code.push(c),
            ')' => {
                depth -= 1;
                if depth == 0 {
                    // A blank for the comment, so that the words beside it do not run together.
                    code.push(' ');
                }
            }
            _ => {}
        }
    }
    (code, bracket)
}

/// `text` behind its skip marks and its block number, upper case.
fn block_text(text: &str) -> String {
    let upper = text.to_ascii_uppercase();
    let mut rest = upper.trim();
    loop {
        if let Some(skipped) = rest.strip_prefix('/') {
            let skipped = skipped.trim_start();
            let level = skipped.strip_prefix(|c: char| c.is_ascii_digit());
            rest = level.unwrap_or(skipped).trim_start();
            continue;
        }
        let number = rest
            .strip_prefix('N')
            .map(|digits| digits.trim_start_matches(|c: char| c.is_ascii_digit()));
        match number {
            Some(behind) if behind.len() + 1 < rest.len() => rest = behind.trim_start(),
            _ => return rest.to_string(),
        }
    }
}

fn holds(line: &str) -> Holds {
    let (code, bracket) = iso_reading(line);
    let block = block_text(&code);
    if block.is_empty() {
        return if bracket {
            Holds::Comment
        } else {
            Holds::Nothing
        };
    }
    let mut chars = block.chars();
    let address = chars.next();
    let number = chars.as_str();
    let is_number = |text: &str| !text.is_empty() && text.chars().all(|c| c.is_ascii_digit());
    let ends = address == Some('M')
        && is_number(number.trim_start())
        && matches!(
            number.trim_start().trim_start_matches('0'),
            "2" | "17" | "30" | "99"
        );
    let named = matches!(address, Some('O' | ':')) && is_number(number);
    if ends || named || block == "RET" || block == "%" {
        Holds::Nothing
    } else {
        Holds::Block
    }
}

/// The codes of `isoMarks` (the entry with `sets.language: "iso"`), and the words of which their
/// block writes one.
fn marks_of(context: &Json) -> Vec<(String, Vec<String>)> {
    let entries = entries_of(context);
    let texts = |list: &Json| -> Vec<String> {
        let items = list.items().iter().filter_map(Json::as_str);
        items.map(str::to_string).collect()
    };
    let mut marks = Vec::new();
    for entry in entries.iter() {
        if entry.sets.get("language").as_str() != Some("iso") {
            continue;
        }
        for mark in entry.json.get("isoMarks").items() {
            let words = texts(mark.get("words"));
            let codes = texts(mark.get("codes")).into_iter();
            marks.extend(codes.map(|code| (code, words.clone())));
        }
    }
    marks
}

/// The words of the block `text` (upper case) up to the first thing that is no letter with a
/// number, no blank and no skip mark, without its number, what stands there, and whether a `C` or
/// `R` with a comma in front is among them (a chamfer or a corner radius).
fn plain_words(text: &str) -> (Vec<(char, &str)>, Option<char>, bool) {
    let mut words = Vec::new();
    let mut corner = false;
    let mut rest = text;
    loop {
        rest = rest.trim_start();
        if let Some(behind) = rest.strip_prefix('/') {
            rest = behind
                .strip_prefix(|c: char| c.is_ascii_digit())
                .unwrap_or(behind);
            continue;
        }
        let behind_comma = rest.strip_prefix(',').map(str::trim_start);
        let behind_comma = behind_comma.filter(|behind| behind.starts_with(['C', 'R']));
        let next = rest.chars().next();
        rest = behind_comma.unwrap_or(rest);
        let first = rest.chars().next();
        let Some(letter) = first.filter(char::is_ascii_uppercase) else {
            return (words, next, corner);
        };
        let number = rest[1..].trim_start();
        let digits = number.strip_prefix(['-', '+']).unwrap_or(number);
        let whole = digits.trim_start_matches(|c: char| c.is_ascii_digit());
        let behind = match whole.strip_prefix('.') {
            Some(behind) => behind.trim_start_matches(|c: char| c.is_ascii_digit()),
            None => whole,
        };
        let written = &number[..number.len() - behind.len()];
        if !written.contains(|c: char| c.is_ascii_digit()) {
            return (words, next, corner);
        }
        corner = corner || behind_comma.is_some();
        if letter != 'N' {
            words.push((letter, written));
        }
        rest = behind;
    }
}

/// Whether a line holds something that the ISO dialect writes and the Siemens language does not:
/// a `#` variable, a comment in round brackets, a program number `O1234`, a G number with decimals,
/// `R` with a number, `,C` or `,R` with a number, or a code of `isoMarks` with one of its words. The
/// same as `marked` in `core/profiles/isoSwitch.ts`, where the pages are given.
fn marked(line: &str, marks: &[(String, Vec<String>)]) -> bool {
    let mut quoted = false;
    for c in line.chars() {
        match c {
            '"' => quoted = !quoted,
            ';' if !quoted => break,
            '#' if !quoted => return true,
            _ => {}
        }
    }
    let text = line.to_ascii_uppercase();
    let (words, stop, corner) = plain_words(&text);
    let call = words.iter().position(|(letter, _)| *letter == 'L');
    match stop {
        // Behind `L10` it holds the values of the call.
        Some('(') => return call.is_none(),
        Some(';') | None => {}
        Some(_) => return false,
    }
    if corner {
        return true;
    }
    words.iter().enumerate().any(|(i, (letter, number))| {
        if *letter == 'O' {
            return i == 0 && number.chars().all(|c| c.is_ascii_digit());
        }
        if *letter == 'R' {
            return true;
        }
        let decimals = number
            .split_once('.')
            .is_some_and(|(_, tail)| !tail.is_empty());
        if *letter == 'G' && decimals {
            return true;
        }
        let code = lex::normalize_code(&format!("{letter}{number}"));
        // `L10 P3 M98`: the P belongs to the call in front.
        call.is_none_or(|call| call > i)
            && marks
                .iter()
                .filter(|(mark, _)| *mark == code)
                .any(|(_, needs)| {
                    let mut others = words.iter().enumerate().filter(|(j, _)| *j != i);
                    others.any(|(_, (other, _))| needs.iter().any(|need| need.starts_with(*other)))
                })
    })
}

/// The level of the block skip in `text`, the part of a block in front of a word: `/` is `/0`.
fn skip_level(text: &[char]) -> Option<char> {
    let slash = text.iter().position(|c| *c == '/')?;
    let next = text[slash + 1..].iter().find(|c| !c.is_whitespace());
    Some(*next.filter(|c| c.is_ascii_digit()).unwrap_or(&'0'))
}

/// A line that starts a program in the ISO dialect.
#[derive(PartialEq)]
enum IsoHead {
    /// It begins with `%`: a tape mark, `%MPF200`.
    Tape,
    /// `O0002`.
    Number,
    /// `:0002`, a main block in the Siemens language.
    Main,
}

fn iso_head(line: &str) -> Option<IsoHead> {
    if !line.contains(['%', ':', 'O', 'o']) {
        return None;
    }
    let block = block_text(&iso_reading(line).0);
    if block.starts_with('%') {
        return Some(IsoHead::Tape);
    }
    let digits = |text: &str| text.starts_with(|c: char| c.is_ascii_digit());
    if let Some(number) = block.strip_prefix(':') {
        return digits(number.trim_start()).then_some(IsoHead::Main);
    }
    let number = block.strip_prefix('O')?.trim_start();
    let behind = number.trim_start_matches(|c: char| c.is_ascii_digit());
    (digits(number) && !behind.trim_start().starts_with(['=', ':'])).then_some(IsoHead::Number)
}

/// The parts of a document in the ISO dialect, in order, and the lines its programs start at
/// (from 1); no parts on a dialect whose database has no such code. The model is the one of
/// `core/profiles/isoSwitch.ts`, where its pages are given; the shared cases are in
/// `tests/fixtures/iso-switch.json`.
///
/// - Behind a `G291` (an entry with `sets.language: "iso"`) and before the next `G290`.
/// - Above the first `G290` of a program that has no `G291` above it, has a code block there and
///   shows a mark of the ISO dialect there ([`marked`]): the control came up in ISO mode. Without
///   a mark it is Siemens code. A program that starts with `PROC` is Siemens code from there.
/// - A skipped `G291` counts, and a skipped `G290` ends no part, unless the `G291` of the part has
///   the same skip level: the control skips both or none.
/// - Round brackets hold a comment in an ISO part, and a code in them switches nothing anywhere.
/// - The start of a program ends the part above it, and the next one is taken for Siemens code.
/// - On a machine that starts in ISO mode (`modal.language` of the profile) every program without a
///   `PROC` is ISO code from its first line to its first `G290`, or as a whole without one. A program
///   may start there with a head of the ISO dialect too ([`iso_head`]): behind a program end, or, where
///   the lines above are Siemens code, anywhere if the head is nothing in that language.
fn iso_parts(context: &Json, lines: &[&String]) -> (Vec<IsoPart>, Vec<i64>) {
    let (mut parts, mut programs) = (Vec::new(), vec![1]);
    let entries = entries_of(context);
    let codes_to = |language: &str| -> Vec<String> {
        entries
            .iter()
            .filter(|entry| entry.sets.get("language").as_str() == Some(language))
            .filter_map(|entry| entry.json.get("code").as_str().map(lex::normalize_code))
            .collect()
    };
    let (iso, native) = (codes_to("iso"), codes_to("native"));
    // The number of each code: a line without one is not read word by word.
    let numbers: Vec<&str> = iso
        .iter()
        .chain(&native)
        .map(|code| code.trim_start_matches(|c: char| !c.is_ascii_digit()))
        .collect();
    let may_switch = |line: &str| numbers.iter().any(|number| line.contains(number));
    let profile = profile_of(context);
    let language = |profile: &Json| profile.get("modal").get("language").as_str() == Some("iso");
    let starts_iso = profile.is_some_and(language);
    if iso.is_empty() || !(starts_iso || lines.iter().any(|line| may_switch(line))) {
        return (parts, programs);
    }
    let Some(Ok(cp)) = profile.map(lex::compile_profile) else {
        return (parts, programs);
    };
    // The words of a block outside round brackets, each with the code it is, as written, and the
    // level of a block skip in front of it.
    let words_of = |text: &str| -> Vec<(String, String, Option<char>)> {
        let mut depth = 0usize;
        let (tokens, _) = lex::tokenize_line(text, &cp, None);
        let chars: Vec<char> = text.chars().collect();
        let mut words = Vec::new();
        for token in tokens {
            let skip = || skip_level(&chars[..token.start]);
            match token.text.as_str() {
                "(" => depth += 1,
                ")" => depth = depth.saturating_sub(1),
                _ if depth > 0 => {}
                _ => match token.kind {
                    Kind::BlockNumber | Kind::Skip | Kind::Comment | Kind::Whitespace => {}
                    Kind::Word => {
                        words.push((lex::normalize_code(&token.text), token.text, skip()))
                    }
                    // `G290(BACK)` without a blank reads as a call of that name.
                    Kind::Call => {
                        let name = token.text.split('(').next().unwrap_or_default().trim();
                        words.push((lex::normalize_code(name), name.to_string(), skip()));
                    }
                    _ => words.push((String::new(), token.text, None)),
                },
            }
        }
        words
    };
    let switches =
        |(code, ..): &(String, String, _)| -> bool { iso.contains(code) || native.contains(code) };
    // The first switch of a document is read in the Siemens language, so one without it ends here.
    if !starts_iso
        && !lines
            .iter()
            .any(|line| may_switch(line) && words_of(line).iter().any(switches))
    {
        return (parts, programs);
    }

    let starts_program = |line: &str| -> bool {
        let chars: Vec<char> = line.chars().collect();
        let patterns = &cp.patterns;
        let mut starts = patterns.header.iter().chain(&patterns.program_start);
        let trimmed = line.trim();
        starts.any(|re| re.search(&chars).is_some_and(|found| found.start() == 0))
            // A tag line of a file with several programs (`<PROG_BEGIN_C1>`).
            || (trimmed.starts_with('<') && trimmed.find('>') == Some(trimmed.len() - 1))
    };
    // Whether the last block above the line with this index holds a program end or a return, in ISO
    // code or in Siemens code.
    let ends_above = |index: usize, iso: bool| -> bool {
        let is_block = |line: &&&String| !block_text(&iso_reading(line).0).is_empty();
        let Some(last) = lines[..index].iter().rev().find(is_block) else {
            return false;
        };
        let words = if iso {
            words_of(&iso_reading(last).0)
        } else {
            words_of(last)
        };
        words.iter().any(|(code, text, _)| {
            let code = if code.is_empty() { text } else { code };
            let chars: Vec<char> = code.chars().collect();
            let mut ends = cp.patterns.program_end.iter();
            // The return of the ISO dialect; the other program ends are in the profile.
            code == "M99" || ends.any(|re| re.search(&chars).is_some())
        })
    };
    // The part that a program behind line `at` starts with, on a machine that starts in ISO mode.
    let start_in_iso = |at: i64| IsoPart {
        code: None,
        line: at + 1,
        above: true,
        first: at + 1,
        last: 0,
        block: None,
    };
    let mut open: Option<IsoPart> = None;
    // The skip level of the `G291` that `open` starts with; `None`: the control reads it always.
    let mut skipped_at: Option<char> = None;
    // Until its first switch, a program may be one the control reads in ISO mode from the start.
    let mut unknown = true;
    if starts_iso && lines.first().is_some_and(|line| !starts_program(line)) {
        open = Some(start_in_iso(0));
        unknown = false;
    }
    let mut first_block: Option<i64> = None;
    let marks = marks_of(context);
    let mut iso_above = false;
    for (index, (line, at)) in lines.iter().zip(1i64..).enumerate() {
        let head = if starts_iso { iso_head(line) } else { None };
        let head = head.filter(|head| {
            // Within ISO code a head changes nothing until the program has ended: `%`, then `O0001`.
            let alone = open.is_none() && *head != IsoHead::Main;
            alone || ends_above(index, open.is_some())
        });
        if head == Some(IsoHead::Tape) || starts_program(line) {
            parts.extend(open.take().map(|part| part.until(at - 1)));
            programs.push(at);
            let block = block_text(line);
            unknown = !block.strip_prefix("PROC").is_some_and(|behind| {
                !behind.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_')
            });
            first_block = None;
            iso_above = false;
            if starts_iso && unknown {
                open = Some(start_in_iso(at));
                skipped_at = None;
                unknown = false;
            }
            continue;
        }
        if head.is_some() {
            // Code can stand behind the number, so the part starts with this line.
            parts.extend(open.take().map(|part| part.until(at - 1)));
            programs.push(at);
            open = Some(start_in_iso(at - 1));
            skipped_at = None;
            unknown = false;
        }
        if may_switch(line) {
            // An ISO block is read without its comments; what is left are words both languages have.
            let words = match open {
                Some(_) => words_of(&iso_reading(line).0),
                None => words_of(line),
            };
            for (code, text, skip) in words {
                if iso.contains(&code) {
                    if open.is_none() {
                        skipped_at = skip;
                        open = Some(IsoPart {
                            code: Some(text),
                            line: at,
                            above: false,
                            first: at,
                            last: 0,
                            block: None,
                        });
                    } else if skip != skipped_at {
                        skipped_at = None;
                    }
                    unknown = false;
                } else if native.contains(&code) {
                    if let Some(part) = open.as_mut().filter(|part| part.code.is_none()) {
                        part.code = Some(text.clone());
                        part.line = at;
                    }
                    if open.is_none() && unknown && iso_above && first_block.is_some() {
                        skipped_at = None;
                        open = Some(IsoPart {
                            code: Some(text),
                            line: at,
                            above: true,
                            // The first line behind the head of the program.
                            first: programs
                                .last()
                                .filter(|_| programs.len() > 1)
                                .map_or(1, |head| head + 1),
                            last: 0,
                            block: first_block,
                        });
                    } else if open.is_none() && skip.is_some() {
                        continue;
                    }
                    if skip.is_none() || skip == skipped_at {
                        parts.extend(open.take().map(|part| part.until(at - 1)));
                    }
                    unknown = false;
                } else if let Some(part) = &mut open {
                    part.block = part.block.or(Some(at));
                }
            }
        } else if let Some(part) = &mut open {
            if part.block.is_none() && holds(line) != Holds::Nothing {
                part.block = Some(at);
            }
            continue;
        }
        if unknown {
            if first_block.is_none() && holds(line) == Holds::Block {
                first_block = Some(at);
            }
            iso_above = iso_above || marked(line, &marks);
        }
    }
    parts.extend(open.map(|part| part.until(lines.len() as i64)));
    (parts, programs)
}

/// The ISO part that keeps the input from being read as Siemens code: the first one of its program
/// that starts in it or above it. It counts above a selection too, because the control reads the
/// selection with what that part left behind. The lines below a selection are read as well, for
/// the `G290` that says that the part above it is ISO code.
fn iso_switch(context: &Json, lines: &[String]) -> Option<IsoPart> {
    let scope = scope_of(context);
    let following = following_lines(context).unwrap_or_default();
    let all: Vec<&String> = scope
        .preceding
        .iter()
        .chain(lines)
        .chain(&following)
        .collect();
    let (parts, programs) = iso_parts(context, &all);
    // `iso_parts` counts from the first line it gets; the lines above may not have been sent.
    let above = scope.preceding.len() as i64;
    let (from, to) = (above + 1, above + lines.len() as i64);
    let start = programs.iter().rev().find(|line| **line <= from).copied();
    let end = programs.iter().find(|line| **line > to).copied();
    let mut part = parts.into_iter().find(|part| {
        part.block.is_some_and(|block| block <= to)
            && start.is_none_or(|start| part.line >= start)
            && end.is_none_or(|end| part.line < end)
    })?;
    part.line += scope.first - from;
    part.block = part.block.map(|block| block + scope.first - from);
    Some(part)
}

/// Lines of the input in the ISO dialect of a Siemens control, in document lines.
pub struct IsoLines {
    pub first: i64,
    pub last: i64,
    /// What says so: `G291 in line 6`.
    pub why: String,
}

impl IsoLines {
    pub fn holds(&self, line: i64) -> bool {
        (self.first..=self.last).contains(&line)
    }

    /// `line 6`, `lines 6 to 9`.
    pub fn text(&self) -> String {
        if self.first == self.last {
            format!("line {}", self.first)
        } else {
            format!("lines {} to {}", self.first, self.last)
        }
    }
}

/// For a command that only shows the program: the lines of its ISO parts ([`iso_parts`]) and of the
/// lines above a selection, which it leaves unread. A part with nothing but a program end is none.
pub fn iso_lines(context: &Json, scope: &Scope, lines: &[String]) -> Vec<IsoLines> {
    let following = following_lines(context).unwrap_or_default();
    let all = scope.preceding.iter().chain(lines).chain(&following);
    let above = scope.first - 1 - scope.preceding.len() as i64;
    let (parts, _) = iso_parts(context, &all.collect::<Vec<_>>());
    let parts = parts.into_iter().filter(|part| part.block.is_some());
    parts
        .map(|part| IsoLines {
            first: part.first + above,
            last: part.last + above,
            why: match part.code {
                Some(code) if part.above => format!("above {code} in line {}", part.line + above),
                Some(code) => format!("{code} in line {}", part.line + above),
                None => "the machine starts in ISO mode".to_string(),
            },
        })
        .collect()
}

/// For Check Program: the first line of the input that stands in an ISO part above the first
/// `G290` of its program, and what to say about it. The switch at a `G291` is a finding of its own.
pub fn iso_above(context: &Json, lines: &[String]) -> Option<(i64, String)> {
    let scope = scope_of(context);
    let first = scope.first;
    let part = iso_switch(context, lines)
        .filter(|part| part.above && (part.code.is_none() || part.line > first))?;
    let text = match &part.code {
        Some(code) => format!("The control reads the blocks above {code} in line {} in its ISO dialect; these checks read them as written for this profile", part.line),
        // The lines above a selection may not have been sent, and a `G290` can stand in them.
        None if scope.fragment && scope.preceding.len() as i64 != first - 1 => return None,
        None => "The machine starts in ISO mode and nothing switches this program to the Siemens language: the control reads all of it in its ISO dialect; these checks read it as written for this profile".to_string(),
    };
    Some((part.block?.max(first), text))
}

/// Why a command that needs the positions does not run over this program, or `None` when it may.
/// A program with a part in the ISO dialect ([`iso_parts`]) is refused as a whole: the blocks of
/// that part are Fanuc-style code, whose words, codes and comments this profile reads as
/// something else (`G04 X2.` is a dwell there, `( … )` a comment). A program changed only up to
/// the switch would be worse than one left alone. The app says it before the form
/// (`core/profiles/isoSwitch.ts`); the shared cases are in `tests/fixtures/iso-switch.json`.
pub fn program_refusal(context: &Json, lines: &[String]) -> Option<String> {
    if let Some(refusal) = profile_of(context).and_then(positions_refusal) {
        return Some(refusal);
    }
    iso_refusal(context, lines, "positions")
}

/// The same refusal for a command that needs something else than the positions: `what` is what
/// it reads (`speeds`). Scale Spindle Speeds has to see every tap, because a tap's feed fits one
/// speed only, and the `G84` of the ISO part is no code of the Siemens language.
pub fn iso_refusal(context: &Json, lines: &[String], what: &str) -> Option<String> {
    let IsoPart {
        code, line, above, ..
    } = iso_switch(context, lines)?;
    let Some(code) = code else {
        return Some(format!("The machine starts in ISO mode and nothing switches this program to the Siemens language, so all of it is in the ISO dialect, and gEdit reads its {what} in the Siemens language only."));
    };
    Some(if above {
        format!("The blocks above {code} in line {line} are written in the ISO dialect, and gEdit reads their {what} in the Siemens language only.")
    } else {
        format!("{code} in line {line} switches this program to the ISO dialect, and gEdit reads its {what} in the Siemens language only.")
    })
}

/// The checks every command makes before it reads a block. `make` builds the form from
/// `(values, profile, context)` or answers the plain text of what is wrong. A failure is the
/// refusal on stderr, with the command's name `script`.
pub fn prepare<'c, P>(
    script: &str,
    context: &'c Json,
    lines: &'c [String],
    make: impl FnOnce(&Json, &Json, &Json) -> Result<P, String>,
) -> Result<Setup<'c, P>, Outcome> {
    let profile = match profile_of(context) {
        Some(profile) => profile,
        None => {
            return Err(Outcome::refused(&format!(
                "{} needs a dialect profile. Run it from gEdit, which puts the profile into the script context.",
                script
            )))
        }
    };
    let cp = match lex::compile_profile(profile) {
        Ok(cp) => cp,
        Err(err) => {
            return Err(Outcome::refused(&format!(
                "{} cannot use this profile: {}",
                script, err
            )))
        }
    };
    let params = match make(as_dict(context.get("params")), profile, context) {
        Ok(params) => params,
        Err(err) => return Err(Outcome::refused(&format!("{}: {}", script, err))),
    };
    Ok(Setup {
        context,
        lines,
        profile,
        cp,
        params,
        codes: entries_of(context),
        scope: scope_of(context),
        open: std::cell::OnceCell::new(),
    })
}

// -- the end ---------------------------------------------------------------------

/// One finding of a run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub line: i64,
    pub severity: String,
    pub message: String,
}

impl Finding {
    pub fn new(line: i64, severity: &str, message: impl Into<String>) -> Finding {
        Finding {
            line,
            severity: severity.to_string(),
            message: message.into(),
        }
    }

    /// `{"line", "severity", "message"}`, in the order Python writes them.
    pub fn to_json(&self) -> Json {
        let mut obj = Obj::new();
        obj.insert("line", Json::Int(self.line));
        obj.insert("severity", Json::from(self.severity.as_str()));
        obj.insert("message", Json::from(self.message.as_str()));
        Json::Obj(obj)
    }
}

/// The findings of a run, at most `limit` of them, so that a huge program cannot flood the
/// panel; the rest are counted. Each command gives its own limit.
#[derive(Clone, Debug)]
pub struct Findings<T = Finding> {
    pub items: Vec<T>,
    pub dropped: usize,
    pub limit: usize,
    /// For each of `items`, whether it stays in a full list ([`Findings::push_kept`]); the places
    /// it does not reach have none of these.
    kept: Vec<bool>,
}

impl<T> Findings<T> {
    pub fn new(limit: usize) -> Findings<T> {
        Findings {
            items: Vec::new(),
            dropped: 0,
            limit,
            kept: Vec::new(),
        }
    }

    /// Lists `item`, or counts it when the list is full.
    pub fn push(&mut self, item: T) {
        if self.items.len() >= self.limit {
            self.dropped += 1;
            return;
        }
        self.items.push(item);
    }

    /// Lists `item` also when the list is full: the last one that was only pushed makes room. For
    /// what a run says of a value it has changed, which the ones it left must not hide.
    pub fn push_kept(&mut self, item: T) {
        self.kept.resize(self.items.len(), false);
        if !self.items.is_empty() && self.items.len() >= self.limit {
            let last = self.items.len() - 1;
            let out = self.kept.iter().rposition(|kept| !kept).unwrap_or(last);
            self.items.remove(out);
            self.kept.remove(out);
            self.dropped += 1;
        }
        self.items.push(item);
        self.kept.push(true);
    }

    /// The first `limit` of `items` (already in the order they are listed); the rest counted.
    pub fn cut(mut items: Vec<T>, limit: usize) -> Findings<T> {
        let dropped = items.len().saturating_sub(limit);
        items.truncate(limit);
        Findings {
            items,
            dropped,
            limit,
            kept: Vec::new(),
        }
    }

    /// `1,234 further findings are not listed.`, with the command's word for them; `None`
    /// when every one is listed.
    pub fn left_out(&self, noun: &str) -> Option<String> {
        (self.dropped != 0).then(|| {
            format!(
                "{} further {} are not listed.",
                thousands(self.dropped as i64),
                noun
            )
        })
    }
}

impl Findings<Finding> {
    pub fn add(&mut self, line: i64, severity: &str, message: impl Into<String>) {
        self.push(Finding::new(line, severity, message));
    }

    /// [`Findings::push_kept`] of a new finding.
    pub fn add_kept(&mut self, line: i64, severity: &str, message: impl Into<String>) {
        self.push_kept(Finding::new(line, severity, message));
    }

    /// The findings, by line; one line keeps its order.
    pub fn in_line_order(&self) -> Vec<Finding> {
        let mut out = self.items.clone();
        out.sort_by_key(|finding| finding.line);
        out
    }
}

/// A feed behind a Sinumerik `G70` or `G71` in a run without a machine: the control reads it in its
/// basic system, a setting of the machine (840D sl/828D Grundlagen, 2013, p. 166-167), so its units
/// are assumed.
#[derive(Clone, Debug)]
pub struct AssumedFeed {
    /// `G70` or `G71`, and its line.
    pub code: String,
    pub code_line: i64,
    /// The feed as written, and the units it was read in.
    pub feed: String,
    pub units: String,
    pub per_rev: bool,
}

impl AssumedFeed {
    /// The finding: `effect` says what is different on a machine in the other units (`{other}`).
    pub fn text(&self, effect: &str) -> String {
        let other = if self.units == "inch" { "mm" } else { "inch" };
        let per = if self.per_rev { "rev" } else { "min" };
        format!(
            "{} (line {}) sets the units of the positions only: the control reads F in the units the \
             machine is set up in. No machine is chosen, so gEdit assumes {units}: {feed} is read as \
             {units}/{per}. On a machine that is set up in {other}, {effect}. To settle it, choose \
             the machine of this program.",
            self.code,
            self.code_line,
            units = self.units,
            feed = self.feed,
            effect = effect.replace("{other}", other),
        )
    }
}

/// How a command words its machine sentence: without a machine, with a machine that does not
/// say how it reads numbers, and the reading it falls back to when the machine's own is not
/// one of the known ones.
#[derive(Clone, Copy, Debug)]
pub struct MachineWords {
    pub none: &'static str,
    pub unset: &'static str,
    pub fallback: Option<&'static str>,
}

/// The machine sentence of the commands that refuse a word they cannot read (Translate,
/// Rotate, Mirror, Expand Drilling Cycles).
pub const REFUSE_WORDS: MachineWords = MachineWords {
    none: "No machine chosen: a word whose reading depends on the machine would refuse the run.",
    unset: "it does not say how it reads numbers, so a word whose reading depends on that would refuse the run",
    fallback: None,
};

fn or_json<'j>(a: &'j Json, b: &'j Json) -> &'j Json {
    if a.truthy() {
        a
    } else {
        b
    }
}

/// How the machine reads a length written without a point, in words, or `None`.
pub fn number_reading(params: &Json, inch: bool) -> Option<String> {
    let number_input = as_dict(params.get("numberInput"));
    let length = as_dict(as_dict(number_input.get("classes")).get("length"));
    let mode = or_json(length.get("mode"), number_input.get("mode")).as_str();
    let unit = or_json(
        length.get(if inch { "incrementInch" } else { "increment" }),
        number_input.get(if inch { "incrementInch" } else { "incrementMm" }),
    )
    .as_str();
    let unit_name = if inch { "inch" } else { "mm" };
    match (mode, unit) {
        (Some("increment"), Some(unit)) => Some(format!(
            "numbers without a point are increments of {} {}",
            unit, unit_name
        )),
        (Some("scale"), Some(unit)) => Some(format!(
            "every number counts in units of {} {}, with or without a point",
            unit, unit_name
        )),
        (Some("calculator"), _) => Some("numbers are read as written".to_string()),
        _ => None,
    }
}

/// The machine, always the last sentence of the message, in the command's `words`; `extra` is
/// a clause of the command's own after the number reading (`X is a diameter`).
pub fn machine_note(machine: &Json, words: &MachineWords, extra: Option<&str>) -> String {
    if machine.get("id").is_null() {
        return words.none.to_string();
    }
    let name = or_json(machine.get("name"), machine.get("id"));
    let params = as_dict(machine.get("params"));
    let mut parts: Vec<String> = Vec::new();
    if as_dict(machine.get("source")).get("numberInput").as_str() == Some("machine") {
        let how = number_reading(params, params.get("units").as_str() == Some("inch"))
            .or_else(|| words.fallback.map(str::to_string));
        if let Some(how) = how.filter(|h| !h.is_empty()) {
            parts.push(how);
        }
    } else {
        parts.push(words.unset.to_string());
    }
    if let Some(extra) = extra {
        parts.push(extra.to_string());
    }
    format!("Machine '{}': {}.", modal::py_str(name), parts.join("; "))
}

/// The run of a selection whose lines above were not sent: nothing is changed
/// (`selection-unprimed`).
pub fn unprimed_envelope(
    text: &str,
    first: i64,
    script: &str,
    note: &str,
    in_force: &str,
    verb: &str,
) -> Json {
    let message = format!(
        "Nothing was changed: this run saw only the selection, from line {}, so what is in force above it is not known. Run {} on the whole program. {}",
        first, script, note
    );
    let mut finding = Obj::new();
    finding.insert("line", Json::Int(first));
    finding.insert("severity", Json::from("error"));
    finding.insert(
        "message",
        Json::Str(format!(
            "The lines above the selection were not available, so {} in force there are not known; nothing was {}.",
            in_force, verb
        )),
    );
    finding.insert("reason", Json::from("selection-unprimed"));
    script::envelope(text, Some(&message), Some(&[Json::Obj(finding)]))
}

/// The run on lines of a data entry without its end code (Fanuc `G10 L52`, no `G11`): nothing
/// is changed, one row at each opening block (`data-entry-open`).
fn unclosed_envelope(text: &str, open: &[Unclosed], note: &str) -> Json {
    let clauses: Vec<String> = open.iter().map(Unclosed::clause).collect();
    let message = format!(
        "Nothing was changed: {}, so gEdit cannot tell where the program goes on. {}",
        clauses.join(", and "),
        note
    );
    let rows: Vec<Json> = open
        .iter()
        .map(|open| {
            let mut finding = Obj::new();
            finding.insert("line", Json::Int(open.line));
            finding.insert("severity", Json::from("error"));
            finding.insert("message", Json::Str(open.refusal()));
            finding.insert("reason", Json::from(data_entry::UNCLOSED));
            Json::Obj(finding)
        })
        .collect();
    script::envelope(text, Some(message.trim_end()), Some(&rows))
}

/// The answer `payload` of a command that may change a program, over `lines`, with the word on a
/// data entry without its end code further down ([`data_entry::Open::ahead`]): a warning at its
/// opening block when the command changed something, and when it left something because the lines
/// below are not known ([`Setup::known_below`]).
pub fn say_open_ahead(open: &data_entry::Open, lines: &[String], payload: Json) -> Json {
    let Some(open) = &open.ahead else {
        return payload;
    };
    let changed = payload.get("text").as_str() != Some(lines.join("\n").as_str());
    let mut rows = payload.get("findings").items().to_vec();
    // A contour of a turning cycle is refused too when its numbers may stand again further down.
    let contours = [Some("roughing-cycle"), Some("lathe-cycle")];
    let waits = |row: &Json| {
        let said = row.get("message").as_str();
        contours.contains(&row.get("reason").as_str())
            || said
                .is_some_and(|said| said.contains("lines below the selection were not available"))
    };
    if !changed && !rows.iter().any(waits) {
        return payload;
    }
    let mut finding = Obj::new();
    finding.insert("line", Json::Int(open.line));
    finding.insert("severity", Json::from("warning"));
    finding.insert("message", Json::Str(open.ahead(changed)));
    finding.insert("reason", Json::from(data_entry::UNCLOSED));
    // The app lists the first rows only: in front of a full list, or at its line.
    let at = if rows.len() < PLANE_MAX_FINDINGS {
        rows.partition_point(|row| {
            row.get("line")
                .as_int()
                .is_none_or(|line| line <= open.line)
        })
    } else {
        0
    };
    rows.insert(at, Json::Obj(finding));
    let mut out = payload.as_obj().cloned().unwrap_or_default();
    out.insert("findings", Json::Arr(rows));
    Json::Obj(out)
}

// ===========================================================================
// 2. The plane run of rotate and mirror
// ===========================================================================

/// The plane rotate and the mill mirror work in (Q4-3).
pub const PLANE: [&str; 2] = ["X", "Y"];

/// The centre word of each axis of the plane.
pub fn centre_word(axis: &str) -> Option<&'static str> {
    path::CENTRE_AXIS
        .iter()
        .find(|(_, known)| *known == axis)
        .map(|(word, _)| *word)
}

/// The most findings a run hands back; the message counts the rest.
pub const PLANE_MAX_FINDINGS: usize = 1000;
/// The tangential arcs, which start in the direction the move before them ends in.
pub const TANGENT_ARCS: [&str; 2] = ["CT", "CTP"];
pub const APPROACH: &str = "APPR";
pub const DEPARTURE: &str = "DEP";

/// What the message calls a refused block, by reason: (one, several).
pub const REASON_LABEL: &[(&str, &str, &str)] = &[
    ("frame", "block in a frame", "blocks in a frame"),
    (
        "coordinate-shift",
        "coordinate setting or shift",
        "coordinate settings or shifts",
    ),
    (
        "intermediate-point",
        "return through an intermediate point",
        "returns through an intermediate point",
    ),
    (
        "machine-distance",
        "machine position written as a distance",
        "machine positions written as distances",
    ),
    (
        "call",
        "subprogram or macro call",
        "subprogram or macro calls",
    ),
    (
        "jump",
        "block a jump or a loop may reach with other settings",
        "blocks a jump or a loop may reach with other settings",
    ),
    (
        "expression",
        "block with a variable or a calculation",
        "blocks with a variable or a calculation",
    ),
    (
        "machine-dependent",
        "block whose reading depends on the machine",
        "blocks whose reading depends on the machine",
    ),
    (
        "distance-assumed",
        "block with an assumed distance mode",
        "blocks with an assumed distance mode",
    ),
    (
        "axis-unwritten",
        "block with an axis not written yet",
        "blocks with an axis not written yet",
    ),
    (
        "position-unknown",
        "block whose start is not known",
        "blocks whose start is not known",
    ),
    (
        "unknown-code",
        "block with an unknown code",
        "blocks with an unknown code",
    ),
    (
        "word-unknown",
        "block with a word gEdit cannot place",
        "blocks with a word gEdit cannot place",
    ),
    (
        "rotary-word",
        "block with a rotary axis away from 0",
        "blocks with a rotary axis away from 0",
    ),
    (
        "counter-spindle-y",
        "block with a move along Y",
        "blocks with a move along Y",
    ),
    (
        "rotary-turned",
        "block with a turned rotary axis",
        "blocks with a turned rotary axis",
    ),
    (
        "shift-increment",
        "incremental move after a shift",
        "incremental moves after a shift",
    ),
    (
        "selection-inside",
        "block cut by the selection",
        "blocks cut by the selection",
    ),
    (
        "selection-mode",
        "block under a direction or side set above the selection",
        "blocks under a direction or side set above the selection",
    ),
    (
        "cycle-not-reviewed",
        "cycle not reviewed",
        "cycles not reviewed",
    ),
    (
        "cycle-probe",
        "probe move while a drilling cycle is in force",
        "probe moves while a drilling cycle is in force",
    ),
    (
        "cycle-position",
        "cycle with positions of its own",
        "cycles with positions of their own",
    ),
    (
        "cycle-angle",
        "cycle with an angle or a corner of its own",
        "cycles with an angle or a corner of their own",
    ),
    (
        "cycle-plane",
        "cycle outside the XY plane",
        "cycles outside the XY plane",
    ),
    (
        "fk-contour",
        "free contour (FK) block",
        "free contour (FK) blocks",
    ),
    (
        "arc-tangential",
        "tangential arc or arc through a point",
        "tangential arcs or arcs through a point",
    ),
    (
        "arc-unsupported",
        "arc gEdit cannot compute",
        "arcs gEdit cannot compute",
    ),
    (
        "swap-unknown",
        "direction or side with no opposite code",
        "directions or sides with no opposite code",
    ),
    (
        "arc-check",
        "arc off its radius after rounding",
        "arcs off their radius after rounding",
    ),
    (
        "resolution",
        "word that does not fit its form",
        "words that do not fit their form",
    ),
    (
        "pole-unknown",
        "move around a pole that is not known",
        "moves around a pole that is not known",
    ),
    (
        "plane",
        "block outside the working plane",
        "blocks outside the working plane",
    ),
    (
        "lathe-rotate",
        "block of a turning program",
        "blocks of a turning program",
    ),
    (
        "lathe-x-mirror",
        "block of a turning program",
        "blocks of a turning program",
    ),
    (
        "mill-z-mirror",
        "block of a milling program",
        "blocks of a milling program",
    ),
    ("thread", "thread block", "thread blocks"),
    (
        "roughing-cycle",
        "roughing cycle block",
        "roughing cycle blocks",
    ),
    ("lathe-cycle", "turning cycle block", "turning cycle blocks"),
    ("single-pass-taper", "taper pass", "taper passes"),
    (
        "chamfer-sign",
        "chamfer or corner round whose sign sets the next move",
        "chamfers or corner rounds whose sign sets the next move",
    ),
    (
        "selection-start",
        "first move of the selection that would miss the moved path",
        "first moves of the selection that would miss the moved path",
    ),
];

/// The ids of the refusals of the run itself, beside [`geom::REASONS`].
pub const PLANE_RUN_REASONS: [&str; 1] = ["selection-start"];

/// A number of the form (`0` when it is left empty); the text of a number is read as written.
pub fn number_param(values: &Json, key: &str, label: &str) -> Result<Decimal, String> {
    let raw = values.get(key);
    let refuse = || format!("{}: {} is not a number.", label, py_repr(raw));
    let value = match raw {
        Json::Null => return Ok(Decimal::zero()),
        Json::Str(text) if text.is_empty() => return Ok(Decimal::zero()),
        Json::Bool(_) => return Err(refuse()),
        Json::Int(number) => Decimal::from_int(*number),
        Json::Float(number) => {
            if !number.is_finite() {
                return Err(refuse());
            }
            Decimal::parse(&float_repr(*number)).ok_or_else(refuse)?
        }
        Json::Str(text) => {
            Decimal::parse(&lex::py_strip(text).replace(',', ".")).ok_or_else(refuse)?
        }
        _ => return Err(refuse()),
    };
    Decimal::parse(&trim(&value)).ok_or_else(refuse)
}

/// `None` for "as written", else the decimals a rounded word with a point gets (3 or 4).
pub fn plane_decimals_param(values: &Json) -> Result<Option<i64>, String> {
    let raw = values.get("decimals");
    match raw {
        Json::Null => return Ok(None),
        Json::Str(text) if text.is_empty() || text == "keep" => return Ok(None),
        Json::Int(number) if *number == 3 || *number == 4 => return Ok(Some(*number)),
        Json::Str(text) => {
            let text = lex::py_strip(text);
            if text == "3" || text == "4" {
                return Ok(text.parse().ok());
            }
        }
        _ => {}
    }
    Err(format!(
        "Decimal places: {} is not 'keep', 3 or 4.",
        py_repr(raw)
    ))
}

/// The place of each reason in the order the findings and the message use: the reasons of
/// [`geom`], then the run's own.
pub fn reason_order(reason: &str) -> usize {
    if let Some(place) = geom::reason_order(reason) {
        return place;
    }
    let count = geom::REASONS.len();
    match PLANE_RUN_REASONS.iter().position(|r| *r == reason) {
        Some(place) => count + place,
        None => count + PLANE_RUN_REASONS.len(),
    }
}

fn run_text<'r>(run_reasons: &'r [(&'r str, &'r str)], reason: &str) -> Option<&'r str> {
    run_reasons
        .iter()
        .find(|(known, _)| *known == reason)
        .map(|(_, text)| *text)
}

/// A refusal or an information row as a finding (`geom::finding_of`, and the run's own
/// reasons).
pub fn finding_of(item: &Refusal, run_reasons: &[(&str, &str)]) -> Result<Json, String> {
    let other = geom::way_text(item);
    if let Some(text) = run_text(run_reasons, &item.reason) {
        let text = other.as_deref().unwrap_or(text);
        let mut out = Obj::new();
        out.insert("line", Json::Int(item.line));
        out.insert("severity", Json::from("error"));
        out.insert("message", Json::Str(format!("{}: {}.", item.written, text)));
        out.insert("reason", Json::Str(item.reason.clone()));
        return Ok(Json::Obj(out));
    }
    geom::finding_of(item)
}

/// One line of the scope: what refuses it, what is noted, and the edits that change it.
#[derive(Clone, Debug)]
pub struct RunBlock {
    pub line: i64,
    pub index: usize,
    pub text: String,
    pub refusals: Vec<Refusal>,
    pub notes: Vec<Refusal>,
    /// `(start, end, text)` in the line, by characters.
    pub edits: Vec<(usize, usize, String)>,
    pub words: i64,
    pub added: i64,
    pub swaps: i64,
    pub rounded: i64,
    pub helix: bool,
    pub arc: bool,
}

impl RunBlock {
    pub fn new(line: i64, index: usize, text: &str) -> RunBlock {
        RunBlock {
            line,
            index,
            text: text.to_string(),
            refusals: Vec::new(),
            notes: Vec::new(),
            edits: Vec::new(),
            words: 0,
            added: 0,
            swaps: 0,
            rounded: 0,
            helix: false,
            arc: false,
        }
    }

    pub fn refuse(&mut self, reason: &str, written: &str, detail: &str) {
        if self.refusals.iter().all(|r| r.reason != reason) {
            self.refusals
                .push(Refusal::new(self.line, reason, written, detail));
        }
    }
}

/// The form of a plane run (rotate's and mirror's `Params`).
pub trait PlaneParams {
    fn op(&self) -> Op;
    fn headline(&self) -> String;
    fn verb(&self) -> String;
    /// The decimals a rounded word with a point gets; `None` keeps the word's own.
    fn decimals(&self) -> Option<i64>;
}

/// Every place a move may start from, before a block has written one.
fn anywhere() -> BTreeSet<String> {
    ["X", "Y", "Z", "pole"].map(str::to_string).into()
}

fn arc_event(step: &Step) -> bool {
    step.events
        .iter()
        .any(|e| matches!(e, path::Event::Unknown(u) if u.kind == "arc"))
}

fn code_head(code: &Json) -> String {
    modal::py_str(code)
        .split(' ')
        .next()
        .unwrap_or("")
        .to_string()
}

/// A block behind which the text does not give where an axis stands.
#[derive(Clone)]
struct Opened {
    line: i64,
    text: String,
    /// Several ways to the block bring the tool to different points.
    meets: bool,
    /// The block probes (`TCH PROBE 0.1 X+5`): the tool moves, and gEdit does not read where to.
    probes: bool,
}

/// A block that takes the tool down along Z, or drills, at a point of the plane that the run does
/// not move.
struct Fall {
    line: i64,
    says: Says,
    /// The block itself cuts.
    own: bool,
    /// So it does, or a cut starts at its point.
    cuts: bool,
    /// The highest the tool can stand in front of it.
    from: Option<Decimal>,
    /// Where it stands behind it, as far as the walk has come.
    stand: Stand,
    /// A block behind it moves the plane, and takes an axis from that point.
    goes_on: Option<bool>,
}

/// What a [`Fall`] leads to.
enum Says {
    /// The reason and the detail of a refusal.
    Refuses(&'static str, String),
    /// The text does not give the point: the warning about it, and what left it open.
    Warns(Option<Opened>),
}

/// The lowest the tool can stand.
#[derive(Clone, Debug)]
enum Place {
    At(Decimal),
    /// At a reference point.
    Home,
    Unknown,
}

#[derive(Clone, Debug)]
struct Stand {
    place: Place,
    /// Since the fall there was another tool, table position or zero: the heights do not compare.
    changed: bool,
}

impl Stand {
    fn new(at: Option<Decimal>) -> Stand {
        Stand {
            place: at.map_or(Place::Unknown, Place::At),
            changed: false,
        }
    }

    /// Behind this block.
    fn behind(&self, trace: &Trace) -> Stand {
        let same = trace.rig == Rig::Same;
        let to = match (&trace.lift, &self.place) {
            (Lift::To(to), _) => Place::At(to.clone()),
            (Lift::Home, _) | (Lift::Keeps, Place::Home) => Place::Home,
            (Lift::Keeps, here) if same => here.clone(),
            (Lift::By(by), Place::At(here)) if same => Place::At(here.add(by, D28)),
            _ => Place::Unknown,
        };
        let place = match (to, &self.place) {
            (to, _) if !trace.optional => to,
            (Place::At(to), Place::At(here)) if to >= *here => Place::At(here.clone()),
            (Place::At(to), Place::At(_) | Place::Home) => Place::At(to),
            (Place::Home, here) => here.clone(),
            _ => Place::Unknown,
        };
        Stand {
            place,
            changed: self.changed || !same,
        }
    }

    /// Not lower than the tool stood in front of the fall.
    fn is_back(&self, from: &Option<Decimal>) -> bool {
        match &self.place {
            Place::At(here) => !self.changed && from.as_ref().is_some_and(|from| here >= from),
            Place::Home => true,
            Place::Unknown => false,
        }
    }

    /// For a map: equal heights give equal keys.
    fn key(&self) -> (u8, String, bool) {
        let (place, at) = match &self.place {
            Place::At(at) => (0, height_key(at)),
            Place::Home => (1, String::new()),
            Place::Unknown => (2, String::new()),
        };
        (place, at, self.changed)
    }
}

fn height_key(height: &Decimal) -> String {
    height.normalize(D28).to_plain()
}

/// How a block takes the tool down at the point of the plane where it stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Falling {
    No,
    /// At rapid, to a height.
    Rapid,
    /// At feed, to a height above the lowest the tool has been at there.
    Free,
    /// Into the part.
    Cuts,
}

/// One walk over the scope with the path tracker: every block judged and rewritten in memory;
/// the text is written only when nothing refused (Q4-1).
pub struct PlaneRun<'a, P: PlaneParams> {
    pub context: &'a Json,
    pub cp: &'a CompiledProfile,
    /// The run frame's code entries.
    pub entries: Rc<CodeEntries<'a>>,
    pub params: &'a P,
    pub run_reasons: &'a [(&'a str, &'a str)],
    pub op: Op,
    pub name: &'static str,
    pub exact: bool,
    pub lathe_z: bool,
    pub swapping: bool,
    pub both: bool,
    pub identity: bool,
    pub tracker: PathTracker<'a>,
    pub profile: &'a Json,
    pub machine: Json,
    pub selection: bool,
    pub blocks: Vec<RunBlock>,
    pub arc_pairs: Vec<String>,
    pub side_pairs: Vec<String>,
    pub first: i64,
    pub continued_at_start: bool,
    pub inherited_comp: Option<(String, &'a Json)>,
    pub inherited_arc: Option<&'a Json>,
    pub outside: bool,
    pub pass_axes: BTreeSet<String>,
    pub computed: BTreeSet<String>,
    /// The first blocks of two-block roughing cycles still waiting for their second block:
    /// (the block's index, its refusal if none comes, the codes it writes).
    pub first_blocks: Vec<(usize, Refusal, Vec<Json>)>,
    pub approach: Option<usize>,
    pub join: Option<(usize, String)>,
    /// What is in force on the ways that do not follow the text.
    in_force: InForce<'a>,
    /// The last line of the scope.
    last: i64,
    /// The codes above the selection that the database does not know, and their lines.
    unknown_above: Vec<(String, i64)>,
    /// The axes (and `pole`) on which the tool may stand somewhere else than in written order,
    /// because another way comes to this block and no block since has written them.
    elsewhere: BTreeSet<String>,
    /// Where that way comes from, for a message.
    elsewhere_from: String,
    /// The axes of `elsewhere` that stand where they stand in written order, as long as each of
    /// these lines of the selection leaves them there.
    returns: BTreeMap<String, (BTreeSet<i64>, Decimal)>,
    /// The blocks that were turned because of that, to be judged when every line is read.
    returned: Vec<(usize, String, BTreeSet<i64>, Decimal)>,
    /// On every such way the run moves the point the tool stands at too: it lies on the mirror line
    /// or in the centre, or a block of the selection writes it.
    carried: bool,
    /// While the tool may still stand where the lines above the selection left it: the mark of the
    /// `/` blocks that have moved it, and the axes that are open only because of them.
    moved_under: Option<String>,
    skipped: BTreeSet<String>,
    /// The first changed block that runs another way if its program starts again, and the warning.
    starts_again: Option<(i64, String)>,
    /// The changed path may come to this block from another point than the written order gives: a
    /// `/` block, a jump or a loop stands between. A word that is left out because the tool stands
    /// at its value has to be written then.
    loose: bool,
    /// By axis: the last block of the selection that a loop or a jump of the selection goes back to,
    /// and where the axis stands there in written order. No block since has written it.
    passes: BTreeMap<&'static str, (i64, Decimal)>,
    /// The blocks that got the word of an axis they did not have.
    added_at: BTreeSet<(i64, &'static str)>,
    /// The first block whose moves start from a point that the text does not give, so nobody can say
    /// that the run misses it.
    start_unwritten: Option<(i64, Option<Opened>)>,
    /// By axis of the plane: the block that left it at a point the text does not give.
    opened: BTreeMap<&'static str, Opened>,
    /// Where the tool stood in front of a cycle that has moved it to a point the text does not give,
    /// and the line of the cycle.
    beside: BTreeMap<&'static str, (Decimal, String)>,
    /// The axes of the plane that a return (`G28 X0.`) has taken to a point of the machine, while
    /// no block since has written them.
    homed: BTreeSet<&'static str>,
    /// The axes of the plane that a block above has written.
    seen: BTreeSet<&'static str>,
    /// The axes of the plane that stand at a known point behind the block above.
    placed: BTreeSet<&'static str>,
    /// The positions behind the lines above the selection, while the program has other ways.
    above: Vec<Rc<Positions>>,
    above_from: i64,
    /// The words above the selection that may have moved an axis gEdit cannot place, by letter.
    unplaced_above: BTreeMap<String, (String, i64)>,
    /// The work coordinate system in force, where the text gives it.
    system: Option<String>,
    /// A shift of the zero point is in force.
    shifted: bool,
    /// The axes whose value was written under another zero point, and the block that changed it.
    old_zero: BTreeMap<&'static str, String>,
    /// By line: the axes a block uses and does not write, and those it surely writes, for a jump
    /// back behind another zero point.
    zero_uses: Vec<(i64, Vec<&'static str>, Vec<&'static str>)>,
    /// The last block that sets the zero point.
    zero_line: Option<(i64, String)>,
    /// The lines the program also comes to from somewhere else than the line above.
    met: HashSet<i64>,
    /// The last block above the selection that writes X or Y.
    plane_above: Option<geom::PlaneAbove>,
    /// The first move behind the selection takes its start from the changed end: its line and the
    /// warning.
    behind: Option<(i64, String)>,
    /// The way down in front of the first X and Y ([`PlaneRun::falling`]), until the run knows whether
    /// a cut starts there.
    falls: Vec<Fall>,
    /// The highest the tool can stand in written order, where the text gives it.
    height: Option<Decimal>,
    /// The tool has been at this height or lower since it came to the point of the plane where it
    /// stands.
    floor: Option<Decimal>,
    drill: Drill,
    /// The block changes the zero point.
    zero_here: bool,
    /// The offsets in force, while the height is followed.
    kept: Kept,
    /// The whole program has one zero point: selecting it again is no change.
    one_zero: bool,
    /// What each block above the selection and in it does to the height, while the program has other
    /// ways.
    traces: Vec<Trace>,
    /// Reads a block the walk has not come to yet ([`PlaneRun::trace_of`]).
    aside: RefCell<Option<Box<PathTracker<'a>>>>,
    /// The lines of the selection, while the program has other ways.
    texts: Vec<String>,
    /// How the block moves the tool in the plane.
    across: Across,
    /// The block above the selection that set or shifted the coordinate system, and its line.
    shift_above: Option<(String, i64)>,
    /// [`Setup::known_below`].
    known_below: Option<Vec<String>>,
}

impl<'a, P: PlaneParams> PlaneRun<'a, P> {
    pub fn new(
        context: &'a Json,
        cp: &'a CompiledProfile,
        entries: Rc<CodeEntries<'a>>,
        params: &'a P,
        run_reasons: &'a [(&'a str, &'a str)],
    ) -> PlaneRun<'a, P> {
        let op = params.op();
        let name = geom::op_name(&op);
        let exact = geom::is_exact(&op);
        let lathe_z = matches!(op, Op::LatheZMirror(_));
        let swapping = name == "mirror" || name == "lathe-z-mirror";
        let both = name == "rotate" || (name == "mirror" && !exact);
        let degrees = match &op {
            Op::Rotate(rotate) => rotate.degrees.clone(),
            Op::Mirror(mirror) => mirror.degrees.clone(),
            _ => Decimal::zero(),
        };
        let identity = name == "rotate" && geom::rem_360(&degrees).is_zero();
        let mut tracker = PathTracker::with_entries(context, cp, Rc::clone(&entries), false, true);
        geom::ensure_data(&mut tracker);
        let profile = tracker.profile;
        let machine = machine::machine_params(context);
        let selection = as_dict(context.get("input")).get("scope").as_str() == Some("selection");
        PlaneRun {
            context,
            cp,
            entries,
            params,
            run_reasons,
            op,
            name,
            exact,
            lathe_z,
            swapping,
            both,
            identity,
            tracker,
            profile,
            machine,
            selection,
            blocks: Vec::new(),
            arc_pairs: Vec::new(),
            side_pairs: Vec::new(),
            first: 1,
            continued_at_start: false,
            inherited_comp: None,
            inherited_arc: None,
            outside: false,
            pass_axes: BTreeSet::new(),
            computed: BTreeSet::new(),
            first_blocks: Vec::new(),
            approach: None,
            join: None,
            in_force: InForce::default(),
            last: i64::MAX,
            unknown_above: Vec::new(),
            elsewhere: BTreeSet::new(),
            elsewhere_from: String::new(),
            returns: BTreeMap::new(),
            returned: Vec::new(),
            carried: false,
            moved_under: None,
            skipped: BTreeSet::new(),
            starts_again: None,
            loose: false,
            passes: BTreeMap::new(),
            added_at: BTreeSet::new(),
            start_unwritten: None,
            opened: BTreeMap::new(),
            beside: BTreeMap::new(),
            homed: BTreeSet::new(),
            seen: BTreeSet::new(),
            placed: BTreeSet::new(),
            above: Vec::new(),
            above_from: 0,
            system: None,
            shifted: false,
            old_zero: BTreeMap::new(),
            zero_uses: Vec::new(),
            zero_line: None,
            met: HashSet::new(),
            plane_above: None,
            behind: None,
            falls: Vec::new(),
            height: None,
            floor: None,
            drill: Drill::default(),
            zero_here: false,
            kept: Kept::default(),
            one_zero: false,
            traces: Vec::new(),
            aside: RefCell::new(None),
            texts: Vec::new(),
            across: Across::No,
            shift_above: None,
            known_below: None,
            unplaced_above: BTreeMap::new(),
        }
    }

    // -- the walk ---------------------------------------------------------------

    pub fn walk(
        &mut self,
        preceding: &[String],
        lines: &[String],
        first: i64,
    ) -> Result<(), String> {
        let mut state: Option<LineState> = None;
        let mut named_outside: Option<Numbers> = None;
        if self.lathe_z {
            let following = if self.selection {
                self.known_below.take()
            } else {
                Some(Vec::new())
            };
            let ranges = geom::data_of(&self.tracker).ranges.clone();
            let numbers = block_numbers(
                self.cp,
                preceding,
                lines,
                first,
                following.as_deref().unwrap_or(&[]),
                &ranges,
            );
            let scope: Vec<(String, Vec<i64>)> = if following.is_some() {
                numbers.scope.clone()
            } else {
                Vec::new()
            };
            geom::set_block_numbers(&mut self.tracker, &scope, &numbers.outside);
            named_outside = Some(numbers);
        }
        let start = first - preceding.len() as i64;
        self.above_from = start;
        self.first = first;
        self.last = first + lines.len() as i64 - 1;
        for (i, text) in preceding.iter().enumerate() {
            let (next, step) = self.tracker.line(text, start + i as i64, state, false);
            state = Some(next);
            geom::observe(&step, &mut self.tracker);
            self.note_zero(&step);
            self.settle_zero(&step);
            let calls = !height::only_calculates(&step, &self.tracker) && self.leave(&step, text);
            self.follow_height(&step, calls);
            if self.selection {
                self.note_opened(&step, text);
                let code = geom::unknown_code(&step, &self.tracker);
                self.unknown_above
                    .extend(code.map(|code| (code, step.line)));
                for (axis, word, zero) in geom::unplaced_axes(&step, &self.tracker) {
                    if zero {
                        self.unplaced_above.remove(&axis);
                    } else {
                        self.unplaced_above.insert(axis, (word, step.line));
                    }
                }
                match geom::shift_in(&step, &self.tracker) {
                    Some(true) => self.shift_above = Some((quote(text), step.line)),
                    Some(false) => self.shift_above = None,
                    None => {}
                }
                if let Some(from) = self.in_force.arrives(step.line, i64::MAX, i64::MAX) {
                    self.note_elsewhere(&step, from);
                }
                let plane: &[&str] = if self.lathe_z { &["Z"] } else { &PLANE };
                geom::follow_plane(&mut self.plane_above, &step, &self.tracker);
                if step.reads.iter().any(|read| plane.contains(&&*read.axis)) {
                    // A block this run does not change moves the tool on from there.
                    self.carried = false;
                }
                self.settle_elsewhere(&step);
                if !self.in_force.is_plain() {
                    self.above.push(step.after.clone());
                }
            }
        }
        if self.selection {
            self.prime_selection(state, first);
        }
        if self.has_ways() {
            self.texts = lines.to_vec();
        }
        for (index, text) in lines.iter().enumerate() {
            let number = first + index as i64;
            let (next, step) = self.tracker.line(text, number, state, true);
            state = Some(next);
            if self.selection && !self.in_force.is_plain() {
                self.above.push(step.after.clone());
            }
            self.note_zero(&step);
            let mut block = self.judge(&step, index, text)?;
            self.name_mover(&step, &mut block);
            self.settle_zero(&step);
            geom::note_tool(&mut self.plane_above, &step, &self.tracker);
            self.blocks.push(block);
            let calls = !height::only_calculates(&step, &self.tracker) && self.leave(&step, text);
            self.follow_height(&step, calls);
            if self.selection {
                self.note_opened(&step, text);
            }
        }
        self.end_first_blocks();
        self.settle_falls();
        if let Some(numbers) = named_outside {
            if !numbers.named.is_empty() {
                self.end_contours(&numbers);
            }
        }
        if self.selection && !self.blocks.is_empty() {
            self.settle_returned();
            self.end_selection(state);
            self.settle_ways();
            self.look_behind(state);
        }
        Ok(())
    }

    /// Keeps the block that leaves an axis at a point the text does not give.
    fn note_opened(&mut self, step: &Step<'a>, text: &str) {
        if modal::program_start_of(text, self.cp).is_some() {
            self.homed.clear();
        }
        let interp = &self.tracker.interp;
        let probes = step.unknown_codes.iter().any(|code| interp.probes(code));
        for axis in PLANE {
            let codes = || {
                let entries = step.entries.iter();
                entries.map(|(entry, _, _)| self.entries.of(entry))
            };
            let mut homes = codes().flat_map(|entry| entry.sets.get("home").items());
            let machine = step.kind == "machine" && step.moves.iter().any(|(at, _)| at == axis);
            if machine || homes.any(|home| home.as_str() == Some(axis)) {
                self.homed.insert(axis);
            } else if codes().any(|entry| entry.calls())
                || step.reads.iter().any(|read| read.axis == axis)
            {
                self.homed.remove(axis);
            }
            if step.reads.iter().any(|read| read.axis == axis) {
                self.seen.insert(axis);
            }
            if self.tracker.geo_pos(axis).is_some() {
                self.opened.remove(axis);
                self.placed.insert(axis);
                continue;
            }
            // Known behind the block above and not in front of this one: several ways meet here.
            let before = path::position(&step.before, axis).is_some();
            if self.placed.remove(axis) || before || probes {
                let opened = Opened {
                    line: step.line,
                    text: quote(text),
                    meets: !before && !probes,
                    probes,
                };
                self.opened.insert(axis, opened);
            }
        }
    }

    /// The program also comes to the block from line `from`, which this selection does not hold.
    fn note_elsewhere(&mut self, step: &Step<'a>, from: i64) {
        // What is open behind an earlier way stays open.
        let known = std::mem::replace(&mut self.elsewhere, anywhere());
        let plane: &[&str] = if self.lathe_z { &["Z"] } else { &PLANE };
        let open = plane.iter().any(|axis| known.contains(*axis));
        self.elsewhere_from = self.in_force.origin(from);
        self.carried = (self.carried || !open) && self.stands_moved(step);
        for axis in ["X", "Y", "Z"] {
            if known.contains(axis) {
                self.returns.remove(axis);
            } else if let Some((lines, here)) = self.stands_as_above(step, axis) {
                if lines.is_empty() {
                    self.elsewhere.remove(axis);
                } else {
                    self.returns.insert(axis.to_string(), (lines, here));
                }
            } else {
                self.returns.remove(axis);
            }
        }
    }

    /// Where a line above the selection leaves an axis.
    fn left_at(&self, line: i64, axis: &str) -> Option<&Decimal> {
        let place = line - self.above_from;
        let positions = self.above.get(usize::try_from(place).ok()?)?;
        path::position(positions, axis)
    }

    /// On every other way to the block the program has the axis at the value the lines above it
    /// give, as long as the lines this returns, which stand in the selection, leave it there too.
    fn stands_as_above(&self, step: &Step<'a>, axis: &str) -> Option<(BTreeSet<i64>, Decimal)> {
        let here = path::position(&step.before, axis)?;
        let bounds = (self.first, self.last);
        // The positions of the program, not of the changed one: no word this run adds counts.
        let none = BTreeSet::new();
        let sources = self
            .in_force
            .stands(step.line, axis, bounds, false, &none)?;
        let same = |line: &i64| self.left_at(*line, axis).is_some_and(|at| at == here);
        let same = !sources.start && !sources.by && sources.outside.iter().all(same);
        same.then(|| (sources.inside, here.clone()))
    }

    /// The blocks that were turned because a loop brings an axis back, where it does not.
    fn settle_returned(&mut self) {
        for (at, axis, lines, here) in std::mem::take(&mut self.returned) {
            let back = |line: &i64| self.left_at(*line, &axis) == Some(&here);
            if !lines.iter().all(back) {
                self.refuse_at(at, "position-unknown", &axis);
            }
        }
    }

    /// On every other way to the block the tool stands where the run moves it to: in a point it
    /// writes itself, or in one that stays where it is.
    fn stands_moved(&self, step: &Step<'a>) -> bool {
        let axes: &[&str] = if self.lathe_z { &["Z"] } else { &PLANE };
        let units = self.units_of(step);
        // The values each axis can have, and whether a block outside the selection gives it. Two
        // values stand for all that a block of the selection can write.
        let mut points: Vec<Vec<(&str, Decimal, bool)>> = vec![Vec::new()];
        for axis in axes {
            let bounds = (self.first, self.last);
            let sources = self
                .in_force
                .stands(step.line, axis, bounds, self.both, &self.added_at);
            let Some(sources) = sources.filter(|sources| !sources.start) else {
                return false;
            };
            let mut values: Vec<(Decimal, bool)> = Vec::new();
            if !sources.inside.is_empty() {
                values.push((Decimal::zero(), false));
                values.push((Decimal::from_int(1000), false));
            }
            for line in &sources.outside {
                let Some(value) = self.left_at(*line, axis) else {
                    return false;
                };
                let value = (in_units(&self.tracker, axis, value, &units), true);
                if !values.contains(&value) {
                    values.push(value);
                }
            }
            if values.is_empty() || points.len() * values.len() > 256 {
                return false;
            }
            let before = std::mem::take(&mut points);
            for (value, outside) in &values {
                for point in &before {
                    let mut point = point.clone();
                    point.push((axis, value.clone(), *outside));
                    points.push(point);
                }
            }
        }
        // What an outside block gives has to stay where it is, wherever the other axis stands. A
        // block that gets both words leaves both axes inside.
        let mixed = |point: &Vec<(&str, Decimal, bool)>| {
            self.both && point.iter().any(|(_, _, outside)| *outside != point[0].2)
        };
        points.iter().filter(|point| !mixed(point)).all(|point| {
            let mut map = OrdMap::new();
            for (axis, value, _) in point {
                map.insert(axis, value.clone());
            }
            let moved = geom::transform_vector("point", &map, &self.op);
            moved.is_ok_and(|(to, _)| {
                let mut outside = point.iter().filter(|(_, _, outside)| *outside);
                outside.all(|(axis, value, _)| to.get(axis).is_none_or(|to| !differs(to, value)))
            })
        })
    }

    /// The tool stands before the block at a known point that the run does not move: on the mirror
    /// line or in the centre.
    fn stays(&self, step: &Step<'a>) -> bool {
        if self.lathe_z || PLANE.iter().any(|axis| self.elsewhere.contains(*axis)) {
            return false;
        }
        let units = self.units_of(step);
        let mut point = OrdMap::new();
        for axis in PLANE {
            let Some(value) = self.start(step, axis, &units) else {
                return false;
            };
            point.insert(axis, value);
        }
        let moved = geom::transform_vector("point", &point, &self.op);
        moved.is_ok_and(|(to, _)| {
            let same =
                |(axis, from): (&str, &Decimal)| to.get(axis).is_none_or(|to| !differs(to, from));
            point.iter().all(same)
        })
    }

    /// The run leaves the axis as it is, wherever the tool stands.
    fn keeps(&self, axis: &str) -> bool {
        let points = [(0, 0), (1000, 0), (0, 1000)];
        points.iter().all(|(x, y)| {
            let mut point = OrdMap::new();
            point.insert("X", Decimal::from_int(*x));
            point.insert("Y", Decimal::from_int(*y));
            let moved = geom::transform_vector("point", &point, &self.op);
            let same = |to: &OrdMap<Decimal>| {
                let pair = to.get(axis).zip(point.get(axis));
                pair.is_some_and(|(to, from)| !differs(to, from))
            };
            moved.is_ok_and(|(to, _)| same(&to))
        })
    }

    /// A word this run has added is an absolute one: in a loop of the selection the axis has to
    /// stand there on every pass. Rotate asks that for every block ([`geom::needs`]).
    fn settle_added(
        &mut self,
        step: &Step<'a>,
        roles: &[WordRole<'a>],
        block: &mut RunBlock,
        written: &str,
    ) {
        if self.selection && !self.both && self.tracker.joins.contains(&step.line) {
            for axis in PLANE {
                self.passes.remove(axis);
                if let Some(here) = path::position(&step.before, axis) {
                    self.passes.insert(axis, (step.line, here.clone()));
                }
            }
        }
        for axis in PLANE {
            let mut words = roles
                .iter()
                .filter(|role| role.axis.as_deref() == Some(axis));
            let added = block.added > 0
                && words.all(|role| !matches!(role.role, "point" | "cycle-position"));
            if added {
                self.added_at.insert((step.line, axis));
                if let Some((line, here)) = self.passes.get(axis).cloned() {
                    let (nothing, none) = ((i64::MAX, i64::MAX), BTreeSet::new());
                    let sources = self.in_force.stands(line, axis, nothing, false, &none);
                    match sources.filter(|sources| !sources.start) {
                        Some(sources) => self.returned.push((
                            block.index,
                            axis.to_string(),
                            sources.outside,
                            here,
                        )),
                        None => block.refuse("position-unknown", written, axis),
                    }
                }
            }
            let wrote =
                |read: &path::WordRead| read.axis == axis && read.incremental == Some(false);
            if added || (step.reads.iter().any(wrote) && !geom::may_not_run(step)) {
                self.passes.remove(axis);
            }
        }
    }

    /// Whether the block brings the tool to one point of the plane on every way.
    fn settle_loose(&mut self, step: &Step<'a>, roles: &[WordRole<'a>], block: &RunBlock) {
        if self.lathe_z || !self.plane_move(step, roles) {
            return;
        }
        let words = |by: bool| {
            let plane = |role: &&WordRole| {
                role.axis.as_deref().is_some_and(|a| PLANE.contains(&a))
                    && match role.role {
                        "point" | "cycle-position" => !by,
                        "point-inc" => by,
                        _ => false,
                    }
            };
            roles.iter().filter(plane).count()
        };
        if geom::may_not_run(step) {
            self.loose = true;
        } else if words(true) == 0 && block.refusals.is_empty() {
            // Where the changed path is not sure, a turned block gets its other word.
            let both = words(false) == 2 || (self.both && words(false) == 1);
            self.loose &= !both;
        }
    }

    /// The axes a block writes: the tool stands there on every way.
    fn settle_elsewhere(&mut self, step: &Step<'a>) {
        let above = step.line < self.first && !step.reads.is_empty();
        if let Some(from) = above
            .then(|| self.in_force.two_distances(step.line))
            .flatten()
        {
            let axes = step.reads.iter().map(|read| read.axis.clone());
            self.elsewhere.extend(axes);
            self.elsewhere_from = from;
            self.carried = false;
            return;
        }
        for axis in geom::skipped_axes(step) {
            if step.line < self.first {
                self.elsewhere_from = geom::written_at(step);
                self.elsewhere.insert(axis);
                self.carried = false;
            }
        }
        if geom::may_not_run(step) {
            return;
        }
        for read in &step.reads {
            if read.incremental == Some(false) {
                self.elsewhere.remove(&read.axis);
            }
        }
        if step.kind == "pole" {
            self.elsewhere.remove("pole");
        }
    }

    /// A block of a selection that the program also comes to from somewhere else: what it takes
    /// from the block before it is not known.
    fn judge_elsewhere(
        &mut self,
        step: &Step<'a>,
        roles: &[WordRole<'a>],
        block: &mut RunBlock,
        written: &str,
    ) {
        if let Some(from) = self.in_force.arrives(step.line, self.first, self.last) {
            self.note_elsewhere(step, from);
            // Where it is no point the run moves, the start is judged as above the selection.
            self.outside |= !self.carried;
        }
        if self.elsewhere.is_empty() || self.identity {
            return;
        }
        let plane: &[&str] = if self.lathe_z { &["Z"] } else { &PLANE };
        let open = !self.carried && plane.iter().any(|axis| self.elsewhere.contains(*axis));
        let increment = roles.iter().any(|role| {
            matches!(
                role.role,
                "point-inc" | "polar-angle-inc" | "polar-radius-inc"
            ) && role
                .axis
                .as_deref()
                .is_none_or(|axis| plane.contains(&axis))
        });
        let without = self.lathe_z
            && self.plane_move(step, roles)
            && !roles.iter().any(|role| {
                matches!(role.role, "point" | "cycle-position") && role.axis.as_deref() == Some("Z")
            });
        let arc = step.arc.is_some() || arc_event(step);
        let detail = format!("{}{}", geom::OTHER_WAY, self.elsewhere_from);
        let falling = if open {
            self.falling(step, roles)
        } else {
            Falling::No
        };
        if falling != Falling::No {
            let says = Says::Refuses("selection-start", detail);
            self.note_fall(step, falling, says);
        } else if open && (arc || increment || without) {
            block.refuse("selection-start", written, &detail);
        }
        let needed = {
            let read = geom::block_of(step, &self.tracker);
            geom::needs(&read, roles, &self.op)
        };
        let needed: Vec<String> = needed.intersection(&self.elsewhere).cloned().collect();
        for axis in needed {
            let returns = self.returns.get(&axis);
            let returns = returns.filter(|_| !geom::may_not_run(step));
            if let Some((lines, here)) = returns {
                let turned = (block.index, axis.clone(), lines.clone(), here.clone());
                self.returned.push(turned);
                self.elsewhere.remove(&axis);
            } else {
                block.refuse("position-unknown", written, &axis);
                break;
            }
        }
        self.settle_elsewhere(step);
    }

    /// What is in force around a selection and refuses the whole program: a
    /// jump that does not say where it goes, and another modal state, a turned rotary axis, a
    /// direction or a side on another way to a block that would change.
    fn settle_ways(&mut self) {
        let changes = |block: &RunBlock| !block.edits.is_empty();
        let Some(first) = self.blocks.iter().position(changes) else {
            return;
        };
        let unplaced = self.unplaced_above.values().min_by_key(|(_, line)| *line);
        if let Some((word, line)) = unplaced.cloned() {
            let detail = format!("{}{} (line {})", geom::UNKNOWN_ABOVE, word, line);
            self.refuse_at(first, "word-unknown", &detail);
        }
        if let Some(lost) = self.in_force.lost_into(self.first, self.last) {
            let detail = format!("{}{} (line {})", geom::LOST_JUMP, lost.text, lost.line);
            self.refuse_at(first, "jump", &detail);
        }
        if self.in_force.gave_up {
            self.refuse_at(first, "jump", geom::TOO_MANY_WAYS);
        }
        if self.in_force.is_plain() {
            return;
        }
        let rotary = geom::rotary_axes(&self.tracker);
        for at in first..self.blocks.len() {
            if !changes(&self.blocks[at]) {
                continue;
            }
            let line = self.blocks[at].line;
            for other in self.in_force.at(line) {
                let from = other.origin.clone();
                if other.again {
                    let arc = self.blocks[at].arc;
                    let differs = !self.in_force.same_modes(line, &other, self.lathe_z)
                        || self.in_force.turned_on(line, &other, &rotary).is_some()
                        || (self.swapping && self.in_force.swapped_on(line, &other, arc).is_some());
                    if differs && self.starts_again.is_none() {
                        self.starts_again = Some((line, self.in_force.again_note(line, &other)));
                    }
                    continue;
                }
                if !self.in_force.same_modes(line, &other, self.lathe_z) {
                    self.refuse_at(at, "jump", &format!("{}{}", geom::OTHER_WAY, from));
                }
                if let Some(axis) = self.in_force.turned_on(line, &other, &rotary) {
                    let detail = format!("{}{}|{}", geom::OTHER_WAY, axis, from);
                    self.refuse_at(at, "rotary-word", &detail);
                }
                if self.swapping {
                    let code = self.in_force.swapped_on(line, &other, self.blocks[at].arc);
                    if let Some(code) = code {
                        self.refuse_at(at, "selection-mode", &code);
                    }
                }
            }
        }
    }

    fn refuse_at(&mut self, at: usize, reason: &str, detail: &str) {
        let block = &mut self.blocks[at];
        let written = quote(&block.text);
        block.refuse(reason, &written, detail);
        block.refusals.sort_by_key(|r| reason_order(&r.reason));
    }

    /// A contour that a cycle above or below the scope names refuses the first block of the
    /// scope inside it (`roughing-cycle`).
    pub fn end_contours(&mut self, numbers: &Numbers) {
        let mut place: BTreeMap<String, Vec<i64>> = BTreeMap::new();
        for (line, number) in &numbers.carried {
            place.entry(number.clone()).or_default().push(*line);
        }
        let named: BTreeSet<(String, String)> = numbers.named.iter().cloned().collect();
        let empty = Vec::new();
        for (start, end) in &named {
            for line in place.get(start).unwrap_or(&empty) {
                let last = place
                    .get(end)
                    .unwrap_or(&empty)
                    .iter()
                    .find(|other| **other >= *line)
                    .copied();
                let index = (line - self.first).max(0) as usize;
                if index < self.blocks.len()
                    && last.is_none_or(|last| self.blocks[index].line <= last)
                {
                    let block = &mut self.blocks[index];
                    let written = quote(&block.text);
                    block.refuse("roughing-cycle", &written, "");
                }
            }
        }
    }

    /// What the lines above a selection leave in force that the selection cannot judge.
    pub fn prime_selection(&mut self, state: Option<LineState>, first: i64) {
        self.continued_at_start = state.is_some_and(|s| s.continuation);
        self.outside = true;
        if !self.swapping {
            return;
        }
        let interp = &self.tracker.interp;
        let mut comp = None;
        let mut arc = None;
        for (group, value) in interp.groups() {
            if value.line >= first {
                continue;
            }
            let entry = interp.entry(&value.code);
            let held = entry.unwrap_or(&NULL);
            if modal::comp_side_of(held).is_some() {
                comp = Some((group.clone(), held));
            } else if modal::arc_direction_of(held).is_some() {
                arc = entry;
            }
        }
        if comp.is_some() {
            self.inherited_comp = comp;
        }
        if arc.is_some() {
            self.inherited_arc = arc;
        }
    }

    /// `selection-inside` for a block the selection cuts off from its cycle, its block or the
    /// direction and side in force above it.
    pub fn selection_reasons(&mut self, step: &Step<'a>, block: &mut RunBlock, written: &str) {
        if block.index == 0 && self.continued_at_start {
            block.refuse(
                "selection-inside",
                written,
                "a block that starts above the selection",
            );
        }
        let interp = &self.tracker.interp;
        if let Some(active) = interp.active_cycle_at() {
            if active.line < self.first && !step.moves.is_empty() {
                block.refuse(
                    "selection-inside",
                    written,
                    &format!("{} (line {})", active.code, active.line),
                );
            }
        }
        if let (Some(cycle), Some(defined)) = (step.cycle.as_deref(), interp.defined_cycle()) {
            if !cycle.is_empty() && defined.code == cycle && defined.line < self.first {
                block.refuse(
                    "selection-inside",
                    written,
                    &format!("{} (line {})", defined.code, defined.line),
                );
            }
        }
        let entries: Vec<&Json> = step.entries.iter().map(|(e, _, _)| *e).collect();
        if let Some((group, entry)) = &self.inherited_comp {
            // A code of the group, or one that ends the compensation from outside it (Brother
            // `G100`).
            if self.tracker.interp.group_code(group).is_none()
                || entries
                    .iter()
                    .any(|e| e.get("group").as_str() == Some(group.as_str()))
            {
                self.inherited_comp = None;
            } else if !step.moves.is_empty() {
                block.refuse("selection-mode", written, &modal::py_str(entry.get("code")));
            }
        }
        if let Some(entry) = self.inherited_arc {
            if entries
                .iter()
                .any(|e| e.get("group").as_str() == Some("motion"))
            {
                self.inherited_arc = None;
            } else if step.arc.is_some() || arc_event(step) {
                block.refuse("selection-mode", written, &modal::py_str(entry.get("code")));
            }
        }
    }

    /// A selection that ends inside a block or while a cycle it started is still in force.
    pub fn end_selection(&mut self, state: Option<LineState>) {
        let last_at = self.blocks.len() - 1;
        if state.is_some_and(|s| s.continuation) {
            let block = &mut self.blocks[last_at];
            let written = quote(&block.text);
            block.refuse(
                "selection-inside",
                &written,
                "a block that runs on below the selection",
            );
        }
        let tracker = &self.tracker;
        if tracker.whole_pass(&[]) && self.blocks.iter().any(|b| !b.edits.is_empty()) {
            let motion = tracker.pass_motion(&[]);
            let code = modal::py_str(as_dict(motion.unwrap_or(&NULL)).get("code"));
            let target = self
                .blocks
                .iter()
                .rposition(|b| !lex::py_strip(&b.text).is_empty())
                .unwrap_or(last_at);
            let block = &mut self.blocks[target];
            let written = quote(&block.text);
            block.refuse(
                "selection-inside",
                &written,
                &format!("{} is still in force at the end", code),
            );
        }
        if let Some(active) = self.tracker.interp.active_cycle_at().cloned() {
            if active.line >= self.first {
                let target = self
                    .blocks
                    .iter()
                    .position(|b| b.line == active.line)
                    .unwrap_or(last_at);
                let block = &mut self.blocks[target];
                let written = quote(&block.text);
                block.refuse(
                    "selection-inside",
                    &written,
                    &format!("{} (line {})", active.code, active.line),
                );
            }
        }
        if let (Some(at), false) = (self.approach, self.identity) {
            let block = &mut self.blocks[at];
            let written = quote(&block.text);
            block.refuse(
                "selection-inside",
                &written,
                "an approach to a contour below the selection",
            );
        }
    }

    // -- one block ----------------------------------------------------------------

    pub fn judge(&mut self, step: &Step<'a>, index: usize, text: &str) -> Result<RunBlock, String> {
        let mut block = RunBlock::new(step.line, index, text);
        let (roles, mut refusals) = {
            let read = geom::block_of(step, &self.tracker);
            let roles = geom::roles_in(&read);
            let refusals = geom::refusals_in(step, &roles, &read, &self.op, self.context)?;
            (roles, refusals)
        };
        geom::observe_in(step, geom::data_of(&self.tracker));
        let waiting: Vec<Refusal> = refusals
            .iter()
            .filter(|r| r.reason == "roughing-cycle" && r.detail == geom::SECOND_BLOCK)
            .cloned()
            .collect();
        refusals.retain(|r| !waiting.contains(r));
        self.settle_second(step, &refusals);
        block.refusals.extend(refusals);
        let notes = {
            let read = geom::block_of(step, &self.tracker);
            geom::notes_in(step, &roles, &read, &self.op, self.context)?
        };
        block.notes.extend(notes);
        let written = quote(
            &step
                .tokens
                .iter()
                .map(|t| t.text.as_str())
                .collect::<String>(),
        );
        if self.selection {
            self.selection_reasons(step, &mut block, &written);
        }
        // It runs only when the `/` block that has moved the tool to a point of the run did.
        let together = self.moved_under.is_some() && geom::skip_mark(step) == self.moved_under;
        let elsewhere = self.elsewhere.clone();
        if together {
            self.outside = false;
            self.elsewhere = &self.elsewhere - &self.skipped;
        }
        if self.selection {
            self.judge_elsewhere(step, &roles, &mut block, &written);
        }
        self.loose |= self.tracker.joins.contains(&step.line)
            || (index == 0 && PLANE.iter().any(|axis| self.elsewhere.contains(*axis)));
        self.across = self.across_of(step, &roles);
        self.follow_plunge(step, &roles);
        self.judge_zero(step, &roles, &mut block, &written);
        let mut moving = false;
        let passes = self.selection
            && self.lathe_z
            && !self.identity
            && self.check_passes(step, &roles, &mut block, &written);
        if self.outside && !self.identity && !passes {
            moving = self.check_outside(step, &roles, &mut block, &written)?;
        } else if self.join.is_some() && !self.identity {
            self.check_join(step, &roles);
        }
        if block.refusals.is_empty() && !self.identity {
            self.rewrite(step, &roles, &mut block)?;
        }
        self.settle_added(step, &roles, &mut block, &written);
        self.settle_loose(step, &roles, &block);
        let passed = moving && self.outside && geom::may_not_run(step);
        if passed && !self.stays(step) {
            // Passed over, the block leaves the tool at the start that the run does not move.
            self.moved_under = geom::skip_mark(step);
            for axis in geom::skipped_axes(step) {
                self.elsewhere_from = geom::written_at(step);
                if self.elsewhere.insert(axis.clone()) {
                    self.skipped.insert(axis);
                }
                self.carried = false;
            }
        } else if moving {
            self.outside = false;
            self.moved_under = None;
        }
        if together {
            self.outside = true;
            let axes = geom::skipped_axes(step);
            self.skipped.extend(axes.iter().cloned());
            self.elsewhere.extend(elsewhere.into_iter().chain(axes));
        }
        if let Some(first) = waiting.first() {
            let mut refusal = first.clone();
            refusal.detail = String::new();
            let codes = step
                .entries
                .iter()
                .map(|(e, _, _)| e.get("code").clone())
                .collect();
            self.first_blocks.push((index, refusal, codes));
        }
        self.note_computed(step);
        block.refusals.sort_by_key(|r| reason_order(&r.reason));
        block.arc = step.arc.is_some() || arc_event(step);
        if let (Some(arc), true) = (&step.arc, self.swapping) {
            block.helix = arc
                .helix
                .iter()
                .any(|(_, (start, end))| end.is_some() && start != end);
        } else if block.arc && self.swapping {
            let plane: [&str; 2] = if self.lathe_z { ["Z", "X"] } else { PLANE };
            let rotary = &geom::data_of(&self.tracker).rotary;
            block.helix = step
                .moves
                .iter()
                .any(|(axis, _)| !plane.contains(&axis.as_str()) && !rotary.contains(axis));
        }
        if self.selection {
            self.note_approach(step, &roles, index);
        }
        Ok(block)
    }

    /// An approach (`APPR`) meets the contour element after it.
    pub fn note_approach(&mut self, step: &Step<'a>, roles: &[WordRole<'a>], index: usize) {
        if step
            .entries
            .iter()
            .any(|(e, _, _)| code_head(e.get("code")) == APPROACH)
        {
            self.approach = Some(index);
            return;
        }
        if self.approach.is_some() && self.plane_move(step, roles) {
            self.approach = None;
        }
    }

    /// A block judged after the first block of a two-block roughing cycle.
    pub fn settle_second(&mut self, step: &Step<'a>, refusals: &[Refusal]) {
        if self.first_blocks.is_empty() {
            return;
        }
        let codes: Vec<&Json> = step.entries.iter().map(|(e, _, _)| e.get("code")).collect();
        if codes.is_empty()
            && !step
                .tokens
                .iter()
                .any(|t| !matches!(t.kind, Kind::Whitespace | Kind::Comment | Kind::BlockNumber))
        {
            return;
        }
        let (at, refusal, wanted) = match self.first_blocks.pop() {
            Some(found) => found,
            None => return,
        };
        let second = codes.iter().any(|code| wanted.iter().any(|w| w == *code))
            && !refusals
                .iter()
                .any(|r| r.reason == "roughing-cycle" || r.reason == "lathe-cycle");
        if !second {
            self.blocks[at].refuse(&refusal.reason, &refusal.written, &refusal.detail);
        }
    }

    /// A first block whose second block the scope does not hold is refused.
    pub fn end_first_blocks(&mut self) {
        for (at, refusal, _) in std::mem::take(&mut self.first_blocks) {
            self.blocks[at].refuse(&refusal.reason, &refusal.written, &refusal.detail);
        }
    }

    /// The block runs a single pass (`sets.path: 'cycle'`, written or in force).
    pub fn pass_runs(&self, step: &Step<'a>) -> bool {
        let entries: Vec<&'a Json> = step.entries.iter().map(|(e, _, _)| *e).collect();
        if !self.tracker.whole_pass(&entries) {
            return false;
        }
        step.tokens
            .iter()
            .any(|t| !matches!(t.kind, Kind::Whitespace | Kind::Comment))
    }

    /// A single pass in a selection under the Z mirror. Returns whether the block runs a pass.
    pub fn check_passes(
        &mut self,
        step: &Step<'a>,
        roles: &[WordRole<'a>],
        block: &mut RunBlock,
        written: &str,
    ) -> bool {
        if !self.pass_runs(step) {
            return false;
        }
        let entries: Vec<&'a Json> = step.entries.iter().map(|(e, _, _)| *e).collect();
        let motion = self.tracker.pass_motion(&entries);
        let axes: BTreeSet<String> = motion
            .unwrap_or(&NULL)
            .get("params")
            .items()
            .iter()
            .filter(|p| p.as_obj().is_some())
            .map(|p| {
                let address = p.get("address");
                if address.truthy() {
                    modal::py_str(address).to_uppercase()
                } else {
                    String::new()
                }
            })
            .collect();
        let absolute: BTreeSet<String> = roles
            .iter()
            .filter(|r| matches!(r.role, "point" | "cycle-position"))
            .filter_map(|r| r.axis.clone())
            .filter(|a| a == "X" || a == "Y" || a == "Z")
            .collect();
        let taken = axes.contains("Z") && !absolute.contains("Z") && !self.pass_axes.contains("Z");
        self.pass_axes.extend(absolute);
        if self.outside && !self.start_moved(step).is_empty() {
            block.refuse(
                "selection-start",
                written,
                "a single pass, which goes back to where the lines above left the tool",
            );
        } else if taken && self.first > 1 {
            block.refuse(
                "selection-start",
                written,
                "a single pass that takes its Z from above the selection",
            );
        }
        true
    }

    /// The axes the lathe Z mirror moves of the point the tool stands at before `step`.
    pub fn start_moved(&self, step: &Step<'a>) -> BTreeSet<String> {
        let units = self.units_of(step);
        let mut known = OrdMap::new();
        for axis in ["X", "Y", "Z"] {
            if let Some(value) = self.start(step, axis, &units) {
                known.insert(axis, value);
            }
        }
        let mut moved: BTreeSet<String> = BTreeSet::new();
        if let Ok((moved_to, _)) = geom::transform_vector("point", &known, &self.op) {
            for (axis, value) in known.iter() {
                if moved_to.get(axis).is_some_and(|to| differs(to, value)) {
                    moved.insert(axis.to_string());
                }
            }
        }
        for axis in ["Y", "Z"] {
            if step.before.contains_key(axis)
                && path::position(&step.before, axis).is_none()
                && !step.unwritten.contains(axis)
            {
                moved.insert(axis.to_string());
            }
        }
        moved
    }

    /// A block of a selection while the tool still stands where the lines above left it.
    /// Returns whether the block moves the tool, which ends this state.
    pub fn check_outside(
        &mut self,
        step: &Step<'a>,
        roles: &[WordRole<'a>],
        block: &mut RunBlock,
        written: &str,
    ) -> Result<bool, String> {
        let axes: &[&str] = if self.lathe_z {
            &["X", "Y", "Z"]
        } else {
            &PLANE
        };
        let in_axes = |r: &WordRole| r.axis.as_deref().is_some_and(|a| axes.contains(&a));
        let arc = step.arc.is_some() || arc_event(step);
        let polar: Vec<&WordRole> = roles
            .iter()
            .filter(|r| {
                matches!(
                    r.role,
                    "polar-radius" | "polar-radius-inc" | "polar-angle" | "polar-angle-inc"
                )
            })
            .collect();
        let moving = arc
            || step.polar.is_some()
            || !polar.is_empty()
            || roles
                .iter()
                .any(|r| matches!(r.role, "point" | "point-inc" | "cycle-position") && in_axes(r));
        if self.continues(step, moving) {
            block.refuse(
                "selection-start",
                written,
                "a move that continues the direction of the move above the selection",
            );
            return Ok(true);
        }
        let units = self.units_of(step);
        let mut known = OrdMap::new();
        for axis in axes {
            if let Some(value) = self.start(step, axis, &units) {
                known.insert(axis, value);
            }
        }
        let open = !self.lathe_z && known.len() != PLANE.len();
        let beside = if open {
            self.start_beside(&known)?
        } else {
            None
        };
        if open && beside.is_none() {
            let falling = self.falling(step, roles);
            let cuts = arc || falling == Falling::Cuts;
            let counts = self.counts_from_start(roles);
            let cause = match cuts || counts || falling != Falling::No {
                true => self.unwritten_start(&known)?.flatten(),
                false => None,
            };
            if cause.is_some_and(|cause| cause.probes) {
                // Wherever the probing leaves the tool, the run does not move that point.
                if falling != Falling::No {
                    let point = match falling {
                        Falling::Rapid => geom::RAPID_POINT,
                        _ => geom::UNMOVED_POINT,
                    };
                    let says = Says::Refuses("selection-start", point.to_string());
                    self.note_fall(step, falling, says);
                } else {
                    let what = if arc { "an arc" } else { "an incremental move" };
                    block.refuse("selection-start", written, what);
                }
            } else if cuts || counts {
                self.note_unwritten_start(step, &known)?;
            } else if falling != Falling::No && self.start_unwritten.is_none() {
                if let Some(cause) = self.unwritten_start(&known)? {
                    self.note_fall(step, falling, Says::Warns(cause));
                }
            }
            if !arc && polar.is_empty() && step.polar.is_none() {
                self.judge_unwritten_axis(step, roles, &known, block, written);
            }
            if moving {
                self.join = Some((block.index, written.to_string()));
            }
            return Ok(moving);
        }
        let moved: BTreeSet<String> = if self.lathe_z {
            self.start_moved(step)
        } else {
            self.moved_axes(beside.as_ref().unwrap_or(&known))?
        };
        if moved.is_empty() {
            return Ok(moving);
        }
        if open && !arc && polar.is_empty() && step.polar.is_none() {
            self.judge_unwritten_axis(step, roles, &known, block, written);
        }
        let above = self.plane_above.as_ref().filter(|_| !open);
        let start = above.and_then(|above| above.start()).unwrap_or_default();
        let falling = self.falling(step, roles);
        if falling != Falling::No {
            let point = match falling {
                Falling::Rapid => geom::RAPID_POINT,
                _ => geom::UNMOVED_POINT,
            };
            let says = Says::Refuses("selection-start", format!("{point}{start}"));
            self.note_fall(step, falling, says);
        }
        if falling == Falling::Cuts {
            return Ok(true);
        }
        let increments: Vec<&WordRole> = roles
            .iter()
            .filter(|r| matches!(r.role, "point-inc" | "pole-inc") && in_axes(r))
            .collect();
        let polar_inc = polar
            .iter()
            .any(|r| matches!(r.role, "polar-angle-inc" | "polar-radius-inc"));
        if arc {
            block.refuse("selection-start", written, "an arc");
        } else if polar_inc {
            block.refuse("selection-start", written, "an incremental polar move");
        } else if !increments.is_empty()
            && (!self.lathe_z
                || increments
                    .iter()
                    .any(|r| r.axis.as_ref().is_some_and(|a| moved.contains(a))))
        {
            block.refuse("selection-start", written, "an incremental move");
        } else if self.lathe_z && moving {
            let absolute: BTreeSet<String> = roles
                .iter()
                .filter(|r| matches!(r.role, "point" | "cycle-position"))
                .filter_map(|r| r.axis.clone())
                .collect();
            if moved.iter().any(|axis| !absolute.contains(axis)) {
                let missing: String = moved.difference(&absolute).cloned().collect();
                block.refuse(
                    "selection-start",
                    written,
                    &format!("a move without {}", missing),
                );
            }
        }
        if moving {
            self.join = Some((block.index, written.to_string()));
        }
        Ok(moving)
    }

    /// Mirror writes no word into a block that leaves out the mirrored axis, unless it knows where
    /// the tool stands in it (`G0 X#1` / `[G0 Y20.`). The block then runs at the point the lines
    /// above have left, which the run does not move. Behind a return (`G28 X0.`) that point is no
    /// point of the part, and it stays. Where no line above writes the axis, the run only says so.
    /// Rotate needs both words and refuses such a block itself.
    fn judge_unwritten_axis(
        &mut self,
        step: &Step<'a>,
        roles: &[WordRole<'a>],
        known: &OrdMap<Decimal>,
        block: &mut RunBlock,
        written: &str,
    ) {
        let has = |axis: &str, role: &str| {
            let mut words = roles.iter();
            words.any(|r| r.role == role && r.axis.as_deref() == Some(axis))
        };
        let position = |axis: &str| has(axis, "point") || has(axis, "cycle-position");
        if self.both || !PLANE.iter().any(|axis| position(axis)) {
            return;
        }
        for axis in PLANE {
            let open = known.get(axis).is_none() && !position(axis) && !has(axis, "point-inc");
            if !open || self.keeps(axis) || self.homed.contains(axis) {
                continue;
            }
            if self.seen.contains(axis) {
                if !block
                    .refusals
                    .iter()
                    .any(|r| r.reason == "position-unknown")
                {
                    block.refuse("position-unknown", written, axis);
                }
            } else if self.start_unwritten.is_none() {
                self.start_unwritten = Some((step.line, None));
            }
        }
    }

    /// A distance or an arc counts from where the tool stands. Where the text does not give that
    /// point and the run would move it, the run says so once; a subprogram written in distances is
    /// ordinary, so it is changed.
    fn note_unwritten_start(
        &mut self,
        step: &Step<'a>,
        known: &OrdMap<Decimal>,
    ) -> Result<(), String> {
        if self.start_unwritten.is_none() {
            let cause = self.unwritten_start(known)?;
            self.start_unwritten = cause.map(|cause| (step.line, cause));
        }
        Ok(())
    }

    /// The block writes a distance in the plane.
    fn counts_from_start(&self, roles: &[WordRole<'a>]) -> bool {
        roles.iter().any(|r| match r.role {
            "point-inc" => r.axis.as_deref().is_some_and(|a| PLANE.contains(&a)),
            role => matches!(role, "polar-angle-inc" | "polar-radius-inc"),
        })
    }

    /// Forgets what the block leaves open, and keeps where the tool stood in front of a cycle that
    /// moved it on. Answers whether the block runs another program.
    fn leave(&mut self, step: &Step<'a>, text: &str) -> bool {
        let left = geom::forget_after_call(step, &mut self.tracker);
        for axis in PLANE {
            match path::position(&step.after, axis) {
                _ if left.anew || self.tracker.geo_pos(axis).is_some() => {
                    self.beside.remove(axis);
                }
                stood if left.beside.contains(&axis) => {
                    // Behind a second cycle: the point in front of the first one.
                    let stood = stood.cloned();
                    let first = || self.beside.get(axis).map(|(stood, _)| stood.clone());
                    if let Some(stood) = stood.or_else(first) {
                        let line = format!("line {} ({})", step.line, quote(text));
                        self.beside.insert(axis, (stood, line));
                    }
                }
                _ => {}
            }
        }
        left.calls
    }

    /// A refusal for a start that is not known names the lines that have moved the tool from there,
    /// each with the axes it is refused for.
    fn name_mover(&self, step: &Step<'a>, block: &mut RunBlock) {
        for refusal in &mut block.refusals {
            if refusal.reason != "position-unknown" {
                continue;
            }
            let mut movers: Vec<(&str, Vec<&str>)> = Vec::new();
            for axis in refusal.detail.split(", ") {
                let open = PLANE.contains(&axis) && path::position(&step.before, axis).is_none();
                let Some((_, line)) = self.beside.get(axis).filter(|_| open) else {
                    continue;
                };
                match movers.iter_mut().find(|(mover, _)| mover == line) {
                    Some((_, axes)) => axes.push(axis),
                    None => movers.push((line, vec![axis])),
                }
            }
            if !movers.is_empty() {
                let moves = |(line, axes): &(&str, Vec<&str>)| {
                    format!("{line} moves the tool in {}", axes.join(" and "))
                };
                let moves: Vec<String> = movers.iter().map(moves).collect();
                refusal.detail = format!("{}{}", geom::MOVED_ON, moves.join(", "));
            }
        }
        // The next hole of a column of pockets: the cycle itself is refused, so writing both axes would
        // not help.
        let moved_on = |refusal: &Refusal| refusal.detail.starts_with(geom::MOVED_ON);
        block.refusals.sort_by_key(moved_on);
    }

    /// The axes of `known`, and for the others the point a cycle above has moved the tool on from:
    /// that the tool stands somewhere else now makes the start of the selection no safer. `None`
    /// where an axis is still open, or where the run does not move that point.
    fn start_beside(&self, known: &OrdMap<Decimal>) -> Result<Option<OrdMap<Decimal>>, String> {
        let mut start = known.clone();
        for axis in PLANE {
            if known.get(axis).is_none() {
                match self.beside.get(axis) {
                    Some((stood, _)) => start.insert(axis, stood.clone()),
                    None => return Ok(None),
                };
            }
        }
        Ok((!self.moved_axes(&start)?.is_empty()).then_some(start))
    }

    /// The axes of a point that the run changes.
    fn moved_axes(&self, point: &OrdMap<Decimal>) -> Result<BTreeSet<String>, String> {
        let (moved_to, _) = geom::transform_vector("point", point, &self.op)?;
        Ok(point
            .iter()
            .filter(|(axis, value)| moved_to.get(axis).is_some_and(|to| differs(to, value)))
            .map(|(axis, _)| axis.to_string())
            .collect())
    }

    /// What has left the point open where the tool stands; `None` where the run does not move it,
    /// whatever the axes the text does not give are.
    fn unwritten_start(&self, known: &OrdMap<Decimal>) -> Result<Option<Option<Opened>>, String> {
        // An axis that keeps its value (Y, where X is mirrored) does not matter.
        for tried in [0, 1] {
            let mut start = known.clone();
            for axis in PLANE {
                if known.get(axis).is_none() {
                    start.insert(axis, Decimal::from_int(tried));
                }
            }
            let (to, _) = geom::transform_vector("point", &start, &self.op)?;
            let moves =
                |(axis, value): (&str, &Decimal)| to.get(axis).is_some_and(|to| differs(to, value));
            if start.iter().any(moves) {
                let open = PLANE.iter().filter(|axis| known.get(axis).is_none());
                let mut cause = open.filter_map(|axis| self.opened.get(axis)).cloned();
                let first = cause.next();
                return Ok(Some(cause.chain(first).max_by_key(|opened| opened.line)));
            }
        }
        Ok(None)
    }

    /// The block starts in the direction the move before it ends in.
    pub fn continues(&self, step: &Step<'a>, moving: bool) -> bool {
        let motion = self.tracker.interp.group_code("motion");
        if moving && motion.is_some_and(|m| TANGENT_ARCS.contains(&m)) {
            return true;
        }
        step.entries
            .iter()
            .any(|(e, _, _)| code_head(e.get("code")) == DEPARTURE)
    }

    /// The block moves the tool in the plane of the run.
    pub fn plane_move(&self, step: &Step<'a>, roles: &[WordRole<'a>]) -> bool {
        let plane: [&str; 2] = if self.lathe_z { ["Z", "X"] } else { PLANE };
        step.arc.is_some()
            || arc_event(step)
            || step.polar.is_some()
            || roles.iter().any(|r| {
                r.role.starts_with("polar-")
                    || (matches!(r.role, "point" | "point-inc" | "cycle-position")
                        && r.axis.as_deref().is_some_and(|a| plane.contains(&a)))
            })
    }

    /// The run asks for the height on other ways than the one written.
    fn has_ways(&self) -> bool {
        self.selection && !self.lathe_z && !self.in_force.is_plain()
    }

    /// Whether the block goes down along Z, or runs a cycle, at the point of the plane where the tool
    /// stands. A move that takes the tool up on every way to the block does no harm there.
    fn falling(&self, step: &Step<'a>, roles: &[WordRole<'a>]) -> Falling {
        if self.lathe_z || self.plane_move(step, roles) {
            return Falling::No;
        }
        if step.cycle.as_deref().is_some_and(|cycle| !cycle.is_empty()) {
            return if height::only_stores(step, &self.tracker) {
                Falling::No
            } else {
                Falling::Cuts
            };
        }
        let words = height::z_words(step, &self.tracker);
        if words.is_empty() || words.iter().all(|word| self.goes_up(step, word)) {
            return Falling::No;
        }
        let rapid = height::measures(step, &self.tracker)
            || (!height::positions_z(step)
                && geom::at_rapid(step, &self.tracker)
                && (motion_in(step, &self.tracker).is_some() || !self.comes_at_feed(step.line)));
        // Where the tool has been lower at this point there is nothing left to cut.
        let same = self.floor.is_some() && self.same_rig(step);
        let open = |word: &ZWord| {
            let to = word.to.as_ref().filter(|_| !self.zero_here && same);
            to.zip(self.floor.as_ref())
                .is_some_and(|(to, floor)| to >= floor)
        };
        if rapid {
            Falling::Rapid
        } else if words.iter().all(open) {
            Falling::Free
        } else {
            Falling::Cuts
        }
    }

    /// The word takes the tool up, or leaves it where it is, on every way to the block.
    fn goes_up(&self, step: &Step<'a>, word: &ZWord) -> bool {
        let asked = self.has_ways() && !word.fixed;
        let (by, point) = match word.by.filter(|_| !asked) {
            Some(by) => (by, !by),
            None if asked => match self.in_force.writes_distances(step.line) {
                Some(by) => (by, !by),
                None => (true, true),
            },
            None => return false,
        };
        let above = || {
            let to = word.to.as_ref().or(word.number.as_ref());
            to.zip(self.height_at(step))
                .is_some_and(|(to, height)| *to >= height)
        };
        (!by || word.rises) && (!point || above())
    }

    /// The highest the tool can stand in front of the block, on every way on which it still stands at
    /// a point the run does not move. `None` where the text does not say.
    fn height_at(&self, step: &Step<'a>) -> Option<Decimal> {
        if self.zero_here || !self.same_rig(step) {
            return None;
        }
        let plane = PLANE.iter().any(|axis| self.elsewhere.contains(*axis));
        let unmoved = self.outside || plane || !self.old_zero.is_empty();
        if self.has_ways() && unmoved {
            return self.height_on_ways(step.line);
        }
        let met = self.met.contains(&step.line);
        self.height.clone().filter(|_| !met)
    }

    fn same_rig(&self, step: &Step<'a>) -> bool {
        height::rig_of(step, &self.tracker, false, self.kept_at(step.line)) == Rig::Same
    }

    /// The numbers in force in front of the block. Another way can bring others.
    fn kept_at(&self, line: i64) -> Option<&Kept> {
        (!self.met.contains(&line)).then_some(&self.kept)
    }

    fn height_on_ways(&self, line: i64) -> Option<Decimal> {
        // Whether a block has written the height the way began with, that height or what the
        // distances behind it add up to, and whether a block outside the selection has moved the
        // plane since.
        let mut states = vec![(false, Decimal::zero(), false)];
        let mut places = HashMap::new();
        let mut highest: Option<Decimal> = None;
        let mut known = true;
        let walked = self.in_force.back(line, 0, &mut |line, at| {
            if !known {
                return Vec::new();
            }
            let (written, sum, mut unmoved) = states[at].clone();
            let plane = line.and_then(|line| self.in_force.moves_plane(line));
            match (plane, line.is_some_and(|line| self.is_selected(line))) {
                // Behind a move of the selection the tool stands at a point of the run.
                (Some(true), true) if !unmoved => return Vec::new(),
                (Some(_), false) => unmoved = true,
                _ => {}
            }
            let mut on = Vec::new();
            let mut put = |state: (bool, Decimal, bool)| {
                let place = places.entry((state.0, height_key(&state.1), state.2));
                on.push(*place.or_insert_with(|| {
                    states.push(state);
                    states.len() - 1
                }));
            };
            let line = match line {
                Some(line) if !written => line,
                Some(_) if !unmoved => {
                    put((written, sum, unmoved));
                    return on;
                }
                _ => {
                    known = written;
                    if highest.as_ref().is_none_or(|highest| sum > *highest) {
                        highest = Some(sum);
                    }
                    return Vec::new();
                }
            };
            let trace = self.trace_of(line);
            let same = trace.rig == Rig::Same;
            let to = match trace.lift {
                Lift::To(to) => (true, to.add(&sum, D28), unmoved),
                Lift::Keeps if same => (false, sum.clone(), unmoved),
                Lift::By(by) if same => (false, by.add(&sum, D28), unmoved),
                _ => {
                    known = false;
                    return Vec::new();
                }
            };
            put(to);
            if trace.optional {
                put((false, sum, unmoved));
            }
            on
        });
        highest.filter(|_| walked && known)
    }

    fn is_selected(&self, line: i64) -> bool {
        (self.first..=self.last).contains(&line)
    }

    /// Whether another way brings a feed motion to the block of `line`, which writes none.
    fn comes_at_feed(&self, line: i64) -> bool {
        if !self.has_ways() {
            return false;
        }
        let mut feed = false;
        let walked = self.in_force.back(line, 0, &mut |line, _| {
            let rapid = line.map(|line| self.trace_of(line).rapid);
            feed |= matches!(rapid, None | Some(Some(false)));
            if rapid == Some(None) {
                vec![0]
            } else {
                Vec::new()
            }
        });
        feed || !walked
    }

    /// What the block of `line` does to the height. The walk has not come to a block below yet: that
    /// one is read on its own, with the modes in force here.
    fn trace_of(&self, line: i64) -> Trace {
        let known = usize::try_from(line - self.above_from).ok();
        if let Some(trace) = known.and_then(|at| self.traces.get(at)) {
            return trace.clone();
        }
        let at = |from: i64| usize::try_from(line - from).ok();
        let below = as_dict(self.context.get("input")).get("followingLines");
        let text = match at(self.first).and_then(|at| self.texts.get(at)) {
            Some(text) => Some(text.as_str()),
            None => at(self.last + 1)
                .and_then(|at| below.items().get(at))
                .and_then(Json::as_str),
        };
        let mut aside = self.aside.borrow_mut();
        let tracker = aside.get_or_insert_with(|| {
            let entries = Rc::clone(&self.entries);
            let mut tracker =
                PathTracker::with_entries(self.context, self.cp, entries, false, false);
            geom::ensure_data(&mut tracker);
            Box::new(tracker)
        });
        tracker.interp.restore_modes(&self.tracker.interp);
        tracker.report_units = self.tracker.report_units.clone();
        let (_, step) = tracker.line(text.unwrap_or(""), line, None, false);
        self.trace(&step, tracker, &mut Drill::alone(), Across::No)
    }

    fn trace(
        &self,
        step: &Step<'a>,
        tracker: &PathTracker<'a>,
        drill: &mut Drill,
        across: Across,
    ) -> Trace {
        let by = || {
            self.has_ways()
                .then(|| self.in_force.writes_distances(step.line))
        };
        let (mut lift, maybe) = height::lift_of(step, tracker, drill, by);
        let walked = std::ptr::eq(tracker, &self.tracker);
        let zero = if walked {
            self.zero_here
        } else {
            !self.one_zero && self.in_force.sets_zero(step.line)
        };
        let away = self.in_force.calls_away(step.line) && !height::only_calculates(step, tracker);
        let kept = self.kept_at(step.line).filter(|_| walked);
        let rig = height::rig_of(step, tracker, self.has_ways() && !away, kept);
        let unknown = rig == Rig::Unknown || away;
        if unknown || (zero && !matches!(lift, Lift::To(_))) {
            lift = Lift::Open;
        }
        Trace {
            lift,
            rig,
            optional: maybe || geom::may_not_run(step) || height::may_only_wait(step),
            across,
            rapid: motion_in(step, tracker),
        }
    }

    /// Takes over what the block does to the height, and follows the falls above it.
    fn follow_height(&mut self, step: &Step<'a>, calls: bool) {
        if self.lathe_z {
            return;
        }
        // The height counts where the tool can stand at a point the run does not move. A jump and a
        // new zero point lead there again, and both take the height away.
        let open = step.line < self.first
            || self.outside
            || !self.elsewhere.is_empty()
            || !self.old_zero.is_empty()
            || self.falls.iter().any(|fall| !fall.cuts);
        if !open && !self.has_ways() {
            (self.height, self.floor, self.zero_here) = (None, None, false);
            (self.drill, self.kept) = (Drill::default(), Kept::default());
            return;
        }
        let mut drill = std::mem::take(&mut self.drill);
        let across = std::mem::replace(&mut self.across, Across::No);
        let trace = self.trace(step, &self.tracker, &mut drill, across);
        self.drill = drill;
        self.zero_here = false;
        if self.met.contains(&step.line) {
            (self.height, self.floor) = (None, None);
            self.kept = Kept::default();
        }
        // The next line of the text is not the next block there.
        let parts = self.has_ways() && height::parts_programs(step, &self.tracker);
        let same = trace.rig == Rig::Same && !parts;
        if parts || calls {
            self.kept = Kept::default();
        } else {
            self.kept.follow(step, &self.tracker, trace.rig);
        }
        let here = self.height.take().filter(|_| same);
        self.floor = self.floor.take().filter(|_| same);
        // A program that starts here has not written Z.
        let here = here.filter(|_| !(trace.lift == Lift::Keeps && step.unwritten.contains("Z")));
        let higher = |here: &Option<Decimal>, to: Decimal| match here {
            Some(here) if trace.optional && *here > to => here.clone(),
            _ => to,
        };
        self.height = match &trace.lift {
            Lift::Keeps => here,
            Lift::To(_) if trace.optional && here.is_none() => None,
            Lift::To(to) => Some(higher(&here, to.clone())),
            Lift::By(by) => {
                let to = here.as_ref().map(|here| here.add(by, D28));
                to.map(|to| higher(&here, to))
            }
            Lift::Home | Lift::Open => None,
        };
        if calls {
            (self.height, self.floor) = (None, None);
        }
        let polar = step.polar.is_some() || step.arc.is_some();
        let plane = |read: &path::WordRead| PLANE.contains(&&*read.axis);
        let nowhere = step.kind == "machine" && step.reads.is_empty();
        if polar || nowhere || (step.reads.iter().any(plane) && !height::only_waits(step)) {
            // At its hole a drilling cycle has the tool at the R point.
            let drills = step.cycle.is_some() && !height::only_stores(step, &self.tracker);
            let r = self.drill.r.clone();
            let r = r.filter(|_| drills && trace.rig != Rig::Unknown);
            let floor = r.or_else(|| self.height.clone());
            self.floor = floor.filter(|_| !geom::may_not_run(step));
        } else if let (Lift::To(to), false) = (&trace.lift, trace.optional) {
            if self.floor.as_ref().is_some_and(|floor| to < floor) {
                self.floor = Some(to.clone());
            }
        }
        if self.has_ways() {
            self.traces.push(trace);
        } else if self.falls.iter().any(|fall| !fall.cuts) {
            self.follow_falls(step.line, &trace);
        }
    }

    /// Behind a fall the first move of the plane says whether the tool went to a height or to a cut
    /// that starts from the unmoved point, as long as no block has taken it up again.
    fn follow_falls(&mut self, line: i64, trace: &Trace) {
        for mut fall in std::mem::take(&mut self.falls) {
            if !fall.cuts && fall.line != line && trace.across != Across::No {
                let feed = trace.across == Across::Feed && !fall.stand.is_back(&fall.from);
                fall.cuts = feed;
                if !feed && !trace.optional {
                    continue;
                }
            }
            if !fall.cuts {
                fall.stand = fall.stand.behind(trace);
            }
            self.falls.push(fall);
        }
    }

    /// The same over every way that goes on from the fall in the selection.
    fn cuts_on_a_way(&self, fall: &Fall) -> bool {
        let own = self.trace_of(fall.line);
        // The height, and whether the motion in force is a rapid one: on this way.
        let rapid = own.rapid.unwrap_or_else(|| !self.comes_at_feed(fall.line));
        let mut states = vec![(fall.stand.behind(&own), rapid)];
        let mut places = HashMap::from([((states[0].0.key(), rapid), 0)]);
        let mut cuts = false;
        let walked = self.in_force.ahead(fall.line, 0, &mut |line, at| {
            if cuts || (!self.is_selected(line) && self.in_force.moves_plane(line) == Some(true)) {
                return Vec::new();
            }
            let trace = self.trace_of(line);
            let (here, rapid) = states[at].clone();
            let rapid = trace.rapid.unwrap_or(rapid);
            let feeds = match trace.across {
                Across::Feed => true,
                Across::Rapid(true) => !rapid,
                Across::No | Across::Rapid(false) | Across::Away => false,
            };
            cuts |= feeds && !here.is_back(&fall.from);
            if trace.across != Across::No && !trace.optional {
                return Vec::new();
            }
            let to = here.behind(&trace);
            let place = places.entry((to.key(), rapid)).or_insert_with(|| {
                states.push((to, rapid));
                states.len() - 1
            });
            vec![*place]
        });
        cuts || !walked
    }

    /// How the block moves the tool in the plane. A cycle of the Fanuc kind goes to its hole at rapid,
    /// also with `G1` in force. The block that calls a cycle of a Sinumerik (behind `MCALL`) or of
    /// Klartext (`M99`, `M89`) is a move of its own, which keeps its feed (840D sl NC programming 2019,
    /// p. 539; TNC 640 cycles, 892905-18, p. 66).
    fn across_of(&self, step: &Step<'a>, roles: &[WordRole<'a>]) -> Across {
        if !self.has_ways() && self.falls.iter().all(|fall| fall.cuts) {
            return Across::No;
        }
        let plane = |(axis, _): &(String, usize)| PLANE.contains(&axis.as_str());
        if step.kind == "machine" && step.moves.iter().any(plane) {
            return Across::Away;
        }
        if !self.plane_move(step, roles) {
            return Across::No;
        }
        let entry = step.cycle.as_deref();
        let entry = entry.and_then(|cycle| self.tracker.interp.entry(cycle));
        let entries = &self.tracker.entries;
        let goes = |entry| entries.of(entry).sets.text("cycle") == Some("start");
        let mut all = entries.iter();
        let called =
            |known: &code_entry::CodeEntry<'_>| known.sets.text("cycle") == Some("call-modal-next");
        if entry.is_some_and(goes) && !all.any(called) {
            Across::Rapid(false)
        } else if geom::at_rapid(step, &self.tracker) {
            Across::Rapid(motion_in(step, &self.tracker).is_none())
        } else {
            Across::Feed
        }
    }

    /// Whether the first move behind the selection takes the point the run has changed.
    fn look_behind(&mut self, mut state: Option<LineState>) {
        let changed = self.blocks.iter().any(|block| !block.edits.is_empty());
        if self.lathe_z || self.outside || !changed || !self.refused().is_empty() {
            return;
        }
        let Json::Arr(below) = as_dict(self.context.get("input")).get("followingLines") else {
            return;
        };
        let mut end: Option<BTreeSet<&'static str>> = None;
        for (at, text) in below.iter().enumerate() {
            let number = self.last + 1 + at as i64;
            let text = text.as_str().unwrap_or("");
            let (next, step) = self.tracker.line(text, number, state, false);
            state = Some(next);
            let moved = end.get_or_insert_with(|| self.moved_end(&step));
            match geom::behind(&step, &self.tracker, &PLANE, moved) {
                geom::Behind::Open => {}
                geom::Behind::Free => return,
                geom::Behind::Takes(line, says) => {
                    self.behind = Some((line, says));
                    return;
                }
            }
        }
    }

    /// The axes on which the changed selection leaves the tool somewhere else.
    fn moved_end(&self, step: &Step<'a>) -> BTreeSet<&'static str> {
        let units = self.units_of(step);
        let mut end = OrdMap::new();
        for axis in PLANE {
            if let Some(value) = self.start(step, axis, &units) {
                end.insert(axis, value);
            }
        }
        let to = geom::transform_vector("point", &end, &self.op).ok();
        let to = to.filter(|_| end.len() == PLANE.len());
        let moved = |axis: &&'static str| match &to {
            Some((to, _)) => to
                .get(axis)
                .zip(end.get(axis))
                .is_some_and(|(to, from)| differs(to, from)),
            None => !step.unwritten.contains(*axis) && !self.keeps(axis),
        };
        PLANE.into_iter().filter(moved).collect()
    }

    /// Keeps the axes that stand at a value written under another zero point.
    fn note_zero(&mut self, step: &Step<'a>) {
        if self.one_zero {
            return;
        }
        if self.met.contains(&step.line) {
            self.system = None;
        }
        let mut changes = match geom::shift_in(step, &self.tracker) {
            Some(true) => {
                self.shifted = true;
                true
            }
            Some(false) => std::mem::take(&mut self.shifted),
            None => false,
        };
        if let Some(system) = geom::system_in(step, &self.tracker) {
            changes |= system.is_none() || system != self.system;
            self.system = system.filter(|_| !geom::may_not_run(step));
        }
        if !changes {
            return;
        }
        self.zero_line = Some((step.line, geom::written_at(step)));
        (self.height, self.floor, self.zero_here) = (None, None, true);
        for axis in if self.lathe_z { &["Z"][..] } else { &PLANE } {
            // An axis the run leaves alone needs no place.
            let counts = self.lathe_z || self.both || !self.keeps(axis);
            if counts && path::position(&step.before, axis).is_some() {
                self.old_zero.insert(axis, geom::written_at(step));
            }
        }
    }

    /// A block was refused because of the zero point it starts from.
    fn zero_refused(&self) -> bool {
        let zero = |refusal: &Refusal| {
            refusal.detail.starts_with(geom::OLD_ZERO)
                || refusal.detail.starts_with(geom::ZERO_AGAIN)
        };
        self.blocks
            .iter()
            .any(|block| block.refusals.iter().any(zero))
    }

    /// The block writes the axis from the zero point in force.
    fn settle_zero(&mut self, step: &Step<'a>) {
        if self.old_zero.is_empty() || geom::may_not_run(step) {
            return;
        }
        // A machine position has moved the tool since. A cycle leaves it where it was, and where a
        // called program leaves it the text does not give.
        if step.kind == "machine" {
            self.old_zero
                .retain(|axis, _| !step.reads.iter().any(|read| read.axis == *axis));
        }
        let polar = step.polar.is_some();
        self.old_zero.retain(|axis, _| {
            let wrote =
                |read: &path::WordRead| read.axis == *axis && read.incremental == Some(false);
            !(polar || (step.kind == "move" && step.reads.iter().any(wrote)))
        });
    }

    /// A block whose changed path needs an axis that was last written under another zero point.
    fn judge_zero(
        &mut self,
        step: &Step<'a>,
        roles: &[WordRole<'a>],
        block: &mut RunBlock,
        written: &str,
    ) {
        if self.identity || step.kind == "machine" || !block.refusals.is_empty() {
            return;
        }
        if let Some((line, change)) = &self.zero_line {
            let uses = |entry: &&Json| entry.get("pole").as_str() == Some("use");
            if step.pole_line != 0
                && step.pole_line < *line
                && step.entries.iter().any(|(entry, _, _)| uses(entry))
            {
                let detail = format!("{}{}|", geom::OLD_ZERO, change);
                block.refuse("position-unknown", written, &detail);
            }
        }
        let moves = self.plane_move(step, roles);
        let falling = self.falling(step, roles);
        self.judge_zero_again(step, block, written);
        if !moves && falling == Falling::No {
            return;
        }
        let starts = step.arc.is_some() || arc_event(step);
        let writes = |axis: &str| {
            step.polar.is_some()
                || roles.iter().any(|role| {
                    matches!(role.role, "point" | "cycle-position")
                        && role.axis.as_deref() == Some(axis)
                })
        };
        let axes = if self.lathe_z { &["Z"][..] } else { &PLANE };
        let (wrote, _): (Vec<&str>, Vec<&str>) = axes
            .iter()
            .partition(|axis| writes(axis) && !geom::may_not_run(step));
        let used = axes.iter().filter(|axis| starts || !writes(axis));
        self.zero_uses
            .push((step.line, used.copied().collect(), wrote));
        let writes = |axis: &str| !starts && writes(axis);
        let mut open = self.old_zero.iter().filter(|(axis, _)| !writes(axis));
        let Some((_, line)) = open.next() else {
            return;
        };
        // The text gives no point at all: a distance or an arc is judged by its open start.
        let open_start = PLANE
            .iter()
            .all(|axis| path::position(&step.before, axis).is_none());
        let distance = roles.iter().any(|role| role.role == "point-inc");
        if self.selection && moves && open_start && (starts || distance) {
            return;
        }
        let axes = self.old_zero.keys().copied();
        let axes: Vec<&str> = axes.filter(|axis| !writes(axis)).collect();
        let detail = format!("{}{}|{}", geom::OLD_ZERO, line, axes.join(" and "));
        if moves {
            block.refuse("position-unknown", written, &detail);
        } else {
            let says = Says::Refuses("position-unknown", detail);
            self.note_fall(step, falling, says);
        }
    }

    /// The program goes back from the block, and a block that runs again starts from an axis that
    /// was last written under another zero point.
    fn judge_zero_again(&self, step: &Step<'a>, block: &mut RunBlock, written: &str) {
        let backs = step.flow.iter().filter(|event| event.kind == "reentry");
        for event in backs {
            let mut open: Vec<&str> = self.old_zero.keys().copied().collect();
            let from = self
                .zero_uses
                .partition_point(|(line, _, _)| *line < event.line);
            for (line, uses, wrote) in &self.zero_uses[from..] {
                if open.is_empty() {
                    break;
                }
                let needs: Vec<&str> = open
                    .iter()
                    .copied()
                    .filter(|axis| uses.contains(axis))
                    .collect();
                if let Some(change) = needs.first().and_then(|axis| self.old_zero.get(axis)) {
                    let axes = needs.join(" and ");
                    let detail = format!("{}{change}|{axes}|{line}", geom::ZERO_AGAIN);
                    block.refuse("position-unknown", written, &detail);
                    return;
                }
                open.retain(|axis| !wrote.contains(axis));
            }
        }
    }

    /// Keeps a block that goes down at a point the run does not move. The first that cuts counts.
    fn note_fall(&mut self, step: &Step<'a>, falling: Falling, says: Says) {
        if self.falls.iter().any(|fall| fall.own) {
            return;
        }
        let from = self.height_at(step);
        self.falls.push(Fall {
            line: step.line,
            says,
            own: falling == Falling::Cuts,
            cuts: falling == Falling::Cuts,
            stand: Stand::new(from.clone()),
            from,
            goes_on: None,
        });
    }

    /// Beside a changed path that point would be wrong.
    fn settle_falls(&mut self) {
        let mut falls = std::mem::take(&mut self.falls);
        // A block that cuts itself says it better than a move to the height in front of it.
        falls.sort_by_key(|fall| !fall.own);
        for fall in falls {
            if !(fall.cuts || (self.has_ways() && self.cuts_on_a_way(&fall))) {
                continue;
            }
            match fall.says {
                Says::Refuses(reason, detail) => {
                    let at = self.blocks.iter().position(|block| block.line == fall.line);
                    // Nothing is changed, and nothing goes on from the point: the run says that
                    // itself.
                    let changed = fall.goes_on == Some(true)
                        || self.blocks.iter().any(|block| !block.edits.is_empty());
                    if let (Some(at), true) = (at, changed) {
                        self.refuse_at(at, reason, &detail);
                    }
                    return;
                }
                Says::Warns(cause) => {
                    let later = |(line, _): &(i64, _)| *line > fall.line;
                    if self.start_unwritten.as_ref().is_none_or(later) {
                        self.start_unwritten = Some((fall.line, cause));
                    }
                }
            }
        }
    }

    /// Whether the moves behind a fall at an unmoved point go on from that point.
    fn follow_plunge(&mut self, step: &Step<'a>, roles: &[WordRole<'a>]) {
        let open = |fall: &Fall| fall.goes_on.is_none();
        if !self.falls.iter().any(open) || !self.plane_move(step, roles) {
            return;
        }
        let writes = |axis: &&str| {
            self.keeps(axis)
                || roles
                    .iter()
                    .any(|role| role.role == "point" && role.axis.as_deref() == Some(*axis))
        };
        let goes_on = if !PLANE.iter().all(writes) {
            Some(true)
        } else {
            (!geom::may_not_run(step)).then_some(false)
        };
        for fall in self.falls.iter_mut().filter(|fall| fall.goes_on.is_none()) {
            fall.goes_on = goes_on;
        }
    }

    /// The move after the join.
    pub fn check_join(&mut self, step: &Step<'a>, roles: &[WordRole<'a>]) {
        let moving = self.plane_move(step, roles);
        if self.continues(step, moving) {
            if let Some((at, written)) = self.join.take() {
                self.blocks[at].refuse(
                    "selection-start",
                    &written,
                    "a move that the next block continues in its direction",
                );
            }
        } else if moving {
            self.join = None;
        }
    }

    /// Which axes stand at a position the tracker computed after this block.
    pub fn note_computed(&mut self, step: &Step<'a>) {
        for read in &step.reads {
            if (read.incremental == Some(false) && read.value.is_some()) || read.value.is_none() {
                self.computed.remove(&read.axis);
            }
        }
        if let Some(polar) = &step.polar {
            self.computed.insert(polar.plane.0.clone());
            self.computed.insert(polar.plane.1.clone());
        }
    }

    pub fn units_of(&self, step: &Step<'a>) -> String {
        match step.units.as_deref() {
            Some(units @ ("mm" | "inch")) => units.to_string(),
            _ => match self.tracker.interp.units().value.as_str() {
                units @ ("mm" | "inch") => units.to_string(),
                _ => "mm".to_string(),
            },
        }
    }

    /// Where `axis` is at the start of the block, as a coordinate in `units`.
    pub fn start(&self, step: &Step<'a>, axis: &str, units: &str) -> Option<Decimal> {
        let value = path::position(&step.before, axis)?;
        Some(in_units(&self.tracker, axis, value, units))
    }

    pub fn read(&self, role: &WordRole<'a>, units: &str) -> Option<Decimal> {
        let data = geom::data_of(&self.tracker);
        geom::read_word_in(role, &self.tracker, data, Some(units), self.context).0
    }

    /// The role a rounded word is written through: with the decimals the form asks.
    pub fn form_of(&self, role: &WordRole<'a>) -> WordRole<'a> {
        let places = self.params.decimals();
        let token = &role.token;
        let literal = match (&token.value, places) {
            (Some(literal), Some(_)) if !self.exact && literal.has_point => literal,
            _ => return role.clone(),
        };
        let places = places.unwrap_or(0).max(0) as usize;
        let mut frac: String = literal.frac_part.clone().unwrap_or_default();
        if frac.chars().count() >= places {
            frac = frac.chars().take(places).collect();
        } else {
            let pad = places - frac.chars().count();
            frac.push_str(&"0".repeat(pad));
        }
        let raw = format!("{}{}.{}", literal.sign, literal.int_part, frac);
        let new_literal = lex::NumericLiteral {
            raw,
            sign: literal.sign.clone(),
            int_part: literal.int_part.clone(),
            frac_part: Some(frac),
            has_point: true,
        };
        let mut out = role.clone();
        out.token = Token {
            value: Some(new_literal),
            ..token.clone()
        };
        out
    }

    /// The decimals a rounded word of `role` is written with.
    pub fn places_of(&self, role: &WordRole<'a>, units: &str) -> Option<i64> {
        let literal = role.token.value.as_ref()?;
        let least = geom::min_decimals(units).unwrap_or(3);
        if literal.has_point {
            let own = literal.frac_part.as_deref().unwrap_or("").chars().count() as i64;
            let asked = self.params.decimals();
            return Some(asked.unwrap_or(own).max(least));
        }
        let probe = lex::parse_number("1")?;
        let cls = role.number_class.as_deref().unwrap_or("length");
        let unit =
            path::dec(machine::value_of(&probe, Some(cls), &self.machine, units).as_deref())?;
        if unit <= Decimal::zero() {
            return None;
        }
        if unit == Decimal::from_int(1) {
            return Some(least);
        }
        let exponent = unit.normalize(D28).exponent();
        Some(if exponent < 0 { -exponent } else { 0 })
    }

    pub fn rounded(value: &Decimal, places: Option<i64>) -> Decimal {
        match places {
            None => value.clone(),
            Some(places) => value
                .quantize(-places, Rounding::HalfUp, D28)
                .unwrap_or_else(|| path::rounded(value, places)),
        }
    }

    /// Writes `new` into the word of `role`; a value that did not change keeps its text.
    pub fn put(
        &self,
        block: &mut RunBlock,
        role: &WordRole<'a>,
        old: Option<&Decimal>,
        new: &Decimal,
        exact: bool,
        units: &str,
        approx: bool,
    ) -> Result<(), String> {
        if old.is_some_and(|old| old == new) {
            return Ok(());
        }
        let data = geom::data_of(&self.tracker);
        let form = self.form_of(role);
        match geom::write_word_in(&form, new, &self.tracker, data, units, exact, self.context)? {
            Wrote::Refused(mut refusal) => {
                refusal.line = block.line;
                block.refusals.push(refusal);
            }
            Wrote::Written(written) => {
                block
                    .edits
                    .push((role.token.start, role.token.end, written.text));
                block.words += 1;
                if written.rounded || approx {
                    block.rounded += 1;
                }
            }
        }
        Ok(())
    }

    /// Adds the word of `axis` a rotation needs, in the form of `like` (AD-44).
    pub fn add(
        &self,
        block: &mut RunBlock,
        axis: &str,
        address: &str,
        like: &WordRole<'a>,
        value: &Decimal,
        exact: bool,
        units: &str,
        line: &str,
        approx: bool,
    ) -> Result<(), String> {
        let data = geom::data_of(&self.tracker);
        let form = self.form_of(like);
        let written = match geom::write_added_in(
            address,
            &form,
            value,
            &self.tracker,
            data,
            units,
            exact,
            self.context,
        )? {
            Wrote::Refused(mut refusal) => {
                refusal.line = block.line;
                block.refusals.push(refusal);
                return Ok(());
            }
            Wrote::Written(written) => written,
        };
        let token = &like.token;
        let chars: Vec<char> = line.chars().collect();
        let spaced = if token.start > 0 {
            chars
                .get(token.start - 1)
                .is_some_and(|c| c.is_whitespace())
        } else if token.end < chars.len() {
            chars[token.end].is_whitespace()
        } else {
            true
        };
        let gap = if spaced { " " } else { "" };
        let place = |a: &str| PLANE.iter().position(|p| *p == a).unwrap_or(0);
        if place(axis) > place(like.axis.as_deref().unwrap_or("")) {
            block
                .edits
                .push((token.end, token.end, format!("{}{}", gap, written.text)));
        } else {
            block
                .edits
                .push((token.start, token.start, format!("{}{}", written.text, gap)));
        }
        block.words += 1;
        block.added += 1;
        if written.rounded || approx {
            block.rounded += 1;
        }
        Ok(())
    }

    pub fn rewrite(
        &mut self,
        step: &Step<'a>,
        roles: &[WordRole<'a>],
        block: &mut RunBlock,
    ) -> Result<(), String> {
        let units = self.units_of(step);
        if self.lathe_z {
            for role in roles {
                let axis = match role.axis.as_deref() {
                    Some(axis)
                        if geom::VECTOR_ROLES.contains(&role.role)
                            && geom::LATHE_MIRROR_AXES.contains(&axis) =>
                    {
                        axis
                    }
                    _ => continue,
                };
                let old = match self.read(role, &units) {
                    Some(old) => old,
                    None => {
                        block.refuse("machine-dependent", &quote(&role.token.text), "");
                        continue;
                    }
                };
                let mut value = OrdMap::new();
                value.insert(axis, old.clone());
                let (new, exact) = geom::transform_vector(role.role, &value, &self.op)?;
                let new = new.get(axis).cloned().unwrap_or_else(Decimal::zero);
                self.put(block, role, Some(&old), &new, exact, &units, false)?;
            }
            let flips = {
                let read = geom::block_of(step, &self.tracker);
                geom::contour_flips(&read, roles, &self.op).unwrap_or_default()
            };
            for role in &flips {
                let old = match self.read(role, &units) {
                    Some(old) => old,
                    None => {
                        block.refuse("machine-dependent", &quote(&role.token.text), "");
                        continue;
                    }
                };
                self.put(
                    block,
                    role,
                    Some(&old),
                    &geom::neg(&old),
                    true,
                    &units,
                    false,
                )?;
            }
        } else {
            let in_plane = |r: &WordRole| r.axis.as_deref().is_some_and(|a| PLANE.contains(&a));
            let points: Vec<WordRole<'a>> = roles
                .iter()
                .filter(|r| {
                    matches!(r.role, "point" | "cycle-position" | "point-inc") && in_plane(r)
                })
                .cloned()
                .collect();
            self.vector(block, step, &points, &["point", "cycle-position"], &units)?;
            let poles: Vec<WordRole<'a>> = roles
                .iter()
                .filter(|r| matches!(r.role, "pole" | "pole-inc") && in_plane(r))
                .cloned()
                .collect();
            self.vector(block, step, &poles, &["pole"], &units)?;
            let centres: Vec<WordRole<'a>> = roles
                .iter()
                .filter(|r| matches!(r.role, "centre" | "centre-inc") && in_plane(r))
                .cloned()
                .collect();
            self.centres(block, &centres, &units)?;
            for role in roles {
                if matches!(role.role, "polar-angle" | "polar-angle-inc") {
                    let old = match self.read(role, &units) {
                        Some(old) => old,
                        None => {
                            block.refuse("machine-dependent", &quote(&role.token.text), "");
                            continue;
                        }
                    };
                    let (new, exact) = geom::transform_scalar(role.role, &old, &self.op);
                    self.put(block, role, Some(&old), &new, exact, &units, false)?;
                }
            }
        }
        if self.swapping {
            self.swap(block, roles)?;
        }
        Ok(())
    }

    /// The points (or the pole) of one block in the XY plane.
    pub fn vector(
        &self,
        block: &mut RunBlock,
        step: &Step<'a>,
        roles: &[WordRole<'a>],
        absolute: &[&str],
        units: &str,
    ) -> Result<(), String> {
        if roles.is_empty() {
            return Ok(());
        }
        let line = block.text.clone();
        let op = &self.op;
        let mut absolute_words: OrdMap<(WordRole<'a>, Decimal)> = OrdMap::new();
        let mut increments: OrdMap<(WordRole<'a>, Decimal)> = OrdMap::new();
        for role in roles {
            let value = match self.read(role, units) {
                Some(value) => value,
                None => {
                    block.refuse("machine-dependent", &quote(&role.token.text), "");
                    return Ok(());
                }
            };
            let axis = role.axis.clone().unwrap_or_default();
            if absolute_words.contains_key(&axis) || increments.contains_key(&axis) {
                block.refuse("word-unknown", &quote(&role.token.text), "");
                return Ok(());
            }
            if absolute.contains(&role.role) {
                absolute_words.insert(&axis, (role.clone(), value));
            } else {
                increments.insert(&axis, (role.clone(), value));
            }
        }
        let start: Vec<(&str, Option<Decimal>)> = PLANE
            .iter()
            .map(|axis| (*axis, self.start(step, axis, units)))
            .collect();
        let start_of = |axis: &str| {
            start
                .iter()
                .find(|(a, _)| *a == axis)
                .and_then(|(_, v)| v.clone())
        };
        let known = start.iter().all(|(_, v)| v.is_some());
        let start_map = || {
            let mut map = OrdMap::new();
            for (axis, value) in &start {
                if let Some(value) = value {
                    map.insert(axis, value.clone());
                }
            }
            map
        };
        let first_of =
            |map: &OrdMap<(WordRole<'a>, Decimal)>| map.iter().next().map(|(_, (r, _))| r.clone());

        if absolute_words.is_empty() {
            let mut approx_of: BTreeMap<String, bool> = BTreeMap::new();
            let mut moved = OrdMap::new();
            for axis in PLANE {
                let value = increments
                    .get(axis)
                    .map(|(_, v)| v.clone())
                    .unwrap_or_else(Decimal::zero);
                moved.insert(axis, value);
            }
            let (new, mut exact) = geom::transform_vector("point-inc", &moved, op)?;
            let mut values = OrdMap::new();
            if exact || !known {
                for axis in PLANE {
                    values.insert(axis, new.get(axis).cloned().unwrap_or_else(Decimal::zero));
                }
            } else {
                exact = false;
                let mut target = OrdMap::new();
                for axis in PLANE {
                    let sum = start_of(axis)
                        .unwrap_or_else(Decimal::zero)
                        .add(moved.get(axis).unwrap_or(&Decimal::zero()), D28);
                    target.insert(axis, sum);
                }
                let (after, _) = geom::transform_vector("point", &target, op)?;
                let (before, _) = geom::transform_vector("point", &start_map(), op)?;
                let like = first_of(&increments).expect("an increment");
                for axis in PLANE {
                    let role = increments
                        .get(axis)
                        .map(|(r, _)| r.clone())
                        .unwrap_or_else(|| like.clone());
                    let places = self.places_of(&role, units);
                    let a = after.get(axis).cloned().unwrap_or_else(Decimal::zero);
                    let b = before.get(axis).cloned().unwrap_or_else(Decimal::zero);
                    let value = Self::rounded(&a, places).sub(&Self::rounded(&b, places), D28);
                    approx_of.insert(axis.to_string(), differs(&value, &a.sub(&b, D28)));
                    values.insert(axis, value);
                }
            }
            for (axis, (role, value)) in increments.iter() {
                let new = values.get(axis).cloned().unwrap_or_else(Decimal::zero);
                let approx = approx_of.get(axis).copied().unwrap_or(false);
                self.put(block, role, Some(value), &new, exact, units, approx)?;
            }
            if self.both && increments.len() == 1 {
                let missing = PLANE
                    .iter()
                    .find(|a| !increments.contains_key(a))
                    .copied()
                    .unwrap_or("Y");
                let value = values.get(missing).cloned().unwrap_or_else(Decimal::zero);
                if !value.is_zero() {
                    let like = first_of(&increments).expect("an increment");
                    let approx = approx_of.get(missing).copied().unwrap_or(false);
                    self.add(
                        block,
                        missing,
                        &self.address_of(&like, missing),
                        &like,
                        &value,
                        exact,
                        units,
                        &line,
                        approx,
                    )?;
                }
            }
            return Ok(());
        }

        let mut target = OrdMap::new();
        let mut approx = false;
        for axis in PLANE {
            if let Some((_, value)) = absolute_words.get(axis) {
                target.insert(axis, value.clone());
            } else if let Some((_, value)) = increments.get(axis) {
                let begin = match start_of(axis) {
                    Some(begin) => begin,
                    None => {
                        block.refuse("position-unknown", &quote(&line), axis);
                        return Ok(());
                    }
                };
                target.insert(axis, begin.add(value, D28));
                approx = approx || self.computed.contains(axis);
            } else if let Some(begin) = start_of(axis) {
                target.insert(axis, begin);
                approx = approx || (self.both && self.computed.contains(axis));
            } else if !self.both {
                let point = match op {
                    Op::Mirror(mirror) => {
                        if axis == "X" {
                            mirror.point.0.clone()
                        } else {
                            mirror.point.1.clone()
                        }
                    }
                    _ => return Err("AttributeError: 'point'".to_string()),
                };
                target.insert(axis, point);
            } else {
                block.refuse("position-unknown", &quote(&line), axis);
                return Ok(());
            }
        }
        let (after, exact) = geom::transform_vector("point", &target, op)?;
        let exact = exact && !approx;
        let after_of = |axis: &str| after.get(axis).cloned().unwrap_or_else(Decimal::zero);
        for (axis, (role, value)) in absolute_words.iter() {
            self.put(
                block,
                role,
                Some(value),
                &after_of(axis),
                exact,
                units,
                false,
            )?;
        }
        let before = if known {
            Some(geom::transform_vector("point", &start_map(), op)?.0)
        } else {
            None
        };
        if self.outside && increments.is_empty() && absolute_words.len() == 1 {
            let missing = PLANE
                .iter()
                .find(|a| !absolute_words.contains_key(a))
                .copied()
                .unwrap_or("Y");
            let open = !self.carried && self.elsewhere.contains(missing);
            if self.keeps(missing) {
                // Mirrored in X, a block needs no Y.
                return Ok(());
            }
            if open {
                block.refuse("position-unknown", &quote(&line), missing);
                return Ok(());
            }
            if let Some(begin) = start_of(missing) {
                if (self.loose && self.both) || after_of(missing) != begin {
                    let like = first_of(&absolute_words).expect("a word");
                    let exact = exact && !self.computed.contains(missing);
                    self.add(
                        block,
                        missing,
                        &self.address_of(&like, missing),
                        &like,
                        &after_of(missing),
                        exact,
                        units,
                        &line,
                        false,
                    )?;
                }
            }
            return Ok(());
        }
        if !increments.is_empty() {
            let before = match before {
                Some(before) => before,
                None => {
                    block.refuse("position-unknown", &quote(&line), "");
                    return Ok(());
                }
            };
            let exact = exact && !PLANE.iter().any(|a| self.computed.contains(*a));
            for (axis, (role, value)) in increments.iter() {
                let a = after_of(axis);
                let b = before.get(axis).cloned().unwrap_or_else(Decimal::zero);
                if exact {
                    let new = a.sub(&b, D28);
                    self.put(block, role, Some(value), &new, exact, units, false)?;
                } else {
                    let places = self.places_of(role, units);
                    let new = Self::rounded(&a, places).sub(&Self::rounded(&b, places), D28);
                    let approx = differs(&new, &a.sub(&b, D28));
                    self.put(block, role, Some(value), &new, exact, units, approx)?;
                }
            }
            return Ok(());
        }
        if self.both && absolute_words.len() == 1 {
            let missing = PLANE
                .iter()
                .find(|a| !absolute_words.contains_key(a))
                .copied()
                .unwrap_or("Y");
            if self.identity {
                return Ok(());
            }
            if let Some(before) = before.as_ref().filter(|_| !self.loose) {
                if Some(&after_of(missing)) == before.get(missing) {
                    return Ok(());
                }
            }
            let like = first_of(&absolute_words).expect("a word");
            self.add(
                block,
                missing,
                &self.address_of(&like, missing),
                &like,
                &after_of(missing),
                exact,
                units,
                &line,
                false,
            )?;
        }
        Ok(())
    }

    /// The address the added word of `axis` is written with.
    pub fn address_of(&self, like: &WordRole<'a>, axis: &str) -> String {
        if matches!(like.role, "centre" | "centre-inc") {
            return centre_word(axis).unwrap_or(axis).to_string();
        }
        axis.to_string()
    }

    /// The arc centre of one block in the XY plane.
    pub fn centres(
        &self,
        block: &mut RunBlock,
        roles: &[WordRole<'a>],
        units: &str,
    ) -> Result<(), String> {
        if roles.is_empty() {
            return Ok(());
        }
        let kinds: BTreeSet<&str> = roles.iter().map(|r| r.role).collect();
        if kinds.len() > 1 {
            let written = quote(&block.text);
            block.refuse(
                "position-unknown",
                &written,
                "a centre written partly absolute",
            );
            return Ok(());
        }
        let mut words: OrdMap<(WordRole<'a>, Decimal)> = OrdMap::new();
        for role in roles {
            let value = match self.read(role, units) {
                Some(value) => value,
                None => {
                    block.refuse("machine-dependent", &quote(&role.token.text), "");
                    return Ok(());
                }
            };
            let axis = role.axis.clone().unwrap_or_default();
            if words.contains_key(&axis) {
                block.refuse("word-unknown", &quote(&role.token.text), "");
                return Ok(());
            }
            words.insert(&axis, (role.clone(), value));
        }
        let kind = roles[0].role;
        let text = block.text.clone();
        if kind == "centre-inc" {
            let mut vector = OrdMap::new();
            for axis in PLANE {
                vector.insert(
                    axis,
                    words
                        .get(axis)
                        .map(|(_, v)| v.clone())
                        .unwrap_or_else(Decimal::zero),
                );
            }
            let (new, exact) = geom::transform_vector("centre-inc", &vector, &self.op)?;
            let new_of = |axis: &str| new.get(axis).cloned().unwrap_or_else(Decimal::zero);
            for (axis, (role, value)) in words.iter() {
                self.put(block, role, Some(value), &new_of(axis), exact, units, false)?;
            }
            if words.len() == 1 {
                let missing = PLANE
                    .iter()
                    .find(|a| !words.contains_key(a))
                    .copied()
                    .unwrap_or("Y");
                if !new_of(missing).is_zero() {
                    let like = words
                        .iter()
                        .next()
                        .map(|(_, (r, _))| r.clone())
                        .expect("a word");
                    self.add(
                        block,
                        missing,
                        &self.address_of(&like, missing),
                        &like,
                        &new_of(missing),
                        exact,
                        units,
                        &text,
                        false,
                    )?;
                }
            }
            return Ok(());
        }
        if words.len() != PLANE.len() {
            let written = quote(&block.text);
            block.refuse(
                "position-unknown",
                &written,
                "an absolute centre with one coordinate",
            );
            return Ok(());
        }
        let mut point = OrdMap::new();
        for axis in PLANE {
            point.insert(
                axis,
                words
                    .get(axis)
                    .map(|(_, v)| v.clone())
                    .unwrap_or_else(Decimal::zero),
            );
        }
        let (new, exact) = geom::transform_vector("centre", &point, &self.op)?;
        for (axis, (role, value)) in words.iter() {
            let target = new.get(axis).cloned().unwrap_or_else(Decimal::zero);
            self.put(block, role, Some(value), &target, exact, units, false)?;
        }
        Ok(())
    }

    /// AD-42: the arc direction and the compensation side, from the data.
    pub fn swap(&mut self, block: &mut RunBlock, roles: &[WordRole<'a>]) -> Result<(), String> {
        let codes = self.tracker.codes;
        for role in roles {
            let token = &role.token;
            let (text, pair) = if role.role == "code-arc" || role.role == "code-comp" {
                let flag = if role.role == "code-arc" {
                    "arcDirection"
                } else {
                    "compSide"
                };
                let entry = role.entry.as_ref().map(geom::Ent::json).unwrap_or(&NULL);
                let partner = match geom::swap_partner(entry, codes, flag)? {
                    Some(partner) => partner,
                    None => {
                        block.refuse("swap-unknown", &quote(&token.text), "");
                        continue;
                    }
                };
                let text = geom::partner_text(&token.text, &partner);
                let pair = natural_pair(&modal::py_str(entry.get("code")), &partner);
                (text, pair)
            } else if role.role == "direction" {
                let partner = match geom::swap_word(&token.text, self.profile) {
                    Some(partner) => partner,
                    None => {
                        block.refuse("swap-unknown", &quote(&token.text), "");
                        continue;
                    }
                };
                let pair = natural_pair(&lex::py_strip(&token.text).to_uppercase(), &partner);
                (partner, pair)
            } else {
                continue;
            };
            if text == token.text {
                continue;
            }
            block.edits.push((token.start, token.end, text));
            block.swaps += 1;
            let pairs = if role.role == "code-comp" {
                &mut self.side_pairs
            } else {
                &mut self.arc_pairs
            };
            if !pairs.contains(&pair) {
                pairs.push(pair);
            }
        }
        Ok(())
    }

    // -- the arc check after rounding (AD-44) ---------------------------------------

    /// Walks the written program and checks every arc of a changed block.
    pub fn check_arcs(&mut self, preceding: &[String], written: &[String]) -> Result<(), String> {
        if !self.blocks.iter().any(|b| !b.edits.is_empty() && b.arc) {
            return Ok(());
        }
        let mut tracker = PathTracker::with_entries(
            self.context,
            self.cp,
            Rc::clone(&self.entries),
            false,
            false,
        );
        geom::ensure_data(&mut tracker);
        let mut state: Option<LineState> = None;
        let start = self.first - preceding.len() as i64;
        for (i, text) in preceding.iter().enumerate() {
            let (next, step) = tracker.line(text, start + i as i64, state, false);
            state = Some(next);
            geom::forget_after_call(&step, &mut tracker);
        }
        for (index, text) in written.iter().enumerate() {
            let (next, step) = tracker.line(text, self.first + index as i64, state, true);
            state = Some(next);
            geom::forget_after_call(&step, &mut tracker);
            // The walk pushes one block per line in order, so the block of line `index` is
            // `blocks[index]`; a search from the top for every line made the check quadratic.
            let at = if self.blocks.get(index).is_some_and(|b| b.index == index) {
                index
            } else {
                match self.blocks.iter().position(|b| b.index == index) {
                    Some(at) => at,
                    None => continue,
                }
            };
            if self.blocks[at].edits.is_empty() || !self.blocks[at].arc {
                continue;
            }
            // As Python: the units and the start are read with the run's own tracker.
            let units = self.units_of(&step);
            let mut found: Vec<Refusal> = Vec::new();
            if let Some(arc) = &step.arc {
                if arc.plane.0 == "X" && arc.plane.1 == "Y" && arc.form != "radius" {
                    found.extend(geom::check_arcs(std::slice::from_ref(arc), &units));
                }
            }
            let mut radius: Option<WordRole<'a>> = None;
            if step.tokens.iter().any(|t| {
                t.kind == Kind::Word
                    && path::RADIUS_WORDS
                        .contains(&t.address.as_deref().unwrap_or("").to_uppercase().as_str())
            }) {
                let roles = geom::roles_in(&geom::block_of(&step, &tracker));
                radius = roles.into_iter().find(|r| {
                    r.role == "radius"
                        && path::RADIUS_WORDS.contains(
                            &r.token
                                .address
                                .as_deref()
                                .unwrap_or("")
                                .to_uppercase()
                                .as_str(),
                        )
                });
            }
            if let Some(radius) = radius {
                let data = geom::data_of(&tracker);
                let (value, _) =
                    geom::read_word_in(&radius, &tracker, data, Some(&units), self.context);
                let ends: Vec<Option<Decimal>> = PLANE
                    .iter()
                    .map(|axis| self.start(&step, axis, &units))
                    .collect();
                let after: Vec<Option<Decimal>> = PLANE
                    .iter()
                    .map(|axis| path::position(&step.after, axis).cloned())
                    .collect();
                if let (Some(value), true, true) = (
                    value,
                    ends.iter().all(Option::is_some),
                    after.iter().all(Option::is_some),
                ) {
                    let end: Vec<Decimal> = PLANE
                        .iter()
                        .zip(after.iter())
                        .map(|(axis, v)| {
                            in_units(&tracker, axis, v.as_ref().expect("known"), &units)
                        })
                        .collect();
                    let ends: Vec<Decimal> = ends.into_iter().map(|v| v.expect("known")).collect();
                    if let Some(refusal) = geom::check_chord(
                        step.line,
                        (&ends[0], &ends[1]),
                        (&end[0], &end[1]),
                        &value,
                        &units,
                    ) {
                        found.push(refusal);
                    }
                }
            }
            let block = &mut self.blocks[at];
            for mut refusal in found {
                refusal.line = block.line;
                refusal.written = quote(&block.text);
                block.refusals.push(refusal);
            }
        }
        Ok(())
    }

    // -- the result ---------------------------------------------------------------

    pub fn refused(&self) -> Vec<&RunBlock> {
        self.blocks
            .iter()
            .filter(|b| !b.refusals.is_empty())
            .collect()
    }

    pub fn apply(&self, lines: &[String]) -> Vec<String> {
        let mut out = lines.to_vec();
        for block in &self.blocks {
            if block.edits.is_empty() {
                continue;
            }
            out[block.index] = splice(&out[block.index], &block.edits);
        }
        out
    }
}

/// The block writes a motion code: whether it is a rapid one.
fn motion_in(step: &Step, tracker: &PathTracker) -> Option<bool> {
    let entries = step.entries.iter().map(|(entry, _, _)| *entry);
    let mut motion = entries.filter(|entry| entry.get("group").as_str() == Some("motion"));
    let sets = tracker.entries.of(motion.next()?).sets;
    Some(sets.text("motion") == Some("rapid"))
}

/// A tracker position along `axis` as a coordinate in `units` (`PlaneRun.start`'s reading).
fn in_units(tracker: &PathTracker, axis: &str, value: &Decimal, units: &str) -> Decimal {
    let value = tracker.axes.geo(axis, value);
    match (tracker.report_units.as_deref(), units) {
        (Some("mm"), "inch") => value.div(&inch(), D28).unwrap_or(value),
        (Some("inch"), "mm") => value.mul(&inch(), D28),
        _ => value,
    }
}

/// The block numbers [`block_numbers`] reads.
#[derive(Clone, Debug, Default)]
pub struct Numbers {
    /// Number -> the lines of the scope that carry it, in the order first met.
    pub scope: Vec<(String, Vec<i64>)>,
    /// The numbers no contour of the scope may use.
    pub outside: Vec<String>,
    /// The contours the cycles above and below the scope name: (first number, last number).
    pub named: Vec<(String, String)>,
    /// Every line read that carries a number: (its line, the number), in line order.
    pub carried: Vec<(i64, String)>,
}

/// The block numbers of the scope and those of the lines above and below it, and the contours
/// a cycle above or below the scope names.
pub fn block_numbers(
    cp: &CompiledProfile,
    preceding: &[String],
    lines: &[String],
    first: i64,
    following: &[String],
    ranges: &[(Regex, Vec<String>)],
) -> Numbers {
    let mut out = Numbers::default();
    let mut state: Option<LineState> = None;
    let mut data = crate::data_entry::DataEntry::of(cp);
    let inside = preceding.len()..preceding.len() + lines.len();
    for (index, text) in preceding
        .iter()
        .chain(lines.iter())
        .chain(following.iter())
        .enumerate()
    {
        let line = first + index as i64 - preceding.len() as i64;
        let (tokens, next) = lex::tokenize_line(text, cp, state);
        state = Some(next);
        // The `N` of a data entry (Fanuc `G10 L52` … `G11`) is a parameter number.
        if data
            .as_mut()
            .is_some_and(|data| data.step(&tokens).inside())
        {
            continue;
        }
        for token in &tokens {
            if token.kind != Kind::BlockNumber {
                continue;
            }
            let text = token.value_text.as_deref().unwrap_or(&token.text);
            let number = match geom::number_of(Some(text)) {
                Some(number) => number,
                None => continue,
            };
            out.carried.push((line, number.clone()));
            if inside.contains(&index) {
                match out.scope.iter_mut().find(|(known, _)| *known == number) {
                    Some((_, lines)) => lines.push(line),
                    None => out.scope.push((number, vec![line])),
                }
            } else {
                out.outside.push(number);
            }
        }
        if inside.contains(&index) || ranges.is_empty() {
            continue;
        }
        if let Some(contour) = contour_named(&lex::mask_comments(text, cp), &tokens, ranges) {
            out.outside.push(contour.0.clone());
            out.outside.push(contour.1.clone());
            out.named.push(contour);
        }
    }
    out
}

/// The first and last block number of the contour a line outside the scope names.
pub fn contour_named(
    masked: &str,
    tokens: &[Token],
    ranges: &[(Regex, Vec<String>)],
) -> Option<(String, String)> {
    let mut words: BTreeMap<String, &Token> = BTreeMap::new();
    for token in tokens {
        if let Some(address) = token.address.as_deref() {
            if token.kind == Kind::Word && !address.is_empty() && token.index.is_none() {
                words.insert(address.to_uppercase(), token);
            }
        }
    }
    let chars: Vec<char> = masked.chars().collect();
    for (regex, addresses) in ranges {
        if regex.search(&chars).is_none() {
            continue;
        }
        let word = |address: &str| words.get(address).and_then(|t| t.value_text.as_deref());
        let a = geom::number_of(word(&addresses[0]));
        let b = geom::number_of(word(&addresses[1]));
        if let (Some(a), Some(b)) = (a, b) {
            return Some((a, b));
        }
    }
    None
}

/// Below this a computed value counts as the value itself.
pub fn noise() -> Decimal {
    Decimal::parse("1e-9").expect("a number")
}

/// Whether an increment written as the difference of two rounded points is not the turned
/// increment itself.
pub fn differs(written: &Decimal, wanted: &Decimal) -> bool {
    written.sub(wanted, D28).abs() > noise()
}

/// `G2` before `G3` before `G41`: letters, then the number by its value (`natural`).
fn natural_key(code: &str) -> (String, f64, String) {
    let head = code.trim_end_matches(|c: char| c.is_ascii_digit() || matches!(c, '.' | '+' | '-'));
    let rest = &code[head.len()..];
    let value = rest
        .parse::<f64>()
        .ok()
        .filter(|_| !rest.is_empty())
        .unwrap_or(0.0);
    (head.to_string(), value, rest.to_string())
}

fn natural_pair(a: &str, b: &str) -> String {
    let (ka, kb) = (natural_key(a), natural_key(b));
    let order =
        ka.0.cmp(&kb.0)
            .then(ka.1.partial_cmp(&kb.1).unwrap_or(std::cmp::Ordering::Equal))
            .then(ka.2.cmp(&kb.2));
    if order == std::cmp::Ordering::Greater {
        format!("{} and {}", b, a)
    } else {
        format!("{} and {}", a, b)
    }
}

/// The machine sentence of rotate and mirror: a machine whose reading is not one of the known
/// ones is said to read numbers as written.
pub const PLANE_WORDS: MachineWords = MachineWords {
    fallback: Some("numbers are read as written"),
    ..REFUSE_WORDS
};

/// The machine sentence of rotate and mirror.
pub fn plane_machine_note(context: &Json) -> String {
    machine_note(&machine::machine_params(context), &PLANE_WORDS, None)
}

fn label_of(reason: &str) -> (String, String) {
    match REASON_LABEL.iter().find(|(known, _, _)| *known == reason) {
        Some((_, one, many)) => (one.to_string(), many.to_string()),
        None => (reason.to_string(), reason.to_string()),
    }
}

pub fn plane_message<P: PlaneParams>(
    run: &PlaneRun<'_, P>,
    refused: &[&RunBlock],
    dropped: usize,
) -> String {
    let params = run.params;
    let mut sentences: Vec<String> = Vec::new();
    if !refused.is_empty() {
        let mut counts: Vec<(String, i64)> = Vec::new();
        for block in refused {
            let reason = &block.refusals[0].reason;
            match counts.iter_mut().find(|(known, _)| known == reason) {
                Some((_, count)) => *count += 1,
                None => counts.push((reason.clone(), 1)),
            }
        }
        counts.sort_by_key(|(reason, _)| reason_order(reason));
        let parts: Vec<String> = counts
            .iter()
            .map(|(reason, count)| {
                let (one, many) = label_of(reason);
                format!(
                    "{} {}",
                    thousands(*count),
                    if *count == 1 { one } else { many }
                )
            })
            .collect();
        sentences.push(format!(
            "Nothing was changed: {} cannot be {}: {}.",
            count_text(refused.len() as i64, "block", None),
            params.verb(),
            parts.join(", ")
        ));
    } else {
        let changed: Vec<&RunBlock> = run.blocks.iter().filter(|b| !b.edits.is_empty()).collect();
        let words: i64 = changed.iter().map(|b| b.words).sum();
        let swaps: i64 = changed.iter().map(|b| b.swaps).sum();
        let added: i64 = changed.iter().map(|b| b.added).sum();
        let rounded: i64 = changed.iter().map(|b| b.rounded).sum();
        if changed.is_empty() {
            sentences.push(format!("{}: no word needed a change.", params.headline()));
        } else {
            let mut what = count_text(words, "word", None);
            if swaps != 0 {
                what.push_str(&format!(" and {}", count_text(swaps, "code", None)));
            }
            let mut first = format!(
                "{}: {} on {}",
                params.headline(),
                what,
                count_text(changed.len() as i64, "block", None)
            );
            let mut extras = Vec::new();
            if added != 0 {
                extras.push(format!("{} of them added", thousands(added)));
            }
            if rounded != 0 {
                extras.push(format!("{} rounded", thousands(rounded)));
            }
            if !extras.is_empty() {
                first.push_str(&format!(", {}", extras.join(", ")));
            }
            let pairs: Vec<String> = run
                .arc_pairs
                .iter()
                .chain(run.side_pairs.iter())
                .cloned()
                .collect();
            if !pairs.is_empty() {
                first.push_str(&format!(" ({} swapped)", pairs.join(", ")));
            }
            sentences.push(format!("{}.", first));
        }
        let blank = run
            .blocks
            .iter()
            .any(|b| b.notes.iter().any(|n| n.reason == "blank"));
        let left: Vec<&RunBlock> = run
            .blocks
            .iter()
            .filter(|b| !b.notes.is_empty() && b.notes[0].reason != "blank")
            .collect();
        if !left.is_empty() {
            let returns = left
                .iter()
                .filter(|b| b.notes[0].reason == "machine-position" && has_point_params(run, b))
                .count() as i64;
            let positions = left
                .iter()
                .filter(|b| b.notes[0].reason == "machine-position")
                .count() as i64
                - returns;
            let words_left = left
                .iter()
                .filter(|b| b.notes[0].reason == "word-left")
                .count() as i64;
            let mut parts = Vec::new();
            if returns != 0 {
                parts.push(count_text(
                    returns,
                    "return to the reference point",
                    Some("returns to the reference point"),
                ));
            }
            if positions != 0 {
                parts.push(count_text(
                    positions,
                    "position in machine coordinates",
                    Some("positions in machine coordinates"),
                ));
            }
            if words_left != 0 {
                parts.push(count_text(
                    words_left,
                    "word gEdit cannot place",
                    Some("words gEdit cannot place"),
                ));
            }
            sentences.push(format!(
                "Left {} as written: {}.",
                count_text(left.len() as i64, "block", None),
                parts.join(", ")
            ));
        }
        if blank {
            sentences.push("The workpiece blank (BLK FORM) is left as written.".to_string());
        }
    }
    if dropped != 0 {
        sentences.push(format!(
            "{} further findings are not listed.",
            thousands(dropped as i64)
        ));
    }
    sentences.push(plane_machine_note(run.context));
    sentences.join(" ")
}

/// A machine block whose code takes its axis words as an intermediate point (`G28`). A code
/// whose parameter selects a coordinate system (`machineValue`: Okuma `G15 H0`, `G16 H0`) is
/// none: its block is a position in machine coordinates.
pub fn has_point_params<P: PlaneParams>(run: &PlaneRun<'_, P>, block: &RunBlock) -> bool {
    let detail = &block.notes[0].detail;
    if detail.is_empty() {
        return false;
    }
    match run.tracker.interp.entry(detail) {
        Some(entry) => {
            run.tracker.entries.of(entry).machine_value.is_none()
                && !as_dict(entry).get("params").items().is_empty()
                && matches!(as_dict(entry).get("params"), Json::Arr(_))
        }
        None => false,
    }
}

/// One error per refused block (its first reason), the information rows, and, on a written
/// run, the warnings and one row for the rounded blocks; in line order.
pub fn plane_findings<P: PlaneParams>(
    run: &PlaneRun<'_, P>,
    refused: &[&RunBlock],
) -> Result<(Vec<Json>, usize), String> {
    let mut rows: Vec<(i64, u8, Json)> = Vec::new();
    let mut warnings: Vec<(i64, u8, Json)> = Vec::new();
    for block in &run.blocks {
        if let Some(first) = block.refusals.first() {
            rows.push((block.line, 0, finding_of(first, run.run_reasons)?));
        }
        for note in &block.notes {
            rows.push((block.line, 1, finding_of(note, run.run_reasons)?));
        }
    }
    if refused.is_empty() {
        let changed: Vec<&RunBlock> = run.blocks.iter().filter(|b| !b.edits.is_empty()).collect();
        let rounded: Vec<&&RunBlock> = changed.iter().filter(|b| b.rounded != 0).collect();
        if let Some(first) = rounded.first() {
            let mut row = finding_of(
                &Refusal::new(first.line, "rounded", &quote(&first.text), ""),
                run.run_reasons,
            )?;
            if rounded.len() > 1 {
                if let Json::Obj(obj) = &mut row {
                    let message = obj
                        .get("message")
                        .and_then(Json::as_str)
                        .unwrap_or("")
                        .to_string();
                    let mut cut: Vec<char> = message.chars().collect();
                    cut.pop();
                    let cut: String = cut.into_iter().collect();
                    obj.insert(
                        "message",
                        Json::Str(format!(
                            "{} (the first of {}).",
                            cut,
                            count_text(rounded.len() as i64, "rounded block", None)
                        )),
                    );
                }
            }
            rows.push((first.line, 1, row));
        }
        if let Some(first) = changed.first() {
            let line = first.line;
            let done = match run.name {
                "rotate" => "turned",
                _ => "mirrored",
            };
            let mut unwritten = run.start_unwritten.as_ref();
            if let Some((shift, at)) = &run.shift_above {
                let mut more = String::new();
                let same = |(_, cause): &&(i64, Option<Opened>)| {
                    cause.as_ref().is_some_and(|cause| cause.line == *at)
                };
                if let Some((from, _)) = unwritten.filter(same) {
                    more = format!(" It also leaves open where the tool stands: the moves from line {from} are {done} as they are written, the point they start from is not.");
                    unwritten = None;
                }
                let mut out = Obj::new();
                out.insert("line", Json::Int(line));
                out.insert("severity", Json::from("warning"));
                out.insert("message", Json::Str(format!("{} (line {}) sets or shifts the coordinate system above the selection. The values of the form count in the coordinates of the selection, from the shifted zero point.{} Check the result.", shift, at, more)));
                out.insert("reason", Json::from("shift-above"));
                warnings.push((line, 2, Json::Obj(out)));
            }
            let lines: Vec<i64> = changed.iter().map(|block| block.line).collect();
            let selected = (run.first, run.last);
            let code = run
                .in_force
                .unknown_to(&run.unknown_above, selected, &lines);
            if let Some((code, at)) = code.filter(|_| run.selection) {
                let mut out = Obj::new();
                out.insert("line", Json::Int(line));
                out.insert("severity", Json::from("warning"));
                out.insert(
                    "message",
                    Json::Str(geom::unknown_code_note(&code, at, &run.tracker.interp)),
                );
                out.insert("reason", Json::from("unknown-code-note"));
                warnings.push((line, 2, Json::Obj(out)));
            }
            if let Some((at, message)) = &run.starts_again {
                let mut out = Obj::new();
                out.insert("line", Json::Int(*at));
                out.insert("severity", Json::from("warning"));
                out.insert("message", Json::from(message.as_str()));
                out.insert("reason", Json::from("program-again"));
                warnings.push((*at, 2, Json::Obj(out)));
            }
            if let Some((at, message)) = &run.behind {
                let mut out = Obj::new();
                out.insert("line", Json::Int(*at));
                out.insert("severity", Json::from("warning"));
                out.insert("message", Json::from(message.as_str()));
                out.insert("reason", Json::from("move-behind"));
                warnings.push((*at, 2, Json::Obj(out)));
            }
            if let Some((at, cause)) = unwritten {
                let why = match cause {
                    None => "No line above this block says where the tool stands.".to_string(),
                    Some(Opened { line, text, meets, .. }) if *meets => format!("Where the tool stands before this block is not known: the program can come to line {line} ({text}) from another place."),
                    Some(Opened { line, text, .. }) => format!("Where the tool stands before this block is not known: line {line} ({text}) leaves it open."),
                };
                let mut out = Obj::new();
                out.insert("line", Json::Int(*at));
                out.insert("severity", Json::from("warning"));
                out.insert("message", Json::Str(format!("{why} The moves from there are {done} as they are written, the point they start from is not. Check that point.")));
                out.insert("reason", Json::from("start-unwritten"));
                warnings.push((*at, 2, Json::Obj(out)));
            }
            for reason in ["climb-milling", "tool-nose"] {
                if warning_applies(reason, run.name) {
                    warnings.push((line, 2, geom::warning_of(reason, line)?));
                }
            }
            if let Some(helix) = changed.iter().find(|b| b.helix) {
                if warning_applies("helix-hand", run.name) {
                    warnings.push((helix.line, 2, geom::warning_of("helix-hand", helix.line)?));
                }
            }
        }
    }
    rows.sort_by_key(|row| (row.0, row.1));
    let room = PLANE_MAX_FINDINGS.saturating_sub(warnings.len());
    let cut = Findings::cut(rows, room);
    let dropped = cut.dropped;
    let mut kept = cut.items;
    kept.extend(warnings);
    kept.sort_by_key(|row| (row.0, row.1));
    Ok((kept.into_iter().map(|row| row.2).collect(), dropped))
}

fn warning_applies(reason: &str, name: &str) -> bool {
    geom::WARNINGS
        .iter()
        .find(|(known, _, _)| *known == reason)
        .is_some_and(|(_, ops, _)| ops.contains(&name))
}

/// What a selection whose lines above were not sent does not know (`selection-unprimed`).
pub const PLANE_IN_FORCE: &str =
    "the distance mode, the units, a frame, a cycle, an arc direction and a compensation side";

/// The `main` of rotate and mirror: `script` is the name in the messages, `make` builds the
/// form from `(values, profile, context)`, `run_reasons` the texts of the run's own refusals.
pub fn plane_main<P: PlaneParams>(
    script: &str,
    context: &Json,
    lines: &[String],
    make: impl FnOnce(&Json, &Json, &Json) -> Result<P, String>,
    run_reasons: &[(&str, &str)],
) -> Outcome {
    let setup = match prepare(script, context, lines, make) {
        Ok(setup) => setup,
        Err(outcome) => return outcome,
    };
    match plane_run(script, &setup, run_reasons) {
        Ok(payload) => Outcome::ok(&payload),
        Err(message) => Outcome::refused(&message),
    }
}

fn plane_run<P: PlaneParams>(
    script: &str,
    setup: &Setup<'_, P>,
    run_reasons: &[(&str, &str)],
) -> Result<Json, String> {
    let context = setup.context;
    if setup.codes.is_empty() {
        let message = format!(
            "Nothing was changed: this run had no code database, so it cannot tell a move from a cycle, a frame or a machine position. {}",
            plane_machine_note(context)
        );
        return Ok(script::envelope(&setup.text(), Some(&message), Some(&[])));
    }
    let scope = &setup.scope;
    if scope.unprimed() {
        return Ok(unprimed_envelope(
            &setup.text(),
            scope.first,
            script,
            &plane_machine_note(context),
            PLANE_IN_FORCE,
            "changed",
        ));
    }
    if let Some(refused) = setup.unclosed_refusal(&plane_machine_note(context)) {
        return Ok(refused);
    }
    // The jumps of every line that can be read count, those behind an open data entry cannot.
    let following = following_lines(context).filter(|_| scope.selection);
    let mut run = walked(setup, run_reasons, following.as_deref(), false)?;
    if run.zero_refused() && has_one_zero(setup, following.as_deref()) {
        run = walked(setup, run_reasons, following.as_deref(), true)?;
    }
    let written = run.apply(setup.lines);
    if run.refused().is_empty() && (!run.exact || run.blocks.iter().any(|b| b.rounded != 0)) {
        run.check_arcs(&scope.preceding, &written)?;
    }
    let refused = run.refused();
    let (findings, dropped) = plane_findings(&run, &refused)?;
    let message = plane_message(&run, &refused, dropped);
    let text = if refused.is_empty() {
        written.join("\n")
    } else {
        setup.text()
    };
    let payload = script::envelope(&text, Some(&message), Some(&findings));
    Ok(say_open_ahead(setup.unclosed_data(), setup.lines, payload))
}
/// The run behind its walk through the program.
fn walked<'a, P: PlaneParams>(
    setup: &'a Setup<'a, P>,
    run_reasons: &'a [(&'a str, &'a str)],
    following: Option<&[String]>,
    one_zero: bool,
) -> Result<PlaneRun<'a, P>, String> {
    let (context, scope) = (setup.context, &setup.scope);
    let mut run = PlaneRun::new(
        context,
        &setup.cp,
        Rc::clone(&setup.codes),
        &setup.params,
        run_reasons,
    );
    run.one_zero = one_zero;
    run.known_below = setup.known_below();
    if scope.selection {
        let program = whole_program(context, scope, setup.lines, following);
        run.in_force = InForce::read(&setup.cp, &setup.codes, &program.lines, program.first);
        run.in_force
            .read_keywords(context, &setup.cp, &setup.codes, &program.lines);
        run.tracker.enters = std::mem::take(&mut run.in_force.enters);
        run.tracker.joins = run.in_force.joins();
        run.met = run.tracker.joins.clone();
    } else if !run.identity {
        let lines: Vec<&str> = setup.lines.iter().map(String::as_str).collect();
        run.met = in_force::joins(&setup.cp, &setup.codes, &lines, scope.first);
        if run.both && !run.lathe_z {
            run.tracker.joins = run.met.clone();
        }
    }
    run.walk(&scope.preceding, setup.lines, scope.first)?;
    Ok(run)
}

/// Whether the program selects one and the same zero point everywhere, does it before its first
/// move and its first jump, and has nothing that shifts it or may do so.
fn has_one_zero<P: PlaneParams>(setup: &Setup<'_, P>, following: Option<&[String]>) -> bool {
    let program = whole_program(setup.context, &setup.scope, setup.lines, following);
    let codes = Rc::clone(&setup.codes);
    let mut tracker = PathTracker::with_entries(setup.context, &setup.cp, codes, false, true);
    let (mut state, mut zero) = (None, None::<String>);
    for (at, text) in program.lines.iter().enumerate() {
        let (next, step) = tracker.line(text, program.first + at as i64, state, false);
        state = Some(next);
        geom::observe(&step, &mut tracker);
        // A part of the program that runs again has the same codes; another program may not.
        let part = |(_, code, _): &(&Json, String, Kind)| code.starts_with("CALL LBL");
        let calls = geom::call_at(&geom::block_of(&step, &tracker)).is_some();
        if (calls && !step.entries.iter().any(part))
            || !step.unknown_codes.is_empty()
            || step.kind == "frame"
            || geom::shift_in(&step, &tracker) == Some(true)
        {
            return false;
        }
        match geom::system_in(&step, &tracker) {
            Some(None) => return false,
            Some(Some(system)) => match &zero {
                Some(zero) if *zero != system => return false,
                None if geom::may_not_run(&step) => return false,
                _ => zero = Some(system),
            },
            None => {}
        }
        if zero.is_none() && (step.kind == "move" || step.parts || !step.flow.is_empty()) {
            return false;
        }
    }
    zero.is_some()
}
