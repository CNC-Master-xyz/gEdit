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
//!
//! A data entry without its end code hides where the program goes on. Every command asks
//! [`unclosed`] for those of its scope: one that changes a program refuses, a report says so.

use std::rc::Rc;

use crate::json::Json;
use crate::lex::{self, CompiledProfile, Kind, LineState, Token};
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
    end_code: String,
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
    /// The word `address` of the line whose plain number `wanted` accepts. Asked on every line,
    /// so it copies no text.
    fn word_of<'t>(
        &self,
        tokens: &'t [Token],
        address: &str,
        wanted: impl Fn(&str) -> bool,
    ) -> Option<&'t Token> {
        let named = |written: &str| {
            let upper = written.chars().flat_map(char::to_uppercase);
            upper.eq(address.chars())
        };
        tokens.iter().find(|token| {
            token.kind == Kind::Word
                && token.address.as_deref().is_some_and(named)
                && plain_value(token).is_some_and(&wanted)
        })
    }

    fn ends(&self, tokens: &[Token]) -> bool {
        self.word_of(tokens, &self.end.0, |value| value == self.end.1)
            .is_some()
    }

    /// The code and the word that open a data entry on this line, which does not end it again.
    /// The word is looked for first: it is rare (`L`), the address of the code (`G`) is on most
    /// lines.
    fn opening<'t>(&self, tokens: &'t [Token]) -> Option<(&'t Token, &'t Token)> {
        let listed = |value: &str| self.values.iter().any(|known| known == value);
        let word = self.word_of(tokens, &self.word, listed)?;
        let code = self.word_of(tokens, &self.open.0, |value| value == self.open.1)?;
        (!self.ends(tokens)).then_some((code, word))
    }

    /// `line` may open a data entry: it has the letter of the word somewhere.
    fn may_open(&self, line: &str) -> bool {
        line.contains(&self.word) || line.contains(&self.word.to_lowercase())
    }

    /// A program marker (`%`, `O1000`), or any line the profile starts a program with: a pattern
    /// has to match the line as it is written and outside its comments, so `(PART B) O1000`
    /// starts none.
    fn starts_program(&self, tokens: &[Token]) -> bool {
        let first = tokens.iter().find(|t| t.kind != Kind::Whitespace);
        if first.is_some_and(|t| t.kind == Kind::ProgramMarker) {
            return true;
        }
        if self.starts.is_empty() {
            return false;
        }
        let starts = |line: &[char]| self.starts.iter().any(|regex| regex.search(line).is_some());
        let written: Vec<char> = tokens.iter().flat_map(|t| t.text.chars()).collect();
        if !starts(&written) {
            return false;
        }
        let mut masked: Vec<char> = Vec::with_capacity(written.len());
        for token in tokens {
            let comment = token.kind == Kind::Comment;
            masked.extend(token.text.chars().map(|c| if comment { ' ' } else { c }));
        }
        starts(&masked)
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
        let end = entry.get("end").as_str()?;
        let rule = Rule {
            code: code.to_string(),
            end_code: end.to_string(),
            open: code_parts(code)?,
            end: code_parts(end)?,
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
            Place::Outside => self.rule.opening(tokens).is_some(),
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

/// A data entry without its end code: no `G11` before the next opening block, the next program or
/// the end of the document. How far its data goes cannot be told, all below the opening block
/// reads as data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unclosed {
    /// The document line of the opening block.
    pub line: i64,
    /// The code and the word that open it, as written (`G10 L50`).
    pub opening: String,
    /// The end code the profile names (`G11`).
    pub end: String,
}

/// The id of a finding on an [`Unclosed`] data entry.
pub const UNCLOSED: &str = "data-entry-open";

impl Unclosed {
    /// `the data that starts with G10 L50 on line 2 has no G11`.
    pub fn clause(&self) -> String {
        format!(
            "the data that starts with {} on line {} has no {}",
            self.opening, self.line, self.end
        )
    }

    /// Why a command that changes a program does nothing.
    pub fn refusal(&self) -> String {
        format!(
            "T{}, so gEdit cannot tell where the program goes on. Add the {}, or select only lines above line {} or in the next program.",
            &self.clause()[1..],
            self.end,
            self.line
        )
    }

    /// What a command leaves out that goes on with the lines it can read; `left` is what it does
    /// not do with the lines behind the opening block (`counted`, `drawn`, `changed`).
    pub fn warning(&self, left: &str) -> String {
        format!(
            "T{}, so gEdit reads every line below it, up to the next {}, the next program or the end of the file, as data: nothing there is {}. Check whether the {} is missing.",
            &self.clause()[1..],
            self.end,
            left,
            self.end
        )
    }

    /// The entry stands below the scope ([`Open::ahead`]), and lines of the scope were `changed`
    /// or left because nobody knows what the program does further down. A second run on changed
    /// lines would change them twice, so the first one has to be undone.
    pub fn ahead(&self, changed: bool) -> String {
        let (undo, check) = if changed {
            ("Undo the change, add", ", or check the moves, taps and threads below it: they may go on from a position, a feed or a speed changed here")
        } else {
            ("Add", "")
        };
        format!(
            "T{}, so gEdit cannot see what the program does behind it. {undo} the {} and run the command again{check}.",
            &self.clause()[1..],
            self.end,
        )
    }
}

/// The data entries without their end code of a scope ([`unclosed`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Open {
    /// Those with a line in the scope, the opening block or a line of the data, and those above it
    /// in the same program: what the lines behind their `G10` set (`G91`, a plane, a zero point)
    /// was never read. Blank lines and comments do not count.
    pub inside: Vec<Unclosed>,
    /// The first one that opens below the scope, in the program the scope ends in: a value
    /// written in the scope may be in force where that program goes on.
    pub ahead: Option<Unclosed>,
    /// The first one of every program the scope has no line of: a program of the scope may call
    /// that one, and a value written in the scope is then in force where the data starts.
    pub elsewhere: Vec<Unclosed>,
}

/// The data entries without their end code in and right below `lines`, which start at document
/// line `first`; `above` and `below` are the lines around them: the end code may stand below the
/// scope. Without `below` (`None`: not known) an entry open at the last line is not listed.
///
/// A line of the data that opens a data entry again proves that the one above has no end code: the
/// control takes no other block in this mode (Fanuc B-63684EN-01, p. 336). [`DataEntry`] reads on
/// as before, the lines between the two are data for every command.
pub fn unclosed(
    cp: &CompiledProfile,
    above: &[String],
    lines: &[String],
    below: Option<&[String]>,
    first: i64,
) -> Open {
    let mut found = Open::default();
    let Some(mut entry) = DataEntry::of(cp) else {
        return found;
    };
    let after = below.unwrap_or(&[]);
    let all = || above.iter().chain(lines).chain(after);
    if !all().any(|line| entry.rule.may_open(line)) {
        return found;
    }
    let scope = first..first + lines.len() as i64;
    let mut open: Option<Unclosed> = None;
    let opened = |number: i64, tokens: &[Token], rule: &Rule| {
        rule.opening(tokens).map(|(code, word)| Unclosed {
            line: number,
            opening: format!("{} {}", code.text.trim(), word.text.trim()),
            end: rule.end_code.clone(),
        })
    };
    let mut in_scope = false;
    // The scope is behind, and no program has started since.
    let mut same_program = true;
    // Entries of the program so far that end in front of the scope.
    let mut above_scope: Vec<Unclosed> = Vec::new();
    // The first entry of the program so far, and whether the scope has a line of that program.
    let mut of_program: Option<Unclosed> = None;
    let mut touched = false;
    let mut elsewhere: Vec<Unclosed> = Vec::new();
    let mut state: Option<LineState> = None;
    let mut keep = |open: Unclosed, in_scope: bool, same_program: bool| {
        if in_scope {
            found.inside.push(open);
        } else if same_program && open.line >= scope.end && found.ahead.is_none() {
            found.ahead = Some(open);
        }
    };
    for (number, text) in (first - above.len() as i64..).zip(all()) {
        let (tokens, next) = lex::tokenize_line(text, cp, state);
        state = Some(next);
        let written = |t: &Token| !matches!(t.kind, Kind::Whitespace | Kind::Comment);
        let in_line = scope.contains(&number) && tokens.iter().any(written);
        match entry.step(&tokens) {
            Place::Outside => {
                if !above_scope.is_empty() && entry.rule.starts_program(&tokens) {
                    above_scope.clear();
                }
                if let Some(open) = open.take() {
                    of_program.get_or_insert_with(|| open.clone());
                    keep(open, in_scope, same_program);
                }
                if entry.rule.starts_program(&tokens) {
                    elsewhere.extend(of_program.take().filter(|_| !touched));
                    touched = false;
                    same_program = same_program && number < scope.end;
                }
                in_scope = scope.contains(&number);
                open = opened(number, &tokens, &entry.rule);
            }
            Place::Data => {
                if let Some(again) = opened(number, &tokens, &entry.rule) {
                    if let Some(open) = open.replace(again) {
                        of_program.get_or_insert_with(|| open.clone());
                        if !in_scope && open.line < scope.start {
                            above_scope.push(open);
                        } else {
                            keep(open, in_scope, same_program);
                        }
                    }
                    in_scope = false;
                }
                in_scope |= in_line;
            }
            Place::End => open = None,
        }
        touched |= in_line;
        if in_line {
            for open in above_scope.drain(..) {
                keep(open, true, same_program);
            }
        }
    }
    if let Some(open) = open.filter(|_| below.is_some()) {
        of_program.get_or_insert_with(|| open.clone());
        keep(open, in_scope, same_program);
    }
    elsewhere.extend(of_program.filter(|_| !touched));
    found.elsewhere = elsewhere;
    found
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

    /// Which data entries have no end code, asked for a part of a program.
    #[test]
    fn a_data_entry_without_its_end_code_is_named_where_the_scope_touches_it() {
        let profile = load("resolved/profiles/fanuc-gcode.json");
        let cp = lex::compile_profile(&profile).expect("a profile");
        let text = [
            "O1",
            "N1 G10 L52",
            "N2 R1",
            "G11", // closed
            "g010L3. P1",
            "T1 L50",
            "G0 X1.",
            "",
            "(NEXT)", // open: the lines 5 to 7
            "O2",
            "G0 X1.",
            "G10 L50",
            "%", // open: line 12
        ];
        let all: Vec<String> = text.iter().map(|line| line.to_string()).collect();
        let at = |from: usize, to: usize, below: bool| -> Vec<(i64, String)> {
            let below = below.then_some(&all[to..]);
            unclosed(
                &cp,
                &all[..from - 1],
                &all[from - 1..to],
                below,
                from as i64,
            )
            .inside
            .into_iter()
            .map(|open| (open.line, open.opening))
            .collect()
        };
        let (five, twelve) = ((5, "g010 L3.".to_string()), (12, "G10 L50".to_string()));
        assert_eq!(at(1, 13, true), [five.clone(), twelve.clone()]);
        for (from, to) in [(1, 4), (2, 3), (3, 3), (8, 9), (8, 11), (13, 13)] {
            assert_eq!(at(from, to, true), [], "lines {from} to {to}");
        }
        for (from, to) in [(1, 5), (5, 5), (6, 6), (7, 11)] {
            assert_eq!(
                at(from, to, true),
                std::slice::from_ref(&five),
                "lines {from} to {to}"
            );
        }
        // The lines below were not sent: only what the next program ends is known to be open.
        assert_eq!(at(6, 7, false), []);
        assert_eq!(at(6, 10, false), [five]);
        assert_eq!(at(3, 3, false), []);
        assert_eq!(at(12, 12, true), [twelve]);
        // The one below the scope, in the same program.
        let ahead = |from: usize, to: usize| {
            let (above, below) = (&all[..from - 1], &all[to..]);
            let open = unclosed(&cp, above, &all[from - 1..to], Some(below), from as i64);
            open.ahead.map(|open| open.line)
        };
        assert_eq!(ahead(1, 1), Some(5));
        assert_eq!(ahead(3, 4), Some(5));
        assert_eq!(ahead(1, 5), None);
        assert_eq!(ahead(8, 9), None);
        assert_eq!(ahead(10, 11), Some(12));
        assert_eq!(ahead(1, 13), None);
        // The one of a program the scope has no line of.
        let elsewhere = |from: usize, to: usize| -> Vec<i64> {
            let (above, below) = (&all[..from - 1], &all[to..]);
            let open = unclosed(&cp, above, &all[from - 1..to], Some(below), from as i64);
            open.elsewhere.iter().map(|open| open.line).collect()
        };
        assert_eq!(elsewhere(1, 1), [12]);
        assert_eq!(elsewhere(10, 11), [5]);
        assert_eq!(elsewhere(7, 10), []);
        assert_eq!(elsewhere(13, 13), [5, 12]);
        // An opening block inside the data: the entry above has no end, and a new one starts.
        let text = [
            "G10 L52", "N1 R1", "G0 X1.", "G10 L50", "N2 R1", "G11", "G0 X1.", "", "(NEXT)", "O2",
            "G0 X1.",
        ];
        let twice: Vec<String> = text.iter().map(|line| line.to_string()).collect();
        let open = |from: usize, to: usize| {
            let (above, below) = (&twice[..from - 1], &twice[to..]);
            let open = unclosed(&cp, above, &twice[from - 1..to], Some(below), from as i64);
            let inside: Vec<i64> = open.inside.iter().map(|open| open.line).collect();
            (inside, open.ahead.map(|open| open.line))
        };
        for from in 1..=7 {
            for to in from..=7 {
                assert_eq!(open(from, to), (vec![1], None), "lines {from} to {to}");
            }
        }
        // The next program is no concern of it, blank lines and comments in front included.
        for (from, to) in [(8, 9), (8, 11), (10, 11), (11, 11)] {
            assert_eq!(open(from, to), (vec![], None), "lines {from} to {to}");
        }
        assert_eq!(open(7, 11), (vec![1], None));
        // A control without a data entry has none.
        let brother = lex::compile_profile(&load("resolved/profiles/brother.json"));
        let brother = brother.expect("a profile");
        assert_eq!(unclosed(&brother, &[], &all, Some(&[]), 1), Open::default());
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
