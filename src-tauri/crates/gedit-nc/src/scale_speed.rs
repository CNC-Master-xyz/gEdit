//! Scale spindle speeds: multiplies the spindle speed of every block by a percentage.
//!
//! The port of `scale_speed.py`; see that file for the rules and for the reason behind each
//! of them. Everything is decided on the tokens of a block and on the profile's own code
//! database, and the only edits made are the value spans of spindle word tokens.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::block::{
    self, apply_edits, block_entries, call_arguments, trim, BlockFlags, BlockReader, NumberFormat,
};
use crate::code_entry::CodeEntries;
use crate::decimal::{Context, Decimal};
use crate::json::Json;
use crate::lex::{self, CompiledProfile, Kind, LineState, Token};
use crate::modal::{self, py_str, FeedModeTracker};
use crate::re::Regex;
use crate::run::{
    self, count_text, lower_first, thousands, Decimals, Finding, Findings, IsoBelow, Program,
};
use crate::script::{self, Outcome};
use crate::unread;
use crate::word_marks::{set_spindle_word, Angle};

/// The command's name in its errors.
const SCRIPT: &str = "Scale spindle speeds";

/// At most this many findings; the rest are counted in the message.
const MAX_FINDINGS: usize = 200;

fn upper(text: &str) -> String {
    text.to_uppercase()
}

fn strip(text: &str) -> &str {
    lex::py_strip(text)
}

fn all_digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

/// Two characters that are the same without case, the way `re.IGNORECASE` compares text.
fn same_letter(a: char, b: char) -> bool {
    a == b || a.to_lowercase().eq(b.to_lowercase()) || a.to_uppercase().eq(b.to_uppercase())
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// `\bspeed\b` without case: a cycle parameter whose label names it a speed.
fn names_a_speed(label: &str) -> bool {
    let chars: Vec<char> = label.chars().collect();
    let word: Vec<char> = "speed".chars().collect();
    if chars.len() < word.len() {
        return false;
    }
    (0..=chars.len() - word.len()).any(|at| {
        let end = at + word.len();
        chars[at..end]
            .iter()
            .zip(&word)
            .all(|(a, b)| same_letter(*a, *b))
            && (at == 0 || !is_word_char(chars[at - 1]))
            && (end == chars.len() || !is_word_char(chars[end]))
    })
}

/// `^\[\s*([^\]]*?)\s*\]$`: the spindle index of `S[3]=` or `LIMS[3]=`, without its blanks.
fn index_of(text: &str) -> Option<&str> {
    let inner = text.strip_prefix('[')?.strip_suffix(']')?;
    if inner.contains(']') {
        return None;
    }
    Some(strip(inner))
}

/// How far the written value may sit from the exact scaled one before the run says so.
fn rounding_notice() -> Decimal {
    Decimal::parse("0.05").expect("a decimal")
}

/// The run's parameters, turned into exact decimals and the profile's number format.
struct Params {
    percent_text: String,
    percent: Decimal,
    min_text: Option<String>,
    max_text: Option<String>,
    min_speed: Option<Decimal>,
    max_speed: Option<Decimal>,
    only_above: Option<Decimal>,
    only_below: Option<Decimal>,
    decimals: Decimals,
    numbers: NumberFormat,
    spindle_address: String,
    /// Words that are a spindle-speed clamp on their own (`LIMS=`).
    speed_limit_words: HashSet<String>,
    surface_speed: bool,
    speed_limits: bool,
    other_spindles: bool,
    /// Addresses whose value is an angle (`SF=`): never a speed.
    angular: HashSet<String>,
    /// The number of the machine's main spindle, or `None` where the profile names none.
    main_spindle: Option<String>,
    /// Words whose value is a cutting speed of their own ([`Params::use_codes`]).
    surface_words: HashSet<String>,
    /// `syntax.keepUnreadBlocks`: the axis letters, for [`unread::has_unread_text`];
    /// `None` on every dialect that does not set it.
    unread_axes: Option<HashSet<String>>,
}

fn decimal_of_param(text: &Option<String>) -> Result<Option<Decimal>, String> {
    match text {
        None => Ok(None),
        Some(text) => Decimal::parse(text)
            .map(Some)
            .ok_or_else(|| format!("{} is not a number.", text)),
    }
}

impl Params {
    fn new(values: &Json, profile: &Json) -> Result<Params, String> {
        let percent_text = run::decimal_param(values, "percent", "Percentage", Some("100"))?
            .unwrap_or_else(|| "100".to_string());
        let percent = decimal_of_param(&Some(percent_text.clone()))?.expect("a percentage");
        if percent.is_zero() || percent.is_negative() {
            return Err("Percentage must be greater than zero.".to_string());
        }

        let min_text = run::decimal_param(values, "minSpeed", "Smallest speed", None)?;
        let max_text = run::decimal_param(values, "maxSpeed", "Largest speed", None)?;
        let min_speed = decimal_of_param(&min_text)?;
        let max_speed = decimal_of_param(&max_text)?;
        if let (Some(low), Some(high)) = (&min_speed, &max_speed) {
            if low > high {
                return Err("The smallest speed is larger than the largest speed.".to_string());
            }
        }

        let above = run::decimal_param(values, "onlyAbove", "Only speeds above", None)?;
        let below = run::decimal_param(values, "onlyBelow", "Only speeds below", None)?;
        let only_above = decimal_of_param(&above)?;
        let only_below = decimal_of_param(&below)?;

        // A spindle speed is a whole number of revolutions unless the run says otherwise.
        let decimals = run::decimals_param(values.get("decimals"), Decimals::Count(0))?;
        let numbers = NumberFormat::new(profile, decimals);

        let addresses = profile.get("addresses");
        let words = |value: &Json| -> HashSet<String> {
            value
                .items()
                .iter()
                .filter_map(Json::as_str)
                .map(upper)
                .collect()
        };
        let surface_speed_choice = run::choice_param(values.get("surfaceSpeed"), "auto");
        let lathe = modal::machine_type_of(profile) == "lathe";
        Ok(Params {
            percent_text,
            percent,
            min_text,
            max_text,
            min_speed,
            max_speed,
            only_above,
            only_below,
            decimals,
            numbers,
            spindle_address: addresses
                .get("spindle")
                .as_str()
                .filter(|spindle| !spindle.is_empty())
                .unwrap_or("S")
                .to_string(),
            speed_limit_words: words(addresses.get("speedLimitWords")),
            surface_speed: if surface_speed_choice == "auto" {
                lathe
            } else {
                surface_speed_choice == "yes"
            },
            speed_limits: values.get("speedLimits").is_true(),
            other_spindles: values.get("otherSpindles").is_true(),
            angular: words(addresses.get("angular")),
            main_spindle: addresses
                .get("mainSpindle")
                .as_str()
                .map(strip)
                .filter(|main| !main.is_empty())
                .map(str::to_string),
            surface_words: HashSet::new(),
            unread_axes: unread::axes_of(profile),
        })
    }

    /// Reads the cutting-speed words off the code database: Sinumerik `SVC`.
    fn use_codes(&mut self, codes: &CodeEntries) {
        self.surface_words = codes
            .iter()
            .filter_map(|entry| {
                let code = entry.json.get("code").as_str()?;
                let named = !code.is_empty() && code.chars().all(char::is_alphabetic);
                (named && entry.sets.text("speedUnit") == Some("surface")).then(|| upper(code))
            })
            .collect();
    }

    /// True when `spindle` (as written: `1`, `01`) is the main spindle's number.
    fn is_main(&self, spindle: Option<&str>) -> bool {
        match (&self.main_spindle, spindle) {
            (Some(main), Some(spindle)) => modal::same_spindle(spindle, main),
            _ => false,
        }
    }
}

/// What the run did, for the summary line.
#[derive(Default)]
struct Counts {
    total: i64,
    changed: i64,
    same: i64,
    filtered: i64,
    clamped: i64,
    thread: i64,
    rounded: i64,
    whole: i64,
    whole_line: i64,
    zero: i64,
    nonpositive: i64,
    other: i64,
    other_addresses: Vec<String>,
    cycle: i64,
    dwell: i64,
    /// Words that are a position of the spindle and no speed (`sets.spindleWord`).
    angle: i64,
    tap: i64,
    tap_elsewhere: i64,
    /// Speeds in force where an ISO part starts below the selection.
    before_iso: i64,
    data: i64,
    /// Words of a block that holds text gEdit does not read (`syntax.keepUnreadBlocks`).
    unread: i64,
    skipped: HashMap<&'static str, i64>,
}

impl Counts {
    fn skip(&mut self, reason: &'static str) {
        *self.skipped.entry(reason).or_insert(0) += 1;
    }
}

/// An address written with `=` and without an index: `S3=2400`, `SB=2000`, `LIMS=3000`.
fn plain_assignment(token: &Token) -> bool {
    token.index.is_none() && block::assignment_word(token)
}

/// True for a word written with `:` (`syntax.colonWords`): Klartext `VC:120`.
fn colon_word(token: &Token) -> bool {
    let address = match token.address.as_deref() {
        Some(address) if token.kind == Kind::Word && !address.is_empty() => address,
        _ => return false,
    };
    match token.text.split_once(':') {
        Some((head, _)) => upper(strip(head)) == upper(address),
        None => false,
    }
}

/// The code of the first entry that passes `test`, or `None`.
fn code_with<'a>(entries: &[&'a Json], test: impl Fn(&Json) -> bool) -> Option<&'a str> {
    entries.iter().find_map(|entry| {
        let code = entry.get("code").as_str().filter(|code| !code.is_empty())?;
        test(entry).then_some(code)
    })
}

/// The entry of `entries` (the run's database) sets a constant surface speed.
fn sets_surface(entries: &CodeEntries, entry: &Json) -> bool {
    entries.of(entry).sets.text("speedUnit") == Some("surface")
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum WordKind {
    /// The plain spindle word.
    Speed,
    /// A word that names the main spindle by its number (`S1=`).
    Main,
    /// A clamp written as a word of its own (`LIMS=`).
    Limit,
    /// A word for another spindle.
    Other,
}

/// One word this command has to decide about, and what it is.
struct SpeedWord {
    kind: WordKind,
    /// The word as a finding names it.
    name: String,
    /// The place in the line of the token whose value span is edited.
    value: usize,
    /// The spindle the word names, when it names one (`3` for `S3=`, `B` for `SB=`).
    spindle: Option<String>,
    address: String,
    /// The word's name when its value is a cutting speed of its own (`SVC`).
    surface: Option<String>,
}

/// Every word of the block that is a spindle speed, a clamp or another spindle's speed.
fn speed_words(tokens: &[Token], params: &Params) -> Vec<SpeedWord> {
    let spindle = upper(&params.spindle_address);
    let mut out: Vec<SpeedWord> = Vec::new();
    let count = tokens.len();

    let after = |i: usize| -> usize {
        let mut j = i + 1;
        while j < count && tokens[j].kind == Kind::Whitespace {
            j += 1;
        }
        j
    };
    // The place of the number of `…[n]=value`, where token `i` is the `[n]` part.
    let indexed_value = |i: usize| -> Option<usize> {
        let j = after(i);
        if j >= count || tokens[j].kind != Kind::Operator || strip(&tokens[j].text) != "=" {
            return None;
        }
        let k = after(j);
        let number = tokens.get(k)?;
        let bare = number.address.as_deref().unwrap_or("").is_empty();
        (number.kind == Kind::Word && bare && number.value.is_some()).then_some(k)
    };
    let joined = |i: usize, k: usize| -> String {
        let text: String = tokens[i..=k].iter().map(|t| t.text.as_str()).collect();
        strip(&text).to_string()
    };
    let main_or_other = |index: Option<&str>| {
        if params.is_main(index) {
            WordKind::Main
        } else {
            WordKind::Other
        }
    };
    let word =
        |kind, name: &str, value, spindle: Option<&str>, address: String, surface: Option<&str>| {
            SpeedWord {
                kind,
                name: name.to_string(),
                value,
                spindle: spindle.map(str::to_string),
                address,
                surface: surface.map(str::to_string),
            }
        };

    let mut i = 0;
    while i < count {
        let token = &tokens[i];
        let text = strip(&token.text);
        let text_upper = upper(text);
        let address = upper(token.address.as_deref().unwrap_or(""));
        // `SVC[2]=80` and `LIMS[2]=1800` as the tokenizer reads them: the name, the index,
        // `=` and the number.
        let bracket_after = |i: usize| -> Option<(usize, usize)> {
            let j = after(i);
            if j < count && tokens[j].kind == Kind::Expression {
                index_of(strip(&tokens[j].text))?;
                return indexed_value(j).map(|k| (j, k));
            }
            None
        };
        if token.kind == Kind::Unknown && params.surface_words.contains(&text_upper) {
            if let Some((j, k)) = bracket_after(i) {
                let number = index_of(strip(&tokens[j].text));
                out.push(word(
                    main_or_other(number),
                    &joined(i, k),
                    k,
                    number,
                    format!("{}[]", text_upper),
                    Some(&text_upper),
                ));
                i = k + 1;
                continue;
            }
        }
        if token.kind == Kind::Word
            && params.surface_words.contains(&address)
            && (plain_assignment(token) || colon_word(token))
        {
            // `SVC=100`, Klartext `VC:120`: the tool's cutting speed on the master spindle.
            out.push(word(
                WordKind::Speed,
                text,
                i,
                None,
                address.clone(),
                Some(&address),
            ));
            i += 1;
            continue;
        }
        if token.kind == Kind::Unknown && params.speed_limit_words.contains(&text_upper) {
            if let Some((j, k)) = bracket_after(i) {
                let number = index_of(strip(&tokens[j].text));
                out.push(word(
                    WordKind::Limit,
                    &joined(i, k),
                    k,
                    number,
                    text_upper.clone(),
                    None,
                ));
                i = k + 1;
                continue;
            }
        }
        if token.kind != Kind::Word || address.is_empty() {
            i += 1;
            continue;
        }
        if let Some(index) = token.index.as_deref() {
            // `syntax.assignmentIndex` (M9): one word, `address` the name, `index` the
            // bracket text.
            if params.speed_limit_words.contains(&address) {
                out.push(word(WordKind::Limit, text, i, Some(index), address, None));
            } else if address == spindle {
                let kind = main_or_other(Some(index));
                out.push(word(
                    kind,
                    text,
                    i,
                    Some(index),
                    format!("{}[]", spindle),
                    None,
                ));
            } else if params.surface_words.contains(&address) {
                let kind = main_or_other(Some(index));
                let name = format!("{}[]", address);
                out.push(word(kind, text, i, Some(index), name, Some(&address)));
            }
            i += 1;
            continue;
        }
        if let Some((base, rest_of)) = address.split_once('[') {
            // The same indexed forms, as one word (`LIMS[2]=1800`, `S[2]=300`).
            let index = strip(rest_of.trim_end_matches(']'));
            if params.speed_limit_words.contains(base) {
                out.push(word(
                    WordKind::Limit,
                    text,
                    i,
                    Some(index),
                    base.to_string(),
                    None,
                ));
            } else if base == spindle {
                let kind = main_or_other(Some(index));
                out.push(word(
                    kind,
                    text,
                    i,
                    Some(index),
                    format!("{}[]", base),
                    None,
                ));
            }
            i += 1;
            continue;
        }
        if address == spindle {
            if let Some(index) = index_of(strip(token.value_text.as_deref().unwrap_or(""))) {
                // `S[2]=300`: the tokenizer reads `S[2]` as the S word with a bracket for a
                // value, then `=` and the number.
                if let Some(k) = indexed_value(i) {
                    out.push(word(
                        main_or_other(Some(index)),
                        &joined(i, k),
                        k,
                        Some(index),
                        format!("{}[]", spindle),
                        None,
                    ));
                    i = k + 1;
                    continue;
                }
            }
            out.push(word(WordKind::Speed, text, i, None, address, None));
            i += 1;
            continue;
        }
        if params.speed_limit_words.contains(&address) {
            out.push(word(WordKind::Limit, text, i, None, address, None));
            i += 1;
            continue;
        }
        let rest = address.strip_prefix(spindle.as_str()).unwrap_or("");
        if plain_assignment(token) && !params.angular.contains(&address) && !rest.is_empty() {
            let mut letters = rest.chars();
            let one_letter =
                matches!((letters.next(), letters.next()), (Some(c), None) if c.is_alphabetic());
            if all_digits(rest) && rest.bytes().all(|b| b == b'0') {
                // `S0=` addresses the master spindle, which is what the plain S does.
                out.push(word(WordKind::Speed, text, i, None, address.clone(), None));
            } else if params.is_main(Some(rest)) {
                // `S1=` where spindle 1 is the main spindle: its speed, whoever the master is.
                out.push(word(
                    WordKind::Main,
                    text,
                    i,
                    Some(rest),
                    address.clone(),
                    None,
                ));
            } else if all_digits(rest) || one_letter {
                out.push(word(
                    WordKind::Other,
                    text,
                    i,
                    Some(rest),
                    address.clone(),
                    None,
                ));
            }
        }
        i += 1;
    }
    out
}

/// `(spindle, as written)` when this block chooses the master spindle, else `None`.
fn spindle_choice(tokens: &[Token], tracker: &FeedModeTracker) -> Option<(Option<String>, String)> {
    for token in tokens {
        let name: &str = match token.kind {
            Kind::Call => match token.address.as_deref() {
                Some(address) if !address.is_empty() => address,
                _ => continue,
            },
            Kind::Unknown | Kind::Keyword if !token.text.is_empty() => strip(&token.text),
            _ => continue,
        };
        let entry = match tracker.entry(name) {
            Some(entry) => entry,
            None => continue,
        };
        if entry.get("group").as_str() != Some("spindle") || tracker.entries().of(entry).modal {
            continue;
        }
        let argument = if token.kind == Kind::Call {
            strip(token.value_text.as_deref().unwrap_or(""))
        } else {
            ""
        };
        return Some((
            (!argument.is_empty()).then(|| argument.to_string()),
            strip(&token.text).to_string(),
        ));
    }
    None
}

/// Whether `spindleWord` speaks of this word: the plain speed word of the main spindle.
fn may_be_angle(word: &SpeedWord) -> bool {
    matches!(word.kind, WordKind::Speed | WordKind::Main)
}

/// `(spindle, line, as written)` while the program has made another spindle the master.
type Master = (String, i64, String);

/// A word for another spindle: reported, and left unless the run scales other spindles.
fn report_other(
    word: &SpeedWord,
    master: Option<&Master>,
    line: i64,
    findings: &mut Findings,
    counts: &mut Counts,
    main: Option<&str>,
) {
    counts.other += 1;
    let label = if let Some(master) = master {
        format!("{} after {}", word.address, master.2)
    } else if let Some(base) = word.address.strip_suffix("[]") {
        format!("{}[n]=", base)
    } else {
        format!("{}=", word.address)
    };
    if !counts.other_addresses.contains(&label) {
        counts.other_addresses.push(label);
    }
    let advice = " Switch on \"Also scale other spindles\" to scale it with the others.";
    let message = match (master, main, word.spindle.as_deref()) {
        (Some(master), Some(main), _) => format!(
            "{} drives spindle {}, which {} on line {} made the master spindle; the main \
             spindle is spindle {}, so it is left as it is.",
            word.name, master.0, master.2, master.1, main
        ),
        (Some(master), None, _) => format!(
            "{} drives spindle {}, which {} on line {} made the master spindle; this run \
             cannot tell whether that is the machine's main spindle, so it is left as it is.",
            word.name, master.0, master.2, master.1
        ),
        (None, _, Some(spindle)) if all_digits(spindle) => format!(
            "{} is the speed of spindle {}, named by its number; this run scales only the \
             {}, so it is left as it is.",
            word.name,
            spindle,
            match main {
                Some(main) => format!("speed of the main spindle, spindle {}", main),
                None => "plain S word of the master spindle".to_string(),
            }
        ),
        (None, _, Some(_)) if word.address.ends_with("[]") => format!(
            "{} is the speed of the spindle its index names; this run scales only the plain \
             S word of the master spindle, so it is left as it is.",
            word.name
        ),
        _ => format!(
            "{} is the speed of a spindle with an address of its own, not the plain S word \
             of the master spindle, so it is left as it is.",
            word.name
        ),
    };
    findings.add(line, "info", format!("{}{}", message, advice));
}

/// Lists the speeds among the arguments of a cycle written as a call. Never scaled.
fn list_call_speeds(
    entry: &Json,
    token: &Token,
    line: i64,
    findings: &mut Findings,
    counts: &mut Counts,
) {
    let parameters = entry.get("params").items();
    if parameters.is_empty() {
        return;
    }
    let code = match entry.get("code") {
        Json::Null | Json::Bool(false) => token.address.clone().unwrap_or_default(),
        Json::Str(code) if code.is_empty() => token.address.clone().unwrap_or_default(),
        other => py_str(other),
    };
    let arguments = call_arguments(token.value_text.as_deref());
    for (position, (param, argument)) in parameters.iter().zip(&arguments).enumerate() {
        if param.as_obj().is_none() || argument.is_empty() {
            continue;
        }
        let label = match param.get("label").as_str() {
            Some(label) if names_a_speed(label) => label,
            _ => continue,
        };
        counts.cycle += 1;
        findings.add(
            line,
            "info",
            format!(
                "Argument {} of {} ({}, {}) is {} and is left unchanged: this run does not \
                 scale the arguments of a cycle.",
                position + 1,
                code,
                py_str(param.get("address")),
                lower_first(label),
                argument
            ),
        );
    }
}

/// `(line of the cycle call, its code)`: the first cycle call (from a selection on, where there is
/// one) that runs a cycle no line of this program defines, behind a call of another program. That
/// program may define a tap, and a speed changed here is the speed it runs at. `None` where cycles
/// are not defined apart from their call.
fn call_of_unseen_cycle(
    program: &Program,
    cp: &CompiledProfile,
    codes: &Rc<CodeEntries>,
) -> Option<(i64, String)> {
    if !codes
        .iter()
        .any(|entry| entry.sets.text("cycle") == Some("define"))
    {
        return None;
    }
    let calls: Vec<&Regex> = cp
        .patterns
        .outline
        .iter()
        .filter(|(kind, _)| kind.as_str() == Some("subprogram-call"))
        .map(|(_, regex)| regex)
        .collect();
    let all = &program.lines;
    let mut tracker = FeedModeTracker::with_entries(Rc::clone(codes));
    let mut called = false;
    let mut found: Option<(i64, String)> = None;
    // The one found stands above the selection: one in it or below it is the one to name.
    let mut above = false;
    let mut reader = BlockReader::new(cp, None);
    let mut walk = reader.blocks(all, 0);
    while let Some(mut block) = walk.next_block() {
        for line in block.iter_mut() {
            block::read_line(&mut tracker, line, true, true);
            for (entry, _) in &line.written {
                match codes.of(entry).sets.text("cycle") {
                    // One definition in the text is enough: the file is read, taps included.
                    Some("define") => return None,
                    Some("call" | "call-modal")
                        if called
                            && (found.is_none()
                                || (above && line.index >= program.input.start)) =>
                    {
                        above = line.index < program.input.start;
                        let number = program.number(line.index);
                        let code = entry.get("code").as_str().unwrap_or("").to_string();
                        found = Some((number, code));
                    }
                    _ => {}
                }
            }
            if !called {
                let text: Vec<char> = all[line.index].chars().collect();
                let masked: Vec<char> = lex::mask_chars(&text, cp).chars().collect();
                called = calls.iter().any(|call| call.search(&masked).is_some());
            }
        }
    }
    found
}

/// How a tap's speed was found: a word of the tapping block, or the speed in force.
#[derive(Clone, Copy, PartialEq, Eq)]
enum How {
    Block,
    InForce,
}

/// The place of a speed word: its line in [`Program::lines`] and the start of its value.
type Place = (usize, usize);

/// What the program does with its speeds.
#[derive(Default)]
struct Taps {
    /// A speed word a tap runs at -> `(code, line, how)`.
    marks: HashMap<Place, (String, i64, How)>,
    /// The lines (places in [`Program::lines`]) of the tapping blocks.
    blocks: HashSet<usize>,
    /// The speed in force where the reading ends at an ISO part ([`Program::iso`]).
    at_iso: Option<Place>,
}

/// One piece of a way the text could write a tapping code.
enum Piece {
    /// Text, compared without case.
    Text(Vec<char>),
    /// `\s*`
    Blanks,
    /// `\s+`
    Gap,
    /// `0*`
    Zeros,
}

fn piece_match(pieces: &[Piece], text: &[char], at: usize) -> bool {
    let piece = match pieces.first() {
        Some(piece) => piece,
        None => return true,
    };
    let rest = &pieces[1..];
    match piece {
        Piece::Text(wanted) => {
            at + wanted.len() <= text.len()
                && wanted
                    .iter()
                    .zip(&text[at..])
                    .all(|(a, b)| same_letter(*a, *b))
                && piece_match(rest, text, at + wanted.len())
        }
        Piece::Blanks | Piece::Gap | Piece::Zeros => {
            let fits = |c: char| match piece {
                Piece::Zeros => c == '0',
                _ => lex::py_isspace(c),
            };
            let least = usize::from(matches!(piece, Piece::Gap));
            let mut run = 0;
            while at + run < text.len() && fits(text[at + run]) {
                run += 1;
            }
            (least..=run)
                .rev()
                .any(|taken| piece_match(rest, text, at + taken))
        }
    }
}

/// Every way the text could write a tapping code (`tapping_spelling`): a superset on
/// purpose. Empty when the database has no tapping code.
fn tapping_spelling(codes: &CodeEntries) -> Vec<Vec<Piece>> {
    let mut parts: Vec<Vec<Piece>> = Vec::new();
    for read in codes.iter() {
        let entry = read.json;
        if entry.as_obj().is_none() || (!read.tapping && !read.tapping_elsewhere) {
            continue;
        }
        let mut spellings: Vec<&str> = Vec::new();
        spellings.extend(entry.get("code").as_str());
        spellings.extend(entry.get("aliases").items().iter().filter_map(Json::as_str));
        for code in spellings {
            if strip(code).is_empty() {
                continue;
            }
            let mut pieces: Vec<Piece> = Vec::new();
            for (place, word) in code
                .split(lex::py_isspace)
                .filter(|w| !w.is_empty())
                .enumerate()
            {
                if place > 0 {
                    pieces.push(Piece::Gap);
                }
                // `^([A-Za-z]*)(\d+(?:\.\d+)?)?$`
                let letters = word.bytes().take_while(u8::is_ascii_alphabetic).count();
                let number = &word[letters..];
                let numeric = match number.split_once('.') {
                    Some((whole, frac)) => all_digits(whole) && all_digits(frac),
                    None => all_digits(number),
                };
                if !number.is_empty() && !numeric {
                    pieces.push(Piece::Text(word.chars().collect()));
                    continue;
                }
                if letters > 0 {
                    pieces.push(Piece::Text(word[..letters].chars().collect()));
                }
                if !number.is_empty() {
                    pieces.push(Piece::Blanks);
                    pieces.push(Piece::Zeros);
                    pieces.push(Piece::Text(number.chars().collect()));
                }
            }
            parts.push(pieces);
        }
    }
    parts
}

fn spelled_in(parts: &[Vec<Piece>], text: &[char]) -> bool {
    (0..text.len()).any(|at| parts.iter().any(|pieces| piece_match(pieces, text, at)))
}

/// The addresses that move an axis: the profile's axes and its incremental words.
fn axis_letters(profile: &Json) -> HashSet<String> {
    let mut letters: HashSet<String> = profile
        .get("addresses")
        .get("axes")
        .items()
        .iter()
        .filter_map(Json::as_str)
        .map(upper)
        .collect();
    letters.extend(
        modal::incremental_axes(profile)
            .into_iter()
            .map(|(word, _)| word),
    );
    letters
}

/// Whether the line writes a word under an axis address (`X20.`, `Z=-5`, `W-2.`).
fn moves_axis(tokens: &[Token], axes: &HashSet<String>) -> bool {
    tokens.iter().any(|token| {
        token.kind == Kind::Word && axes.contains(&upper(token.address.as_deref().unwrap_or("")))
    })
}

/// Whether the line writes a position, with its value: a word of `addresses`, or a polar one
/// (`PR+10`, `PA+30`). The `Z` of `TOOL CALL 5 Z` is none.
fn writes_position(tokens: &[Token], addresses: &HashSet<String>) -> bool {
    tokens.iter().any(|token| {
        let address = upper(token.address.as_deref().unwrap_or(""));
        token.kind == Kind::Word
            && !token.value_text.as_deref().unwrap_or("").is_empty()
            && (addresses.contains(&address) || address == "PR" || address == "PA")
    })
}

/// Whether `code` is another definition under the keyword that defined `armed`
/// (`CYCL DEF 7` after `CYCL DEF 207`).
fn another_definition(code: &str, armed: &str) -> bool {
    // `re.sub(r"\s+\d+(?:\.\d+)?$", "", armed)`
    let chars: Vec<char> = armed.chars().collect();
    let digits_before = |mut end: usize| {
        while end > 0 && chars[end - 1].is_ascii_digit() {
            end -= 1;
        }
        end
    };
    let blanks_before = |mut end: usize| {
        while end > 0 && lex::py_isspace(chars[end - 1]) {
            end -= 1;
        }
        end
    };
    let last = digits_before(chars.len());
    if last == chars.len() {
        return false;
    }
    let mut cut = None;
    if last > 0 && chars[last - 1] == '.' {
        let whole = digits_before(last - 1);
        if whole < last - 1 && blanks_before(whole) < whole {
            cut = Some(blanks_before(whole));
        }
    }
    if cut.is_none() && blanks_before(last) < last {
        cut = Some(blanks_before(last));
    }
    let prefix: String = match cut {
        Some(cut) => chars[..cut].iter().collect(),
        None => return false,
    };
    if code.is_empty() {
        return false;
    }
    code == prefix || code.starts_with(&format!("{} ", prefix))
}

/// The speeds the taps of the program run at, and the tapping blocks. The whole program is read:
/// a tap below a selection runs at a speed in it.
fn tap_speeds(
    program: &Program,
    cp: &CompiledProfile,
    codes: &Rc<CodeEntries>,
    params: &Params,
) -> Taps {
    let mut taps = Taps::default();
    let all = &program.lines;
    // A tap is written with its code, so a program whose text names none cannot have one.
    let written = tapping_spelling(codes);
    let may_tap = !written.is_empty() && {
        let joined: Vec<char> = all.join("\n").chars().collect();
        spelled_in(&written, &joined)
    };
    if !may_tap && program.iso.is_none() {
        return taps;
    }
    let mut tracker = FeedModeTracker::with_entries(Rc::clone(codes));
    block::power_on_state(&mut tracker, cp);
    let calls: Vec<&Regex> = cp
        .patterns
        .outline
        .iter()
        .filter(|(kind, _)| kind.as_str() == Some("subprogram-call"))
        .map(|(_, regex)| regex)
        .collect();
    let axes = axis_letters(&cp.profile);
    let mut positions = axes.clone();
    if run::positions_unread(&cp.profile) {
        // Heidenhain DIN/ISO writes a polar position with these; whether they are one here is
        // not known, and a tap under `M89` runs at it.
        positions.extend(["R", "H"].map(str::to_string));
    }
    // The speed word written last, whichever spindle it names.
    let mut last: Option<Place> = None;
    // `(code, line)` of a tapping cycle a keyword (`CYCL DEF 207`) or a word that only defines
    // (`G207`) has defined, until another cycle is.
    let mut armed: Option<(String, i64)> = None;
    // Whether a modal call (`M89`) runs the armed cycle at every position that follows.
    let mut at_positions = false;
    // `(code, line)` while a modal call of a tapping call repeats.
    let mut repeat: Option<(String, i64)> = None;
    let mut angle: Angle = None;

    let mut reader = BlockReader::new(cp, None);
    let mut walk = reader.blocks(all, 0);
    while let Some(mut block) = walk.next_block() {
        // The speed word written last before this block: what it runs at without one.
        let before = last;
        let mut flags = BlockFlags::new(&tracker);
        let repeating = repeat.clone();
        let mut runs = false;
        // Whether the block writes a tapping code or moves an axis.
        let mut acts = false;
        let mut position = false;
        let at_position = at_positions;
        for line in block.iter_mut() {
            block::read_line(&mut tracker, line, true, true);
            flags.add(&tracker, line);
            let number = program.number(line.index);
            set_spindle_word(&mut angle, codes, line.entries.iter().copied(), number);
            for (entry, kind) in &line.written {
                let code = entry.get("code").as_str().unwrap_or("");
                let cycle = codes.of(entry).sets.text("cycle");
                if matches!(cycle, Some("start") | Some("define")) {
                    let defined = (*kind == Kind::Keyword || cycle == Some("define"))
                        && !codes.of(entry).modal
                        && codes.of(entry).tapping;
                    armed = defined.then(|| (code.to_string(), number));
                    at_positions = false;
                } else if entry.get("group").as_str() == Some("cycle") {
                    // Another definition under the keyword that defined the armed cycle is
                    // active on definition: it calls nothing.
                    if let Some((armed_code, _)) = &armed {
                        if *kind == Kind::Keyword && another_definition(code, armed_code) {
                            continue;
                        }
                    }
                    // A cycle word that calls nothing: `G62` sets a tolerance, `G420` measures.
                    if *kind == Kind::Word && cycle.is_none() {
                        continue;
                    }
                    runs = true;
                    match cycle {
                        Some("call-modal") => at_positions = true,
                        Some("call") => at_positions = false,
                        _ => {}
                    }
                }
            }
            let keywords = line.written.iter().any(|(entry, kind)| {
                *kind == Kind::Keyword
                    && codes.of(entry).sets.text("cycle") == Some("call-modal-next")
            });
            if keywords {
                // A new modal call replaces the one before it, whether it taps or not.
                repeat = line
                    .written
                    .iter()
                    .find(|(_, kind)| *kind == Kind::Call)
                    .filter(|(call, _)| codes.of(call).tapping)
                    .map(|(call, _)| {
                        let code = match call.get("code") {
                            Json::Null | Json::Bool(false) => String::new(),
                            other => py_str(other),
                        };
                        (code, number)
                    });
            }
            // What a called program or program part does is not followed: it may run the cycle.
            if armed.is_some() && !runs && !calls.is_empty() {
                let text: Vec<char> = all[line.index].chars().collect();
                let masked: Vec<char> = lex::mask_chars(&text, cp).chars().collect();
                runs = calls.iter().any(|call| call.search(&masked).is_some());
            }
            position = position || writes_position(&line.tokens, &positions);
            acts =
                acts || moves_axis(&line.tokens, &axes)
                    || line.written.iter().any(|(entry, _)| {
                        codes.of(entry).tapping || codes.of(entry).tapping_elsewhere
                    });
        }

        runs = runs || (at_position && at_positions && position && flags.data_code.is_none());

        let number = program.number(block[0].index);
        let mut code: Option<String> = if acts {
            flags.tapping_code.clone()
        } else {
            None
        };
        if code.is_none() && acts {
            if let Some(ambiguous_code) = &flags.ambiguous_code {
                // A code that is a tap on the other kind of machine (`tappingElsewhere`).
                if tracker
                    .entry(ambiguous_code)
                    .is_some_and(|entry| codes.of(entry).tapping_elsewhere)
                {
                    code = Some(ambiguous_code.clone());
                }
            }
        }
        if code.is_none() && runs {
            code = armed.as_ref().map(|(code, _)| code.clone());
        }
        if code.is_none() {
            code = repeating.map(|(code, _)| code);
        }

        // What is no speed: a clamp, a dwell's revolutions, a macro call's argument.
        let clamp = flags
            .written
            .iter()
            .any(|(entry, _)| codes.of(entry).sets.get("speedLimit").is_true());
        let mut words: Vec<Place> = Vec::new();
        if !(flags.f_not_feed || flags.data_code.is_some() || clamp) {
            for line in &block {
                words.extend(
                    speed_words(&line.tokens, params)
                        .iter()
                        .filter(|word| {
                            word.kind != WordKind::Limit
                                && flags.own_word_of(line.index, word.value).is_none()
                                && !(angle.is_some() && may_be_angle(word))
                        })
                        .map(|word| (line.index, line.tokens[word.value].start)),
                );
            }
        }
        if let Some(code) = code {
            taps.blocks.extend(block.iter().map(|line| line.index));
            for word in &words {
                taps.marks
                    .entry(*word)
                    .or_insert_with(|| (code.clone(), number, How::Block));
            }
            // A tapping block without a speed of its own runs at the last one.
            if let Some(before) = before.filter(|_| words.is_empty()) {
                taps.marks
                    .entry(before)
                    .or_insert_with(|| (code.clone(), number, How::InForce));
            }
        }
        if let Some(word) = words.last() {
            last = Some(*word);
        }
    }
    taps.at_iso = last.filter(|_| program.iso.is_some());
    taps
}

/// A tap's speed: left exactly as written, and said why on its line. `elsewhere` is a code
/// that taps on the other kind of machine (`tappingElsewhere`).
fn report_tap(
    word: &SpeedWord,
    mark: &(String, i64, How),
    line: i64,
    findings: &mut Findings,
    counts: &mut Counts,
    elsewhere: bool,
) {
    let (code, tap_line, how) = mark;
    let here = *how == How::Block || *tap_line == line;
    if elsewhere {
        counts.tap_elsewhere += 1;
        let place = if here {
            format!("{} stands in a {} block", word.name, code)
        } else {
            format!(
                "{} is the speed in force when the {} block on line {} runs",
                word.name, code, tap_line
            )
        };
        findings.add(
            line,
            "warning",
            format!(
                "{}, and {} is a tapping cycle on another kind of machine, where its feed follows \
                 from this speed and the pitch. Scale feed leaves the F of such a block for that \
                 reason, so the speed is left as written too and the two stay a pair. Check the \
                 block, and change the speed and the feed together by hand if it should run at \
                 another speed.",
                place, code
            ),
        );
        return;
    }
    counts.tap += 1;
    let place = if here {
        format!("{} is the speed of a tapping block ({})", word.name, code)
    } else {
        format!(
            "{} is the speed in force when the tapping block on line {} ({}) runs",
            word.name, tap_line, code
        )
    };
    findings.add(
        line,
        "warning",
        format!(
            "{}. A tap's feed follows from its speed and its pitch, so the speed is left as \
             written: scaled on its own it would break the tap. Change the speed and the feed \
             together by hand if the tap should run at another speed.",
            place
        ),
    );
}

/// What a finding needs to know about the block a word stands in.
struct BlockInfo {
    /// The code that makes this block cut a thread: the block's own before a modal one.
    pitch_code: Option<String>,
    /// The code that put the constant surface speed in force (`G96`, `G961`).
    css_code: String,
}

fn text_or_none(text: Option<&str>) -> &str {
    text.unwrap_or("None")
}

/// What one spindle word is scaled with.
struct Word<'w> {
    /// The clamp code of the block, empty for a clamp written as a word of its own.
    limit_code: Option<&'w str>,
    name: &'w str,
    spindle: Option<&'w str>,
    surface: Option<&'w str>,
    idle_tap: bool,
    lower: bool,
}

/// The edit this spindle word needs, or `None`, with a finding when it is left alone.
#[allow(clippy::too_many_arguments)]
fn scale_token(
    token: &Token,
    flags: &BlockFlags,
    params: &Params,
    line: i64,
    findings: &mut Findings,
    counts: &mut Counts,
    block: &BlockInfo,
    word: &Word,
    tokens: &[Token],
) -> Result<Option<(usize, usize, String)>, String> {
    let name = if word.name.is_empty() {
        strip(&token.text)
    } else {
        word.name
    };
    let limit_code = word.limit_code;

    let (literal, value_text) = match (&token.value, &token.value_text) {
        (Some(literal), Some(value_text)) => (literal, value_text),
        _ => {
            // M13 review (NC-5): a dash pasted for the minus sign is named as such.
            if let Some((written, why)) = script::unreadable_value(token, tokens) {
                counts.skip("unreadable");
                findings.add(
                    line,
                    "warning",
                    format!("{}: {}, so it is not scaled.", written, why),
                );
                return Ok(None);
            }
            counts.skip("value");
            findings.add(
                line,
                "warning",
                format!("{} is not a plain number, so it is not scaled.", name),
            );
            return Ok(None);
        }
    };

    if let Some(limit_code) = limit_code {
        if word.lower {
            // M9: the lowest speed the spindle may run at is no clamp.
            counts.skip("limit");
            let whose = match word.spindle.filter(|spindle| !spindle.is_empty()) {
                Some(spindle) => format!("the lowest speed spindle {} may run at", spindle),
                None => "the lowest speed the spindle may run at".to_string(),
            };
            findings.add(
                line,
                "info",
                format!(
                    "{} is {} ({}), a lower limit and not a clamp, so it is not scaled.",
                    name, whose, limit_code
                ),
            );
            return Ok(None);
        }
        if !params.speed_limits {
            counts.skip("limit");
            let whose = match word.spindle.filter(|spindle| !spindle.is_empty()) {
                Some(spindle) => format!("the speed limit of spindle {}", spindle),
                None => "a spindle speed limit".to_string(),
            };
            let code = if limit_code.is_empty() {
                String::new()
            } else {
                format!(" ({})", limit_code)
            };
            findings.add(
                line,
                "info",
                format!("{} is {}{}, so it is not scaled.", name, whose, code),
            );
            return Ok(None);
        }
    } else if !params.surface_speed {
        if let Some(surface) = word.surface {
            // `SVC=`: a cutting speed of its own, the same kind of number as the S under G96.
            counts.skip("css");
            findings.add(
                line,
                "info",
                format!(
                    "{} is the cutting speed of the tool ({}), so it is not scaled.",
                    name, surface
                ),
            );
            return Ok(None);
        }
        if flags.css {
            counts.skip("css");
            findings.add(
                line,
                "info",
                format!(
                    "{} is a surface speed ({}), so it is not scaled.",
                    name, block.css_code
                ),
            );
            return Ok(None);
        }
    }

    let ctx = Context::DEFAULT;
    let value = lex::decimal_of(literal);
    if let Some(only_above) = &params.only_above {
        if value <= *only_above {
            counts.filtered += 1;
            findings.add(
                line,
                "info",
                format!(
                    "{} is at or below the \"only speeds above\" value ({}), so it is left as it is.",
                    name,
                    trim(only_above)
                ),
            );
            return Ok(None);
        }
    }
    if let Some(only_below) = &params.only_below {
        if value >= *only_below {
            counts.filtered += 1;
            findings.add(
                line,
                "info",
                format!(
                    "{} is at or above the \"only speeds below\" value ({}), so it is left as it is.",
                    name,
                    trim(only_below)
                ),
            );
            return Ok(None);
        }
    }

    let scaled = lex::scale_decimal(&literal.raw, &params.percent_text)?;

    // The zero/negative guard comes before the limits: a limit bounds a scaled speed, it
    // must not invent one.
    if value.is_zero() || value.is_negative() {
        counts.nonpositive += 1;
        let what = if value.is_zero() {
            "a speed of zero, which is a spindle that does not turn"
        } else {
            "negative, which is not a spindle speed"
        };
        let limit = match (&params.min_speed, &params.min_text) {
            (Some(_), Some(min_text)) => format!(
                " The smallest speed ({}) is not applied to it either: a limit bounds a \
                 scaled speed, it does not invent one.",
                min_text
            ),
            _ => String::new(),
        };
        findings.add(
            line,
            "warning",
            format!(
                "{} is {}, so it is left exactly as written and the percentage is not \
                 applied.{}",
                name, what, limit
            ),
        );
        return Ok(None);
    }

    let (limited, limit_text, limit_label) = clamp(&scaled, params)?;
    let (new_text, whole) = params.numbers.write(&limited, token)?;

    // A spindle speed of zero is not a slow spindle, it is a spindle that does not turn.
    if block::exact_value_of_text(&new_text)?.is_zero() {
        counts.zero += 1;
        let (why, advice) = match &limit_text {
            Some(limit_text) => (format!("the {} is {}", limit_label, limit_text), ""),
            None => (
                format!(
                    "{} % of {} is {}, which written with {} is {}",
                    trim(&params.percent),
                    value_text,
                    trim(&block::exact_value_of_text(&limited)?),
                    params.numbers.result_precision(token),
                    new_text
                ),
                " Ask for more decimal places to scale it.",
            ),
        };
        findings.add(
            line,
            "warning",
            format!(
                "{} is not scaled: {}, and a speed of zero is a spindle that does not turn, \
                 not a slow one.{}",
                name, why, advice
            ),
        );
        return Ok(None);
    }

    if new_text == *value_text {
        counts.same += 1;
        // Rounding swallowed a real change: a row says so. A value the run did not change
        // at all is not reported.
        let exact = block::exact_value_of_text(&limited)?;
        if exact != value {
            findings.add(
                line,
                "info",
                format!(
                    "{} stays as it is: {} % of {} is {}, which written with {} is {}. \
                     Ask for more decimal places to scale it.",
                    name,
                    trim(&params.percent),
                    value_text,
                    trim(&exact),
                    params.numbers.result_precision(token),
                    new_text
                ),
            );
        }
        return Ok(None);
    }

    if let Some(limit_text) = &limit_text {
        counts.clamped += 1;
        findings.add(
            line,
            "info",
            format!(
                "{} would become {}; the {} ({}) was used instead.",
                name,
                params.numbers.write(&scaled, token)?.0,
                limit_label,
                limit_text
            ),
        );
    } else {
        // The value moved, but rounding moved it further than was asked for.
        let exact = block::exact_value_of_text(&limited)?;
        let written = block::exact_value_of_text(&new_text)?;
        if !exact.is_zero()
            && written.sub(&exact, ctx).abs() > rounding_notice().mul(&exact.abs(), ctx)
        {
            counts.rounded += 1;
            findings.add(
                line,
                "warning",
                format!(
                    "{} becomes {}, not {}: the result was rounded to {}. Ask for more \
                     decimal places if that is too coarse.",
                    name,
                    new_text,
                    trim(&exact),
                    params.numbers.result_precision(token)
                ),
            );
        }
    }
    if whole {
        counts.whole += 1;
        if counts.whole_line == 0 {
            counts.whole_line = line;
        }
    }

    if word.idle_tap {
        // A tapping code is in force but this block runs no tap: it is no thread block.
    } else if flags.pitch_feed {
        counts.thread += 1;
        findings.add(
            line,
            "warning",
            format!(
                "{} was scaled in a thread block ({}): the feed follows from the speed and the \
                 pitch, so check this block by hand.",
                name,
                text_or_none(block.pitch_code.as_deref())
            ),
        );
    } else if flags.pitch_feed_ambiguous {
        // The block's code is a threading cycle on another kind of machine, or in another
        // G-code system of this dialect.
        counts.thread += 1;
        findings.add(
            line,
            "warning",
            format!(
                "{} was scaled in a {} block: that code is a threading cycle on another kind \
                 of machine or in another G-code system, where this block cuts a thread at this \
                 speed and its F is the thread lead. Check the block by hand.",
                name,
                text_or_none(flags.ambiguous_code.as_deref())
            ),
        );
    }

    counts.changed += 1;
    let length = value_text.chars().count();
    Ok(Some((
        token.end.saturating_sub(length),
        token.end,
        new_text,
    )))
}

/// `scaled` inside the run's limits, plus the limit that was applied and its name.
fn clamp(scaled: &str, params: &Params) -> Result<(String, Option<String>, &'static str), String> {
    let value = Decimal::parse(scaled).ok_or_else(|| format!("not a number: {}", scaled))?;
    if let (Some(low), Some(text)) = (&params.min_speed, &params.min_text) {
        if value < *low {
            return Ok((text.clone(), Some(text.clone()), "smallest speed"));
        }
    }
    if let (Some(high), Some(text)) = (&params.max_speed, &params.max_text) {
        if value > *high {
            return Ok((text.clone(), Some(text.clone()), "largest speed"));
        }
    }
    Ok((scaled.to_string(), None, ""))
}

/// The speed in force where an ISO part starts below a selection: left as written, because a tap
/// of that part is no code of the Siemens language and may run at it.
fn report_before_iso(word: &SpeedWord, iso: &IsoBelow, line: i64, findings: &mut Findings) {
    let part = if iso.above {
        format!(
            "the blocks above {} in line {} start, which are written in the ISO dialect",
            iso.code, iso.line
        )
    } else {
        format!(
            "{} in line {} switches this program to the ISO dialect",
            iso.code, iso.line
        )
    };
    findings.add(
        line,
        "warning",
        format!(
            "{} is the speed in force where {}. gEdit reads speeds and taps in the Siemens \
             language only, and a tap down there would need the speed it was written for, so the \
             speed is left as written. Check that part, and change the speed by hand if no tap \
             runs at it.",
            word.name, part
        ),
    );
}

/// What a primed run starts with, or `None` when that is the top-of-program state.
fn inherited_text(
    tracker: &FeedModeTracker,
    css_code: &str,
    master: Option<&Master>,
) -> Option<String> {
    let mut parts: Vec<String> = Vec::new();
    if tracker.css {
        parts.push(format!("constant surface speed ({})", css_code));
    }
    if let Some(master) = master {
        parts.push(format!(
            "spindle {} as the master spindle ({})",
            master.0, master.2
        ));
    }
    match (
        &tracker.tapping_code,
        &tracker.active_cycle,
        &tracker.ambiguous_code,
    ) {
        (Some(code), _, _) if tracker.tapping => parts.push(format!("the tapping code {}", code)),
        (_, Some(cycle), _) if tracker.pitch_feed => {
            parts.push(format!("the thread-pitch cycle {}", cycle))
        }
        (_, _, Some(code)) if tracker.pitch_feed_ambiguous => parts.push(format!(
            "{}, which is a threading cycle on another kind of machine or in another \
             G-code system",
            code
        )),
        _ => {}
    }
    match parts.len() {
        0 => None,
        1 => parts.pop(),
        count => Some(format!(
            "{} and {}",
            parts[..count - 1].join(", "),
            parts[count - 1]
        )),
    }
}

/// The master spindle after a block that chooses one (`SETMS(3)`), or `None` for the one
/// the machine is set up with.
fn master_of(choice: (Option<String>, String), params: &Params, line: i64) -> Option<Master> {
    match choice {
        (Some(spindle), written) if !params.is_main(Some(&spindle)) => {
            Some((spindle, line, written))
        }
        _ => None,
    }
}

/// What is in force at the first line of a selection, for the note that says so. The walk itself
/// reads the lines above on its own.
fn inherited(
    program: &Program,
    cp: &CompiledProfile,
    codes: &Rc<CodeEntries>,
    params: &Params,
) -> Option<String> {
    let mut tracker = FeedModeTracker::with_entries(Rc::clone(codes));
    let power_on = block::power_on_state(&mut tracker, cp);
    let mut css_code = code_with(&power_on, |entry| sets_surface(codes, entry))
        .unwrap_or("G96")
        .to_string();
    let above = &program.lines[..program.input.start];
    let first = program.lines.get(program.input.start).copied();
    modal::prime_tracker(&mut tracker, above, cp, first);
    // Which code put the surface speed in force and which spindle is the master are read off
    // the lines once more.
    let mut master: Option<Master> = None;
    let mut state: Option<LineState> = None;
    for (index, line) in above.iter().enumerate() {
        let (tokens, next) = lex::tokenize_line(line, cp, state);
        state = Some(next);
        if let Some(code) = code_with(&block_entries(&tokens, &tracker), |entry| {
            sets_surface(codes, entry)
        }) {
            css_code = code.to_string();
        }
        if let Some(choice) = spindle_choice(&tokens, &tracker) {
            master = master_of(choice, params, program.number(index));
        }
    }
    inherited_text(&tracker, &css_code, master.as_ref())
}

/// Walks the program once and returns the new text of the input, the counts and the findings.
///
/// The lines around a selection are read like its own, so that a word of the selection is decided
/// as in a run over the whole program; they are not written, counted or listed. The one exception
/// is a thread block below that runs at a speed this run changed.
fn walk(
    program: &Program,
    cp: &CompiledProfile,
    codes: &Rc<CodeEntries>,
    params: &mut Params,
    fragment: bool,
) -> Result<(String, Counts, Findings), String> {
    params.use_codes(codes);
    let input = &program.input;
    let base_line = program.number(input.start);
    let primed = fragment && input.start > 0;
    let params: &Params = params;
    let mut tracker = FeedModeTracker::with_entries(Rc::clone(codes));
    // The code that put the constant surface speed in force, for the finding that names it.
    let mut css_code: String = code_with(&block::power_on_state(&mut tracker, cp), |entry| {
        sets_surface(codes, entry)
    })
    .unwrap_or("G96")
    .to_string();
    let mut findings = Findings::new(MAX_FINDINGS);
    let mut counts = Counts::default();
    // What the walk says about the lines around a selection: thrown away.
    let mut unlisted = Findings::new(MAX_FINDINGS);
    let mut uncounted = Counts::default();
    let mut out: Vec<String> = Vec::new();
    let mut master: Option<Master> = None;
    let mut angle: Angle = None;

    if codes.is_empty() {
        findings.add(
            base_line,
            "warning",
            "This run had no code database, so constant surface speed and thread blocks \
             could not be recognised: check their speeds by hand.",
        );
    }
    if primed {
        if let Some(inherited) = inherited(program, cp, codes, params) {
            findings.add(
                base_line,
                "info",
                format!(
                    "This run saw only the selection, from line {}, but the {} lines above it \
                     were read for the modal state: {} is in force here.",
                    base_line, input.start, inherited
                ),
            );
        }
    } else if fragment {
        findings.add(
            base_line,
            "warning",
            format!(
                "This run saw only the selection, from line {}, so G96 / G97 and any cycle \
                 set above it are unknown: a surface speed may have been read as rpm, and a \
                 thread cut with one of these speeds cannot be recognised here. Run the \
                 command on the whole program, or check these blocks by hand.",
                base_line
            ),
        );
    }

    // The speeds of a tap, and the lines that tap (owner decision of 2026-09-27).
    let taps = tap_speeds(program, cp, codes, params);

    // The last speed this run changed, which is the one a later thread block runs at.
    let mut last_speed: Option<(i64, String)> = None;
    // `(line, word)` while the speed in force is one this run changed.
    let mut in_force: Option<(i64, String)> = None;
    // True while a block that cuts a thread is in force. A tap is not among them.
    let mut thread_block = false;

    let mut reader = BlockReader::new(cp, None);
    let mut blocks = reader.blocks(&program.lines, 0);
    while let Some(mut block) = blocks.next_block() {
        // Below the selection only a thread block at a changed speed is left to find.
        if block[0].index >= input.end && last_speed.is_none() {
            break;
        }
        let mut flags = BlockFlags::new(&tracker);
        for line in block.iter_mut() {
            block::read_line(&mut tracker, line, true, true);
            flags.add(&tracker, line);
            if let Some(code) = code_with(&line.entries, |entry| sets_surface(codes, entry)) {
                css_code = code.to_string();
            }
            set_spindle_word(
                &mut angle,
                codes,
                line.entries.iter().copied(),
                program.number(line.index),
            );
        }
        let number = program.number(block[0].index);
        let pitch_code = code_with(&flags.entries, |entry| codes.of(entry).pitch_feed)
            .map(str::to_string)
            .or_else(|| flags.active_cycle.clone().filter(|code| !code.is_empty()))
            .or_else(|| flags.pitch_mode.clone());
        let block_info = BlockInfo {
            pitch_code,
            css_code: css_code.clone(),
        };
        // Which code makes this block's `S` a clamp is the database's answer.
        let all_tokens = block::block_tokens(&block);
        let limit_code = tracker.speed_limit_of(&all_tokens);
        // M9: which side of the speed range the limit bounds; a lower one is no clamp.
        let lower = limit_code.as_deref().is_some_and(|code| {
            tracker
                .entry(code)
                .is_some_and(|entry| modal::speed_limit_bound_of(entry) == Some("lower"))
        });

        // A thread block that starts while a changed speed is in force: the warning has to
        // point here. A block under a tapping code that runs no tap cuts no thread either.
        let tap_block = block.iter().any(|line| taps.blocks.contains(&line.index));
        let idle_tap = flags.tapping && !tap_block;
        let thread_now =
            (flags.pitch_feed || flags.pitch_feed_ambiguous) && !tap_block && !idle_tap;
        if thread_now && !thread_block {
            if let Some((scaled_line, scaled_word)) = &last_speed {
                counts.thread += 1;
                if flags.pitch_feed {
                    findings.add(
                        number,
                        "warning",
                        format!(
                            "This thread block ({}) runs at {}, which was scaled on line {}: the \
                             feed follows from the speed and the pitch, so check this block by \
                             hand.",
                            text_or_none(block_info.pitch_code.as_deref()),
                            scaled_word,
                            scaled_line
                        ),
                    );
                } else {
                    findings.add(
                        number,
                        "warning",
                        format!(
                            "This block runs at {}, which was scaled on line {}, and its code ({}) \
                             is a threading cycle on another kind of machine or in another \
                             G-code system: if \
                             this is a lathe program the thread is cut at the changed speed, so \
                             check the block by hand.",
                            scaled_word,
                            scaled_line,
                            text_or_none(flags.ambiguous_code.as_deref())
                        ),
                    );
                }
            }
        }
        thread_block = thread_now;

        for line in &block {
            let tokens = &line.tokens;
            let number = program.number(line.index);
            let selected = input.contains(&line.index);
            let (findings, counts) = if selected {
                (&mut findings, &mut counts)
            } else {
                (&mut unlisted, &mut uncounted)
            };
            let mut edits: Vec<(usize, usize, String)> = Vec::new();
            let unread_text = params
                .unread_axes
                .as_ref()
                .is_some_and(|axes| unread::has_unread_text(tokens, axes));
            for word in speed_words(tokens, params) {
                // A dialect that is read in part: an `S` in text gEdit does not read, in a formula
                // or behind the code of a cycle may be a piece of a name. It is left and said; a
                // lone `S` with no value is a letter of that text and nothing to say.
                if params.unread_axes.is_some() {
                    let reason = if unread_text {
                        Some("gEdit does not read every word of this block, so it may be part of a name")
                    } else if unread::is_behind_operator(tokens, word.value) {
                        Some("it stands in a formula")
                    } else if code_with(&line.entries, |entry| {
                        codes.of(entry).sets.text("cycle") == Some("define")
                    })
                    .is_some()
                    {
                        Some(
                            "it stands in the definition of a cycle, so it may be part of the name",
                        )
                    } else {
                        None
                    };
                    if let Some(reason) = reason {
                        let value = &tokens[word.value];
                        if value.value_text.as_deref().unwrap_or("").is_empty() {
                            continue;
                        }
                        counts.unread += 1;
                        findings.add(
                            number,
                            "warning",
                            format!("{} is left as written: {}.", word.name, reason),
                        );
                        continue;
                    }
                }
                // A word a code of the block owns (`ownWords`, `M19 S90`) is that code's
                // value, not a speed: it is left as written and said.
                if let Some(owner) = flags.own_word_of(line.index, word.value) {
                    findings.add(
                        number,
                        "info",
                        format!(
                            "{} is a value of {}, not a spindle speed, so it is left as written.",
                            word.name, owner
                        ),
                    );
                    continue;
                }
                // From `G297` to `G296` the word is a position of the spindle, no speed.
                if let Some((code, since)) = angle.as_ref().filter(|_| may_be_angle(&word)) {
                    counts.angle += 1;
                    findings.add(
                        number,
                        "info",
                        format!(
                            "{} is a spindle position and not a speed, because {} (line {}) is \
                             in force, so it is left as written.",
                            word.name, code, since
                        ),
                    );
                    continue;
                }
                // A plain S while another spindle is the master drives that spindle; a word
                // that names the main spindle drives the main spindle whoever the master is.
                let elsewhere = word.kind == WordKind::Other
                    || (word.kind == WordKind::Speed && master.is_some());
                let spindle: Option<String> = match word.kind {
                    WordKind::Speed => master.as_ref().map(|master| master.0.clone()),
                    WordKind::Main => None,
                    _ => word.spindle.clone(),
                };
                let value = &tokens[word.value];
                if flags.f_not_feed && word.kind != WordKind::Limit {
                    // A dwell block: an S counts spindle revolutions. It is a time.
                    counts.dwell += 1;
                    continue;
                }
                if word.kind != WordKind::Limit {
                    if let Some(data_code) = &flags.data_code {
                        // `wordsAreData`: an argument of the call or a value the block
                        // writes somewhere, not a speed of this program.
                        counts.data += 1;
                        findings.add(
                            number,
                            "info",
                            format!(
                                "{} is an argument or a data value of {}, not a spindle speed of this \
                                 program, so it is left as written.",
                                word.name, data_code
                            ),
                        );
                        continue;
                    }
                }
                if !selected {
                    // Nothing is changed here. A speed written here is the one in force from
                    // here on, and it is not one that this run changed.
                    let limit = word.kind == WordKind::Limit || limit_code.is_some();
                    if !limit {
                        last_speed = None;
                        if !elsewhere || params.other_spindles {
                            in_force = None;
                        }
                    }
                    continue;
                }
                if word.kind == WordKind::Limit {
                    // A clamp word is a limit wherever it stands; it names itself.
                    counts.total += 1;
                    let scaling = Word {
                        limit_code: Some(""),
                        name: &word.name,
                        spindle: word.spindle.as_deref(),
                        surface: None,
                        idle_tap: false,
                        lower: false,
                    };
                    edits.extend(scale_token(
                        value,
                        &flags,
                        params,
                        number,
                        findings,
                        counts,
                        &block_info,
                        &scaling,
                        tokens,
                    )?);
                    continue;
                }
                if elsewhere && limit_code.is_some() {
                    // In a limit block every speed word is a limit, another spindle's too.
                    counts.total += 1;
                    let scaling = Word {
                        limit_code: limit_code.as_deref(),
                        name: &word.name,
                        spindle: spindle.as_deref(),
                        surface: None,
                        idle_tap: false,
                        lower,
                    };
                    edits.extend(scale_token(
                        value,
                        &flags,
                        params,
                        number,
                        findings,
                        counts,
                        &block_info,
                        &scaling,
                        tokens,
                    )?);
                    continue;
                }
                if elsewhere && !params.other_spindles {
                    report_other(
                        &word,
                        master.as_ref().filter(|_| word.kind == WordKind::Speed),
                        number,
                        findings,
                        counts,
                        params.main_spindle.as_deref(),
                    );
                    // Another spindle has a speed of its own now: which speed a thread cut
                    // next runs at is no longer the S this run changed.
                    last_speed = None;
                    continue;
                }
                let place = (line.index, value.start);
                if let Some(tap) = taps.marks.get(&place).filter(|_| limit_code.is_none()) {
                    // The speed of a tap: left exactly as written.
                    counts.total += 1;
                    let elsewhere = tracker.entry(&tap.0).is_some_and(|entry| {
                        codes.of(entry).tapping_elsewhere && !codes.of(entry).tapping
                    });
                    report_tap(&word, tap, number, findings, counts, elsewhere);
                    last_speed = None;
                    in_force = None;
                    continue;
                }
                if let Some(iso) = program
                    .iso
                    .as_ref()
                    .filter(|_| limit_code.is_none() && taps.at_iso == Some(place))
                {
                    counts.total += 1;
                    counts.before_iso += 1;
                    report_before_iso(&word, iso, number, findings);
                    last_speed = None;
                    in_force = None;
                    continue;
                }
                counts.total += 1;
                let own = matches!(word.kind, WordKind::Speed | WordKind::Main);
                let scaling = Word {
                    limit_code: limit_code.as_deref().filter(|_| own),
                    name: &word.name,
                    spindle: spindle.as_deref().filter(|_| limit_code.is_some()),
                    surface: word.surface.as_deref(),
                    idle_tap,
                    lower: lower && own,
                };
                let edit = scale_token(
                    value,
                    &flags,
                    params,
                    number,
                    findings,
                    counts,
                    &block_info,
                    &scaling,
                    tokens,
                )?;
                let changed = edit.is_some();
                edits.extend(edit);
                if limit_code.is_none() {
                    if changed {
                        last_speed = Some((number, word.name.clone()));
                    }
                    in_force = changed.then(|| (number, word.name.clone()));
                }
            }

            // A block that chooses the master spindle stands alone, so it changes the words
            // of the blocks after it.
            if let Some(choice) = spindle_choice(tokens, &tracker) {
                master = master_of(choice, params, number);
            }

            // A cycle written as a call: its speeds are arguments, listed and never scaled.
            for token in tokens {
                let address = match token.address.as_deref() {
                    Some(address) if token.kind == Kind::Call && !address.is_empty() => address,
                    _ => continue,
                };
                if let Some(entry) = tracker.entry(address) {
                    list_call_speeds(entry, token, number, findings, counts);
                }
            }

            if !selected {
                continue;
            }
            out.push(if edits.is_empty() {
                line.text.to_string()
            } else {
                apply_edits(line.text, &edits)
            });
        }
    }

    if counts.changed > 0 {
        if let Some((line, code)) = call_of_unseen_cycle(program, cp, codes) {
            findings.add(
                line,
                "warning",
                format!(
                    "{} calls a cycle that this program does not define, so a program called \
                     above may define it, and this run does not read that program. If it is a \
                     tapping cycle, its feed was written for the old speed: check it by hand.",
                    code
                ),
            );
        }
    }

    if counts.whole > 0 {
        let decimals = match params.decimals {
            Decimals::Count(count) => count,
            Decimals::Keep => 0,
        };
        findings.add(
            counts.whole_line,
            "info",
            format!(
                "{} without a decimal point: rounded whole rather than to {} decimals, \
                 because in this dialect the point changes the value.",
                count_text(counts.whole, "spindle speed", None),
                decimals
            ),
        );
    }

    if program.below_missing && (primed || !fragment) {
        if let Some((line, word)) = &in_force {
            // The app sends the lines below; a context without them says so here.
            let last = program.lines.last();
            let trailing = input.len() > 1 && last.is_some_and(|line| line.is_empty());
            findings.add(
                *line,
                "info",
                format!(
                    "{} was scaled and is still the speed in force at the end of the selection \
                     (line {}). The lines below the selection were not read: if a tapping or \
                     threading block further down runs at this speed, its feed was written for the \
                     old one. Run the command on the whole program, or check those blocks by hand.",
                    word,
                    base_line + input.len() as i64 - if trailing { 2 } else { 1 }
                ),
            );
        }
    }

    Ok((out.join("\n"), counts, findings))
}

/// The one-line message the status bar shows.
fn summary(counts: &Counts, findings: &Findings, params: &Params) -> String {
    let percent = trim(&params.percent);
    let base = if counts.total == 0 {
        "No spindle speeds found".to_string()
    } else if counts.changed == 0 {
        "No spindle speed was changed".to_string()
    } else if counts.changed == counts.total {
        format!(
            "Scaled {} to {} %",
            count_text(counts.changed, "spindle speed", None),
            percent
        )
    } else {
        format!(
            "Scaled {} of {} spindle speeds to {} %",
            thousands(counts.changed),
            thousands(counts.total),
            percent
        )
    };

    let mut parts: Vec<String> = Vec::new();
    for (reason, text) in [
        ("unreadable", "left because the value cannot be read"),
        ("value", "left as a variable or an expression"),
        ("limit", "left as a speed limit"),
        ("css", "left as a surface speed"),
    ] {
        let count = counts.skipped.get(reason).copied().unwrap_or(0);
        if count > 0 {
            parts.push(format!("{} {}", thousands(count), text));
        }
    }
    let mut plain = |count: i64, text: &str| {
        if count > 0 {
            parts.push(format!("{} {}", thousands(count), text));
        }
    };
    plain(counts.angle, "left as a spindle position");
    plain(counts.zero, "not scaled (would become zero)");
    plain(counts.nonpositive, "left as written (zero or negative)");
    plain(counts.filtered, "left by the value filter");
    plain(counts.same, "already written that way");
    plain(counts.clamped, "clamped to a limit");
    plain(
        counts.rounded,
        "rounded to the decimals the result is written with",
    );
    plain(counts.whole, "kept whole");
    if counts.tap > 0 {
        parts.push(format!(
            "{} left as written",
            count_text(counts.tap, "tapping speed", None)
        ));
    }
    if counts.tap_elsewhere > 0 {
        parts.push(format!(
            "{} left as written",
            count_text(
                counts.tap_elsewhere,
                "speed of a possible tap",
                Some("speeds of a possible tap")
            )
        ));
    }
    if counts.before_iso > 0 {
        parts.push(format!(
            "{} left as written because of the ISO part below",
            count_text(counts.before_iso, "speed", None)
        ));
    }
    if counts.thread > 0 {
        parts.push(format!(
            "{} to check by hand",
            count_text(counts.thread, "thread block", None)
        ));
    }
    if counts.other > 0 {
        parts.push(format!(
            "{} left as written ({})",
            count_text(
                counts.other,
                "word for another spindle",
                Some("words for other spindles")
            ),
            counts.other_addresses.join(", ")
        ));
    }
    if counts.cycle > 0 {
        parts.push(format!(
            "{} left unchanged",
            count_text(counts.cycle, "cycle speed", None)
        ));
    }
    if counts.dwell > 0 {
        parts.push(format!(
            "{} left as written",
            count_text(
                counts.dwell,
                "dwell in spindle revolutions",
                Some("dwells in spindle revolutions")
            )
        ));
    }
    if counts.data > 0 {
        parts.push(format!(
            "{} left as written",
            count_text(
                counts.data,
                "argument or data word",
                Some("arguments and data words")
            )
        ));
    }

    if counts.unread > 0 {
        parts.push(format!(
            "{} left as written because gEdit does not read the whole block",
            count_text(counts.unread, "word", None)
        ));
    }

    let mut message = base;
    if !parts.is_empty() {
        message.push_str("; ");
        message.push_str(&parts.join(", "));
    }
    message.push('.');
    if let Some(left_out) = findings.left_out("notes") {
        message.push(' ');
        message.push_str(&left_out);
    }
    message
}

/// Runs the command over `lines` (the input, split at `\n`) with the script context
/// `context`, and answers what `scale_speed.py` writes.
pub fn run(context: &Json, lines: &[String]) -> Outcome {
    let mut setup = match run::prepare(SCRIPT, context, lines, |values, profile, _| {
        Params::new(values, profile)
    }) {
        Ok(setup) => setup,
        Err(outcome) => return outcome,
    };
    let scope = &setup.scope;
    let below = run::following_lines(context);
    let program = run::whole_program(context, scope, lines, below.as_deref());
    match walk(
        &program,
        &setup.cp,
        &setup.codes,
        &mut setup.params,
        scope.fragment,
    ) {
        Ok((text, counts, findings)) => {
            let listed: Vec<Json> = findings
                .in_line_order()
                .iter()
                .map(Finding::to_json)
                .collect();
            Outcome::ok(&script::envelope(
                &text,
                Some(&summary(&counts, &findings, &setup.params)),
                Some(&listed),
            ))
        }
        Err(error) => Outcome::refused(&format!("{}: {}", SCRIPT, error)),
    }
}
