//! Two blocks of the Brother CNC-C00 whose words say something else than the tool path, for the
//! reports that follow the path (Extents, Statistics and Time, the Backplot):
//!
//! * a hole pattern (`G36` to `G39`) while a drilling cycle is stored: the control works out the
//!   points and drills the stored cycle at each, as if every point stood in a block of its own
//!   ([`pattern_of`]);
//! * a subprogram call `M98` with `X`, `Y` or `Z`: they move nothing ([`without_call_axes`]).
//!
//! The commands that change the program do not use this module. `C` is the NC programming manual
//! of the CNC-C00 (S500X1/S700X1, 2012), by PDF page.

use std::borrow::Cow;

use crate::decimal::{Context, Decimal};
use crate::json::Json;
use crate::lex::{self, CompiledProfile, Kind, LineState, Token};
use crate::path::{self, position, OrdMap, PathTracker};

/// The profiles of the control.
const PROFILES: [&str; 1] = ["brother"];

/// The most holes of one pattern that are worked out: `K` goes to 999 (C p. 189 to 191), and a
/// grid multiplies it with `P`.
const MAX_HOLES: i64 = 9999;

/// The decimals a calculated position is written with.
const DECIMALS: i64 = 6;

const D28: Context = Context::DEFAULT;

/// A hole pattern as the blocks the control drills.
pub struct Pattern {
    /// One line for each hole, with the coordinates of the hole.
    pub lines: Vec<String>,
    /// Whether the manual gives the order of the holes. For `G39` it stands in a figure only
    /// (C p. 191), so the moves between the holes and the last position are not known.
    pub ordered: bool,
}

/// Whether the program is for this control.
pub fn applies(profile: &Json) -> bool {
    profile
        .get("id")
        .as_str()
        .is_some_and(|id| PROFILES.contains(&id))
}

/// The number of a `G` or `M` word of the block.
fn code_of(token: &Token) -> Option<String> {
    let address = token.address.as_deref()?.to_uppercase();
    (token.kind == Kind::Word && (address == "G" || address == "M"))
        .then(|| lex::normalize_code(&token.text))
}

/// The line without the `X`, `Y` and `Z` of an `M98` block: they carry out no motion (C p. 253,
/// note 8). Any other line is as written.
pub fn without_call_axes<'t>(
    text: &'t str,
    cp: &CompiledProfile,
    state: Option<LineState>,
) -> Cow<'t, str> {
    if !text.contains("98") {
        return Cow::Borrowed(text);
    }
    let (tokens, _) = lex::tokenize_line(text, cp, state);
    if !tokens.iter().any(|t| code_of(t).as_deref() == Some("M98")) {
        return Cow::Borrowed(text);
    }
    let moves = |token: &&Token| {
        token.kind != Kind::Word
            || !matches!(
                token
                    .address
                    .as_deref()
                    .unwrap_or("")
                    .to_uppercase()
                    .as_str(),
                "X" | "Y" | "Z"
            )
    };
    Cow::Owned(
        tokens
            .iter()
            .filter(moves)
            .map(|t| t.text.as_str())
            .collect(),
    )
}

/// Whether the block writes a hole pattern (`G36` to `G39`) while a drilling cycle is in force.
pub fn is_pattern(tokens: &[Token], tracker: &PathTracker) -> bool {
    let stored = tracker.interp.active_cycle().is_some_and(|c| !c.is_empty());
    stored
        && tokens.iter().any(|t| {
            code_of(t).is_some_and(|code| matches!(code.as_str(), "G36" | "G37" | "G38" | "G39"))
        })
}

/// The holes of a hole pattern block; `None` where a value, the datum or the state is not known.
/// `tracker` stands before the block.
///
/// `X` and `Y` are the datum, the present position where they are left out (C p. 188). The
/// points come from the block alone:
///
/// * `G36`: `K` holes on the radius `I` about the datum, the first at the angle `J`, one `P`th of
///   the circle apart, counter-clockwise (p. 189);
/// * `G37`: `K` holes from the datum on, `I` apart in the direction `J` (p. 189);
/// * `G38`: `K` holes from the datum on, each `I` further in X and `J` in Y (p. 190);
/// * `G39`: `K` by `P` holes, `I` apart in X and `J` in Y, all turned by `Q` (p. 191).
///
/// The drilling cycle in force runs at each of them (p. 191 and 192, the example).
pub fn pattern_of<'a>(tokens: &[Token], tracker: &mut PathTracker<'a>) -> Option<Pattern> {
    let interp = &tracker.interp;
    if interp.plane() != "XY" || interp.frame().is_some() || interp.machine_system().is_some() {
        return None;
    }
    let mut number = String::new();
    let mut kept: Vec<&str> = Vec::new();
    let mut words: OrdMap<&Token> = OrdMap::new();
    let mut code: Option<String> = None;
    let mut absolute = interp.distance() == "absolute";
    for token in tokens {
        match token.kind {
            Kind::Whitespace | Kind::Comment => continue,
            Kind::BlockNumber => number = token.text.clone(),
            Kind::Operator if token.text.trim() == ";" => continue,
            Kind::Word => {
                if let Some(found) = code_of(token) {
                    match found.as_str() {
                        "G36" | "G37" | "G38" | "G39" if code.is_none() => code = Some(found),
                        "G90" => {
                            absolute = true;
                            kept.push(&token.text);
                        }
                        "G98" | "G99" => kept.push(&token.text),
                        _ => return None,
                    }
                    continue;
                }
                let address = token.address.as_deref().unwrap_or("").to_uppercase();
                let known = matches!(address.as_str(), "X" | "Y" | "I" | "J" | "K" | "P" | "Q");
                if !known || words.contains_key(&address) {
                    return None;
                }
                words.insert(&address, token);
            }
            _ => return None,
        }
    }
    let code = code?;
    if !absolute {
        return None;
    }
    let units = interp.units().value.clone();
    // The tracker counts in the units of the report, the block in its own.
    if tracker
        .report_units
        .as_deref()
        .is_some_and(|report| report != units)
    {
        return None;
    }
    let entry = tracker.interp.entry(&code)?;
    let mut value = |address: &str| -> Option<Decimal> {
        let token = *words.get(address)?;
        tracker.value(token, &units, &[entry], None, tokens).0
    };
    let (dx, dy) = (value("X"), value("Y"));
    let (i, j, turned) = (value("I")?, value("J")?, value("Q"));
    let mut datum = Vec::new();
    for (axis, written) in [("X", dx), ("Y", dy)] {
        datum.push(match written {
            Some(value) => value,
            // Written with a value that is not known.
            None if words.contains_key(axis) => return None,
            None => position(&tracker.pos, axis)?.clone(),
        });
    }
    // The counts are pure numbers.
    let count = |address: &str| {
        let literal = words.get(address)?.value.as_ref()?;
        Some(lex::decimal_of(literal)).filter(|n| *n > Decimal::zero())
    };
    let whole = |address: &str| {
        count(address)
            .filter(Decimal::is_integral)?
            .to_i64()
            .filter(|n| *n <= 999)
    };
    let holes = match words.contains_key("K") {
        true => whole("K")?,
        false if code == "G37" || code == "G38" => 1,
        false => return None,
    };
    let times = |value: &Decimal, n: i64| value.mul(&Decimal::from_int(n), D28);
    let plus = |a: &Decimal, b: &Decimal| a.add(b, D28);
    let mut points: Vec<(Decimal, Decimal)> = Vec::new();
    match code.as_str() {
        "G36" => {
            let step = Decimal::from_int(360).div(&count("P")?, D28)?;
            for n in 0..holes {
                points.push(path::polar_point(&i, &plus(&j, &times(&step, n))));
            }
        }
        "G37" => {
            for n in 0..holes {
                points.push(path::polar_point(&times(&i, n), &j));
            }
        }
        "G38" => points.extend((0..holes).map(|n| (times(&i, n), times(&j, n)))),
        _ => {
            let (rows, angle) = (whole("P")?, turned?);
            if holes * rows > MAX_HOLES {
                return None;
            }
            let across = plus(&angle, &Decimal::from_int(90));
            for row in 0..rows {
                let (rx, ry) = path::polar_point(&times(&j, row), &across);
                for n in 0..holes {
                    let (x, y) = path::polar_point(&times(&i, n), &angle);
                    points.push((plus(&x, &rx), plus(&y, &ry)));
                }
            }
        }
    }
    let lines = points
        .iter()
        .enumerate()
        .map(|(n, (x, y))| {
            let mut line = String::new();
            if n == 0 {
                for part in std::iter::once(number.as_str()).chain(kept.iter().copied()) {
                    line.push_str(part.trim());
                    line.push(' ');
                }
            }
            let (x, y) = (plus(&datum[0], x), plus(&datum[1], y));
            line + &format!("X{} Y{}", written(&x), written(&y))
        })
        .collect();
    Some(Pattern {
        lines,
        ordered: code != "G39",
    })
}

/// A coordinate as this control reads it on every setting: with a decimal point.
fn written(value: &Decimal) -> String {
    let text = path::rounded(value, DECIMALS).to_plain();
    if text.contains('.') {
        text
    } else {
        text + "."
    }
}
