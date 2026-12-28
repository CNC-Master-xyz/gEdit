//! What a Fagor CNC 8065 runs that does not stand where it runs: a stored text (`"NAME"`, given
//! by `#DEF "NAME"="block"`), a called part of the file (`LL NAME`, `%L NAME`), a called file, and
//! `#ROTATEMZ1 P5`, which puts the tool of a turret place into use.
//!
//! The Tool List and Check Program read the lines in their order and follow none of these. This
//! module says at which lines they may be wrong from then on, so that Check Program is silent and
//! the Tool List says so.
//!
//! 8065 programming manual, Ref. 1309: stored texts p. 344-345 (they stay in the control for later
//! programs, so a name this file does not define is no error), `#ROTATEMZ` p. 107, `%L NAME` in
//! front of the main program p. 215 and 217, the calls p. 219-221. Error 1160 p. 30: no part of the
//! file has the name behind `LL`.

use std::collections::HashMap;

use crate::lex::{self, CompiledProfile, Kind, LineState, Token};

/// What blocks that are not read in place may do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Does {
    /// They may change the tool: a tool word, `M6`, `#ROTATEMZ`.
    pub tool: bool,
    /// The spindle, the tool or another state can be different behind them.
    pub state: bool,
    /// They may end the program or the part.
    pub ends: bool,
}

impl Does {
    const ANYTHING: Does = Does {
        tool: true,
        state: true,
        ends: true,
    };
    /// A file: gEdit has not read it, on this control as on every other one.
    const A_FILE: Does = Does {
        tool: false,
        ..Does::ANYTHING
    };
    const TURNS_THE_TURRET: Does = Does {
        tool: true,
        state: true,
        ends: false,
    };

    fn and(self, other: Does) -> Does {
        Does {
            tool: self.tool || other.tool,
            state: self.state || other.state,
            ends: self.ends || other.ends,
        }
    }
}

/// The lines that run something that is not read there.
#[derive(Debug, Default)]
pub struct Unseen {
    /// By the index of the line: what it runs, as written, and what that may do.
    pub places: HashMap<usize, (String, Does)>,
    /// `LL NAME` without a `%L NAME` in the file: the index of the line, and the name.
    pub missing: Vec<(usize, String)>,
}

/// A call or a use on a line.
enum Use {
    /// `LL NAME`: a part of this file.
    Part(String),
    /// `#CALL NAME`: a part of this file, or a file.
    PartOrFile(String),
    /// `L NAME`, `#EXEC ["NAME"]`, a name with a folder or from a parameter.
    File,
    /// `"NAME"` as a block or a part of one.
    Text(String),
    Turret,
}

impl Unseen {
    /// The places of a program, or `None` for a language without these forms.
    pub fn of<'l>(
        cp: &CompiledProfile,
        lines: impl IntoIterator<Item = &'l str>,
    ) -> Option<Unseen> {
        let fagor = !cp.profile.get("syntax").get("macros").is_null()
            && cp.keywords.iter().any(|name| name == "#PCALL");
        if !fagor {
            return None;
        }
        // `%L NAME` and `#DEF "NAME"`: what the blocks of each do. A text counts from its line on.
        let mut parts: HashMap<String, Does> = HashMap::new();
        let mut texts: HashMap<String, (usize, Does)> = HashMap::new();
        let mut uses: Vec<(usize, String, Use)> = Vec::new();
        let mut headed = false;
        let mut part: Option<String> = None;
        let mut state: Option<LineState> = None;
        for (index, line) in lines.into_iter().enumerate() {
            let (tokens, next) = lex::tokenize_line(line, cp, state);
            state = Some(next);
            let tokens: Vec<Token> = tokens
                .into_iter()
                .filter(|t| !matches!(t.kind, Kind::Whitespace | Kind::Comment))
                .collect();
            if let Some(head) = tokens.iter().find(|t| t.kind == Kind::ProgramMarker) {
                headed = true;
                part = part_name(&head.text);
                if let Some(name) = &part {
                    parts.entry(name.clone()).or_default();
                }
                continue;
            }
            for (name, text) in definitions(&tokens) {
                let does = of_text(&text, cp);
                let known = texts.entry(name).or_insert((index, does));
                known.1 = known.1.and(does);
            }
            let found = uses_of(&tokens);
            if let Some(name) = &part {
                // A part that runs another one or a stored text is not followed further.
                let own = if found.is_empty() {
                    of_block(&tokens, false)
                } else {
                    Does::ANYTHING
                };
                let does = parts.entry(name.clone()).or_default();
                *does = does.and(own);
            }
            uses.extend(found.into_iter().map(|(text, one)| (index, text, one)));
        }

        let mut unseen = Unseen::default();
        let part_of = |name: &str| {
            let of = |name: &str| {
                let mut same = parts
                    .iter()
                    .filter(|(own, _)| own.eq_ignore_ascii_case(name));
                same.next().map(|(_, does)| *does)
            };
            // The manual itself calls a part with the ending of a file (p. 219).
            of(name).or_else(|| of(name.rsplit_once('.')?.0))
        };
        for (index, text, one) in uses {
            let does = match &one {
                Use::Part(name) => part_of(name).unwrap_or_else(|| {
                    if headed {
                        unseen.missing.push((index, name.clone()));
                    }
                    Does::A_FILE
                }),
                Use::PartOrFile(name) => part_of(name).unwrap_or(Does::A_FILE),
                Use::File => Does::A_FILE,
                Use::Text(name) => match texts.get(name) {
                    Some((from, does)) if *from <= index => *does,
                    _ => Does::ANYTHING,
                },
                Use::Turret => Does::TURNS_THE_TURRET,
            };
            let place = unseen
                .places
                .entry(index)
                .or_insert_with(|| (text.clone(), Does::default()));
            if does.tool && !place.1.tool {
                place.0 = text;
            }
            place.1 = place.1.and(does);
        }
        Some(unseen)
    }
}

/// `POCKET` for `%L POCKET`; `None` for the main program.
fn part_name(head: &str) -> Option<String> {
    let mut words = head.trim_start().strip_prefix('%')?.split_whitespace();
    let kind = words.next()?;
    matches!(kind, "L" | "l" | "_").then_some(())?;
    words.next().map(str::to_string)
}

/// The text in a string token, without its quote marks.
fn inner(token: &Token) -> &str {
    let text = token.text.strip_prefix('"').unwrap_or(&token.text);
    text.strip_suffix('"').unwrap_or(text)
}

/// The names a block gives, with their texts: `#DEF "A"="…" "B"="…"`.
fn definitions(tokens: &[Token]) -> Vec<(String, String)> {
    let defines = |three: &&[Token]| {
        three[0].kind == Kind::String && three[1].text == "=" && three[2].kind == Kind::String
    };
    tokens
        .windows(3)
        .filter(defines)
        .map(|three| (inner(&three[0]).to_string(), inner(&three[2]).to_string()))
        .collect()
}

/// The calls and uses of a block, each with what it says.
fn uses_of(tokens: &[Token]) -> Vec<(String, Use)> {
    let mut found = Vec::new();
    let mut named: Option<usize> = None;
    for (i, token) in tokens.iter().enumerate() {
        let address = token.address.as_deref().unwrap_or("").to_uppercase();
        let next = tokens.get(i + 1);
        let shown = |with: Option<&Token>| match with {
            Some(with) => format!("{} {}", token.text.trim(), with.text.trim()),
            None => token.text.trim().to_string(),
        };
        let call = match token.kind {
            Kind::Keyword => matches!(address.as_str(), "LL" | "#CALL" | "#PCALL" | "#MCALL"),
            Kind::Word => address == "L" && token.value_text.as_deref().unwrap_or("").is_empty(),
            _ => false,
        };
        if call {
            // `#CALL AX`, `L` as something else: no name behind it.
            let name = next.filter(|t| matches!(t.kind, Kind::Text | Kind::String));
            if name.is_none() && address != "LL" {
                continue;
            }
            named = Some(i + 1);
            let plain = name
                .filter(|t| t.kind == Kind::Text && !t.text.contains(['\\', '/']))
                .map(|t| t.text.trim().to_string())
                .filter(|name| !from_a_parameter(name));
            let one = match plain {
                Some(name) if address == "LL" => Use::Part(name),
                Some(name) if address != "L" => Use::PartOrFile(name),
                _ => Use::File,
            };
            found.push((shown(name), one));
        } else if token.kind == Kind::Keyword && address.starts_with("#ROTATEMZ") {
            let place: String = tokens[i + 1..].iter().map(|t| t.text.as_str()).collect();
            found.push((format!("{} {place}", token.text.trim()), Use::Turret));
        } else if token.kind == Kind::Keyword && matches!(address.as_str(), "#EXEC" | "#EXBLK") {
            found.push((shown(next), Use::File));
        } else if token.kind == Kind::String && named != Some(i) {
            let gives = |at: Option<&Token>| at.is_some_and(|t| t.text == "=");
            let before = i.checked_sub(1).and_then(|at| tokens.get(at));
            if !gives(next) && !gives(before) {
                found.push((token.text.clone(), Use::Text(inner(token).to_string())));
            }
        }
    }
    found
}

/// `P5`, `V.P.NAME`: the name stands in a parameter.
fn from_a_parameter(name: &str) -> bool {
    let upper = name.to_uppercase();
    let digits = upper.strip_prefix('P').unwrap_or("");
    upper.starts_with("V.") || !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
}

/// What a stored text does. One that holds another one, a call or a jump may do anything.
fn of_text(text: &str, cp: &CompiledProfile) -> Does {
    let (tokens, _) = lex::tokenize_line(text, cp, None);
    if text.contains('"') || text.contains('$') || !uses_of(&tokens).is_empty() {
        return Does::ANYTHING;
    }
    of_block(&tokens, true)
}

/// What the words of a block do. An `M` this module does not know may do more than it says. The
/// return of a part (`returns`) ends the part a stored text stands in; behind a call it is no end.
fn of_block(tokens: &[Token], returns: bool) -> Does {
    let mut does = Does::default();
    for token in tokens {
        let address = token.address.as_deref().unwrap_or("").to_uppercase();
        let value = token.value_text.as_deref().unwrap_or("");
        let one = match (token.kind, address.as_str()) {
            (Kind::Word, "T") => Does::TURNS_THE_TURRET,
            (Kind::Word, "M") => match value.parse::<u32>() {
                Ok(0 | 1 | 7 | 8 | 9) => Does::default(),
                Ok(2 | 30) => Does {
                    ends: true,
                    ..Does::default()
                },
                Ok(17 | 29) => Does {
                    ends: returns,
                    ..Does::default()
                },
                Ok(6) => Does::TURNS_THE_TURRET,
                _ => Does {
                    state: true,
                    ..Does::default()
                },
            },
            (Kind::Keyword, name) if name.starts_with("#RET") => Does {
                ends: returns,
                ..Does::default()
            },
            _ => Does::default(),
        };
        does = does.and(one);
    }
    does
}
