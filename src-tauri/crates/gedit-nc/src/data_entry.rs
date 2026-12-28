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
//! * a program marker (`%`, `O1234`), or any line the profile starts a program with
//!   (`program.start`), ends a data entry whose end code is missing.
//!
//! `tests/fixtures/data-entry/cases.json` holds both to one list of cases.

use std::rc::Rc;

use crate::json::Json;
use crate::lex::{CompiledProfile, Kind, Token};
use crate::re::Regex;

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

/// What a profile declares, read once.
#[derive(Debug)]
struct Rule {
    code: String,
    open: (String, String),
    end: (String, String),
    word: String,
    values: Vec<String>,
    /// `program.start`: the lines a program starts with.
    starts: Vec<Regex>,
}

/// The data entry mode of a program read line by line.
#[derive(Clone, Debug)]
pub struct DataEntry {
    rule: Rc<Rule>,
    on: bool,
}

/// `G10` as its letters and its number without leading zeros.
fn code_parts(code: &str) -> Option<(String, String)> {
    let at = code.find(|c: char| c.is_ascii_digit())?;
    let (letters, digits) = code.split_at(at);
    if letters.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some((letters.to_uppercase(), without_zeros(digits).to_string()))
}

fn without_zeros(digits: &str) -> &str {
    let short = digits.trim_start_matches('0');
    if short.is_empty() {
        "0"
    } else {
        short
    }
}

/// The value of a word when it is a plain number (`52`, `052`, `52.`), without leading zeros.
fn plain_value(token: &Token) -> Option<&str> {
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

impl Rule {
    /// The line has a word `address` whose plain number `wanted` accepts. Asked on every line, so
    /// it copies no text.
    fn has(&self, tokens: &[Token], address: &str, wanted: impl Fn(&str) -> bool) -> bool {
        let named = |written: &str| {
            let upper = written.chars().flat_map(char::to_uppercase);
            upper.eq(address.chars())
        };
        tokens.iter().any(|token| {
            token.kind == Kind::Word
                && token.address.as_deref().is_some_and(named)
                && plain_value(token).is_some_and(&wanted)
        })
    }

    fn ends(&self, tokens: &[Token]) -> bool {
        self.has(tokens, &self.end.0, |value| value == self.end.1)
    }

    /// The line opens a data entry and does not end it again. The word is looked for first: it
    /// is rare (`L`), the address of the code (`G`) is on most lines.
    fn opens(&self, tokens: &[Token]) -> bool {
        let listed = |value: &str| self.values.iter().any(|known| known == value);
        self.has(tokens, &self.word, listed)
            && self.has(tokens, &self.open.0, |value| value == self.open.1)
            && !self.ends(tokens)
    }

    /// A program marker (`%`, `O1000`), or any line the profile starts a program with, outside
    /// a comment.
    fn starts_program(&self, tokens: &[Token]) -> bool {
        let first = tokens.iter().find(|t| t.kind != Kind::Whitespace);
        if first.is_some_and(|t| t.kind == Kind::ProgramMarker) {
            return true;
        }
        if self.starts.is_empty() {
            return false;
        }
        let mut line: Vec<char> = Vec::new();
        for token in tokens {
            let comment = token.kind == Kind::Comment;
            line.extend(token.text.chars().map(|c| if comment { ' ' } else { c }));
        }
        self.starts
            .iter()
            .any(|regex| regex.search(&line).is_some())
    }
}

impl DataEntry {
    /// The declaration of the profile, or `None` where the block number is never data.
    pub fn of(cp: &CompiledProfile) -> Option<DataEntry> {
        let number = cp.profile.get("syntax").get("blockNumber");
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
        let rule = Rule {
            code: code.to_string(),
            open: code_parts(code)?,
            end: code_parts(entry.get("end").as_str()?)?,
            word: entry.get("word").as_str()?.to_uppercase(),
            values,
            starts: cp.patterns.program_start.clone(),
        };
        Some(DataEntry {
            rule: Rc::new(rule),
            on: false,
        })
    }

    /// The opening code as the profile writes it (`G10`), for a message.
    pub fn code(&self) -> &str {
        &self.rule.code
    }

    /// Whether the next line stands inside the data.
    pub fn is_open(&self) -> bool {
        self.on
    }

    /// Where the next line stands, without going on to it. A line outside the data costs nothing:
    /// the block that opens an entry is outside too.
    pub fn place_of(&self, tokens: &[Token]) -> Place {
        if !self.on || self.rule.starts_program(tokens) {
            Place::Outside
        } else if self.rule.ends(tokens) {
            Place::End
        } else {
            Place::Data
        }
    }

    /// Takes the next line's tokens and says where the line stands.
    pub fn step(&mut self, tokens: &[Token]) -> Place {
        let place = self.place_of(tokens);
        self.on = match place {
            Place::Outside => self.rule.opens(tokens),
            Place::Data => true,
            Place::End => false,
        };
        place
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

    fn fixtures() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tests/fixtures")
    }

    fn load(name: &str) -> Json {
        let text = std::fs::read_to_string(fixtures().join(name)).expect(name);
        Json::parse(&text).expect("JSON")
    }

    fn places_with(cp: &CompiledProfile, lines: &[&str]) -> Vec<Place> {
        // A profile without a data entry has every line outside.
        let mut entry = DataEntry::of(cp);
        let mut state = None;
        lines
            .iter()
            .map(|line| {
                let (tokens, next) = lex::tokenize_line(line, cp, state);
                state = Some(next);
                entry.as_mut().map_or(Place::Outside, |entry| {
                    // The look ahead says what the step says, and leaves the entry as it was.
                    let ahead = entry.place_of(&tokens);
                    let place = entry.step(&tokens);
                    assert_eq!(ahead, place, "{line}");
                    place
                })
            })
            .collect()
    }

    fn places(lines: &[&str]) -> Vec<Place> {
        let profile = load("resolved/profiles/fanuc-gcode.json");
        places_with(&lex::compile_profile(&profile).expect("a profile"), lines)
    }

    /// The list `src/lib/core/nc/dataEntry.test.ts` holds the app's rule to.
    #[test]
    fn the_cases_both_twins_share() {
        let cases = load("data-entry/cases.json");
        let mut seen = 0;
        for case in cases.get("cases").items() {
            let name = case.get("name").as_str().expect("a name");
            let (mut lines, mut want) = (Vec::new(), Vec::new());
            for row in case.get("lines").items() {
                want.push(row.items()[0].as_str().expect("a place"));
                lines.push(row.items()[1].as_str().expect("a line"));
            }
            for id in case.get("profiles").items() {
                let id = id.as_str().expect("a profile");
                let mut profile = load(&format!("resolved/profiles/{}.json", id));
                let start = case.get("programStart");
                if !start.is_null() {
                    let mut program = profile.get("program").as_obj().expect("program").clone();
                    program.insert("start", start.clone());
                    let mut whole = profile.as_obj().expect("a profile").clone();
                    whole.insert("program", Json::Obj(program));
                    profile = Json::Obj(whole);
                }
                let cp = lex::compile_profile(&profile).expect("a profile");
                let got: Vec<&str> = places_with(&cp, &lines)
                    .iter()
                    .map(|place| match place {
                        Place::Outside => "out",
                        Place::Data => "data",
                        Place::End => "end",
                    })
                    .collect();
                assert_eq!(got, want, "{} ({})", name, id);
                seen += 1;
            }
        }
        assert!(seen >= 20, "{} cases", seen);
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
