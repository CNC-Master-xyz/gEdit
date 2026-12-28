//! Scale feed rates: multiplies the feed of every block by a percentage and hands the program
//! back with a summary and one finding per value it refused to touch.
//!
//! The port of `scale_feed.py`; see that file for the rules and for the reason behind each of
//! them. A feed that is not a feed rate (a thread pitch, a dwell, an argument) is never
//! scaled, and which word is which comes from the tokens and the code database.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;

use crate::block::{
    self, apply_edits, assignment_word, block_entries, call_arguments, exact_value_of_text,
    power_on_state, trim, BlockFlags, BlockReader, NumberFormat,
};
use crate::code_entry::{params_of, CodeEntries};
use crate::decimal::{Context, Decimal};
use crate::in_force::InForce;
use crate::json::{py_repr, Json};
use crate::lex::{self, CompiledProfile, Kind, LineState, Token};
use crate::machine;
use crate::modal::{self, py_str, FeedModeTracker};
use crate::outside::{self, Named};
use crate::run::{
    self, choice_param, count_text, decimal_param, decimals_param, lower_first, or_list, thousands,
    Decimals, Finding, Findings, IsoBelow, Program,
};
use crate::script::{self, Outcome};
use crate::tap_words::{self, starts_like_a_name, Feeds, How, Mark, Source, FEED_UNIT_ADDRESSES};
use crate::thread_words;
use crate::unread;
use crate::word_marks::{stored_feed, stored_feed_max};

/// The command's name in its errors.
const SCRIPT: &str = "Scale feed rates";

/// At most this many findings; the rest are counted in the message.
const MAX_FINDINGS: usize = 200;

/// The feed mode a plain `F` is written in; `FeedModeTracker` starts here.
const PER_MINUTE: &str = "G94";

/// Klartext writes a feed per revolution and a feed per tooth with their own address.
const PER_REVOLUTION_ADDRESSES: [&str; 2] = FEED_UNIT_ADDRESSES;

/// The modes whose text carries the code in force.
const CODE_IN_TEXT: [&str; 4] = ["G93", "G94", "G95", "G931"];

/// The modes each option covers.
const PER_REVOLUTION_MODES: [&str; 3] = ["G95", "FU", "FZ"];
const INVERSE_TIME_MODES: [&str; 1] = ["G93"];

/// The feed marker of the code database (T210): a feed rate whose unit is the one in force.
const FEED_MARKER: &str = "feed";

/// The declared units of a word under an address of its own that leave it a feed.
const FEED_UNITS: [&str; 4] = [FEED_MARKER, "feedPerMin", "feedPerRev", "feedPerTooth"];

/// The declared units of a cycle parameter that is a feed rate. A feed per revolution is not
/// among them: the database declares the thread **lead** so.
const PARAM_FEED_UNITS: [&str; 3] = [FEED_MARKER, "feedPerMin", "feedPerTooth"];

/// The second feed-like address of the ISO dialects. It is never the F word.
const SECOND_FEED_ADDRESS: &str = "E";

/// What each mode is called in a finding.
fn mode_text_of(mode: &str) -> Option<&'static str> {
    Some(match mode {
        "G95" => "a feed per revolution",
        "G93" => "an inverse-time feed",
        "G931" => "a travel time, not a feed rate",
        "FU" => "a feed per revolution",
        "FZ" => "a feed per tooth",
        _ => return None,
    })
}

/// What a finding calls a feed of a number class.
fn class_text(class: &str) -> Option<&'static str> {
    Some(match class {
        "feedPerMin" => "a feed per minute",
        "feedPerRev" => "a feed per revolution",
        "feedPerTooth" => "a feed per tooth",
        "inverseTime" => "an inverse-time feed",
        _ => return None,
    })
}

/// The limits' unit, as a finding names it.
fn limit_text(class: &str) -> &'static str {
    if class == "feedPerMin" {
        "per minute"
    } else {
        "per revolution"
    }
}

/// A `FeedModeTracker.feed_mode` as the §7.1 feed unit the number rules think in.
fn unit_of_mode(mode: &str) -> &'static str {
    match mode {
        "G93" => "inverse-time",
        "G94" => "per-minute",
        "G95" => "per-rev",
        "G931" => "travel-time",
        _ => "unknown",
    }
}

fn upper(text: &str) -> String {
    text.to_uppercase()
}

fn strip(text: &str) -> &str {
    lex::py_strip(text)
}

/// `str(param.get("address") or "").upper()`.
fn address_upper(param: &Json) -> String {
    let address = param.get("address");
    if address.truthy() {
        upper(&py_str(address))
    } else {
        String::new()
    }
}

fn nonempty(text: &Option<String>) -> Option<&str> {
    text.as_deref().filter(|text| !text.is_empty())
}

const CTX: Context = Context::DEFAULT;

/// `Decimal(text)` for a text `decimal_param` let through; the error is what Python's
/// `InvalidOperation` says.
fn decimal(text: &str) -> Result<Decimal, String> {
    Decimal::parse(text).ok_or_else(|| "[<class 'decimal.ConversionSyntax'>]".to_string())
}

/// The run's parameters, turned into exact decimals and the profile's number format.
struct Params {
    percent_text: String,
    percent: Decimal,
    min_text: Option<String>,
    max_text: Option<String>,
    min_feed: Option<Decimal>,
    max_feed: Option<Decimal>,
    only_above: Option<Decimal>,
    only_below: Option<Decimal>,
    decimals: Decimals,
    numbers: NumberFormat,
    feed_address: String,
    /// `addresses.storedFeedMax`: a feed written as a whole number from 1 to this, without a
    /// point, picks a feed stored on the machine (Okuma `F1` to `F9`); 0 where there is no
    /// such thing.
    stored_feed_max: i64,
    per_revolution: bool,
    inverse_time: bool,
    limit_class: &'static str,
    /// True while a limit or a filter is set.
    has_limits: bool,
    /// True while "only feeds above" or "only feeds below" is set.
    has_filter: bool,
}

impl Params {
    fn new(values: &Json, profile: &Json) -> Result<Params, String> {
        let percent_text =
            decimal_param(values, "percent", "Percentage", Some("100"))?.unwrap_or_default();
        let percent = decimal(&percent_text)?;
        if percent <= Decimal::zero() {
            return Err("Percentage must be greater than zero.".to_string());
        }

        let min_text = decimal_param(values, "minFeed", "Smallest feed", None)?;
        let max_text = decimal_param(values, "maxFeed", "Largest feed", None)?;
        let min_feed = min_text.as_deref().map(decimal).transpose()?;
        let max_feed = max_text.as_deref().map(decimal).transpose()?;
        if let (Some(min), Some(max)) = (&min_feed, &max_feed) {
            if min > max {
                return Err("The smallest feed is larger than the largest feed.".to_string());
            }
        }

        let above = decimal_param(values, "onlyAbove", "Only feeds above", None)?;
        let below = decimal_param(values, "onlyBelow", "Only feeds below", None)?;
        let only_above = above.as_deref().map(decimal).transpose()?;
        let only_below = below.as_deref().map(decimal).transpose()?;

        let decimals = decimals_param(values.get("decimals"), Decimals::Keep)?;
        let numbers = NumberFormat::new(profile, decimals);

        let feed_address = profile
            .get("addresses")
            .get("feed")
            .as_str()
            .filter(|feed| !feed.is_empty())
            .unwrap_or("F")
            .to_string();

        // "Automatically" follows the profile's `machineType`: yes on a lathe, no on a mill.
        let choice = choice_param(values.get("perRevolution"), "auto");
        let lathe = modal::machine_type_of(profile) == "lathe";
        let per_revolution = if choice == "auto" {
            lathe
        } else {
            choice == "yes"
        };

        // M9: the unit the four limit values are in.
        let unit = match values.get("limitUnit").as_str() {
            Some("per-minute") => "per-minute",
            Some("per-rev") => "per-rev",
            _ if lathe => "per-rev",
            _ => "per-minute",
        };
        let limit_class = if unit == "per-minute" {
            "feedPerMin"
        } else {
            "feedPerRev"
        };

        let has_filter = only_above.is_some() || only_below.is_some();
        Ok(Params {
            has_limits: min_feed.is_some() || max_feed.is_some() || has_filter,
            has_filter,
            percent_text,
            percent,
            min_text,
            max_text,
            min_feed,
            max_feed,
            only_above,
            only_below,
            decimals,
            numbers,
            feed_address,
            stored_feed_max: stored_feed_max(profile),
            per_revolution,
            inverse_time: values.get("inverseTime").is_true(),
            limit_class,
        })
    }

    /// The filter the run set, as a finding names it: `"only feeds below" value (0.3)`.
    fn filter_text(&self) -> String {
        match (&self.only_above, &self.only_below) {
            (Some(above), Some(below)) => format!(
                "\"only feeds above\" and \"only feeds below\" values ({} and {})",
                trim(above),
                trim(below)
            ),
            (Some(above), None) => format!("\"only feeds above\" value ({})", trim(above)),
            (None, Some(below)) => format!("\"only feeds below\" value ({})", trim(below)),
            (None, None) => "\"only feeds below\" value (None)".to_string(),
        }
    }

    /// `is` for one filter, `are` for both.
    fn filter_verb(&self) -> &'static str {
        if self.only_above.is_some() && self.only_below.is_some() {
            "are"
        } else {
            "is"
        }
    }

    /// True when this run scales feeds written in `mode`.
    fn scales(&self, mode: &str) -> bool {
        if mode == PER_MINUTE {
            return true;
        }
        if PER_REVOLUTION_MODES.contains(&mode) {
            return self.per_revolution;
        }
        if INVERSE_TIME_MODES.contains(&mode) {
            return self.inverse_time;
        }
        // A mode this build does not know is left alone.
        false
    }
}

type Resolved = (Option<String>, Vec<machine::Reading>);

/// How this run reads the program: the dialect's feed units and the machine's numbers.
#[derive(Clone)]
struct Reading<'p> {
    profile: &'p Json,
    /// Klartext `{'FU': 'per-rev'}`; empty on a dialect whose feed unit is a code.
    words: HashMap<String, String>,
    /// Feed unit -> the code that switches to it, for a finding that names it.
    by_unit: HashMap<String, String>,
    effective: Json,
    chosen: bool,
    /// mm or inch, for a feed word: [`Reading::basic_units`], until `sets.units` in the program
    /// moves it.
    units: String,
    /// mm or inch at power-on.
    basic_units: String,
    /// The code in force that leaves a feed in [`Reading::basic_units`], and its line.
    positions_only: Option<(String, i64)>,
    /// The first feed compared with a limit in units that are assumed.
    assumed_feed: Option<run::AssumedFeed>,
    cache: HashMap<(String, bool, String, String), Resolved>,
    /// The code whose `sets.feedUnit` is in force, and that unit.
    feed_code: Option<String>,
    feed_code_unit: Option<String>,
    /// The run frame's code entries.
    entries: Rc<CodeEntries<'p>>,
}

impl<'p> Reading<'p> {
    fn new(context: &Json, profile: &'p Json, codes: &Rc<CodeEntries<'p>>) -> Reading<'p> {
        let effective = machine::machine_params(context);
        let units = match effective.get("params").get("units").as_str() {
            Some(units) if units == "mm" || units == "inch" => units.to_string(),
            _ => "mm".to_string(),
        };
        Reading {
            profile,
            words: feed_unit_words(profile),
            by_unit: codes_by_unit(codes),
            entries: Rc::clone(codes),
            chosen: !effective.get("id").is_null(),
            effective,
            basic_units: units.clone(),
            units,
            positions_only: None,
            assumed_feed: None,
            cache: HashMap::new(),
            feed_code: None,
            feed_code_unit: None,
        }
    }

    /// What the summary says about the machine this run read the program with.
    fn note(&self) -> String {
        match self.effective.get("name") {
            name @ Json::Str(text) if self.chosen && !text.is_empty() => {
                format!("Machine {}.", py_repr(name))
            }
            _ => "No machine: profile defaults assumed.".to_string(),
        }
    }

    /// Applies this block's `sets.units` (Fanuc `G20` / `G21`), AD-19 rule 1. Sinumerik `G70` and
    /// `G71` switch the positions alone and a feed is read in the basic system
    /// ([`crate::modal::ModalInterpreter::feed_units`]).
    fn sets_units(&mut self, entries: &[&Json], line: i64) {
        for entry in entries {
            let sets = &self.entries.of(entry).sets;
            if let Some(units @ ("mm" | "inch")) = sets.text("units") {
                let positions = sets.text("unitsFor") == Some("positions");
                let code = entry.get("code").as_str().unwrap_or("");
                self.positions_only = positions.then(|| (code.to_string(), line));
                self.units = if positions {
                    self.basic_units.clone()
                } else {
                    units.to_string()
                };
            }
        }
    }

    /// Remembers the first feed a limit is compared with in units that are assumed.
    fn note_assumed(&mut self, feed: &str, number_class: Option<&str>) {
        if self.chosen || self.assumed_feed.is_some() {
            return;
        }
        if let Some((code, code_line)) = &self.positions_only {
            self.assumed_feed = Some(run::AssumedFeed {
                code: code.clone(),
                code_line: *code_line,
                feed: feed.to_string(),
                units: self.units.clone(),
                per_rev: number_class == Some("feedPerRev"),
            });
        }
    }

    /// Remembers the code of this block that switches the feed unit, if it has one.
    fn sets_feed_code(&mut self, entries: &[&Json]) {
        for entry in entries {
            let unit = self.entries.of(entry).sets.text("feedUnit");
            let code = entry.get("code").as_str().filter(|code| !code.is_empty());
            if let (Some(unit), Some(code)) = (unit, code) {
                self.feed_code = Some(code.to_string());
                self.feed_code_unit = Some(unit.to_string());
            }
        }
    }

    /// The §7.1 feed unit a `FeedModeTracker` mode name stands for.
    fn unit_of(&self, mode: &str) -> &str {
        match self.words.get(mode) {
            Some(unit) => unit,
            None => unit_of_mode(mode),
        }
    }

    /// What a finding calls the feed mode a value is written in. The ISO modes name the code
    /// that is in force, which the database decides.
    fn mode_text(&self, mode: &str) -> String {
        let text = match mode_text_of(mode) {
            Some(text) => text,
            None => return format!("in the feed mode {}", mode),
        };
        if !CODE_IN_TEXT.contains(&mode) {
            return text.to_string();
        }
        let unit = self.unit_of(mode);
        if let Some(code) = &self.feed_code {
            if self.feed_code_unit.as_deref() == Some(unit) {
                return format!("{} ({})", text, code);
            }
        }
        format!(
            "{} ({})",
            text,
            self.by_unit.get(unit).map_or(mode, String::as_str)
        )
    }

    /// The §7.15 number class of this feed word in this block, or `None`.
    fn number_class(
        &self,
        token: &Token,
        flags: &BlockFlags,
        entries: &[&Json],
        in_force: &[&Json],
        block_tokens: &[Token],
    ) -> Option<String> {
        machine::number_class_of(
            token.address.as_deref().unwrap_or(""),
            self.profile,
            self.unit_of(feed_mode_of(token, flags)),
            entries,
            flags.pitch_feed,
            in_force,
            modal::block_cycle_of(entries, block_tokens),
        )
    }

    /// Whether `plain` and `pointed`, one number without and with a decimal point, are the
    /// same feed on the machine this run reads the program with. False where that cannot
    /// be told.
    fn same_with_point(&self, plain: &str, pointed: &str, number_class: Option<&str>) -> bool {
        let value = |text: &str| {
            lex::parse_number(text).and_then(|literal| {
                machine::value_of(&literal, number_class, &self.effective, &self.units)
            })
        };
        value(plain).is_some_and(|found| value(pointed) == Some(found))
    }

    /// `(value, readings)` for this word: what it is worth, or what has to be asked.
    fn resolve(&mut self, token: &Token, number_class: Option<&str>) -> Resolved {
        let (literal, class) = match (&token.value, number_class) {
            (Some(literal), Some(class)) => (literal, class),
            _ => return (None, Vec::new()),
        };
        let key = (
            literal.raw.clone(),
            literal.has_point,
            class.to_string(),
            self.units.clone(),
        );
        if let Some(found) = self.cache.get(&key) {
            return found.clone();
        }
        let found = machine::resolve_value(
            literal,
            Some(class),
            &self.effective,
            self.profile,
            &self.units,
        );
        self.cache.insert(key, found.clone());
        found
    }
}

/// The motion code in force after a block: the last one it writes, else the one before.
fn last_motion<'a>(
    codes: &CodeEntries,
    entries: &[&'a Json],
    mut motion: Option<&'a Json>,
) -> Option<&'a Json> {
    for entry in entries {
        if entry.get("group").as_str() == Some("motion") && codes.of(entry).modal {
            motion = Some(entry);
        }
    }
    motion
}

/// `addresses.feedUnitWords` with upper-case keys: Klartext `{'FU': 'per-rev'}`.
fn feed_unit_words(profile: &Json) -> HashMap<String, String> {
    let mut out = HashMap::new();
    if let Some(words) = profile.get("addresses").get("feedUnitWords").as_obj() {
        for (key, value) in words.iter() {
            if let Some(value) = value.as_str() {
                out.insert(upper(key), value.to_string());
            }
        }
    }
    out
}

/// Feed unit -> the code that switches the dialect to it, where exactly one does.
fn codes_by_unit(codes: &CodeEntries) -> HashMap<String, String> {
    let mut found: HashMap<String, Option<String>> = HashMap::new();
    for read in codes.iter() {
        let unit = read.sets.text("feedUnit");
        let code = read
            .json
            .get("code")
            .as_str()
            .filter(|code| !code.is_empty());
        if let (Some(unit), Some(code)) = (unit, code) {
            let next = match found.get(unit) {
                Some(known) if known.as_deref() != Some(code) => None,
                _ => Some(code.to_string()),
            };
            found.insert(unit.to_string(), next);
        }
    }
    found
        .into_iter()
        .filter_map(|(unit, code)| Some((unit, code?)))
        .collect()
}

/// What the run did, for the summary line.
#[derive(Default)]
struct Counts {
    /// Feed words seen, whatever happened to them.
    total: i64,
    changed: i64,
    /// Scaled, but written exactly as it already stood.
    same: i64,
    /// Left out by "only above" / "only below".
    filtered: i64,
    clamped: i64,
    /// Cycle parameters that are feeds, listed and left unchanged.
    cycle: i64,
    /// Feeds in force when a tapping cycle written as a call runs: left as written.
    carried: i64,
    /// Feeds in force when a tap that writes none runs: left as written.
    tap: i64,
    thread_kept: i64,
    lead: i64,
    /// Feeds in force where an ISO part starts below the selection.
    before_iso: i64,
    /// Words under an address of their own that extends the feed address (`FRC=`).
    other: i64,
    other_addresses: Vec<String>,
    /// `F` words of a dwell block (`fNotFeed`).
    dwell: i64,
    /// `F` words of a block whose words are data (`wordsAreData`).
    data: i64,
    /// B1: `F` words a function of the block owns (`ownWords`).
    function: i64,
    /// Written further from the exact scaled value than the rounding notice allows.
    rounded: i64,
    /// Rounded whole because the dialect's decimal point is significant.
    whole: i64,
    whole_line: i64,
    /// Scaled, but with no settled value, so no limit was applied to it (AD-31).
    unresolved: i64,
    /// M9: scaled, but in another feed unit than the limits.
    other_unit: i64,
    /// Left as written: a value filter is set and cannot be compared with the feed.
    filter_unknown: i64,
    /// Left alone because the run would have written a zero feed.
    zero: i64,
    /// The value was already zero or negative.
    nonpositive: i64,
    /// 5d-31: `F` words of a block that begins with letters gEdit does not know.
    unread: i64,
    skipped: HashMap<String, i64>,
}

impl Counts {
    fn skip(&mut self, reason: &str) {
        *self.skipped.entry(reason.to_string()).or_insert(0) += 1;
    }

    fn skipped_for(&self, reason: &str) -> i64 {
        self.skipped
            .iter()
            .filter(|(key, _)| key.split(':').next() == Some(reason))
            .map(|(_, count)| *count)
            .sum()
    }
}

/// True when this token is a feed word of the active dialect.
fn feed_word(token: &Token, params: &Params) -> bool {
    match token.address.as_deref() {
        Some(address) if token.kind == Kind::Word => {
            address == params.feed_address || PER_REVOLUTION_ADDRESSES.contains(&address)
        }
        _ => false,
    }
}

/// The mode this feed word is written in: its own address wins over the modal state.
fn feed_mode_of<'t>(token: &'t Token, flags: &'t BlockFlags) -> &'t str {
    block::feed_mode_of(token, &flags.feed_mode, &PER_REVOLUTION_ADDRESSES)
}

/// The code-database entry of the cycle this line **defines**, or `None`: a cycle written as
/// a keyword (Klartext `CYCL DEF 200`), when the keyword is the one that named the active
/// cycle.
fn cycle_definition<'a>(tokens: &[Token], tracker: &FeedModeTracker<'a>) -> Option<&'a Json> {
    let code = tracker.active_cycle.as_deref()?;
    for token in tokens {
        let address = match token.address.as_deref() {
            Some(address) if token.kind == Kind::Keyword && !address.is_empty() => address,
            _ => continue,
        };
        if code.starts_with(&lex::normalize_code(address)) {
            if let Some(entry) = tracker.entry(code) {
                if entry.get("params").truthy() {
                    return Some(entry);
                }
            }
        }
    }
    None
}

/// Whether a code's parameter is a feed rate: only where the code database marks it (T210).
fn param_is_feed(param: &Json) -> bool {
    param
        .get("unit")
        .as_str()
        .is_some_and(|unit| PARAM_FEED_UNITS.contains(&unit))
}

/// The cycle's parameters that are feeds (`Q206`).
fn cycle_feed_addresses(entry: &Json) -> Vec<String> {
    params_of(entry)
        .filter(|param| param_is_feed(param))
        .filter_map(|param| param.get("address").as_str())
        .filter(|address| !address.is_empty())
        .map(upper)
        .collect()
}

/// Lists the cycle feeds on this line. They are parameters, not feed words: never scaled.
fn list_cycle_feeds(
    entry: &Json,
    tokens: &[Token],
    line: i64,
    findings: &mut Findings,
    counts: &mut Counts,
) {
    let addresses = cycle_feed_addresses(entry);
    if addresses.is_empty() {
        return;
    }
    let code = py_str(entry.get("code"));
    for token in tokens {
        if token.kind != Kind::Variable || !addresses.contains(&upper(&token.text)) {
            continue;
        }
        counts.cycle += 1;
        findings.add(
            line,
            "info",
            format!(
                "{} is a feed of {} and is left unchanged.",
                token.text, code
            ),
        );
    }
}

/// Lists the feeds among the arguments of a cycle written as a call. Never scaled.
fn list_call_feeds(
    entry: &Json,
    token: &Token,
    line: i64,
    findings: &mut Findings,
    counts: &mut Counts,
) {
    let params = match entry.get("params") {
        Json::Arr(params) if !params.is_empty() => params,
        _ => return,
    };
    let code = if entry.get("code").truthy() {
        py_str(entry.get("code"))
    } else {
        token.address.clone().unwrap_or_else(|| "None".to_string())
    };
    let arguments = call_arguments(token.value_text.as_deref());
    for (position, (param, argument)) in params.iter().zip(&arguments).enumerate() {
        if param.as_obj().is_none() || argument.is_empty() || !param_is_feed(param) {
            continue;
        }
        let what = match param.get("label").as_str() {
            Some(label) if !label.is_empty() => lower_first(label),
            _ => "a feed".to_string(),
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
                what,
                argument
            ),
        );
    }
}

/// `(place of the line in the program, token start)` of a feed word -> `(code, line of the call,
/// how)`, where `how` is `in-force` for the feed a call runs with and `repeat` for a feed written
/// while a modal call repeats.
type Carriers = HashMap<(usize, usize), (String, i64, &'static str)>;

/// The name of a keyword that makes the call behind it modal (`sets.cycle` is
/// `call-modal-next`: `MCALL`), or `None`.
fn cycle_keyword(token: &Token, lookup: &FeedModeTracker) -> Option<String> {
    if token.kind != Kind::Keyword {
        return None;
    }
    let name = upper(match nonempty(&token.address) {
        Some(address) => address,
        None => &token.text,
    });
    let entry = lookup.code_entry(&name)?;
    if entry.sets.text("cycle") != Some("call-modal-next") {
        return None;
    }
    Some(name)
}

/// The feed words a tapping cycle written as a call may take as its thread lead: the numeric
/// feed word in force when such a call runs, and every numeric feed word written while such
/// a call repeats as a modal call. The whole program is read: a call below a selection may
/// run with a feed in it.
fn lead_carriers(
    program: &Program,
    cp: &CompiledProfile,
    codes: &Rc<CodeEntries>,
    params: &Params,
) -> Carriers {
    let mut carriers: Carriers = HashMap::new();
    if !cp.profile.get("syntax").get("calls").is_true() || codes.is_empty() {
        return carriers;
    }
    // Only a name can be written as a call (`CYCLE840(`).
    let names: HashSet<String> = codes
        .json()
        .iter()
        .filter(|entry| codes.of(entry).pitch_feed)
        .filter_map(|entry| entry.get("code").as_str())
        .filter(|code| starts_like_a_name(code))
        .map(upper)
        .collect();
    let text = upper(&program.lines.join("\n"));
    if !names.iter().any(|name| text.contains(name.as_str())) {
        return carriers;
    }
    let lookup = FeedModeTracker::with_entries(Rc::clone(codes));
    // The feed word in force, `(index, start)`, or `None` when it is not a number.
    let mut in_force: Option<(usize, usize)> = None;
    // `(keyword, code, line)` while a modal call that may take its lead from F repeats.
    let mut modal_call: Option<(String, String, i64)> = None;
    let mut state: Option<LineState> = None;
    for (index, line) in program.lines.iter().enumerate() {
        let number = program.number(index);
        let (tokens, next) = lex::tokenize_line(line, cp, state);
        state = Some(next);
        let entries = block_entries(&tokens, &lookup);
        if !entries.iter().any(|entry| codes.of(entry).f_not_feed) {
            for token in &tokens {
                if !feed_word(token, params) {
                    continue;
                }
                in_force = token.value.as_ref().map(|_| (index, token.start));
                if let (Some((_, code, call_line)), Some(place)) = (&modal_call, in_force) {
                    carriers
                        .entry(place)
                        .or_insert((code.clone(), *call_line, "repeat"));
                }
            }
        }
        let keywords: BTreeSet<String> = tokens
            .iter()
            .filter_map(|token| cycle_keyword(token, &lookup))
            .filter(|name| !name.is_empty())
            .collect();
        let mut called = false;
        for call in &tokens {
            let address = match nonempty(&call.address) {
                Some(address) if call.kind == Kind::Call => address,
                _ => continue,
            };
            called = true;
            let entry = lookup.entry(address);
            let pitch = entry.is_some_and(|entry| codes.of(entry).pitch_feed);
            let code = match entry.map(|entry| entry.get("code")) {
                Some(code) if code.truthy() => py_str(code),
                _ => address.to_string(),
            };
            if let Some(keyword) = keywords.iter().next() {
                // A new modal call replaces the one before it, whether it taps or not.
                modal_call = pitch.then(|| (keyword.clone(), code.clone(), number));
            }
            if let (true, Some(place)) = (pitch, in_force) {
                carriers.entry(place).or_insert((code, number, "in-force"));
            }
        }
        if !called
            && modal_call
                .as_ref()
                .is_some_and(|(keyword, _, _)| keywords.contains(keyword))
        {
            modal_call = None;
        }
    }
    carriers
}

/// A feed a tapping cycle written as a call may take as its lead: left and reported.
fn report_carried(
    token: &Token,
    carried: &(String, i64, &'static str),
    is: &str,
    line: i64,
    findings: &mut Findings,
    counts: &mut Counts,
) {
    let (code, call_line, how) = carried;
    let word = strip(&token.text);
    counts.carried += 1;
    let place = if *how == "repeat" {
        format!(
            "{} is written while {} (line {}) repeats after every move",
            word, code, call_line
        )
    } else if *call_line == line {
        format!(
            "{} {} the feed in force when {} runs in this block",
            word, is, code
        )
    } else {
        format!(
            "{} {} the feed in force when {} runs on line {}",
            word, is, code, call_line
        )
    };
    findings.add(
        line,
        "warning",
        format!(
            "{}. A tapping cycle written as a call can take its thread lead from that feed (the \
             feed is then the spindle speed times the pitch), so it is left as written: scaled, \
             it would cut a different thread. Scale it by hand if the cycle takes its lead from \
             its own arguments.",
            place
        ),
    );
}

/// A feed a tap runs at although it stands outside the tap: left as written, and said why.
fn report_tap_feed(
    token: &Token,
    mark: &Mark,
    line: i64,
    findings: &mut Findings,
    counts: &mut Counts,
) {
    let word = strip(&token.text);
    let (code, tap_line) = (&mark.code, mark.line);
    if let Some(text) = mark.open_text(word, "feed") {
        counts.tap += 1;
        findings.add(line, "warning", text);
        return;
    }
    if mark.thread && mark.how != How::Jump {
        counts.thread_kept += 1;
        let text = if mark.how == How::Block {
            thread_words::lead_text(word, code)
        } else {
            thread_words::feed_text(word, code, tap_line, mark.is(), mark.source)
        };
        findings.add(line, "warning", text);
        return;
    }
    counts.tap += 1;
    let runs = format!(
        "{} {} the feed in force when the tapping block on line {} ({}) runs, and that block writes \
         no F of its own",
        word,
        mark.is(),
        tap_line,
        code
    );
    let why = if mark.how == How::Jump {
        format!(
            "{} is the feed in force at {} on line {}. gEdit cannot tell where that goes, and a {} \
             of this program that writes no F of its own may run at this feed, so it is left as \
             written: scaled, it would cut a different thread.",
            word,
            code,
            tap_line,
            if mark.thread { "thread" } else { "tap" }
        )
    } else {
        match mark.source {
            Source::Modal => format!(
                "{}. A tap's feed follows from its speed and its pitch, so {} is left as written: \
                 scaled, it would cut a different thread.",
                runs, word
            ),
            Source::Unsure | Source::LeadChange => format!(
                "{}. gEdit does not know which feed {} takes then. It may be this one, so {} is \
                 left as written: scaled, it would cut a different thread.",
                runs, code, word
            ),
            Source::ToolCall => format!(
                "{} is the feed of the tool call, and the tapping cycle {} on line {} {} for it \
                 (AUTO). A tap's feed follows from its speed and its pitch, so {} is \
                 left as written: scaled, it would cut a different thread.",
                word,
                code,
                tap_line,
                if mark.sure { "asks" } else { "can ask" },
                word
            ),
            Source::Elsewhere => format!(
                "{}. {} is a tapping cycle on another kind of machine, where this feed is the \
                 thread lead, so {} is left as written.",
                runs, code, word
            ),
        }
    };
    findings.add(
        line,
        "warning",
        format!(
            "{} The other moves that run at this feed keep it too: write the tap a feed of its own \
             to scale them.",
            why
        ),
    );
}

/// The feed in force where an ISO part starts below a selection: a tap of that part may run at it.
fn report_before_iso(
    token: &Token,
    iso: &IsoBelow,
    line: i64,
    findings: &mut Findings,
    counts: &mut Counts,
) {
    counts.before_iso += 1;
    findings.add(
        line,
        "warning",
        format!(
            "{} is the feed in force where a part in the ISO dialect starts below the selection \
             ({}). gEdit reads feeds and taps in the Siemens language only, and a tap \
             down there may run at this feed, so it is left as written. Check that part, and change \
             the feed by hand if no tap runs at it.",
            strip(&token.text),
            match &iso.code {
                Some(code) => format!("{code} on line {}", iso.line),
                None => iso.named(),
            }
        ),
    );
}

/// The `unit` the database declares for `address`: a parameter of a code of the block first,
/// then the address's own entry (`FRC`, `CTOL`); `None` where none is declared.
fn declared_unit<'a>(
    address: &str,
    tracker: &FeedModeTracker<'a>,
    entries: &[&'a Json],
) -> Option<&'a str> {
    let own = tracker.entry(address).filter(|own| own.as_obj().is_some());
    for entry in entries.iter().copied().chain(own) {
        for param in params_of(entry) {
            if address_upper(param) == address {
                if let Some(unit) = param.get("unit").as_str() {
                    return Some(unit);
                }
            }
        }
    }
    None
}

/// True for a feed written under an address of its own: `FRC=0.1`, `FRCM=`, `FA=`. Where the
/// code database declares the word's unit and that unit is no feed, it is no feed either.
fn other_feed_word(
    token: &Token,
    params: &Params,
    tracker: &FeedModeTracker,
    entries: &[&Json],
) -> bool {
    if !assignment_word(token) {
        return false;
    }
    let address = upper(token.address.as_deref().unwrap_or(""));
    let feed = upper(&params.feed_address);
    let rest = address.strip_prefix(feed.as_str()).unwrap_or("");
    if rest.is_empty()
        || !rest.chars().all(char::is_alphabetic)
        || PER_REVOLUTION_ADDRESSES.contains(&address.as_str())
    {
        return false;
    }
    match declared_unit(&address, tracker, entries) {
        None => true,
        Some(unit) => FEED_UNITS.contains(&unit),
    }
}

/// A feed under an address of its own: reported, never scaled.
fn report_other_feed(token: &Token, line: i64, findings: &mut Findings, counts: &mut Counts) {
    let address = format!("{}=", upper(token.address.as_deref().unwrap_or("")));
    counts.other += 1;
    if !counts.other_addresses.contains(&address) {
        counts.other_addresses.push(address);
    }
    findings.add(
        line,
        "info",
        format!(
            "{} is a feed under an address of its own, not the F word, so it is left as it is. \
             Change it by hand if it should follow the other feeds.",
            strip(&token.text)
        ),
    );
}

/// A feed under a letter of its own that a code of the block or the cycle in force describes
/// (`unit: "feed"`): its label and the code. The feed for the last part of a hole (Brother
/// `G81` L) or for the drilling part of a drill-and-tap cycle (`G177` E) is one, also where
/// the F word of the same code is a thread lead.
fn described_feed<'a>(
    token: &Token,
    params: &Params,
    flags: &BlockFlags,
    tracker: &FeedModeTracker<'a>,
    entries: &[&'a Json],
) -> Option<(&'a str, &'a str)> {
    let address = upper(token.address.as_deref().unwrap_or(""));
    if token.kind != Kind::Word
        || address.chars().count() != 1
        || address == upper(&params.feed_address)
        || flags.data_code.is_some()
    {
        return None;
    }
    let cycle = nonempty(&flags.active_cycle).and_then(|code| tracker.entry(code));
    // The code nearest to the word says what it is: one of the block before the cycle.
    for entry in entries.iter().copied().chain(cycle) {
        if let Some(param) = params_of(entry).find(|param| address_upper(param) == address) {
            let unit = param.get("unit").as_str().unwrap_or("");
            return PARAM_FEED_UNITS.contains(&unit).then(|| {
                (
                    param.get("label").as_str().unwrap_or("feed"),
                    entry.get("code").as_str().unwrap_or(""),
                )
            });
        }
    }
    None
}

/// [`described_feed`]: reported, never scaled.
fn report_described_feed(
    token: &Token,
    (label, code): (&str, &str),
    line: i64,
    findings: &mut Findings,
    counts: &mut Counts,
) {
    let address = upper(token.address.as_deref().unwrap_or(""));
    counts.other += 1;
    if !counts.other_addresses.contains(&address) {
        counts.other_addresses.push(address);
    }
    findings.add(
        line,
        "info",
        format!(
            "{} is a feed of its own in {}: {}. This run scales only the F word, so it is left \
             as written. Change it by hand if it should follow the other feeds.",
            strip(&token.text),
            code,
            lower_first(label)
        ),
    );
}

/// True for an `E` word this run has to report: not in a block whose feed is a lead or a
/// time, whose words are data, or where a code of the block or the cycle in force declares
/// `E` as a parameter of its own.
fn second_feed_word(
    token: &Token,
    flags: &BlockFlags,
    tracker: &FeedModeTracker,
    entries: &[&Json],
) -> bool {
    if token.kind != Kind::Word
        || upper(token.address.as_deref().unwrap_or("")) != SECOND_FEED_ADDRESS
        || assignment_word(token)
    {
        return false;
    }
    if flags.pitch_feed
        || flags.pitch_feed_ambiguous
        || flags.f_not_feed
        || flags.data_code.is_some()
    {
        return false;
    }
    let cycle = nonempty(&flags.active_cycle).and_then(|code| tracker.entry(code));
    for entry in entries.iter().copied().chain(cycle) {
        if params_of(entry).any(|param| address_upper(param) == SECOND_FEED_ADDRESS) {
            return false;
        }
    }
    true
}

/// An `E` word no code of its block explains: reported, never scaled.
fn report_second_feed(token: &Token, line: i64, findings: &mut Findings, counts: &mut Counts) {
    counts.other += 1;
    if !counts
        .other_addresses
        .iter()
        .any(|known| known == SECOND_FEED_ADDRESS)
    {
        counts.other_addresses.push(SECOND_FEED_ADDRESS.to_string());
    }
    findings.add(
        line,
        "info",
        format!(
            "{} is left as written: this run scales only the F word, and an E word is a feed \
             of its own along a contour definition on some controls, a thread lead or a dwell \
             on others. Change it by hand if it should follow the other feeds.",
            strip(&token.text)
        ),
    );
}

/// B1: a feed word a function of its block owns (`ownWords`): reported, never scaled.
fn report_function_feed(
    token: &Token,
    owner: &str,
    tracker: &FeedModeTracker,
    line: i64,
    findings: &mut Findings,
    counts: &mut Counts,
) {
    counts.function += 1;
    let wanted = upper(token.address.as_deref().unwrap_or(""));
    let label = tracker.entry(owner).and_then(|entry| {
        params_of(entry)
            .find(|param| address_upper(param) == wanted)
            .and_then(|param| param.get("label").as_str())
            .filter(|label| !label.is_empty())
    });
    let what = match label {
        Some(label) => format!("{} of {}", lower_first(label), owner),
        None => format!("feed of {} itself", owner),
    };
    findings.add(
        line,
        "info",
        format!(
            "{} is the {}, not a path feed, so it is left as written.",
            strip(&token.text),
            what
        ),
    );
}

/// The address letters the database writes its moves with: `G` on the ISO dialects.
fn code_letters(codes: &[Json]) -> HashSet<char> {
    let mut out = HashSet::new();
    for entry in codes {
        if entry.get("group").as_str() != Some("motion") {
            continue;
        }
        if let Some(code) = entry.get("code").as_str() {
            let mut chars = code.chars();
            if let (Some(letter), Some(digit)) = (chars.next(), chars.next()) {
                if letter.is_ascii_uppercase() && digit.is_ascii_digit() {
                    out.insert(letter);
                }
            }
        }
    }
    out
}

/// The first code of the block under one of `letters` that the database does not know.
fn unknown_code(
    tokens: &[Token],
    tracker: &FeedModeTracker,
    letters: &HashSet<char>,
) -> Option<String> {
    if letters.is_empty() {
        return None;
    }
    for token in tokens {
        let address = match nonempty(&token.address) {
            Some(address) if token.kind == Kind::Word && !assignment_word(token) => address,
            _ => continue,
        };
        let value = match nonempty(&token.value_text) {
            Some(value) => value,
            None => continue,
        };
        let raised = upper(address);
        let mut chars = raised.chars();
        let known_letter = matches!((chars.next(), chars.next()), (Some(letter), None) if letters.contains(&letter));
        if !known_letter {
            continue;
        }
        let written = format!("{}{}", address, value);
        if tracker.entry(&written).is_none() {
            return Some(upper(&written));
        }
    }
    None
}

/// `tapping` when the code in force taps on the other kind of machine, else `threading`.
fn ambiguous_kind(ambiguous_code: &Option<String>, tracker: &FeedModeTracker) -> &'static str {
    let entry = nonempty(ambiguous_code).and_then(|code| tracker.entry(code));
    if entry.is_some_and(|entry| tracker.entries().of(entry).tapping_elsewhere) {
        "tapping"
    } else {
        "threading"
    }
}

/// The code that makes this block's feed a thread lead: the block's own first.
fn pitch_code_of(codes: &CodeEntries, entries: &[&Json], flags: &BlockFlags) -> Option<String> {
    for entry in entries {
        if codes.of(entry).pitch_feed {
            if let Some(code) = entry.get("code").as_str().filter(|code| !code.is_empty()) {
                return Some(code.to_string());
            }
        }
    }
    nonempty(&flags.active_cycle)
        .map(str::to_string)
        .or_else(|| flags.pitch_mode.clone())
}

/// The words a thread code takes its lead from, where that is not the feed word.
fn lead_addresses<'a>(entry: Option<&'a Json>, feed_address: &str) -> Vec<&'a str> {
    let entry = match entry {
        Some(entry) if entry.as_obj().is_some() => entry,
        _ => return Vec::new(),
    };
    let leads: Vec<&str> = params_of(entry)
        .filter(|param| param.get("unit").as_str() == Some("feedPerRev"))
        .filter_map(|param| param.get("address").as_str())
        .collect();
    let feed = upper(feed_address);
    if leads.iter().any(|address| upper(address) == feed) {
        return Vec::new();
    }
    leads
}

/// The class a code of the block, or else one in force, declares for this feed word. The
/// feed marker (T210) declares no class.
fn declared_feed_class<'a>(
    token: &Token,
    entries: &[&'a Json],
    in_force: &[&'a Json],
) -> Option<&'a str> {
    let address = upper(token.address.as_deref().unwrap_or(""));
    for entry in entries.iter().chain(in_force) {
        for param in params_of(entry) {
            let written = param.get("address").as_str();
            let unit = param.get("unit").as_str();
            if let (Some(written), Some(unit)) = (written, unit) {
                if upper(written) == address && unit != FEED_MARKER {
                    return Some(unit);
                }
            }
        }
    }
    None
}

/// The code of a cycle in this block that runs a profile between a P and a Q block: a cycle
/// entry that declares both `P` and `Q` as block numbers and a feed.
fn profile_range_code<'a>(entries: &[&'a Json]) -> Option<&'a str> {
    for entry in entries {
        if entry.get("group").as_str() != Some("cycle") {
            continue;
        }
        // The last parameter under an address wins, as in a dictionary.
        let unit_of = |address: &str| {
            params_of(entry)
                .filter(|param| param.get("address").as_str() == Some(address))
                .last()
                .map(|param| param.get("unit"))
        };
        let counts = |address: &str| unit_of(address).and_then(Json::as_str) == Some("count");
        if counts("P") && counts("Q") && unit_of("F").is_some() {
            if let Some(code) = entry.get("code").as_str().filter(|code| !code.is_empty()) {
                return Some(code);
            }
        }
    }
    None
}

/// True when the block writes a word under `address` (a plain one, not `P=…`).
fn writes_address(tokens: &[Token], address: &str) -> bool {
    tokens.iter().any(|token| {
        token.kind == Kind::Word
            && upper(token.address.as_deref().unwrap_or("")) == address
            && !assignment_word(token)
    })
}

/// The entries in force that this block does not write: the move, the cycle, the mode.
fn codes_in_force<'a>(
    flags: &BlockFlags,
    tracker: &FeedModeTracker<'a>,
    motion: Option<&'a Json>,
    entries: &[&'a Json],
) -> Vec<&'a Json> {
    let mut out: Vec<&'a Json> = Vec::new();
    let candidates = [
        motion,
        nonempty(&flags.active_cycle).and_then(|code| tracker.entry(code)),
        nonempty(&flags.pitch_mode).and_then(|code| tracker.entry(code)),
    ];
    for entry in candidates.into_iter().flatten() {
        if entry.as_obj().is_some()
            && !out.contains(&entry)
            && !entries.iter().any(|own| std::ptr::eq(*own, entry))
        {
            out.push(entry);
        }
    }
    out
}

/// `0.050 mm (increments of 0.001 mm) or 50 mm (as written)`, for a finding.
fn readings_text(readings: &[machine::Reading]) -> String {
    let parts: Vec<String> = readings
        .iter()
        .map(|entry| {
            let label = if entry.label.is_empty() {
                &entry.preset
            } else {
                &entry.label
            };
            format!(
                "{} ({})",
                entry.value.as_deref().unwrap_or("no value"),
                label
            )
        })
        .collect();
    or_list(&parts)
}

/// Whether two written decimals are the same value: `700.` and `700` are.
fn same_number(text: &str, other: &str) -> bool {
    match (lex::decimal_of_text(text), lex::decimal_of_text(other)) {
        (Some(left), Some(right)) => left == right,
        _ => false,
    }
}

/// What [`clamp`] answers: the literal to write, the limit applied and its name, and whether
/// the word cannot hold the limit exactly.
struct Clamped {
    limited: String,
    limit: Option<String>,
    label: &'static str,
    rounded_back: bool,
}

/// `scaled` inside the run's limits. `effective` is the word's value **before** scaling, or
/// `None` when it has none; with `None` no limit is applied at all.
fn clamp(
    scaled: &str,
    effective: Option<&Decimal>,
    token: &Token,
    params: &Params,
    reading: &Reading,
    number_class: Option<&str>,
    fmt: &Json,
) -> Result<Clamped, String> {
    let free = |scaled: &str| Clamped {
        limited: scaled.to_string(),
        limit: None,
        label: "",
        rounded_back: false,
    };
    let effective = match effective {
        Some(effective) if params.min_feed.is_some() || params.max_feed.is_some() => effective,
        _ => return Ok(free(scaled)),
    };
    let value = decimal(&lex::scale_decimal(
        &effective.to_plain(),
        &params.percent_text,
    )?)?;
    let (wanted, label) = match (&params.min_feed, &params.max_feed) {
        (Some(min), _) if value < *min => (&params.min_text, "smallest feed"),
        (_, Some(max)) if value > *max => (&params.max_text, "largest feed"),
        _ => return Ok(free(scaled)),
    };
    let literal = match &token.value {
        Some(literal) => literal,
        None => return Ok(free(scaled)),
    };
    let written = machine::write_back(
        nonempty(wanted).unwrap_or("0"),
        literal,
        number_class,
        &reading.effective,
        &reading.units,
        fmt,
        false,
    )?;
    match (written.text, written.error) {
        // `write_back` writes a Klartext decimal comma back (`F1500,`), and the caller hands
        // this text to `format_number`, which reads a decimal with a point.
        (Some(text), None) => Ok(Clamped {
            limited: text.replace(',', "."),
            limit: wanted.clone(),
            label,
            rounded_back: written.rounded,
        }),
        _ => Ok(free(scaled)),
    }
}

/// What a feed word is decided with: the block it stands in and the state around it.
struct Scene<'s, 'a> {
    flags: &'s BlockFlags<'a>,
    tracker: &'s FeedModeTracker<'a>,
    params: &'s Params,
    entries: &'s [&'a Json],
    in_force: &'s [&'a Json],
    unknown: Option<&'s str>,
    /// The tokens of the word's own line, and those of the whole block (T090).
    tokens: &'s [Token],
    block_tokens: &'s [Token],
}

/// The edit this feed word needs, or `None`, with a finding when it is left alone.
fn scale_token(
    token: &Token,
    scene: &Scene,
    reading: &mut Reading,
    line: i64,
    findings: &mut Findings,
    counts: &mut Counts,
) -> Result<Option<(usize, usize, String)>, String> {
    let Scene {
        flags,
        tracker,
        params,
        entries,
        in_force,
        ..
    } = *scene;
    let word = strip(&token.text);

    let (literal, value_text) = match (&token.value, &token.value_text) {
        (Some(literal), Some(value_text)) => (literal, value_text.as_str()),
        _ => {
            // M13 review (NC-5): `F–200.` with a dash pasted for the minus sign.
            if let Some((written, why)) = script::unreadable_value(token, scene.tokens) {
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
                format!("{} is not a plain number, so it is not scaled.", word),
            );
            return Ok(None);
        }
    };
    let address = token.address.as_deref().unwrap_or("");

    if flags.pitch_feed {
        let code = pitch_code_of(tracker.entries(), entries, flags);
        let code_entry = nonempty(&code).and_then(|code| tracker.entry(code));
        let elsewhere = lead_addresses(code_entry, address);
        let code = code.unwrap_or_else(|| "None".to_string());
        if !elsewhere.is_empty() {
            // M9 (WP9.5a): a thread code whose lead is a word of its own.
            counts.skip("thread");
            findings.add(
                line,
                "warning",
                format!(
                    "{} is not scaled: {} takes its lead from {}, not from F, and does not cut \
                     with this F, which stays the feed in force for the blocks after the thread. \
                     Check those feeds by hand.",
                    word,
                    code,
                    or_list(&elsewhere)
                ),
            );
            return Ok(None);
        }
        counts.skip("pitch");
        findings.add(
            line,
            "warning",
            format!(
                "{} is a thread pitch ({}), not a feed rate, so it is not scaled: scaling it \
                 would cut a different thread.",
                word, code
            ),
        );
        return Ok(None);
    }

    // The same code number is a threading cycle on another kind of machine, or in another
    // G-code system of this dialect. T090: a code of the block that is no thread anywhere and
    // declares this word as its own parameter settles what it is.
    if flags.pitch_feed_ambiguous && block::plain_owner_of(address, entries).is_none() {
        counts.skip("ambiguous");
        findings.add(
            line,
            "warning",
            format!(
                "{} is not scaled: {} is a {} cycle on another kind of machine or in \
                 another G-code system, where this F is the thread lead and not a feed rate. \
                 Check the block and scale it by hand if it really is a feed.",
                word,
                flags.ambiguous_code.as_deref().unwrap_or("None"),
                ambiguous_kind(&flags.ambiguous_code, tracker)
            ),
        );
        return Ok(None);
    }

    // A code the database does not know: what its F is cannot be told (R10).
    if let Some(unknown) = scene.unknown {
        counts.skip("unknown");
        findings.add(
            line,
            "warning",
            format!(
                "{} is not scaled: this block writes {}, which the code database does not know, \
                 so gEdit cannot tell whether its F is a feed rate or the lead of a builder's \
                 cycle. Check the block and scale it by hand if it really is a feed.",
                word, unknown
            ),
        );
        return Ok(None);
    }

    // M9 (WP9.5a): a Fanuc lathe roughing cycle carries its feed with its profile range, and
    // the same code without one is an Okuma thread cycle whose F is the lead.
    if let Some(range_code) = profile_range_code(entries) {
        if !reading.chosen && !writes_address(scene.block_tokens, "P") {
            counts.skip("range");
            findings.add(
                line,
                "warning",
                format!(
                    "{} is not scaled: {} is a cycle that runs the profile between its P and Q \
                     blocks here, and this block names no P. On another control the same code is a \
                     thread cycle whose F is the lead, and no machine is chosen to confirm the \
                     dialect. Choose a machine for the document, or scale the block by hand if it \
                     really is a feed.",
                    word, range_code
                ),
            );
            return Ok(None);
        }
    }

    // A one-digit feed without a point is the number of a stored feed, not a rate.
    if !literal.has_point && stored_feed(value_text, params.stored_feed_max).is_some() {
        counts.skip("stored");
        findings.add(
            line,
            "warning",
            format!(
                "{} is not scaled: without a decimal point, one digit from 1 to {} picks a \
                 feed that is stored on the machine, not a feed rate.",
                word, params.stored_feed_max
            ),
        );
        return Ok(None);
    }

    let mut mode = feed_mode_of(token, flags);
    // A code that declares the unit of its feed decides the mode (Okuma `G101`).
    if !PER_REVOLUTION_ADDRESSES.contains(&address)
        && declared_feed_class(token, entries, in_force) == Some("feedPerMin")
    {
        mode = PER_MINUTE;
    }
    if !params.scales(mode) {
        counts.skip(&format!("mode:{}", mode));
        findings.add(
            line,
            "info",
            format!(
                "{} is {}, so it is not scaled.",
                word,
                reading.mode_text(mode)
            ),
        );
        return Ok(None);
    }

    let value = lex::decimal_of(literal);

    // What the limits compare (plan §7.15, AD-31). `None` means the word has no settled
    // value: it is still scaled, but no limit is applied to it and the run says so.
    let mut number_class: Option<String> = None;
    let mut effective: Option<Decimal> = None;
    if params.has_limits {
        number_class = reading.number_class(token, flags, entries, in_force, scene.block_tokens);
        let other_unit = number_class
            .as_deref()
            .filter(|class| *class != params.limit_class)
            .and_then(class_text);
        if let Some(class_name) = other_unit {
            // M9: the limits are in one feed unit; a feed in another one is never compared
            // with them.
            if params.has_filter {
                // A filter that cannot be compared with this feed must not let it through.
                counts.filter_unknown += 1;
                findings.add(
                    line,
                    "warning",
                    format!(
                        "{} is not scaled: it is {}, and the {} {} for feeds {}, so whether \
                         it passes the filter cannot be told. It is left as it is.",
                        word,
                        class_name,
                        params.filter_text(),
                        params.filter_verb(),
                        limit_text(params.limit_class)
                    ),
                );
                return Ok(None);
            }
            counts.other_unit += 1;
            findings.add_kept(
                line,
                "warning",
                format!(
                    "{} is scaled, but the feed limits were not applied to it: it is {}, and \
                     the limits are for feeds {}.",
                    word,
                    class_name,
                    limit_text(params.limit_class)
                ),
            );
            number_class = None;
        } else {
            let (effective_text, readings) = reading.resolve(token, number_class.as_deref());
            match effective_text {
                Some(text) => {
                    effective = Some(decimal(&text)?);
                    reading.note_assumed(word, number_class.as_deref());
                }
                None => {
                    let why = if readings.is_empty() {
                        "gEdit cannot say what this feed is worth here".to_string()
                    } else {
                        format!(
                            "what it is worth depends on the machine ({}), and none is chosen",
                            readings_text(&readings)
                        )
                    };
                    if params.has_filter {
                        counts.filter_unknown += 1;
                        findings.add(
                            line,
                            "warning",
                            format!(
                                "{} is not scaled: {}, so the {} cannot be compared with it. It is \
                                 left as it is.",
                                word,
                                why,
                                params.filter_text()
                            ),
                        );
                        return Ok(None);
                    }
                    counts.unresolved += 1;
                    findings.add_kept(
                        line,
                        "warning",
                        format!(
                            "{} is scaled, but the feed limits were not applied to it: {}.",
                            word, why
                        ),
                    );
                }
            }
        }
    }

    if let (Some(effective), Some(above)) = (&effective, &params.only_above) {
        if effective <= above {
            counts.filtered += 1;
            findings.add(
                line,
                "info",
                format!(
                    "{} is at or below the \"only feeds above\" value ({}), so it is left as it is.",
                    word,
                    trim(above)
                ),
            );
            return Ok(None);
        }
    }
    if let (Some(effective), Some(below)) = (&effective, &params.only_below) {
        if effective >= below {
            counts.filtered += 1;
            findings.add(
                line,
                "info",
                format!(
                    "{} is at or above the \"only feeds below\" value ({}), so it is left as it is.",
                    word,
                    trim(below)
                ),
            );
            return Ok(None);
        }
    }

    let scaled = lex::scale_decimal(&literal.raw, &params.percent_text)?;

    // The zero guard comes **before** the limits. A limit bounds a scaled feed; it must not
    // invent one.
    if value <= Decimal::zero() {
        counts.nonpositive += 1;
        let what = if value.is_zero() {
            "a feed of zero, which is a block that does not cut"
        } else {
            "negative, which is not a feed rate"
        };
        let limit = match (&params.min_feed, &params.min_text) {
            (Some(_), Some(text)) => format!(
                " The smallest feed ({}) is not applied to it either: a limit bounds a \
                 scaled feed, it does not invent one.",
                text
            ),
            _ => String::new(),
        };
        findings.add(
            line,
            "warning",
            format!(
                "{} is {}, so it is left exactly as written and the percentage is not \
                 applied.{}",
                word, what, limit
            ),
        );
        return Ok(None);
    }

    let class = reading.number_class(token, flags, entries, in_force, scene.block_tokens);
    let numbers = params.numbers.for_word(machine::point_changes(
        literal,
        class.as_deref(),
        &reading.effective,
        reading.profile,
        &reading.units,
    ));
    let (fmt, whole) = numbers.format_for(token);
    let clamped = clamp(
        &scaled,
        effective.as_ref(),
        token,
        params,
        reading,
        number_class.as_deref(),
        fmt,
    )?;
    let limited = clamped.limited.as_str();
    let mut new_text = lex::format_number(
        limited,
        Some(literal),
        fmt,
        numbers.decimal_point_significant,
    )?;

    // A feed of zero is not a slow feed, it is a block that does not cut.
    if exact_value_of_text(&new_text)?.is_zero() {
        counts.zero += 1;
        let (why, advice) = match &clamped.limit {
            Some(limit) => (format!("the {} is {}", clamped.label, limit), ""),
            None => (
                format!(
                    "{} % of {} is {}, which written with {} is {}",
                    trim(&params.percent),
                    value_text,
                    trim(&exact_value_of_text(limited)?),
                    numbers.result_precision(token),
                    new_text
                ),
                " Ask for more decimal places to scale it.",
            ),
        };
        findings.add(
            line,
            "warning",
            format!(
                "{} is not scaled: {}, and a feed of zero is a block that does not cut, not \
                 a slow one.{}",
                word, why, advice
            ),
        );
        return Ok(None);
    }

    // The result must not read as the number of a stored feed: with a point it is a feed
    // again, where the point does not change what the number is worth on this machine.
    if stored_feed(&new_text, params.stored_feed_max).is_some() {
        let pointed = format!("{}.", new_text);
        if !literal.has_point && !reading.same_with_point(&new_text, &pointed, class.as_deref()) {
            counts.skip("stored");
            findings.add(
                line,
                "warning",
                format!(
                    "{} is not scaled: the result {} would pick a stored feed, and with a \
                     decimal point it would be another value on this machine. Change it by \
                     hand.",
                    word, new_text
                ),
            );
            return Ok(None);
        }
        findings.add(
            line,
            "info",
            format!(
                "{} becomes {}{} with a decimal point: without it, {}{} picks a stored feed.",
                word, address, pointed, address, new_text
            ),
        );
        new_text = pointed;
    }

    if new_text == value_text {
        counts.same += 1;
        // Rounding swallowed a real change. A value the run did not change at all is not
        // reported.
        let exact = exact_value_of_text(limited)?;
        if exact != value {
            findings.add(
                line,
                "info",
                format!(
                    "{} stays as it is: {} % of {} is {}, which written with {} is {}. \
                     Ask for more decimal places to scale it.",
                    word,
                    trim(&params.percent),
                    value_text,
                    trim(&exact),
                    numbers.result_precision(token),
                    new_text
                ),
            );
        }
        return Ok(None);
    }

    if let Some(limit) = &clamped.limit {
        counts.clamped += 1;
        // A clamp is a value, and a value has to be put back into the word in the form the
        // word is written in.
        let written = if same_number(&new_text, limit) {
            String::new()
        } else if clamped.rounded_back {
            format!(
                ", written as {}, which is the nearest this word can hold",
                new_text
            )
        } else {
            format!(", written as {}", new_text)
        };
        findings.add(
            line,
            "info",
            format!(
                "{} would become {}; the {} ({}) was used instead{}.",
                word,
                numbers.write(&scaled, token)?.0,
                clamped.label,
                limit,
                written
            ),
        );
    } else {
        // The value moved, but rounding to the written precision moved it further than asked.
        let exact = exact_value_of_text(limited)?;
        let written = exact_value_of_text(&new_text)?;
        let notice = Decimal::parse("0.05").unwrap_or_else(Decimal::zero);
        if !exact.is_zero() && written.sub(&exact, CTX).abs() > notice.mul(&exact.abs(), CTX) {
            counts.rounded += 1;
            findings.add_kept(
                line,
                "warning",
                format!(
                    "{} becomes {}, not {}: the result was rounded to {}. Ask for more \
                     decimal places if that is too coarse.",
                    word,
                    new_text,
                    trim(&exact),
                    numbers.result_precision(token)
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

    counts.changed += 1;
    Ok(Some((
        token.end - value_text.chars().count(),
        token.end,
        new_text,
    )))
}

/// What a primed run starts with, or `None` when that is the top-of-program state.
fn inherited_text(tracker: &FeedModeTracker, reading: &Reading) -> Option<String> {
    let mut parts: Vec<String> = Vec::new();
    if tracker.feed_mode != PER_MINUTE {
        parts.push(reading.mode_text(&tracker.feed_mode));
    }
    if let (true, Some(cycle)) = (tracker.pitch_feed, &tracker.active_cycle) {
        parts.push(format!("the thread-pitch cycle {}", cycle));
    } else if let (true, Some(code)) = (tracker.pitch_feed_ambiguous, &tracker.ambiguous_code) {
        parts.push(format!(
            "{}, which is a {} cycle on another kind of machine or in another \
             G-code system",
            code,
            ambiguous_kind(&tracker.ambiguous_code, tracker)
        ));
    } else if let Some(cycle) = &tracker.active_cycle {
        parts.push(format!("the cycle {}", cycle));
    }
    match parts.as_slice() {
        [] => None,
        [one] => Some(one.clone()),
        [first, second, ..] => Some(format!("{} and {}", first, second)),
    }
}

/// What is in force at the first line of a selection, for the note that says so. The walk itself
/// reads the lines above on its own.
fn inherited(
    program: &Program,
    cp: &CompiledProfile,
    codes: &Rc<CodeEntries>,
    reading: &Reading,
) -> Option<String> {
    let mut reading = reading.clone();
    let mut tracker = FeedModeTracker::with_entries(Rc::clone(codes)).with_master_of(cp);
    power_on_state(&mut tracker, cp);
    let above = &program.lines[..program.input.start];
    let first = program.lines.get(program.input.start).copied();
    modal::prime_tracker(&mut tracker, above, cp, first);
    // The lines above are read once more for their `sets.feedUnit`.
    let mut state: Option<LineState> = None;
    for line in above {
        let (tokens, next) = lex::tokenize_line(line, cp, state);
        state = Some(next);
        reading.sets_feed_code(&block_entries(&tokens, &tracker));
    }
    inherited_text(&tracker, &reading)
}

/// Walks the program once and answers the new text of the input, the counts and the findings.
/// `fragment` says that the input is a selection that starts below line 1.
///
/// The lines around a selection are read like its own, so that a word of the selection is decided
/// as in a run over the whole program; they are not written, counted or listed.
fn walk(
    program: &Program,
    cp: &CompiledProfile,
    codes: &Rc<CodeEntries>,
    params: &Params,
    reading: &mut Reading,
    fragment: bool,
) -> Result<(String, Counts, Findings), String> {
    let leaves_words = unread::leaves_words(&cp.profile);
    let names = unread::Names::of(cp);
    let variables = tap_words::sets_variables(&cp.profile);
    let input = &program.input;
    let base_line = program.number(input.start);
    let primed = fragment && input.start > 0;
    let mut tracker = FeedModeTracker::with_entries(Rc::clone(codes)).with_master_of(cp);
    let power_on = power_on_state(&mut tracker, cp);
    reading.sets_feed_code(&power_on);
    let mut findings = Findings::new(MAX_FINDINGS);
    let mut counts = Counts::default();
    // What the walk says about the lines around a selection: thrown away.
    let mut unlisted = Findings::new(MAX_FINDINGS);
    let mut uncounted = Counts::default();
    let mut out: Vec<String> = Vec::with_capacity(input.len());
    let mut cycle: Option<&Json> = None;
    // The motion code in force (M9): its database entry, or None while none was written.
    let mut motion: Option<&Json> = None;

    if codes.is_empty() {
        findings.add(
            base_line,
            "warning",
            "This run had no code database, so tapping and threading blocks could not be \
             recognised: check their feeds by hand.",
        );
    }
    if primed {
        if let Some(inherited) = inherited(program, cp, codes, reading) {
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
                "This run saw only the selection, from line {}, so the feed mode and any \
                 cycle set above it are unknown: a thread pitch in a tapping or threading \
                 cycle that starts higher up cannot be recognised here and may have been \
                 scaled. Run the command on the whole program, or check these blocks by hand.",
                base_line
            ),
        );
    }

    // The feeds a tapping cycle written as a call may take as its lead.
    let carriers = lead_carriers(program, cp, codes, params);
    // The feeds in force when a tap that writes none runs.
    let taps = tap_words::find(program, cp, codes, &mut Feeds::new(&cp.profile));
    let letters = code_letters(codes.json());
    // The feeds this run changed.
    let mut changed = outside::Changed::new();
    // The blocks around a selection that write a feed with a code gEdit does not know.
    let mut unknown_around: Vec<(String, i64)> = Vec::new();

    // T090: a block is read to its end before a word of it is decided.
    let mut reader = BlockReader::new(cp, None);
    let mut blocks = reader.blocks(&program.lines, 0);
    while let Some(mut block) = blocks.next_block() {
        if block[0].index >= input.end {
            break;
        }
        let mut flags = BlockFlags::new(&tracker);
        // Per line: the cycle whose parameters it lists.
        let mut cycles: Vec<Option<&Json>> = Vec::with_capacity(block.len());
        for (position, line) in block.iter_mut().enumerate() {
            let continued = position > 0 || line.head;
            block::read_line(&mut tracker, line, true, true);
            flags.add(&tracker, line);
            reading.sets_feed_code(&line.entries);
            if params.has_limits {
                reading.sets_units(&line.entries, program.number(line.index));
            }
            motion = last_motion(codes, &line.entries, motion);
            // A cycle definition runs from its keyword to the end of its continuation lines.
            if !continued {
                cycle = cycle_definition(&line.tokens, &tracker);
            }
            cycles.push(cycle);
        }

        let all = block::block_tokens(&block);
        let in_force = codes_in_force(&flags, &tracker, motion, &flags.entries);
        let unknown = unknown_code(&all, &tracker, &letters);
        for (line, line_cycle) in block.iter().zip(&cycles) {
            let index = line.index;
            let tokens = &line.tokens;
            let number = program.number(index);
            let selected = input.contains(&index);
            let (findings, counts) = if selected {
                (&mut findings, &mut counts)
            } else {
                (&mut unlisted, &mut uncounted)
            };
            if let Some(line_cycle) = line_cycle {
                list_cycle_feeds(line_cycle, tokens, number, findings, counts);
            }
            let scene = Scene {
                flags: &flags,
                tracker: &tracker,
                params,
                entries: &flags.entries,
                in_force: &in_force,
                unknown: unknown.as_deref(),
                tokens,
                block_tokens: &all,
            };

            let mut edits: Vec<(usize, usize, String)> = Vec::new();
            let left = unread::left_words(tokens, &params.feed_address, leaves_words);
            for word in left.chain(unread::swallowed_words(
                tokens,
                &params.feed_address,
                names.as_ref(),
            )) {
                counts.unread += 1;
                findings.add(number, "warning", unread::left_text(word));
            }
            let behind = tap_words::behind_variable(variables, tokens);
            for (place, token) in tokens.iter().enumerate() {
                if other_feed_word(token, params, &tracker, &flags.entries) {
                    report_other_feed(token, number, findings, counts);
                    continue;
                }
                if let Some(feed) = described_feed(token, params, &flags, &tracker, &flags.entries)
                {
                    report_described_feed(token, feed, number, findings, counts);
                    continue;
                }
                if let Some(code) = thread_words::lead_of(token, &flags, codes) {
                    counts.lead += 1;
                    let text = thread_words::lead_text(strip(&token.text), &code);
                    findings.add(number, "info", text);
                    continue;
                }
                if second_feed_word(token, &flags, &tracker, &flags.entries) {
                    report_second_feed(token, number, findings, counts);
                    continue;
                }
                if !feed_word(token, params) {
                    continue;
                }
                if flags.f_not_feed {
                    // A dwell block: its F is a time, not scaled and not counted.
                    counts.dwell += 1;
                    continue;
                }
                if let Some(owner) = flags.own_word_of(index, place) {
                    // B1: the feed of a function written behind it in the block.
                    report_function_feed(token, owner, &tracker, number, findings, counts);
                    continue;
                }
                if let Some(data_code) = &flags.data_code {
                    // `wordsAreData`: an argument of the call or a value the block writes.
                    counts.data += 1;
                    findings.add(
                        number,
                        "info",
                        format!(
                            "{} is an argument or a data value of {}, not a feed rate of this \
                             program, so it is left as written.",
                            strip(&token.text),
                            data_code
                        ),
                    );
                    continue;
                }
                if !selected {
                    let lead = flags.pitch_feed || flags.pitch_feed_ambiguous;
                    if let Some(code) = unknown.as_ref().filter(|_| !lead) {
                        unknown_around.push((code.clone(), number));
                    }
                    continue;
                }
                counts.total += 1;
                if let Some(carried) = carriers.get(&(index, token.start)) {
                    report_carried(token, carried, "is", number, findings, counts);
                    continue;
                }
                let behind = behind.contains(&place);
                let place = (index, token.start);
                let mark = taps.marks.get(&place);
                let iso = program.iso.as_ref();
                let iso = iso.filter(|_| taps.at_iso.contains(&place) && token.value.is_some());
                // A feed that stays as written for another reason (the option for its feed mode is
                // off, it is a lead of its own) is listed with that reason.
                let scaled = (mark.is_some() || iso.is_some() || behind) && {
                    let mut findings = Findings::new(MAX_FINDINGS);
                    let (findings, counts) = (&mut findings, &mut Counts::default());
                    let reading = &mut reading.clone();
                    scale_token(token, &scene, reading, number, findings, counts)?.is_some()
                };
                match (mark, iso) {
                    (Some(mark), _) if scaled => {
                        let call = mark.source == Source::Modal && starts_like_a_name(&mark.code);
                        if call && matches!(mark.how, How::Block | How::InForce) {
                            let carried = (mark.code.clone(), mark.line, "in-force");
                            report_carried(token, &carried, mark.is(), number, findings, counts);
                        } else {
                            report_tap_feed(token, mark, number, findings, counts);
                        }
                        continue;
                    }
                    (None, Some(iso)) if scaled => {
                        report_before_iso(token, iso, number, findings, counts);
                        continue;
                    }
                    (None, None) if scaled => {
                        counts.unread += 1;
                        findings.add(number, "warning", unread::behind_text(strip(&token.text)));
                        continue;
                    }
                    _ => {}
                }
                if let Some(edit) = scale_token(token, &scene, reading, number, findings, counts)? {
                    if selected {
                        changed.insert(place, (token.text.to_string(), number));
                    }
                    edits.push(edit);
                }
            }

            // A cycle written as a call: its feeds are arguments, listed and never scaled.
            for token in tokens {
                let address = match nonempty(&token.address) {
                    Some(address) if token.kind == Kind::Call => address,
                    _ => continue,
                };
                if let Some(entry) = tracker.entry(address) {
                    list_call_feeds(entry, token, number, findings, counts);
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

    let named = Named {
        word: "F",
        what: "feed",
        done: "scaled",
    };
    outside::report(&taps.outside, &changed, named, &mut findings);
    if !unknown_around.is_empty() && !changed.is_empty() {
        // The whole program gets a finding at the block of the code (R10).
        let mut lines: Vec<i64> = changed.values().map(|(_, line)| *line).collect();
        lines.sort_unstable();
        let around: Vec<_> = unknown_around.iter().collect();
        let in_force = InForce::read(cp, codes, &program.lines, program.first);
        if let Some((code, line)) = in_force.leads_from(&around, &lines) {
            findings.add_kept(
                lines[0],
                "warning",
                format!(
                    "The block on line {line}, which is not selected, writes an F with {code}, a \
                     code gEdit does not know. If {code} is a cycle of the machine builder that is \
                     still in force here, an F can be the lead of a thread and not a feed rate: \
                     check the feeds this run scaled."
                ),
            );
        }
    }
    if counts.whole > 0 {
        let decimals = match params.decimals {
            Decimals::Count(count) => count,
            Decimals::Keep => 0,
        };
        findings.add_kept(
            counts.whole_line,
            "info",
            format!(
                "{} without a decimal point: rounded whole rather than to {} decimals, \
                 because in this dialect the point changes the value.",
                count_text(counts.whole, "feed rate", None),
                decimals
            ),
        );
    }
    if let Some(assumed) = &reading.assumed_feed {
        // The code can stand above the selection.
        let effect = "the limits are compared with feeds in {other}";
        findings.add_kept(
            assumed.code_line.max(base_line),
            "info",
            assumed.text(effect),
        );
    }

    Ok((out.join("\n"), counts, findings))
}

/// The one-line message the status bar shows.
fn summary(counts: &Counts, findings: &Findings, params: &Params, reading: &Reading) -> String {
    let percent = trim(&params.percent);
    let base = if counts.total == 0 {
        "No feed rates found".to_string()
    } else if counts.changed == 0 {
        "No feed rate was changed".to_string()
    } else if counts.changed == counts.total {
        format!(
            "Scaled {} to {} %",
            count_text(counts.changed, "feed rate", None),
            percent
        )
    } else {
        format!(
            "Scaled {} of {} feed rates to {} %",
            thousands(counts.changed),
            thousands(counts.total),
            percent
        )
    };

    let mut parts: Vec<String> = Vec::new();
    for (reason, text) in [
        ("pitch", "left as a thread pitch"),
        (
            "thread",
            "left in a thread block whose lead is written elsewhere",
        ),
        (
            "range",
            "left because a profile-range cycle names no range and no machine confirms the dialect",
        ),
        (
            "ambiguous",
            "left because the code means a threading cycle somewhere else",
        ),
        ("unknown", "left under a code the database does not know"),
        ("unreadable", "left because the value cannot be read"),
        ("value", "left as a variable or an expression"),
        ("stored", "left as a stored feed number"),
        ("mode", "left in another feed mode"),
    ] {
        let count = counts.skipped_for(reason);
        if count > 0 {
            parts.push(format!("{} {}", thousands(count), text));
        }
    }
    if counts.zero > 0 {
        parts.push(format!(
            "{} not scaled (would become zero)",
            thousands(counts.zero)
        ));
    }
    if counts.nonpositive > 0 {
        parts.push(format!(
            "{} left as written (zero or negative)",
            thousands(counts.nonpositive)
        ));
    }
    if counts.filtered > 0 {
        parts.push(format!(
            "{} left by the value filter",
            thousands(counts.filtered)
        ));
    }
    if counts.filter_unknown > 0 {
        parts.push(format!(
            "{} left because the value filter cannot be compared with {}",
            thousands(counts.filter_unknown),
            if counts.filter_unknown == 1 {
                "it"
            } else {
                "them"
            }
        ));
    }
    if counts.same > 0 {
        parts.push(format!(
            "{} already written that way",
            thousands(counts.same)
        ));
    }
    if counts.clamped > 0 {
        parts.push(format!("{} clamped to a limit", thousands(counts.clamped)));
    }
    if counts.rounded > 0 {
        parts.push(format!(
            "{} rounded to the decimals it was written with",
            thousands(counts.rounded)
        ));
    }
    if counts.whole > 0 {
        parts.push(format!("{} kept whole", thousands(counts.whole)));
    }
    if counts.cycle > 0 {
        parts.push(format!(
            "{} left unchanged",
            count_text(counts.cycle, "cycle feed", None)
        ));
    }
    if counts.carried > 0 {
        parts.push(format!(
            "{} left as the possible lead of a tapping cycle",
            thousands(counts.carried)
        ));
    }
    if counts.tap > 0 {
        parts.push(format!(
            "{} left as written",
            count_text(counts.tap, "feed of a tap", Some("feeds of taps"))
        ));
    }
    if counts.lead > 0 {
        parts.push(format!(
            "{} left as written",
            count_text(
                counts.lead,
                "thread lead under E",
                Some("thread leads under E")
            )
        ));
    }
    if counts.thread_kept > 0 {
        parts.push(format!(
            "{} left as written",
            count_text(
                counts.thread_kept,
                "feed at a thread",
                Some("feeds at threads")
            )
        ));
    }
    if counts.before_iso > 0 {
        parts.push(format!(
            "{} left as written because of the ISO part below",
            count_text(counts.before_iso, "feed", None)
        ));
    }
    if counts.other > 0 {
        parts.push(format!(
            "{} left as written ({})",
            count_text(
                counts.other,
                "feed under an address of its own",
                Some("feeds under addresses of their own")
            ),
            counts.other_addresses.join(", ")
        ));
    }
    if counts.dwell > 0 {
        parts.push(format!(
            "{} left as written",
            count_text(counts.dwell, "dwell time", None)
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
    if counts.function > 0 {
        parts.push(format!(
            "{} left as written",
            count_text(
                counts.function,
                "feed of a function",
                Some("feeds of functions")
            )
        ));
    }
    if counts.unread > 0 {
        parts.push(format!(
            "{} left as written because gEdit does not read the whole block",
            count_text(counts.unread, "word", None)
        ));
    }
    if counts.unresolved > 0 {
        parts.push(format!(
            "{} scaled without a limit check",
            thousands(counts.unresolved)
        ));
    }
    if counts.other_unit > 0 {
        parts.push(format!(
            "{} scaled without the limits, which are for feeds {}",
            thousands(counts.other_unit),
            limit_text(params.limit_class)
        ));
    }

    // Which machine the run read the program with; a run that found no feed says nothing.
    let mut message = base;
    if !parts.is_empty() {
        message.push_str("; ");
        message.push_str(&parts.join(", "));
    }
    message.push('.');
    if counts.total > 0 {
        message.push(' ');
        message.push_str(&reading.note());
    }
    if let Some(left_out) = findings.left_out("notes") {
        message.push(' ');
        message.push_str(&left_out);
    }
    message
}

/// Runs Scale feed rates over `lines` (the input, split at `\n`) with the script context
/// `context`, and answers what `scale_feed.py` writes.
pub fn run(context: &Json, lines: &[String]) -> Outcome {
    let setup = match run::prepare(SCRIPT, context, lines, |values, profile, _| {
        Params::new(values, profile)
    }) {
        Ok(setup) => setup,
        Err(outcome) => return outcome,
    };
    if let Some(refused) = setup.unclosed_refusal("") {
        return Outcome::ok(&refused);
    }
    let (profile, codes, params, scope) =
        (setup.profile, &setup.codes, &setup.params, &setup.scope);
    let mut reading = Reading::new(context, profile, codes);
    let below = run::following_lines(context);
    let program = run::whole_program(context, scope, lines, below.as_deref());
    let (text, counts, findings) = match walk(
        &program,
        &setup.cp,
        codes,
        params,
        &mut reading,
        scope.fragment,
    ) {
        Ok(done) => done,
        // Where Python raises (a number format the profile got wrong), this run refuses.
        Err(error) => return Outcome::refused(&format!("{}: {}", SCRIPT, error)),
    };
    let message = summary(&counts, &findings, params, &reading);
    let listed: Vec<Json> = findings
        .in_line_order()
        .iter()
        .map(Finding::to_json)
        .collect();
    let payload = script::envelope(&text, Some(&message), Some(&listed));
    Outcome::ok(&run::say_open_ahead(setup.unclosed_data(), lines, payload))
}
