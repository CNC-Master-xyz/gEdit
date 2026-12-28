//! The corner roundings and chamfers a block writes, for the backplot, which draws the moves
//! to the corner and says so.
//!
//! The words, as the manuals of the controls describe them:
//!
//! - Klartext `RND R5` (`RND5`) and `CHF 2` (`CHF2`), a block of their own between the two moves
//!   (TNC 640 user's manual, path functions);
//! - Sinumerik `RND=`, `CHF=`, `CHR=` in the block that leads to the corner, and `RNDM=` for
//!   every corner until `RNDM=0` (840D sl, NC programming fundamentals: chamfer, rounding);
//! - `,R` and `,C` of a Fanuc, Mazak, Haas or Brother control, in a feed move: elsewhere the
//!   control ignores them (Fanuc Series 0i-F Plus, milling operator's manual B-64694EN-2, p. 93),
//!   and in the next block of a line given by its angle (`,A`; lathe manual, p. 145-146);
//! - a plain `R`, `I`, `J`, `K` or `C` in a `G1` along one axis on a Fanuc lathe (Series 0i-F
//!   Plus, lathe operator's manual B-64694EN-1, p. 139-143) and `R`, `I`, `K` on a Mazak lathe
//!   (the code database: `signOf`);
//! - Okuma `G75` and `G76` with `L` on a lathe (OSP-P200, LG33-013-R4, p. 43-44), `CHFC` and
//!   `CHFR` on a mill (OSP-P200M, MG33-018-R1, p. 251, names them and does not describe their
//!   words, so the row shows them as they are written).

use std::collections::BTreeSet;

use crate::json::Json;
use crate::lex::{self, Kind, Token};
use crate::path::{self, Step};
use crate::run;

/// The words that round or chamfer the corner of their own block.
const WORDS: [&str; 3] = ["RND", "CHF", "CHR"];
/// The word that rounds every corner from here on.
const EVERY: &str = "RNDM";
/// The codes that do, in a way of their own.
pub const CODES: [&str; 2] = ["CHFC", "CHFR"];

fn text(token: &Token) -> &str {
    lex::py_strip(&token.text)
}

fn address(token: &Token) -> String {
    token.address.as_deref().unwrap_or("").to_uppercase()
}

fn is_code(entry: &Json, codes: &[&str]) -> bool {
    entry
        .get("code")
        .as_str()
        .is_some_and(|c| codes.contains(&c))
}

/// A block, and what the walk knows of it.
pub struct Block<'s, 'a> {
    pub step: &'s Step<'a>,
    /// The motion code in force.
    pub motion: Option<&'a Json>,
    /// Whether that is a feed move, and whether a straight one.
    pub feed: bool,
    pub straight: bool,
    pub lathe: bool,
    /// Whether the block runs a cycle (`,R1` of a Mazak tapping cycle is no rounding).
    pub runs_cycle: bool,
    /// Whether the program has moved a C axis: a `C` in a lathe's `G1` is taken for a move of it.
    pub c_axis: bool,
    /// Whether a frame is open: on a lathe `C` is an axis there (`G12.1`, `G7.1`).
    pub in_frame: bool,
    /// Which of [`CODES`] the control has.
    pub codes: &'s [&'static str],
}

/// What the block writes of a rounding or a chamfer, for the list of what is not drawn, or
/// `None`.
pub fn left_out(block: &Block) -> Option<String> {
    let Block { step, motion, .. } = *block;
    let mut written: Vec<String> = Vec::new();
    let mut every: Option<&str> = None;
    // A code of its own.
    for code in block.codes {
        written.extend(as_written(&step.masked, code));
    }
    for (entry, _, _) in &step.entries {
        if is_code(entry, &WORDS) && entry.get("group").as_str() == Some("motion") {
            // Klartext: the block is the rounding, its size stands right behind the code
            // (`CHF2`, `CHF 2`) or in an `R` (`RND R5`).
            let none = |token: &Token| {
                matches!(token.address.as_deref(), None | Some("R")) && path::zero(token)
            };
            if !step.tokens.iter().any(none) {
                let tokens = step.tokens.iter().filter(|token| {
                    !matches!(token.kind, Kind::BlockNumber | Kind::Skip | Kind::Comment)
                });
                let block: String = tokens.map(|token| token.text.as_str()).collect();
                written.push(lex::py_strip(&block).to_string());
            }
        }
    }
    let words = step
        .tokens
        .iter()
        .filter(|token| token.kind == Kind::Word && !text(token).is_empty());
    let moves = !step.moves.is_empty() && !block.runs_cycle && step.kind != "data";
    let by_angle = step.tokens.iter().any(|token| address(token) == ",A");
    let plain = moves && block.lathe && block.feed && block.straight && corner_letters(motion);
    let axes: BTreeSet<&str> = step
        .reads
        .iter()
        .map(|read| read.axis.as_str())
        .filter(|axis| matches!(*axis, "X" | "Y" | "Z"))
        .collect();
    for token in words {
        let named = address(token);
        if path::zero(token) {
            continue;
        }
        let next_move = |entry: &Json| {
            run::entry_params(Some(entry)).iter().any(|param| {
                param.get("signOf").as_str() == Some("next-move")
                    && param.get("address").as_str() == Some(named.as_str())
            })
        };
        let of_the_block = step.entries.iter().find(|(entry, _, _)| {
            entry.get("group").as_str() != Some("motion") && next_move(entry)
        });
        if let Some((_, code, _)) = of_the_block {
            // Okuma `G75 L`, `G76 L`.
            written.push(format!("{} {}", code, text(token)));
            continue;
        }
        if named == EVERY {
            every = Some(text(token));
        } else if WORDS.contains(&named.as_str())
            || (block.feed && (moves || by_angle) && matches!(named.as_str(), ",R" | ",C"))
            || (plain
                && axes.len() == 1
                && (matches!(named.as_str(), "R" | "I" | "J" | "K")
                    || (named == "C" && !block.c_axis && !block.in_frame)))
            || (moves && motion.is_some_and(next_move))
        {
            written.push(text(token).to_string());
        }
    }
    if let Some(every) = every {
        return Some(format!(
            "{}: every corner from here on is rounded, until RNDM=0; the moves are drawn to the corner",
            every
        ));
    }
    if written.is_empty() {
        return None;
    }
    Some(format!(
        "{}: the moves are drawn to the corner",
        written.join(", ")
    ))
}

/// The code `code` where the block writes it, in large or small letters, with the value attached
/// to it: `CHFC2`, `X30CHFC=2`, `CHFC = V1`.
fn as_written(masked: &str, code: &str) -> Option<String> {
    let chars: Vec<char> = masked.chars().collect();
    let letters = code.chars().count();
    let is_code = |at: usize| {
        let found = chars[at..].iter().zip(code.chars());
        let same = found.filter(|(a, b)| a.eq_ignore_ascii_case(b)).count() == letters;
        let joined = |c: Option<&char>| c.is_some_and(|c| c.is_alphabetic());
        same && !joined(chars.get(at + letters)) && (at == 0 || !joined(chars.get(at - 1)))
    };
    let at = (0..chars.len()).find(|&at| is_code(at))?;
    let blanks = |from: usize| (from..chars.len()).find(|&i| !chars[i].is_whitespace());
    let mut end = at + letters;
    let mut value = end;
    if let Some(equals) = blanks(end).filter(|&i| chars[i] == '=') {
        end = equals + 1;
        value = blanks(end).unwrap_or(end);
    }
    let run = |from: usize, of: &dyn Fn(char) -> bool| {
        (from..chars.len())
            .find(|&i| !of(chars[i]))
            .unwrap_or(chars.len())
    };
    let mut to = run(value, &|c| c == '+' || c == '-');
    if chars.get(to) == Some(&'[') {
        to = (to..chars.len())
            .find(|&i| chars[i] == ']')
            .map_or(chars.len(), |i| i + 1);
    } else {
        if end > at + letters {
            // A variable: only behind the equals sign, else it is the next word.
            to = run(to, &|c| c.is_alphabetic());
        }
        to = run(to, &|c| c.is_ascii_digit() || c == '.');
    }
    if to > value {
        end = to;
    }
    Some(chars[at..end].iter().collect())
}

/// Whether a plain letter with this motion code (a lathe's `G1`) is a rounding or a chamfer: one
/// that has `,R` and does not describe the plain letters itself.
fn corner_letters(motion: Option<&Json>) -> bool {
    motion.is_some_and(|entry| {
        let params = run::entry_params(Some(entry));
        params
            .iter()
            .any(|p| p.get("address").as_str() == Some(",R"))
            && !params.iter().any(|p| !p.get("signOf").is_null())
    })
}
