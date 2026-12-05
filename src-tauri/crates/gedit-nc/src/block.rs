//! What the word commands share: Scale feed rates, Scale spindle speeds and the Tool list.
//!
//! The port of `_nc_block.py`; see that file for the rules. A block may run over several
//! lines (Klartext `~`, Okuma `$`), and a code on any of them counts for the whole block:
//! [`BlockReader`] hands a command the lines of one block together and [`BlockFlags`] is what
//! the whole block says about its words.
//!
//! Where Python tells two tokens apart by identity, this module names a token by the index of
//! its line in the input and its place in that line.

use std::borrow::Cow;
use std::collections::HashMap;

use crate::decimal::{Context, Decimal};
use crate::json::{float_repr, py_repr, Json};
use crate::lex::{self, CompiledProfile, Kind, LineState, Token};
use crate::modal::{py_str, FeedModeTracker};

/// At most this many findings by default; the rest are counted in the message.
pub const MAX_FINDINGS: usize = 200;

fn upper(text: &str) -> String {
    text.to_uppercase()
}

// -- parameters and numbers ----------------------------------------------------

/// A parameter value as an exact decimal string, or `None` when it is not a number.
pub fn decimal_text(value: &Json) -> Option<String> {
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

/// One numeric parameter as a decimal string. An unusable value is an error, not a guess.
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
    match decimal_text(value) {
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

/// `'keep'` or a decimal count; `default` when the field is empty. Anything else is an error.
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

/// A decimal as short text, never in exponent form: `90.0` is `90`.
pub fn trim(value: &Decimal) -> String {
    value.normalize(Context::DEFAULT).to_plain()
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

/// `1 feed rate` / `4 feed rates`.
pub fn count_text(count: i64, singular: &str, plural: Option<&str>) -> String {
    let noun = if count == 1 {
        singular.to_string()
    } else {
        plural.map_or_else(|| format!("{}s", singular), str::to_string)
    };
    format!("{} {}", thousands(count), noun)
}

/// The exact value of a written number (what `format_number` wrote). `Err` for anything
/// else, which a caller only ever meets through a bug.
pub fn exact_value_of_text(text: &str) -> Result<Decimal, String> {
    lex::decimal_of_text(text)
        .ok_or_else(|| format!("not a number: {}", py_repr(&Json::from(text))))
}

/// `no decimals` / `1 decimal` / `3 decimals`.
pub fn decimals_text(count: i64) -> String {
    if count <= 0 {
        "no decimals".to_string()
    } else if count == 1 {
        "1 decimal".to_string()
    } else {
        format!("{} decimals", count)
    }
}

/// How this value was written, for a finding: `no decimals`, `1 decimal` ...
pub fn written_precision(token: &Token) -> String {
    match &token.value {
        Some(value) if value.has_point => decimals_text(
            value
                .frac_part
                .as_deref()
                .map_or(0, |frac| frac.chars().count() as i64),
        ),
        _ => "no decimals".to_string(),
    }
}

/// The number format a scale run writes with, and the one rule that protects a value: where
/// the decimal point is significant, a value written without a point is never given one.
#[derive(Clone, Debug)]
pub struct NumberFormat {
    pub fmt: Json,
    pub decimals: Decimals,
    pub decimal_point_significant: bool,
    pub whole_fmt: Json,
}

fn with_decimals(fmt: &Json, count: i64) -> Json {
    let mut out = fmt.as_obj().cloned().unwrap_or_default();
    out.insert("decimals", Json::Int(count));
    Json::Obj(out)
}

impl NumberFormat {
    pub fn new(profile: &Json, decimals: Decimals) -> NumberFormat {
        let mut fmt = lex::number_format_of(profile);
        if let Decimals::Count(count) = decimals {
            fmt = with_decimals(&fmt, count);
        }
        let whole_fmt = with_decimals(&fmt, 0);
        NumberFormat {
            fmt,
            decimals,
            decimal_point_significant: profile
                .get("syntax")
                .get("decimalPointSignificant")
                .is_true(),
            whole_fmt,
        }
    }

    /// The number format for this value, and whether it had to be kept whole.
    pub fn format_for(&self, token: &Token) -> (&Json, bool) {
        let fixed = matches!(self.decimals, Decimals::Count(count) if count > 0);
        if self.decimal_point_significant
            && fixed
            && token.value.as_ref().is_some_and(|value| !value.has_point)
        {
            (&self.whole_fmt, true)
        } else {
            (&self.fmt, false)
        }
    }

    /// A decimal string written the way the profile and the original literal ask for, and
    /// whether a fixed decimal count had to be dropped to keep a point-less value point-less.
    pub fn write(&self, value: &str, token: &Token) -> Result<(String, bool), String> {
        let (fmt, whole) = self.format_for(token);
        let text = lex::format_number(
            value,
            token.value.as_ref(),
            fmt,
            self.decimal_point_significant,
        )?;
        Ok((text, whole))
    }

    /// How the **result** was written, which is what a finding has to name.
    pub fn result_precision(&self, token: &Token) -> String {
        let (_, whole) = self.format_for(token);
        if whole {
            return "no decimals".to_string();
        }
        match self.decimals {
            Decimals::Keep => written_precision(token),
            Decimals::Count(count) => decimals_text(count),
        }
    }
}

// -- findings and edits ----------------------------------------------------------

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
        let mut obj = crate::json::Obj::new();
        obj.insert("line", Json::Int(self.line));
        obj.insert("severity", Json::from(self.severity.as_str()));
        obj.insert("message", Json::from(self.message.as_str()));
        Json::Obj(obj)
    }
}

/// The findings of a run, capped so that a huge program cannot flood the panel.
#[derive(Clone, Debug)]
pub struct Findings {
    pub items: Vec<Finding>,
    pub dropped: usize,
    pub limit: usize,
}

impl Default for Findings {
    fn default() -> Findings {
        Findings::new(MAX_FINDINGS)
    }
}

impl Findings {
    pub fn new(limit: usize) -> Findings {
        Findings {
            items: Vec::new(),
            dropped: 0,
            limit,
        }
    }

    pub fn add(&mut self, line: i64, severity: &str, message: impl Into<String>) {
        if self.items.len() >= self.limit {
            self.dropped += 1;
            return;
        }
        self.items.push(Finding::new(line, severity, message));
    }

    /// The findings, by line; one line keeps its order.
    pub fn in_line_order(&self) -> Vec<Finding> {
        let mut out = self.items.clone();
        out.sort_by_key(|finding| finding.line);
        out
    }
}

/// Replaces the given spans of `line` (offsets in characters). The spans come from tokens, so
/// they never overlap.
pub fn apply_edits(line: &str, edits: &[(usize, usize, String)]) -> String {
    let chars: Vec<char> = line.chars().collect();
    let mut sorted: Vec<&(usize, usize, String)> = edits.iter().collect();
    sorted.sort();
    let mut out = String::with_capacity(line.len());
    let mut at = 0usize;
    for (start, end, text) in sorted {
        let start = (*start).min(chars.len());
        if at < start {
            out.extend(&chars[at..start]);
        }
        out.push_str(text);
        at = *end;
    }
    if at < chars.len() {
        out.extend(&chars[at..]);
    }
    out
}

// -- the words and the codes of a block ------------------------------------------

/// True for an address written with `=` (plan §7.5): `F=R1`, `SB=1200`, `M3=3`, and an
/// indexed one (`M[2]=3`).
pub fn assignment_word(token: &Token) -> bool {
    let address = match token.address.as_deref() {
        Some(address) if token.kind == Kind::Word && !address.is_empty() => address,
        _ => return false,
    };
    if token.index.is_some() {
        return true;
    }
    match token.text.split_once('=') {
        Some((head, _)) => upper(lex::py_strip(head)) == upper(address),
        None => false,
    }
}

/// The code-database entries of the codes these tokens write, in written order.
pub fn block_entries<'a>(tokens: &[Token], tracker: &FeedModeTracker<'a>) -> Vec<&'a Json> {
    let mut out = Vec::new();
    for (i, token) in tokens.iter().enumerate() {
        let written: String = match token.kind {
            Kind::Word => {
                let address = token.address.as_deref().unwrap_or("");
                if !address.is_empty() && !assignment_word(token) {
                    format!("{}{}", address, token.value_text.as_deref().unwrap_or(""))
                } else {
                    String::new()
                }
            }
            Kind::Call => token.address.clone().unwrap_or_default(),
            Kind::Keyword => {
                let name = match token.address.as_deref() {
                    Some(address) if !address.is_empty() => address,
                    _ => token.text.as_str(),
                };
                let mut number = token.value_text.as_deref();
                if number.is_none() {
                    if let Some(next) = tokens[i + 1..]
                        .iter()
                        .find(|next| next.kind != Kind::Whitespace)
                    {
                        if next.address.is_none() && next.value_text.is_some() {
                            number = next.value_text.as_deref();
                        }
                    }
                }
                match number {
                    Some(number) => {
                        let full = format!("{} {}", name, number);
                        if tracker.entry(&full).is_some() {
                            full
                        } else {
                            name.to_string()
                        }
                    }
                    None => name.to_string(),
                }
            }
            _ => continue,
        };
        if written.is_empty() {
            continue;
        }
        if let Some(entry) = tracker.entry(&written) {
            out.push(entry);
        }
    }
    out
}

/// Puts the tracker into the state the control powers on in (`modal.initial` of the
/// effective profile) and answers the database entries of the power-on codes.
pub fn power_on_state<'a>(
    tracker: &mut FeedModeTracker<'a>,
    cp: &CompiledProfile,
) -> Vec<&'a Json> {
    let codes: Vec<&str> = match cp.profile.get("modal").get("initial").as_obj() {
        Some(initial) => initial
            .iter()
            .filter_map(|(_, value)| value.as_str())
            .filter(|code| !code.is_empty())
            .collect(),
        None => Vec::new(),
    };
    if codes.is_empty() {
        return Vec::new();
    }
    let (tokens, _) = lex::tokenize_line(&codes.join(" "), cp, None);
    tracker.update(&tokens, false);
    block_entries(&tokens, tracker)
}

/// The code of the block that declares `address` as a parameter of its own, or `None`. Only a
/// code that is no thread anywhere counts.
pub fn plain_owner_of<'a>(address: &str, entries: &[&'a Json]) -> Option<&'a str> {
    let wanted = upper(address);
    for entry in entries {
        if entry.get("pitchFeed").is_true() || entry.get("pitchFeedAmbiguous").is_true() {
            continue;
        }
        for param in entry.get("params").items() {
            if param.as_obj().is_none() {
                continue;
            }
            let written = match param.get("address") {
                Json::Null | Json::Bool(false) => String::new(),
                other => py_str(other),
            };
            if upper(&written) == wanted {
                return entry.get("code").as_str().filter(|code| !code.is_empty());
            }
        }
    }
    None
}

/// The mode a feed word is written in: its own address (Klartext `FU`, `FZ`) wins over `mode`.
pub fn feed_mode_of<'t>(token: &'t Token, mode: &'t str, words: &[&str]) -> &'t str {
    match token.address.as_deref() {
        Some(address) if words.contains(&address) => address,
        _ => mode,
    }
}

/// The arguments of a call as written, split at the commas between them. An empty argument
/// keeps its place; a comma inside a string, a bracket or a nested call does not split.
pub fn call_arguments(text: Option<&str>) -> Vec<String> {
    let text = match text {
        Some(text) => text,
        None => return Vec::new(),
    };
    let mut out = Vec::new();
    let mut current = String::new();
    let mut depth = 0i64;
    let mut quoted = false;
    for c in text.chars() {
        if quoted {
            quoted = c != '"';
        } else if c == '"' {
            quoted = true;
        } else if c == '(' || c == '[' {
            depth += 1;
        } else if c == ')' || c == ']' {
            depth -= 1;
        } else if c == ',' && depth == 0 {
            out.push(lex::py_strip(&current).to_string());
            current.clear();
            continue;
        }
        current.push(c);
    }
    out.push(lex::py_strip(&current).to_string());
    out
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

// -- a block, not a line (T090) --------------------------------------------------

/// One line of a block: where it stands, its tokens, and what the tracker said after it.
#[derive(Clone, Debug)]
pub struct BlockLine<'a, 'l> {
    /// The place of the line in the input, counted from the reader's `start`.
    pub index: usize,
    pub text: &'l str,
    pub tokens: Vec<Token>,
    /// The line starts with a marker that continues the block above (Okuma `$`).
    pub head: bool,
    /// The database entries of the line's codes ([`block_entries`]).
    pub entries: Vec<&'a Json>,
    /// `(entry, token kind)` of every code the line writes.
    pub written: Vec<(&'a Json, Kind)>,
    /// The place of a word in `tokens` that a function of the block owns -> that function's
    /// code (`ownWords`).
    pub owners: HashMap<usize, String>,
}

/// Reads lines and hands them back one **block** at a time ([`BlockReader::blocks`]).
pub struct BlockReader<'c> {
    pub cp: &'c CompiledProfile,
    /// The tokenizer state after the last line read.
    pub state: Option<LineState>,
}

impl<'c> BlockReader<'c> {
    pub fn new(cp: &'c CompiledProfile, state: Option<LineState>) -> BlockReader<'c> {
        BlockReader { cp, state }
    }

    /// The lines grouped into blocks; `index` counts from `start`.
    pub fn blocks<'r, 'l, S: AsRef<str>>(
        &'r mut self,
        lines: &'l [S],
        start: usize,
    ) -> Blocks<'r, 'c, 'l, S> {
        let trailing = self.state.is_some_and(|state| state.continuation);
        Blocks {
            reader: self,
            lines,
            start,
            offset: 0,
            trailing,
        }
    }
}

/// The blocks of some lines, one at a time.
pub struct Blocks<'r, 'c, 'l, S> {
    reader: &'r mut BlockReader<'c>,
    lines: &'l [S],
    start: usize,
    offset: usize,
    trailing: bool,
}

impl<'r, 'c, 'l, S: AsRef<str>> Blocks<'r, 'c, 'l, S> {
    /// The next block, or `None` at the end. (Not an `Iterator`: the lines a block borrows
    /// carry the lifetime of the code database, which the caller chooses.)
    pub fn next_block<'a>(&mut self) -> Option<Vec<BlockLine<'a, 'l>>> {
        if self.offset >= self.lines.len() {
            return None;
        }
        let mut block: Vec<BlockLine<'a, 'l>> = Vec::new();
        while self.offset < self.lines.len() {
            let text: &'l str = self.lines[self.offset].as_ref();
            let head = lex::continues_block(text, self.reader.cp);
            if !block.is_empty() && !(self.trailing || head) {
                break;
            }
            let (tokens, state) = lex::tokenize_line(text, self.reader.cp, self.reader.state);
            self.reader.state = Some(state);
            self.trailing = state.continuation;
            block.push(BlockLine {
                index: self.start + self.offset,
                text,
                tokens,
                head,
                entries: Vec::new(),
                written: Vec::new(),
                owners: HashMap::new(),
            });
            self.offset += 1;
        }
        Some(block)
    }
}

/// Applies one line of a block to `tracker` and keeps what only that moment can answer.
/// `owners` asks for the words a function of the block owns, `entries` for the database
/// entries of the line's codes.
pub fn read_line<'a>(
    tracker: &mut FeedModeTracker<'a>,
    line: &mut BlockLine<'a, '_>,
    owners: bool,
    entries: bool,
) {
    tracker.update(&line.tokens, line.head);
    if entries {
        line.entries = block_entries(&line.tokens, tracker);
    }
    line.written = tracker.written_entries();
    if owners && tracker.has_own_words() {
        for (i, token) in line.tokens.iter().enumerate() {
            if token.kind == Kind::Word {
                if let Some(owner) = tracker.own_word_of(i) {
                    line.owners.insert(i, owner.to_string());
                }
            }
        }
    }
}

/// What a whole block says about its words: a code on any of its lines counts for all.
///
/// The protective flags (a thread lead, a code that is a thread somewhere else, a dwell, a
/// tap, a data block) are raised for the whole block when any line raises them; the modes
/// and the cycle in force are the block's at its end.
#[derive(Clone, Debug)]
pub struct BlockFlags<'a> {
    pub feed_mode: String,
    pub css: bool,
    pub active_cycle: Option<String>,
    pub pitch_feed: bool,
    pub pitch_mode: Option<String>,
    pub pitch_feed_ambiguous: bool,
    pub ambiguous_code: Option<String>,
    pub f_not_feed: bool,
    pub f_not_feed_code: Option<String>,
    pub tapping: bool,
    pub tapping_code: Option<String>,
    pub data_code: Option<String>,
    /// `(entry, token kind)` of every code the block writes, in written order.
    pub written: Vec<(&'a Json, Kind)>,
    /// The database entries of the codes the block writes ([`block_entries`]).
    pub entries: Vec<&'a Json>,
    /// `(line index, place in the line)` of an owned word -> the code that owns it.
    owners: HashMap<(usize, usize), String>,
}

fn or_keep(new: &Option<String>, old: Option<String>) -> Option<String> {
    match new {
        Some(text) if !text.is_empty() => Some(text.clone()),
        _ => old,
    }
}

impl<'a> BlockFlags<'a> {
    pub fn new(tracker: &FeedModeTracker<'a>) -> BlockFlags<'a> {
        BlockFlags {
            feed_mode: tracker.feed_mode.clone(),
            css: tracker.css,
            active_cycle: None,
            pitch_feed: false,
            pitch_mode: None,
            pitch_feed_ambiguous: false,
            ambiguous_code: None,
            f_not_feed: false,
            f_not_feed_code: None,
            tapping: false,
            tapping_code: None,
            data_code: None,
            written: Vec::new(),
            entries: Vec::new(),
            owners: HashMap::new(),
        }
    }

    /// Takes what the tracker says after `line`, one line of this block.
    pub fn add(&mut self, tracker: &FeedModeTracker<'a>, line: &BlockLine<'a, '_>) {
        self.feed_mode = tracker.feed_mode.clone();
        self.css = tracker.css;
        self.active_cycle = or_keep(&tracker.active_cycle, self.active_cycle.take());
        self.pitch_mode = or_keep(&tracker.pitch_mode, self.pitch_mode.take());
        self.pitch_feed = self.pitch_feed || tracker.pitch_feed;
        if self.ambiguous_code.is_none() && tracker.pitch_feed_ambiguous {
            self.ambiguous_code = tracker.ambiguous_code.clone();
        }
        self.pitch_feed_ambiguous = self.pitch_feed_ambiguous || tracker.pitch_feed_ambiguous;
        if !self.f_not_feed && tracker.f_not_feed {
            self.f_not_feed = true;
            self.f_not_feed_code = tracker.f_not_feed_code.clone();
        }
        if !self.tapping && tracker.tapping {
            self.tapping = true;
            self.tapping_code = tracker.tapping_code.clone();
        }
        self.data_code = or_keep(&tracker.data_code, self.data_code.take());
        self.written.extend(line.written.iter().copied());
        self.entries.extend(line.entries.iter().copied());
        for (place, owner) in &line.owners {
            self.owners.insert((line.index, *place), owner.clone());
        }
    }

    /// The code of the block that owns the word at `place` of line `line` (`ownWords`).
    pub fn own_word_of(&self, line: usize, place: usize) -> Option<&str> {
        self.owners.get(&(line, place)).map(String::as_str)
    }
}

/// Every token of the block, its lines in order: the line's own for a block of one line.
pub fn block_tokens<'b>(block: &'b [BlockLine<'_, '_>]) -> Cow<'b, [Token]> {
    match block {
        [line] => Cow::Borrowed(&line.tokens),
        lines => Cow::Owned(
            lines
                .iter()
                .flat_map(|line| line.tokens.iter().cloned())
                .collect(),
        ),
    }
}

/// Applies every line of `block` to `tracker` and answers what the block says.
pub fn read_block<'a>(
    tracker: &mut FeedModeTracker<'a>,
    block: &mut [BlockLine<'a, '_>],
    owners: bool,
) -> BlockFlags<'a> {
    let mut flags = BlockFlags::new(tracker);
    for line in block.iter_mut() {
        read_line(tracker, line, owners, true);
        flags.add(tracker, line);
    }
    flags
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn call_arguments_keep_their_places() {
        assert_eq!(
            call_arguments(Some("5,0,2,-30,,-8")),
            vec!["5", "0", "2", "-30", "", "-8"]
        );
        assert_eq!(
            call_arguments(Some("AC(10, 2), \"a,b\" ,[1,2]")),
            vec!["AC(10, 2)", "\"a,b\"", "[1,2]"]
        );
        assert!(call_arguments(None).is_empty());
    }

    #[test]
    fn counts_and_trims_read_like_python() {
        assert_eq!(count_text(1, "feed rate", None), "1 feed rate");
        assert_eq!(count_text(12345, "feed rate", None), "12,345 feed rates");
        assert_eq!(trim(&Decimal::parse("90.0").unwrap()), "90");
        assert_eq!(lower_first("Feed on the way in"), "feed on the way in");
        assert_eq!(lower_first("F word"), "F word");
    }

    #[test]
    fn edits_replace_spans_in_order() {
        let edits = vec![(8, 12, "F90".to_string()), (0, 3, "G1".to_string())];
        assert_eq!(apply_edits("G01 X10 F100", &edits), "G1 X10 F90");
    }

    #[test]
    fn parameters_refuse_what_is_no_number() {
        let values = Json::parse(r#"{"a": "12.5", "b": 3, "c": "x", "d": 0.1, "e": ""}"#).unwrap();
        assert_eq!(
            decimal_param(&values, "a", "A", None),
            Ok(Some("12.5".into()))
        );
        assert_eq!(decimal_param(&values, "b", "B", None), Ok(Some("3".into())));
        assert_eq!(
            decimal_param(&values, "c", "C", None),
            Err("C: 'x' is not a number.".into())
        );
        assert_eq!(
            decimal_param(&values, "d", "D", None),
            Ok(Some("0.1".into()))
        );
        assert_eq!(
            decimal_param(&values, "e", "E", Some("100")),
            Ok(Some("100".into()))
        );
        assert_eq!(
            decimals_param(&Json::from("12"), Decimals::Keep),
            Err("Decimal places: 12 is outside 0 to 10.".into())
        );
        assert_eq!(
            decimals_param(&Json::from(" 3 "), Decimals::Keep),
            Ok(Decimals::Count(3))
        );
    }
}
