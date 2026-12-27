//! Data entry blocks: the part of a program whose words are data for the control
//! (`syntax.blockNumber.dataEntry` of the profile; Fanuc `G10 L52` … `G11`).
//!
//! Between the block that opens the mode and the one that ends it, `N1420 P1 R20000` writes
//! parameter 1420 and `T101 S3000 F200` is a line of the tool table: the `N` is no block
//! number, the `S` no spindle speed, the `F` no feed and the `R` no radius. A command that
//! counts or changes such words asks [`DataEntry::step`] for every line, in order.
//!
//! The rules are those of the app's `src/lib/core/nc/dataEntry.ts`:
//!
//! * the opening block (the code beside the word with one of its values, plain numbers only)
//!   is an ordinary block;
//! * every line behind it is inside, up to and including the one with the end code;
//! * a program marker (`%`, `O1234`) ends a data entry whose end code is missing.

use crate::json::Json;
use crate::lex::{Kind, Token};

/// Where a line stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// An ordinary line, the opening block included.
    Outside,
    /// A data line.
    Data,
    /// The line with the end code. Its number is data too.
    End,
}

impl Place {
    /// The line stands in the data entry, the end line included: its `N` is no block number.
    pub fn inside(self) -> bool {
        self != Place::Outside
    }
}

/// The data entry mode of a program read line by line.
#[derive(Clone, Debug)]
pub struct DataEntry {
    /// The opening code as the profile writes it (`G10`), for a message.
    pub code: String,
    open: (String, String),
    end: (String, String),
    word: String,
    values: Vec<String>,
    on: bool,
}

/// `G10` as its letters and its number without leading zeros.
fn code_parts(code: &str) -> Option<(String, String)> {
    let at = code.find(|c: char| c.is_ascii_digit())?;
    let (letters, digits) = code.split_at(at);
    if letters.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some((letters.to_uppercase(), without_zeros(digits)))
}

fn without_zeros(digits: &str) -> String {
    let short = digits.trim_start_matches('0');
    if short.is_empty() { "0" } else { short }.to_string()
}

/// The value of a word when it is a plain number (`52`, `052`, `52.`), without leading zeros.
fn plain_value(token: &Token) -> Option<String> {
    let text = token.value_text.as_deref()?;
    let whole = match text.split_once('.') {
        Some((whole, rest)) if rest.bytes().all(|b| b == b'0') => whole,
        Some(_) => return None,
        None => text,
    };
    if whole.is_empty() || !whole.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some(without_zeros(whole))
}

impl DataEntry {
    /// The declaration of `profile`, or `None` where the block number is never data.
    pub fn of(profile: &Json) -> Option<DataEntry> {
        let number = profile.get("syntax").get("blockNumber");
        let entry = number.get("dataEntry");
        entry.as_obj()?;
        if number.get("mode").as_str() == Some("leading-integer") {
            return None;
        }
        let code = entry.get("code").as_str()?;
        let values: Vec<String> = entry
            .get("values")
            .items()
            .iter()
            .filter_map(|value| match value {
                Json::Int(value) if *value >= 0 => Some(value.to_string()),
                _ => None,
            })
            .collect();
        Some(DataEntry {
            code: code.to_string(),
            open: code_parts(code)?,
            end: code_parts(entry.get("end").as_str()?)?,
            word: entry.get("word").as_str()?.to_uppercase(),
            values,
            on: false,
        })
    }

    /// Whether the next line stands inside the data.
    pub fn is_open(&self) -> bool {
        self.on
    }

    /// Takes the next line's tokens and says where the line stands.
    pub fn step(&mut self, tokens: &[Token]) -> Place {
        let first = tokens.iter().find(|t| t.kind != Kind::Whitespace);
        let inside = self.on && first.is_none_or(|t| t.kind != Kind::ProgramMarker);
        let (mut opens, mut ends, mut word) = (false, false, false);
        for token in tokens.iter().filter(|t| t.kind == Kind::Word) {
            let address = match token.address.as_deref() {
                Some(address) => address.to_uppercase(),
                None => continue,
            };
            let mine = address == self.open.0 || address == self.end.0 || address == self.word;
            let Some(value) = (if mine { plain_value(token) } else { None }) else {
                continue;
            };
            opens |= address == self.open.0 && value == self.open.1;
            ends |= address == self.end.0 && value == self.end.1;
            word |= address == self.word && self.values.contains(&value);
        }
        if inside {
            self.on = !ends;
            return if ends { Place::End } else { Place::Data };
        }
        self.on = opens && word && !ends;
        Place::Outside
    }

    /// Back to the state at the top of a program.
    pub fn reset(&mut self) {
        self.on = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lex;

    fn fanuc() -> lex::CompiledProfile {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../tests/fixtures/resolved/profiles/fanuc-gcode.json"
        );
        let text = std::fs::read_to_string(path).expect("the resolved profile");
        lex::compile_profile(&Json::parse(&text).expect("JSON")).expect("a profile")
    }

    fn places(lines: &[&str]) -> Vec<Place> {
        let cp = fanuc();
        let mut entry = DataEntry::of(&cp.profile).expect("Fanuc declares data entry");
        lines
            .iter()
            .map(|line| entry.step(&lex::tokenize_line(line, &cp, None).0))
            .collect()
    }

    #[test]
    fn the_lines_up_to_the_end_code_are_inside() {
        use Place::*;
        assert_eq!(
            places(&["N10 G10 L52", "N1420 P1 R20000", "", "N40 G11", "N50 G0 X0"]),
            [Outside, Data, Data, End, Outside]
        );
        assert_eq!(places(&["G010 L052.", "N1 R1"]), [Outside, Data]);
    }

    #[test]
    fn a_one_shot_g10_a_comment_and_a_variable_open_nothing() {
        for line in [
            "G10 L2 P1 X0",
            "(G10 L52)",
            "G10 L#100",
            "G10 L520",
            "G10.6 L52",
            "L52",
            "G10 L52 G11",
        ] {
            assert_eq!(places(&[line, "N1 R1"]), [Place::Outside; 2], "{}", line);
        }
    }

    #[test]
    fn the_next_program_ends_one_without_an_end_code() {
        use Place::*;
        assert_eq!(
            places(&["G10 L52", "N1 R1", "O2000", "N1 G0 X0"]),
            [Outside, Data, Outside, Outside]
        );
    }
}
