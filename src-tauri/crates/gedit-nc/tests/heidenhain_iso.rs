//! Heidenhain DIN/ISO (D7.4): the reader and the commands on the code file of the dialect and
//! the profile of `tests/fixtures/heidenhain-iso/reader-profile.json`, which the TypeScript
//! tests read too. Every program is synthetic.
//!
//! Page numbers in the comments are those of `docs/planning/syntax/syntax-heidenhain-iso.md`:
//! `640` is the DIN/ISO user's manual of the TNC 640, `530a` the one of the iTNC 530, `426` the
//! one of the TNC 426 and TNC 430.

use std::path::PathBuf;

use gedit_nc::json::{Json, Obj};
use gedit_nc::lex::{self, Kind, LineState, Token};
use gedit_nc::script::Outcome;
use gedit_nc::{backplot, commands};

fn load(path: &str) -> Json {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let text = std::fs::read_to_string(root.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
    Json::parse(&text).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn reader_profile() -> Json {
    load("tests/fixtures/heidenhain-iso/reader-profile.json")
        .get("profile")
        .clone()
}

fn json(text: &str) -> Json {
    Json::parse(text).unwrap_or_else(|e| panic!("{text}: {e}"))
}

/// `json` with `value` at `key`; [`Json::Null`] takes the key away.
fn with(json: &Json, key: &str, value: Json) -> Json {
    let mut out = Obj::new();
    for (name, old) in json.as_obj().expect("an object").iter() {
        if name != key {
            out.insert(name, old.clone());
        }
    }
    if !value.is_null() {
        out.insert(key, value);
    }
    Json::Obj(out)
}

struct Iso {
    profile: Json,
    codes: Json,
    machine: Json,
}

impl Iso {
    fn new() -> Iso {
        Iso {
            profile: reader_profile(),
            codes: load("src/lib/data/codes/heidenhain-iso.json")
                .get("codes")
                .clone(),
            machine: json("{}"),
        }
    }

    /// The profile with `value` at `member` of its `part`; [`Json::Null`] takes the member away.
    fn field(mut self, part: &str, member: &str, value: Json) -> Iso {
        let part_with = with(self.profile.get(part), member, value);
        self.profile = with(&self.profile, part, part_with);
        self
    }

    /// As if the dialect's positions were read.
    fn positions_read(self) -> Iso {
        self.field("syntax", "positionsUnread", Json::Null)
    }

    fn context(&self, params: &str, lines: usize) -> Json {
        let mut context = json(
            r#"{"contract": 2,
                "document": {"path": null, "name": "input.i", "profile": "heidenhain-iso",
                             "encoding": "utf-8", "hasBom": false, "lineEnding": "lf",
                             "modified": false},
                "input": {"scope": "document", "startLine": 1},
                "cursor": {"line": 1, "column": 1}}"#,
        );
        let input = with(context.get("input"), "endLine", Json::Int(lines as i64));
        context = with(&context, "input", input);
        context = with(&context, "params", json(params));
        context = with(&context, "profile", self.profile.clone());
        context = with(&context, "codes", self.codes.clone());
        with(&context, "machine", self.machine.clone())
    }

    fn outcome(&self, command: &str, params: &str, program: &[&str]) -> Outcome {
        let input: Vec<String> = program.iter().map(|line| line.to_string()).collect();
        commands::run(command, &self.context(params, input.len()), &input).expect("a command")
    }

    fn answer(&self, command: &str, params: &str, program: &[&str]) -> Json {
        let outcome = self.outcome(command, params, program);
        assert_eq!((outcome.code, outcome.stderr.as_str()), (0, ""));
        Json::parse(&outcome.stdout).expect("a JSON answer")
    }
}

/// `kind:text`, and for a word its address and value, as the shared golden writes a token.
fn written(token: &Token) -> String {
    let mut out = format!("{}:{}", token.kind.as_str(), token.text);
    if token.kind == Kind::Word {
        out.push_str(&format!(
            "|{}|{}{}",
            token.address.as_deref().unwrap_or(""),
            token.value_text.as_deref().unwrap_or(""),
            if token.incremental { "|+I" } else { "" }
        ));
    }
    out
}

#[test]
fn every_line_reads_as_the_golden_typescript_reads_too() {
    let cp = lex::compile_profile(&reader_profile()).expect("the profile compiles");
    let golden = load("tests/fixtures/heidenhain-iso/reader-tokens.json");
    assert!(golden.get("lines").items().len() >= 45);
    for entry in golden.get("lines").items() {
        let line = entry.get("line").as_str().expect("line");
        let (tokens, _) = lex::tokenize_line(line, &cp, None::<LineState>);
        let got: Vec<String> = tokens
            .iter()
            .filter(|token| token.kind != Kind::Whitespace)
            .map(written)
            .collect();
        let want: Vec<&str> = entry
            .get("tokens")
            .items()
            .iter()
            .filter_map(Json::as_str)
            .collect();
        assert_eq!(got, want, "{line}");
    }
}

// -- the commands that need the positions ------------------------------------

const UNREAD: &str = "gEdit does not read the positions of Heidenhain DIN/ISO programs yet.";

const PART: [&str; 9] = [
    "%PLATE-7 G71 *",
    "N10 G30 G17 X+0 Y+0 Z-25 *",
    "N20 G31 G90 X+120 Y+80 Z+0 *",
    "N30 T4 G17 S6200 *",
    "N40 G00 G40 G90 Z+80 M3 *",
    "N50 G90 X+45 G91 Y-8 *",
    "N60 G01 Z-6 F1800 *",
    "N70 G00 G40 Z+80 M2 *",
    "N99999999 %PLATE-7 G71 *",
];

/// The whole program is refused before the form is read (`{}` is no form of most commands),
/// with one sentence and no result; without the switch the command answers something else.
fn refuses(command: &str) {
    let outcome = Iso::new().outcome(command, "{}", &PART);
    assert_eq!(outcome.code, 1);
    assert_eq!(outcome.stdout, "");
    assert_eq!(outcome.stderr, format!("{UNREAD}\n"));
    let read = Iso::new().positions_read().outcome(command, "{}", &PART);
    assert!(!read.stderr.contains(UNREAD), "{}", read.stderr);
}

#[test]
fn translate_refuses() {
    refuses("translate");
}

#[test]
fn rotate_refuses() {
    refuses("rotate");
}

#[test]
fn mirror_refuses() {
    refuses("mirror");
}

#[test]
fn address_arithmetic_refuses() {
    refuses("address_arithmetic");
}

#[test]
fn extents_refuses() {
    refuses("extents");
}

#[test]
fn statistics_and_time_refuses() {
    refuses("time_estimate");
}

#[test]
fn expand_drilling_cycles_refuses() {
    refuses("expand_cycles");
}

#[test]
fn scale_feed_rates_refuses() {
    refuses("scale_feed");
}

#[test]
fn the_backplot_refuses() {
    let lines: Vec<String> = PART.iter().map(|line| line.to_string()).collect();
    let unread = Iso::new().context("{}", lines.len());
    assert_eq!(backplot::compute(&unread, &lines), Err(UNREAD.to_string()));
    let read = Iso::new().positions_read().context("{}", lines.len());
    assert!(backplot::compute(&read, &lines).is_ok());
}

/// The list the app refuses by before it opens a form is the crate's.
#[test]
fn the_app_and_the_crate_refuse_the_same_commands() {
    let shared = load("tests/fixtures/heidenhain-iso/position-commands.json");
    let listed: Vec<&str> = shared.items().iter().filter_map(Json::as_str).collect();
    let refusing: Vec<&str> = commands::COMMANDS
        .iter()
        .filter(|command| command.positions)
        .map(|command| command.name)
        .collect();
    assert_eq!(listed, refusing);
    for name in commands::NAMES {
        let outcome = Iso::new().outcome(name, "{}", &PART);
        assert_eq!(
            outcome.stderr.contains(UNREAD),
            refusing.contains(&name),
            "{name}"
        );
    }
}

/// The sentence names the profile, not a control of its own: a user's copy has another name.
#[test]
fn the_refusal_names_the_profile_in_use() {
    let mut iso = Iso::new();
    iso.profile = with(&iso.profile, "name", Json::from("Our TNC 640"));
    let outcome = iso.outcome("translate", "{}", &PART);
    assert_eq!(
        outcome.stderr,
        "gEdit does not read the positions of Our TNC 640 programs yet.\n"
    );
}

/// Check Program runs, but not its comparison with the machine's travel, and it says so.
#[test]
fn check_program_leaves_the_travel_out_and_says_so() {
    let limits = r#"{"limits": {"units": "mm", "travel": {"X": {"min": 0, "max": 100}}}}"#;
    let program = [
        "%P G71 *",
        "N10 T1 G17 S500 *",
        "N20 G00 G90 X+500 M91 *",
        "N99999999 %P G71 *",
    ];
    let mut iso = Iso::new();
    iso.machine = json(limits);
    let unread = iso.answer("program_checks", "{}", &program).dump();
    assert!(
        unread.contains(&format!("Travel is not checked: {UNREAD}")),
        "{unread}"
    );
    assert!(!unread.contains("outside the travel"), "{unread}");
    let read = iso
        .positions_read()
        .answer("program_checks", "{}", &program)
        .dump();
    assert!(read.contains("outside the travel"), "{read}");
}

// -- Scale Spindle Speeds ----------------------------------------------------

/// The speeds `S` and `T … S` of `body` after Scale Spindle Speeds at 200 per cent, in a
/// program that starts with `S300`.
fn doubled(body: &[&str]) -> Vec<String> {
    let mut program = vec!["%P G71 *", "N10 T4 G17 S300 *"];
    program.extend(body);
    program.push("N99999999 %P G71 *");
    let answer = Iso::new().answer("scale_speed", r#"{"percent": 200}"#, &program);
    let text = answer.get("text").as_str().expect("text").to_string();
    text.lines()
        .filter_map(|line| line.split_once(" S"))
        .map(|(_, rest)| rest.split(' ').next().unwrap_or("").to_string())
        .collect()
}

const RIGID_TAP: &str = "N20 G207 Q200=2 Q201=-20 Q239=+1 Q203=+0 Q204=50 *";

/// A cycle is defined once and runs at the next `G79`, `M99` or at every position under `M89`
/// (530a p. 303–304), so the speed of a tap is the one in force there.
#[test]
fn the_speed_a_tap_runs_at_is_not_scaled() {
    assert_eq!(
        doubled(&[
            RIGID_TAP,
            "N30 S500 *",
            "N40 G00 X+10 Y+10 M99 *",
            "N50 S800 *",
            "N60 X+20 *"
        ]),
        ["300", "500", "1600"]
    );
    let older = "N20 G84 P01 2 P02 -20 P03 0 P04 500 *";
    assert_eq!(
        doubled(&[older, "N30 X+10 S500 *", "N40 G79 *"]),
        ["300", "500"]
    );
    assert_eq!(
        doubled(&[RIGID_TAP, "N30 T5 G17 S500 *", "N40 G79:G01 X+10 *"]),
        ["300", "500"]
    );
    assert_eq!(
        doubled(&[RIGID_TAP, "N30 S500 *", "N40 G220 Q216=+50 *"]),
        ["300", "500"]
    );
    // The same cycle written over several lines.
    let lines = [
        "N20 G207 RIGID TAPPING ~",
        "Q200=2 ~",
        "Q201=-20 ~",
        "Q239=+1 *",
    ];
    let body: Vec<&str> = lines
        .into_iter()
        .chain(["N30 S500 *", "N40 X+10 M99 *"])
        .collect();
    assert_eq!(doubled(&body), ["300", "500"]);
}

#[test]
fn the_speed_of_every_tap_under_m89_is_not_scaled() {
    assert_eq!(
        doubled(&[
            RIGID_TAP,
            "N30 X+0 M89 *",
            "N40 S500 *",
            "N50 X+10 *",
            "N60 S600 *",
            "N70 G10 R+20 H+30 *",
            "N80 S700 *",
            "N90 X+30 M99 *",
            "N100 S900 *",
            "N110 X+1 *",
        ]),
        ["300", "500", "600", "700", "1800"]
    );
}

#[test]
fn a_speed_no_tap_runs_at_is_scaled() {
    let drill = "N20 G200 Q200=2 Q201=-20 *";
    assert_eq!(
        doubled(&[drill, "N30 S500 *", "N40 X+10 M99 *"]),
        ["600", "1000"]
    );
    // Another definition takes the place of the tap; `G62` (tolerance) runs nothing.
    assert_eq!(
        doubled(&[
            RIGID_TAP,
            "N30 S500 *",
            "N40 G62 T0,05 *",
            drill,
            "N50 X+10 M99 *"
        ]),
        ["300", "1000"]
    );
}

/// The `S` of `G36` is an angle the spindle turns to, not a speed.
#[test]
fn the_angle_of_a_spindle_orientation_is_not_scaled() {
    assert_eq!(
        doubled(&["N20 G36 S90 *", "N30 S500 *"]),
        ["600", "90", "1000"]
    );
}
