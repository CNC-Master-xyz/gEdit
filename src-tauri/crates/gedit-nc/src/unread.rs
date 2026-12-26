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
use crate::lex::{Kind, Token};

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

/// True when the word at `at` stands behind an operator, in a formula (`Q1 = S500`): no word of
/// a block stands there.
pub fn is_behind_operator(tokens: &[Token], at: usize) -> bool {
    tokens[..at]
        .iter()
        .rev()
        .find(|token| token.kind != Kind::Whitespace)
        .is_some_and(|token| token.kind == Kind::Operator)
}
