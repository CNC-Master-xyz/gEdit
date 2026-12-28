//! A block skip mark in the middle of a block (`X10. /Y20.`): with the switch on, the control
//! leaves out what stands behind it, up to the end of the block (Fanuc 0i-F Plus operator's
//! manual B-64694EN, p. 773). The words before it always run. The lexer reads a skip mark at
//! the start of a block only; any other `/` is an operator token, and most of them are
//! divisions, names or text.

use std::collections::BTreeSet;

use crate::json::Json;
use crate::lex::{self, Kind, Token};

/// What stands behind the mark.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Behind {
    /// Nothing, or a comment: the mark leaves out nothing.
    Nothing,
    /// Only stops and coolant codes, which no written move depends on.
    Stops,
    /// Words that hold with the switch off only.
    Words,
}

/// Whether the control of `profile` can have a skip mark in the middle of a block. On the
/// Heidenhain controls the mark belongs to the whole NC block (TNC 640 Klartext 892903-18,
/// p. 195; DIN/ISO 892909-18, p. 195).
pub fn possible(profile: &Json) -> bool {
    !matches!(
        profile.get("grammar").as_str(),
        Some("klartext" | "heidenhain-iso")
    )
}

/// What stands behind the first `/` of the block that can be a skip mark, and the token behind
/// it (and behind its level: `X10. /2 Y5.`). Such a `/` stands behind a finished word, where a
/// new word can start, or behind a comment: not in brackets, not in a program name (`<A/B>`,
/// `%A/B`), not between the operands of a division (`R1/2`, `#1/#2`).
fn mark(tokens: &[Token]) -> Option<(usize, Behind)> {
    if !tokens.iter().any(|token| is_operator(token, "/")) {
        return None;
    }
    let words: Vec<usize> = (0..tokens.len())
        .filter(|&at| !matches!(tokens[at].kind, Kind::Whitespace | Kind::Comment))
        .collect();
    let word = |at: usize| words.get(at).map(|&at| &tokens[at]);
    if word(0).is_some_and(|first| first.kind == Kind::ProgramMarker && first.text == "%") {
        return None;
    }
    let mut depth = 0;
    let mut bare = None;
    let mut at = 0;
    while let Some(token) = word(at) {
        at += 1;
        if is_operator(token, "(") || is_operator(token, "[") {
            depth += 1;
        } else if is_operator(token, ")") || is_operator(token, "]") {
            depth -= 1;
        } else if is_operator(token, "<") {
            at = name_end(tokens, &words, at).unwrap_or(at);
        }
        if depth > 0 || !is_operator(token, "/") {
            continue;
        }
        // (Behind a comment the lexer reads no skip mark: `(A) /X10.`.)
        let before = at.checked_sub(2).and_then(word);
        let closes = |token: &Token| [")", "]", ">"].contains(&token.text.as_str());
        if before.is_some_and(|before| before.kind == Kind::Operator && !closes(before)) {
            continue;
        }
        let operand = before.is_some_and(|before| {
            matches!(before.kind, Kind::Variable | Kind::Unknown)
                || is_number(before)
                || is_operator(before, ")")
                || is_operator(before, "]")
        });
        let mut next = at;
        if word(next).is_some_and(is_number) {
            if operand {
                continue; // a division
            }
            next += 1; // the level of the switch
        }
        if next == words.len() {
            bare = bare.or(Some((tokens.len(), Behind::Nothing)));
            continue;
        }
        if operand && next == at && is_value(tokens, &words, next) {
            continue;
        }
        let from = words[next];
        let stops = tokens[from..].iter().all(is_stop);
        return Some((from, if stops { Behind::Stops } else { Behind::Words }));
    }
    bare
}

/// What stands behind a skip mark in the middle of the block, or `None` without one.
pub fn behind(profile: &Json, tokens: &[Token]) -> Option<Behind> {
    mark(tokens)
        .filter(|_| possible(profile))
        .map(|(_, behind)| behind)
}

/// The first token behind a skip mark in the middle of the block that leaves out words.
pub fn place(profile: &Json, tokens: &[Token]) -> Option<usize> {
    mark(tokens)
        .filter(|(_, behind)| *behind == Behind::Words && possible(profile))
        .map(|(from, _)| from)
}

/// Where the first mark itself stands, whatever the control: the `/` of `#1=5 /Z5.`, and no `/` of a
/// division.
pub fn slash(tokens: &[Token]) -> Option<usize> {
    let (from, _) = mark(tokens)?;
    let mut before = tokens[..from].iter();
    before.rposition(|token| is_operator(token, "/"))
}

/// The codes behind a skip mark in the middle of the block.
pub fn codes_behind(profile: &Json, tokens: &[Token]) -> BTreeSet<String> {
    match mark(tokens).filter(|_| possible(profile)) {
        Some((from, _)) => tokens[from..]
            .iter()
            .map(|token| lex::normalize_code(&token.text))
            .collect(),
        None => BTreeSet::new(),
    }
}

fn is_operator(token: &Token, text: &str) -> bool {
    token.kind == Kind::Operator && token.text == text
}

/// A number without an address.
fn is_number(token: &Token) -> bool {
    token.kind == Kind::Word && token.address.as_deref().unwrap_or("").is_empty()
}

fn is_stop(token: &Token) -> bool {
    let stop = |value: &str| ["", "1", "7", "8", "9"].contains(&value.trim_start_matches('0'));
    match token.kind {
        Kind::Whitespace | Kind::Comment => true,
        Kind::Word => {
            token.address.as_deref().unwrap_or("").to_uppercase() == "M"
                && token.value_text.as_deref().is_some_and(stop)
        }
        _ => false,
    }
}

/// The place behind the `>` that closes a program name (`<//CNC_MEM/USER/A>`), which has no
/// blank and no other operator in it; `None` where the `<` before `at` compares.
fn name_end(tokens: &[Token], words: &[usize], at: usize) -> Option<usize> {
    for (count, &place) in words[at..].iter().enumerate() {
        let token = &tokens[place];
        let joined = tokens[place - 1].kind != Kind::Whitespace;
        if is_operator(token, ">") {
            return Some(at + count + 1);
        }
        if !joined
            || token.kind == Kind::Operator && !["/", "-", "+", "."].contains(&token.text.as_str())
        {
            return None;
        }
    }
    None
}

/// The token behind a `/` that stands behind an operand is one too: a variable that is not
/// written to, a name, a bracket, or a function joined to the `/` (`R1/SIN(30)`).
fn is_value(tokens: &[Token], words: &[usize], at: usize) -> bool {
    let place = words[at];
    let next = |by: usize| words.get(at + by).map(|&place| &tokens[place]);
    let token = &tokens[place];
    match token.kind {
        Kind::Variable | Kind::Unknown => {
            let equals = |by: usize| next(by).is_some_and(|token| is_operator(token, "="));
            !equals(1) || equals(2)
        }
        Kind::Expression => true,
        Kind::Operator => ["(", "[", "+", "-"].contains(&token.text.as_str()),
        Kind::Call => is_operator(&tokens[place - 1], "/"),
        _ => false,
    }
}
