//! What is in force, block by block. The Rust twin of `_nc_modal.py`.
//!
//! NC is a modal language: `G95`, a tapping cycle or `G96` stays in force until something
//! cancels it. [`ModalInterpreter`] (plan §7.4, AD-19) is the one interpreter TypeScript,
//! Python and Rust run. It is driven entirely by the code database's `sets` members and by
//! the profile, and no rule in this file names a dialect. [`FeedModeTracker`] is Phase 1's
//! API on top of it, with its P1 attribute values (`G94`, `FU`, …).
//!
//! The rules are AD-19; `_nc_modal.py` states each of them in full and names it where it is
//! applied, and this file keeps the same order and the same names so the two can be read
//! side by side. `tests/fixtures/modal` holds the goldens all three implementations pass.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;

use crate::code_entry::{self, CodeEntries, CodeEntry, Sets};

use crate::data_entry::{DataEntry, Place};
use crate::decimal::Decimal;
use crate::json::{float_repr, Json, Obj};
use crate::lex::{self, CompiledProfile, Kind, LineState, Token};

/// The feed modes plan §7.10 names, for a run without a code database.
const FEED_MODE_CODES: [&str; 3] = ["G93", "G94", "G95"];
/// Constant surface speed on and off, again only for a run without a database.
const CSS_ON: &str = "G96";
const CSS_OFF: &str = "G97";
/// Klartext's feed per revolution and feed per tooth, the P1 fallback names.
const KLARTEXT_FEED_MODES: [&str; 2] = ["FU", "FZ"];
/// The address a plain feed is written with unless the profile says otherwise.
const FEED_ADDRESS: &str = "F";

/// What a group value, a unit or a mode reads as while nothing has said anything.
pub const UNKNOWN: &str = "unknown";

static NULL: Json = Json::Null;

/// A feed unit -> the Phase 1 name for it.
fn mode_of_unit(unit: &str) -> &'static str {
    match unit {
        "inverse-time" => "G93",
        "per-minute" => "G94",
        "per-rev" => "G95",
        "per-tooth" => "FZ",
        "travel-time" => "G931",
        _ => "G94",
    }
}

fn upper(text: &str) -> String {
    text.to_uppercase()
}

fn strip(text: &str) -> &str {
    lex::py_strip(text)
}

/// `text or None`: an empty text is no text.
fn nonempty(text: Option<&str>) -> Option<&str> {
    text.filter(|text| !text.is_empty())
}

/// Python's `str` of a JSON scalar; a profile's values are text, so the rest is a courtesy.
pub(crate) fn py_str(value: &Json) -> String {
    match value {
        Json::Str(text) => text.clone(),
        Json::Null => "None".to_string(),
        Json::Bool(true) => "True".to_string(),
        Json::Bool(false) => "False".to_string(),
        Json::Int(number) => number.to_string(),
        Json::Float(number) => float_repr(*number),
        other => other.dump(),
    }
}

/// One or more ASCII digits (`str.isdigit` for what a tokenizer or a database writes).
fn all_digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

/// Python's `float(text)` for a number written in ASCII, or `None` where it raises.
fn py_float(text: &str) -> Option<f64> {
    let text = strip(text);
    if text.is_empty() || !text.is_ascii() {
        return None;
    }
    let bytes = text.as_bytes();
    let mut cleaned = String::with_capacity(text.len());
    for (i, b) in bytes.iter().enumerate() {
        if *b == b'_' {
            // An underscore only between two digits.
            let between = i > 0
                && bytes[i - 1].is_ascii_digit()
                && bytes.get(i + 1).is_some_and(u8::is_ascii_digit);
            if !between {
                return None;
            }
        } else {
            cleaned.push(*b as char);
        }
    }
    let body = cleaned.trim_start_matches(['+', '-']);
    let first = body.bytes().next()?;
    if !(first.is_ascii_digit() || first == b'.') {
        // Only the spellings of infinity and NaN start with a letter.
        let word = body.to_ascii_lowercase();
        if !matches!(word.as_str(), "inf" | "infinity" | "nan") {
            return None;
        }
    }
    if cleaned.len() - body.len() > 1 {
        return None;
    }
    cleaned.parse::<f64>().ok()
}

// ---------------------------------------------------------------------------
// The code database, indexed
// ---------------------------------------------------------------------------

/// Written code (normalized) -> the place of its entry in `codes`, aliases included, first
/// one wins (`_build_index`).
pub fn build_index(codes: &[Json]) -> HashMap<String, usize> {
    let mut index: HashMap<String, usize> = HashMap::new();
    for (place, entry) in codes.iter().enumerate() {
        if entry.as_obj().is_none() {
            continue;
        }
        let code = match nonempty(entry.get("code").as_str()) {
            Some(code) => code,
            None => continue,
        };
        index.entry(lex::normalize_code(code)).or_insert(place);
        let mut alias = |alias: &str| {
            if !alias.is_empty() {
                index.entry(lex::normalize_code(alias)).or_insert(place);
            }
        };
        match entry.get("aliases") {
            Json::Arr(items) => items.iter().filter_map(Json::as_str).for_each(&mut alias),
            // What Python's `for alias in …` makes of a text or an object.
            Json::Str(text) => text.chars().for_each(|c| alias(&c.to_string())),
            Json::Obj(obj) => obj.iter().for_each(|(key, _)| alias(key)),
            _ => {}
        }
    }
    index
}

/// The code in `tokens` that makes this block's speed word a clamp, or `None` (AD-19 rule
/// 4). The answer is the entry's canonical code, so `G050` and `G50` give `G50`.
pub fn speed_limit_of(codes: &[Json], tokens: &[Token]) -> Option<String> {
    speed_limit_with(&CodeEntries::read(codes), &build_index(codes), tokens)
}

/// [`speed_limit_of`] with the database already read and its index built ([`build_index`]).
pub fn speed_limit_with(
    entries: &CodeEntries,
    index: &HashMap<String, usize>,
    tokens: &[Token],
) -> Option<String> {
    if index.is_empty() {
        return None;
    }
    for code in codes_in(tokens, index) {
        if let Some(place) = index.get(&lex::normalize_code(&code)) {
            let read = &entries[*place];
            let entry = read.json;
            if read.sets.get("speedLimit").is_true() {
                return Some(
                    nonempty(entry.get("code").as_str())
                        .map(str::to_string)
                        .unwrap_or(code),
                );
            }
        }
    }
    None
}

fn one_of<'a>(value: &'a Json, allowed: &[&str]) -> Option<&'a str> {
    value.as_str().filter(|text| allowed.contains(text))
}

/// What the axis words of a block with this code are: `data`, `machine` or `None` (positions
/// in the program's own frame). `wordsAreData` makes every word of the block data.
pub fn axis_words_of(entry: &Json) -> Option<&str> {
    code_entry::axis_words_of(entry)
}

/// `open` or `close` for a code that opens or closes a coordinate frame, else `None`.
pub fn frame_of(entry: &Json) -> Option<&str> {
    one_of(entry.get("frame"), &["open", "close"])
}

/// Whether the block of the code still moves in the zero points before it: `G52.5 G0 X40.` (Mazak
/// series T, EIA/ISO programming manual H740PB0031E, PDF pages 425-426). Such a code opens or
/// closes a frame and shifts the zero point at once; no other one does both.
pub fn moves_first(entry: &Json) -> bool {
    frame_of(entry).is_some()
        && entry.get("shift").is_true()
        && axis_words_of(entry) == Some("data")
}

/// `ratesFor`: what the `S`, `F` and `T` of the block are for instead of the tool in use: the
/// other turret (Mazak `G112`), a macro or the number of the next program.
pub fn rates_for(entry: &Json) -> Option<&str> {
    one_of(
        entry.get("ratesFor"),
        &["other-side", "macro", "next-program"],
    )
}

/// `frameFromStart`: the frame this code ends may be in force from the start of the program.
pub fn from_start(entry: &Json) -> bool {
    entry.get("frameFromStart").is_true()
}

/// The letters of `addresses.axes` that write a position: without those of
/// `addresses.incremental`.
fn position_letters(addresses: &Json) -> HashSet<String> {
    let twins: Vec<String> = match addresses.get("incremental").as_obj() {
        Some(twins) => twins.iter().map(|(twin, _)| upper(twin)).collect(),
        None => Vec::new(),
    };
    let axes = addresses.get("axes").items().iter();
    axes.filter_map(|axis| axis.as_str().map(upper))
        .filter(|axis| !axis.is_empty() && !twins.contains(axis))
        .collect()
}

/// The angle words of `frameZeroWords`, upper case; empty when the entry has none.
fn zero_words_of(entry: &Json) -> Vec<String> {
    entry
        .get("frameZeroWords")
        .items()
        .iter()
        .filter_map(|word| nonempty(word.as_str()).map(upper))
        .collect()
}

/// A code with `frameZeroWords` that opens its frame without any of them: it stands in a block
/// of its own (`alone`), so no other block gives the words later, and nothing says that the bare
/// code ends the frame (`frameWithoutValues`, Okuma `G62`).
fn opens_without_zero_words(entry: &Json) -> bool {
    entry.get("alone").is_true()
        && frame_of(entry) == Some("open")
        && entry.get("frameWithoutValues").as_str() != Some("close")
}

/// `frameEmptyCloses`: the sub-block number whose empty block closes the frames of the
/// code's group, or `None`.
fn empty_closes_of(entry: &Json) -> Option<&str> {
    entry
        .get("frameEmptyCloses")
        .as_str()
        .filter(|value| all_digits(value))
}

/// A value written as a plain number that is zero (`+0`, `-0.000`); anything else is not.
fn is_zero(value: &str) -> bool {
    py_float(value) == Some(0.0)
}

/// `frameIdentity`: the value at which the `frameZeroWords` read as no frame; 0 without one.
fn identity_of(entry: &Json) -> f64 {
    entry
        .get("frameIdentity")
        .as_str()
        .and_then(py_float)
        .unwrap_or(0.0)
}

fn is_identity(value: &str, identity: f64) -> bool {
    py_float(value) == Some(identity)
}

/// A number written plainly: a sign, digits and a point, nothing else (`_PLAIN_NUMBER`).
fn is_plain_number(value: &str) -> bool {
    let body = value.strip_prefix(['+', '-']).unwrap_or(value);
    let (whole, fraction) = match body.split_once('.') {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (body, None),
    };
    let digits = |text: &str| text.bytes().all(|b| b.is_ascii_digit());
    if !digits(whole) || !fraction.is_none_or(digits) {
        return false;
    }
    !whole.is_empty() || fraction.is_some_and(|fraction| !fraction.is_empty())
}

/// `CodeParam.frameZero` (D6-5): the arguments of a call, by their place, that have to read
/// as none for the call to read as no frame at all.
fn zero_args_of(entry: &Json) -> Vec<(usize, &str)> {
    entry
        .get("params")
        .items()
        .iter()
        .enumerate()
        .filter_map(|(i, param)| {
            one_of(param.get("frameZero"), &["zero", "onesDigit"]).map(|kind| (i, kind))
        })
        .collect()
}

/// `CodeParam.frameCloses` (D6-5): an argument that, written as exactly this text, ends the
/// frames of the code's group.
fn close_args_of(entry: &Json) -> Vec<(usize, &str)> {
    entry
        .get("params")
        .items()
        .iter()
        .enumerate()
        .filter_map(|(i, param)| nonempty(param.get("frameCloses").as_str()).map(|text| (i, text)))
        .collect()
}

/// The arguments of a call as written, stripped: commas inside quotes or brackets do not
/// split.
fn split_call_args(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let piece = |from: usize, to: usize| {
        let part: String = chars[from..to].iter().collect();
        strip(&part).to_string()
    };
    let mut out = Vec::new();
    let mut depth = 0i64;
    let mut quoted = false;
    let mut start = 0;
    for (i, ch) in chars.iter().enumerate() {
        if *ch == '"' {
            quoted = !quoted;
        } else if quoted {
            continue;
        } else if *ch == '(' || *ch == '[' {
            depth += 1;
        } else if *ch == ')' || *ch == ']' {
            depth -= 1;
        } else if *ch == ',' && depth == 0 {
            out.push(piece(start, i));
            start = i + 1;
        }
    }
    out.push(piece(start, chars.len()));
    out
}

/// D6-5: an argument written as the value at which it reads as no frame.
fn arg_reads_none(value: &str, kind: &str) -> bool {
    if !is_plain_number(value) {
        return false;
    }
    if kind == "zero" {
        return py_float(value) == Some(0.0);
    }
    let body = value.trim_start_matches(['+', '-']);
    let (whole, fraction) = body.split_once('.').unwrap_or((body, ""));
    if !fraction.trim_matches('0').is_empty() || whole.is_empty() {
        return false;
    }
    whole.ends_with('0')
}

/// D6-5: a call whose arguments read as no frame closes the frames of its group instead of
/// opening one. `args_text` is what stands between the brackets; `None` is never a close.
pub fn zero_call_closes(entry: &Json, args_text: Option<&str>) -> bool {
    let args_text = match args_text {
        Some(text) => text,
        None => return false,
    };
    let zeros = zero_args_of(entry);
    let closes = close_args_of(entry);
    if zeros.is_empty() && closes.is_empty() {
        return false;
    }
    let args = split_call_args(args_text);
    if closes
        .iter()
        .any(|(i, text)| args.get(*i).is_some_and(|arg| arg == text))
    {
        return true;
    }
    !zeros.is_empty()
        && zeros
            .iter()
            .all(|(i, kind)| args.get(*i).is_some_and(|arg| arg_reads_none(arg, kind)))
}

/// Which side of the speed range this code's `S` bounds: `upper`, `lower` or `None` when the
/// code sets no speed limit at all.
pub fn speed_limit_bound_of(entry: &Json) -> Option<&'static str> {
    Sets::of(entry).speed_limit_bound()
}

/// What a code parameter is to a program shift (R8): `tool-axis`, `none`, `other`, `mode`,
/// or `None` when nobody reviewed it.
pub fn position_of(param: &Json) -> Option<&str> {
    one_of(
        param.get("position"),
        &["tool-axis", "none", "other", "mode"],
    )
}

/// `on` or `off` for a code that switches tool centre point control, else `None`.
pub fn tcp_of(entry: &Json) -> Option<&str> {
    Sets::of(entry).tcp()
}

/// `cw` or `ccw`: the direction of the arc this code cuts, or `None`. Only on an entry with
/// `sets.path == 'arc'`.
pub fn arc_direction_of(entry: &Json) -> Option<&str> {
    Sets::of(entry).arc_direction()
}

/// `left` or `right`: the side the tool keeps to under this compensation code, or `None`.
/// Only with `sets.radiusComp == 'on'`.
pub fn comp_side_of(entry: &Json) -> Option<&str> {
    Sets::of(entry).comp_side()
}

/// What the app's validator accepts as a direction word: an ASCII letter, ASCII letters and
/// digits, then the sign (`_DIRECTION_WORD`).
fn is_direction_word(word: &str) -> bool {
    let bytes = word.as_bytes();
    bytes.len() >= 2
        && bytes[0].is_ascii_alphabetic()
        && matches!(bytes[bytes.len() - 1], b'+' | b'-')
        && bytes[1..bytes.len() - 1]
            .iter()
            .all(u8::is_ascii_alphanumeric)
}

/// The profile's `addresses.arcDirectionWords` (Klartext `{"DR+": "ccw", "DR-": "cw"}`), keys
/// upper case, in the profile's order; empty when it has none. A word the validator refuses,
/// a second word for one direction and a key that differs from an earlier one only in case
/// are left out.
pub fn arc_direction_words_of(profile: &Json) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    if let Some(words) = profile.get("addresses").get("arcDirectionWords").as_obj() {
        for (word, direction) in words.iter() {
            if !is_direction_word(word) {
                continue;
            }
            let direction = match one_of(direction, &["cw", "ccw"]) {
                Some(direction) => direction,
                None => continue,
            };
            let key = upper(word);
            if out
                .iter()
                .any(|(known, taken)| *known == key || taken == direction)
            {
                continue;
            }
            out.push((key, direction.to_string()));
        }
    }
    out
}

// -- B1: the two blocks of a lathe roughing or threading cycle ------------------

fn block_params(entry: &Json) -> Vec<&Json> {
    entry
        .get("params")
        .items()
        .iter()
        .filter(|param| nonempty(param.get("address").as_str()).is_some())
        .collect()
}

fn block_of(param: &Json) -> Option<i64> {
    param
        .get("block")
        .as_int()
        .filter(|block| *block == 1 || *block == 2)
}

/// The entry is a two-block cycle that says which of its parameters belongs to which block.
pub fn declares_blocks(entry: &Json) -> bool {
    entry.get("blocks").as_int() == Some(2)
        && block_params(entry)
            .iter()
            .any(|param| block_of(param).is_some())
}

/// Which block of a two-block cycle a block is that writes the addresses `written`: 2 when
/// it writes an address declared for the second block only, else 1 when it writes one
/// declared for the first block (or for both), else `None`.
pub fn cycle_block_of(entry: &Json, written: &[&str]) -> Option<i64> {
    if !declares_blocks(entry) {
        return None;
    }
    let mut first = HashSet::new();
    let mut second = HashSet::new();
    for param in block_params(entry) {
        let address = upper(param.get("address").as_str().unwrap_or(""));
        let block = param.get("block").as_int();
        if block != Some(2) {
            first.insert(address.clone());
        }
        if block != Some(1) {
            second.insert(address);
        }
    }
    let mut wrote_first = false;
    for word in written {
        let address = upper(word);
        if second.contains(&address) && !first.contains(&address) {
            return Some(2);
        }
        if first.contains(&address) {
            wrote_first = true;
        }
    }
    wrote_first.then_some(1)
}

/// Which block of a two-block cycle a block is (P4h, plan §6.10 rule 11; T118): `entries` are
/// the database entries of the codes the block writes, `tokens` every token of the block.
/// `None` when no entry declares blocks, when the words do not tell, and when two such
/// entries answer differently.
pub fn block_cycle_of(entries: &[&Json], tokens: &[Token]) -> Option<i64> {
    let cycles: Vec<&&Json> = entries
        .iter()
        .filter(|entry| declares_blocks(entry))
        .collect();
    if cycles.is_empty() {
        return None;
    }
    let written: Vec<&str> = tokens
        .iter()
        .filter(|token| token.kind == Kind::Word && token.value_text.is_some())
        .filter_map(|token| token.address.as_deref())
        .collect();
    let first = cycle_block_of(cycles[0], &written);
    cycles
        .iter()
        .all(|entry| cycle_block_of(entry, &written) == first)
        .then_some(first)
        .flatten()
}

/// The parameters of `entry` that belong to `block` (declared for it or for both). With
/// `block` `None`, or an entry that does not declare blocks, every parameter.
pub fn params_of_block(entry: &Json, block: Option<i64>) -> Vec<&Json> {
    let params = block_params(entry);
    let block = match block.filter(|block| *block == 1 || *block == 2) {
        Some(block) if declares_blocks(entry) => block,
        _ => return params,
    };
    params
        .into_iter()
        .filter(|param| {
            let declared = param.get("block");
            declared.is_null() || declared.as_int() == Some(block)
        })
        .collect()
}

/// P10 (§7.4 rule 15): the tool axis a bare axis letter names -> the working plane.
fn plane_of_tool_axis(letter: &str) -> Option<&'static str> {
    match letter {
        "Z" => Some("XY"),
        "Y" => Some("ZX"),
        "X" => Some("YZ"),
        _ => None,
    }
}

/// `1` and `01` name the same spindle; a letter is compared without case.
pub fn same_spindle(written: &str, main: &str) -> bool {
    let (a, b) = (strip(written), strip(main));
    if all_digits(a) && all_digits(b) {
        let bare = |text: &'_ str| text.trim_start_matches('0').to_string();
        return bare(a) == bare(b);
    }
    !a.is_empty() && upper(a) == upper(b)
}

/// True for a speed word that names the main spindle by its number (P10, decision 3):
/// `S1=900` and `S[1]=900` while the profile's `addresses.mainSpindle` is `1`.
pub fn names_main_spindle(token: &Token, speed_address: &str, main_spindle: Option<&str>) -> bool {
    let main = match main_spindle {
        Some(main) if !strip(main).is_empty() => main,
        _ => return false,
    };
    let address = match nonempty(token.address.as_deref()) {
        Some(address) if token.kind == Kind::Word => upper(address),
        _ => return false,
    };
    let speed = upper(speed_address);
    if let Some(index) = &token.index {
        return address == speed && same_spindle(index, main);
    }
    if !is_assignment(token) || !address.starts_with(&speed) || address == speed {
        return false;
    }
    same_spindle(&address[speed.len()..], main)
}

/// The number of a spindle without its leading zeros (`S01=` is `S1=`).
fn spindle_number(text: &str) -> String {
    strip(text).trim_start_matches('0').to_string()
}

/// The next token that is not whitespace, or `None`.
fn next_code_token(tokens: &[Token], start: usize) -> Option<&Token> {
    tokens
        .get(start..)?
        .iter()
        .find(|token| token.kind != Kind::Whitespace)
}

/// D7.7 (`syntax.codeSuffix`): `M19.S1`, a code with a name tied to it by a point, and no
/// assignment. Read from the text, because `FeedModeTracker` runs without a profile.
fn is_suffixed(token: &Token) -> bool {
    token.kind == Kind::Word
        && token.index.as_deref().is_some_and(|index| {
            !index.is_empty()
                && token
                    .text
                    .strip_suffix(index)
                    .is_some_and(|code| code.ends_with('.'))
        })
}

/// True for an address written with `=` (plan §7.5, AD-24 `syntax.assignment`): `SB=1200`,
/// `S3=2500`, `M3=3`, `F=R1`, and an indexed one (`S[2]=500`). Such a word is a value and
/// never a code.
pub fn is_assignment(token: &Token) -> bool {
    let address = match nonempty(token.address.as_deref()) {
        Some(address) if token.kind == Kind::Word => address,
        _ => return false,
    };
    if token.index.is_some() {
        return true;
    }
    match token.text.split_once('=') {
        Some((head, _)) => upper(strip(head)) == upper(address),
        None => false,
    }
}

/// The name and the number of the keyword code at `tokens[i]`: a multi-word code carries its
/// number in the next token (`CYCL DEF` + `207`).
fn keyword_parts(tokens: &[Token], i: usize) -> (&str, Option<&str>) {
    let token = &tokens[i];
    let name = nonempty(token.address.as_deref()).unwrap_or(&token.text);
    let mut number = token.value_text.as_deref();
    if number.is_none() {
        if let Some(next) = next_code_token(tokens, i + 1) {
            if next.address.is_none() {
                number = next.value_text.as_deref();
            }
        }
    }
    (name, number)
}

/// The code the keyword at `tokens[i]` writes: joined with its number where the database
/// knows the pair, else the keyword alone.
fn keyword_code(tokens: &[Token], i: usize, index: &HashMap<String, usize>) -> String {
    let (name, number) = keyword_parts(tokens, i);
    joined_code(name, number, index).unwrap_or_else(|| name.to_string())
}

/// Every code this block writes, in the order it wrote them.
fn codes_in(tokens: &[Token], index: &HashMap<String, usize>) -> Vec<String> {
    written_codes(tokens, index)
        .into_iter()
        .map(|(code, _)| code)
        .collect()
}

/// Every code this block writes, with the kind of token that wrote it (`Word`, `Call` or
/// `Keyword`), in written order. An ISO dialect writes a code as an address word, Klartext
/// as a keyword; a `call` token is the code of its identifier; an assignment word is a value
/// and never a code.
pub fn written_codes(tokens: &[Token], index: &HashMap<String, usize>) -> Vec<(String, Kind)> {
    let mut out = Vec::new();
    for (i, token) in tokens.iter().enumerate() {
        match token.kind {
            Kind::Word => {
                if let Some(address) = nonempty(token.address.as_deref()) {
                    if !is_assignment(token) {
                        let value = token.value_text.as_deref().unwrap_or("");
                        out.push((format!("{}{}", address, value), Kind::Word));
                    }
                }
            }
            Kind::Call => {
                if let Some(name) = nonempty(token.address.as_deref()) {
                    out.push((name.to_string(), Kind::Call));
                }
            }
            Kind::Keyword => out.push((keyword_code(tokens, i, index), Kind::Keyword)),
            _ => {}
        }
    }
    out
}

/// A keyword and the number behind it as one code, when the database knows the pair. A
/// sub-block written with a decimal part (`CYCL DEF 19.1`) is the cycle it belongs to when
/// the database has no entry for the sub-block itself. `None` when neither form is known.
fn joined_code(name: &str, number: Option<&str>, index: &HashMap<String, usize>) -> Option<String> {
    let number = number?;
    let joined = format!("{} {}", name, number);
    if index.contains_key(&lex::normalize_code(&joined)) {
        return Some(joined);
    }
    if let Some((whole, part)) = number.split_once('.') {
        if all_digits(whole) && all_digits(part) {
            let joined = format!("{} {}", name, whole);
            if index.contains_key(&lex::normalize_code(&joined)) {
                return Some(joined);
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------
// The modal interpreter (plan §7.4, AD-19)
// ---------------------------------------------------------------------------

/// B1: the addresses a code takes as words of its own behind it (`ownWords`), upper case.
fn own_words_of(entry: &Json) -> BTreeSet<String> {
    entry
        .get("ownWords")
        .items()
        .iter()
        .filter_map(|word| nonempty(word.as_str().map(strip)).map(upper))
        .collect()
}

/// The letters a normalized code starts with: `G` of `G84.2`, `CYCL` of `CYCL DEF 207`.
fn head_of(code: &str) -> &str {
    let end = code
        .char_indices()
        .find(|(_, c)| !c.is_alphabetic())
        .map_or(code.len(), |(at, _)| at);
    &code[..end]
}

/// The active code of a modal group.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupValue {
    pub code: String,
    pub line: i64,
    pub assumed: bool,
    pub from: Option<String>,
}

/// A value with the line that set it and where an assumed one comes from (`units`,
/// `diameter`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Setting {
    pub value: String,
    pub line: i64,
    pub assumed: bool,
    pub from: Option<String>,
}

/// The tool of a tool line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tool {
    pub station: String,
    pub written: String,
    pub line: i64,
}

/// A tool number gEdit cannot read: a variable or an expression (`T#5`, `T=R5`,
/// `TOOL CALL Q5`), or a `T` word the profile's `tool` pattern does not read. The tool of such
/// a line is not known, so nothing may be booked to the tool before it.
pub struct UnreadTool {
    /// The tool word as written, which is what a report calls the tool.
    pub written: String,
    /// The masked line with a numbered tool word in place of the unread one, so that the
    /// trigger and ignore rules read it as they read a numbered tool. The line itself where a
    /// number is written.
    pub probe: Vec<char>,
    /// The tool the word names when it is a call, where no manual page says whether it is one
    /// (`toolCall.unsettled`: `G180 T0202`). The tool in use stays when it is the same.
    pub station: Option<String>,
}

/// The tool word of a line that `toolCall.unsettled` names and `toolCall.ignore` does not.
fn unsettled_call(tokens: &[Token], masked: &[char], cp: &CompiledProfile) -> Option<UnreadTool> {
    let patterns = &cp.patterns;
    let is =
        |pattern: &Option<crate::re::Regex>| pattern.as_ref().is_some_and(|re| re.is_match(masked));
    if !is(&patterns.tool_unsettled) || !is(&patterns.tool_trigger) || is(&patterns.tool_ignore) {
        return None;
    }
    let pattern = patterns.tool.as_ref()?;
    let found = pattern.search(masked)?;
    let (start, end) = found.group(pattern.group_index("tool")?)?;
    let word = tokens
        .iter()
        .find(|token| token.start <= start && start < token.end)?;
    Some(UnreadTool {
        written: strip(&word.text).to_string(),
        probe: masked.to_vec(),
        station: (end > start).then(|| masked[start..end].iter().collect()),
    })
}

/// How deep nested macro calls are followed (`argumentsBehind`): a loop that opens one in every
/// pass must not make the state grow.
const MACRO_CALLS_MAX: usize = 16;

/// The number [`UnreadTool::probe`] writes: long enough for every tool word a profile reads,
/// and with no zero that an ignore rule could take for an offset or an unload.
const PROBE_NUMBER: &str = "1111";

/// The tool a tool change selects for the change after it (`toolCall.next`), as its station
/// and its written word. A variable has no station: that tool is not known.
pub fn next_tool(masked: &[char], cp: &CompiledProfile) -> Option<(String, String)> {
    let pattern = cp.patterns.tool_next.as_ref()?;
    let found = pattern.search(masked)?;
    let text = |(start, end): (usize, usize)| -> String {
        strip(&masked[start..end].iter().collect::<String>()).to_string()
    };
    let station = pattern
        .group_index("tool")
        .and_then(|group| found.group(group))
        .map(text)
        .filter(|station| !station.is_empty())?;
    let read = all_digits(&station) || station.starts_with('"');
    let written = text((found.start(), found.end()));
    Some((if read { station } else { String::new() }, written))
}

/// The word that takes the tool away on a line without a tool change (`toolCall.putsAway`:
/// Okuma `TD=0 M423`).
pub fn puts_away(masked: &[char], cp: &CompiledProfile) -> Option<String> {
    let pattern = cp.patterns.tool_puts_away.as_ref()?;
    let found = pattern.search(masked)?;
    let (start, end) = pattern
        .group_index("word")
        .and_then(|group| found.group(group))
        .unwrap_or((found.start(), found.end()));
    let word: String = masked[start..end].iter().collect();
    Some(strip(&word).to_string())
}

/// The words with letters behind the tool address that call a tool on this line (Okuma
/// `TL=050607 TDG=010012`), as written; a plain `T` word is none.
pub fn named_tool_words(tokens: &[Token], masked: &[char], cp: &CompiledProfile) -> Vec<String> {
    let address = upper(
        cp.profile
            .get("addresses")
            .get("tool")
            .as_str()
            .unwrap_or(""),
    );
    if address.is_empty() {
        return Vec::new();
    }
    let words: Vec<&Token> = tokens
        .iter()
        .filter(|token| token.kind != Kind::Whitespace)
        .collect();
    named_calls(&words, masked, cp, &address)
        .into_iter()
        .map(|at| strip(&words[at].text).to_string())
        .collect()
}

/// A station of zeros only: `T0`, no tool.
pub fn names_no_tool(station: &str) -> bool {
    !station.is_empty() && station.chars().all(|c| c == '0')
}

/// The tool number of this line that gEdit cannot read, or `None`: the first tool word
/// decides. A profile without a tool address (Klartext) writes the number behind its keyword.
/// Where the control has statements (`syntax.statements`), a `T` that the `tool` pattern reads on a
/// line of its own and not on this one is an argument (`#PCALL SUB T3`) and no tool (D7.7).
/// Mirrored by `core/nc/unreadTool.ts`.
pub fn unread_tool(tokens: &[Token], masked: &[char], cp: &CompiledProfile) -> Option<UnreadTool> {
    if let Some(found) = unsettled_call(tokens, masked, cp) {
        return Some(found);
    }
    let address = cp.profile.get("addresses").get("tool").as_str().map(upper);
    match address.filter(|address| !address.is_empty()) {
        Some(address) => unread_word(tokens, masked, cp, &address),
        None => unread_argument(masked, cp),
    }
}

/// True when the profile's `tool` pattern reads a tool number on the line.
fn pattern_reads(masked: &[char], cp: &CompiledProfile) -> bool {
    cp.patterns.tool.as_ref().is_some_and(|pattern| {
        pattern.search(masked).is_some_and(|found| {
            pattern
                .group_index("tool")
                .and_then(|group| found.group(group))
                .is_some_and(|(start, end)| end > start)
        })
    })
}

/// `word` is a tool the `tool` pattern reads where it stands alone, on a control with statements:
/// on a line where the pattern does not read it, it is an argument of what stands before it.
fn is_argument(word: &[char], cp: &CompiledProfile) -> bool {
    cp.patterns.statements.is_some() && pattern_reads(word, cp)
}

/// `T#5`, `T=R5`, `T="ROUGH_"<<R1`, or a `T` with a number the `tool` pattern does not read.
fn unread_word(
    tokens: &[Token],
    masked: &[char],
    cp: &CompiledProfile,
    address: &str,
) -> Option<UnreadTool> {
    let written = |token: &Token| {
        token.kind == Kind::Word
            && upper(token.address.as_deref().unwrap_or("")).starts_with(address)
    };
    if !tokens.iter().any(written) {
        return None;
    }
    let words: Vec<&Token> = tokens
        .iter()
        .filter(|token| token.kind != Kind::Whitespace)
        .collect();
    let is_operator = |at: usize, text: &str| {
        words
            .get(at)
            .is_some_and(|token| token.kind == Kind::Operator && token.text == text)
    };
    let is_value = |at: usize| {
        words
            .get(at)
            .is_some_and(|token| matches!(token.kind, Kind::Variable | Kind::Expression))
    };
    let part = |from: usize, to: usize| -> String {
        let text: String = masked[from.min(masked.len())..to.min(masked.len())]
            .iter()
            .collect();
        strip(&text).to_string()
    };
    let address_of = |token: &Token| match token.kind {
        Kind::Word => upper(token.address.as_deref().unwrap_or("")),
        _ => String::new(),
    };
    // Where the value of a tool word ends, and where the whole word ends; `None` for a word
    // that has none.
    let ends_of = |at: usize| -> Option<(usize, usize)> {
        let token = words[at];
        if token.value.is_some() {
            return Some((token.end, token.end));
        }
        if token.value_text.is_some() {
            let mut last = at;
            while is_operator(last + 1, "<") {
                while is_operator(last + 1, "<") {
                    last += 1;
                }
                if last + 1 < words.len() {
                    last += 1;
                }
            }
            return Some((token.end, words[last].end));
        }
        // `T#[#1]`, `T=#5`: the value is a token of its own.
        let adjacent = is_value(at + 1) && words.get(at + 1).is_some_and(|w| w.start == token.end);
        let mut last = if adjacent {
            at
        } else if is_operator(at + 1, "=") && at + 2 < words.len() {
            at + 1
        } else {
            return None;
        };
        last += 1;
        while is_value(last + 1) && words[last + 1].start == words[last].end {
            last += 1;
        }
        Some((words[last].end, words[last].end))
    };
    // `T1111`, however the word was written (`T=V5`, `T1=R5`).
    let numbered_at = |line: &[char], start: usize, to: usize| -> Vec<char> {
        let mut probe = line[..start.min(line.len())].to_vec();
        probe.extend(address.chars().chain(PROBE_NUMBER.chars()));
        probe.extend_from_slice(&line[to.min(line.len())..]);
        probe
    };

    // Okuma lathe `TL=050607`, `TDG=010012`: the words with letters behind the address that
    // call a tool.
    let calls = named_calls(&words, masked, cp, address);
    if !calls.is_empty() {
        let plain: Vec<usize> = (0..words.len())
            .filter(|at| address_of(words[*at]) == address && ends_of(*at).is_some())
            .collect();
        // One of them alone, or more: the first number counts. Next to a plain `T` word
        // (`T0202 TL=050607`) no manual says which tool the control takes, so neither counts.
        if plain.is_empty() && pattern_reads(masked, cp) {
            return None;
        }
        let mut both: Vec<usize> = plain.iter().chain(&calls).copied().collect();
        both.sort_unstable();
        let written: Vec<String> = both
            .iter()
            .map(|at| {
                let end = ends_of(*at).map_or(words[*at].end, |(_, end)| end);
                part(words[*at].start, end)
            })
            .collect();
        let mut probe = masked.to_vec();
        for at in plain.iter().rev() {
            if let Some((to, _)) = ends_of(*at) {
                probe = numbered_at(&probe, words[*at].start, to);
            }
        }
        return Some(UnreadTool {
            written: written.join(" "),
            probe,
            station: None,
        });
    }

    for (at, token) in words.iter().enumerate() {
        let found = address_of(token);
        let Some(rest) = found.strip_prefix(address) else {
            continue;
        };
        // Sinumerik `T1=…`: the tool of spindle 1.
        let numbered = all_digits(rest) && token.text.contains('=');
        if !rest.is_empty() && !numbered {
            continue;
        }
        if token.value.is_some() {
            // A number. Only a profile that keeps the `T` for a later line has to know that
            // its pattern cannot read it: else it would keep the tool before.
            if !kept_for_later(cp) {
                return None;
            }
            let read = pattern_reads(masked, cp)
                || is_argument(&masked[token.start..token.end.min(masked.len())], cp);
            return (!read).then(|| UnreadTool {
                written: part(token.start, token.end),
                probe: masked.to_vec(),
                station: None,
            });
        }
        let quoted = token.value_text.as_deref().is_some_and(|value| {
            value.len() >= 2 && value.starts_with('"') && value.ends_with('"')
        });
        if quoted && !is_operator(at + 1, "<") {
            return None;
        }
        let Some((to, end)) = ends_of(at) else {
            continue;
        };
        let probe = numbered_at(masked, token.start, to);
        let number: Vec<char> = address.chars().chain(PROBE_NUMBER.chars()).collect();
        if !pattern_reads(&probe, cp) && is_argument(&number, cp) {
            return None;
        }
        return Some(UnreadTool {
            written: part(token.start, end),
            probe,
            station: None,
        });
    }
    None
}

/// The `T` is kept for a later line (`toolFrom: same-line-or-last`, `last-before`).
fn kept_for_later(cp: &CompiledProfile) -> bool {
    let tool_from = cp.profile.get("toolCall").get("toolFrom").as_str();
    matches!(tool_from, Some("same-line-or-last" | "last-before"))
}

/// The words of the tool address with letters behind it that make their line a tool line
/// (Okuma lathe `TL=050607`, `TDG=010012`): with every tool word taken out the trigger does not
/// match, with this one alone it does. So `MT=1 TDG=0012`, which only prepares, is none.
fn named_calls(
    words: &[&Token],
    masked: &[char],
    cp: &CompiledProfile,
    address: &str,
) -> Vec<usize> {
    let tool_words: Vec<(usize, bool)> = words
        .iter()
        .enumerate()
        .filter(|(_, token)| token.kind == Kind::Word)
        .filter_map(|(at, token)| {
            let found = upper(token.address.as_deref().unwrap_or(""));
            let rest = found.strip_prefix(address)?;
            let named = !rest.is_empty() && rest.chars().all(|c| c.is_ascii_uppercase());
            Some((at, named))
        })
        .collect();
    if !tool_words.iter().any(|(_, named)| *named) || kept_for_later(cp) {
        return Vec::new();
    }
    let Some(trigger) = &cp.patterns.tool_trigger else {
        return Vec::new();
    };
    let triggers = |kept: Option<usize>| {
        let mut line = masked.to_vec();
        for (at, _) in tool_words.iter().filter(|(at, _)| Some(*at) != kept) {
            let token = words[*at];
            for slot in line.iter_mut().take(token.end).skip(token.start) {
                *slot = ' ';
            }
        }
        trigger.is_match(&line)
    };
    if triggers(None) {
        return Vec::new();
    }
    tool_words
        .iter()
        .filter(|(at, named)| *named && triggers(Some(*at)))
        .map(|(at, _)| *at)
        .collect()
}

/// Klartext `TOOL CALL Q5`: a variable where the tool call's trigger wants the number.
fn unread_argument(masked: &[char], cp: &CompiledProfile) -> Option<UnreadTool> {
    let trigger = cp.patterns.tool_trigger.as_ref()?;
    let variables = cp.patterns.variables.as_ref()?;
    if trigger.is_match(masked) {
        return None;
    }
    let mut from = 0;
    while let Some(variable) = variables.search_from(masked, from) {
        let (start, end) = (variable.start(), variable.end());
        if end <= start {
            break;
        }
        let mut probe = masked[..start].to_vec();
        probe.extend(PROBE_NUMBER.chars());
        probe.extend_from_slice(&masked[end..]);
        if let Some(call) = trigger.search(&probe) {
            if call.start() <= start && call.end() > start {
                let written: String = masked[call.start()..end].iter().collect();
                return Some(UnreadTool {
                    written: strip(&written).to_string(),
                    probe,
                    station: None,
                });
            }
        }
        from = end;
    }
    None
}

/// A `WordSeen` (§7.4): the value as written, its line, and whether it is a variable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WordSeen {
    pub value_text: String,
    pub line: i64,
    pub variable: bool,
}

/// A cycle in force or defined.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cycle {
    pub code: String,
    pub line: i64,
    pub pitch_feed: bool,
}

/// A code and the line it was written on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodeAt {
    pub code: String,
    pub line: i64,
}

/// Which coordinate system a code with a `machineValue` selects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum System {
    /// The machine's own.
    Machine,
    /// A work coordinate system by a plain number.
    Work,
    /// Its number is not written as a number.
    Unknown,
}

/// Whether `line` stands in one of the spans (from, up to).
fn within(spans: &[(i64, i64)], line: i64) -> bool {
    spans.iter().any(|(from, to)| (*from..*to).contains(&line))
}

/// The cycle a block defines, for the call that comes (rule 11).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Definition {
    /// One the code data describes.
    Known(Cycle),
    /// A machining cycle the code data does not describe.
    Machining,
    /// A program (`SEL CYCLE`): what it does is not known.
    Program,
    /// A cycle of the machine builder, or one nobody here knows.
    Unread,
}

/// What a cycle that the code data does not describe is to the next call, by its number; `None`
/// for one that works where it is defined: a call runs the machining cycle that was defined last
/// (TNC 640 cycles p. 64-66, iTNC 530 cycles p. 53-55).
///
/// The machining cycles are the list "before a cycle call" of the TNC 426 (Klartext p. 230) and
/// the table of the TNC 640 (cycles p. 896-898). From their definition work 239 (p. 425), 270, 271
/// and 285 (p. 289, 315, 406), 800 and 801 (p. 449, 454, 898), 1000 to 1002, 1030, 1032 and 1033
/// (p. 586-602) and all touch probe cycles, among them the cameras 600 and 601 (p. 615, 822, 901).
///
/// Of two numbers it is not known. 238 moves the axes to measure the machine and cuts nothing
/// (p. 422); p. 423 has it called, the table on p. 897 has it work from its definition. 892 works
/// from its definition in the table on p. 898, and neither the list on p. 64 nor its own pages
/// (p. 464-465) say so.
///
/// The TypeScript twin is `numberedCycle` in `modal.ts`.
fn numbered_cycle(number: Option<&str>) -> Option<Definition> {
    let whole = number.and_then(|number| number.split('.').next()?.parse::<i64>().ok());
    match whole {
        Some(
            239
            | 270
            | 271
            | 285
            | 400..=499
            | 600
            | 601
            | 800
            | 801
            | 1000..=1002
            | 1030
            | 1032
            | 1033
            | 1400..=1499,
        ) => None,
        Some(
            1
            | 3..=6
            | 15
            | 16
            | 27..=29
            | 39
            | 210..=215
            | 230
            | 231
            | 272..=276
            | 286
            | 287
            | 292
            | 810..=815
            | 820..=824
            | 830..=832
            | 840..=842
            | 850..=852
            | 860..=862
            | 870..=872
            | 880
            | 883,
        ) => Some(Definition::Machining),
        _ => Some(Definition::Unread),
    }
}

/// `SEL CYCLE` names a program that the next cycle call runs (TNC 640 cycles p. 66).
fn selects_cycle(tokens: &[Token]) -> bool {
    let code = tokens.iter().filter(|token| token.kind != Kind::Comment);
    let text = upper(&code.map(|token| token.text.as_str()).collect::<String>());
    text.match_indices("SEL").any(|(at, word)| {
        let behind = &text[at + word.len()..];
        let name = behind.trim_start();
        name.len() < behind.len() && name.starts_with("CYCLE")
    })
}

/// The per-block flags of §7.4.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BlockFlags {
    pub cycle: Option<String>,
    pub pitch_feed: bool,
    pub speed_limit: bool,
    pub f_not_feed: bool,
    pub tool_change: bool,
}

#[derive(Clone, Debug)]
struct Frame {
    code: String,
    line: i64,
    group: Option<String>,
    /// What holds it open: the words away from zero (`frameZeroWords`) or the axes it was
    /// opened for (`frameByAxis`).
    nonzero: BTreeSet<String>,
}

#[derive(Clone, Debug)]
struct Tcp {
    code: String,
    line: i64,
    group: Option<String>,
}

/// What holds a part of a [`Watch`] open.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Hold {
    /// The frame as a whole.
    Frame,
    /// The axis (`frameByAxis`) or the word (`frameZeroWords`) it was opened for.
    Word(String),
    /// The code is the one in force in its modal group.
    Group,
}

/// The codes and the frames a check follows along the ways of a program, where another run can
/// come to a line than the one read ([`ModalInterpreter::touched`]).
pub struct Watch {
    /// What can be open by itself: the code and what holds it open.
    parts: Vec<(String, Hold)>,
    /// All the frames open at once: opened without a word, and opened for every word.
    bare: Vec<Frame>,
    held: Vec<Frame>,
    /// One of the codes in each modal group.
    groups: Vec<(String, GroupValue)>,
    /// Whether a code of the database, by its place, can open or end a part.
    matters: Vec<bool>,
}

impl Watch {
    /// The codes, and the places of their parts.
    pub fn parts_of_codes(&self) -> HashMap<String, Vec<usize>> {
        let mut out: HashMap<String, Vec<usize>> = HashMap::new();
        for (part, (code, _)) in self.parts.iter().enumerate() {
            out.entry(code.clone()).or_default().push(part);
        }
        out
    }

    pub fn code_of(&self, part: usize) -> &str {
        &self.parts[part].0
    }
}

/// What a line does to the parts of a [`Watch`], whatever was open in front of it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Touched {
    /// The parts that are open behind the line because of it.
    pub opens: Vec<usize>,
    /// The parts that a line above has opened and that do not go on.
    pub ends: Vec<usize>,
}

/// The lines [`ModalInterpreter::touched`] works with: opened above, and opened by the line asked.
const ABOVE: i64 = -1;
const HERE: i64 = 0;

/// What `apply_code` reads of an entry, read once per entry (T137).
#[derive(Clone, Debug)]
struct Facts {
    canonical: Option<String>,
    group: Option<String>,
    modal: bool,
    ambiguous: bool,
    pitch: bool,
    framed: bool,
    axis_plane: bool,
    f_not_feed: bool,
    cycle: Option<String>,
    /// Works where it is defined (`actsAtDefinition`), so no call runs it.
    at_definition: bool,
}

fn facts_of(read: &CodeEntry) -> Facts {
    let (entry, sets) = (read.json, read.sets);
    Facts {
        canonical: nonempty(entry.get("code").as_str()).map(str::to_string),
        group: nonempty(entry.get("group").as_str()).map(str::to_string),
        modal: read.modal,
        ambiguous: read.pitch_feed_ambiguous,
        pitch: read.pitch_feed,
        framed: !zero_words_of(entry).is_empty()
            || frame_of(entry).is_some()
            || entry.get("frameWithoutValues").as_str() == Some("close"),
        axis_plane: sets.get("planeFromAxisWord").is_true(),
        f_not_feed: read.f_not_feed,
        cycle: sets.get("cycle").as_str().map(str::to_string),
        at_definition: read.acts_at_definition,
    }
}

/// The first keyword of the line and what stands behind it, up to a comment (`MCALL L100`);
/// `None` when nothing does.
fn called_behind(tokens: &[Token]) -> Option<String> {
    let word = tokens
        .iter()
        .position(|token| token.kind == Kind::Keyword)?;
    let behind: String = tokens[word + 1..]
        .iter()
        .filter(|token| token.kind != Kind::Comment)
        .map(|token| token.text.as_str())
        .collect();
    let behind = behind.trim();
    (!behind.is_empty()).then(|| format!("{} {}", tokens[word].text.trim(), behind))
}

fn word_seen(token: &Token, line: i64) -> WordSeen {
    WordSeen {
        value_text: token.value_text.clone().unwrap_or_default(),
        line,
        variable: token.value.is_none(),
    }
}

fn text_or_null(text: &Option<String>) -> Json {
    text.as_deref().map_or(Json::Null, Json::from)
}

fn seen_json(seen: &Option<WordSeen>) -> Json {
    match seen {
        Some(seen) => {
            let mut obj = Obj::new();
            obj.insert("valueText", Json::from(seen.value_text.as_str()));
            obj.insert("line", Json::Int(seen.line));
            obj.insert("variable", Json::Bool(seen.variable));
            Json::Obj(obj)
        }
        None => Json::Null,
    }
}

fn cycle_json(cycle: Option<&Cycle>) -> Json {
    match cycle {
        Some(cycle) => {
            let mut obj = Obj::new();
            obj.insert("code", Json::from(cycle.code.as_str()));
            obj.insert("line", Json::Int(cycle.line));
            obj.insert("pitchFeed", Json::Bool(cycle.pitch_feed));
            Json::Obj(obj)
        }
        None => Json::Null,
    }
}

fn code_at_json(code: &str, line: i64) -> Json {
    let mut obj = Obj::new();
    obj.insert("code", Json::from(code));
    obj.insert("line", Json::Int(line));
    Json::Obj(obj)
}

fn setting_json(setting: &Setting, key: &str) -> Json {
    let mut obj = Obj::new();
    obj.insert(key, Json::from(setting.value.as_str()));
    obj.insert("line", Json::Int(setting.line));
    obj.insert("assumed", Json::Bool(setting.assumed));
    obj.insert("from", text_or_null(&setting.from));
    Json::Obj(obj)
}

/// What is in force after each block, read from the code database and the profile.
///
/// Feed a line's tokens to [`ModalInterpreter::update`] in program order and read
/// [`ModalInterpreter::state`]. The rules (AD-19, 1 to 17) are stated in `_nc_modal.py`; each
/// is named below where it is applied. A block, not a line: a continued line (Klartext `~`,
/// Okuma `$`) belongs to the block above it.
#[derive(Clone)]
pub struct ModalInterpreter<'a> {
    cp: Option<&'a CompiledProfile>,
    /// The code database the interpreter was given.
    pub codes: &'a [Json],
    /// The code database, read into code entries.
    pub entries: Rc<CodeEntries<'a>>,
    /// Written code (normalized) -> the place of its entry in `codes`.
    index: HashMap<String, usize>,
    facts: Vec<Facts>,
    profile: &'a Json,

    feed_address: String,
    speed_address: String,
    main_spindle: Option<String>,
    feed_unit_words: HashMap<String, String>,
    speed_limit_words: HashSet<String>,
    read_addresses: HashSet<String>,
    diameter_words: Vec<String>,
    axes: HashSet<String>,
    tool_from_before: bool,
    tool_from_last: bool,
    axis_aware: bool,
    collapse_offsets: bool,
    has_distance: bool,
    has_bare_frames: bool,
    has_zero_calls: bool,
    has_zero_frames: bool,
    zero_prefix: String,
    has_axis_frames: bool,
    /// The database has a code that ends a frame the program may have started in
    /// (`frameFromStart`); only then are the positions above it looked for.
    has_start_frames: bool,
    /// The database has a code whose `S` and `F` are for something else (`ratesFor`).
    has_rates_for: bool,
    /// The database has a code whose arguments go on in the blocks behind it
    /// (`argumentsBehind`).
    has_arguments_behind: bool,
    /// The group of the modal macro calls (`G66`, `G66.1`, `G67`), where the database has
    /// `argumentsBehind`.
    macro_group: Option<String>,
    /// The letters that write a position: the axes without the incremental ones (`U`, `W`).
    position_letters: HashSet<String>,
    has_empty_closes: bool,
    has_block_feed: bool,
    /// The codes the line just applied has put in force, by the places of their entries.
    line_codes: Vec<usize>,
    /// The database has a code that names the main spindle (`namesMainSpindle`).
    names_spindle: bool,
    /// The words that give a cutting speed with their own value (`sets.speedUnit: 'surface'` on
    /// an address: Klartext `VC:120`, Sinumerik `SVC=100`), upper case.
    surface_words: HashSet<String>,
    /// The modal groups with a code that switches the radius compensation on (`G41`, Okuma
    /// `G44`).
    comp_groups: BTreeSet<String>,
    has_modal_next: bool,
    /// The database has cycles that are defined and called (Heidenhain).
    has_definitions: bool,
    /// Such cycles are `G` codes (DIN/ISO).
    has_g_definitions: bool,
    /// Rule 16: the codes that own words, by the place of their entry.
    owners: HashMap<usize, (String, BTreeSet<String>, bool)>,
    owner_heads: HashSet<String>,

    groups: Vec<(String, GroupValue)>,
    feed_unit_group: String,
    feed_unit_word: Option<String>,
    speed_unit: String,
    plane: String,
    distance: String,
    tool: Option<Tool>,
    last_tool: Option<Tool>,
    last_tool_unload: bool,
    programs: u64,
    feed: Option<WordSeen>,
    speed: Option<WordSeen>,
    speed_limit: Option<WordSeen>,
    active_cycle: Option<Cycle>,
    /// Rule 17b: the code of a group before a code that a colon ties to a `blockFeed` code
    /// (DIN/ISO `G79:G01 X+3`), put back when the next block starts.
    group_back: Option<(String, Option<GroupValue>)>,
    /// Rule 17: the feed and the feed unit word in force before a `blockFeed` block.
    feed_back: Option<(Option<WordSeen>, Option<String>)>,
    defined_cycle: Option<Cycle>,
    modal_call: Option<CodeAt>,
    mcall: Option<Cycle>,
    block_modal_next: bool,
    /// The programs the control runs after every move, the last one called last: Okuma `MODIN`
    /// (`sets.callAfterMoves`), Sinumerik `MCALL` with a program behind it. Not in the state.
    modal_programs: Vec<String>,
    /// The modal macro calls in force, the last one written last: the place of the entry and the
    /// line; followed only where the database has `argumentsBehind`. Not in the state.
    macro_calls: Vec<(usize, i64)>,
    /// `machineValue` (Okuma `G15 H0`): the code that selected the machine coordinate system,
    /// while it is in force. Not in the state.
    machine_system: Option<CodeAt>,
    /// The lines from and to which it was in force before.
    machine_spans: Vec<(i64, i64)>,
    /// The code that selected a coordinate system by a number gEdit cannot read (`G15
    /// H=VC1`), while it is in force: the system may be any, the machine's too. Not in the
    /// state.
    unknown_system: Option<CodeAt>,
    /// The lines from and to which it was in force before.
    unknown_spans: Vec<(i64, i64)>,
    /// The code that selects a coordinate system for this block alone (Okuma `G16`), and
    /// which one.
    block_system: Option<(CodeAt, System)>,
    /// A code of the block with a `machineValue` whose word is not read yet.
    system_waits: Option<(usize, i64)>,
    has_machine_values: bool,
    /// The database has an M function that owns the speed word: `M19 S45`, an angle.
    orients: bool,
    /// The database has a code that makes the spindle word a position (`sets.spindleWord`).
    has_spindle_words: bool,
    /// While such a code is in force (Okuma `G297`): the code, and the last position written.
    spindle_angle: Option<(CodeAt, Option<String>)>,
    has_level_returns: bool,
    /// The line of the last `returnLevel` code (Okuma `G71`). Not in the state.
    return_level: Option<i64>,
    frames: Vec<Frame>,
    /// `frameFromStart`: an earlier block wrote a position. Not in the state.
    position_written: bool,
    tcp: Option<Tcp>,
    axis_plane: bool,
    calls_bare: HashMap<String, bool>,
    call_args: HashMap<String, String>,
    block_values: bool,
    block_words: HashMap<String, (String, bool)>,
    block_subs: HashMap<String, String>,
    modal_ambiguous: Option<String>,
    /// Rule 16: the words of the line just applied that a code of its block owns, by the
    /// place of the token in the line.
    owned: HashMap<usize, String>,
    /// Rule 18: the data entry mode of the profile (Fanuc `G10 L52` … `G11`), `None` without
    /// one, and where the line just applied stands in it. Not in the state.
    data_entry: Option<DataEntry>,
    place: Place,
    continued: bool,
    units: Setting,
    /// The units the program starts in: those a control reads `F` in where a code switches the
    /// positions alone.
    basic_units: Setting,
    /// The units of `F` where a code switched those of the positions alone; `None`: the same.
    feed_units: Option<Setting>,
    /// The spindle whose speed is in force (empty: the plain `S`), and the one the program named
    /// as the main one.
    speed_spindle: String,
    /// The spindles with a speed of the program, while it names no main one.
    speed_names: BTreeSet<String>,
    main_named: Option<String>,
    /// The line whose code named it.
    main_named_line: i64,
    diameter: Option<Setting>,

    block: BlockFlags,
    block_ambiguous: Option<String>,
    block_dwell: Option<String>,
    block_run: Option<Cycle>,
    block_defined: Option<Cycle>,
    /// The cycle without data that the block defines.
    block_undescribed: Option<Definition>,
    block_upper_limit: bool,
    block_lower_limit: bool,
    block_owner: Option<usize>,
    /// The macro call of an earlier block whose arguments the words of this block are, by the
    /// place of its entry (`argumentsBehind`).
    block_arguments: Option<usize>,
    /// The words of the block are the arguments of a macro.
    block_macro: bool,
    /// The block started the modal cycle in force.
    block_started: bool,
}

impl<'a> ModalInterpreter<'a> {
    /// `cp` is the compiled effective profile, or `None` for no profile at all (what
    /// [`FeedModeTracker`] runs with); `codes` the context's code database.
    pub fn new(cp: Option<&'a CompiledProfile>, codes: &'a [Json]) -> ModalInterpreter<'a> {
        ModalInterpreter::with_entries(cp, Rc::new(CodeEntries::read(codes)))
    }

    /// [`ModalInterpreter::new`] with the code database already read (the run frame's).
    pub fn with_entries(
        cp: Option<&'a CompiledProfile>,
        entries: Rc<CodeEntries<'a>>,
    ) -> ModalInterpreter<'a> {
        let codes = entries.json();
        let index = build_index(codes);
        let profile: &'a Json = match cp {
            Some(cp) if cp.profile.as_obj().is_some() => &cp.profile,
            _ => &NULL,
        };
        let addresses = profile.get("addresses");
        let feed_address =
            nonempty(addresses.get("feed").as_str()).map_or(FEED_ADDRESS.to_string(), upper);
        let speed_address =
            nonempty(addresses.get("spindle").as_str()).map_or("S".to_string(), upper);
        let main_spindle =
            nonempty(addresses.get("mainSpindle").as_str().map(strip)).map(str::to_string);
        let mut feed_unit_words = HashMap::new();
        if let Some(words) = addresses.get("feedUnitWords").as_obj() {
            for (word, unit) in words.iter() {
                feed_unit_words.insert(upper(word), py_str(unit));
            }
        }
        let upper_set = |value: &Json, keep_empty: bool| -> HashSet<String> {
            value
                .items()
                .iter()
                .filter_map(Json::as_str)
                .filter(|text| keep_empty || !text.is_empty())
                .map(upper)
                .collect()
        };
        let speed_limit_words = upper_set(addresses.get("speedLimitWords"), true);
        let mut read_addresses: HashSet<String> = feed_unit_words.keys().cloned().collect();
        read_addresses.extend(speed_limit_words.iter().cloned());
        read_addresses.insert(feed_address.clone());
        read_addresses.insert(speed_address.clone());
        let surface_words: HashSet<String> = codes
            .iter()
            .filter(|entry| Sets::of(entry).text("speedUnit") == Some("surface"))
            .filter_map(|entry| entry.get("code").as_str())
            .filter(|code| !code.is_empty() && code.chars().all(|c| c.is_ascii_alphabetic()))
            .map(upper)
            .collect();
        read_addresses.extend(surface_words.iter().cloned());

        let tool_call = profile.get("toolCall");
        let tool_from = tool_call.get("toolFrom").as_str();
        let tool_from_before = tool_from == Some("last-before");
        let prefix = profile.get("syntax").get("incrementalPrefix").as_str();

        let mut owners = HashMap::new();
        let mut owner_heads = HashSet::new();
        let mut orients = false;
        for (key, place) in &index {
            let words = own_words_of(&codes[*place]);
            if words.is_empty() {
                continue;
            }
            owner_heads.insert(head_of(key).to_string());
            let code = codes[*place].get("code").as_str().unwrap_or("").to_string();
            let before = codes[*place].get("ownWordsBefore").is_true();
            orients = orients || (code.starts_with('M') && words.contains(&speed_address));
            owners.insert(*place, (code, words, before));
        }
        let cycle_is = |entry: &CodeEntry, value: &str| entry.sets.text("cycle") == Some(value);

        let mut interp = ModalInterpreter {
            cp,
            codes,
            facts: entries.iter().map(facts_of).collect(),
            profile,
            orients,
            feed_address,
            speed_address,
            main_spindle,
            feed_unit_words,
            speed_limit_words,
            read_addresses,
            diameter_words: diameter_axes(profile),
            axes: upper_set(addresses.get("axes"), false),
            tool_from_before,
            tool_from_last: tool_from == Some("same-line-or-last") || tool_from_before,
            axis_aware: tool_call
                .get("tool")
                .as_str()
                .is_some_and(|source| source.contains("(?<axis>")),
            collapse_offsets: profile
                .get("toolList")
                .get("collapseOffsetDigits")
                .is_true(),
            has_distance: entries.iter().any(|entry| {
                one_of(entry.sets.get("distance"), &["absolute", "incremental"]).is_some()
            }),
            has_bare_frames: codes
                .iter()
                .any(|entry| entry.get("frameWithoutValues").as_str() == Some("close")),
            has_zero_calls: codes
                .iter()
                .any(|entry| !zero_args_of(entry).is_empty() || !close_args_of(entry).is_empty()),
            has_zero_frames: codes.iter().any(|entry| !zero_words_of(entry).is_empty()),
            zero_prefix: prefix
                .filter(|prefix| prefix.chars().count() == 1)
                .map_or(String::new(), upper),
            has_axis_frames: codes.iter().any(|entry| entry.get("frameByAxis").is_true()),
            has_start_frames: codes.iter().any(from_start),
            has_rates_for: codes.iter().any(|entry| rates_for(entry).is_some()),
            has_arguments_behind: entries.iter().any(|entry| entry.arguments_behind),
            macro_group: entries
                .iter()
                .find(|entry| entry.arguments_behind)
                .and_then(|entry| nonempty(entry.json.get("group").as_str()))
                .map(str::to_string),
            position_letters: position_letters(addresses),
            line_codes: Vec::new(),
            has_empty_closes: codes.iter().any(|entry| empty_closes_of(entry).is_some()),
            has_block_feed: codes.iter().any(|entry| entry.get("blockFeed").is_true()),
            names_spindle: codes
                .iter()
                .any(|entry| entry.get("namesMainSpindle").is_true()),
            surface_words,
            comp_groups: entries
                .iter()
                .filter(|entry| entry.sets.text("radiusComp") == Some("on"))
                .filter_map(|entry| entry.json.get("group").as_str().map(str::to_string))
                .collect(),
            has_modal_next: entries
                .iter()
                .any(|entry| cycle_is(entry, "call-modal-next")),
            has_definitions: entries.iter().any(|entry| cycle_is(entry, "define")),
            has_g_definitions: entries.iter().any(|entry| {
                let code = entry.json.get("code").as_str().unwrap_or("");
                cycle_is(entry, "define") && head_of(code) == "G"
            }),
            owners,
            owner_heads,
            entries,
            index,

            groups: Vec::new(),
            feed_unit_group: UNKNOWN.to_string(),
            feed_unit_word: None,
            speed_unit: UNKNOWN.to_string(),
            plane: UNKNOWN.to_string(),
            distance: UNKNOWN.to_string(),
            tool: None,
            last_tool: None,
            last_tool_unload: false,
            programs: 0,
            feed: None,
            speed: None,
            speed_limit: None,
            active_cycle: None,
            feed_back: None,
            group_back: None,
            defined_cycle: None,
            modal_call: None,
            mcall: None,
            modal_programs: Vec::new(),
            macro_calls: Vec::new(),
            machine_system: None,
            machine_spans: Vec::new(),
            unknown_system: None,
            unknown_spans: Vec::new(),
            block_system: None,
            system_waits: None,
            has_machine_values: false,
            has_spindle_words: false,
            spindle_angle: None,
            has_level_returns: false,
            return_level: None,
            block_modal_next: false,
            frames: Vec::new(),
            position_written: false,
            tcp: None,
            axis_plane: false,
            calls_bare: HashMap::new(),
            call_args: HashMap::new(),
            block_values: false,
            block_words: HashMap::new(),
            block_subs: HashMap::new(),
            modal_ambiguous: None,
            owned: HashMap::new(),
            data_entry: cp.and_then(DataEntry::of),
            place: Place::Outside,
            continued: false,
            units: Setting {
                value: UNKNOWN.to_string(),
                line: 0,
                assumed: false,
                from: None,
            },
            basic_units: Setting {
                value: UNKNOWN.to_string(),
                line: 0,
                assumed: false,
                from: None,
            },
            feed_units: None,
            speed_spindle: String::new(),
            speed_names: BTreeSet::new(),
            main_named: None,
            main_named_line: 0,
            diameter: None,
            block: BlockFlags::default(),
            block_ambiguous: None,
            block_dwell: None,
            block_run: None,
            block_defined: None,
            block_undescribed: None,
            block_upper_limit: false,
            block_lower_limit: false,
            block_owner: None,
            block_arguments: None,
            block_macro: false,
            block_started: false,
        };
        interp.has_machine_values = interp
            .entries
            .iter()
            .any(|entry| entry.machine_value.is_some());
        interp.has_spindle_words = interp
            .entries
            .iter()
            .any(|entry| entry.sets.text("spindleWord").is_some());
        interp.has_level_returns = interp
            .entries
            .iter()
            .any(|entry| entry.sets.text("cycleReturn") == Some("level"));
        interp.reset();
        interp
    }

    fn entry_at(&self, code: &str) -> Option<usize> {
        self.index.get(&lex::normalize_code(code)).copied()
    }

    // -- the power-on state -------------------------------------------------

    /// Back to the power-on state of the effective profile (rule 8).
    pub fn reset(&mut self) {
        let modal = self.profile.get("modal");
        let sources = modal.get("sources");
        let source_of = |key: &str| sources.get(key).as_str().map(str::to_string);

        self.groups.clear();
        self.feed_unit_group = UNKNOWN.to_string();
        self.feed_unit_word = None;
        self.speed_unit = UNKNOWN.to_string();
        self.plane = UNKNOWN.to_string();
        // Rule 8: a database that declares no distance code at all leaves one reading.
        self.distance = if self.has_distance {
            UNKNOWN
        } else {
            "absolute"
        }
        .to_string();

        self.tool = None;
        self.last_tool = None;
        self.last_tool_unload = false;
        self.programs = 0;
        self.feed = None;
        self.speed = None;
        self.speed_limit = None;
        self.active_cycle = None;
        self.feed_back = None;
        self.group_back = None;
        self.defined_cycle = None;
        self.modal_call = None;
        self.mcall = None;
        self.modal_programs.clear();
        self.macro_calls.clear();
        self.block_modal_next = false;
        self.frames.clear();
        self.position_written = false;
        self.tcp = None;
        self.axis_plane = false;
        self.calls_bare.clear();
        self.call_args.clear();
        self.block_values = false;
        self.block_words.clear();
        self.block_subs.clear();
        self.modal_ambiguous = None;
        self.machine_system = None;
        self.machine_spans.clear();
        self.unknown_system = None;
        self.unknown_spans.clear();
        self.return_level = None;
        self.spindle_angle = None;
        self.owned.clear();
        if let Some(entry) = &mut self.data_entry {
            entry.reset();
        }
        self.place = Place::Outside;
        self.clear_block();
        self.continued = false;

        // Nothing said anything yet, so nothing is assumed either.
        self.units = Setting {
            value: UNKNOWN.to_string(),
            line: 0,
            assumed: false,
            from: None,
        };
        self.diameter = None;

        if let Some(initial) = modal.get("initial").as_obj() {
            let mut groups: Vec<(&str, &Json)> = initial.iter().collect();
            groups.sort_by_key(|(group, _)| *group);
            for (group, code) in groups {
                let code = match code.as_str() {
                    Some(code) if !group.is_empty() => code,
                    _ => continue,
                };
                self.set_group(
                    group,
                    GroupValue {
                        code: code.to_string(),
                        line: 0,
                        assumed: true,
                        from: source_of(group),
                    },
                );
                // The power-on code carries its own meaning: a lathe that powers on in
                // `G99` powers on in feed per revolution.
                if let Some(place) = self.entry_at(code) {
                    let sets = self.entries[place].sets;
                    self.apply_sets(sets, 0, true);
                }
            }
        }

        // `modal.units` and `modal.diameter` are what `applyMachine` wrote (AD-31).
        if let Some(units) = one_of(modal.get("units"), &["mm", "inch"]) {
            self.units = Setting {
                value: units.to_string(),
                line: 0,
                assumed: true,
                from: source_of("units"),
            };
        }
        self.basic_units = self.units.clone();
        self.feed_units = None;
        self.speed_spindle.clear();
        self.speed_names.clear();
        self.main_named = None;
        if let Some(diameter) = one_of(modal.get("diameter"), &["on", "off", "absolute-only"]) {
            self.diameter = Some(Setting {
                value: diameter.to_string(),
                line: 0,
                assumed: true,
                from: source_of("diameter"),
            });
        }
    }

    fn set_group(&mut self, group: &str, value: GroupValue) {
        match self.groups.iter_mut().find(|(name, _)| name == group) {
            Some(slot) => slot.1 = value,
            None => self.groups.push((group.to_string(), value)),
        }
    }

    fn group(&self, group: &str) -> Option<&GroupValue> {
        self.groups
            .iter()
            .find(|(name, _)| name == group)
            .map(|(_, value)| value)
    }

    /// The code in force in the modal group `group` (`state["groups"][group]["code"]`).
    pub fn group_code(&self, group: &str) -> Option<&str> {
        self.group(group).map(|value| value.code.as_str())
    }

    /// `state["activeCycle"]`: the modal cycle with its line, or the defined cycle while a
    /// modal call is on, or the cycle a word in front of it made modal.
    pub fn active_cycle_at(&self) -> Option<&Cycle> {
        self.active_cycle_state()
    }

    /// The active code of every modal group that has one, in the order they were first set.
    pub fn groups(&self) -> &[(String, GroupValue)] {
        &self.groups
    }

    // -- one block ----------------------------------------------------------

    /// Applies one line. `masked` is the line with its comments masked, for rule 7; with an
    /// empty one the tool rule is not applied. `continued` says whether the line belongs to
    /// the block above it by a marker at its start (Okuma `$`); with `None` the interpreter
    /// asks its own profile.
    pub fn update(&mut self, tokens: &[Token], line: i64, masked: &str, continued: Option<bool>) {
        let continued = continued.unwrap_or_else(|| match self.cp {
            Some(cp) if cp.patterns.continuation_start.is_some() => {
                let text: String = tokens.iter().map(|token| token.text.as_str()).collect();
                lex::continues_block(&text, cp)
            }
            _ => false,
        });
        let same_block = self.continued || continued;
        let (mut codes, ends_continued) = self.block_codes(tokens);
        self.continued = ends_continued;
        self.line_codes.clear();
        if !same_block {
            if let Some((feed, word)) = self.feed_back.take() {
                // Rule 17: the feed of a `blockFeed` block was that block's alone.
                self.feed = feed;
                self.feed_unit_word = word;
            }
            if let Some((group, value)) = self.group_back.take() {
                // Rule 17b: the move of `G79:G01` was that block's alone.
                match value {
                    Some(value) => self.set_group(&group, value),
                    None => self.groups.retain(|(name, _)| *name != group),
                }
            }
            self.clear_block();
        }
        self.place = match &mut self.data_entry {
            Some(entry) => entry.step(tokens),
            None => Place::Outside,
        };
        if self.place.inside() {
            // Rule 18: the words of a data line are values the control stores (`T101 S3000
            // F200` fills the tool table), no modes, no feed, no speed and no tool. Of the
            // line that ends the entry only its codes count.
            self.axis_plane = false;
            self.block_modal_next = false;
            self.owned.clear();
            if self.place == Place::End {
                self.read_values(&[]);
                self.line_codes.extend(codes.iter().map(|code| code.1));
                for (code, place) in &codes {
                    self.apply_code(code, line, *place);
                }
            }
            return;
        }
        let outer = match self.has_arguments_behind {
            true => self.follow_macro_calls(tokens, line, &mut codes),
            false => None,
        };
        self.line_codes.extend(codes.iter().map(|code| code.1));

        // Two passes, because a block is not a sentence: every code of the block is applied
        // before a single address word is read (rules 4 and 6 both depend on it).
        self.axis_plane = false;
        self.read_values(tokens);
        // Rule 11b: a `'call-modal-next'` word ends the modal call in force.
        self.block_modal_next = self.has_modal_next
            && codes.iter().any(|(_, place)| {
                self.entries[*place].sets.text("cycle") == Some("call-modal-next")
            });
        if self.block_modal_next {
            self.mcall = None;
        }
        if self.has_block_feed && self.group_back.is_none() {
            self.group_back = self.tied_group(tokens);
        }
        if self.has_definitions {
            self.apply_undescribed(tokens, line);
        }
        for (code, place) in &codes {
            self.apply_code(code, line, *place);
        }
        if let (Some((place, line)), Some(group)) = (outer, self.macro_group.clone()) {
            // `G67` ended an inner call: the one around it is in force again.
            let code = self.facts[place].canonical.clone().unwrap_or_default();
            let (assumed, from) = (false, None);
            let value = GroupValue {
                code,
                line,
                assumed,
                from,
            };
            self.set_group(&group, value);
        }
        if self.has_start_frames && !self.position_written {
            self.position_written = self.writes_position(tokens, &codes);
        }
        if self.has_machine_values {
            self.apply_system(tokens, &codes, line);
        }
        if self.block_modal_next {
            // `MCALL` alone ends the call; a cycle behind it is `mcall`; anything else is a
            // program, which runs after every following move.
            self.modal_programs.clear();
            if self.mcall.is_none() {
                self.modal_programs.extend(called_behind(tokens));
            }
        }
        if self.has_block_feed
            && self.feed_back.is_none()
            && codes
                .iter()
                .any(|(_, place)| self.codes[*place].get("blockFeed").is_true())
        {
            // Rule 17: what is in force before the block's own feed word is read.
            self.feed_back = Some((self.feed.clone(), self.feed_unit_word.clone()));
        }
        if self.axis_plane {
            self.apply_tool_axis(tokens);
        }
        self.apply_modal_call(tokens, &codes);
        if !self.owners.is_empty() {
            // Rule 16: only a block with an owner in force or a code that owns words is walked.
            if self.block_owner.is_some()
                || codes
                    .iter()
                    .any(|(_, place)| self.owners.contains_key(place))
                || tokens.iter().any(is_suffixed)
            {
                self.mark_owned(tokens);
            } else {
                self.owned.clear();
            }
        }
        let mut elsewhere = self.block_arguments.is_some();
        self.block_macro |= elsewhere;
        if self.has_rates_for {
            for (_, place) in &codes {
                let rates = rates_for(&self.codes[*place]);
                elsewhere |= rates.is_some();
                self.block_macro |= rates == Some("macro");
            }
        }
        if !elsewhere {
            self.apply_words(tokens, line);
        }
        // The `T` of a macro call is a variable of the macro (`G65 P9010 T5`: #20).
        if !masked.is_empty() && !self.block_macro {
            self.apply_tool(tokens, masked, line);
        }
    }

    /// `argumentsBehind`: between Fanuc `G66.1` and `G67` every block is read as if `G65` with
    /// the same program stood in front of it. Its words are arguments and are not executed, but
    /// every G code that is not of one block (group 00) takes effect for the blocks behind it
    /// (B-64694EN, p. 486-487, groups p. 63-65; Mazak H740PB6043G, p. 284: the G codes are
    /// executed). So a modal code counts, and one with a frame too (`apply_unread_frame`). The
    /// calls nest, and each `G67` ends the last one, of `G66` as well (B-64694EN, p. 483-484).
    /// The answer is the call that is in force again behind such a `G67`.
    fn follow_macro_calls(
        &mut self,
        tokens: &[Token],
        line: i64,
        codes: &mut Vec<(String, usize)>,
    ) -> Option<(usize, i64)> {
        let first = tokens.iter().find(|token| token.kind != Kind::Whitespace);
        if first.is_some_and(|token| token.kind == Kind::ProgramMarker) {
            self.macro_calls.clear();
        }
        self.block_arguments = self.call_with_arguments();
        let mut outer = None;
        for (_, place) in codes.iter() {
            let entry = self.entries[*place];
            if !entry.modal || self.facts[*place].group != self.macro_group {
                continue;
            }
            // Deeper than gEdit follows them nobody knows which call a `G67` ends: from there on
            // the words stay arguments.
            let lost = self.macro_calls.len() == MACRO_CALLS_MAX;
            if entry.modal_data() {
                if !lost {
                    self.macro_calls.push((*place, line));
                }
                outer = None;
            } else {
                if !lost {
                    self.macro_calls.pop();
                }
                self.block_arguments = self.call_with_arguments();
                outer = self.macro_calls.last().copied();
            }
        }
        if self.block_arguments.is_some() {
            codes.retain(|(code, place)| {
                code.starts_with(['G', 'g'])
                    && (self.entries[*place].modal || self.facts[*place].framed)
            });
        }
        outer
    }

    /// The last macro call in force that makes arguments of the blocks behind it.
    fn call_with_arguments(&self) -> Option<usize> {
        let mut places = self.macro_calls.iter().rev().map(|(place, _)| *place);
        places.find(|place| self.entries[*place].arguments_behind)
    }

    /// The code of the last modal macro call in force behind the block just applied (`G66`,
    /// `G66.1`, Mazak `G130`), on a database with `argumentsBehind`; `None` where every one has
    /// ended.
    pub fn macro_call(&self) -> Option<&'a Json> {
        self.macro_calls
            .last()
            .map(|(place, _)| &self.codes[*place])
    }

    /// The entry of the macro call of an earlier block whose arguments `tokens` are, a line of
    /// the block just applied (Fanuc `G66.1`), or `None`. A block that writes no word calls
    /// nothing.
    pub fn arguments_of(&self, tokens: &[Token]) -> Option<&'a Json> {
        let place = self.arguments_place(tokens)?;
        Some(&self.codes[place])
    }

    fn arguments_place(&self, tokens: &[Token]) -> Option<usize> {
        let words = || tokens.iter().any(|token| token.kind == Kind::Word);
        self.block_arguments.filter(|_| words())
    }

    /// The words of the block just applied are the arguments of a macro, on its own code
    /// (`G65`) or on one of an earlier block (`G66.1`): no speed, no feed and no tool.
    pub fn words_to_macro(&self) -> bool {
        self.block_macro
    }

    /// Rule 18: the line just applied stands in a data entry (Fanuc `G10 L52` … `G11`, the end
    /// line included): its words are data, not words of the program.
    pub fn in_data_entry(&self) -> bool {
        self.place.inside()
    }

    /// Rule 18, asked before the line is applied: it stands in a data entry, so its `N` is no
    /// block a jump goes to.
    pub fn is_data_line(&self, tokens: &[Token]) -> bool {
        let entry = self.data_entry.as_ref();
        entry.is_some_and(|entry| entry.place_of(tokens).inside())
    }

    /// Reads every line as a line of the program from here on: for a caller that asks
    /// [`DataEntry`] itself and does not give the data lines to this interpreter.
    pub fn ignore_data_entry(&mut self) {
        self.data_entry = None;
        self.place = Place::Outside;
    }

    /// Forgets what the block just applied said about itself (the §7.4 `block` flags).
    fn clear_block(&mut self) {
        self.block = BlockFlags::default();
        self.block_ambiguous = None;
        self.block_dwell = None;
        self.block_run = None;
        self.block_defined = None;
        self.block_undescribed = None;
        self.block_upper_limit = false;
        self.block_lower_limit = false;
        self.block_owner = None;
        self.block_arguments = None;
        self.block_macro = false;
        self.block_system = None;
        self.system_waits = None;
        self.block_started = false;
    }

    /// `machineValue`: a code that selects a coordinate system by a number, one value of which
    /// is the machine's own (Okuma `G15 H0`). A modal code selects it until it is written with
    /// another value, a code of one block (`G16 H0`) for its block. A number that is not
    /// written as a number (`H=VC1`) can be any system: it is not known which one.
    fn apply_system(&mut self, tokens: &[Token], codes: &[(String, usize)], line: i64) {
        for (_, place) in codes {
            if self.entries[*place].machine_value.is_some() {
                self.system_waits = Some((*place, line));
                if !self.entries[*place].modal {
                    // Until its number is read.
                    let at = CodeAt {
                        code: py_str(self.codes[*place].get("code")),
                        line,
                    };
                    self.block_system = Some((at, System::Unknown));
                }
            }
        }
        let Some((place, line)) = self.system_waits else {
            return;
        };
        let Some((address, machine)) = self.entries[place].machine_value else {
            return;
        };
        let Some(token) = tokens.iter().find(|token| {
            token.kind == Kind::Word
                && token
                    .address
                    .as_deref()
                    .is_some_and(|written| written.eq_ignore_ascii_case(address))
        }) else {
            return; // the word may stand on the next line of the block
        };
        self.system_waits = None;
        let system = match token.value.as_ref() {
            Some(value) if Some(lex::decimal_of(value)) == Decimal::parse(machine) => {
                System::Machine
            }
            Some(_) => System::Work,
            None => System::Unknown,
        };
        let at = CodeAt {
            code: py_str(self.codes[place].get("code")),
            line,
        };
        if !self.entries[place].modal {
            self.block_system = Some((at, system));
            return;
        }
        if system != System::Machine {
            if let Some(left) = self.machine_system.take() {
                self.machine_spans.push((left.line, line));
            }
        }
        if system != System::Unknown {
            if let Some(left) = self.unknown_system.take() {
                self.unknown_spans.push((left.line, line));
            }
        }
        match system {
            System::Machine => {
                self.machine_system.get_or_insert(at);
            }
            System::Unknown => {
                self.unknown_system.get_or_insert(at);
            }
            System::Work => {}
        }
    }

    /// Rule 16: marks the words of the line that a code of its block owns. A word under an
    /// address the owner in force names is owned (and is no code itself); a code whose entry
    /// owns words becomes the owner for the rest of the block, and with `ownWordsBefore` of the
    /// words in front of it on its line too (Fagor and Sinumerik `S45 M19`: on Sinumerik M19
    /// stands alone with its S in the block, 840C programming guide 2001, p. 82, and the order
    /// Siemens advises has S in front of M, 840D sl/828D Fundamentals 2013, p. 38).
    fn mark_owned(&mut self, tokens: &[Token]) {
        let mut owned = HashMap::new();
        let mut owner = self.block_owner;
        for (i, token) in tokens.iter().enumerate() {
            let place = match token.kind {
                Kind::Word => {
                    let address = match nonempty(token.address.as_deref()) {
                        Some(address) if !is_assignment(token) || is_suffixed(token) => address,
                        _ => continue,
                    };
                    let address_upper = upper(address);
                    if let Some((code, words, _)) = owner.and_then(|place| self.owners.get(&place))
                    {
                        if words.contains(&address_upper) {
                            owned.insert(i, code.clone());
                            continue;
                        }
                    }
                    if !self.owner_heads.contains(head_of(&address_upper)) {
                        continue;
                    }
                    let value = token.value_text.as_deref().unwrap_or("");
                    self.entry_at(&format!("{}{}", address, value))
                }
                Kind::Call => {
                    let name = token.address.as_deref().unwrap_or("");
                    if name.is_empty() || !self.owner_heads.contains(head_of(&upper(name))) {
                        continue;
                    }
                    self.entry_at(name)
                }
                Kind::Keyword => {
                    let (name, _) = keyword_parts(tokens, i);
                    if !self.owner_heads.contains(head_of(&upper(strip(name)))) {
                        continue;
                    }
                    self.entry_at(&keyword_code(tokens, i, &self.index))
                }
                _ => continue,
            };
            if let Some(place) = place {
                if let Some((code, words, before)) = self.owners.get(&place) {
                    owner = Some(place);
                    // `ownWordsBefore`: the words of the line in front of the code as well.
                    for (at, word) in tokens.iter().enumerate().take(i).filter(|_| *before) {
                        if word.kind == Kind::Word
                            && !is_assignment(word)
                            && words.contains(&upper(word.address.as_deref().unwrap_or("")))
                        {
                            owned.entry(at).or_insert_with(|| code.clone());
                        }
                    }
                }
            }
        }
        self.block_owner = owner;
        self.owned = owned;
    }

    /// The speed words with the number of a spindle that are the angle of an oriented one, by
    /// their place in the line, with the code that makes them one (`M19 S2=45`). A plain `S`
    /// there is the code's own word already (rule 16, `mark_owned`).
    ///
    /// The code is the M function that owns the speed word: `M19`. Sinumerik: the word S takes
    /// the number of a spindle, and with M19 it is the stop position in degrees (840C
    /// programming guide 2001, p. 81-82; 810M programming guide 2003, p. 104-106, `M2=19`).
    /// Fagor: M19 turns the spindles whose S stands in the block, and the name behind the point
    /// chooses one (CNC 8065 programming manual, p. 124 and 126). A spindle that the same block
    /// starts (`M2=3`, `M3.S2`) keeps its speed.
    fn angle_words(&self, tokens: &[Token]) -> Vec<(usize, String)> {
        if !self.orients
            || !tokens
                .iter()
                .any(|token| self.numbered_speed(token).is_some())
        {
            return Vec::new();
        }
        let mut turned: Vec<Option<String>> = Vec::new();
        let mut started: Vec<String> = Vec::new();
        let mut code = String::new();
        for token in tokens.iter().filter(|token| token.kind == Kind::Word) {
            let address = upper(token.address.as_deref().unwrap_or(""));
            let Some(rest) = address.strip_prefix('M') else {
                continue;
            };
            let index = token.index.as_deref().map(upper);
            let suffixed = is_suffixed(token);
            // `M2=19`, `M[2]=19`: the spindle in front of the value. `M19.S2`: behind the point.
            let spindle = if suffixed {
                let name = index.as_deref().and_then(|name| name.split('.').next());
                name.and_then(|name| name.strip_prefix('S'))
                    .map(spindle_number)
            } else if is_assignment(token) {
                Some(spindle_number(index.as_deref().unwrap_or(rest)))
            } else {
                None
            };
            let value = token.value_text.as_deref().unwrap_or("");
            match strip(value).trim_start_matches('0') {
                "3" | "4" => started.extend(spindle),
                number => {
                    let owner = self
                        .entry_at(&format!("M{number}"))
                        .and_then(|place| self.owners.get(&place));
                    if let Some((name, words, _)) = owner {
                        if words.contains(&self.speed_address) {
                            code.clone_from(name);
                            turned.push(spindle);
                        }
                    }
                }
            }
        }
        if turned.is_empty() {
            return Vec::new();
        }
        let is_angle = |number: &String| {
            !started.contains(number)
                && turned
                    .iter()
                    .any(|spindle| spindle.as_ref().is_none_or(|spindle| spindle == number))
        };
        tokens
            .iter()
            .enumerate()
            .filter(|(_, token)| {
                self.numbered_speed(token)
                    .is_some_and(|number| is_angle(&number))
            })
            .map(|(i, _)| (i, code.clone()))
            .collect()
    }

    /// The number of the spindle a speed word names (`S2=900`, `S[2]=900`), or `None`.
    pub fn numbered_speed(&self, token: &Token) -> Option<String> {
        if !is_assignment(token) || is_suffixed(token) {
            return None;
        }
        let address = upper(token.address.as_deref()?);
        let rest = address.strip_prefix(self.speed_address.as_str())?;
        let number = match &token.index {
            Some(index) if rest.is_empty() => strip(index),
            None => rest,
            _ => return None,
        };
        (!number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()))
            .then(|| spindle_number(number))
    }

    /// Rule 16: the code that owns the word at place `index` of the line just applied, or
    /// `None`.
    pub fn owner_of(&self, index: usize) -> Option<&str> {
        self.owned.get(&index).map(String::as_str)
    }

    // -- the codes of a block -------------------------------------------------

    /// The entry of the code `address + value` (a word, `G01`), or `None`.
    fn word_entry(&self, address: &str, value: &str) -> Option<usize> {
        self.entry_at(&format!("{}{}", address, value))
    }

    /// The codes of the line the database knows, with the places of their entries, in
    /// written order, and whether the line ends in a continuation marker.
    fn block_codes(&self, tokens: &[Token]) -> (Vec<(String, usize)>, bool) {
        let mut out = Vec::new();
        let mut continued = false;
        for (i, token) in tokens.iter().enumerate() {
            match token.kind {
                Kind::Word => {
                    let address = match nonempty(token.address.as_deref()) {
                        Some(address) => address,
                        None => continue,
                    };
                    if is_assignment(token) {
                        continue;
                    }
                    let value = token.value_text.as_deref().unwrap_or("");
                    if let Some(place) = self.word_entry(address, value) {
                        out.push((format!("{}{}", address, value), place));
                    }
                }
                Kind::Call => {
                    if let Some(name) = nonempty(token.address.as_deref()) {
                        if let Some(place) = self.entry_at(name) {
                            out.push((name.to_string(), place));
                        }
                    }
                }
                Kind::Keyword => {
                    let code = keyword_code(tokens, i, &self.index);
                    if let Some(place) = self.entry_at(&code) {
                        out.push((code, place));
                    }
                }
                Kind::Continuation => continued = true,
                _ => {}
            }
        }
        (out, continued)
    }

    /// The code goes in force in its modal group and opens or ends frames: all that
    /// [`ModalInterpreter::touched`] asks again. It writes `groups` and `frames` and nothing else, and
    /// reads beside them only the words of the block and the database, none of what `apply_sets` and
    /// the rest of `apply_code` write.
    fn apply_in_force(&mut self, canonical: &str, line: i64, place: usize) {
        let entry: &'a Json = &self.codes[place];
        let facts = &self.facts[place];
        let (modal, framed) = (facts.modal, facts.framed);
        let group = facts.group.clone();
        let group = group.as_deref();
        // `frameFromStart`: the first code of its group, below a position.
        let start_unknown = self.has_start_frames
            && self.position_written
            && from_start(entry)
            && group.is_some_and(|group| self.group(group).is_none());

        // Rule 1: a modal entry becomes the active code of its group.
        if let (true, Some(group)) = (modal, group) {
            self.set_group(
                group,
                GroupValue {
                    code: canonical.to_string(),
                    line,
                    assumed: false,
                    from: None,
                },
            );
        }

        if self.entries[place].sets.text("radiusComp") == Some("off") {
            self.end_compensation(group);
        }
        if start_unknown {
            self.open_frame(canonical, line, group, BTreeSet::new());
        } else if framed && self.block_arguments.is_some() {
            self.apply_unread_frame(entry, canonical, group, line);
        } else if framed {
            self.apply_frame(entry, canonical, group, line);
        }
    }

    /// A [`Watch`] over the frames of the `groups` and over the `codes`, for a program of which
    /// nothing is read yet.
    pub fn watch(&mut self, groups: &HashSet<&str>, codes: &HashSet<&str>) -> Watch {
        let mut watch = Watch {
            parts: Vec::new(),
            bare: Vec::new(),
            held: Vec::new(),
            groups: Vec::new(),
            matters: Vec::new(),
        };
        for (place, facts) in self.facts.iter().enumerate() {
            let entry = &self.codes[place];
            let (Some(code), Some(group)) = (&facts.canonical, &facts.group) else {
                continue;
            };
            let named = codes.contains(code.as_str());
            let part = |hold: Hold| (code.clone(), hold);
            if named && facts.modal && !watch.parts.contains(&part(Hold::Group)) {
                watch.parts.push(part(Hold::Group));
                if !watch.groups.iter().any(|(known, _)| known == group) {
                    let value = GroupValue {
                        code: code.clone(),
                        line: ABOVE,
                        assumed: false,
                        from: None,
                    };
                    watch.groups.push((group.clone(), value));
                }
            }
            let opens = facts.framed && frame_of(entry) != Some("close");
            if !opens
                || !(named || groups.contains(group.as_str()))
                || watch.parts.contains(&part(Hold::Frame))
            {
                continue;
            }
            let mut words: BTreeSet<String> = zero_words_of(entry).into_iter().collect();
            if entry.get("frameByAxis").is_true()
                || words.iter().any(|word| self.axes.contains(word))
            {
                words.extend(self.axes.iter().cloned());
            }
            watch.parts.push(part(Hold::Frame));
            let held = words.iter().map(|word| part(Hold::Word(word.clone())));
            watch.parts.extend(held);
            let frame = |nonzero: BTreeSet<String>| Frame {
                code: code.clone(),
                line: ABOVE,
                group: Some(group.clone()),
                nonzero,
            };
            watch.bare.push(frame(BTreeSet::new()));
            if !words.is_empty() {
                watch.held.push(frame(words));
            }
        }
        let watched = |group: &Option<String>| {
            let mut groups = watch.groups.iter();
            groups.any(|(known, _)| Some(known) == group.as_ref())
        };
        let matters = (0..self.codes.len()).map(|place| {
            let facts = &self.facts[place];
            let framed = facts.framed;
            if facts.modal && watched(&facts.group) {
                return true;
            }
            // A code that only ends frames ends the most when it stands alone.
            if !framed || frame_of(&self.codes[place]) != Some("close") {
                return framed;
            }
            let (frames, groups) =
                self.with_open(&[place], watch.bare.clone(), watch.groups.clone());
            frames.len() < watch.bare.len() || groups.len() < watch.groups.len()
        });
        let matters = matters.collect();
        Watch { matters, ..watch }
    }

    /// What the line just applied does to the parts of `watch`, by the rules of the state itself:
    /// its codes are applied again, with nothing open and with everything open. `None` where it
    /// does nothing to them.
    pub fn touched(&mut self, watch: &Watch) -> Option<Touched> {
        if !self.line_codes.iter().any(|place| watch.matters[*place]) {
            return None;
        }
        let codes = self.line_codes.clone();
        let (opened, set) = self.with_open(&codes, Vec::new(), Vec::new());
        let (bare, groups) = self.with_open(&codes, watch.bare.clone(), watch.groups.clone());
        let held = match watch.held.is_empty() {
            true => Vec::new(),
            false => self.with_open(&codes, watch.held.clone(), Vec::new()).0,
        };
        let of = |frames: &[Frame], code: &str| frames.iter().position(|frame| frame.code == code);
        let mut out = Touched::default();
        for (part, (code, hold)) in watch.parts.iter().enumerate() {
            let here = of(&opened, code).map(|at| &opened[at].nonzero);
            let (opens, goes_on) = match hold {
                Hold::Group => {
                    let group = self
                        .entry_at(code)
                        .and_then(|at| self.facts[at].group.clone());
                    let mut groups = groups.iter();
                    (
                        set.iter().any(|(_, value)| value.code == *code),
                        groups.any(|(name, v)| Some(name) == group.as_ref() && v.line == ABOVE),
                    )
                }
                Hold::Frame => (
                    here.is_some_and(BTreeSet::is_empty),
                    of(&bare, code).is_some_and(|at| bare[at].line == ABOVE),
                ),
                Hold::Word(word) => {
                    let opens = here.is_some_and(|words| words.contains(word));
                    let left = of(&held, code).is_some_and(|at| held[at].nonzero.contains(word));
                    (opens, left && !opens)
                }
            };
            if opens {
                out.opens.push(part);
            }
            if !goes_on {
                out.ends.push(part);
            }
        }
        (out != Touched::default()).then_some(out)
    }

    /// The frames and the codes in force behind the codes at `places`, were these the ones in
    /// front of them. The state itself stays as it is.
    fn with_open(
        &mut self,
        places: &[usize],
        frames: Vec<Frame>,
        groups: Vec<(String, GroupValue)>,
    ) -> (Vec<Frame>, Vec<(String, GroupValue)>) {
        let own = (
            std::mem::replace(&mut self.frames, frames),
            std::mem::replace(&mut self.groups, groups),
        );
        for place in places {
            let code = self.facts[*place].canonical.clone().unwrap_or_default();
            self.apply_in_force(&code, HERE, *place);
        }
        (
            std::mem::replace(&mut self.frames, own.0),
            std::mem::replace(&mut self.groups, own.1),
        )
    }

    /// Applies one written code of the database (rule 9: an unknown one never gets here).
    fn apply_code(&mut self, code: &str, line: i64, place: usize) {
        let facts = self.facts[place].clone();
        let canonical = facts.canonical.unwrap_or_else(|| code.to_string());
        let sets = self.entries[place].sets;
        self.apply_in_force(&canonical, line, place);
        self.apply_sets(sets, line, false);
        match sets.text("spindleWord") {
            Some("angle") => {
                let at = CodeAt {
                    code: canonical.clone(),
                    line,
                };
                self.spindle_angle = Some((at, None));
            }
            Some("speed") => self.spindle_angle = None,
            _ => {}
        }
        let tcp_group = if facts.modal {
            facts.group.as_deref()
        } else {
            None
        };
        self.apply_tcp(sets, &canonical, tcp_group, line);
        if facts.axis_plane {
            self.axis_plane = true;
        }

        // Rule 6: the block's feed word is a time here, not a feed.
        if facts.f_not_feed {
            self.block.f_not_feed = true;
            if nonempty(self.block_dwell.as_deref()).is_none() {
                self.block_dwell = Some(canonical.clone());
            }
        }

        let cycle = Cycle {
            code: canonical.clone(),
            line,
            pitch_feed: facts.pitch,
        };
        let ambiguous = facts.ambiguous.then(|| canonical.clone());
        if self.entries[place].return_level {
            self.return_level = Some(line);
        }
        match sets.text("callAfterMoves") {
            Some("on") => self.modal_programs.push(canonical.clone()),
            Some("off") => self.end_modal_program(facts.group.as_deref()),
            _ => {}
        }
        match facts.cycle.as_deref() {
            Some(kind @ ("define" | "call" | "call-modal")) => {
                self.apply_defined(kind, &canonical, line, facts.pitch);
                return;
            }
            // Rule 11b: read in `update`.
            Some("call-modal-next") => return,
            Some("start") if self.block_modal_next => {
                // Rule 11b: written behind `MCALL`, the cycle does not run here; it runs
                // after every following positioning block until the word stands alone.
                self.mcall = Some(cycle);
                return;
            }
            Some("cancel") => {
                // Rule 2: the cycle is off, and with it the ambiguity it was carrying.
                self.active_cycle = None;
                self.modal_ambiguous = None;
                return;
            }
            Some("start") => {
                // Rule 2. A non-modal start is a flag of this block and nothing more.
                self.block.cycle = Some(canonical);
                if facts.pitch {
                    self.block.pitch_feed = true;
                }
                if facts.modal {
                    self.block_started = true;
                    self.active_cycle = Some(cycle);
                    self.modal_ambiguous = ambiguous;
                } else if ambiguous.is_some() {
                    self.block_ambiguous = ambiguous;
                }
                return;
            }
            _ => {}
        }
        if facts.group.as_deref() == Some("motion") {
            // Rule 3. A threading pass is a move whose feed is a lead, so it does not
            // cancel: it becomes the cycle. An ambiguous move is treated the same way.
            if facts.pitch || facts.ambiguous {
                self.block.cycle = Some(canonical);
                if facts.pitch {
                    self.block.pitch_feed = true;
                }
                self.active_cycle = Some(cycle);
                self.modal_ambiguous = ambiguous;
            } else if facts.modal && !self.keeps_cycle(place) {
                // A one-shot move (Fanuc `G31`) is no code of the motion group: it cancels nothing.
                self.active_cycle = None;
                self.modal_ambiguous = None;
            }
            return;
        }
        if ambiguous.is_some() {
            // A code that is neither a cycle nor a move (Fanuc `G92` on a mill).
            self.block_ambiguous = ambiguous;
        }
    }

    /// A code with `sets.radiusComp: 'off'` ends the radius compensation in force, whatever its
    /// own group is: the DIN/ISO rotation `G73` ends `G41` (TNC 640 cycles 892905-18, 2019,
    /// p. 235-236: the definition of the rotation cancels it). A group that has a compensation
    /// of its own (Okuma machining centre, `G43` and `G44` in three dimensions) ends no other:
    /// `G43` leaves `G41` on. Whether a code of `group` ends the compensation of the group `other`.
    pub fn ends_compensation(&self, group: Option<&str>, other: &str) -> bool {
        let only = group.filter(|group| self.comp_groups.contains(*group));
        only.is_none_or(|only| other == only)
    }

    /// The groups with a code that switches a radius compensation on.
    pub fn comp_groups(&self) -> &BTreeSet<String> {
        &self.comp_groups
    }

    fn end_compensation(&mut self, group: Option<&str>) {
        let ended: Vec<String> = self
            .groups
            .iter()
            .filter(|(name, value)| {
                self.ends_compensation(group, name)
                    && self.entry_at(&value.code).is_some_and(|place| {
                        self.entries[place].sets.text("radiusComp") == Some("on")
                    })
            })
            .map(|(name, _)| name.clone())
            .collect();
        self.groups.retain(|(name, _)| !ended.contains(name));
    }

    /// Rule 17b: the group, with its code so far, of a modal code that a colon ties to a
    /// `blockFeed` code in front of it (DIN/ISO `G79:G01 X+3 Y+4 Z+5`: the way the call goes to
    /// its position). That code is part of the call: it says how this block moves, and the code
    /// in force before it goes on behind the block (iTNC 530 DIN/ISO, SW 340 490-04,
    /// p. 303-304: the block gives the start position of one cycle, and its feed is for that
    /// way alone).
    fn tied_group(&self, tokens: &[Token]) -> Option<(String, Option<GroupValue>)> {
        let entry_of = |token: &Token| {
            let address =
                nonempty(token.address.as_deref()).filter(|_| token.kind == Kind::Word)?;
            self.word_entry(address, token.value_text.as_deref().unwrap_or(""))
        };
        tokens.windows(3).find_map(|three| {
            if three[1].text != ":" {
                return None;
            }
            let call = entry_of(&three[0])?;
            if !self.codes[call].get("blockFeed").is_true() {
                return None;
            }
            let facts = &self.facts[entry_of(&three[2])?];
            let group = facts.group.as_deref().filter(|_| facts.modal)?;
            Some((group.to_string(), self.group(group).cloned()))
        })
    }

    /// `keepsCycle`: the motion code does not end the drilling cycle in force.
    fn keeps_cycle(&self, place: usize) -> bool {
        match self.entries[place].keeps_cycle {
            Some("always") => true,
            Some(_) => self.block_started,
            None => false,
        }
    }

    /// The end of the last call after every move that a code of the same group began: the
    /// calls nest (Okuma `MODIN` in `MODIN`). The end of the calls of another group ends no
    /// other: `G300` ends a macro of the machine builder and never a `MODIN`.
    fn end_modal_program(&mut self, group: Option<&str>) {
        let last = self.modal_programs.iter().rposition(|code| {
            self.entry_at(code)
                .is_some_and(|place| self.facts[place].group.as_deref() == group)
        });
        if let Some(last) = last {
            self.modal_programs.remove(last);
        }
    }

    /// Rule 13: which calls of the block are written without arguments, and whether the
    /// block writes any value besides its codes (`frameWithoutValues`).
    fn read_values(&mut self, tokens: &[Token]) {
        self.calls_bare.clear();
        self.block_values = false;
        self.block_words.clear();
        self.block_subs.clear();
        if self.has_zero_frames || self.has_axis_frames {
            for token in tokens {
                if token.kind != Kind::Word {
                    continue;
                }
                if let Some(address) = nonempty(token.address.as_deref()) {
                    let address = upper(address);
                    let value = token.value_text.clone().unwrap_or_default();
                    if value.is_empty() && self.block_words.contains_key(&address) {
                        continue;
                    }
                    self.block_words.insert(address, (value, token.incremental));
                }
            }
        }
        if self.has_empty_closes {
            for (i, token) in tokens.iter().enumerate() {
                if token.kind != Kind::Keyword || token.value_text.is_some() {
                    continue;
                }
                let number = match next_code_token(tokens, i + 1) {
                    Some(next) if next.address.is_none() => match next.value_text.as_deref() {
                        Some(number) => number,
                        None => continue,
                    },
                    _ => continue,
                };
                let name = nonempty(token.address.as_deref()).unwrap_or(&token.text);
                if let (Some((_, part)), Some(joined)) = (
                    number.split_once('.'),
                    joined_code(name, Some(number), &self.index),
                ) {
                    if all_digits(part) {
                        self.block_subs
                            .insert(lex::normalize_code(&joined), part.to_string());
                    }
                }
            }
        }
        self.call_args.clear();
        if !(self.has_bare_frames || self.has_zero_calls) {
            return;
        }
        if self.has_zero_calls {
            self.read_factors(tokens);
        }
        for token in tokens {
            let value = token.value_text.as_deref().unwrap_or("");
            let address = token.address.as_deref().unwrap_or("");
            if token.kind == Kind::Call && !address.is_empty() {
                let key = lex::normalize_code(address);
                self.calls_bare.insert(key.clone(), strip(value).is_empty());
                self.call_args.insert(key, value.to_string());
            } else if token.kind == Kind::Word && !value.is_empty() {
                if !address.is_empty()
                    && !is_assignment(token)
                    && self.word_entry(address, value).is_some()
                {
                    continue; // one of the block's codes (`G17`), not a value
                }
                self.block_values = true;
            }
        }
    }

    /// D6-5 for a code that is no call: the argument that can close its frame stands behind it,
    /// in brackets (Fagor `#SCALE [1]`) or in the word of its parameter (`G72 S1`).
    fn read_factors(&mut self, tokens: &[Token]) {
        for (i, token) in tokens.iter().enumerate() {
            let code = match token.kind {
                Kind::Keyword => token.text.clone(),
                Kind::Word => format!(
                    "{}{}",
                    token.address.as_deref().unwrap_or(""),
                    token.value_text.as_deref().unwrap_or("")
                ),
                _ => continue,
            };
            let param = match self.entry_at(&code) {
                Some(place) => self.codes[place].get("params").items().first(),
                None => None,
            };
            let Some(param) = param else { continue };
            if param.get("frameZero").is_null() && param.get("frameCloses").is_null() {
                continue;
            }
            let args = match next_code_token(tokens, i + 1) {
                Some(next) if next.kind == Kind::Expression => next
                    .text
                    .strip_prefix('[')
                    .and_then(|text| text.strip_suffix(']')),
                Some(next)
                    if next.kind == Kind::Word
                        && next.address.as_deref().map(upper).as_deref()
                            == param.get("address").as_str() =>
                {
                    Some(next.value_text.as_deref().unwrap_or(""))
                }
                _ => None,
            };
            if let Some(args) = args {
                self.call_args
                    .insert(lex::normalize_code(&code), args.to_string());
            }
        }
    }

    /// Rule 13: the code is written without values: `CYCLE800()`, or `TRANS` alone.
    fn written_bare(&self, code: &str) -> bool {
        match self.calls_bare.get(&lex::normalize_code(code)) {
            Some(bare) => *bare,
            None => !self.block_values,
        }
    }

    fn close_group(&mut self, group: Option<&str>) {
        self.frames.retain(|frame| frame.group.as_deref() != group);
    }

    fn open_frame(
        &mut self,
        code: &str,
        line: i64,
        group: Option<&str>,
        nonzero: BTreeSet<String>,
    ) {
        self.frames.retain(|frame| frame.code != code);
        self.frames.push(Frame {
            code: code.to_string(),
            line,
            group: group.map(str::to_string),
            nonzero,
        });
    }

    /// Rule 13 (P10): the coordinate frames a code opens and closes (`CodeEntry.frame`). An
    /// `open` code written again moves to the end; a `close` ends the open frames of its own
    /// group. `frameWithoutValues: 'close'`: written without values the code closes instead.
    fn apply_frame(&mut self, entry: &Json, code: &str, group: Option<&str>, line: i64) {
        // `frameEndsGroups` (Mazak series T): `G13.1` ends the polar input of `G122` as well.
        for ended in entry.get("frameEndsGroups").items() {
            self.close_group(ended.as_str());
            self.groups
                .retain(|(name, _)| Some(name.as_str()) != ended.as_str());
        }
        let zero_words = zero_words_of(entry);
        if !zero_words.is_empty() {
            self.apply_zero_frame(&zero_words, code, group, line);
            return;
        }
        let mut frame = frame_of(entry);
        if entry.get("frameWithoutValues").as_str() == Some("close") && self.written_bare(code) {
            frame = Some("close");
        } else if frame == Some("open")
            && self.has_zero_calls
            && zero_call_closes(
                entry,
                self.call_args
                    .get(&lex::normalize_code(code))
                    .map(String::as_str),
            )
        {
            // D6-5: the swivel to the home position, or `_TC "0"`: no tilt from here on.
            frame = Some("close");
        }
        match frame {
            Some("open") if entry.get("frameByAxis").is_true() => {
                // A second `G51.1` adds its axes to the ones already mirrored.
                let mut axes = self.block_axes();
                if let Some(open) = self.frames.iter().find(|frame| frame.code == code) {
                    axes.extend(open.nonzero.iter().cloned());
                }
                self.open_frame(code, line, group, axes);
            }
            Some("open") => self.open_frame(code, line, group, BTreeSet::new()),
            Some("close") => self.close_axes(group),
            _ => {}
        }
    }

    /// The frame of a G code whose words are the arguments of a macro (`argumentsBehind`): they
    /// say nothing about it. A code that can open a frame opens it, also one that a zero would
    /// end (`G7.1 C0`), and for every axis. An end counts only where it needs no words: `G69`
    /// ends the rotation, `G50.1` not the mirror image of an axis nobody can name.
    fn apply_unread_frame(&mut self, entry: &Json, code: &str, group: Option<&str>, line: i64) {
        let zero_words = zero_words_of(entry);
        if zero_words.is_empty() && frame_of(entry) == Some("close") {
            for ended in entry.get("frameEndsGroups").items() {
                self.close_group(ended.as_str());
                self.groups
                    .retain(|(name, _)| Some(name.as_str()) != ended.as_str());
            }
            let mut frames = std::mem::take(&mut self.frames);
            frames.retain(|frame| {
                let opener = self.entry_at(&frame.code).map(|place| &self.codes[place]);
                frame.group.as_deref() != group
                    || opener.is_some_and(|entry| {
                        entry.get("frameByAxis").is_true() || from_start(entry)
                    })
            });
            self.frames = frames;
            return;
        }
        let axes = match entry.get("frameByAxis").is_true() {
            true => self.axes.iter().cloned().collect(),
            false => zero_words.into_iter().collect(),
        };
        self.open_frame(code, line, group, axes);
    }

    /// `frameFromStart`: the block writes a position. Data, machine positions and distances
    /// (`G50 X100.`, `G4 X2.`, `G28 U0 W0`) are none.
    fn writes_position(&self, tokens: &[Token], codes: &[(String, usize)]) -> bool {
        !codes
            .iter()
            .any(|(_, place)| axis_words_of(&self.codes[*place]).is_some())
            && tokens.iter().any(|token| {
                token.kind == Kind::Word
                    && !token.incremental
                    && token.value_text.is_some()
                    && self
                        .position_letters
                        .contains(&upper(token.address.as_deref().unwrap_or("")))
            })
    }

    /// The axes the block writes.
    fn block_axes(&self) -> BTreeSet<String> {
        self.block_words
            .keys()
            .filter(|address| self.axes.contains(*address))
            .cloned()
            .collect()
    }

    /// A closing code ends the frames of its group. One that was opened axis by axis
    /// (`frameByAxis`) it ends only for the axes the block names: `G50.1 X0.` after
    /// `G51.1 X0. Y0.` leaves the mirror in Y. A block that names no axis ends all of it.
    fn close_axes(&mut self, group: Option<&str>) {
        let named = self.block_axes();
        let mut frames = std::mem::take(&mut self.frames);
        frames.retain_mut(|frame| {
            if frame.group.as_deref() != group {
                return true;
            }
            if self.has_start_frames
                && self
                    .entry_at(&frame.code)
                    .is_some_and(|place| from_start(&self.codes[place]))
            {
                // What stands above the first `G52.5` stays unknown, however often it is written.
                return true;
            }
            let by_axis = self
                .entry_at(&frame.code)
                .is_some_and(|place| self.codes[place].get("frameByAxis").is_true());
            if named.is_empty() || !by_axis {
                return false;
            }
            frame.nonzero.retain(|axis| !named.contains(axis));
            !frame.nonzero.is_empty()
        });
        self.frames = frames;
    }

    /// Rule 13, `frameZeroWords` (M10-2): the tilt is in force while any of its angle words
    /// stands at a value other than zero, and over once all of them are zero. A block that
    /// writes none of the words changes nothing, except the sub-block `frameEmptyCloses`
    /// names, and except a code that stands in a block of its own: `G7.1 H20.` and `G7.1` alone
    /// open the cylinder (Mazak series T takes the radius from X then, H740PB0031E p.96), and
    /// only a written 0 closes it. A word without a value counts as not zero; an incremental
    /// word is an increment.
    fn apply_zero_frame(&mut self, words: &[String], code: &str, group: Option<&str>, line: i64) {
        let mut written: Vec<(&String, (String, bool))> = Vec::new();
        for word in words {
            let mut found = self.block_words.get(word).cloned();
            if found.is_none() && !self.zero_prefix.is_empty() {
                let prefixed = format!("{}{}", self.zero_prefix, word);
                if let Some((value, _)) = self.block_words.get(&prefixed) {
                    if !words.contains(&prefixed) {
                        found = Some((value.clone(), true));
                    }
                }
            }
            if let Some(found) = found {
                match written.iter_mut().find(|(known, _)| *known == word) {
                    Some(slot) => slot.1 = found,
                    None => written.push((word, found)),
                }
            }
        }
        let codes = self.codes;
        let entry = self.entry_at(code).map(|place| &codes[place]);
        if written.is_empty() {
            // M12.5: an empty `CYCL DEF 19.1` is the manual's switch-off.
            if let Some(empty) = entry.and_then(empty_closes_of) {
                if self
                    .block_subs
                    .get(&lex::normalize_code(code))
                    .map(String::as_str)
                    == Some(empty)
                {
                    self.close_group(group);
                }
            }
            if entry.is_some_and(opens_without_zero_words) {
                let mut nonzero = self.nonzero_of(code);
                // `G7.1 X20.`: opened for an axis that `G7.1 C0` does not end.
                if words.iter().any(|word| self.axes.contains(word)) {
                    nonzero.extend(self.moved_axes());
                }
                self.open_frame(code, line, group, nonzero);
            }
            return;
        }
        if written
            .iter()
            .all(|(_, (value, incremental))| *incremental && is_zero(value))
        {
            return; // increments of zero: nothing turns, nothing is reset
        }
        // P4a fix B1: a scaling reads as none at its identity value, a tilt at zero.
        let identity = entry.map_or(0.0, identity_of);
        let mut nonzero = self.nonzero_of(code);
        for (word, (value, incremental)) in &written {
            if *incremental {
                if !is_zero(value) {
                    nonzero.insert((*word).clone());
                }
            } else if is_identity(value, identity) {
                nonzero.remove(*word);
            } else {
                nonzero.insert((*word).clone());
            }
        }
        if nonzero.is_empty() {
            self.close_group(group);
        } else {
            self.open_frame(code, line, group, nonzero);
        }
    }

    /// The words that hold the open frame of `code` open; none when it is not open.
    fn nonzero_of(&self, code: &str) -> BTreeSet<String> {
        self.frames
            .iter()
            .find(|frame| frame.code == code)
            .map(|frame| frame.nonzero.clone())
            .unwrap_or_default()
    }

    /// The axes the block names, an incremental address as the axis it moves (`H` as `C`).
    fn moved_axes(&self) -> BTreeSet<String> {
        let twins = incremental_axes(self.profile);
        let axis_of = |word: &String| {
            let twin = twins.iter().find(|(twin, _)| twin == word);
            twin.map(|(_, axis)| axis.clone())
                .or_else(|| self.axes.contains(word).then(|| word.clone()))
        };
        self.block_words.keys().filter_map(axis_of).collect()
    }

    /// Rule 14 (P10): tool centre point control (`sets.tcp`), which is no frame. A modal code
    /// of the same group as the code that switched it on ends it too.
    fn apply_tcp(&mut self, sets: Sets, code: &str, group: Option<&str>, line: i64) {
        match sets.get("tcp").as_str() {
            Some("on") => {
                self.tcp = Some(Tcp {
                    code: code.to_string(),
                    line,
                    group: group.map(str::to_string),
                })
            }
            Some("off") => self.tcp = None,
            _ => {
                if let (Some(tcp), Some(group)) = (&self.tcp, group) {
                    if tcp.group.as_deref() == Some(group) {
                        self.tcp = None;
                    }
                }
            }
        }
    }

    /// Rule 15 (P10): the bare axis letter of a `planeFromAxisWord` block names the plane.
    fn apply_tool_axis(&mut self, tokens: &[Token]) {
        for token in tokens {
            let address = match nonempty(token.address.as_deref()) {
                Some(address) if token.kind == Kind::Word => address,
                _ => continue,
            };
            if nonempty(token.value_text.as_deref()).is_some() {
                continue;
            }
            let letter = upper(address);
            let plane = plane_of_tool_axis(&letter);
            if self.axes.contains(&letter) || plane.is_some() {
                self.plane = plane.unwrap_or(UNKNOWN).to_string();
                return;
            }
        }
    }

    /// Rule 11: a definition of a cycle the database does not describe (`CYCL DEF 272`, `G880`,
    /// `SEL CYCLE`) replaces the one before it as well. A call runs it under the name it is written
    /// with, and nothing else is known of it. The number says which ones leave the cycle defined
    /// before (`numbered_cycle`).
    fn apply_undescribed(&mut self, tokens: &[Token], line: i64) {
        let mut found = None;
        if selects_cycle(tokens) {
            found = Some((Definition::Program, "SEL CYCLE".to_string()));
        }
        for (i, token) in tokens.iter().enumerate() {
            let address = token.address.as_deref().unwrap_or("");
            let (code, number) = match token.kind {
                Kind::Keyword => {
                    let code = keyword_code(tokens, i, &self.index);
                    (code, keyword_parts(tokens, i).1)
                }
                Kind::Word
                    if self.has_g_definitions && upper(address) == "G" && !is_assignment(token) =>
                {
                    match nonempty(token.value_text.as_deref()) {
                        Some(number) => (format!("{}{}", address, number), Some(number)),
                        None => continue,
                    }
                }
                _ => continue,
            };
            let undescribed = match self.entry_at(&code) {
                Some(place) => {
                    let facts = &self.facts[place];
                    facts.group.as_deref() == Some("cycle")
                        && facts.cycle.is_none()
                        && !facts.at_definition
                }
                None => token.kind == Kind::Word,
            };
            let Some(definition) = numbered_cycle(number).filter(|_| undescribed) else {
                continue;
            };
            let name = match number.and_then(|number| number.split('.').next()) {
                Some(whole) if token.kind == Kind::Keyword => format!("{} {}", code, whole),
                _ => code,
            };
            found = Some((definition, name));
        }
        if let Some((definition, code)) = found {
            // The next machining cycle defined with `CYCL DEF` ends `M89` (TNC 640 cycles p. 66).
            // Behind one nobody knows and behind `SEL CYCLE` the positions still count as calls.
            if definition == Definition::Machining {
                self.modal_call = None;
            }
            self.block_undescribed = Some(definition);
            self.defined_cycle = Some(Cycle {
                code,
                line,
                pitch_feed: false,
            });
        }
    }

    /// Whether `code`, a cycle that runs, is one the database does not describe
    /// (`apply_undescribed`).
    pub fn is_undescribed(&self, code: &str) -> bool {
        let undescribed = |place: usize| {
            let facts = &self.facts[place];
            facts.group.as_deref() == Some("cycle") && facts.cycle.is_none()
        };
        self.has_definitions && self.entry_at(code).is_none_or(undescribed)
    }

    /// Rule 11: a cycle defined once and run where it is called.
    fn apply_defined(&mut self, cycle: &str, code: &str, line: i64, pitch: bool) {
        if cycle == "define" {
            // It replaces any earlier definition and runs nothing; a modal call of the old
            // definition is over.
            let defined = Cycle {
                code: code.to_string(),
                line,
                pitch_feed: pitch,
            };
            self.block_defined = Some(defined.clone());
            self.block_undescribed = None;
            self.defined_cycle = Some(defined);
            self.modal_call = None;
            return;
        }
        if cycle == "call" {
            // Runs the definition once, and ends a modal call.
            self.modal_call = None;
        } else {
            // The first call of a modal call runs the cycle in its own block as well.
            self.modal_call = Some(CodeAt {
                code: code.to_string(),
                line,
            });
        }
        if self.defined_cycle.is_some() {
            self.block_run = self.defined_cycle.clone();
        }
    }

    /// Rule 11: a positioning block under a modal call runs the defined cycle. Rule 11b: one
    /// under a cycle a `'call-modal-next'` word made modal runs that cycle.
    fn apply_modal_call(&mut self, tokens: &[Token], codes: &[(String, usize)]) {
        if self.block_run.is_some() {
            return;
        }
        if self.modal_call.is_some() && self.defined_cycle.is_some() {
            if self.positions(tokens, codes) {
                self.block_run = self.defined_cycle.clone();
            }
            return;
        }
        if self.mcall.is_none() || self.block_modal_next {
            return;
        }
        if self.positions(tokens, codes) {
            self.block_run = self.mcall.clone();
        }
    }

    /// Whether the line moves to a position: an axis word with a value, or a code that moves
    /// around the pole (`pole: 'use'`), and no code of the block that makes its axis words
    /// data.
    fn positions(&self, tokens: &[Token], codes: &[(String, usize)]) -> bool {
        if self.axes.is_empty() {
            return false;
        }
        let entry = |place: &usize| &self.codes[*place];
        let moves = tokens.iter().any(|token| {
            token.kind == Kind::Word
                && self
                    .axes
                    .contains(&upper(token.address.as_deref().unwrap_or("")))
                && nonempty(token.value_text.as_deref()).is_some()
                && !is_assignment(token)
        }) || codes
            .iter()
            .any(|(_, place)| entry(place).get("pole").as_str() == Some("use"));
        moves
            && !codes
                .iter()
                .any(|(_, place)| self.entries[*place].axis_words == Some("data"))
    }

    /// What a code switches on (§7.2): the derived units of the state.
    fn apply_sets(&mut self, sets: Sets, line: i64, assumed: bool) {
        if !sets.truthy() {
            return;
        }
        if let Some(feed_unit) = nonempty(sets.get("feedUnit").as_str()) {
            self.feed_unit_group = feed_unit.to_string();
            // A modal feed mode ends a feed set by word: the two answer the same question.
            self.feed_unit_word = None;
        }
        if let Some(speed_unit) = one_of(sets.get("speedUnit"), &["rpm", "surface"]) {
            self.speed_unit = speed_unit.to_string();
        }
        if let Some(distance) = one_of(sets.get("distance"), &["absolute", "incremental"]) {
            self.distance = distance.to_string();
        }
        if let Some(plane) = one_of(sets.get("plane"), &["XY", "ZX", "YZ"]) {
            self.plane = plane.to_string();
        }
        if let Some(units) = one_of(sets.get("units"), &["mm", "inch"]) {
            self.units = Setting {
                value: units.to_string(),
                line,
                assumed,
                from: None,
            };
            // Sinumerik `G70`/`G71`: the feed stays in the basic system of the control (840D
            // sl/828D Grundlagen, 2013, p. 166-167), which is what the machine is set to;
            // `G700`/`G710` switch both.
            self.feed_units =
                (sets.text("unitsFor") == Some("positions")).then(|| self.basic_units.clone());
        }
        if let Some(diameter) = one_of(sets.get("diameter"), &["on", "off", "absolute-only"]) {
            self.diameter = Some(Setting {
                value: diameter.to_string(),
                line,
                assumed,
                from: None,
            });
        }
        if sets.get("speedLimit").is_true() {
            // Rule 4: of this block, whatever order the words are written in.
            self.block.speed_limit = true;
            // Rule 12: which side of the range it bounds.
            if sets.get("speedLimitBound").as_str() == Some("lower") {
                self.block_lower_limit = true;
            } else {
                self.block_upper_limit = true;
            }
        }
    }

    /// `namesMainSpindle` (Fagor `#MASTER S2`; 8065 programming manual, Ref. 1309, p. 116): from
    /// here on the speed in force is that of the spindle named, unknown until the program writes
    /// it. A name that cannot be read leaves it unknown too. The answer holds the names, which
    /// are no speeds.
    fn name_main_spindle<'t>(&mut self, tokens: &'t [Token], line: i64) -> Vec<&'t Token> {
        let mut found = Vec::new();
        for (i, token) in tokens.iter().enumerate() {
            let names = token.kind == Kind::Keyword
                && self
                    .entry_at(&token.text)
                    .is_some_and(|place| self.codes[place].get("namesMainSpindle").is_true());
            if !names {
                continue;
            }
            let behind = next_code_token(tokens, i + 1);
            let name = behind
                .map(|next| upper(strip(&next.text)))
                .unwrap_or_default();
            found.extend(behind);
            let main = match name.strip_prefix(self.speed_address.as_str()) {
                Some(number) if number.bytes().all(|b| b.is_ascii_digit()) => {
                    spindle_number(number)
                }
                _ => "?".to_string(),
            };
            if main != self.speed_spindle {
                self.speed = None;
            }
            self.main_named = Some(main);
            self.main_named_line = line;
        }
        found
    }

    /// Whether a speed word of this spindle (empty: the plain `S`) gives the speed in force. Which
    /// spindle is the main one at the start is a parameter of the machine (Fagor, 8065 programming
    /// manual, Ref. 1309, p. 115-117), so while the program names none, the speed is known only as
    /// long as one spindle alone has one.
    fn counts_speed(&mut self, spindle: &str) -> bool {
        if !self.names_spindle || self.main_named.is_some() {
            return true;
        }
        self.speed_names.insert(spindle.to_string());
        self.speed_names.len() == 1
    }

    /// The address words of the block: the feed, the speed and the clamp.
    fn apply_words(&mut self, tokens: &[Token], line: i64) {
        let names = if self.names_spindle {
            self.name_main_spindle(tokens, line)
        } else {
            Vec::new()
        };
        let angles = self.angle_words(tokens);
        let mut surface = false;
        for (i, token) in tokens.iter().enumerate() {
            if token.kind != Kind::Word {
                continue;
            }
            let mut address = upper(token.address.as_deref().unwrap_or(""));
            if address.is_empty() {
                continue;
            }
            if !self.read_addresses.contains(&address) && !address.starts_with(&self.speed_address)
            {
                continue;
            }
            if names.iter().any(|name| std::ptr::eq(*name, token)) {
                continue;
            }
            surface = surface || (token.index.is_none() && self.surface_words.contains(&address));
            if self.owned.contains_key(&i) {
                // Rule 16: a function's own word (`M128 F800`) is skipped as a whole.
                continue;
            }
            if angles.iter().any(|(place, _)| *place == i) {
                // `M19 S1=45`: an angle, so the speed in force stays.
                continue;
            }
            let main = self.main_spindle.is_some()
                && names_main_spindle(token, &self.speed_address, self.main_spindle.as_deref());
            if token.index.is_some() && !main {
                // `S[2]=500`, `LIMS[2]=1800`: the spindle (or axis) is the index's.
                continue;
            }
            if main {
                // P10 (decision 3): `S1=` and `S[1]=` are the main spindle's speed.
                address = self.speed_address.clone();
            }
            let mut spindle = String::new();
            if self.names_spindle && address != self.speed_address {
                spindle = self.numbered_speed(token).unwrap_or_default();
            }
            if (!spindle.is_empty() || self.main_named.is_some())
                && address.starts_with(&self.speed_address)
            {
                // The word is the speed in force where it is that of the main spindle; while the
                // program has not named one, see `counts_speed`. A clamp or a dwell of a numbered
                // spindle counts as long as no plain `S` is in force.
                let no_speed =
                    self.block.f_not_feed || self.block.speed_limit || self.spindle_angle.is_some();
                let other = match &self.main_named {
                    Some(main) => *main != spindle,
                    None => no_speed && self.speed.is_some() && self.speed_spindle.is_empty(),
                };
                if other {
                    continue;
                }
                address = self.speed_address.clone();
            }
            if self.feed_unit_words.contains_key(&address) {
                // Rule 5: the word says which unit its own value is in.
                self.feed_unit_word = Some(address);
                self.feed = Some(word_seen(token, line));
            } else if address == self.feed_address {
                // Rule 5: a plain feed word returns to the unit the modal group gives.
                self.feed_unit_word = None;
                // Rule 6: in an `fNotFeed` block this word is a dwell, not a feed.
                if !self.block.f_not_feed {
                    self.feed = Some(word_seen(token, line));
                }
            } else if self.speed_limit_words.contains(&address) {
                self.speed_limit = Some(word_seen(token, line));
            } else if address == self.speed_address {
                if self.block.f_not_feed {
                    // Rule 6 again: a speed word in a dwell block counts revolutions.
                    continue;
                }
                if self.block.speed_limit {
                    // Rule 12: a lower limit alone is neither the speed nor the clamp.
                    if self.block_upper_limit || !self.block_lower_limit {
                        self.speed_limit = Some(word_seen(token, line));
                    }
                } else if let Some((_, position)) = &mut self.spindle_angle {
                    // Okuma `G297`: the word is a position of the spindle, the speed stays.
                    *position = Some(word_seen(token, line).value_text);
                } else if self.counts_speed(&spindle) {
                    self.speed = Some(word_seen(token, line));
                    self.speed_spindle = spindle;
                } else {
                    self.speed = None;
                }
            }
        }
        if surface {
            // A cutting speed takes the place of the spindle speed: the control works the speed
            // out (TNC 640 Klartext 892903-18, 2019, p. 527: `S` counts while no constant
            // cutting speed is on). An `S` beside it is not in force either; one in a later
            // block is.
            self.speed = None;
        }
    }

    /// Rule 7, and after a tool change the tool the same line selects for the next one
    /// (`toolCall.next`: Brother `G100 T1 L2`).
    fn apply_tool(&mut self, tokens: &[Token], masked: &str, line: i64) {
        self.apply_tool_line(tokens, masked, line);
        if !self.block.tool_change {
            return;
        }
        let next = self
            .cp
            .and_then(|cp| next_tool(&masked.chars().collect::<Vec<char>>(), cp));
        if let Some((station, written)) = next {
            self.last_tool_unload = self.tool_from_before && names_no_tool(&station);
            self.last_tool = Some(Tool {
                station,
                written,
                line,
            });
        }
    }

    /// Rule 7: the tool of a tool line, as the profile's patterns read it.
    fn apply_tool_line(&mut self, tokens: &[Token], masked: &str, line: i64) {
        let cp = match self.cp {
            Some(cp) => cp,
            None => return,
        };
        let patterns = &cp.patterns;
        let trigger = match &patterns.tool_trigger {
            Some(trigger) => trigger,
            None => return,
        };
        let mut chars: Vec<char> = masked.chars().collect();
        // A tool number that is a variable: the rules read the line as they read a number.
        let unread = unread_tool(tokens, &chars, cp);
        let station = unread.as_ref().and_then(|unread| unread.station.as_deref());
        if let (Some(station), Some(last)) = (station, &self.last_tool) {
            if self.same_station(station, &last.station) {
                // `G180 T0202` with tool 2 in use: the same tool, whatever the word is.
                return;
            }
        }
        let unread = unread.map(|unread| {
            chars = unread.probe;
            unread.written
        });
        let ignored = patterns
            .tool_ignore
            .as_ref()
            .is_some_and(|ignore| ignore.is_match(&chars));
        // D3-4c `last-before`: the ignore rule does not stop a tool line.
        let is_tool = trigger.is_match(&chars) && (self.tool_from_before || !ignored);
        let mut found: Option<Tool> = None;
        let mut axis_named = false;
        if let Some(pattern) = &patterns.tool {
            if is_tool || self.tool_from_last {
                if let Some(found_match) = pattern.search(&chars) {
                    let text = |span: Option<(usize, usize)>| -> Option<String> {
                        span.map(|(start, end)| chars[start..end].iter().collect())
                    };
                    let named = |name: &str| {
                        pattern
                            .group_index(name)
                            .and_then(|group| text(found_match.group(group)))
                    };
                    // B1: no fallback to the whole match for a `tool` group that took no part.
                    if let Some(station) = named("tool") {
                        if !strip(&station).is_empty() {
                            found = Some(Tool {
                                station: strip(&station).to_string(),
                                written: strip(&text(found_match.group(0)).unwrap_or_default())
                                    .to_string(),
                                line,
                            });
                        }
                    }
                    axis_named = named("axis").is_some_and(|axis| !axis.is_empty());
                }
            }
        }
        if let Some(written) = unread.filter(|_| is_tool || self.tool_from_last) {
            // The tool is not known: no station, and nothing falls back to the tool before.
            found = Some(Tool {
                station: String::new(),
                written,
                line,
            });
        }
        let before = self.last_tool.clone();
        let before_unload = self.last_tool_unload;
        if let Some(found) = &found {
            self.last_tool = Some(found.clone());
            self.last_tool_unload = self.tool_from_before && ignored;
        }
        if !is_tool {
            // Okuma `TD=0 M423` gives the mounted tool back.
            if puts_away(&chars, cp).is_some() {
                self.tool = None;
                self.last_tool = None;
                self.last_tool_unload = false;
            }
            return;
        }
        if self.tool_from_before {
            // D3-4c: the change loads the tool selected before this line. A selected `T0`
            // is an unload: the change that follows it is no tool change.
            if before.is_some() && before_unload {
                self.tool = None;
                return;
            }
            self.block.tool_change = true;
            self.tool = before.map(|before| Tool { line, ..before });
            return;
        }
        if self.axis_aware {
            let repeats = |found: &Tool| {
                !axis_named
                    && !found.station.is_empty()
                    && before
                        .as_ref()
                        .is_some_and(|before| self.same_station(&found.station, &before.station))
            };
            if found.as_ref().is_none_or(repeats) {
                // T113: a speed change, not a tool change (rule 7).
                return;
            }
        }
        self.block.tool_change = true;
        if let Some(found) = found {
            self.tool = Some(found);
        } else if self.tool_from_last {
            if let Some(last) = &self.last_tool {
                // `toolFrom: same-line-or-last`: the station was written on an earlier line.
                self.tool = Some(Tool {
                    line,
                    ..last.clone()
                });
            }
        }
    }

    /// Whether two written tools name the same station, as the program map compares them:
    /// numerically for a number, exactly for a name in quotation marks; a lathe offset pair
    /// is collapsed where the profile's tool list says so.
    fn same_station(&self, a: &str, b: &str) -> bool {
        let quoted =
            |tool: &str| tool.chars().count() >= 2 && tool.starts_with('"') && tool.ends_with('"');
        let bare = |tool: &str| -> String {
            if quoted(tool) {
                return tool[1..tool.len() - 1].to_string();
            }
            if self.collapse_offsets
                && all_digits(tool)
                && tool.len() >= 4
                && tool.len().is_multiple_of(2)
            {
                return tool[..tool.len() / 2].to_string();
            }
            tool.to_string()
        };
        let number = |tool: &str| -> Option<String> {
            if quoted(tool) {
                return None;
            }
            let value = bare(tool);
            if !all_digits(&value) {
                return None;
            }
            let trimmed = value.trim_start_matches('0');
            Some(if trimmed.is_empty() { "0" } else { trimmed }.to_string())
        };
        let (a_number, b_number) = (number(a), number(b));
        if a_number.is_some() || b_number.is_some() {
            return a_number == b_number;
        }
        bare(a) == bare(b)
    }

    /// A program starts on `line` ([`program_start_of`]); answers whether that reset the
    /// tool. Every start after the first forgets the tool and the last tool written (M13,
    /// NC-4). The caller calls this before `update` of that line.
    pub fn program_start(&mut self, _line: i64) -> bool {
        self.programs += 1;
        if self.programs == 1 {
            return false;
        }
        self.tool = None;
        self.last_tool = None;
        self.last_tool_unload = false;
        true
    }

    /// What the geometry transforms read of the modal state, as one comparable value: the
    /// distance mode, the units, the plane, the plane group's code, the open frames, tool
    /// centre point control, the diameter mode and the cycles in force (active, defined,
    /// modal call).
    pub fn fingerprint(&self) -> Json {
        let defined = self.defined_cycle.as_ref().map(|cycle| cycle.code.clone());
        let modal = self.modal_call.as_ref().map(|call| call.code.clone());
        let active = if let Some(cycle) = &self.active_cycle {
            Some(cycle.code.clone())
        } else if modal.is_some() && defined.is_some() {
            defined.clone()
        } else {
            self.mcall.as_ref().map(|cycle| cycle.code.clone())
        };
        let mut out = vec![
            Json::from(self.distance.as_str()),
            Json::from(self.units.value.as_str()),
            Json::from(self.plane.as_str()),
            self.group("plane")
                .map_or(Json::Null, |value| Json::from(value.code.as_str())),
            Json::Arr(
                self.frames
                    .iter()
                    .map(|frame| Json::from(frame.code.as_str()))
                    .collect(),
            ),
            self.tcp
                .as_ref()
                .map_or(Json::Null, |tcp| Json::from(tcp.code.as_str())),
            self.diameter
                .as_ref()
                .map_or(Json::Null, |diameter| Json::from(diameter.value.as_str())),
            text_or_null(&active),
            text_or_null(&defined),
            text_or_null(&modal),
        ];
        if let Some(system) = &self.machine_system {
            out.push(Json::Str(format!("machine {}", system.code)));
        }
        if let Some(system) = &self.unknown_system {
            out.push(Json::Str(format!("unknown system {}", system.code)));
        }
        if let Some(code) = self.returns_to_level() {
            out.push(Json::Str(format!("level {}", code)));
        }
        Json::Arr(out)
    }

    // -- what is in force ---------------------------------------------------

    /// The code that makes the plain spindle word a position of the spindle (Okuma `G297`),
    /// while it is in force.
    pub fn spindle_position(&self) -> Option<&CodeAt> {
        self.spindle_angle.as_ref().map(|(at, _)| at)
    }

    /// The `ModalState` of §7.4, in the same camelCase keys TypeScript and Python use.
    pub fn state(&self) -> Json {
        let mut groups = Obj::new();
        for (group, value) in &self.groups {
            let mut obj = Obj::new();
            obj.insert("code", Json::from(value.code.as_str()));
            obj.insert("line", Json::Int(value.line));
            obj.insert("assumed", Json::Bool(value.assumed));
            obj.insert("from", text_or_null(&value.from));
            groups.insert(group.as_str(), Json::Obj(obj));
        }
        let tool = match &self.tool {
            Some(tool) => {
                let mut obj = Obj::new();
                obj.insert("station", Json::from(tool.station.as_str()));
                obj.insert("written", Json::from(tool.written.as_str()));
                obj.insert("line", Json::Int(tool.line));
                Json::Obj(obj)
            }
            None => Json::Null,
        };
        let flags = self.block_flags();
        let mut block = Obj::new();
        block.insert("cycle", text_or_null(&flags.cycle));
        block.insert("pitchFeed", Json::Bool(flags.pitch_feed));
        block.insert("speedLimit", Json::Bool(flags.speed_limit));
        block.insert("fNotFeed", Json::Bool(flags.f_not_feed));
        block.insert("toolChange", Json::Bool(flags.tool_change));

        let mut state = Obj::new();
        state.insert("groups", Json::Obj(groups));
        state.insert("feedUnit", Json::from(self.feed_unit()));
        state.insert("speedUnit", Json::from(self.speed_unit.as_str()));
        state.insert("distance", Json::from(self.distance.as_str()));
        state.insert("units", setting_json(&self.units, "value"));
        if let Some(own) = self.feed_units() {
            state.insert("feedUnits", setting_json(own, "value"));
        }
        state.insert("plane", Json::from(self.plane.as_str()));
        state.insert(
            "diameter",
            self.diameter
                .as_ref()
                .map_or(Json::Null, |diameter| setting_json(diameter, "mode")),
        );
        state.insert("tool", tool);
        state.insert("feed", seen_json(&self.feed));
        state.insert("speed", seen_json(&self.speed));
        state.insert("speedLimit", seen_json(&self.speed_limit));
        if self.has_spindle_words {
            let angle = self.spindle_angle.as_ref().map(|(at, position)| {
                let mut obj = Obj::new();
                obj.insert("code", Json::from(at.code.as_str()));
                obj.insert("line", Json::Int(at.line));
                obj.insert("position", text_or_null(position));
                Json::Obj(obj)
            });
            state.insert("spindleAngle", angle.unwrap_or(Json::Null));
        }
        state.insert("activeCycle", cycle_json(self.active_cycle_state()));
        state.insert("definedCycle", cycle_json(self.defined_cycle.as_ref()));
        state.insert(
            "modalCall",
            self.modal_call
                .as_ref()
                .map_or(Json::Null, |call| code_at_json(&call.code, call.line)),
        );
        state.insert(
            "frame",
            self.frame()
                .map_or(Json::Null, |frame| code_at_json(&frame.code, frame.line)),
        );
        state.insert(
            "tcp",
            self.tcp()
                .map_or(Json::Null, |tcp| code_at_json(&tcp.code, tcp.line)),
        );
        state.insert(
            "pitchFeedAmbiguous",
            self.pitch_feed_ambiguous().map_or(Json::Null, Json::from),
        );
        state.insert("block", Json::Obj(block));
        // Rule 18: only on a line of a data entry.
        if let Some(entry) = self.data_entry.as_ref().filter(|_| self.in_data_entry()) {
            state.insert("dataEntry", Json::from(entry.code()));
        }
        Json::Obj(state)
    }

    /// §7.4 `activeCycle`: the modal cycle, or the defined cycle while a modal call is on.
    fn active_cycle_state(&self) -> Option<&Cycle> {
        if self.active_cycle.is_some() {
            return self.active_cycle.as_ref();
        }
        if self.modal_call.is_some() && self.defined_cycle.is_some() {
            return self.defined_cycle.as_ref();
        }
        self.mcall.as_ref()
    }

    /// The code that selected the machine coordinate system the positions of the block are in
    /// (`machineValue`: Okuma `G15 H0`, or `G16 H0` for its block), or `None`.
    pub fn machine_system(&self) -> Option<&CodeAt> {
        match &self.block_system {
            Some((at, System::Machine)) => Some(at),
            Some(_) => None,
            None => self.machine_system.as_ref(),
        }
    }

    /// The code that puts the positions of the block in a coordinate system that is neither
    /// the one in force for the program nor known to be the machine's: another work system
    /// for this block alone (`G16 H5`), or one gEdit cannot tell ([`Self::unknown_system`]).
    pub fn other_system(&self) -> Option<&CodeAt> {
        match &self.block_system {
            Some((at, System::Work | System::Unknown)) => Some(at),
            Some((_, System::Machine)) => None,
            None => self.unknown_system.as_ref(),
        }
    }

    /// The code whose number gEdit cannot read (`G15 H=VC1`, `G16 H=VC2`) while the system it
    /// selects is in force.
    pub fn unknown_system(&self) -> Option<&CodeAt> {
        match &self.block_system {
            Some((at, System::Unknown)) => Some(at),
            Some(_) => None,
            None => self.unknown_system.as_ref(),
        }
    }

    /// The code `at` as it selects the machine coordinate system, with the number that does it
    /// (`G15 H0`).
    pub fn machine_system_name(&self, at: &CodeAt) -> String {
        match self
            .code_entry(&at.code)
            .and_then(|read| read.machine_value)
        {
            Some((address, value)) => format!("{} {}{}", at.code, address, value),
            None => at.code.clone(),
        }
    }

    /// Whether `line` stands where the machine coordinate system was in force before.
    pub fn in_machine_span(&self, line: i64) -> bool {
        within(&self.machine_spans, line)
    }

    /// Whether `line` stands where a system gEdit cannot tell was in force before.
    pub fn in_unknown_span(&self, line: i64) -> bool {
        within(&self.unknown_spans, line)
    }

    /// The line of the level the cycles return to (`returnLevel`: Okuma `G71`), or `None`.
    pub fn return_level(&self) -> Option<i64> {
        self.return_level
    }

    /// The code in force under which a drilling cycle returns to that level
    /// (`cycleReturn: "level"`: Okuma `M53`), or `None`.
    pub fn returns_to_level(&self) -> Option<&str> {
        if !self.has_level_returns {
            return None;
        }
        self.groups.iter().find_map(|(_, value)| {
            let read = self.code_entry(&value.code)?;
            (read.sets.text("cycleReturn") == Some("level")).then_some(value.code.as_str())
        })
    }

    /// The program the control runs after every move (`MODIN`, `MCALL L100`), as called.
    pub fn modal_program(&self) -> Option<&str> {
        self.modal_programs.last().map(String::as_str)
    }

    /// §7.4 `block`: `cycle` is the cycle that runs here, the defined one included.
    pub fn block_flags(&self) -> BlockFlags {
        let mut block = self.block.clone();
        if block.cycle.is_none() {
            block.cycle = self.block_run.as_ref().map(|cycle| cycle.code.clone());
        }
        block
    }

    /// `per-minute`, `per-rev`, `per-tooth`, `inverse-time`, `travel-time` or unknown. A
    /// word (Klartext `FU` / `FZ`) wins over the modal group while it is in force (rule 5).
    pub fn feed_unit(&self) -> &str {
        match &self.feed_unit_word {
            Some(word) => self
                .feed_unit_words
                .get(word)
                .map_or(UNKNOWN, String::as_str),
            None => &self.feed_unit_group,
        }
    }

    /// `rpm`, `surface` or unknown.
    pub fn speed_unit(&self) -> &str {
        &self.speed_unit
    }

    /// The main spindle the program named last (Fagor `#MASTER S2`: `2`, `S`: empty, `?` for a name
    /// that is not read), and the line of it.
    pub fn named_main(&self) -> Option<(&str, i64)> {
        let main = self.main_named.as_deref()?;
        Some((main, self.main_named_line))
    }

    /// `absolute`, `incremental` or unknown.
    pub fn distance(&self) -> &str {
        &self.distance
    }

    /// Puts the modes back that `before` has, as the end of a Sinumerik subprogram with `SAVE`
    /// does with the modal G commands (840D sl NC programming, SW 4.94, p. 501-502).
    pub fn restore_modes(&mut self, before: &ModalInterpreter<'a>) {
        const MODES: [&str; 6] = [
            "motion",
            "plane",
            "distance",
            "units",
            "diametermode",
            "compensation",
        ];
        let mode = |group: &&(String, GroupValue)| MODES.contains(&group.0.as_str());
        self.groups.retain(|group| !mode(&group));
        self.groups
            .extend(before.groups.iter().filter(mode).cloned());
        self.plane = before.plane.clone();
        self.distance = before.distance.clone();
        self.units = before.units.clone();
        self.feed_units = before.feed_units.clone();
        self.diameter = before.diameter.clone();
        self.axis_plane = before.axis_plane;
    }

    /// Puts the programmable frame (`ROT`, `MIRROR`, `SCALE`) of `before` back, as the end of a
    /// subprogram with `SAVE` always does. A system frame (`CYCLE800`, `TOROT`) and a
    /// transformation (`TRANSMIT`) stay as they are (840D sl basic functions 2012, p. 855-856; the
    /// machine data decide on the settable and the basic frames only).
    pub fn restore_frame(&mut self, before: &ModalInterpreter<'a>) {
        let own = |frame: &&Frame| frame.group.as_deref() == Some("frame");
        let codes = |frames: &[Frame]| -> Vec<String> {
            let frames = frames.iter().filter(own);
            frames.map(|frame| frame.code.clone()).collect()
        };
        if codes(&self.frames) != codes(&before.frames) {
            self.frames.retain(|frame| !own(&frame));
            self.frames
                .extend(before.frames.iter().filter(own).cloned());
        }
    }

    /// `XY`, `ZX`, `YZ` or unknown.
    pub fn plane(&self) -> &str {
        &self.plane
    }

    /// `mm`, `inch` or unknown, with the line that set it.
    pub fn units(&self) -> &Setting {
        &self.units
    }

    /// The units of `F` where they are not [`ModalInterpreter::units`]: Sinumerik `G70` and
    /// `G71` switch the positions, and the control goes on reading `F` in its basic system.
    pub fn feed_units(&self) -> Option<&Setting> {
        self.feed_units
            .as_ref()
            .filter(|own| own.value != self.units.value)
    }

    /// The code in force that switched the units of the positions alone (Sinumerik `G70`, `G71`),
    /// and its line: `F` is read in the units the machine is set up in.
    pub fn positions_only(&self) -> Option<(&str, i64)> {
        self.feed_units.as_ref()?;
        self.group("units")
            .map(|value| (value.code.as_str(), value.line))
    }

    /// The diameter mode (`on`, `off`, `absolute-only`), or `None` on a profile without one.
    pub fn diameter(&self) -> Option<&Setting> {
        self.diameter.as_ref()
    }

    /// The tool of the last tool line, or `None`.
    pub fn tool(&self) -> Option<&Tool> {
        self.tool.as_ref()
    }

    /// The feed, the speed and the speed limit in force, as they were written.
    pub fn feed(&self) -> Option<&WordSeen> {
        self.feed.as_ref()
    }

    pub fn speed(&self) -> Option<&WordSeen> {
        self.speed.as_ref()
    }

    pub fn speed_limit(&self) -> Option<&WordSeen> {
        self.speed_limit.as_ref()
    }

    /// The modally active cycle's code, or `None`. A one-shot cycle (rule 2) is in the
    /// block's flags instead; a defined cycle is here while a modal call runs it.
    pub fn active_cycle(&self) -> Option<&str> {
        self.active_cycle_state().map(|cycle| cycle.code.as_str())
    }

    /// Whether the cycle in force is one that a call word repeats at every position (`MCALL`,
    /// `M89`). A motion code does not end it, as it ends the others (rule 2).
    pub fn cycle_is_called(&self) -> bool {
        self.active_cycle.is_none() && self.active_cycle_state().is_some()
    }

    /// The cycle a call runs: the one defined last, or `None` before one (rule 11). It may be one
    /// the database does not describe ([`ModalInterpreter::is_undescribed`]).
    pub fn defined_cycle(&self) -> Option<&Cycle> {
        self.defined_cycle.as_ref()
    }

    /// The cycle the block just applied defines, one without data included.
    pub fn block_definition(&self) -> Option<Definition> {
        let known = || self.block_defined.clone().map(Definition::Known);
        self.block_undescribed.clone().or_else(known)
    }

    /// The code that switched the modal call on (`M89`), or `None` (rule 11).
    pub fn modal_call(&self) -> Option<&str> {
        self.modal_call.as_ref().map(|call| call.code.as_str())
    }

    /// The innermost coordinate frame in force, or `None` (rule 13).
    pub fn frame(&self) -> Option<CodeAt> {
        self.frames.last().map(|frame| CodeAt {
            code: frame.code.clone(),
            line: frame.line,
        })
    }

    /// Every open frame, outermost first (rule 13).
    pub fn open_frames(&self) -> Vec<CodeAt> {
        self.frames
            .iter()
            .map(|frame| CodeAt {
                code: frame.code.clone(),
                line: frame.line,
            })
            .collect()
    }

    /// The code that switched tool centre point control on, or `None`.
    pub fn tcp(&self) -> Option<CodeAt> {
        self.tcp.as_ref().map(|tcp| CodeAt {
            code: tcp.code.clone(),
            line: tcp.line,
        })
    }

    /// The feed word of this block is a thread lead, not a feed rate.
    pub fn pitch_feed(&self) -> bool {
        self.block.pitch_feed
            || self
                .active_cycle
                .as_ref()
                .is_some_and(|cycle| cycle.pitch_feed)
    }

    /// The code that makes this block's feed word ambiguous, or `None`. A code of this block
    /// names itself; a modal cycle only while no code in this block already did.
    pub fn pitch_feed_ambiguous(&self) -> Option<&str> {
        nonempty(self.block_ambiguous.as_deref()).or(self.modal_ambiguous.as_deref())
    }

    /// This block's feed word is a time, not a feed (rule 6).
    pub fn block_f_not_feed(&self) -> bool {
        self.block.f_not_feed
    }

    /// The code that makes this block a dwell (`G4`), or `None` (rule 6).
    pub fn f_not_feed_code(&self) -> Option<&str> {
        self.block_dwell.as_deref()
    }

    /// The database entry for a written code, following aliases, or `None`.
    pub fn entry(&self, code: &str) -> Option<&'a Json> {
        if code.is_empty() {
            return None;
        }
        let codes = self.codes;
        self.entry_at(code).map(|place| &codes[place])
    }

    /// The code entry for a written code, following aliases, or `None`.
    pub fn code_entry(&self, code: &str) -> Option<CodeEntry<'a>> {
        if code.is_empty() {
            return None;
        }
        self.entry_at(code).map(|place| self.entries[place])
    }

    /// AD-19 rule 10: is such a word a `diameter`, a `radius` or unknown? The mode alone
    /// does not answer it: `absolute-only` is a diameter while the distance mode is absolute
    /// and a radius while it is incremental. With an `address`, a word the profile does not
    /// list under `addresses.diameter` is always a `radius`.
    pub fn diameter_reading(&self, address: Option<&str>) -> &'static str {
        if address.is_some_and(|address| !self.diameter_words.contains(&upper(address))) {
            return "radius";
        }
        let mode = match &self.diameter {
            Some(diameter) => diameter.value.as_str(),
            // A profile without the parameter: every coordinate is what it says it is.
            None => return "radius",
        };
        match (mode, self.distance.as_str()) {
            ("on", _) => "diameter",
            ("off", _) => "radius",
            (_, "absolute") => "diameter",
            (_, "incremental") => "radius",
            _ => UNKNOWN,
        }
    }
}

// ---------------------------------------------------------------------------
// Phase 1's tracker, on top of the interpreter
// ---------------------------------------------------------------------------

/// Which feed and speed modes are active, block by block (plan §7.10).
///
/// Feed a line's tokens to [`FeedModeTracker::update`] in program order and read the fields
/// afterwards. A run over a selection does not start at the top of the program: prime the
/// tracker with [`prime_tracker`] first. This is a wrapper: the rules live in
/// [`ModalInterpreter`], the field values are Phase 1's (see `_nc_modal.py` for each).
pub struct FeedModeTracker<'a> {
    interp: ModalInterpreter<'a>,
    line: i64,
    heads: HashSet<String>,
    own_words: bool,
    /// group -> canonical code -> the place of the entry, for the modes `mode_with` looks for.
    mode_groups: Vec<(String, Vec<(String, usize)>)>,
    fallback_feed_mode: Option<String>,
    fallback_css: bool,
    old_cycle: Option<String>,
    old_pitch: bool,
    old_ambiguous: Option<String>,
    block_tapping: Option<String>,
    block_data: Option<String>,

    /// `G94`, `G95`, `G93`, `G931`, or the feed word in force (`FU`, `FZ`).
    pub feed_mode: String,
    /// True between `G96` and `G97`: `S` is a surface speed, not rpm.
    pub css: bool,
    /// The cycle code that is active in this block, or `None`.
    pub active_cycle: Option<String>,
    /// True while the block's `F` word is a thread pitch.
    pub pitch_feed: bool,
    /// True while a code is in force that is a threading cycle somewhere else.
    pub pitch_feed_ambiguous: bool,
    /// The code that raised `pitch_feed_ambiguous`.
    pub ambiguous_code: Option<String>,
    /// True while the block is a dwell: its `F` word is a time.
    pub f_not_feed: bool,
    pub f_not_feed_code: Option<String>,
    /// True while the block taps a thread; `tapping_code` names the code.
    pub tapping: bool,
    pub tapping_code: Option<String>,
    /// The modal code outside the cycle and motion groups that makes the feed a lead.
    pub pitch_mode: Option<String>,
    /// The code of this block whose words are its arguments or its data.
    pub data_code: Option<String>,
    /// True while the line just applied stands in a data entry (Fanuc `G10 L52` … `G11`, the
    /// end line included); `data_code` names the code that opened it.
    pub in_data_entry: bool,
    /// The place in the code database and the token kind of every code the line just applied
    /// wrote, in written order.
    pub written: Vec<(usize, Kind)>,
}

impl<'a> FeedModeTracker<'a> {
    /// `codes` is the context's code database.
    pub fn new(codes: &'a [Json]) -> FeedModeTracker<'a> {
        FeedModeTracker::with_entries(Rc::new(CodeEntries::read(codes)))
    }

    /// [`FeedModeTracker::new`] with the code database already read (the run frame's).
    pub fn with_entries(entries: Rc<CodeEntries<'a>>) -> FeedModeTracker<'a> {
        let codes = entries.json();
        let interp = ModalInterpreter::with_entries(None, entries);
        let heads = interp
            .index
            .keys()
            .map(|key| head_of(key).to_string())
            .collect();
        let mut mode_groups: Vec<(String, Vec<(String, usize)>)> = Vec::new();
        for (place, read) in interp.entries.iter().enumerate() {
            let entry = &codes[place];
            if !read.modal {
                continue;
            }
            let (group, code) = match (entry.get("group").as_str(), entry.get("code").as_str()) {
                (Some(group), Some(code)) if group != "cycle" && group != "motion" => (group, code),
                _ => continue,
            };
            if !(read.pitch_feed || read.tapping) {
                continue;
            }
            let at = match mode_groups.iter().position(|(name, _)| name == group) {
                Some(at) => at,
                None => {
                    mode_groups.push((group.to_string(), Vec::new()));
                    mode_groups.len() - 1
                }
            };
            let modes = &mut mode_groups[at].1;
            match modes.iter_mut().find(|(known, _)| known == code) {
                Some(slot) => slot.1 = place,
                None => modes.push((code.to_string(), place)),
            }
        }
        let mut tracker = FeedModeTracker {
            own_words: !interp.owners.is_empty(),
            interp,
            line: 0,
            heads,
            mode_groups,
            fallback_feed_mode: None,
            fallback_css: false,
            old_cycle: None,
            old_pitch: false,
            old_ambiguous: None,
            block_tapping: None,
            block_data: None,
            feed_mode: "G94".to_string(),
            css: false,
            active_cycle: None,
            pitch_feed: false,
            pitch_feed_ambiguous: false,
            ambiguous_code: None,
            f_not_feed: false,
            f_not_feed_code: None,
            tapping: false,
            tapping_code: None,
            pitch_mode: None,
            data_code: None,
            in_data_entry: false,
            written: Vec::new(),
        };
        tracker.reset();
        tracker
    }

    /// Back to the state at the top of a program.
    pub fn reset(&mut self) {
        self.interp.reset();
        self.line = 0;
        self.fallback_feed_mode = None;
        self.fallback_css = false;
        self.clear_old_cycle();
        self.clear_block_flags();
        self.written.clear();
        self.in_data_entry = false;
        self.publish();
    }

    /// Reads the data entries the profile declares from here on: the words of their lines are
    /// data of the code that opened them, as the words of that code's own block are.
    pub fn watch_data_entry(&mut self, cp: &CompiledProfile) {
        self.interp.data_entry = DataEntry::of(cp);
    }

    fn clear_block_flags(&mut self) {
        self.block_tapping = None;
        self.block_data = None;
    }

    /// [`speed_limit_of`] over this tracker's database, without indexing it again.
    pub fn speed_limit_of(&self, tokens: &[Token]) -> Option<String> {
        speed_limit_with(&self.interp.entries, &self.interp.index, tokens)
    }

    /// Whether any code of the database owns words (`ownWords`); without one no word is
    /// ever owned.
    pub fn has_own_words(&self) -> bool {
        self.own_words
    }

    /// The interpreter the tracker runs.
    pub fn interpreter(&self) -> &ModalInterpreter<'a> {
        &self.interp
    }

    /// The database entry for a written code, following aliases, or `None`.
    pub fn entry(&self, code: &str) -> Option<&'a Json> {
        self.interp.entry(code)
    }

    /// The code entry for a written code, following aliases, or `None`.
    pub fn code_entry(&self, code: &str) -> Option<CodeEntry<'a>> {
        self.interp.code_entry(code)
    }

    /// The tracker's code database, read into code entries.
    pub fn entries(&self) -> &Rc<CodeEntries<'a>> {
        &self.interp.entries
    }

    /// The entries of the codes the line just applied wrote, with the kind of token.
    pub fn written_entries(&self) -> Vec<(&'a Json, Kind)> {
        let codes = self.interp.codes;
        self.written
            .iter()
            .map(|(place, kind)| (&codes[*place], *kind))
            .collect()
    }

    /// B1: the code the word at place `index` of the line just applied belongs to, when a
    /// code of its block names the word's address in `ownWords` and stands in front of it
    /// (Klartext `M128 F800`). `None` for any other word.
    pub fn own_word_of(&self, index: usize) -> Option<&str> {
        self.interp.owner_of(index)
    }

    /// The words of the line that are the angle of a spindle named by its number, by place,
    /// with the code that makes them one (`M19 S2=45`).
    pub fn angle_words(&self, tokens: &[Token]) -> Vec<(usize, String)> {
        self.interp.angle_words(tokens)
    }

    /// The entries of the codes a line writes, with the token kind. A word a code of the
    /// block owns is no code of its own.
    fn written_of(&self, tokens: &[Token]) -> Vec<(usize, Kind)> {
        let mut out = Vec::new();
        // The control reads the block as if the call of the macro stood in front of it.
        out.extend(
            self.interp
                .arguments_place(tokens)
                .map(|place| (place, Kind::Word)),
        );
        for (i, token) in tokens.iter().enumerate() {
            let place = match token.kind {
                Kind::Word => {
                    if self.own_words && self.interp.owned.contains_key(&i) {
                        continue;
                    }
                    let address = match nonempty(token.address.as_deref()) {
                        Some(address) => address,
                        None => continue,
                    };
                    if !self.heads.contains(&upper(address)) || is_assignment(token) {
                        continue;
                    }
                    let value = token.value_text.as_deref().unwrap_or("");
                    self.interp.entry_at(&format!("{}{}", address, value))
                }
                Kind::Call => match nonempty(token.address.as_deref()) {
                    Some(name) => self.interp.entry_at(name),
                    None => None,
                },
                Kind::Keyword => {
                    let code = keyword_code(tokens, i, &self.interp.index);
                    if code.is_empty() {
                        None
                    } else {
                        self.interp.entry_at(&code)
                    }
                }
                _ => continue,
            };
            if let Some(place) = place {
                out.push((place, token.kind));
            }
        }
        out
    }

    /// Applies one line's tokens. Call it for every line, in order. `continued` is true for
    /// a line that belongs to the block above it by a marker at its start: pass
    /// `continues_block(line, cp)` (Okuma `$` lines).
    pub fn update(&mut self, tokens: &[Token], continued: bool) {
        self.line += 1;
        if !(self.interp.continued || continued) {
            self.clear_block_flags();
        }
        self.interp.update(tokens, self.line, "", Some(continued));
        self.in_data_entry = self.interp.in_data_entry();
        // Rule 18: a data line writes no codes, whatever its letters are.
        let data_line = self.interp.place == Place::Data;
        self.written = if data_line {
            Vec::new()
        } else {
            self.written_of(tokens)
        };
        if self.in_data_entry && self.block_data.is_none() {
            let entry = self.interp.data_entry.as_ref();
            self.block_data = entry.map(|entry| entry.code().to_string());
        }
        for (place, _) in &self.written {
            let read = self.interp.entries[*place];
            let canonical = read.json.get("code").as_str().map(str::to_string);
            if read.tapping && self.block_tapping.is_none() {
                self.block_tapping = canonical.clone();
            }
            if read.words_are_data && self.block_data.is_none() {
                self.block_data = canonical;
            }
        }
        if !data_line {
            self.apply_fallbacks(tokens);
        }
        self.publish();
    }

    /// Phase 1's own rules, for the parts of a database that predate `sets`: codes the
    /// database does not have (`G95`, `G96`), and cycle entries written without a `sets`
    /// member.
    fn apply_fallbacks(&mut self, tokens: &[Token]) {
        for code in codes_in(tokens, &self.interp.index) {
            let key = lex::normalize_code(&code);
            match self.interp.index.get(&key) {
                Some(place) => {
                    let entry = self.interp.entries[*place];
                    self.apply_old_cycle_rules(entry, &key)
                }
                None => {
                    if FEED_MODE_CODES.contains(&key.as_str()) {
                        self.fallback_feed_mode = Some(key);
                    } else if key == CSS_ON || key == CSS_OFF {
                        self.fallback_css = key == CSS_ON;
                    }
                }
            }
        }
        for token in tokens {
            if token.kind != Kind::Word {
                continue;
            }
            let address = upper(token.address.as_deref().unwrap_or(""));
            if KLARTEXT_FEED_MODES.contains(&address.as_str())
                && !self.interp.feed_unit_words.contains_key(&address)
            {
                self.fallback_feed_mode = Some(address);
            } else if address == self.interp.feed_address
                && self
                    .fallback_feed_mode
                    .as_deref()
                    .is_some_and(|mode| KLARTEXT_FEED_MODES.contains(&mode))
            {
                self.fallback_feed_mode = Some("G94".to_string());
            }
        }
    }

    /// Phase 1's cycle inference, for an entry that carries no `sets` member.
    fn apply_old_cycle_rules(&mut self, read: CodeEntry, key: &str) {
        let entry = read.json;
        let group = entry.get("group").as_str();
        let (pitch, ambiguous) = (read.pitch_feed, read.pitch_feed_ambiguous);
        if !matches!(group, Some("cycle" | "motion")) {
            return;
        }
        if read.sets.is_some() {
            // The entry says what it does, so the interpreter owns the cycle state.
            self.clear_old_cycle();
            return;
        }
        let starts = if group == Some("cycle") {
            entry.get("params").truthy() || pitch || ambiguous
        } else {
            pitch || ambiguous
        };
        if starts {
            self.old_cycle = Some(key.to_string());
            self.old_pitch = pitch;
            self.old_ambiguous = ambiguous.then(|| key.to_string());
        } else {
            self.clear_old_cycle();
        }
    }

    fn clear_old_cycle(&mut self) {
        self.old_cycle = None;
        self.old_pitch = false;
        self.old_ambiguous = None;
    }

    /// The active modal code outside the cycle and motion groups whose entry has `flag`.
    fn mode_with(&self, flag: fn(&CodeEntry) -> bool) -> Option<String> {
        for (group, modes) in &self.mode_groups {
            let active = match self.interp.group(group) {
                Some(value) => &value.code,
                None => continue,
            };
            if let Some((_, place)) = modes.iter().find(|(code, _)| code == active) {
                let read = &self.interp.entries[*place];
                if flag(read) {
                    return read.json.get("code").as_str().map(str::to_string);
                }
            }
        }
        None
    }

    /// The interpreter's state, in Phase 1's attribute values.
    fn publish(&mut self) {
        let interp = &self.interp;
        let unit = interp.feed_unit();
        self.feed_mode = if let Some(word) = &interp.feed_unit_word {
            // A feed unit set by a word is named by that word (`FU`, `FZ`), as in P1.
            word.clone()
        } else if unit != UNKNOWN {
            mode_of_unit(unit).to_string()
        } else {
            self.fallback_feed_mode
                .clone()
                .unwrap_or_else(|| "G94".to_string())
        };

        self.css = match interp.speed_unit() {
            UNKNOWN => self.fallback_css,
            speed_unit => speed_unit == "surface",
        };

        // P1's `active_cycle` covers a one-shot cycle for the length of its own block, and a
        // definition (`CYCL DEF 207`) is what P1 read as a one-shot cycle of its own block.
        let defined = interp.block_defined.as_ref();
        self.active_cycle = nonempty(interp.active_cycle.as_ref().map(|c| c.code.as_str()))
            .or(nonempty(interp.block.cycle.as_deref()))
            .or(nonempty(defined.map(|cycle| cycle.code.as_str())))
            .or(self.old_cycle.as_deref())
            .map(str::to_string);
        self.pitch_mode = self.mode_with(|read| read.pitch_feed);
        self.pitch_feed = interp.pitch_feed()
            || defined.is_some_and(|cycle| cycle.pitch_feed)
            || (self.old_cycle.is_some() && self.old_pitch)
            || self.pitch_mode.is_some();
        // Tapping: the block's own code first, then the cycle in force, then a mode.
        let cycle_taps = nonempty(self.active_cycle.as_deref())
            .and_then(|code| interp.code_entry(code))
            .is_some_and(|read| read.tapping);
        self.tapping_code = nonempty(self.block_tapping.as_deref())
            .map(str::to_string)
            .or_else(|| {
                if cycle_taps {
                    self.active_cycle.clone()
                } else {
                    None
                }
            })
            .or_else(|| self.mode_with(|read| read.tapping));
        self.tapping = self.tapping_code.is_some();
        self.data_code = self.block_data.clone();
        self.ambiguous_code = interp
            .pitch_feed_ambiguous()
            .or(self.old_ambiguous.as_deref())
            .map(str::to_string);
        self.pitch_feed_ambiguous = self.ambiguous_code.is_some();
        self.f_not_feed = interp.block_f_not_feed();
        self.f_not_feed_code = interp.f_not_feed_code().map(str::to_string);
    }
}

/// Runs `lines` (the lines above a selection) through `tracker` and answers the state the
/// next line begins in, to pass to the first `tokenize_line` of the selection. Afterwards
/// `tracker` holds what is in force at the first selected block. `first` is the first line of
/// the selection: a selection that starts on a line continuing the block above it by a
/// leading marker (Okuma `$`) starts inside that block.
pub fn prime_tracker<S: AsRef<str>>(
    tracker: &mut FeedModeTracker,
    lines: &[S],
    cp: &CompiledProfile,
    first: Option<&str>,
) -> Option<LineState> {
    let mut state: Option<LineState> = None;
    for line in lines {
        let line = line.as_ref();
        let (tokens, next) = lex::tokenize_line(line, cp, state);
        state = Some(next);
        tracker.update(&tokens, lex::continues_block(line, cp));
    }
    // What a block says applies to that block and to no other. A block that is still open
    // (a `~` list that runs into the selection, or an Okuma block whose `$` line is the
    // first one selected) is left alone.
    let still_open = state.is_some_and(|state| state.continuation)
        || first.is_some_and(|first| lex::continues_block(first, cp));
    if !still_open {
        tracker.interp.clear_block();
        tracker.interp.continued = false;
        tracker.clear_block_flags();
        tracker.publish();
    }
    state
}

/// The program start `line` writes (`O2`, `%_N_SUB_SPF`), or `None` (M13, NC-4): one of the
/// profile's `program.start` patterns matches at the head of the line, outside every
/// comment. The answer is the matched text.
pub fn program_start_of(line: &str, cp: &CompiledProfile) -> Option<String> {
    let starts = &cp.patterns.program_start;
    if starts.is_empty() {
        return None;
    }
    let chars: Vec<char> = line.chars().collect();
    let mut masked: Option<Vec<char>> = None;
    for regex in starts {
        if regex.search(&chars).is_none_or(|found| found.start() != 0) {
            continue;
        }
        let masked = masked.get_or_insert_with(|| lex::mask_chars(&chars, cp).chars().collect());
        if let Some(found) = regex.search(masked) {
            let text: String = masked[found.start()..found.end()].iter().collect();
            if found.start() == 0 && !strip(&text).is_empty() {
                return Some(strip(&text).to_string());
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------
// What kind of machine the profile describes (plan §7.4)
// ---------------------------------------------------------------------------

/// `lathe` or `mill` (the default): the kind of machine the profile describes.
pub fn machine_type_of(profile: &Json) -> &'static str {
    if profile.get("machineType").as_str() == Some("lathe") {
        "lathe"
    } else {
        "mill"
    }
}

/// `[("U", "X"), ("W", "Z")]`: incremental address -> the axis it moves, in profile order.
pub fn incremental_axes(profile: &Json) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    if let Some(found) = profile.get("addresses").get("incremental").as_obj() {
        for (word, axis) in found.iter() {
            if let Some(axis) = axis.as_str() {
                let (word, axis) = (upper(word), upper(axis));
                match out.iter_mut().find(|(known, _)| *known == word) {
                    Some(slot) => slot.1 = axis,
                    None => out.push((word, axis)),
                }
            }
        }
    }
    out
}

/// `["X", "U"]`: the words written as a diameter while the diameter mode is on.
pub fn diameter_axes(profile: &Json) -> Vec<String> {
    profile
        .get("addresses")
        .get("diameter")
        .items()
        .iter()
        .filter_map(|word| word.as_str().map(upper))
        .collect()
}

// ---------------------------------------------------------------------------
// M10 review (NC-4, NC-10): where the rotary axes stand while nothing compensates them
// ---------------------------------------------------------------------------

/// ISO 841: the linear axes a rotary axis turns; one it does not name turns all three.
fn turns(rotary: &str) -> &'static [&'static str] {
    match rotary {
        "A" => &["Y", "Z"],
        "B" => &["X", "Z"],
        "C" => &["X", "Y"],
        _ => &["X", "Y", "Z"],
    }
}

/// What [`RotaryState`] knows about one rotary axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rotary {
    Unwritten,
    Zero,
    Turned,
    Unknown,
}

impl Rotary {
    pub fn as_str(self) -> &'static str {
        match self {
            Rotary::Unwritten => "unwritten",
            Rotary::Zero => "zero",
            Rotary::Turned => "turned",
            Rotary::Unknown => "unknown",
        }
    }
}

/// Whether each rotary axis of the profile stands at zero, turned, or nobody knows.
///
/// While tool centre point control is off and no frame is open, the linear words of a block
/// are positions in the workpiece only while every rotary axis that turns them stands at
/// zero. The answer is per linear axis ([`RotaryState::turning`]). See `_nc_modal.py` for the
/// reading of each kind of word.
#[derive(Clone, Debug)]
pub struct RotaryState {
    /// Every rotary axis of the profile (`addresses.axes` that are `addresses.angular`).
    pub rotary: BTreeSet<String>,
    /// Incremental twin -> the rotary axis it moves (`H` -> `C`).
    pub twins: BTreeMap<String, String>,
    pub lathe: bool,
    pub state: BTreeMap<String, Rotary>,
    /// The first line that writes each rotary axis, and where that line leaves it.
    pub first_written: BTreeMap<String, i64>,
    pub first_state: BTreeMap<String, Rotary>,
}

impl RotaryState {
    pub fn new(profile: &Json) -> RotaryState {
        let set = |key: &str| -> BTreeSet<String> {
            profile
                .get("addresses")
                .get(key)
                .items()
                .iter()
                .filter_map(|axis| axis.as_str().map(upper))
                .collect()
        };
        let rotary: BTreeSet<String> = set("axes").intersection(&set("angular")).cloned().collect();
        let twins = incremental_axes(profile)
            .into_iter()
            .filter(|(_, axis)| rotary.contains(axis))
            .collect();
        RotaryState {
            state: rotary
                .iter()
                .map(|axis| (axis.clone(), Rotary::Unwritten))
                .collect(),
            rotary,
            twins,
            lathe: machine_type_of(profile) == "lathe",
            first_written: BTreeMap::new(),
            first_state: BTreeMap::new(),
        }
    }

    /// The rotary axis a word moves (`C`, or its incremental twin `H`), else `None`.
    pub fn axis_of(&self, address: &str) -> Option<&str> {
        let word = upper(address);
        match self.rotary.get(&word) {
            Some(axis) => Some(axis.as_str()),
            None => self.twins.get(&word).map(String::as_str),
        }
    }

    /// The rotary axes that turn the linear axis `linear` (`Z` -> `{A, B}`).
    pub fn turning(&self, linear: &str) -> BTreeSet<String> {
        let axis = match linear {
            "U" => "X",
            "V" => "Y",
            "W" => "Z",
            other => other,
        };
        self.rotary
            .iter()
            .filter(|rotary| {
                turns(rotary).contains(&axis) && !(self.lathe && *rotary == "C" && axis == "X")
            })
            .cloned()
            .collect()
    }

    /// One block's rotary words: `(address, value, incremental)`. `value` is the exact value
    /// of a literal, or `None` for a variable or an expression; `incremental` is `None` while
    /// the distance mode is not known. `machine` is a machine-position block.
    pub fn update(
        &mut self,
        words: &[(&str, Option<&Decimal>, Option<bool>)],
        line: i64,
        machine: bool,
    ) {
        for (address, value, incremental) in words {
            let axis = match self.axis_of(address) {
                Some(axis) => axis.to_string(),
                None => continue,
            };
            let first = !self.first_written.contains_key(&axis);
            self.first_written.entry(axis.clone()).or_insert(line);
            self.set(&axis, *value, *incremental, machine);
            if first {
                self.first_state.insert(axis.clone(), self.state[&axis]);
            }
        }
    }

    /// The state one rotary word leaves its axis in.
    fn set(
        &mut self,
        axis: &str,
        value: Option<&Decimal>,
        incremental: Option<bool>,
        machine: bool,
    ) {
        let before = self.state.get(axis).copied().unwrap_or(Rotary::Unwritten);
        let zero = value.is_some_and(Decimal::is_zero);
        let after = if machine {
            // A machine position: its 0 is the machine's own zero; any other value is not
            // known in the program's frame.
            if zero {
                Rotary::Zero
            } else {
                Rotary::Unknown
            }
        } else if value.is_none() {
            Rotary::Unknown
        } else if incremental == Some(false) {
            if zero {
                Rotary::Zero
            } else {
                Rotary::Turned
            }
        } else if zero
            && incremental == Some(true)
            && matches!(before, Rotary::Zero | Rotary::Turned)
        {
            before
        } else if zero && incremental.is_none() && before == Rotary::Zero {
            Rotary::Zero
        } else {
            Rotary::Unknown
        };
        self.state.insert(axis.to_string(), after);
    }

    /// Of `axes` (still unwritten when a block ran), those the program writes later to
    /// anything but zero, sorted.
    pub fn known_later<'s>(&self, axes: impl IntoIterator<Item = &'s str>) -> Vec<String> {
        let found: BTreeSet<String> = axes
            .into_iter()
            .filter(|axis| {
                self.first_written.contains_key(*axis)
                    && self.first_state.get(*axis) != Some(&Rotary::Zero)
            })
            .map(str::to_string)
            .collect();
        found.into_iter().collect()
    }

    /// For the linear axis `linear`: the rotary axes that are turned or unknown in any of
    /// `states`, and those still unwritten in the last of them.
    pub fn blocking(
        &self,
        linear: &str,
        states: &[&BTreeMap<String, Rotary>],
    ) -> (BTreeSet<String>, BTreeSet<String>) {
        let mut turned = BTreeSet::new();
        let mut unwritten = BTreeSet::new();
        for axis in self.turning(linear) {
            if states
                .iter()
                .any(|state| matches!(state.get(&axis), Some(Rotary::Turned | Rotary::Unknown)))
            {
                turned.insert(axis.clone());
            }
            if states
                .last()
                .is_some_and(|state| state.get(&axis) == Some(&Rotary::Unwritten))
            {
                unwritten.insert(axis);
            }
        }
        (turned, unwritten)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    /// Everything of the interpreter but the database and the profile. Written without `..`, so
    /// that a new field has to be named here.
    fn whole(interp: &ModalInterpreter) -> String {
        let ModalInterpreter {
            cp: _,
            codes: _,
            entries: _,
            index: _,
            facts: _,
            profile: _,
            owners: _,
            owner_heads: _,
            feed_address,
            speed_address,
            main_spindle,
            feed_unit_words,
            speed_limit_words,
            read_addresses,
            diameter_words,
            axes,
            tool_from_before,
            tool_from_last,
            axis_aware,
            collapse_offsets,
            has_distance,
            has_bare_frames,
            has_zero_calls,
            has_zero_frames,
            zero_prefix,
            has_axis_frames,
            has_start_frames,
            has_rates_for,
            has_arguments_behind,
            macro_group,
            position_letters,
            has_empty_closes,
            has_block_feed,
            line_codes,
            names_spindle,
            surface_words,
            comp_groups,
            has_modal_next,
            has_definitions,
            has_g_definitions,
            groups,
            feed_unit_group,
            feed_unit_word,
            speed_unit,
            plane,
            distance,
            tool,
            last_tool,
            last_tool_unload,
            programs,
            feed,
            speed,
            speed_limit,
            active_cycle,
            group_back,
            feed_back,
            defined_cycle,
            modal_call,
            mcall,
            block_modal_next,
            modal_programs,
            macro_calls,
            machine_system,
            machine_spans,
            unknown_system,
            unknown_spans,
            block_system,
            system_waits,
            has_machine_values,
            orients,
            has_spindle_words,
            spindle_angle,
            has_level_returns,
            return_level,
            frames,
            position_written,
            tcp,
            axis_plane,
            calls_bare,
            call_args,
            block_values,
            block_words,
            block_subs,
            modal_ambiguous,
            owned,
            data_entry,
            place,
            continued,
            units,
            basic_units,
            feed_units,
            speed_spindle,
            speed_names,
            main_named,
            main_named_line,
            diameter,
            block,
            block_ambiguous,
            block_dwell,
            block_run,
            block_defined,
            block_undescribed,
            block_upper_limit,
            block_lower_limit,
            block_owner,
            block_arguments,
            block_macro,
            block_started,
        } = interp;
        let parts: Vec<&dyn std::fmt::Debug> = vec![
            feed_address,
            speed_address,
            main_spindle,
            feed_unit_words,
            speed_limit_words,
            read_addresses,
            diameter_words,
            axes,
            tool_from_before,
            tool_from_last,
            axis_aware,
            collapse_offsets,
            has_distance,
            has_bare_frames,
            has_zero_calls,
            has_zero_frames,
            zero_prefix,
            has_axis_frames,
            has_start_frames,
            has_rates_for,
            has_arguments_behind,
            macro_group,
            position_letters,
            has_empty_closes,
            has_block_feed,
            line_codes,
            names_spindle,
            surface_words,
            comp_groups,
            has_modal_next,
            has_definitions,
            has_g_definitions,
            groups,
            feed_unit_group,
            feed_unit_word,
            speed_unit,
            plane,
            distance,
            tool,
            last_tool,
            last_tool_unload,
            programs,
            feed,
            speed,
            speed_limit,
            active_cycle,
            group_back,
            feed_back,
            defined_cycle,
            modal_call,
            mcall,
            block_modal_next,
            modal_programs,
            macro_calls,
            machine_system,
            machine_spans,
            unknown_system,
            unknown_spans,
            block_system,
            system_waits,
            has_machine_values,
            orients,
            has_spindle_words,
            spindle_angle,
            has_level_returns,
            return_level,
            frames,
            position_written,
            tcp,
            axis_plane,
            calls_bare,
            call_args,
            block_values,
            block_words,
            block_subs,
            modal_ambiguous,
            owned,
            data_entry,
            place,
            continued,
            units,
            basic_units,
            feed_units,
            speed_spindle,
            speed_names,
            main_named,
            main_named_line,
            diameter,
            block,
            block_ambiguous,
            block_dwell,
            block_run,
            block_defined,
            block_undescribed,
            block_upper_limit,
            block_lower_limit,
            block_owner,
            block_arguments,
            block_macro,
            block_started,
        ];
        format!("{parts:?}")
    }

    fn fixtures() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../tests/fixtures")
    }

    fn json(path: &Path) -> Json {
        let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path:?}: {e}"));
        Json::parse(&text).unwrap_or_else(|e| panic!("{path:?}: {e}"))
    }

    /// The parts of `watch` that are open in the state.
    fn open_parts(interp: &ModalInterpreter, watch: &Watch) -> Vec<bool> {
        let parts = watch.parts.iter().map(|(code, hold)| {
            let mut frames = interp.frames.iter();
            let frame = frames.find(|frame| frame.code == *code);
            match hold {
                Hold::Group => interp.groups.iter().any(|(_, value)| value.code == *code),
                Hold::Frame => frame.is_some_and(|frame| frame.nonzero.is_empty()),
                Hold::Word(word) => frame.is_some_and(|frame| frame.nonzero.contains(word)),
            }
        });
        parts.collect()
    }

    /// Lines that open and end the frames and the modes, for what the programs lack.
    const LINES: [&str; 26] = [
        "G51.1 X0. Y0.",
        "G50.1 X0.",
        "G50.1",
        "G7.1 C20.",
        "G7.1 C0",
        "G107 C20.",
        "G68 X0 Y0 R30.",
        "G41 D1 G1 X10. F100",
        "G68.2 X0 Y0 Z0 I0 J30. K0",
        "G69",
        "G69.1",
        "G51 X0 Y0 P2.",
        "G50",
        "G12.1",
        "G13.1",
        "G54.1 P1",
        "G54",
        "G95",
        "G94 G40",
        "G66 P1 X1.",
        "G67",
        "M30",
        "G11 X10 P30",
        "G10",
        "COPY X10 Y10 P30 Q4",
        "COPYE X5",
    ];

    /// `touched` asks the state and leaves all of it as it is, and what it says of a line is what
    /// the line does: over the programs of the modal fixtures and the lines above, in every dialect.
    #[test]
    fn what_a_line_touches_is_read_without_a_change() {
        let mut asked = 0;
        for folder in std::fs::read_dir(fixtures().join("modal")).expect("the programs") {
            let folder = folder.expect("a folder").path();
            if !folder.is_dir() {
                continue;
            }
            let dialect = folder.file_name().and_then(|n| n.to_str()).expect("a name");
            let effective = format!("resolved/effective/{dialect}/defaults.json");
            let effective = json(&fixtures().join(effective));
            let cp = lex::compile_profile(effective.get("profile")).expect("a profile");
            let codes = effective.get("codes").as_str().expect("a code database");
            let codes = json(&fixtures().join(format!("resolved/codes/{codes}.json")));
            let codes = codes.get("codes").items();
            let mut programs: Vec<String> = vec![LINES.join("\n")];
            for file in std::fs::read_dir(&folder).expect("the programs of a dialect") {
                let file = file.expect("a file").path();
                if file.extension().is_none_or(|end| end != "json") {
                    let bytes = std::fs::read(&file).expect("a program");
                    programs.push(String::from_utf8_lossy(&bytes).into_owned());
                }
            }
            for program in programs {
                let mut interp = ModalInterpreter::new(Some(&cp), codes);
                let names = |key: &str| -> HashSet<&str> {
                    let names = codes.iter().filter_map(|entry| entry.get(key).as_str());
                    names.collect()
                };
                let fresh = whole(&interp);
                let watch = interp.watch(&names("group"), &names("code"));
                assert_eq!(whole(&interp), fresh, "{dialect}");
                let mut state = None;
                for (line, text) in (1..).zip(program.lines()) {
                    let (tokens, next) = lex::tokenize_line(text, &cp, state);
                    state = Some(next);
                    let chars: Vec<char> = text.chars().collect();
                    let masked = lex::mask_chars(&chars, &cp);
                    interp.update(&tokens, line, &masked, None);
                    let applied = whole(&interp);
                    // The line once more, on a state that is known in front of it.
                    let above = open_parts(&interp, &watch);
                    let touched = interp.touched(&watch).unwrap_or_default();
                    assert_eq!(whole(&interp), applied, "{dialect} {line}: {text}");
                    asked += usize::from(touched != Touched::default());
                    for place in interp.line_codes.clone() {
                        let code = interp.facts[place].canonical.clone().unwrap_or_default();
                        interp.apply_in_force(&code, line, place);
                    }
                    let behind = open_parts(&interp, &watch);
                    for (part, (code, hold)) in watch.parts.iter().enumerate() {
                        let opens = touched.opens.contains(&part);
                        let goes_on = above[part] && !touched.ends.contains(&part);
                        let mut held = watch.parts.iter().zip(&behind);
                        if *hold == Hold::Frame
                            && held.any(|((other, hold), open)| {
                                *open && other == code && matches!(hold, Hold::Word(_))
                            })
                        {
                            // Its words hold it open.
                            continue;
                        }
                        assert_eq!(
                            behind[part],
                            opens || goes_on,
                            "{dialect} {line}: {text}: {code} {hold:?}"
                        );
                    }
                }
            }
        }
        assert!(asked > 100, "{asked}");
    }
}
