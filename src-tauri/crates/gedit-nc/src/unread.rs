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
use crate::mid_skip;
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
        self.0.iter().any(|name| is_all(name, run))
    }

    /// A variable of the control (`R1`), and no name of the program.
    fn has_variable(&self, run: &str) -> bool {
        self.0.iter().skip(1).any(|name| is_all(name, run))
    }
}

fn is_all(name: &Regex, run: &str) -> bool {
    // `syntax.assignment` looks for the `=` behind the name.
    let written: Vec<char> = format!("{run}=").chars().collect();
    name.match_at(&written, 0)
        .is_some_and(|found| found.end() == run.len())
}

/// The words that move one axis on its own, at a feed of its own: `POS[Z]=40`, `POSA[Z]=IC(5)`
/// (Sinumerik 840D sl, SW 4.94, 2020, p. 113).
const POSITIONING: [&str; 3] = ["POSA", "POSP", "POS"];

fn is_positioning(address: &str) -> bool {
    POSITIONING
        .iter()
        .any(|name| address.eq_ignore_ascii_case(name))
}

/// The axis a word moves as a positioning axis: the `Z` of `POS[Z]=40`.
pub fn positioned_axis(token: &Token) -> Option<&str> {
    let index = token.index.as_deref()?.trim();
    (token.kind == Kind::Word && is_positioning(address_of(token))).then_some(index)
}

/// What a command that changes values says of such a word.
pub fn positioned_text(word: &str) -> String {
    format!(
        "{word} is left as written: it moves its axis alone (a positioning axis), and gEdit does not change such a word."
    )
}

/// A word that stands inside the value of another one, where the tokenizer cannot tell the two
/// apart (5d-58, 5d-67): the `F0.2` of `X=DIA1F0.2`, the `Z=5` of `X=DIA1Z=5F300`.
#[derive(Clone, Debug, PartialEq)]
pub struct Swallowed<'a> {
    /// The letters in front of the value, as they are written.
    pub address: &'a str,
    /// What stands in the brackets behind them: the `Z` of `POS[Z]=40`.
    pub index: Option<&'a str>,
    /// The word as it is written, and the letters that touch it where only the `=` says that one
    /// begins in them: `LAENGEANG=45` may end in `ANG=45` or in `G=45`.
    pub text: &'a str,
}

impl<'a> Swallowed<'a> {
    /// What stands behind the letters.
    pub fn value(&self) -> &'a str {
        self.text
            .trim_start_matches(|c: char| c.is_ascii_alphabetic() || c == '_')
    }

    /// The address that names the axis the word moves, when it moves one.
    pub fn axis(&self) -> &'a str {
        match self.index {
            Some(index) if is_positioning(self.address) => index.trim(),
            _ => self.address,
        }
    }
}

/// The words the value of `token` runs into. The word is not read; it is said where the letters and
/// digits in front of it can be no name of the dialect ([`Names`]).
pub fn swallowed<'a>(token: &'a Token, names: Option<&Names>) -> Vec<Swallowed<'a>> {
    let value = token
        .value_text
        .as_deref()
        .filter(|_| token.kind == Kind::Word && token.value.is_none() && token.text.contains('='));
    match (value, names) {
        (Some(value), Some(names)) if value.is_ascii() => swallowed_in(value, names),
        _ => Vec::new(),
    }
}

fn swallowed_in<'a>(value: &'a str, names: &Names) -> Vec<Swallowed<'a>> {
    let bytes = value.as_bytes();
    let is_letter = |c: u8| c.is_ascii_alphabetic() || c == b'_';
    let is_number = |c: u8| c.is_ascii_digit() || c == b'.';
    let is_sign = |c: u8| matches!(c, b'+' | b'-');
    let end_of = |from: usize, of: &dyn Fn(u8) -> bool| {
        from + bytes[from..].iter().take_while(|c| of(**c)).count()
    };
    let byte = |at: usize| bytes.get(at).copied().unwrap_or(b' ');
    let mut out = Vec::new();
    let mut at = 0;
    // Where the letters and numbers begin that touch each other: a name, and the words behind it.
    let mut run = 0;
    while at < bytes.len() {
        let letters = end_of(at, &is_letter);
        let number = end_of(letters, &is_number);
        if number == at {
            // A word may touch the bracket in front of it: `SIN(R1 + 5)Z5`.
            (run, at) = match bytes[at] {
                b'[' | b'(' => (at, close_of(bytes, at)),
                b'"' => return out,
                _ => (at + 1, at + 1),
            };
            continue;
        }
        let close = (number == letters && byte(letters) == b'[').then(|| close_of(bytes, letters));
        let index = close.filter(|close| letters > at && byte(*close) == b'=');
        let equals = index.unwrap_or(number);
        let assigned = letters > at && byte(equals) == b'=' && byte(equals + 1) != b'=';
        let end = if assigned {
            // No formula has an `=`, so a word stands in front of it: `Y=5`, `X1=5`.
            let from = end_of(equals + 1, &is_sign);
            match byte(from) {
                b'[' | b'(' => close_of(bytes, from),
                c if is_number(c) => end_of(from, &is_number),
                _ => end_of(from, &|c| is_letter(c) || is_number(c)),
            }
        } else if number > letters {
            // `ATAN2[`: a function.
            if matches!(byte(number), b'[' | b'(') {
                letters
            } else {
                number
            }
        } else if is_sign(byte(letters)) {
            let from = end_of(letters, &is_sign);
            Some(end_of(from, &is_number))
                .filter(|end| *end > from)
                .unwrap_or(letters)
        } else if at > run && byte(letters) == b'[' {
            close_of(bytes, letters)
        } else {
            letters
        };
        // Behind a number, more letters than one are an address in front of `=` only (`SB=800`);
        // any other are an operator (`DIA1MOD3`).
        let known = |name: &&&str| {
            let end = value.get(letters.saturating_sub(name.len()).max(at)..letters);
            end.is_some_and(|end| end.eq_ignore_ascii_case(name))
        };
        let address = if assigned && index.is_some() {
            let name = POSITIONING.iter().find(known);
            name.map_or(at, |name| letters - name.len())
        } else if assigned && at > run {
            at
        } else {
            letters.saturating_sub(1)
        };
        let one_letter = letters == at + 1;
        let behind_name = if at > run {
            one_letter
        } else {
            address >= run + 2
        };
        // Behind a `/` no formula goes on with an address: `10/Z5` (5d-73).
        let skipped = at == run && run > 0 && byte(run - 1) == b'/' && one_letter;
        let is_word = letters > at
            && end > letters
            && (assigned
                || skipped && !names.has_variable(&value[run..number])
                || behind_name && !names.has(&value[run..number]));
        let whole = assigned && index.is_none() && at == run;
        if is_word {
            out.push(Swallowed {
                address: &value[address..letters],
                index: index
                    .filter(|_| assigned)
                    .map(|close| &value[letters + 1..close - 1]),
                text: &value[if whole { at } else { address }..end],
            });
        }
        at = number;
        if assigned {
            at = equals + 1;
            run = at;
        }
    }
    out
}

/// Behind the bracket that opens at `at`, or the end of the value.
fn close_of(bytes: &[u8], at: usize) -> usize {
    let open = bytes[at];
    let close = if open == b'[' { b']' } else { b')' };
    let mut depth = 0usize;
    for (i, c) in bytes.iter().enumerate().skip(at) {
        if *c == open {
            depth += 1;
        } else if *c == close {
            depth -= 1;
            if depth == 0 {
                return i + 1;
            }
        }
    }
    bytes.len()
}

/// The words of [`swallowed`] under `address`.
pub fn swallowed_words<'a>(
    tokens: &'a [Token],
    address: &'a str,
    names: Option<&'a Names>,
) -> impl Iterator<Item = &'a str> {
    tokens
        .iter()
        .flat_map(move |token| swallowed(token, names))
        .filter(move |word| !address.is_empty() && word.address.eq_ignore_ascii_case(address))
        .map(|word| word.text)
}

/// True when a word of the block, or a call, begins at `at`, behind a formula that is complete: the
/// `Z5.` of `V1=5 Z5.`, and no part of `V1=V2 + 5` or of `#1=ABS[#2]`.
fn begins_behind_formula(tokens: &[Token], at: usize) -> bool {
    let token = &tokens[at];
    let has_value = |token: &Token| !token.value_text.as_deref().unwrap_or("").is_empty();
    let begins = match token.kind {
        Kind::Word => !address_of(token).is_empty() && (has_value(token) || token.index.is_some()),
        Kind::Call => true,
        _ => false,
    };
    let spaces = |token: &&Token| matches!(token.kind, Kind::Whitespace | Kind::Comment);
    let before = tokens[..at].iter().rev().find(|token| !spaces(token));
    let touches = at > 0 && !spaces(&&tokens[at - 1]);
    begins
        && before.is_some_and(|before| match before.kind {
            Kind::Operator => matches!(before.text.trim(), ")" | "]"),
            // The letters of `#1=ABS[#2]` are read one by one.
            Kind::Word => has_value(before) || !touches,
            Kind::Unknown => {
                !touches
                    || before.text.ends_with([')', ']'])
                    || before.text.ends_with(|c: char| c.is_ascii_digit())
            }
            Kind::Keyword => !touches,
            Kind::Continuation => false,
            _ => true,
        })
}

/// Where the value of an assignment to a variable ends (5d-68); it begins at `from`, behind the `=`.
/// A comment ends it, and so do a word of the block behind the formula and a block skip mark.
pub fn formula_end(tokens: &[Token], from: usize) -> usize {
    let skips = skip_mark(tokens, from).unwrap_or(tokens.len());
    (from..skips)
        .find(|at| {
            matches!(tokens[*at].kind, Kind::Comment | Kind::Continuation)
                || *at > from && begins_behind_formula(tokens, *at)
        })
        .unwrap_or(skips)
}

/// The skip mark in the block from `from` on: the `/` of `#1=5 /Z5.`, which is no division.
fn skip_mark(tokens: &[Token], from: usize) -> Option<usize> {
    mid_skip::slash(tokens.get(from..)?).map(|at| from + at)
}

/// The places of the words behind the assignment to a variable in the same line (5d-68): the `Z5.`
/// of `M8 V1=5 Z5.`. No manual says that a control takes the two in one block, and some say that an
/// assignment needs a block of its own (Sinumerik 840D/810D, job planning 2006, p. 32; Fanuc
/// B-63534EN p. 437 calls the block with the `=` a macro statement), so no command changes them.
pub fn behind_assignment(tokens: &[Token]) -> Vec<usize> {
    let mut out = Vec::new();
    let mut variable = false;
    let mut assigned = false;
    let mut behind = false;
    let mut skips = None;
    for (at, token) in tokens.iter().enumerate() {
        match token.kind {
            Kind::Whitespace | Kind::Comment => continue,
            Kind::Continuation => (assigned, behind) = (false, false),
            Kind::Operator if variable && token.text.trim() == "=" => {
                assigned = true;
                skips = skip_mark(tokens, at + 1);
            }
            _ => {
                let ends = || skips == Some(at) || begins_behind_formula(tokens, at);
                behind = behind || assigned && ends();
                if behind && matches!(token.kind, Kind::Word | Kind::Call) {
                    out.push(at);
                }
            }
        }
        // `R[1]=5`: the number of the variable is a formula itself.
        variable = token.kind == Kind::Variable || variable && token.kind == Kind::Expression;
    }
    out
}

/// What a command says of a word of [`behind_assignment`].
pub fn behind_text(word: &str) -> String {
    format!(
        "{word} is left as written: it stands behind a variable that this block sets, and gEdit does not know whether the control reads both in one block."
    )
}

/// What a command that refuses the block says of a word of [`behind_assignment`].
pub fn apart_text(word: &str) -> String {
    format!(
        "{word} stands behind a variable that this block sets, and gEdit does not know whether the control reads both in one block. Put it into a block of its own"
    )
}

/// How a word of [`behind_assignment`] is named: a call by its name alone.
pub fn behind_word(token: &Token) -> &str {
    match token.kind {
        Kind::Call => address_of(token),
        _ => token.text.trim(),
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lex::{compile_profile, tokenize_chars, CompiledProfile};

    fn dialect(id: &str) -> CompiledProfile {
        let path = format!(
            "{}/../../../tests/fixtures/resolved/profiles/{id}.json",
            env!("CARGO_MANIFEST_DIR")
        );
        let text = std::fs::read_to_string(path).unwrap();
        compile_profile(&Json::parse(&text).unwrap()).unwrap()
    }

    fn words_in(line: &str, cp: &CompiledProfile) -> Vec<String> {
        let chars: Vec<char> = line.chars().collect();
        let (tokens, _) = tokenize_chars(&chars, cp, None);
        let names = Names::of(cp);
        tokens
            .iter()
            .flat_map(|token| swallowed(token, names.as_ref()))
            .map(|word| format!("{} {}", word.address, word.text))
            .collect()
    }

    /// 5d-67: every word that a value the tokenizer cannot cut runs into, and no part of a formula.
    #[test]
    fn a_value_that_cannot_be_cut_gives_the_words_in_it() {
        let lathe = dialect("okuma-osp");
        for (line, want) in [
            ("X=DIA1F0.2", &["F F0.2"][..]),
            ("X=DIAF0.2", &["F F0.2"]),
            ("X=DIA1Z5F0.2", &["Z Z5", "F F0.2"]),
            ("X=DIA1Z-5", &["Z Z-5"]),
            ("X=DIA1Z=5F300", &["Z Z=5", "F F300"]),
            ("X=VC1Y=5F300", &["Y Y=5", "F F300"]),
            ("X=VC1Y=DIA2Z=5", &["Y Y=DIA2Z", "Z Z=5"]),
            ("X=DIA1SB=800", &["SB SB=800"]),
            ("X=DIA1F[V5]", &["F F[V5]"]),
            ("X=V1+DIA1F5", &["F F5"]),
            // Names, functions, operators and what stands in brackets.
            ("X=DIA1", &[]),
            ("X=ABF1-5", &[]),
            ("X=VZOFX-5", &[]),
            ("X=ATAN2[V1]", &[]),
            ("X=DIA1MOD3", &[]),
            ("X=10MOD3", &[]),
            ("X=AB[DIA1F5]", &[]),
            ("X=V1", &[]),
        ] {
            assert_eq!(words_in(line, &lathe), want, "{line}");
        }
        let siemens = dialect("sinumerik-mill");
        for (line, want) in [
            // One name on that control, however it reads.
            ("X=LAENGEF300", &[][..]),
            ("X=$AC_TIMERF300", &[]),
            ("X=2*1EX3", &[]),
            ("X=LAENGEF300.5", &["F F300.5"]),
            ("X=LAENGEY=5F300", &["Y LAENGEY=5", "F F300"]),
            ("F=LAENGEANG=45", &["G LAENGEANG=45"]),
            // Behind a `/` stands a skip mark or a division, and no address is a divisor.
            ("X=10/Z5", &["Z Z5"]),
            ("X=R1/Z-5", &["Z Z-5"]),
            ("X=R1/R2", &[]),
            ("X=10/LAENGE", &[]),
            ("X=10/'B1'", &[]),
            // Behind a bracket.
            ("X=10MODSIN(R1 + 5)Z5", &["Z Z5"]),
            ("X=10MODSIN(30)DIV3", &[]),
            // An address with an index.
            ("X=LAENGEPOS[Z]=40", &["POS POS[Z]=40"]),
            ("X=LAENGE[2]", &[]),
        ] {
            assert_eq!(words_in(line, &siemens), want, "{line}");
        }
    }
}
