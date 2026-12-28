//! A block that holds text the dialect does not read (`syntax.keepUnreadBlocks`, D7.4).
//!
//! Where words are packed, a name without quotes that no rule of the profile knows is read
//! letter by letter: `OPEN FILE S500.H` has an `S500` in it that is no spindle speed. A command
//! that rewrites words by their address cannot tell the two apart, so on a dialect that sets the
//! flag it leaves such a block as written and says so. The same rule as `hasUnreadText` in
//! `core/nc/unreadText.ts`, which says what gives such text away;
//! `tests/fixtures/heidenhain-iso/name-forms.json` holds the two to each other.

use std::collections::HashSet;

use crate::json::Json;
use crate::lex::{CompiledProfile, Kind, Token};
use crate::re::Regex;

fn address_of(token: &Token) -> &str {
    token.address.as_deref().unwrap_or("")
}

/// One letter with no value: `N`, `C` of `TNC`, or the `X` of `G28 X`.
fn is_bare_letter(token: &Token) -> bool {
    token.kind == Kind::Word
        && token.text.chars().count() == 1
        && !address_of(token).is_empty()
        && token.value_text.as_deref().unwrap_or("").is_empty()
}

/// `None` unless the dialect keeps a block whose text it does not read. Then the letters that may
/// stand together without values (`G28XY`), for [`has_unread_text`]: the axes and the centre.
pub fn axes_of(profile: &Json) -> Option<HashSet<String>> {
    if !profile.get("syntax").get("keepUnreadBlocks").is_true() {
        return None;
    }
    let addresses = profile.get("addresses");
    let letters = ["axes", "arcCenter"]
        .iter()
        .flat_map(|key| addresses.get(key).items())
        .filter_map(Json::as_str);
    Some(letters.map(str::to_uppercase).collect())
}

/// True when the block of `tokens` holds text that is no row of words of the dialect.
pub fn has_unread_text(tokens: &[Token], axes: &HashSet<String>) -> bool {
    let is_axis = |token: &Token| axes.contains(&token.text.to_uppercase());
    tokens.iter().enumerate().any(|(i, token)| {
        if token.kind == Kind::Unknown {
            return true;
        }
        if token.kind != Kind::Word {
            return false;
        }
        // Tokens touch unless a `Whitespace` token stands between them.
        let before = i.checked_sub(1).map(|at| &tokens[at]);
        let after = tokens.get(i + 1);
        if address_of(token).is_empty() {
            return after.is_some_and(|next| {
                next.kind == Kind::Word
                    && !address_of(next).is_empty()
                    && !address_of(next).starts_with(',')
            });
        }
        if !is_bare_letter(token) {
            return false;
        }
        before.is_some_and(|word| {
            (word.kind == Kind::Word && word.text.ends_with(['.', ',']))
                || (is_bare_letter(word) && !(is_axis(word) && is_axis(token)))
        }) || after.is_some_and(|next| {
            next.kind == Kind::Operator && matches!(next.text.as_str(), "+" | "-" | "=" | "/")
        })
    })
}

/// The words under `address` with a number that the tokenizer left unread because the block begins
/// with letters no rule of the dialect knows (`syntax.blockStartWords`, 5d-31): the `S500` of
/// `ABC S500` and of `OPEN FILE S500`, as they are written. `leaves` is [`leaves_words`]: without
/// the member no word is left that way, and there is none to say.
pub fn left_words<'a>(
    tokens: &'a [Token],
    address: &'a str,
    leaves: bool,
) -> impl Iterator<Item = &'a str> {
    tokens
        .iter()
        .filter(move |token| leaves && !address.is_empty() && token.kind == Kind::Unknown)
        .map(|token| token.text.as_str())
        .filter(move |text| {
            text.get(..address.len())
                .filter(|start| start.eq_ignore_ascii_case(address))
                .is_some_and(|_| {
                    let value = text[address.len()..].trim_start();
                    value.contains(|c: char| c.is_ascii_digit())
                        && value
                            .chars()
                            .all(|c| c.is_ascii_digit() || "+-.,".contains(c))
                })
        })
}

/// The names a dialect can have behind an `=`: a name of the program, and a variable of the control.
#[derive(Clone)]
pub struct Names(Vec<Regex>);

impl Names {
    /// Nothing for a dialect that has no such names (`syntax.assignment`).
    pub fn of(cp: &CompiledProfile) -> Option<Names> {
        let patterns = &cp.patterns;
        let names = patterns.assignment.clone()?;
        let others = [&patterns.variables, &patterns.system_variables];
        let others = others.into_iter().flatten().cloned();
        Some(Names(std::iter::once(names).chain(others).collect()))
    }

    fn has(&self, run: &str) -> bool {
        // `syntax.assignment` looks for the `=` behind the name.
        let written: Vec<char> = format!("{run}=").chars().collect();
        self.0.iter().any(|name| {
            name.match_at(&written, 0)
                .is_some_and(|found| found.end() == run.len())
        })
    }
}

/// The words under `address` that a name behind an `=` runs into (5d-58): the `F0.2` of
/// `X=DIA1F0.2`. The tokenizer cannot cut such a value, so the word is not read; it is said where
/// the letters and digits together can be no name of the dialect ([`Names`]).
pub fn swallowed_words<'a>(
    tokens: &'a [Token],
    address: &'a str,
    names: Option<&'a Names>,
) -> impl Iterator<Item = &'a str> {
    tokens
        .iter()
        .filter(|token| token.kind == Kind::Word && token.value.is_none())
        .filter(|token| token.text.contains('='))
        .filter_map(move |token| swallowed(token.value_text.as_deref()?, address, names?))
}

fn swallowed<'a>(value: &'a str, address: &str, names: &Names) -> Option<&'a str> {
    let run = value
        .rsplit(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '.'))
        .next()?;
    if address.is_empty() || !run.is_ascii() {
        return None;
    }
    // The value of the word is the number the run ends in.
    let letters = run.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.');
    let at = letters.len().checked_sub(address.len())?;
    let is_word = at >= 2
        && letters.len() < run.len()
        && letters[at..].eq_ignore_ascii_case(address)
        && run[..2].bytes().all(|c| c.is_ascii_alphabetic());
    (is_word && !names.has(run)).then_some(&run[at..])
}

/// Does the profile leave the words of such a block (`syntax.blockStartWords`)?
pub fn leaves_words(profile: &Json) -> bool {
    matches!(profile.get("syntax").get("blockStartWords"), Json::Arr(_))
}

/// The letters and the number of a token left unread that would be a word in any other block:
/// `X` of `X+10`, `S` of `S500`, `X` of `XQ5`.
pub fn left_address(token: &Token) -> Option<&str> {
    let value = token
        .text
        .trim_start_matches(|c: char| c.is_ascii_alphabetic());
    let letters = &token.text[..token.text.len() - value.len()];
    let has_value = value.starts_with(|c: char| c.is_ascii_digit() || "+-.,".contains(c))
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "+-.,".contains(c));
    (token.kind == Kind::Unknown && !letters.is_empty() && has_value).then_some(letters)
}

/// The letters gEdit does not know at the start of a block whose words are not read for them
/// (`syntax.blockStartWords`, 5d-31): the `DEF1` of `DEF1 X+10`, where the `X+10` is no position.
/// Asked of a profile that has the member only ([`leaves_words`]). Where a word behind the letters
/// was read, the block is none of these: `POS1 (X+25 Y+33 Z+0)`, the second line of `PATTERN DEF ~`.
pub fn unread_head(tokens: &[Token]) -> Option<&Token> {
    let mut body = tokens.iter().filter(|token| {
        !matches!(
            token.kind,
            Kind::Whitespace | Kind::BlockNumber | Kind::Skip | Kind::Comment
        )
    });
    let head = body.next().filter(|head| {
        matches!(head.kind, Kind::Word | Kind::Unknown)
            && head.text.chars().take_while(|c| c.is_alphabetic()).count() >= 2
    })?;
    let mut left = false;
    for token in body {
        if token.kind == Kind::Word && token.address.is_some() && token.value_text.is_some() {
            return None;
        }
        left = left || left_address(token).is_some();
    }
    left.then_some(head)
}

/// Why a command leaves a word of a block that holds text gEdit does not read.
pub const MAYBE_A_NAME: &str =
    "gEdit does not read every word of this block, so it may be part of a name";

/// What a command says of a word of [`left_words`].
pub fn left_text(word: &str) -> String {
    format!("{word} is left as written: {MAYBE_A_NAME}.")
}

/// True when the word at `at` stands behind an operator, in a formula (`Q1 = S500`): no word of
/// a block stands there.
pub fn is_behind_operator(tokens: &[Token], at: usize) -> bool {
    tokens[..at]
        .iter()
        .rev()
        .find(|token| token.kind != Kind::Whitespace)
        .is_some_and(|token| token.kind == Kind::Operator)
}
