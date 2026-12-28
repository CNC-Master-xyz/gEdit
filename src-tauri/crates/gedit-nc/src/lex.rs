//! The lexer: profiles, tokens and numbers. The Rust twin of `_nc_lex.py`.
//!
//! Everything that answers "what does this line *say*": the token model, the compiled
//! profile, the tokenizer, comment masking, block numbers, and decimal-string number
//! parsing and formatting. It follows `_nc_lex.py` function by function (the names are the
//! same without the leading underscore), which in turn mirrors
//! `src/lib/core/nc/tokenizer.ts`; the three are checked against the same goldens in
//! `tests/fixtures/tokens/`.
//!
//! Two things differ from the Python on purpose, and neither changes a token:
//!
//! * there is no whole-line fast path (`_tokenize_fast`, `mask_lead_pattern` as a regular
//!   expression). It is a shortcut that gives exactly the tokens of the character loop, and
//!   the loop is fast enough here;
//! * a line is a slice of `char`, so an offset is a code point index, as in Python.

use std::collections::{HashMap, HashSet};

use crate::decimal::Decimal;
use crate::json::{Json, Obj};
use crate::re::{Flags, Regex};

// ---------------------------------------------------------------------------
// Token model
// ---------------------------------------------------------------------------

/// A number exactly as it was written.
///
/// `-10.` is `sign = "-"`, `int_part = "10"`, `frac_part = Some("")`, `has_point = true`;
/// `.5` is `int_part = ""`, `frac_part = Some("5")`; `10` is `frac_part = None`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NumericLiteral {
    pub raw: String,
    /// `"+"`, `"-"` or `""`.
    pub sign: String,
    pub int_part: String,
    pub frac_part: Option<String>,
    pub has_point: bool,
}

/// What a token is. The names are the ones the TypeScript and Python sides use.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    BlockNumber,
    Skip,
    Word,
    Keyword,
    Comment,
    String,
    Variable,
    Expression,
    Operator,
    Continuation,
    ProgramMarker,
    Label,
    Call,
    Text,
    Whitespace,
    Unknown,
}

/// The token kinds that stand in front of a block's first word without being one.
pub const LEAD_KINDS: [Kind; 6] = [
    Kind::Whitespace,
    Kind::BlockNumber,
    Kind::Skip,
    Kind::Comment,
    Kind::Continuation,
    Kind::Label,
];

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::BlockNumber => "blockNumber",
            Kind::Skip => "skip",
            Kind::Word => "word",
            Kind::Keyword => "keyword",
            Kind::Comment => "comment",
            Kind::String => "string",
            Kind::Variable => "variable",
            Kind::Expression => "expression",
            Kind::Operator => "operator",
            Kind::Continuation => "continuation",
            Kind::ProgramMarker => "programMarker",
            Kind::Label => "label",
            Kind::Call => "call",
            Kind::Text => "text",
            Kind::Whitespace => "whitespace",
            Kind::Unknown => "unknown",
        }
    }
}

/// One token of a block. `start` and `end` are offsets into the line in characters,
/// `start` inclusive and `end` exclusive. See `Token` in `_nc_lex.py` for the fields.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    pub kind: Kind,
    pub start: usize,
    pub end: usize,
    pub text: String,
    pub address: Option<String>,
    pub value_text: Option<String>,
    pub value: Option<NumericLiteral>,
    pub incremental: bool,
    pub index: Option<String>,
    /// D7.7 (`syntax.blockNumber.targetMark`): what stands behind the digits of a block number
    /// that is a jump target, blanks in front of the mark included (`:` for `N90:`).
    pub mark: Option<String>,
}

/// What one line hands to the next: Klartext's `~` continuation, and D7.7 whether the line
/// stands in a comment over several lines.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LineState {
    pub continuation: bool,
    /// D7.7 (`syntax.blockComment`): the line stands in a comment over several lines (Fagor
    /// `#COMMENT BEGIN` ... `#COMMENT END`).
    pub comment: bool,
    /// 5h-41 (`syntax.bracketNames`): the line before ended with the continuation marker between
    /// the brackets of a pattern (Klartext `POS1 (X+25 ~`), so a `)` ends a word here.
    pub in_brackets: bool,
}

// ---------------------------------------------------------------------------
// Characters
// ---------------------------------------------------------------------------

/// How long a sequence name is behind the prefix when the profile does not say.
const SEQUENCE_NAME_LENGTH: usize = 4;

/// The longest identifier an indexed assignment (`LIMS[2]=`) may have.
const MAX_INDEXED_NAME: usize = 64;

/// Operators, minus whatever the profile uses to delimit a comment.
const OPERATOR_CHARS: &str = "=+-*/^%:<>|&,()!;";

/// Characters that may stand between two tokens.
fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\x0b' | '\x0c' | '\u{a0}')
}

fn is_digit(c: char) -> bool {
    c.is_ascii_digit()
}

fn is_letter(c: char) -> bool {
    c.is_ascii_alphabetic()
}

fn to_upper(c: char) -> char {
    c.to_ascii_uppercase()
}

/// What Python's `str.isspace` is true for: `str.strip()` and an `\s` without `re.ASCII`.
pub(crate) fn py_isspace(c: char) -> bool {
    c.is_whitespace() || ('\x1c'..='\x1f').contains(&c)
}

/// `text.strip()`.
pub(crate) fn py_strip(text: &str) -> &str {
    text.trim_matches(py_isspace)
}

fn text_of(line: &[char], start: usize, end: usize) -> String {
    line[start..end].iter().collect()
}

/// `text.upper()` unless the profile is case sensitive.
fn fold(text: String, case_sensitive: bool) -> String {
    if case_sensitive {
        text
    } else {
        text.to_uppercase()
    }
}

// ---------------------------------------------------------------------------
// The scanner's view of a profile
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct CommentMarker {
    start: Vec<char>,
    end: Option<Vec<char>>,
    code: char,
}

/// Upper case, one space between the parts; this is what a token reports as `address`.
#[derive(Clone, Debug)]
struct KeywordEntry {
    canonical: String,
    parts: Vec<Vec<char>>,
    /// A one-letter keyword (`L`, `C`) needs whitespace or the line end behind it.
    single: bool,
    /// [`is_address_and_variable`]: with a digit directly behind it, it is a word (`SQ5`),
    /// except behind an operator, where a formula goes on (`Q3=SQ10+SQ20`).
    address_and_variable: bool,
}

#[derive(Clone, Debug)]
struct Skip {
    codes: Vec<char>,
    before: bool,
    after: bool,
    levels: bool,
}

/// Everything the scanner needs from a profile, derived once per compiled profile
/// (`_LexSpec`).
#[derive(Clone, Debug)]
struct LexSpec {
    packed: bool,
    case_sensitive: bool,
    comments: Vec<CommentMarker>,
    strings: bool,
    leading_integer: bool,
    block_number_prefixes: Vec<Vec<char>>,
    block_number_starts: Vec<Vec<char>>,
    skip: Option<Skip>,
    keywords: HashMap<char, Vec<KeywordEntry>>,
    variables: Option<Regex>,
    variable_lead: Option<char>,
    continuation: Option<Regex>,
    section_heading: Option<Regex>,
    program_start: Vec<Regex>,
    incremental: Option<char>,
    decimal_point: char,
    decimal_point_alt: Option<char>,
    operators: HashSet<char>,
    tape_marker: bool,
    colon_program: bool,
    sequence_names: bool,
    /// `syntax.sequenceNameLength`: the most characters a name has behind the prefix.
    sequence_name_length: usize,
    labels: Option<Regex>,
    header: Option<Regex>,
    system_variables: Option<Regex>,
    assignment: Option<Regex>,
    calls: bool,
    assignment_index: bool,
    exponent: Vec<char>,
    names: Option<Regex>,
    symbol_addresses: HashSet<char>,
    program_names: Option<Regex>,
    program_name_lead: Option<char>,
    /// `mask_comments`'s whole-line shortcut: every character that can start a span the mask
    /// changes. `None` when `program_names` has no literal lead character, and the shortcut
    /// is unsafe (`_LexSpec.mask_lead_pattern`).
    mask_leads: Option<HashSet<char>>,
    free_text: Vec<Regex>,
    colon_words: Vec<Vec<char>>,
    /// 5h-41 `syntax.bracketNames`: the names of a pattern (`POS1 (X+25 …)`).
    bracket_names: HashSet<String>,
    call_after: HashSet<String>,
    call_pattern: Option<Regex>,
    label_after: HashSet<String>,
    declare_after: HashSet<String>,
    plain_text_run: usize,
    /// `syntax.longAddresses` and `syntax.extraAxisNames`, longest first.
    long_names: Vec<LongName>,
    /// The first characters of the long names, both cases unless case sensitive.
    long_name_leads: HashSet<char>,
    /// D7.7 `syntax.blockComment`: the statements that open and close a comment over several lines.
    block_comment: Option<(Regex, Regex)>,
    /// D7.7 `syntax.statements`; asked only at a character that is no letter, digit or blank.
    statements: Option<Regex>,
    /// D7.7 `syntax.codeSuffix`: its letter in upper case, and the pattern from the point on.
    code_suffix: Option<(char, Regex)>,
    /// D7.7 `syntax.stringEscape`.
    string_escape: Option<char>,
    /// D7.7 `syntax.blockNumber.targetMark`.
    target_mark: Option<char>,
    /// 5d-31 `syntax.blockStartWords` and the first word of every keyword, upper case unless case
    /// sensitive: the words a block may begin with. A block that begins with other letters is not
    /// read. `None` when the profile has no such list.
    block_start_words: Option<HashSet<String>>,
}

/// A name of more than one character a word may start with.
#[derive(Clone, Debug)]
struct LongName {
    /// As the line is compared: upper case unless the profile is case sensitive.
    key: Vec<char>,
    /// As listed in the profile.
    name: String,
    /// An extra axis of the machine: its value has to be a number written straight behind it.
    axis: bool,
}

/// The compiled patterns of a profile, under the names the Python side files them
/// (`CompiledProfile.patterns`).
#[derive(Clone, Debug, Default)]
pub struct Patterns {
    /// `(regex, weight)`; the weight as the profile wrote it.
    pub detect_content: Vec<(Regex, Json)>,
    pub detect_vetoes: Vec<Regex>,
    pub section_heading: Option<Regex>,
    pub continuation: Option<Regex>,
    pub continuation_start: Option<Regex>,
    pub variables: Option<Regex>,
    pub assignment: Option<Regex>,
    pub labels: Option<Regex>,
    pub system_variables: Option<Regex>,
    pub header: Option<Regex>,
    pub names: Option<Regex>,
    pub program_names: Option<Regex>,
    pub free_text: Vec<Regex>,
    /// D7.7 `syntax.blockComment`: `(start, end)`.
    pub block_comment: Option<(Regex, Regex)>,
    /// D7.7 `syntax.statements`.
    pub statements: Option<Regex>,
    /// D7.7 `syntax.codeSuffix.pattern`.
    pub code_suffix: Option<Regex>,
    pub call_targets: Option<Regex>,
    pub tool_trigger: Option<Regex>,
    /// `toolCall.next`: the word of a tool change that selects the tool after this one.
    pub tool_next: Option<Regex>,
    pub tool_ignore: Option<Regex>,
    /// `toolCall.unsettled`: a trigger line whose tool word gEdit cannot say the meaning of.
    pub tool_unsettled: Option<Regex>,
    /// `toolCall.putsAway`: a line that takes the tool away (Okuma `TD=0 M423`).
    pub tool_puts_away: Option<Regex>,
    pub tool: Option<Regex>,
    pub program_start: Vec<Regex>,
    pub program_end: Vec<Regex>,
    /// `(kind, regex)`, in order; the first match wins.
    pub outline: Vec<(Json, Regex)>,
    /// `(trigger, addresses)`.
    pub references: Vec<(Regex, Vec<String>)>,
    pub comment_filter: Option<Regex>,
}

/// A profile with its patterns compiled once (`CompiledProfile`).
#[derive(Clone, Debug)]
pub struct CompiledProfile {
    /// The raw profile out of the context.
    pub profile: Json,
    /// False when the profile sets `syntax.caseSensitive`.
    pub ignore_case: bool,
    pub patterns: Patterns,
    /// `syntax.keywords` upper-cased and sorted longest first.
    pub keywords: Vec<String>,
    spec: LexSpec,
}

// ---------------------------------------------------------------------------
// Profiles
// ---------------------------------------------------------------------------

fn compile_pattern(pattern: &Json, path: &str, flags: Flags) -> Result<Regex, String> {
    let source = match pattern.as_str() {
        Some(source) => source,
        None => return Err(format!("{}: a pattern is required", path)),
    };
    Regex::new(source, flags).map_err(|error| format!("{}: {}", path, error))
}

fn compile_optional(pattern: &Json, path: &str, flags: Flags) -> Result<Option<Regex>, String> {
    if pattern.is_null() {
        Ok(None)
    } else {
        compile_pattern(pattern, path, flags).map(Some)
    }
}

fn compile_list(patterns: &Json, path: &str, flags: Flags) -> Result<Vec<Regex>, String> {
    let mut out = Vec::new();
    for (i, pattern) in patterns.items().iter().enumerate() {
        out.push(compile_pattern(
            pattern,
            &format!("{}[{}]", path, i),
            flags,
        )?);
    }
    Ok(out)
}

/// Upper-cased, de-duplicated and longest first, so `TOOL CALL` beats `TOOL`.
fn compile_keywords(keywords: &Json) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    for keyword in keywords.items() {
        if let Some(text) = keyword.as_str() {
            let stripped = py_strip(text);
            if !stripped.is_empty() {
                let upper = stripped.to_uppercase();
                if !seen.contains(&upper) {
                    seen.push(upper);
                }
            }
        }
    }
    seen.sort_by(|a, b| {
        b.chars()
            .count()
            .cmp(&a.chars().count())
            .then_with(|| a.cmp(b))
    });
    seen
}

/// The parts of a keyword: split at white space (`re.split(r"\s+", …)`), the empty ones dropped.
fn keyword_parts(keyword: &str) -> Vec<String> {
    keyword
        .split(py_isspace)
        .filter(|part| !part.is_empty())
        .map(str::to_string)
        .collect()
}

/// A keyword list as the keyword tokens report it: upper case, one blank between the parts.
fn canonical_keywords(value: &Json) -> HashSet<String> {
    let mut out = HashSet::new();
    for entry in value.items() {
        if let Some(text) = entry.as_str() {
            let parts = keyword_parts(text);
            if !parts.is_empty() {
                out.insert(parts.join(" ").to_uppercase());
            }
        }
    }
    out
}

/// Compiles every pattern of `profile` once.
///
/// The error names the JSON path of the field (`outline[2].pattern`), so the message points
/// at the profile and not at the program. The wording behind the path is this crate's, not
/// Python's `re.error`.
pub fn compile_profile(profile: &Json) -> Result<CompiledProfile, String> {
    let profile = if profile.as_obj().is_some() {
        profile.clone()
    } else {
        Json::Obj(Obj::new())
    };
    let syntax = profile.get("syntax");
    let ignore_case = !syntax.get("caseSensitive").is_true();
    let flags = Flags {
        ignore_case,
        ecma: true,
    };

    let detect = profile.get("detect");
    let tool_call = profile.get("toolCall");
    let program = profile.get("program");
    let numbering = profile.get("numbering");
    let tool_list = profile.get("toolList");

    let mut patterns = Patterns::default();
    for (i, rule) in detect.get("content").items().iter().enumerate() {
        let regex = compile_pattern(
            rule.get("pattern"),
            &format!("detect.content[{}].pattern", i),
            flags,
        )?;
        let weight = match rule.get("weight") {
            Json::Int(_) | Json::Float(_) | Json::Bool(_) => rule.get("weight").clone(),
            _ => Json::Int(0),
        };
        patterns.detect_content.push((regex, weight));
    }
    for (i, source) in detect.get("vetoes").items().iter().enumerate() {
        patterns.detect_vetoes.push(compile_pattern(
            source,
            &format!("detect.vetoes[{}]", i),
            flags,
        )?);
    }
    for (i, rule) in profile.get("outline").items().iter().enumerate() {
        let regex = compile_pattern(
            rule.get("pattern"),
            &format!("outline[{}].pattern", i),
            flags,
        )?;
        patterns.outline.push((rule.get("kind").clone(), regex));
    }
    for (i, rule) in numbering.get("references").items().iter().enumerate() {
        let trigger = compile_pattern(
            rule.get("trigger"),
            &format!("numbering.references[{}].trigger", i),
            flags,
        )?;
        let addresses = rule
            .get("addresses")
            .items()
            .iter()
            .filter_map(|a| a.as_str().map(str::to_string))
            .collect();
        patterns.references.push((trigger, addresses));
    }

    patterns.section_heading =
        compile_optional(syntax.get("sectionHeading"), "syntax.sectionHeading", flags)?;
    patterns.continuation =
        compile_optional(syntax.get("continuation"), "syntax.continuation", flags)?;
    patterns.continuation_start = compile_optional(
        syntax.get("continuationStart"),
        "syntax.continuationStart",
        flags,
    )?;
    patterns.variables = compile_optional(syntax.get("variables"), "syntax.variables", flags)?;
    patterns.assignment = compile_optional(syntax.get("assignment"), "syntax.assignment", flags)?;
    patterns.labels = compile_optional(syntax.get("labels"), "syntax.labels", flags)?;
    patterns.system_variables = compile_optional(
        syntax.get("systemVariables"),
        "syntax.systemVariables",
        flags,
    )?;
    patterns.header = compile_optional(syntax.get("header"), "syntax.header", flags)?;
    patterns.names = compile_optional(syntax.get("names"), "syntax.names", flags)?;
    patterns.program_names =
        compile_optional(syntax.get("programNames"), "syntax.programNames", flags)?;
    patterns.free_text = compile_list(syntax.get("freeText"), "syntax.freeText", flags)?;
    patterns.block_comment = if syntax.get("blockComment").is_null() {
        None
    } else {
        let mark = |side: &str| {
            compile_pattern(
                syntax.get("blockComment").get(side),
                &format!("syntax.blockComment.{}", side),
                flags,
            )
        };
        Some((mark("start")?, mark("end")?))
    };
    patterns.statements = compile_optional(syntax.get("statements"), "syntax.statements", flags)?;
    patterns.code_suffix = if syntax.get("codeSuffix").is_null() {
        None
    } else {
        Some(compile_pattern(
            syntax.get("codeSuffix").get("pattern"),
            "syntax.codeSuffix.pattern",
            flags,
        )?)
    };
    patterns.call_targets = if syntax.get("callTargets").is_null() {
        None
    } else {
        Some(compile_pattern(
            syntax.get("callTargets").get("pattern"),
            "syntax.callTargets.pattern",
            flags,
        )?)
    };
    patterns.tool_trigger = Some(compile_pattern(
        tool_call.get("trigger"),
        "toolCall.trigger",
        flags,
    )?);
    patterns.tool_ignore = compile_optional(tool_call.get("ignore"), "toolCall.ignore", flags)?;
    patterns.tool_puts_away =
        compile_optional(tool_call.get("putsAway"), "toolCall.putsAway", flags)?;
    patterns.tool_unsettled =
        compile_optional(tool_call.get("unsettled"), "toolCall.unsettled", flags)?;
    patterns.tool_next = compile_optional(tool_call.get("next"), "toolCall.next", flags)?;
    patterns.tool = Some(compile_pattern(
        tool_call.get("tool"),
        "toolCall.tool",
        flags,
    )?);
    patterns.program_start = compile_list(program.get("start"), "program.start", flags)?;
    patterns.program_end = compile_list(program.get("end"), "program.end", flags)?;
    patterns.comment_filter = compile_optional(
        tool_list.get("commentFilter"),
        "toolList.commentFilter",
        flags,
    )?;

    let keywords = compile_keywords(syntax.get("keywords"));
    let spec = build_spec(&profile, &patterns, &keywords);
    Ok(CompiledProfile {
        profile,
        ignore_case,
        patterns,
        keywords,
        spec,
    })
}

/// The first character of a pattern when it is a literal, so it can lead the scan
/// (`_LITERAL_LEAD`).
fn literal_lead(pattern: &Json) -> Option<char> {
    let first = pattern.as_str()?.chars().next()?;
    if "\\^$.|?*+()[]{}".contains(first) {
        None
    } else {
        Some(first)
    }
}

/// True for a keyword that is an address of the profile with the letters of a variable behind
/// it, so that a digit directly behind it makes it that word: Heidenhain DIN/ISO `SQ5` is the
/// speed in Q5, `SQ 5` the square of 5, and so is `SQ5` behind an operator. Packed profiles only (`isAddressAndVariable` in
/// `core/nc/tokenizer.ts`).
fn is_address_and_variable(keyword: &str, profile: &Json, patterns: &Patterns) -> bool {
    let (Some(first), Some(variables)) = (keyword.chars().next(), patterns.variables.as_ref())
    else {
        return false;
    };
    if profile.get("syntax").get("wordSeparatorRequired").is_true() {
        return false;
    }
    let addresses = profile.get("addresses");
    let is_first = |address: &Json| {
        address
            .as_str()
            .is_some_and(|text| text.to_uppercase() == first.to_uppercase().to_string())
    };
    let known = ["tool", "feed", "spindle"]
        .iter()
        .any(|key| is_first(addresses.get(key)))
        || ["axes", "arcCenter"]
            .iter()
            .any(|key| addresses.get(key).items().iter().any(is_first));
    if !known {
        return false;
    }
    let mut rest: Vec<char> = keyword.chars().skip(1).collect();
    if rest.is_empty() {
        return false;
    }
    rest.push('1');
    variables
        .search(&rest)
        .is_some_and(|found| found.start() == 0 && found.end() == rest.len())
}

fn build_spec(profile: &Json, patterns: &Patterns, compiled_keywords: &[String]) -> LexSpec {
    let syntax = profile.get("syntax");
    let case_sensitive = syntax.get("caseSensitive").is_true();

    let mut comments: Vec<CommentMarker> = Vec::new();
    for raw in syntax.get("comments").items() {
        let start = match raw.get("start").as_str() {
            Some(start) if !start.is_empty() => start,
            _ => continue,
        };
        let end = raw.get("end").as_str().filter(|end| !end.is_empty());
        let start: Vec<char> = start.chars().collect();
        comments.push(CommentMarker {
            code: to_upper(start[0]),
            start,
            end: end.map(|e| e.chars().collect()),
        });
    }

    let mut keywords: HashMap<char, Vec<KeywordEntry>> = HashMap::new();
    for keyword in compiled_keywords {
        let parts = keyword_parts(keyword);
        if parts.is_empty() {
            continue;
        }
        let entry = KeywordEntry {
            canonical: parts.join(" "),
            parts: parts.iter().map(|part| part.chars().collect()).collect(),
            single: keyword.chars().count() == 1,
            address_and_variable: is_address_and_variable(keyword, profile, patterns),
        };
        keywords
            .entry(to_upper(keyword.chars().next().unwrap()))
            .or_default()
            .push(entry);
    }

    let block_skip = syntax.get("blockSkip");
    let position = match block_skip.get("position") {
        Json::Str(text) if !text.is_empty() => text.as_str(),
        _ => "either",
    };
    let skip = match block_skip.get("chars").as_str() {
        Some(chars) if !chars.is_empty() => Some(Skip {
            codes: chars.chars().collect(),
            before: position == "before-number" || position == "either",
            after: position == "after-number" || position == "either",
            levels: block_skip.get("levels").is_true(),
        }),
        _ => None,
    };

    let comment_leads: HashSet<char> = comments.iter().map(|marker| marker.code).collect();
    let mut operators: HashSet<char> = HashSet::new();
    for c in OPERATOR_CHARS.chars() {
        let delimits = comments.iter().any(|marker| {
            marker.start[0] == c || marker.end.as_ref().is_some_and(|end| end[0] == c)
        });
        if !delimits {
            operators.insert(c);
        }
    }

    let variable_lead = literal_lead(syntax.get("variables"));

    let block_number = syntax.get("blockNumber");
    let mut prefixes: Vec<Vec<char>> = Vec::new();
    if let Some(prefix) = block_number
        .get("prefix")
        .as_str()
        .filter(|p| !p.is_empty())
    {
        prefixes.push(prefix.chars().collect());
    }
    for value in block_number.get("altPrefixes").items() {
        if let Some(prefix) = value.as_str().filter(|p| !p.is_empty()) {
            prefixes.push(prefix.chars().collect());
        }
    }

    let program_name_lead = literal_lead(syntax.get("programNames"));
    let has_program_names = syntax.get("programNames").as_str().is_some();

    let incremental = match syntax.get("incrementalPrefix").as_str() {
        Some(prefix) if prefix.chars().count() == 1 => {
            Some(to_upper(prefix.chars().next().unwrap()))
        }
        _ => None,
    };
    let decimal_point = match syntax.get("decimalSeparator").as_str() {
        Some(separator) if !separator.is_empty() => separator.chars().next().unwrap(),
        _ => '.',
    };
    let decimal_point_alt = match syntax.get("decimalSeparatorAlt").as_str() {
        Some(separator) if separator.chars().count() == 1 => separator.chars().next(),
        _ => None,
    };
    let skip_codes: HashSet<char> = skip
        .as_ref()
        .map(|s| s.codes.iter().copied().collect())
        .unwrap_or_default();

    let main_start: Option<Vec<char>> = match block_number.get("mainPrefix").as_str() {
        Some(prefix) if !prefix.is_empty() => {
            let prefix: Vec<char> = prefix.chars().collect();
            if prefixes.contains(&prefix) {
                None
            } else {
                Some(prefix)
            }
        }
        _ => None,
    };

    // `_build_mask_lead_pattern`: a comment marker's lead in both cases, `"` when the
    // profile has strings, the program-name lead exactly as it is written.
    let strings = syntax.get("strings").is_true();
    let mask_leads = if has_program_names && program_name_lead.is_none() {
        None
    } else {
        let mut leads: HashSet<char> = HashSet::new();
        for marker in &comments {
            leads.insert(marker.code);
            leads.insert(marker.code.to_ascii_lowercase());
        }
        if strings {
            leads.insert('"');
        }
        if has_program_names {
            leads.insert(program_name_lead.unwrap());
        }
        Some(leads)
    };

    // M12.5 (plan §7.16 #179).
    let mut colon_words: Vec<Vec<char>> = syntax
        .get("colonWords")
        .items()
        .iter()
        .filter_map(|name| name.as_str())
        .filter(|name| !name.is_empty())
        .map(|name| fold(name.to_string(), case_sensitive).chars().collect())
        .collect();
    colon_words.sort_by_key(|name: &Vec<char>| std::cmp::Reverse(name.len()));

    // 5h-41.
    let bracket_names: HashSet<String> = syntax
        .get("bracketNames")
        .items()
        .iter()
        .filter_map(|name| name.as_str())
        .map(|name| fold(name.to_string(), case_sensitive))
        .collect();

    let call_targets = syntax.get("callTargets");
    let call_after = canonical_keywords(call_targets.get("after"));
    let call_pattern = patterns.call_targets.clone();

    let mut starts = prefixes.clone();
    let colon_main = main_start
        .as_ref()
        .is_some_and(|prefix| prefix.len() == 1 && prefix[0] == ':');
    if let Some(prefix) = main_start {
        starts.push(prefix);
    }
    let leading_integer = block_number.get("mode").as_str() == Some("leading-integer");

    let packed = !syntax.get("wordSeparatorRequired").is_true();
    let mut long_names: Vec<LongName> = Vec::new();
    let is_long_address = |name: &str| {
        let bare = name.strip_suffix('_').unwrap_or(name);
        bare.chars().count() > 1
            && bare.starts_with(is_letter)
            && bare.chars().all(|c| is_letter(c) || is_digit(c))
    };
    let is_axis_name = |name: &str| !name.is_empty() && name.chars().all(is_letter);
    let mut add_long_names = |list: &Json, shape: &dyn Fn(&str) -> bool, axis: bool| {
        for name in list.items().iter().filter_map(Json::as_str) {
            if !shape(name) {
                continue;
            }
            let key: Vec<char> = fold(name.to_string(), case_sensitive).chars().collect();
            if long_names.iter().all(|known| known.key != key) {
                long_names.push(LongName {
                    key,
                    name: name.to_string(),
                    axis,
                });
            }
        }
    };
    if packed {
        add_long_names(syntax.get("longAddresses"), &is_long_address, false);
    }
    add_long_names(syntax.get("extraAxisNames"), &is_axis_name, true);
    long_names.sort_by_key(|long| std::cmp::Reverse(long.key.len()));
    let mut long_name_leads: HashSet<char> = HashSet::new();
    for long in &long_names {
        long_name_leads.insert(long.key[0]);
        if !case_sensitive {
            long_name_leads.insert(long.key[0].to_ascii_lowercase());
        }
    }

    let single_char = |value: &Json| match value.as_str() {
        Some(text) if text.chars().count() == 1 => text.chars().next(),
        _ => None,
    };

    LexSpec {
        block_comment: patterns.block_comment.clone(),
        statements: patterns.statements.clone(),
        code_suffix: match (
            single_char(syntax.get("codeSuffix").get("address")),
            &patterns.code_suffix,
        ) {
            (Some(address), Some(pattern)) => Some((to_upper(address), pattern.clone())),
            _ => None,
        },
        string_escape: if strings {
            single_char(syntax.get("stringEscape"))
        } else {
            None
        },
        target_mark: single_char(block_number.get("targetMark")),
        block_start_words: match syntax.get("blockStartWords") {
            Json::Arr(words) => Some(
                words
                    .iter()
                    .chain(syntax.get("keywords").items())
                    .filter_map(Json::as_str)
                    .filter_map(|word| word.split_whitespace().next())
                    .map(|word| fold(word.to_string(), case_sensitive))
                    .collect(),
            ),
            _ => None,
        },
        packed,
        case_sensitive,
        strings,
        leading_integer,
        block_number_prefixes: prefixes,
        block_number_starts: starts,
        skip,
        keywords,
        variables: patterns.variables.clone(),
        variable_lead,
        continuation: patterns.continuation.clone(),
        section_heading: patterns.section_heading.clone(),
        program_start: patterns.program_start.clone(),
        incremental,
        decimal_point,
        decimal_point_alt,
        operators,
        // M12.5: `syntax.tapeMarker: false` says the dialect has no tape (Klartext).
        tape_marker: !syntax.get("tapeMarker").is_false()
            && !comment_leads.contains(&'%')
            && !skip_codes.contains(&'%'),
        // A main block number with the prefix `:` (Sinumerik) is read before the program
        // marker is asked, and `:1234` is that block number there, not the punched-tape marker.
        colon_program: !leading_integer && !comment_leads.contains(&':') && !colon_main,
        sequence_names: syntax.get("sequenceNames").is_true(),
        sequence_name_length: match syntax.get("sequenceNameLength") {
            Json::Int(length) if *length > 0 => *length as usize,
            _ => SEQUENCE_NAME_LENGTH,
        },
        labels: patterns.labels.clone(),
        header: patterns.header.clone(),
        system_variables: patterns.system_variables.clone(),
        assignment: patterns.assignment.clone(),
        calls: syntax.get("calls").is_true(),
        assignment_index: syntax.get("assignmentIndex").is_true(),
        exponent: match syntax.get("exponentMarker").as_str() {
            Some(marker) => fold(marker.to_string(), case_sensitive).chars().collect(),
            None => Vec::new(),
        },
        names: patterns.names.clone(),
        symbol_addresses: syntax
            .get("symbolAddresses")
            .items()
            .iter()
            .filter_map(|mark| mark.as_str())
            .filter(|mark| mark.chars().count() == 1)
            .map(|mark| mark.chars().next().unwrap())
            .collect(),
        program_names: patterns.program_names.clone(),
        program_name_lead,
        mask_leads,
        free_text: patterns.free_text.clone(),
        colon_words,
        bracket_names,
        call_pattern: if call_after.is_empty() {
            None
        } else {
            call_pattern.clone()
        },
        call_after: if call_pattern.is_some() {
            call_after
        } else {
            HashSet::new()
        },
        label_after: canonical_keywords(syntax.get("labelAfter")),
        declare_after: canonical_keywords(syntax.get("declareAfter")),
        plain_text_run: match syntax.get("plainTextRun").as_int() {
            Some(run) if run >= 2 => run as usize,
            _ => 0,
        },
        comments,
        long_names,
        long_name_leads,
    }
}

// ---------------------------------------------------------------------------
// Tokenizing
// ---------------------------------------------------------------------------

/// Where `regex` matches at `p`: the end of the match, or `p` when it matches nothing there or
/// runs past `limit`.
fn match_end_at(regex: &Regex, line: &[char], p: usize, limit: usize) -> usize {
    match regex.match_at(line, p) {
        Some(m) if m.end() > p && m.end() <= limit => m.end(),
        _ => p,
    }
}

/// Compares `literal` against the line at `p`, honouring the profile's case rule.
fn match_literal(line: &[char], p: usize, literal: &[char], case_sensitive: bool) -> bool {
    if p + literal.len() > line.len() {
        return false;
    }
    for (i, want) in literal.iter().enumerate() {
        let a = line[p + i];
        if a == *want {
            continue;
        }
        if case_sensitive || to_upper(a) != to_upper(*want) {
            return false;
        }
    }
    true
}

/// The comment marker that starts at `p`, or `None`.
fn comment_at<'s>(line: &[char], p: usize, spec: &'s LexSpec) -> Option<&'s CommentMarker> {
    let code = to_upper(*line.get(p)?);
    spec.comments.iter().find(|marker| {
        marker.code == code && match_literal(line, p, &marker.start, spec.case_sensitive)
    })
}

/// Where the comment that starts at `p` ends (exclusive).
fn comment_end_at(
    line: &[char],
    p: usize,
    limit: usize,
    marker: &CommentMarker,
    spec: &LexSpec,
) -> usize {
    let end_marker = match &marker.end {
        None => {
            let mut end = limit;
            while end > p && is_space(line[end - 1]) {
                end -= 1;
            }
            return end;
        }
        Some(end_marker) => end_marker,
    };
    let mut i = p + marker.start.len();
    while i + end_marker.len() <= limit {
        if match_literal(line, i, end_marker, spec.case_sensitive) {
            return i + end_marker.len();
        }
        i += 1;
    }
    limit
}

/// Where the string that starts at `p` ends (exclusive); an unclosed one runs to `limit`.
fn string_end_at(line: &[char], p: usize, limit: usize, spec: &LexSpec) -> usize {
    for (i, c) in line.iter().enumerate().take(limit).skip(p + 1) {
        if *c != '"' {
            continue;
        }
        // D7.7 `syntax.stringEscape`: `"TOOL \"T1\" IS WORN"`. The last quote mark of the line
        // closes the string whatever stands in front of it, because a path may end in a backslash.
        if spec.string_escape == Some(line[i - 1]) && line[i + 1..].contains(&'"') {
            continue;
        }
        return i + 1;
    }
    limit
}

/// True for the first character of an identifier: a letter or `_`.
fn is_identifier_start(c: char) -> bool {
    is_letter(c) || c == '_'
}

/// True for a character that continues an identifier: a letter, a digit or `_`.
fn is_identifier_part(c: char) -> bool {
    is_letter(c) || is_digit(c) || c == '_'
}

/// End of the identifier at `p` (`CYCLE81`, `LOOP_A`), or `p` when there is none.
fn identifier_end_at(line: &[char], p: usize, limit: usize) -> usize {
    if p >= limit || !is_identifier_start(line[p]) {
        return p;
    }
    let mut i = p + 1;
    while i < limit && is_identifier_part(line[i]) {
        i += 1;
    }
    i
}

/// The first position at or behind `p` that is not whitespace, `limit` at the latest.
fn skip_space(line: &[char], p: usize, limit: usize) -> usize {
    let mut i = p;
    while i < limit && is_space(line[i]) {
        i += 1;
    }
    i
}

/// End of the name at `p` (`syntax.names`), or `p`.
fn name_end_at(line: &[char], p: usize, limit: usize, spec: &LexSpec) -> usize {
    let names = match &spec.names {
        Some(names) if p < limit => names,
        _ => return p,
    };
    match names.match_at(line, p) {
        Some(m) if m.end() != p => m.end().min(limit),
        _ => p,
    }
}

/// End of the run of letters at `p` (`p` when there is none).
fn letters_end_at(line: &[char], p: usize, limit: usize) -> usize {
    let mut i = p;
    while i < limit && is_letter(line[i]) {
        i += 1;
    }
    i
}

/// End of the letters at `p`, where a block begins, that make it a block gEdit does not read
/// (`syntax.blockStartWords`, 5d-31), or `p` when they do not: two letters or more, no known
/// word, and no address with its value (`FQ10` is `F` with Q10, `IX+5` an incremental X). Asked
/// where no keyword, no long address and no other rule of the profile has read the letters.
fn unknown_start_end_at(line: &[char], p: usize, limit: usize, spec: &LexSpec) -> usize {
    let Some(known) = &spec.block_start_words else {
        return p;
    };
    let end = letters_end_at(line, p, limit);
    if end - p < 2 {
        return p;
    }
    let named = end < line.len() && line[end] == '_';
    if !named && known.contains(&fold(text_of(line, p, end), spec.case_sensitive)) {
        return p;
    }
    if read_value(line, p + 1, limit, spec, false).is_some() {
        return p;
    }
    let incremental = end - p == 2 && Some(to_upper(line[p])) == spec.incremental;
    if incremental && read_value(line, end, limit, spec, false).is_some() {
        return p;
    }
    end
}

/// The words in `tokens`, in a block that is not read, are no words of it: `S500` there may be a
/// name. Each keeps its place and its text; values without an address, variables, strings,
/// keywords and the text of `syntax.freeText` stay what they are.
fn unread_words(tokens: &mut [Token]) {
    for token in tokens {
        if token.kind == Kind::Word && token.address.is_some() {
            token.kind = Kind::Unknown;
            token.address = None;
            token.value_text = None;
            token.value = None;
            token.incremental = false;
            token.index = None;
        }
    }
}

struct LongNameRead<'s> {
    long: &'s LongName,
    end: usize,
    value: Option<ValueRead>,
}

/// The long name at `p` (`longNameAt` in `tokenizer.ts`) with the value behind it: an extra
/// axis of the machine (P4h) with a number straight behind it, or a long address of a packed
/// dialect (D7.4), whose value may stand behind blanks, be a sign alone or be missing. The
/// longest name that fits wins; none starts behind a letter or `_`. A long address is not the
/// start of a longer run of letters, and one that ends in a digit takes no unsigned number
/// directly behind it (`DR20` is `DR` with 20).
fn long_name_at<'s>(
    line: &[char],
    p: usize,
    limit: usize,
    spec: &'s LexSpec,
) -> Option<LongNameRead<'s>> {
    if p > 0 {
        let before = line[p - 1];
        if is_letter(before) || before == '_' {
            return None;
        }
    }
    let starts_number = |at: usize| {
        at < limit
            && (is_digit(line[at])
                || line[at] == spec.decimal_point
                || spec.decimal_point_alt == Some(line[at]))
    };
    for long in &spec.long_names {
        let end = p + long.key.len();
        if end > limit || !match_literal(line, p, &long.key, spec.case_sensitive) {
            continue;
        }
        let next = (end < limit).then(|| line[end]);
        if long.axis {
            let signed = matches!(next, Some('+' | '-'));
            if !starts_number(end) && !(signed && starts_number(end + 1)) {
                continue;
            }
            if let Some(value) = read_value(line, end, limit, spec, false) {
                let value = Some(value);
                return Some(LongNameRead { long, end, value });
            }
            continue;
        }
        let numbered = is_digit(line[end - 1]);
        if numbered && starts_number(end) {
            continue;
        }
        let q = skip_space(line, end, limit);
        let value = read_value(line, q, limit, spec, q == end);
        if value.is_none() && !numbered && next.is_some_and(is_identifier_start) {
            continue;
        }
        return Some(LongNameRead { long, end, value });
    }
    None
}

struct ColonWord {
    name: String,
    end: usize,
    value: Option<ValueRead>,
    value_start: usize,
}

/// The colon word at `p` (`syntax.colonWords`, M12.5), or `None`.
fn colon_word_at(line: &[char], p: usize, limit: usize, spec: &LexSpec) -> Option<ColonWord> {
    if p > 0 && is_identifier_part(line[p - 1]) {
        return None;
    }
    for name in &spec.colon_words {
        let colon = p + name.len();
        if colon >= limit
            || line[colon] != ':'
            || !match_literal(line, p, name, spec.case_sensitive)
        {
            continue;
        }
        let value_start = colon + 1;
        let value = read_value(line, value_start, limit, spec, false);
        let end = match &value {
            Some(value) => value.end,
            None => letters_end_at(line, value_start, limit),
        };
        if end == value_start {
            continue;
        }
        if end < limit && !is_space(line[end]) && comment_at(line, end, spec).is_none() {
            continue;
        }
        return Some(ColonWord {
            name: name.iter().collect(),
            end,
            value,
            value_start,
        });
    }
    None
}

/// True when `c` starts the value of a word: `X10.`, `X.5`, `X-1`, `X#1`, `X[#1]`.
fn starts_value(c: char, spec: &LexSpec) -> bool {
    is_digit(c)
        || c == spec.decimal_point
        || c == '+'
        || c == '-'
        || c == '['
        || spec.variable_lead == Some(c)
}

/// End of the plain-text run at `p` (`syntax.plainTextRun`, M12.5), or `p`.
fn plain_text_end_at(line: &[char], p: usize, limit: usize, spec: &LexSpec) -> usize {
    let mut end = letters_end_at(line, p, limit);
    if end - p < spec.plain_text_run {
        return p;
    }
    loop {
        let q = skip_space(line, end, limit);
        if q >= limit || q == end || !is_letter(line[q]) {
            return end;
        }
        if match_keyword(line, q, limit, spec).is_some() {
            return end;
        }
        let group_end = letters_end_at(line, q, limit);
        let r = skip_space(line, group_end, limit);
        if r < limit && starts_value(line[r], spec) {
            return end;
        }
        end = group_end;
    }
}

/// The span of the `text` group of the first `syntax.freeText` pattern that matches at `p`.
fn free_text_at(line: &[char], p: usize, limit: usize, spec: &LexSpec) -> Option<(usize, usize)> {
    for regex in &spec.free_text {
        let group = match regex.group_index("text") {
            Some(group) => group,
            None => continue,
        };
        let m = match regex.match_at(line, p) {
            Some(m) => m,
            None => continue,
        };
        if let Some((start, end)) = m.group(group) {
            if start >= p && end > start && end <= limit {
                return Some((start, end));
            }
        }
    }
    None
}

/// What stands behind a keyword that names a target (M12.5, `_target_behind_keyword`).
fn target_behind_keyword(
    tokens: &mut Vec<Token>,
    line: &[char],
    p: usize,
    limit: usize,
    spec: &LexSpec,
    keyword: &str,
) -> usize {
    let calls = spec.call_pattern.is_some() && spec.call_after.contains(keyword);
    let jumps = spec.label_after.contains(keyword);
    if !calls && !jumps {
        return p;
    }
    let q = skip_space(line, p, limit);
    if q >= limit {
        return p;
    }

    if calls {
        let end = spec
            .call_pattern
            .as_ref()
            .unwrap()
            .match_at(line, q)
            .map_or(q, |m| m.end());
        if end > q && end <= limit && (end == limit || !is_identifier_part(line[end])) {
            push_space(tokens, line, p, limit);
            push(tokens, Kind::ProgramMarker, line, q, end);
            return end;
        }
    }

    if jumps && is_identifier_start(line[q]) {
        let end = identifier_end_at(line, q, limit);
        let behind = skip_space(line, end, limit);
        if behind < limit && matches!(line[behind], '(' | '=' | '[') {
            return p;
        }
        if let Some((keyword_end, _)) = match_keyword(line, q, limit, spec) {
            if keyword_end == end {
                return p;
            }
        }
        if let Some(block) = scan_block_number(line, q, limit, spec) {
            if block.end == end {
                return p;
            }
        }
        // `GOTOF R10`: a variable (`syntax.variables`) is a computed target, not a label.
        if let Some(variables) = &spec.variables {
            if let Some(variable) = variables.match_at(line, q) {
                if variable.end() == end && end > q {
                    return p;
                }
            }
        }
        push_space(tokens, line, p, limit);
        let at = push(tokens, Kind::Label, line, q, end);
        tokens[at].address = Some(fold(tokens[at].text.clone(), spec.case_sensitive));
        return end;
    }
    p
}

/// True when an identifier here is a name a `syntax.declareAfter` block declares.
fn declares_name_here(tokens: &[Token], spec: &LexSpec) -> bool {
    let mut rest = tokens
        .iter()
        .rev()
        .filter(|token| token.kind != Kind::Whitespace);
    let mut last = match rest.next() {
        Some(last) => last,
        None => return false,
    };
    if last.kind == Kind::Operator {
        return last.text == ",";
    }
    if last.kind == Kind::Expression {
        last = match rest.next() {
            Some(last) => last,
            None => return false,
        };
    }
    last.kind == Kind::Keyword
        && last
            .address
            .as_ref()
            .is_some_and(|address| !spec.declare_after.contains(address))
}

/// End of the program name at `p` (`syntax.programNames`: `<SHAFT_T12>`), or `p`.
fn program_name_end_at(line: &[char], p: usize, limit: usize, spec: &LexSpec) -> usize {
    let regex = match &spec.program_names {
        Some(regex) if p < limit => regex,
        _ => return p,
    };
    if let Some(lead) = spec.program_name_lead {
        if line[p] != lead {
            return p;
        }
    }
    match regex.match_at(line, p) {
        Some(m) if m.end() != p && m.end() <= limit => m.end(),
        _ => p,
    }
}

/// Where the argument list of the identifier `line[p..identifier_end]` opens, or `None`.
fn argument_list_at(
    line: &[char],
    p: usize,
    identifier_end: usize,
    after_blanks: usize,
    limit: usize,
    spec: &LexSpec,
) -> Option<usize> {
    if after_blanks >= limit || line[after_blanks] != '(' {
        return None;
    }
    let touches = after_blanks == identifier_end && !opens_with_word(line, p, limit, spec);
    if touches || name_end_at(line, p, limit, spec) == identifier_end {
        return Some(after_blanks);
    }
    None
}

/// True where a letter with a number and more letters begin at `p`, and no name of the dialect
/// does (`syntax.names`): the `G1` of `G1X10CYCLE81(`, a word in front of the call (5d-70). A name
/// that a Sinumerik calls begins with two letters or underscores (840D sl, 2019, p. 46 and 406).
/// `L100(` and `X1_POS(` stay in one piece.
fn opens_with_word(line: &[char], p: usize, limit: usize, spec: &LexSpec) -> bool {
    if !is_letter(line[p]) || spec.names.is_none() || name_end_at(line, p, limit, spec) > p {
        return false;
    }
    let digits = line[p + 1..limit].iter().take_while(|c| is_digit(**c));
    let end = p + 1 + digits.count();
    end > p + 1 && end < limit && is_letter(line[end])
}

/// Where the argument list that starts at the `(` at `p` ends (exclusive).
fn arguments_end_at(line: &[char], p: usize, limit: usize, spec: &LexSpec) -> usize {
    let mut depth = 0i64;
    let mut i = p;
    while i < limit {
        let c = line[i];
        if spec.strings && c == '"' {
            i = string_end_at(line, i, limit, spec);
            continue;
        }
        if i > p && comment_at(line, i, spec).is_some() {
            return i;
        }
        if c == '(' {
            depth += 1;
        } else if c == ')' {
            depth -= 1;
            if depth == 0 {
                return i + 1;
            }
        }
        i += 1;
    }
    limit
}

/// Where the bracket expression that starts at `p` ends (exclusive); brackets may nest.
fn expression_end_at(line: &[char], p: usize, limit: usize, spec: &LexSpec) -> usize {
    let mut depth = 0i64;
    let mut i = p;
    while i < limit {
        let c = line[i];
        // D7.7: with `syntax.stringEscape` a bracket in a text is text (Fagor `#MSG ["PART 1]"]`).
        if c == '"' && spec.string_escape.is_some() {
            i = string_end_at(line, i, limit, spec);
            continue;
        }
        if c == '[' {
            depth += 1;
        } else if c == ']' {
            depth -= 1;
            if depth == 0 {
                return i + 1;
            }
        }
        i += 1;
    }
    limit
}

/// End of the number that starts at `p`, or `p` when there is none (a sign is not one).
fn number_end_at(line: &[char], p: usize, limit: usize, spec: &LexSpec) -> usize {
    let mut i = p;
    let mut digits = false;
    while i < limit && is_digit(line[i]) {
        i += 1;
        digits = true;
    }
    if i < limit && (line[i] == spec.decimal_point || spec.decimal_point_alt == Some(line[i])) {
        let after_point = i + 1;
        let mut j = after_point;
        while j < limit && is_digit(line[j]) {
            j += 1;
        }
        if digits || j > after_point {
            digits = true;
            i = j;
        }
    }
    if !digits {
        return p;
    }
    if spec.exponent.is_empty() {
        i
    } else {
        exponent_end_at(line, i, limit, spec)
    }
}

/// Where a number that ends at `i` really ends once its exponent is read.
fn exponent_end_at(line: &[char], i: usize, limit: usize, spec: &LexSpec) -> usize {
    if !match_literal(line, i, &spec.exponent, spec.case_sensitive)
        || i + spec.exponent.len() > limit
    {
        return i;
    }
    let mut j = i + spec.exponent.len();
    if j < limit && (line[j] == '+' || line[j] == '-') {
        j += 1;
    }
    let digits_from = j;
    while j < limit && is_digit(line[j]) {
        j += 1;
    }
    if j > digits_from {
        j
    } else {
        i
    }
}

#[derive(Clone, Debug)]
struct ValueRead {
    end: usize,
    text: String,
    value: Option<NumericLiteral>,
}

/// `parse_number`, plus the Klartext decimal comma: retried with `decimal_point_alt` read as
/// the point when the strict parse fails. The result keeps `text` as `raw`.
fn parse_value(text: &str, spec: &LexSpec) -> Option<NumericLiteral> {
    let value = parse_number(text);
    let alt = match spec.decimal_point_alt {
        Some(alt) if value.is_none() => alt,
        _ => return value,
    };
    if !text.contains(alt) {
        return None;
    }
    let mut normalized = parse_number(&text.replace(alt, "."))?;
    normalized.raw = text.to_string();
    Some(normalized)
}

/// Reads the value of a word at `p`: a number, a variable or a bracket expression.
fn read_value(
    line: &[char],
    p: usize,
    limit: usize,
    spec: &LexSpec,
    allow_lone_sign: bool,
) -> Option<ValueRead> {
    if p >= limit {
        return None;
    }
    let first = line[p];
    let signed = first == '+' || first == '-';
    let start = if signed { p + 1 } else { p };

    let number_end = number_end_at(line, start, limit, spec);
    if number_end > start {
        let text = text_of(line, p, number_end);
        let value = parse_value(&text, spec);
        return Some(ValueRead {
            end: number_end,
            text,
            value,
        });
    }

    if let Some(variables) = &spec.variables {
        if start < limit {
            // An empty match is no variable: `R?\d*` matches nothing in front of every letter.
            if let Some(m) = variables.match_at(line, start) {
                if m.end() > start && m.end() <= limit {
                    return Some(ValueRead {
                        end: m.end(),
                        text: text_of(line, p, m.end()),
                        value: None,
                    });
                }
            }
        }
    }

    if start < limit && line[start] == '[' {
        let end = expression_end_at(line, start, limit, spec);
        return Some(ValueRead {
            end,
            text: text_of(line, p, end),
            value: None,
        });
    }

    if signed && allow_lone_sign {
        return Some(ValueRead {
            end: p + 1,
            text: text_of(line, p, p + 1),
            value: None,
        });
    }
    None
}

/// End of the whitespace-delimited chunk at `p` (a comment or `"` ends it too).
fn chunk_end_at(line: &[char], p: usize, limit: usize, spec: &LexSpec) -> usize {
    let mut i = p;
    while i < limit {
        let c = line[i];
        if is_space(c) || (spec.strings && c == '"') {
            break;
        }
        if comment_at(line, i, spec).is_some() {
            break;
        }
        i += 1;
    }
    i
}

/// Is `at` the start of a word: one address letter (`M8`), or a longer address with its `=`
/// (`SB=800`)? Other letters are an operator of the formula (`X=10DIV3`).
fn starts_packed_word(line: &[char], at: usize, limit: usize, spec: &LexSpec) -> bool {
    let run = |from: usize, of: fn(char) -> bool| {
        from + line[from..limit].iter().take_while(|c| of(**c)).count()
    };
    let letters = run(at, |c| is_letter(c) || c == '_');
    if letters == at + 1 {
        return true;
    }
    let number = run(letters, |c| c.is_ascii_digit());
    // An address with an index is one too: `POS[Z]=40` (5d-73).
    let index = (number < limit && line[number] == '[')
        .then(|| group_end_at(line, number, limit, spec))
        .flatten();
    equals_follows(line, index.unwrap_or(number), limit)
}

/// Behind the bracket that opens at `p`; nothing when nothing closes it, or when none opens there.
fn group_end_at(line: &[char], p: usize, limit: usize, spec: &LexSpec) -> Option<usize> {
    let (end, close) = match line[p] {
        '[' => (expression_end_at(line, p, limit, spec), ']'),
        '(' if spec.calls => (arguments_end_at(line, p, limit, spec), ')'),
        _ => return None,
    };
    (end > p + 1 && line[end - 1] == close).then_some(end)
}

/// End of the value at `r`, behind an `=`, where another word follows it without a blank (5d-09,
/// 5d-58): the `010005` of `TD=010005M423`. Nothing when no word follows, or when this cannot tell.
/// `packedValueEndAt` in the TypeScript tokenizer has the reasons.
fn packed_value_end_at(line: &[char], r: usize, limit: usize, spec: &LexSpec) -> Option<usize> {
    let mut i = r;
    loop {
        while i < limit && matches!(line[i], '+' | '-') {
            i += 1;
        }
        if i >= limit {
            return None;
        }
        let mut end = number_end_at(line, i, limit, spec);
        let mut closed = true;
        let mut bracket = (end == i).then_some(i);
        if end == i && line[i] != '[' && !(spec.calls && line[i] == '(') {
            let ends = |pattern: &Option<Regex>| {
                let found = pattern.as_ref().and_then(|p| p.match_at(line, i));
                found.map(|found| found.end()).filter(|end| *end > i)
            };
            let name = identifier_end_at(line, i, limit);
            if name == i {
                // `$AA_IM`: a name of the control that begins with a sign.
                end = ends(&spec.system_variables)?;
                closed = false;
            } else {
                let variable = ends(&spec.variables).filter(|variable| *variable <= name);
                end = variable.unwrap_or(name);
                closed = variable.is_some();
            }
            bracket = Some(end);
        }
        // The arguments of a function and a bracket of the formula: `SIN(30)`, `(R1+5)`.
        let opens =
            |at: &usize| *at < limit && (line[*at] == '[' || spec.calls && line[*at] == '(');
        if let Some(open) = bracket.filter(opens) {
            end = group_end_at(line, open, limit, spec)?;
            closed = true;
        }
        if end >= limit {
            return None;
        }
        if closed && is_letter(line[end]) {
            return starts_packed_word(line, end, limit, spec).then_some(end);
        }
        if !matches!(line[end], '+' | '-' | '*' | '/') {
            return None;
        }
        i = end + 1;
    }
}

/// The operators of a formula that are words.
const WORD_OPERATORS: [&str; 9] = [
    "DIV", "MOD", "AND", "OR", "XOR", "EOR", "B_AND", "B_OR", "B_XOR",
];

/// Is `at` followed by the `=` of an assignment, blanks aside?
fn equals_follows(line: &[char], at: usize, limit: usize) -> bool {
    let equals = skip_space(line, at, limit);
    equals < limit && line[equals] == '=' && line.get(equals + 1) != Some(&'=')
}

/// Behind the operator at `p`, or `p` when there is none (`DIV=5` is an address).
fn operator_end_at(line: &[char], p: usize, limit: usize) -> usize {
    match line[p..limit] {
        ['*', '*', ..] => return p + 2,
        ['+' | '-' | '*' | '/', ..] => return p + 1,
        _ => {}
    }
    let letters = line[p..limit]
        .iter()
        .take_while(|c| is_letter(**c) || **c == '_')
        .count();
    let word = text_of(line, p, p + letters).to_uppercase();
    let is_operator = WORD_OPERATORS.contains(&word.as_str())
        && !equals_follows(line, identifier_end_at(line, p, limit), limit);
    if is_operator {
        p + letters
    } else {
        p
    }
}

/// Does a formula go on at `at`: a number, a bracket, a constant (`'B1000'`), a variable, or a name
/// with two letters in front? One letter with a number is a word of the block (`Z5`), and so is
/// what has an `=`.
fn is_operand_at(line: &[char], at: usize, limit: usize, spec: &LexSpec) -> bool {
    let mut i = at;
    while i < limit && matches!(line[i], '+' | '-') {
        i = skip_space(line, i + 1, limit);
    }
    if i >= limit {
        return false;
    }
    let matches = |pattern: &Option<Regex>| {
        let found = pattern.as_ref().and_then(|p| p.match_at(line, i));
        found.is_some_and(|found| found.end() > i)
    };
    if line[i] == '\''
        || group_end_at(line, i, limit, spec).is_some()
        || number_end_at(line, i, limit, spec) > i
        || matches(&spec.system_variables)
    {
        return true;
    }
    let end = identifier_end_at(line, i, limit);
    if end == i || equals_follows(line, end, limit) {
        return false;
    }
    matches(&spec.variables) || end > i + 1 && !is_digit(line[i + 1])
}

/// End of the value behind an `=` (exclusive), or `r` when the address takes none. It goes on
/// behind a blank where an operator with its operand follows (5d-72): `X=10 * 3`, `F=300 DIV R1`.
/// `assignedValueEndAt` in the TypeScript tokenizer has the reasons.
fn assigned_value_end_at(line: &[char], r: usize, limit: usize, spec: &LexSpec) -> usize {
    let is_sign = |c: char| matches!(c, '+' | '-' | '*' | '/');
    let mut end = term_end_at(line, r, limit, spec);
    if end == r || (spec.strings && line[r] == '"') {
        return end;
    }
    loop {
        let mut next = skip_space(line, end, limit);
        if !is_sign(line[end - 1]) {
            let operator = operator_end_at(line, next, limit);
            if operator == next {
                return end;
            }
            let stays = matches!(line[next], '+' | '-' | '*');
            next = skip_space(line, operator, limit);
            if !is_operand_at(line, next, limit, spec) {
                return if stays { operator } else { end };
            }
        } else if next == end || !is_operand_at(line, next, limit, spec) {
            return end;
        }
        let behind = term_end_at(line, next, limit, spec);
        if behind <= next {
            return end;
        }
        end = behind;
    }
}

/// End of the part of a value that stands without a blank; blanks inside a bracket do not end it.
fn term_end_at(line: &[char], r: usize, limit: usize, spec: &LexSpec) -> usize {
    if r >= limit {
        return r;
    }
    let c = line[r];
    if spec.strings && c == '"' {
        return string_end_at(line, r, limit, spec);
    }
    if c == '[' {
        return expression_end_at(line, r, limit, spec);
    }
    if spec.calls {
        let name_end = identifier_end_at(line, r, limit);
        if name_end > r {
            if let Some(open_at) = argument_list_at(
                line,
                r,
                name_end,
                skip_space(line, name_end, limit),
                limit,
                spec,
            ) {
                return arguments_end_at(line, open_at, limit, spec);
            }
        }
    }
    let packed = spec
        .packed
        .then(|| packed_value_end_at(line, r, limit, spec))
        .flatten();
    if let Some(packed) = packed {
        return packed;
    }
    let mut from = r;
    loop {
        let end = chunk_end_at(line, from, limit, spec);
        let opens = |at: &usize| line[*at] == '[' || spec.calls && line[*at] == '(';
        let open = (from..end).find(opens);
        match open.and_then(|open| group_end_at(line, open, limit, spec)) {
            Some(close) => from = close,
            None => return end,
        }
    }
}

struct BlockNumberScan {
    start: usize,
    /// Behind the digits, or behind the target mark when there is one.
    end: usize,
    digits_start: usize,
    digits_end: usize,
    prefix: Vec<char>,
}

/// The block number at `p`, when the profile's rule finds one there.
fn scan_block_number(
    line: &[char],
    p: usize,
    limit: usize,
    spec: &LexSpec,
) -> Option<BlockNumberScan> {
    if spec.leading_integer {
        let mut i = p;
        while i < limit && is_digit(line[i]) {
            i += 1;
        }
        if i == p {
            return None;
        }
        if i < limit {
            let next = line[i];
            // A leading integer is a block number only when the block starts after it.
            let skip_follows = spec
                .skip
                .as_ref()
                .is_some_and(|skip| skip.after && skip.codes.contains(&next));
            if !is_space(next) && !skip_follows {
                return None;
            }
        }
        return Some(BlockNumberScan {
            start: p,
            end: i,
            digits_start: p,
            digits_end: i,
            prefix: Vec::new(),
        });
    }

    for prefix in &spec.block_number_starts {
        if !match_literal(line, p, prefix, spec.case_sensitive) {
            continue;
        }
        let mut i = p + prefix.len();
        while i < limit && is_space(line[i]) {
            i += 1;
        }
        let digits_start = i;
        while i < limit && is_digit(line[i]) {
            i += 1;
        }
        if i == digits_start {
            continue;
        }
        // D7.7: `N90:` is a jump target; the mark belongs to the number.
        let mark = skip_space(line, i, limit);
        let marked =
            spec.target_mark.is_some() && mark < limit && Some(line[mark]) == spec.target_mark;
        return Some(BlockNumberScan {
            start: p,
            end: if marked { mark + 1 } else { i },
            digits_start,
            digits_end: i,
            prefix: prefix.clone(),
        });
    }
    None
}

struct SequenceNameScan {
    start: usize,
    end: usize,
    name_start: usize,
}

/// The sequence *name* at `p` (`NLAP1`), where the block-number prefix also names blocks.
fn scan_sequence_name(
    line: &[char],
    p: usize,
    limit: usize,
    spec: &LexSpec,
) -> Option<SequenceNameScan> {
    if !spec.sequence_names {
        return None;
    }
    for prefix in &spec.block_number_prefixes {
        if !match_literal(line, p, prefix, spec.case_sensitive) {
            continue;
        }
        let name_start = p + prefix.len();
        if name_start >= limit || !is_letter(line[name_start]) {
            continue;
        }
        let mut i = name_start + 1;
        while i < limit && i - name_start < spec.sequence_name_length {
            let c = line[i];
            if !is_letter(c) && !is_digit(c) {
                break;
            }
            i += 1;
        }
        if i < limit && !is_space(line[i]) {
            continue;
        }
        // M12.5: a command of the dialect that has the shape of a name (Okuma `NOEX`) is
        // that command.
        if let Some((keyword_end, _)) = match_keyword(line, p, limit, spec) {
            if keyword_end == i {
                continue;
            }
        }
        return Some(SequenceNameScan {
            start: p,
            end: i,
            name_start,
        });
    }
    None
}

struct LabelSpan {
    start: usize,
    end: usize,
    name: String,
}

/// The label definition of the line (`LOOP_A:`), or `None`.
fn label_span_of(line: &[char], spec: &LexSpec) -> Option<LabelSpan> {
    let regex = spec.labels.as_ref()?;
    let group = regex.group_index("name")?;
    let m = regex.match_at(line, 0)?;
    let (start, end) = m.group(group)?;
    if start == end {
        return None;
    }
    let name = text_of(line, start, end);
    // A jump keyword (`syntax.labelAfter`) is never a label: `GOTOF:20` is the jump `GOTOF`
    // to the main block `:20` written without the blank (B1).
    if !spec.label_after.is_empty()
        && spec
            .label_after
            .contains(&fold(name.clone(), spec.case_sensitive))
    {
        return None;
    }
    Some(LabelSpan {
        start,
        end: m.end(),
        name,
    })
}

/// End of the block-skip mark at `p`, or `p` when there is none.
fn scan_skip(line: &[char], p: usize, limit: usize, spec: &LexSpec) -> usize {
    let skip = match &spec.skip {
        Some(skip) if p < limit && skip.codes.contains(&line[p]) => skip,
        _ => return p,
    };
    let mut end = p + 1;
    // `/0` is a level too (Sinumerik writes it for the level `/` means).
    if skip.levels && end < limit && is_digit(line[end]) {
        end += 1;
    }
    end
}

/// Pushes the block-skip marks at `p` and the blanks behind each; returns the position
/// behind the last.
fn push_skips(
    tokens: &mut Vec<Token>,
    line: &[char],
    p: usize,
    limit: usize,
    spec: &LexSpec,
) -> usize {
    let mut at = p;
    loop {
        let end = scan_skip(line, at, limit, spec);
        if end == at {
            return at;
        }
        push(tokens, Kind::Skip, line, at, end);
        at = push_space(tokens, line, end, limit);
        if !spec.skip.as_ref().is_some_and(|skip| skip.levels) {
            return at;
        }
    }
}

/// The keyword that starts at `p`, with the position behind it.
fn match_keyword<'s>(
    line: &[char],
    p: usize,
    limit: usize,
    spec: &'s LexSpec,
) -> Option<(usize, &'s KeywordEntry)> {
    let group = spec.keywords.get(&to_upper(line[p]))?;
    'entries: for entry in group {
        let mut q = p;
        for (i, part) in entry.parts.iter().enumerate() {
            if i > 0 {
                let mut after = q;
                while after < limit && is_space(line[after]) {
                    after += 1;
                }
                if after == q {
                    continue 'entries;
                }
                q = after;
            }
            if q + part.len() > limit || !match_literal(line, q, part, spec.case_sensitive) {
                continue 'entries;
            }
            q += part.len();
        }

        // A packed dialect writes `GOTO100`, so only a letter behind the keyword rules it
        // out. Where words are separated, a one-letter keyword needs a separator, or the
        // Klartext C axis (`C+45`) and a tool length (`L+10`) would become path functions.
        if q < limit {
            let next = line[q];
            let separated = !spec.packed && entry.single;
            let ruled_out = if separated {
                !is_space(next)
            } else {
                is_letter(next)
            };
            if ruled_out {
                continue;
            }
        }
        return Some((q, entry));
    }
    None
}

/// A program number or tape marker at the head of a line; returns its end, or `p`.
fn match_program_marker(line: &[char], p: usize, limit: usize, spec: &LexSpec) -> usize {
    let c = line[p];
    if spec.tape_marker && c == '%' {
        return p + 1;
    }

    if spec.colon_program && c == ':' {
        let mut i = p + 1;
        while i < limit && is_digit(line[i]) {
            i += 1;
        }
        if i > p + 1 {
            return i;
        }
    }

    if is_letter(c) {
        for regex in &spec.program_start {
            let m = match regex.match_at(line, 0) {
                Some(m) => m,
                None => continue,
            };
            let end = m.end();
            let mut start = 0;
            while start < end && is_space(line[start]) {
                start += 1;
            }
            if start == p && p < end && end <= limit {
                return end;
            }
        }
    }
    p
}

struct IndexedAssignment {
    address: String,
    index: String,
    equals: usize,
}

/// An indexed assignment at `p` (`LIMS[2]=1800`, `S[SPI]=300`), or `None`.
fn indexed_assignment_at(
    line: &[char],
    p: usize,
    name_end: usize,
    limit: usize,
    spec: &LexSpec,
) -> Option<IndexedAssignment> {
    let assignment = spec.assignment.as_ref()?;
    if name_end >= limit || line[name_end] != '[' {
        return None;
    }
    if name_end - p > MAX_INDEXED_NAME {
        return None;
    }
    let close = expression_end_at(line, name_end, limit, spec);
    if close <= name_end + 1 || line[close - 1] != ']' {
        return None;
    }
    let equals = skip_space(line, close, limit);
    if equals >= limit || line[equals] != '=' || line.get(equals + 1) == Some(&'=') {
        return None;
    }
    let mut start = name_end + 1;
    let mut stop = close - 1;
    while start < stop && is_space(line[start]) {
        start += 1;
    }
    while stop > start && is_space(line[stop - 1]) {
        stop -= 1;
    }
    if start == stop {
        return None; // `S[]=5` indexes nothing
    }
    // The pattern is asked about the identifier with its `=` appended, which is the question
    // it is written to answer (`(?=\s*=(?!=))`): the real `=` stands behind the bracket.
    let mut asked: Vec<char> = line[p..name_end].to_vec();
    asked.push('=');
    match assignment.match_at(&asked, 0) {
        Some(m) if m.end() == name_end - p => {}
        _ => return None,
    }
    Some(IndexedAssignment {
        address: fold(text_of(line, p, name_end), spec.case_sensitive),
        index: text_of(line, start, stop),
        equals,
    })
}

/// True when a `+` or `-` behind these tokens joins two operands instead of signing one.
fn ends_operand(tokens: &[Token], spec: &LexSpec) -> bool {
    let token = match tokens
        .iter()
        .rev()
        .find(|token| token.kind != Kind::Whitespace)
    {
        Some(token) => token,
        None => return false,
    };
    match token.kind {
        Kind::Word
        | Kind::Variable
        | Kind::Expression
        | Kind::String
        | Kind::BlockNumber
        | Kind::Call => true,
        // A name (`syntax.names`) is a value like a variable, so `XNOW-2` subtracts.
        Kind::Unknown => {
            let text: Vec<char> = token.text.chars().collect();
            spec.names.is_some() && name_end_at(&text, 0, text.len(), spec) > 0
        }
        _ => false,
    }
}

fn push(tokens: &mut Vec<Token>, kind: Kind, line: &[char], start: usize, end: usize) -> usize {
    tokens.push(Token {
        kind,
        start,
        end,
        text: text_of(line, start, end),
        address: None,
        value_text: None,
        value: None,
        incremental: false,
        index: None,
        mark: None,
    });
    tokens.len() - 1
}

/// Adds an unknown token, merging it with the one before when they touch.
fn push_unknown(tokens: &mut Vec<Token>, line: &[char], start: usize, end: usize) {
    if let Some(last) = tokens.last_mut() {
        if last.kind == Kind::Unknown && last.end == start {
            last.end = end;
            last.text = text_of(line, last.start, end);
            return;
        }
    }
    push(tokens, Kind::Unknown, line, start, end);
}

fn push_space(tokens: &mut Vec<Token>, line: &[char], p: usize, limit: usize) -> usize {
    let end = skip_space(line, p, limit);
    if end > p {
        push(tokens, Kind::Whitespace, line, p, end);
    }
    end
}

/// Puts the address and the value on a word token (`_describe_word`).
fn describe_word(token: &mut Token, address: String, spec: &LexSpec, value: Option<ValueRead>) {
    let mut name = fold(address, spec.case_sensitive);
    if let (Some(incremental), Some(_)) = (spec.incremental, &value) {
        let chars: Vec<char> = name.chars().collect();
        if (2..=3).contains(&chars.len())
            && to_upper(chars[0]) == incremental
            && is_letter(chars[1])
        {
            name = chars[1..].iter().collect();
            token.incremental = true;
        }
    }
    token.address = Some(name);
    if let Some(value) = value {
        token.value_text = Some(value.text);
        token.value = value.value;
    }
}

/// Token kinds that may stand in front of a name that is alone in its block (M9-3).
fn is_block_head(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Whitespace | Kind::BlockNumber | Kind::Skip | Kind::Label
    )
}

/// True when the name ending at `end` is all its block writes (M9-3).
fn name_alone_in_block(
    tokens: &[Token],
    line: &[char],
    end: usize,
    limit: usize,
    spec: &LexSpec,
) -> bool {
    if !tokens.iter().all(|token| is_block_head(token.kind)) {
        return false;
    }
    let q = skip_space(line, end, limit);
    q >= limit || comment_at(line, q, spec).is_some()
}

/// Pushes a label and the whitespace behind it, and returns the new position.
fn push_label(
    tokens: &mut Vec<Token>,
    line: &[char],
    limit: usize,
    spec: &LexSpec,
    start: usize,
    end: usize,
    name: String,
) -> usize {
    let at = push(tokens, Kind::Label, line, start, end);
    tokens[at].address = Some(fold(name, spec.case_sensitive));
    push_space(tokens, line, end, limit)
}

/// The word that fills the text from `p` to `end` where words are separated by blanks: its value,
/// and where that begins. `None` when that text is no word with a value.
fn filled_word_at(
    line: &[char],
    p: usize,
    end: usize,
    spec: &LexSpec,
) -> Option<(ValueRead, usize)> {
    let count =
        |from: usize, is: fn(char) -> bool| line[from..end].iter().take_while(|c| is(**c)).count();
    let letters = p + count(p, is_letter);
    // The shortest address whose value fills the rest of the text wins, so `FQ50` is the feed
    // from Q50 while `DR-0.02` is a delta radius. Past the letters the address may take digits
    // with it, but only in front of a signed value.
    let digits = letters + count(letters, is_digit);
    let signed = |at: usize| at < end && matches!(line[at], '+' | '-');
    for s in (p + 1)..=digits {
        if s > letters && !signed(s) {
            continue;
        }
        if let Some(value) = read_value(line, s, end, spec, true) {
            if value.end == end {
                return Some((value, s));
            }
        }
    }
    // B1: the points of `PLANE POINTS` and of the FK helper points carry their number inside the
    // address, in front of one axis letter: `P1X+0`, `P3Z+27.5`.
    if digits > letters && digits < end && is_letter(line[digits]) && signed(digits + 1) {
        let value = read_value(line, digits + 1, end, spec, false)?;
        return (value.end == end).then_some((value, digits + 1));
    }
    None
}

/// Where the name at `p` that takes words in brackets ends when its bracket stands directly
/// behind it (`syntax.bracketNames`: the `POS1` of `POS1(X+10`).
fn bracket_name_end_at(line: &[char], p: usize, limit: usize, spec: &LexSpec) -> Option<usize> {
    if spec.bracket_names.is_empty() {
        return None;
    }
    let count = |from: usize, is: fn(char) -> bool| {
        line[from..limit].iter().take_while(|c| is(**c)).count()
    };
    let letters = p + count(p, is_letter);
    let end = letters + count(letters, is_digit);
    let name = fold(text_of(line, p, letters), spec.case_sensitive);
    (end > letters && end < limit && line[end] == '(' && spec.bracket_names.contains(&name))
        .then_some(end)
}

/// True when the last token is a name with its number that takes words in brackets (`POS1 (`).
fn ends_bracket_name(tokens: &[Token], spec: &LexSpec) -> bool {
    tokens
        .iter()
        .rev()
        .find(|token| token.kind != Kind::Whitespace)
        .is_some_and(|token| {
            token.kind == Kind::Word
                && token.value.is_some()
                && token
                    .address
                    .as_ref()
                    .is_some_and(|name| spec.bracket_names.contains(name))
        })
}

/// The tokens of one block, and the state for the line after it.
///
/// The same algorithm as `tokenize_line` in `_nc_lex.py` and `tokenizeLine` in
/// `src/lib/core/nc/tokenizer.ts`; see the Python docstring for the rules.
pub fn tokenize_line(
    line: &str,
    cp: &CompiledProfile,
    prev_state: Option<LineState>,
) -> (Vec<Token>, LineState) {
    let chars: Vec<char> = line.chars().collect();
    tokenize_chars(&chars, cp, prev_state)
}

/// [`tokenize_line`] for a line that is already a slice of characters.
pub fn tokenize_chars(
    line: &[char],
    cp: &CompiledProfile,
    prev_state: Option<LineState>,
) -> (Vec<Token>, LineState) {
    let spec = &cp.spec;
    let mut tokens: Vec<Token> = Vec::new();

    // The continuation marker is found first: it is the line's tail, and a comment in front
    // of it must not swallow it.
    let mut limit = line.len();
    let mut continuation_start: Option<usize> = None;
    if let Some(continuation) = &spec.continuation {
        if let Some(m) = continuation.search(line) {
            continuation_start = Some(m.start());
            limit = m.start();
        }
    }

    // D7.7: inside a comment over several lines a line is a comment, unless it closes it.
    let in_comment = prev_state.is_some_and(|state| state.comment) && spec.block_comment.is_some();
    if in_comment && !closes_comment(line, spec) {
        let start = push_space(&mut tokens, line, 0, line.len());
        let mut end = line.len();
        while end > start && is_space(line[end - 1]) {
            end -= 1;
        }
        if end > start {
            push(&mut tokens, Kind::Comment, line, start, end);
        }
        push_space(&mut tokens, line, end, line.len());
        return (
            tokens,
            LineState {
                continuation: false,
                comment: true,
                in_brackets: false,
            },
        );
    }
    let mut opens_comment = false;
    // 5h-41 `syntax.bracketNames`: the bracket behind a name of a pattern is open (`POS1 (X+25 ~`).
    let mut in_brackets = prev_state.is_some_and(|state| state.continuation && state.in_brackets);

    let mut p = push_space(&mut tokens, line, 0, limit);
    // A line that continues the one above carries no block number and no program marker.
    let mut at_head = !prev_state.is_some_and(|state| state.continuation);

    // A file header is not an NC block: `$PART.MIN%` and `%_N_PART_MPF` are one marker.
    if at_head && p == 0 {
        if let Some(header) = &spec.header {
            if let Some(m) = header.match_at(line, 0) {
                if m.end() > 0 {
                    let end = m.end().min(limit);
                    if end > 0 {
                        push(&mut tokens, Kind::ProgramMarker, line, 0, end);
                        p = push_space(&mut tokens, line, end, limit);
                        at_head = false;
                    }
                }
            }
        }
    }

    if at_head {
        if spec.skip.as_ref().is_some_and(|skip| skip.before) {
            p = push_skips(&mut tokens, line, p, limit, spec);
        }
        // A label may start with the block-number prefix (`NEXT_PART:`), so it is read
        // before the block number, and once more behind one, because a block may carry both.
        let label = label_span_of(line, spec);
        match &label {
            Some(found) if found.start == p => {
                p = push_label(
                    &mut tokens,
                    line,
                    limit,
                    spec,
                    found.start,
                    found.end,
                    found.name.clone(),
                );
                at_head = false;
            }
            _ => {
                let named = scan_sequence_name(line, p, limit, spec);
                let block = if named.is_some() {
                    None
                } else {
                    scan_block_number(line, p, limit, spec)
                };
                let numbered = named.is_some() || block.is_some();
                if let Some(named) = named {
                    p = push_label(
                        &mut tokens,
                        line,
                        limit,
                        spec,
                        named.start,
                        named.end,
                        text_of(line, named.name_start, named.end),
                    );
                    at_head = false;
                } else if let Some(block) = block {
                    let at = push(&mut tokens, Kind::BlockNumber, line, block.start, block.end);
                    let digits = text_of(line, block.digits_start, block.digits_end);
                    if block.digits_end < block.end {
                        tokens[at].mark = Some(text_of(line, block.digits_end, block.end));
                    }
                    if !block.prefix.is_empty() {
                        tokens[at].address =
                            Some(fold(block.prefix.iter().collect(), spec.case_sensitive));
                    }
                    tokens[at].value_text = Some(digits.clone());
                    // Digits only (`scan_block_number`), so this is what `parse_number` answers.
                    tokens[at].value = Some(NumericLiteral {
                        raw: digits.clone(),
                        sign: String::new(),
                        int_part: digits,
                        frac_part: None,
                        has_point: false,
                    });
                    at_head = false;
                    p = push_space(&mut tokens, line, block.end, limit);
                }
                if numbered {
                    if spec.skip.as_ref().is_some_and(|skip| skip.after) {
                        p = push_skips(&mut tokens, line, p, limit, spec);
                    }
                    if let Some(found) = &label {
                        if found.start == p {
                            p = push_label(
                                &mut tokens,
                                line,
                                limit,
                                spec,
                                found.start,
                                found.end,
                                found.name.clone(),
                            );
                        }
                    }
                }
            }
        }
    }

    // A structure block (`12 * - ROUGHING`) is a heading; its text is read as a comment.
    if let Some(section_heading) = &spec.section_heading {
        if p < limit && line[p] == '*' && section_heading.is_match(line) {
            let mut end = limit;
            while end > p && is_space(line[end - 1]) {
                end -= 1;
            }
            push(&mut tokens, Kind::Comment, line, p, end);
            p = end;
        }
    }

    // D7.7 `syntax.blockComment`: the statement that opens the comment is one with all that follows
    // it on the line (it stands alone in its block); the one that closes it is a comment by itself.
    if let Some((opening, closing)) = &spec.block_comment {
        if p < limit {
            let end = match_end_at(closing, line, p, limit);
            if end > p {
                push(&mut tokens, Kind::Comment, line, p, end);
                p = end;
            } else if match_end_at(opening, line, p, limit) > p {
                let mut last = limit;
                while last > p && is_space(line[last - 1]) {
                    last -= 1;
                }
                push(&mut tokens, Kind::Comment, line, p, last);
                p = last;
                opens_comment = true;
            }
        }
    }

    // M12.5 `syntax.freeText`: tried once, where the block starts. The line is read up to the
    // `text` group with the group's start as its limit, so no token can run into the text.
    let full_limit = limit;
    let mut text: Option<(usize, usize)> = None;
    if !spec.free_text.is_empty() && p < limit {
        text = free_text_at(line, p, limit, spec);
    }
    if let Some((start, _)) = text {
        limit = start;
    }

    // `DEF INT COUNTER` (M12.5 `syntax.declareAfter`): set by the keyword that opens the block.
    let mut declaring = false;

    // 5d-31 `syntax.blockStartWords`: true until the first word of the block is read, and the
    // place behind the letters that make the block one gEdit does not read.
    let mut at_start = spec.block_start_words.is_some()
        && !prev_state.is_some_and(|state| state.continuation)
        && tokens.iter().all(|token| is_block_head(token.kind));
    let mut unread_from: Option<usize> = None;

    // One scan per chunk and per identifier run, not one per character (see `_nc_lex.py`).
    let mut cached_chunk_end: Option<usize> = None;
    let mut run: Option<(usize, usize)> = None;

    macro_rules! chunk_from {
        ($from:expr) => {{
            let from = $from;
            match cached_chunk_end {
                Some(end) if from < end => end,
                _ => {
                    let end = chunk_end_at(line, from, limit, spec);
                    cached_chunk_end = Some(end);
                    end
                }
            }
        }};
    }
    macro_rules! identifier_from {
        ($from:expr) => {{
            let from = $from;
            match run {
                Some(found) if from < found.0 => found,
                _ => {
                    let end = identifier_end_at(line, from, limit);
                    let found = (end, skip_space(line, end, limit));
                    run = Some(found);
                    found
                }
            }
        }};
    }

    // Every rule below is bounded by `limit`, so `p` reaches the text's start exactly.
    while p < limit || text.is_some_and(|(start, _)| p == start) {
        if let Some((start, end)) = text {
            if p == start {
                push(&mut tokens, Kind::Text, line, start, end);
                p = end;
                limit = full_limit;
                text = None;
                // The caches were filled with the text's start as the limit.
                cached_chunk_end = None;
                run = None;
                continue;
            }
        }
        let code = line[p];
        if is_space(code) {
            p = push_space(&mut tokens, line, p, limit);
            continue;
        }
        let head = at_head;
        at_head = false;
        let starts = at_start;
        at_start = false;

        if let Some(marker) = comment_at(line, p, spec) {
            let end = comment_end_at(line, p, limit, marker, spec).max(p + 1);
            push(&mut tokens, Kind::Comment, line, p, end);
            p = end;
            continue;
        }

        if spec.strings && code == '"' {
            let end = string_end_at(line, p, limit, spec);
            push(&mut tokens, Kind::String, line, p, end);
            p = end;
            continue;
        }

        // A program name (`syntax.programNames`) is one program marker wherever it stands.
        let program_name_end = program_name_end_at(line, p, limit, spec);
        if program_name_end > p {
            push(&mut tokens, Kind::ProgramMarker, line, p, program_name_end);
            p = program_name_end;
            continue;
        }

        // M12.5 `syntax.colonWords`: `VCONST:ON`, `VC:120`, `HSC-MODE:1` are one word each.
        if !spec.colon_words.is_empty() && is_letter(code) {
            if let Some(colon_word) = colon_word_at(line, p, limit, spec) {
                let at = push(&mut tokens, Kind::Word, line, p, colon_word.end);
                tokens[at].address = Some(colon_word.name);
                tokens[at].value_text = Some(text_of(line, colon_word.value_start, colon_word.end));
                if let Some(value) = colon_word.value {
                    tokens[at].value = value.value;
                }
                p = colon_word.end;
                continue;
            }
        }

        // Where the profile declares names, a keyword is only one when the name that starts
        // here is no longer than it: `LOOP_A` and `GOTO100` are names, `LOOP` and `GOTOF`
        // keywords, `IF[` still a conditional.
        let mut keyword = match_keyword(line, p, limit, spec);
        if let Some((keyword_end, _)) = keyword {
            if spec.names.is_some() && name_end_at(line, p, limit, spec) > keyword_end {
                keyword = None;
            }
        }
        if keyword.is_some_and(|(end, entry)| {
            entry.address_and_variable
                && end < limit
                && is_digit(line[end])
                && !tokens
                    .iter()
                    .rev()
                    .find(|t| t.kind != Kind::Whitespace)
                    .is_some_and(|t| t.kind == Kind::Operator)
        }) {
            keyword = None;
        }
        if let Some((keyword_end, entry)) = keyword {
            let mut end = keyword_end;
            // `DEF` declares only where it opens the block (behind its number, skip marks or label).
            let declares = spec.declare_after.contains(&entry.canonical)
                && tokens.iter().all(|t| is_block_head(t.kind));
            let mut value: Option<ValueRead> = None;
            if spec.packed {
                // `GOTO100`, `DO1`, `END1`: the jump target belongs to the keyword, which is
                // how `numbering.references` addresses it. A `[` starts an expression.
                let q = skip_space(line, end, limit);
                if q < limit {
                    let next = line[q];
                    if is_digit(next) || next == spec.decimal_point || next == '+' || next == '-' {
                        value = read_value(line, q, limit, spec, false);
                        if let Some(value) = &value {
                            end = value.end;
                        }
                    }
                }
            }
            let at = push(&mut tokens, Kind::Keyword, line, p, end);
            tokens[at].address = Some(entry.canonical.clone());
            let had_value = value.is_some();
            if let Some(value) = value {
                tokens[at].value_text = Some(value.text);
                tokens[at].value = value.value;
            }
            p = end;
            if declares {
                declaring = true;
            }
            if !had_value {
                p = target_behind_keyword(&mut tokens, line, p, limit, spec, &entry.canonical);
            }
            continue;
        }

        // D7.7 `syntax.statements`: `#MSG`, `$ENDIF`, whatever the name behind the sign.
        if let Some(statements) = &spec.statements {
            if !is_letter(code) && !is_digit(code) {
                let end = match_end_at(statements, line, p, limit);
                if end > p {
                    let at = push(&mut tokens, Kind::Keyword, line, p, end);
                    tokens[at].address = Some(fold(text_of(line, p, end), spec.case_sensitive));
                    p = end;
                    continue;
                }
            }
        }

        // M12.5 `syntax.declareAfter`: on a `DEF` block, the name behind a type keyword or
        // behind a `,` is declared here, and is a `variable`.
        if declaring {
            if code == ',' {
                push(&mut tokens, Kind::Operator, line, p, p + 1);
                p += 1;
                continue;
            }
            if is_identifier_start(code) && declares_name_here(&tokens, spec) {
                let end = identifier_end_at(line, p, limit);
                push(&mut tokens, Kind::Variable, line, p, end);
                p = end;
                continue;
            }
        }

        // An identifier written in front of `(` is one token, together with everything up to
        // the matching `)`.
        if spec.calls && is_identifier_start(code) {
            let (name_end, after_blanks) = identifier_from!(p);
            if let Some(open_at) = argument_list_at(line, p, name_end, after_blanks, limit, spec) {
                let end = arguments_end_at(line, open_at, limit, spec);
                let at = push(&mut tokens, Kind::Call, line, p, end);
                tokens[at].address = Some(fold(text_of(line, p, name_end), spec.case_sensitive));
                let closed = end > open_at + 1 && line[end - 1] == ')';
                let args = text_of(line, open_at + 1, if closed { end - 1 } else { end });
                if !args.is_empty() {
                    tokens[at].value_text = Some(args);
                }
                p = end;
                continue;
            }
        }

        if head {
            let end = match_program_marker(line, p, limit, spec);
            if end > p {
                let at = push(&mut tokens, Kind::ProgramMarker, line, p, end);
                let mut i = p;
                while i < end && is_letter(line[i]) {
                    i += 1;
                }
                if i == p {
                    i = p + 1; // `%`, `:`
                }
                tokens[at].address = Some(fold(text_of(line, p, i), spec.case_sensitive));
                if i < end {
                    let value_text = text_of(line, i, end);
                    tokens[at].value = parse_number(&value_text);
                    tokens[at].value_text = Some(value_text);
                }
                p = end;
                continue;
            }
        }

        // System variables come first, so Okuma's `VZOFZ` is not the common variable `V`
        // with a value behind it. An empty match is no match.
        if let Some(system_variables) = &spec.system_variables {
            if let Some(m) = system_variables.match_at(line, p) {
                if p < m.end() && m.end() <= limit {
                    push(&mut tokens, Kind::Variable, line, p, m.end());
                    p = m.end();
                    continue;
                }
            }
        }

        if let Some(variables) = &spec.variables {
            if let Some(m) = variables.match_at(line, p) {
                if p < m.end() && m.end() <= limit {
                    push(&mut tokens, Kind::Variable, line, p, m.end());
                    p = m.end();
                    continue;
                }
            }
        }
        // The indirect form `#[#1+1]`: the lead character on its own, then the expression.
        if spec.variable_lead == Some(code) && p + 1 < limit && line[p + 1] == '[' {
            push(&mut tokens, Kind::Variable, line, p, p + 1);
            p += 1;
            continue;
        }

        // An address that takes `=` and an expression (`SB=1200`, `CR=15`, `X=V1+V2`).
        if let Some(assignment) = &spec.assignment {
            if is_identifier_start(code) {
                let (name_end, q) = identifier_from!(p);
                let indexed = if spec.assignment_index {
                    indexed_assignment_at(line, p, name_end, limit, spec)
                } else {
                    None
                };
                if let Some(indexed) = indexed {
                    let r = skip_space(line, indexed.equals + 1, limit);
                    let value_end = assigned_value_end_at(line, r, limit, spec);
                    let at = push(
                        &mut tokens,
                        Kind::Word,
                        line,
                        p,
                        if value_end > r {
                            value_end
                        } else {
                            indexed.equals + 1
                        },
                    );
                    tokens[at].address = Some(indexed.address);
                    tokens[at].index = Some(indexed.index);
                    if value_end > r {
                        let value_text = text_of(line, r, value_end);
                        tokens[at].value = parse_number(&value_text);
                        tokens[at].value_text = Some(value_text);
                    }
                    p = tokens[at].end;
                    continue;
                }
                if q < limit && line[q] == '=' && line.get(q + 1) != Some(&'=') {
                    if let Some(m) = assignment.match_at(line, p) {
                        if m.end() == name_end {
                            let r = skip_space(line, q + 1, limit);
                            let value_end = assigned_value_end_at(line, r, limit, spec);
                            let at = push(
                                &mut tokens,
                                Kind::Word,
                                line,
                                p,
                                if value_end > r { value_end } else { q + 1 },
                            );
                            tokens[at].address =
                                Some(fold(text_of(line, p, name_end), spec.case_sensitive));
                            if value_end > r {
                                let value_text = text_of(line, r, value_end);
                                tokens[at].value = parse_number(&value_text);
                                tokens[at].value_text = Some(value_text);
                            }
                            p = tokens[at].end;
                            continue;
                        }
                    }
                }
            }
        }

        // P4h: an extra axis of the machine with its value (`AA90`); D7.4: a long address of a
        // packed dialect (`MB40`).
        if spec.long_name_leads.contains(&code) {
            if let Some(found) = long_name_at(line, p, limit, spec) {
                let end = found.value.as_ref().map_or(found.end, |value| value.end);
                let at = push(&mut tokens, Kind::Word, line, p, end);
                if found.long.axis {
                    tokens[at].address = Some(found.long.name.clone());
                    if let Some(value) = found.value {
                        tokens[at].value_text = Some(value.text);
                        tokens[at].value = value.value;
                    }
                } else {
                    let address = text_of(line, p, found.end);
                    describe_word(&mut tokens[at], address, spec, found.value);
                }
                p = end;
                continue;
            }
        }

        if code == '[' {
            let end = expression_end_at(line, p, limit, spec);
            push(&mut tokens, Kind::Expression, line, p, end);
            p = end;
            continue;
        }

        // A sequence name is one token wherever it stands. Away from the head the name needs
        // whitespace in front of it as well as behind it.
        if spec.sequence_names && (p == 0 || is_space(line[p - 1])) {
            if let Some(named) = scan_sequence_name(line, p, limit, spec) {
                let at = push(&mut tokens, Kind::Label, line, named.start, named.end);
                tokens[at].address = Some(fold(
                    text_of(line, named.name_start, named.end),
                    spec.case_sensitive,
                ));
                p = named.end;
                continue;
            }
        }

        // A name the program gives itself (`syntax.names`): one token.
        if spec.names.is_some() {
            let end = name_end_at(line, p, limit, spec);
            if end > p {
                // M9-3: on a profile with calls, a name that stands alone in its block calls
                // the subprogram or cycle of that name without arguments.
                if spec.calls && name_alone_in_block(&tokens, line, end, limit, spec) {
                    let at = push(&mut tokens, Kind::Call, line, p, end);
                    tokens[at].address = Some(fold(text_of(line, p, end), spec.case_sensitive));
                    p = end;
                    continue;
                }
                push(&mut tokens, Kind::Unknown, line, p, end);
                p = end;
                continue;
            }
        }

        if spec.packed {
            if starts {
                let mut end = unknown_start_end_at(line, p, limit, spec);
                if end > p {
                    // Free text in front stays one token (`SPATIAL SPAX`, `syntax.plainTextRun`).
                    if spec.plain_text_run > 0 {
                        end = end.max(plain_text_end_at(line, p, limit, spec));
                    }
                    push_unknown(&mut tokens, line, p, end);
                    unread_from = Some(tokens.len());
                    p = end;
                    continue;
                }
            }
            // M12.5 `syntax.plainTextRun`: free text outside a comment is one unknown token.
            if spec.plain_text_run > 0 && is_letter(code) {
                let end = plain_text_end_at(line, p, limit, spec);
                if end > p {
                    push_unknown(&mut tokens, line, p, end);
                    p = end;
                    continue;
                }
            }
            // One letter is the address; `,R` and `,C` take the comma with them. Not where the
            // control has statements of its own (`syntax.statements`): a comma parts their values
            // (`$FOR P1=1,P3,1`).
            let address_end = if is_letter(code) {
                Some(p + 1)
            } else if code == ','
                && spec.statements.is_none()
                && p + 1 < limit
                && is_letter(line[p + 1])
            {
                Some(p + 2)
            } else {
                None
            };
            if let Some(address_end) = address_end {
                let q = skip_space(line, address_end, limit);
                // D7.7 `syntax.codeSuffix`: in `M3.S1` the point ties the spindle to the M
                // function; it is no decimal point, and `S1` is no speed.
                if let Some((address, pattern)) = &spec.code_suffix {
                    if to_upper(code) == *address {
                        let mut digits = q;
                        while digits < limit && is_digit(line[digits]) {
                            digits += 1;
                        }
                        let end = if digits > q {
                            match_end_at(pattern, line, digits, limit)
                        } else {
                            digits
                        };
                        if end > digits {
                            let at = push(&mut tokens, Kind::Word, line, p, end);
                            let text = text_of(line, q, digits);
                            let value = parse_number(&text);
                            describe_word(
                                &mut tokens[at],
                                text_of(line, p, address_end),
                                spec,
                                Some(ValueRead {
                                    end: digits,
                                    text,
                                    value,
                                }),
                            );
                            tokens[at].index = Some(text_of(line, digits + 1, end));
                            p = end;
                            continue;
                        }
                    }
                }
                let value = read_value(line, q, limit, spec, false);
                let end = value.as_ref().map_or(address_end, |value| value.end);
                let at = push(&mut tokens, Kind::Word, line, p, end);
                describe_word(&mut tokens[at], text_of(line, p, address_end), spec, value);
                p = end;
                continue;
            }
        } else if spec.symbol_addresses.contains(&code) {
            // `syntax.symbolAddresses` (M9-2): Klartext `CYCL DEF 7.1 #5` / `#Q5`.
            let chunk_end = chunk_from!(p);
            if let Some(value) = read_value(line, p + 1, chunk_end, spec, false) {
                if value.end == chunk_end {
                    let at = push(&mut tokens, Kind::Word, line, p, chunk_end);
                    describe_word(&mut tokens[at], text_of(line, p, p + 1), spec, Some(value));
                    p = chunk_end;
                    continue;
                }
            }
        } else if is_letter(code) {
            let chunk_end = chunk_from!(p);
            let mut letters = p;
            while letters < chunk_end && is_letter(line[letters]) {
                letters += 1;
            }
            if letters == chunk_end {
                let at = push(&mut tokens, Kind::Word, line, p, chunk_end);
                describe_word(&mut tokens[at], text_of(line, p, chunk_end), spec, None);
                if starts && unknown_start_end_at(line, p, chunk_end, spec) > p {
                    unread_from = Some(tokens.len());
                }
                p = chunk_end;
                continue;
            }
            // 5h-41: the bracket behind the name of a pattern ends the name (`POS1(X+10`), the
            // closing one the last word between them (`Z+0)`). A block that begins with the name
            // is not read.
            let mut end = chunk_end;
            if !starts {
                if let Some(name) = bracket_name_end_at(line, p, chunk_end, spec) {
                    end = name;
                } else if in_brackets {
                    end = (p..chunk_end)
                        .find(|at| line[*at] == ')')
                        .unwrap_or(chunk_end);
                }
            }
            let mut found = filled_word_at(line, p, end, spec);
            if found.is_none() && end < chunk_end {
                end = chunk_end;
                found = filled_word_at(line, p, end, spec);
            }
            if let Some((value, split)) = found {
                let at = push(&mut tokens, Kind::Word, line, p, end);
                describe_word(&mut tokens[at], text_of(line, p, split), spec, Some(value));
                if starts && unknown_start_end_at(line, p, chunk_end, spec) > p {
                    unread_from = Some(tokens.len());
                }
                p = end;
                continue;
            }
            // Not a word at all: a program name, a path. One token, on to the next chunk.
            if line[p..chunk_end].contains(&')') {
                in_brackets = false;
            }
            push_unknown(&mut tokens, line, p, chunk_end);
            if starts && unknown_start_end_at(line, p, chunk_end, spec) > p {
                unread_from = Some(tokens.len());
            }
            p = chunk_end;
            continue;
        }

        // A value without an address: a jump target, a label number, a right-hand side.
        if is_digit(code)
            || code == spec.decimal_point
            || spec.decimal_point_alt == Some(code)
            || ((code == '+' || code == '-') && !ends_operand(&tokens, spec))
        {
            let stop = if spec.packed { limit } else { chunk_from!(p) };
            let value = read_value(line, p, stop, spec, false);
            // Where words are separated, a number that runs straight into letters is no value
            // but a name that starts with digits (`BEGIN PGM 2.5D_MILLING MM`).
            if let Some(value) = &value {
                if !spec.packed && value.end < stop && is_identifier_start(line[value.end]) {
                    push_unknown(&mut tokens, line, p, stop);
                    p = stop;
                    continue;
                }
            }
            if let Some(value) = value {
                let at = push(&mut tokens, Kind::Word, line, p, value.end);
                tokens[at].value_text = Some(value.text);
                tokens[at].value = value.value;
                p = value.end;
                continue;
            }
        }

        if spec.operators.contains(&code) {
            if code == '(' && unread_from.is_none() && ends_bracket_name(&tokens, spec) {
                in_brackets = true;
            } else if code == ')' {
                in_brackets = false;
            }
            push(&mut tokens, Kind::Operator, line, p, p + 1);
            p += 1;
            continue;
        }

        push_unknown(&mut tokens, line, p, p + 1);
        p += 1;
    }
    if let Some(from) = unread_from {
        unread_words(&mut tokens[from..]);
    }

    if let Some(start) = continuation_start {
        let mut end = line.len();
        while end > start && is_space(line[end - 1]) {
            end -= 1;
        }
        push(&mut tokens, Kind::Continuation, line, start, end);
        push_space(&mut tokens, line, end, line.len());
    }

    (
        tokens,
        LineState {
            continuation: continuation_start.is_some(),
            comment: opens_comment,
            in_brackets: in_brackets && continuation_start.is_some(),
        },
    )
}

/// Where the words of the block on `line` begin, behind skip marks, block number and label: the
/// position [`tokenize_chars`] has reached there. Of a line that is not the tail of another one.
fn block_start_of(line: &[char], spec: &LexSpec) -> usize {
    let mut limit = line.len();
    if let Some(m) = spec.continuation.as_ref().and_then(|re| re.search(line)) {
        limit = m.start();
    }
    let skips_at = |from: usize| -> usize {
        let mut at = from;
        loop {
            let end = scan_skip(line, at, limit, spec);
            if end == at {
                return at;
            }
            at = skip_space(line, end, limit);
            if !spec.skip.as_ref().is_some_and(|skip| skip.levels) {
                return at;
            }
        }
    };

    let mut p = skip_space(line, 0, limit);
    if p == 0 {
        if let Some(m) = spec.header.as_ref().and_then(|re| re.match_at(line, 0)) {
            let end = m.end().min(limit);
            if end > 0 {
                return skip_space(line, end, limit);
            }
        }
    }
    if spec.skip.as_ref().is_some_and(|skip| skip.before) {
        p = skips_at(p);
    }
    let label = label_span_of(line, spec);
    if let Some(found) = label.as_ref().filter(|found| found.start == p) {
        return skip_space(line, found.end, limit);
    }
    let end = match scan_sequence_name(line, p, limit, spec) {
        Some(named) => named.end,
        None => match scan_block_number(line, p, limit, spec) {
            Some(block) => block.end,
            None => return p,
        },
    };
    p = skip_space(line, end, limit);
    if spec.skip.as_ref().is_some_and(|skip| skip.after) {
        p = skips_at(p);
    }
    match label {
        Some(found) if found.start == p => skip_space(line, found.end, limit),
        _ => p,
    }
}

/// D7.7: whether `line` closes a comment over several lines (`syntax.blockComment.end`).
fn closes_comment(line: &[char], spec: &LexSpec) -> bool {
    match &spec.block_comment {
        Some((_, closing)) => {
            let at = block_start_of(line, spec);
            match_end_at(closing, line, at, line.len()) > at
        }
        None => false,
    }
}

/// D7.7: what `line` does to a comment over several lines (`syntax.blockComment`): `Some(true)`
/// where it opens one, `Some(false)` where it closes one, `None` where it holds neither statement
/// or the dialect has no such comment (`commentStepOf` in `tokenizer.ts`).
pub fn comment_step_of(line: &[char], cp: &CompiledProfile) -> Option<bool> {
    let (opening, closing) = cp.spec.block_comment.as_ref()?;
    let at = block_start_of(line, &cp.spec);
    if match_end_at(closing, line, at, line.len()) > at {
        return Some(false);
    }
    (match_end_at(opening, line, at, line.len()) > at).then_some(true)
}

/// D7.7: whether this dialect has a comment over several lines at all (`syntax.blockComment`).
pub fn has_block_comments(cp: &CompiledProfile) -> bool {
    cp.spec.block_comment.is_some()
}

/// Where the string that starts at `p` ends (exclusive), and whether a quote mark closes it.
pub fn string_at(line: &[char], p: usize, cp: &CompiledProfile) -> (usize, bool) {
    let end = string_end_at(line, p, line.len(), &cp.spec);
    (end, end > p + 1 && line[end - 1] == '"')
}

/// D7.7: whether a name in brackets (`[HOLES]`) is a label of this dialect.
pub fn has_bracket_labels(cp: &CompiledProfile) -> bool {
    let line = ['[', 'A', ']'];
    label_span_of(&line, &cp.spec).is_some_and(|found| found.start == 0 && found.end == line.len())
}

/// True when `line` belongs to the block **above** it by a marker at its start
/// (`syntax.continuationStart`, Okuma `$`).
pub fn continues_block(line: &str, cp: &CompiledProfile) -> bool {
    match &cp.patterns.continuation_start {
        Some(pattern) => {
            let chars: Vec<char> = line.chars().collect();
            pattern.is_match(&chars)
        }
        None => false,
    }
}

/// The block number of a line: its digits as written, and the span of the whole block number
/// including its prefix.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlockNumber {
    /// The digits as they were written. Python hands out `int(text)` beside it; here the
    /// reader that needs the number parses the digits, which may be more than a `u64` holds.
    pub text: String,
    pub start: usize,
    /// Behind the digits, and behind the target mark when there is one (`mark`).
    pub end: usize,
    /// D7.7: [`Token::mark`] of the block number (`:` for `N90:`).
    pub mark: Option<String>,
}

/// The block number of a line, or `None`. Mirrors `block_number_of`.
pub fn block_number_of(line: &str, cp: &CompiledProfile) -> Option<BlockNumber> {
    let spec = &cp.spec;
    let line: Vec<char> = line.chars().collect();
    let line = &line[..];
    let limit = line.len();

    let mut p = skip_space(line, 0, limit);
    if let Some(skip) = &spec.skip {
        if skip.before {
            loop {
                let end = scan_skip(line, p, limit, spec);
                if end == p {
                    break;
                }
                p = skip_space(line, end, limit);
                if !skip.levels {
                    break;
                }
            }
        }
    }

    let block = scan_block_number(line, p, limit, spec)?;
    Some(BlockNumber {
        text: text_of(line, block.digits_start, block.digits_end),
        start: block.start,
        end: block.end,
        mark: (block.digits_end < block.end).then(|| text_of(line, block.digits_end, block.end)),
    })
}

/// The characters of a program name that the mask turns into `_`.
fn mask_name(text: &[char]) -> String {
    text.iter()
        .map(|c| if c.is_ascii_alphanumeric() { '_' } else { *c })
        .collect()
}

fn find_char(line: &[char], wanted: char, from: usize, to: usize) -> Option<usize> {
    (from..to.min(line.len())).find(|i| line[*i] == wanted)
}

/// True when a bracket expression between `start` and `limit` holds a character that can
/// start a span the mask changes (`_expression_holds_lead`).
fn expression_holds_lead(line: &[char], start: usize, limit: usize, spec: &LexSpec) -> bool {
    let mut open_at = find_char(line, '[', start, limit);
    while let Some(open) = open_at {
        let leads = match &spec.mask_leads {
            Some(leads) => leads,
            None => return true,
        };
        let end = expression_end_at(line, open, limit, spec);
        // The search runs over the rest of the line, as the Python one does.
        if let Some(found) = (open + 1..line.len()).find(|i| leads.contains(&line[*i])) {
            if found < end {
                return true;
            }
        }
        open_at = if end < limit {
            find_char(line, '[', end, limit)
        } else {
            None
        };
    }
    false
}

/// The mask written from the tokens of the line (`_mask_by_tokens`).
fn mask_by_tokens(line: &[char], cp: &CompiledProfile, limit: usize, in_comment: bool) -> String {
    let spec = &cp.spec;
    let mut masked = String::new();
    let mut copied = 0;
    let state = in_comment.then_some(LineState {
        continuation: false,
        comment: true,
        in_brackets: false,
    });
    for token in tokenize_chars(line, cp, state).0 {
        if token.kind == Kind::Comment {
            masked.extend(&line[copied..token.start]);
            masked.extend(std::iter::repeat_n(' ', token.end - token.start));
            copied = token.end;
        } else if token.kind == Kind::ProgramMarker
            && token.start < limit
            && program_name_end_at(line, token.start, limit, spec) == token.end
        {
            masked.extend(&line[copied..token.start]);
            masked.push_str(&mask_name(&line[token.start..token.end]));
            copied = token.end;
        }
    }
    if copied == 0 {
        return line.iter().collect();
    }
    masked.extend(&line[copied..]);
    masked
}

/// `line` with every comment blanked out, same length. Mirrors `mask_comments`.
///
/// Every code pattern of a profile runs against the masked line, so `(T1 M6)` inside a
/// comment is never a tool change. Strings stay as they are; a program name
/// (`syntax.programNames`) has each letter and digit turned into `_`.
pub fn mask_comments(line: &str, cp: &CompiledProfile) -> String {
    mask_comments_in(line, cp, false)
}

/// [`mask_comments`] of a line that may stand in a comment over several lines (D7.7,
/// [`LineState::comment`]).
pub fn mask_comments_in(line: &str, cp: &CompiledProfile, in_comment: bool) -> String {
    let chars: Vec<char> = line.chars().collect();
    mask_chars_in(&chars, cp, in_comment)
}

/// [`mask_comments`] for a line that is already a slice of characters.
pub fn mask_chars(line: &[char], cp: &CompiledProfile) -> String {
    mask_chars_in(line, cp, false)
}

/// [`mask_comments_in`] for a line that is already a slice of characters.
pub fn mask_chars_in(line: &[char], cp: &CompiledProfile, in_comment: bool) -> String {
    let spec = &cp.spec;
    // D7.7: the tokenizer decides what a comment over several lines covers.
    if spec.block_comment.is_some() && (in_comment || comment_step_of(line, cp).is_some()) {
        return mask_by_tokens(line, cp, line.len(), in_comment);
    }

    let mut limit = line.len();
    if let Some(continuation) = &spec.continuation {
        if let Some(m) = continuation.search(line) {
            limit = m.start();
        }
    }

    let mut masked = String::new();
    let mut copied = 0;
    let mut p = 0;

    if let Some(section_heading) = &spec.section_heading {
        if let Some(star) = line.iter().position(|c| *c == '*') {
            if star < limit && section_heading.is_match(line) {
                masked.extend(&line[..star]);
                masked.extend(std::iter::repeat_n(' ', limit - star));
                copied = limit;
                p = limit;
            }
        }
    }

    if p == 0 {
        if let Some(header) = &spec.header {
            if let Some(m) = header.match_at(line, 0) {
                if m.end() > 0 {
                    p = m.end().min(limit);
                }
            }
        }
    }

    let finish = |masked: String, copied: usize| -> String {
        if copied == 0 {
            return line.iter().collect();
        }
        let mut out = masked;
        out.extend(&line[copied..]);
        out
    };

    // Whole-line shortcut: nothing this profile masks starts between `p` and `limit`.
    if p < limit {
        if let Some(leads) = &spec.mask_leads {
            let found = (p..line.len()).find(|i| leads.contains(&line[*i]));
            if found.is_none_or(|at| at >= limit) {
                return finish(masked, copied);
            }
        }
    }

    // A bracket expression is read whole by the tokenizer, an unclosed one to the line end
    // (B1): where one holds a comment marker, a quote or a name lead, the tokens decide.
    if p < limit && expression_holds_lead(line, p, limit, spec) {
        return mask_by_tokens(line, cp, limit, false);
    }

    while p < limit {
        let c = line[p];
        // Only in a dialect that has strings. A string is code, not text: skip it whole so
        // it cannot open a comment.
        if spec.strings && c == '"' {
            p = string_end_at(line, p, limit, spec);
            continue;
        }
        let marker = match comment_at(line, p, spec) {
            Some(marker) => marker,
            None => {
                let name_end = program_name_end_at(line, p, limit, spec);
                if name_end > p {
                    masked.extend(&line[copied..p]);
                    masked.push_str(&mask_name(&line[p..name_end]));
                    copied = name_end;
                    p = name_end;
                } else {
                    p += 1;
                }
                continue;
            }
        };
        let end = comment_end_at(line, p, limit, marker, spec).max(p + 1);
        masked.extend(&line[copied..p]);
        masked.extend(std::iter::repeat_n(' ', end - p));
        copied = end;
        p = end;
    }

    finish(masked, copied)
}

// ---------------------------------------------------------------------------
// Numbers
// ---------------------------------------------------------------------------

/// `raw` split into sign, integer part and fraction, or `None` when it is not a number.
///
/// The accepted grammar is `[+-] ( digits [ '.' [digits] ] | '.' digits )`: no exponent, no
/// thousands separator, and the whole string has to be the number. Mirrors `parse_number`.
pub fn parse_number(raw: &str) -> Option<NumericLiteral> {
    let bytes = raw.as_bytes();
    if bytes.is_empty() {
        return None;
    }
    let mut i = 0;
    let mut sign = "";
    if bytes[0] == b'+' || bytes[0] == b'-' {
        sign = if bytes[0] == b'+' { "+" } else { "-" };
        i = 1;
    }

    let int_start = i;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    let int_part = &raw[int_start..i];

    let mut frac_part: Option<&str> = None;
    let mut has_point = false;
    if i < bytes.len() && bytes[i] == b'.' {
        has_point = true;
        i += 1;
        let frac_start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        frac_part = Some(&raw[frac_start..i]);
    }

    if i != bytes.len() {
        return None; // trailing text: '10mm', '1.2.3', '10 '
    }
    if int_part.is_empty() && frac_part.is_none_or(str::is_empty) {
        return None; // '', '+', '.', '-.'
    }

    Some(NumericLiteral {
        raw: raw.to_string(),
        sign: sign.to_string(),
        int_part: int_part.to_string(),
        frac_part: frac_part.map(str::to_string),
        has_point,
    })
}

/// Adds one to a string of digits, carrying to the left: `"199"` → `"200"`.
fn increment(digits: &str) -> String {
    let mut out: Vec<u8> = digits.bytes().collect();
    for i in (0..out.len()).rev() {
        if out[i] == b'9' {
            out[i] = b'0';
            continue;
        }
        out[i] += 1;
        return String::from_utf8(out).expect("digits are ASCII");
    }
    format!("1{}", String::from_utf8(out).expect("digits are ASCII"))
}

/// Rounds `int_part.frac_part` to `decimals` places, half away from zero.
fn round_digits(int_part: &str, frac_part: &str, decimals: usize) -> (String, String) {
    if frac_part.len() <= decimals {
        return (
            int_part.to_string(),
            format!("{}{}", frac_part, "0".repeat(decimals - frac_part.len())),
        );
    }
    let head = format!(
        "{}{}",
        if int_part.is_empty() { "0" } else { int_part },
        &frac_part[..decimals]
    );
    let digits = if frac_part.as_bytes()[decimals] >= b'5' {
        increment(&head)
    } else {
        head
    };
    let cut = digits.len() - decimals;
    (digits[..cut].to_string(), digits[cut..].to_string())
}

fn is_zero(digits: &str) -> bool {
    digits.bytes().all(|b| b == b'0')
}

/// The profile's `numberFormat`, with the missing fields defaulted to the format that
/// changes nothing (`decimals: 'keep'`, `trailingZeros: 'keep'`, `keepPoint: true`,
/// `plusSign: 'keep'`).
pub fn number_format_of(profile: &Json) -> Json {
    let mut fmt = Obj::new();
    fmt.insert("decimals", Json::from("keep"));
    fmt.insert("trailingZeros", Json::from("keep"));
    fmt.insert("keepPoint", Json::Bool(true));
    fmt.insert("plusSign", Json::from("keep"));
    if let Some(given) = profile.get("numberFormat").as_obj() {
        for (key, value) in given.iter() {
            if !value.is_null() {
                fmt.insert(key, value.clone());
            }
        }
    }
    Json::Obj(fmt)
}

/// An exact decimal string written the way the profile asks for. Mirrors `format_number`;
/// see its docstring for the rules. `Err` when `decimal` is not a decimal number.
pub fn format_number(
    decimal: &str,
    original: Option<&NumericLiteral>,
    fmt: &Json,
    decimal_point_significant: bool,
) -> Result<String, String> {
    let parsed = match parse_number(py_strip(decimal)) {
        Some(parsed) => parsed,
        None => {
            return Err(format!(
                "format_number: not a decimal number: {:?}",
                decimal
            ))
        }
    };

    let written = match original {
        Some(original) => original.frac_part.as_deref().unwrap_or("").len(),
        None => parsed.frac_part.as_deref().unwrap_or("").len(),
    };
    let decimals = match fmt.as_obj().and_then(|obj| obj.get("decimals")) {
        None => written,
        Some(Json::Str(text)) if text == "keep" => written,
        Some(Json::Int(count)) => (*count).max(0) as usize,
        Some(Json::Float(count)) if count.is_finite() => count.trunc().max(0.0) as usize,
        Some(Json::Bool(flag)) => *flag as usize,
        Some(Json::Str(text)) => match py_strip(text).parse::<i64>() {
            Ok(count) => count.max(0) as usize,
            Err(_) => {
                return Err(format!(
                    "format_number: not a count of decimals: {:?}",
                    text
                ))
            }
        },
        Some(_) => return Err("format_number: not a count of decimals".to_string()),
    };

    let (int_part, mut fraction) = round_digits(
        &parsed.int_part,
        parsed.frac_part.as_deref().unwrap_or(""),
        decimals,
    );
    if fmt.get("trailingZeros").as_str() == Some("drop") {
        fraction.truncate(fraction.trim_end_matches('0').len());
    }

    // The point: needed by a fraction, otherwise the profile and the written form decide.
    let had_point = original.map_or(parsed.has_point, |original| original.has_point);
    let wants_point = match original {
        Some(original) if decimal_point_significant => original.has_point,
        _ => fmt.get("keepPoint").is_true() && had_point,
    };
    let point = !fraction.is_empty() || wants_point;

    // `^0+(?=\d)`: leading zeros go, the last digit stays.
    let stripped = int_part.trim_start_matches('0');
    let mut integer = if stripped.is_empty() && !int_part.is_empty() {
        "0".to_string()
    } else {
        stripped.to_string()
    };
    // `F.15` was written without its leading zero; keep that as long as it stays below one.
    if original.is_some_and(|original| original.int_part.is_empty())
        && (integer.is_empty() || integer == "0")
    {
        integer = String::new();
    } else if integer.is_empty() {
        integer = "0".to_string();
    }
    if integer.is_empty() && fraction.is_empty() {
        integer = "0".to_string();
    }

    let negative = parsed.sign == "-" && !(is_zero(&integer) && is_zero(&fraction));
    let plus = fmt.get("plusSign").as_str();
    let plus_wanted = match plus {
        Some("always") => true,
        Some("keep") => {
            original.map_or(parsed.sign.as_str(), |original| original.sign.as_str()) == "+"
        }
        // P4a integration (plan §7 #308): a word written with a sign of either kind keeps one
        // (Klartext `Y-2.5` turned positive is `Y+12.5`); one written without stays so.
        Some("signed") => original.map_or(parsed.sign == "+", |original| !original.sign.is_empty()),
        _ => false,
    };
    let sign = if negative {
        "-"
    } else if plus_wanted {
        "+"
    } else {
        ""
    };

    // The Klartext decimal comma (§7.16 / R4): a rewrite keeps the separator the value was
    // written with.
    let separator = if original.is_some_and(|original| original.raw.contains(',')) {
        ","
    } else {
        "."
    };

    Ok(format!(
        "{}{}{}{}",
        sign,
        integer,
        if point { separator } else { "" },
        fraction
    ))
}

/// `literal` as decimal text with a point, whatever it was written with (`_decimal_text`).
pub fn decimal_text(literal: &NumericLiteral) -> String {
    let frac = literal.frac_part.as_deref().unwrap_or("");
    format!(
        "{}{}{}{}",
        literal.sign,
        if literal.int_part.is_empty() {
            "0"
        } else {
            &literal.int_part
        },
        if literal.has_point { "." } else { "" },
        if literal.has_point { frac } else { "" }
    )
}

/// `parse_number`, plus a comma retried as the point when the strict parse fails
/// (`_lenient_number`).
pub fn lenient_number(raw: &str) -> Option<NumericLiteral> {
    let value = parse_number(raw);
    if value.is_some() || !raw.contains(',') {
        return value;
    }
    let mut alt = parse_number(&raw.replace(',', "."))?;
    alt.raw = raw.to_string();
    Some(alt)
}

/// The product of two strings of digits, as a string of digits without leading zeros.
fn multiply_digits(a: &str, b: &str) -> String {
    let a: Vec<u32> = a.bytes().rev().map(|d| (d - b'0') as u32).collect();
    let b: Vec<u32> = b.bytes().rev().map(|d| (d - b'0') as u32).collect();
    let mut out = vec![0u32; a.len() + b.len() + 1];
    for (i, x) in a.iter().enumerate() {
        let mut carry = 0;
        for (j, y) in b.iter().enumerate() {
            let total = out[i + j] + x * y + carry;
            out[i + j] = total % 10;
            carry = total / 10;
        }
        let mut k = i + b.len();
        while carry > 0 {
            let total = out[k] + carry;
            out[k] = total % 10;
            carry = total / 10;
            k += 1;
        }
    }
    while out.len() > 1 && *out.last().unwrap() == 0 {
        out.pop();
    }
    out.iter()
        .rev()
        .map(|d| char::from(b'0' + *d as u8))
        .collect()
}

/// `raw` multiplied by `percent` percent, as an exact decimal string. Mirrors
/// `scale_decimal`: the product is exact, never in exponent notation, and carries no
/// trailing zeros. `Err` when either argument is not a decimal number.
pub fn scale_decimal(raw: &str, percent: &str) -> Result<String, String> {
    let left = lenient_number(py_strip(raw))
        .ok_or_else(|| format!("scale_decimal: not a decimal number: {:?}", raw))?;
    let right = lenient_number(py_strip(percent))
        .ok_or_else(|| format!("scale_decimal: not a percentage: {:?}", percent))?;

    let frac = |literal: &NumericLiteral| literal.frac_part.clone().unwrap_or_default();
    let digits = |literal: &NumericLiteral| format!("{}{}", literal.int_part, frac(literal));
    let product = multiply_digits(&digits(&left), &digits(&right));
    // The two fractions, and the two places the division by a hundred shifts.
    let places = frac(&left).len() + frac(&right).len() + 2;
    let padded = if product.len() <= places {
        format!("{}{}", "0".repeat(places + 1 - product.len()), product)
    } else {
        product
    };
    let cut = padded.len() - places;
    let negative = (left.sign == "-") != (right.sign == "-");
    let text = format!(
        "{}{}.{}",
        if negative { "-" } else { "" },
        &padded[..cut],
        &padded[cut..]
    );
    Ok(text.trim_end_matches('0').trim_end_matches('.').to_string())
}

// ---------------------------------------------------------------------------
// Codes
// ---------------------------------------------------------------------------

/// The canonical form of a written code: `G01` → `G1`, `cycl  def 200` → `CYCL DEF 200`.
///
/// Mirrors `normalize_code`: case is ignored, zero padding is dropped, a decimal part is
/// kept (`G54.1`), whitespace inside a multi-word code collapses to one space, and a single
/// address letter written apart from its digits joins up (`G 83` → `G83`).
pub fn normalize_code(code: &str) -> String {
    let upper = code.to_uppercase();
    // `\s+` under `re.ASCII` → one space.
    let mut packed = String::with_capacity(upper.len());
    let mut in_space = false;
    for c in py_strip(&upper).chars() {
        if matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0b' | '\x0c') {
            if !in_space {
                packed.push(' ');
            }
            in_space = true;
        } else {
            packed.push(c);
            in_space = false;
        }
    }
    let mut chars: Vec<char> = packed.chars().collect();

    // `^([A-Z]) (?=[-+.]?\d)`: the letter and its number join up.
    if chars.len() >= 3 && chars[0].is_ascii_uppercase() && chars[1] == ' ' {
        let digit_at = |i: usize| chars.get(i).is_some_and(|c| c.is_ascii_digit());
        if digit_at(2) || (matches!(chars[2], '-' | '+' | '.') && digit_at(3)) {
            chars.remove(1);
        }
    }

    // `^([A-Z]+)0+(?=\d)`: the zero padding goes, the last digit stays.
    let letters = chars.iter().take_while(|c| c.is_ascii_uppercase()).count();
    if letters > 0 {
        let zeros = chars[letters..].iter().take_while(|c| **c == '0').count();
        let digit_behind = chars
            .get(letters + zeros)
            .is_some_and(|c| c.is_ascii_digit());
        let drop = if zeros == 0 {
            0
        } else if digit_behind {
            zeros
        } else {
            zeros - 1
        };
        chars.drain(letters..letters + drop);
    }
    chars.into_iter().collect()
}

/// The exact value of a literal (`decimal_of` for a `NumericLiteral`). Not `raw` read as a
/// number: a Klartext decimal comma stays in `raw` (`F500,5`), so the value is built from
/// the parsed parts.
pub fn decimal_of(literal: &NumericLiteral) -> Decimal {
    Decimal::parse(&decimal_text(literal)).expect("a literal is a decimal number")
}

/// The exact value of the text of a number (`decimal_of` for a string): blanks around it
/// are dropped and a comma is retried as the point. `None` for anything that is not a number.
pub fn decimal_of_text(text: &str) -> Option<Decimal> {
    lenient_number(py_strip(text)).map(|literal| decimal_of(&literal))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_parse_as_written() {
        let n = parse_number("-10.").unwrap();
        assert_eq!(
            (
                n.sign.as_str(),
                n.int_part.as_str(),
                n.frac_part.as_deref(),
                n.has_point
            ),
            ("-", "10", Some(""), true)
        );
        let n = parse_number(".5").unwrap();
        assert_eq!(
            (n.int_part.as_str(), n.frac_part.as_deref()),
            ("", Some("5"))
        );
        for text in ["", "+", ".", "-.", "10mm", "1.2.3", "10 ", "1e3", "1,5"] {
            assert!(parse_number(text).is_none(), "{:?}", text);
        }
    }

    #[test]
    fn scaling_is_exact() {
        assert_eq!(scale_decimal("1234.5", "90").unwrap(), "1111.05");
        assert_eq!(scale_decimal("100", "100").unwrap(), "100");
        assert_eq!(scale_decimal("-0.0", "50").unwrap(), "-0");
        assert_eq!(scale_decimal("500,5", "10").unwrap(), "50.05");
        assert_eq!(scale_decimal(".5", "12.5").unwrap(), "0.0625");
        assert_eq!(scale_decimal("007", "100").unwrap(), "7");
        assert!(scale_decimal("X", "100").is_err());
    }

    /// 5d-09, 5d-58: the twin of the test in `tokenizer.test.ts`.
    #[test]
    fn a_packed_word_behind_an_equals_word_is_no_word_where_it_could_be_a_name() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../tests/fixtures");
        let texts = |dialect: &str, line: &str| -> Vec<String> {
            let path = format!("{root}/resolved/profiles/{dialect}.json");
            let profile = Json::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
            let cp = compile_profile(&profile).unwrap();
            let (tokens, _) = tokenize_line(line, &cp, None);
            tokens.into_iter().map(|token| token.text).collect()
        };
        // `R1Y` is no name on Sinumerik, `LAENGEY` is one.
        assert_eq!(texts("sinumerik", "X=R1Y=R2"), ["X=R1", "Y=R2"]);
        assert_eq!(texts("sinumerik", "X=R1Y50"), ["X=R1", "Y50"]);
        assert_eq!(texts("sinumerik", "X=LAENGEY50"), ["X=LAENGEY50"]);
        // No packed words have an underscore.
        for line in ["X1_POS=5", "X10Y20_A=5", "X1_POS[2]=5"] {
            assert_eq!(texts("sinumerik", line), [line]);
        }
        assert_eq!(texts("okuma-osp", "X=V1Y=V2"), ["X=V1", "Y=V2"]);
        for (dialect, line) in [
            ("okuma-osp", "X=DIA1Z=5F300"),
            ("okuma-osp", "X=VC1Y=5F300"),
            ("okuma-osp-mill", "X=DIA1F0.2"),
            ("sinumerik", "X=$AC_TIMERF300"),
        ] {
            assert_eq!(texts(dialect, line), [line]);
        }
        // A variable of the control, a closed bracket and a function end the value (5d-67).
        for (dialect, value) in [
            ("sinumerik", "X=R1"),
            ("sinumerik", "X=R1+R2"),
            ("sinumerik", "X=(R1+5)"),
            ("sinumerik", "X=2*R1"),
            ("sinumerik", "X=10*SIN(30)"),
            ("sinumerik-mill", "X=$AA_IM[X]"),
            ("okuma-osp-mill", "X=VC1"),
        ] {
            let line = format!("{value}Y5F300");
            assert_eq!(texts(dialect, &line), [value, "Y5", "F300"]);
        }
        // An address with an index begins a word (5d-73).
        assert_eq!(texts("sinumerik", "X=R1POS[Z]=40"), ["X=R1", "POS[Z]=40"]);
        assert_eq!(
            texts("sinumerik", "POS[X]=100FA[X]=200"),
            ["POS[X]=100", "FA[X]=200"]
        );
        // An operator of the formula starts no word.
        for (dialect, line) in [
            ("sinumerik", "X=10DIV3"),
            ("sinumerik", "X=(10)MOD3"),
            ("sinumerik", "X=10B_AND3"),
            ("sinumerik", "X=R1DIV3"),
            ("sinumerik", "X=2*(R1)MOD3"),
            ("okuma-osp", "X=10MOD3"),
            ("okuma-osp-mill", "X=10AND3"),
            ("fagor-8065", "X1=10MOD3"),
        ] {
            assert_eq!(texts(dialect, line), [line]);
        }
        // 5d-72: a formula with blanks is one value, and ends where no operand follows.
        for (dialect, line, first) in [
            ("sinumerik", "X=10 * 3 Y5", "X=10 * 3"),
            ("sinumerik", "X=10 DIV 3 Y5", "X=10 DIV 3"),
            ("sinumerik", "X=10* 3 Y5", "X=10* 3"),
            ("sinumerik", "X=(10 + 5) * 2 Y5", "X=(10 + 5) * 2"),
            ("sinumerik", "X=R1*(5 + R2)F300", "X=R1*(5 + R2)"),
            ("sinumerik", "X=10 + Y5", "X=10 +"),
            ("sinumerik", "X=10 G1", "X=10"),
            ("sinumerik", "X=10 MOD=5", "X=10"),
            ("sinumerik", "X=10 DIV", "X=10"),
            ("okuma-osp-mill", "X = 12.3 + VC1 Y5", "X = 12.3 + VC1"),
            ("okuma-osp", "X=10 /Z5", "X=10"),
            ("fagor-8065", "X1=P1 ** 2 Y5", "X1=P1 ** 2"),
        ] {
            assert_eq!(texts(dialect, line)[0], first, "{line}");
        }
        assert_eq!(
            texts("okuma-osp", "X=[1 + 2]M8")[0],
            texts("okuma-osp", "X=[1 + 2]")[0]
        );
    }

    /// The same lines as "the words between the brackets of a pattern" in tokenizer.test.ts.
    #[test]
    fn the_words_of_a_pattern_end_at_its_bracket() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../tests/fixtures/resolved/profiles/heidenhain-klartext.json"
        );
        let profile = Json::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
        let cp = compile_profile(&profile).unwrap();
        let read = |line: &str, state: Option<LineState>| {
            let (tokens, next) = tokenize_line(line, &cp, state);
            let texts: Vec<String> = tokens
                .into_iter()
                .filter(|token| !matches!(token.kind, Kind::Whitespace | Kind::BlockNumber))
                .map(|token| token.text)
                .collect();
            (texts.join("|"), next)
        };
        for (line, texts) in [
            (
                "4 PATTERN DEF POS1 (X+25 Y+33.5) POS2 (X+15 Y+3 Z+0)",
                "PATTERN DEF|POS1|(|X+25|Y+33.5|)|POS2|(|X+15|Y+3|Z+0|)",
            ),
            (
                "4 PATTERN DEF POS1(X+25 IY+33,5)POS2( X+15 Y+3 Z+Q5)",
                "PATTERN DEF|POS1|(|X+25|IY+33,5|)|POS2|(|X+15|Y+3|Z+Q5|)",
            ),
            (
                "4 PATTERN DEF PITCHCIRC1 (X+25 D80 NUM8 Z +0)",
                "PATTERN DEF|PITCHCIRC1|(|X+25|D80|NUM8|Z|+|0|)",
            ),
            (
                "4 PATTERN DEF POS1 (X+25 Y+3A) L Y+1)",
                "PATTERN DEF|POS1|(|X+25|Y+3A)|L|Y+1)",
            ),
            ("4 CALL PGM POS1(X+1).H", "CALL PGM|POS1(X+1).H"),
            ("4 Q1 = (Q2 + X5) * SIN(Q3)", "Q1|=|(|Q2|+|X5)|*|SIN(Q3)"),
            ("4 L X+1 (Y+2)", "L|X+1|(|Y+2)"),
            ("4 L X+1 ABC1(Y+2)", "L|X+1|ABC1(Y+2)"),
            ("4 POS1(X+10 Y+2 Z+0)", "POS1(X+10|Y+2|Z+0)"),
        ] {
            assert_eq!(read(line, None).0, texts, "{line}");
        }
        let (_, open) = read("4 PATTERN DEF POS1 (X+25 ~", None);
        let (texts, open) = read("  Y+33,5) POS2(X+1 ~", Some(open));
        assert_eq!(texts, "Y+33,5|)|POS2|(|X+1|~");
        let (texts, closed) = read("  Z+0) ~", Some(open));
        assert_eq!(texts, "Z+0|)|~");
        assert_eq!(read("  Z+0) ~", Some(closed)).0, "Z+0)|~");
    }

    #[test]
    fn codes_normalize() {
        for (written, canonical) in [
            ("G01", "G1"),
            ("g00", "G0"),
            ("G0", "G0"),
            ("G54.1", "G54.1"),
            ("cycl  def 200", "CYCL DEF 200"),
            ("G 83", "G83"),
            ("CALL LBL", "CALL LBL"),
            ("M003", "M3"),
            ("G000", "G0"),
            ("X -5", "X-5"),
            ("X -.5", "X -.5"),
            (" m30 ", "M30"),
        ] {
            assert_eq!(normalize_code(written), canonical, "{}", written);
        }
    }
}
