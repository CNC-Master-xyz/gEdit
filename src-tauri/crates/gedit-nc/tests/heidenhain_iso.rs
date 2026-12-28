//! Heidenhain DIN/ISO (D7.4): the reader and the commands on the built-in profile and the code
//! file of the dialect. The TypeScript tests read the same two files and the same golden lines
//! of `tests/fixtures/heidenhain-iso/`. Every program is synthetic.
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

fn built_in() -> Json {
    load("src/lib/data/profiles/heidenhain-iso.json")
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
            profile: built_in(),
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
    let cp = lex::compile_profile(&built_in()).expect("the profile compiles");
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

const UNREAD: &str = "gEdit does not yet read the positions of programs for Heidenhain DIN/ISO.";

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
    iso.profile = with(&iso.profile, "name", Json::from("Our TNC 640, hall 2"));
    let outcome = iso.outcome("translate", "{}", &PART);
    assert_eq!(
        outcome.stderr,
        "gEdit does not yet read the positions of programs for Our TNC 640, hall 2.\n"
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
/// (530a p. 303–304), so the speed of a tap is the one in force there. The `S300` of the first
/// block is in force at the definition only, where nothing is cut.
#[test]
fn the_speed_a_tap_runs_at_is_not_scaled() {
    assert_eq!(
        doubled(&[
            RIGID_TAP,
            "N30 S500 *",
            "N40 G00 X+10 Y+10 M99 *",
            "N50 S800 *",
            "N60 X+20 *",
            "N70 M30 *"
        ]),
        ["600", "500", "1600"]
    );
    // Without `M30` another program may call this one and run the cycle behind the call.
    assert_eq!(
        doubled(&[
            RIGID_TAP,
            "N30 S500 *",
            "N40 G00 X+10 Y+10 M99 *",
            "N50 S800 *",
            "N60 X+20 *"
        ]),
        ["600", "500", "800"]
    );
    let older = "N20 G84 P01 2 P02 -20 P03 0 P04 500 *";
    assert_eq!(
        doubled(&[older, "N30 X+10 S500 *", "N40 G79 *"]),
        ["600", "500"]
    );
    assert_eq!(
        doubled(&[RIGID_TAP, "N30 T5 G17 S500 *", "N40 G79:G01 X+10 *"]),
        ["600", "500"]
    );
    assert_eq!(
        doubled(&[RIGID_TAP, "N30 S500 *", "N40 G220 Q216=+50 *"]),
        ["600", "500"]
    );
    // A subprogram or a program may run the cycle, whatever is defined after the call.
    let drill = "N50 G200 Q200=2 *";
    for call in ["N40 L4,0 *", "N40 L \"TAPS\",2 *", "N40 %TAPS *"] {
        assert_eq!(
            doubled(&[RIGID_TAP, "N30 S500 *", call, drill]),
            ["600", "500"],
            "{call}"
        );
    }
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
    assert_eq!(doubled(&body), ["600", "500"]);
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
            "N120 M30 *",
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
        ["600", "1000"]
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

// -- Check Program -------------------------------------------------------------

/// `line check` of every finding, and the messages.
fn checked(program: &[&str]) -> Vec<(String, String)> {
    let answer = Iso::new().answer("program_checks", "{}", program);
    answer
        .get("rows")
        .items()
        .iter()
        .map(|row| {
            let text = |key: &str| row.get(key).as_str().unwrap_or("").to_string();
            (
                format!("{} {}", row.get("line").dump(), text("checkId")),
                text("message"),
            )
        })
        // The stops are a list for the machinist, no fault.
        .filter(|(at, _)| !at.ends_with(" stops"))
        .collect()
}

/// A program with every kind of call, label, jump and cycle definition of the note (sections 5
/// and 6). The subprogram stands between `M30` and the last block, as the manuals ask
/// (640 p. 247).
const CLEAN: [&str; 47] = [
    "%PART-1 G71 *",
    "; T5 M6 IS A COMMENT",
    "N10 G30 G17 X+0 Y+0 Z-20 *",
    "N20 G31 G90 X+100 Y+100 Z+0 *",
    "N30 G99 T4 L+50 R+5 *",
    "N40 T4 G17 S3000 *",
    "N50 G51 T7 *",
    "N60 G00 G40 G90 Z+100 M3 *",
    "N70 G200 DRILLING",
    "Q200=2 ;CLEARANCE",
    "Q201=-20 ;DEPTH",
    "Q206=120 ;PLUNGE FEED",
    "Q202=5 ;INFEED",
    "Q210=0 ;DWELL",
    "Q203=+0 ;SURFACE",
    "Q204=50 ;2ND CLEARANCE",
    "N80 X+10 Y+10 M99 *",
    "N90 L4,0 *",
    "N100 G98 L \"SLOT\" *",
    "N110 G91 X+10 *",
    "N120 L \"SLOT\",3 *",
    "N130 %PLATE *",
    "N140 %:PGM: \"TNC:\\SUB\\A.I\" *",
    "N150 %<>% *",
    "N160 Q5 = Q2 * ( Q3 + 1 ) % 2 *",
    "N170 D00 Q1 P01 +5 *",
    "N180 D09 P01 +Q1 P02 +0 P03 4 *",
    "N190 G62 T0,05 *",
    "N200 T7 G17 S2000 DR-0,1 *",
    "N210 G01 G41 X+5 Y+5 F500 M3 *",
    "N220 M140 MB40 *",
    "N230 M124 T0.01 *",
    "N240 G84 P01 2 P02 -20 P03 0 P04 500 *",
    "N250 G79 *",
    "N260 G00 G40 Z+100 M30 *",
    "N270 G98 L4 *",
    "N280 G00 X+1 *",
    "N290 G98 L0 *",
    "N300 G98 L9 *",
    "N310 Q3 = SQRT ( SQ Q1 + SQ Q2 ) *",
    "N320 Q3 = SQRT ( SQ 10 + SQ 20 ) *",
    "N330 FUNCTION S-PULSE P-TIME10 SCALE5 *",
    "N340 FUNCTION LIFTOFF TCS X+0 Y+0.5 Z+0.5 *",
    "N350 FUNCTION LIFTOFF ANGLE TCS SPB+20 *",
    "N360 FUNCTION FEED DWELL D-TIME0.5 F-TIME5 *",
    "N370 FUNCTION DWELL REV5.8 *",
    "N99999999 %PART-1 G71 *",
];

#[test]
fn check_program_finds_nothing_in_a_correct_program() {
    assert_eq!(checked(&CLEAN), []);
}

/// The last block repeats the name; some manuals print it without the `%` (640 p. 54 and 55).
#[test]
fn check_program_compares_the_two_names_of_the_program() {
    let with = |last: &'static str| checked(&["%PART-1 G71 *", "N10 M30 *", last]);
    assert_eq!(with("N99999999 %PART-1 G71 *"), []);
    assert_eq!(with("N99999999 PART-1 G71 *"), []);
    assert_eq!(with("N999999 %PART-1 G71 * ; END"), []);
    // A blank behind the `%`, which no manual prints, hides neither name.
    let blank = |last: &'static str| checked(&["% PART-1 G71 *", "N10 M30 *", last]);
    assert_eq!(blank("N99999999 % PART-1 G71 *"), []);
    assert_eq!(blank("N99999999 % PART-2 G71 *").len(), 1);
    for last in ["N99999999 %PART-2 G71 *", "N99999999 PART-2 G71 *"] {
        assert_eq!(
            with(last),
            [(
                "3 programFrame".to_string(),
                format!("{last}: the end names the program PART-2, and its start on line 1 names it PART-1")
            )]
        );
    }
}

#[test]
fn check_program_finds_a_program_without_its_last_block() {
    let found = checked(&["%P G71 *", "N10 G00 X+1 *"]);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].0, "2 programFrame");
    assert!(
        found[0]
            .1
            .contains("the program %P G71 * (line 1) has no end"),
        "{found:?}"
    );
}

/// The words a code needs are looked for in its whole block.
#[test]
fn check_program_finds_a_required_word_on_a_line_that_goes_on() {
    let plane = "N10 PLANE SPATIAL SPA+0 SPB+30 SPC+0";
    let missing = [(
        "2 requiredWords".to_string(),
        "PLANE SPATIAL: the block has to write MOVE, TURN or STAY".to_string(),
    )];
    let last = "N99999999 %P G71 *";
    assert_eq!(checked(&["%P G71 *", &format!("{plane} *"), last]), missing);
    assert_eq!(checked(&["%P G71 *", &format!("{plane} STAY *"), last]), []);
    assert_eq!(
        checked(&["%P G71 *", &format!("{plane} ~"), "STAY *", last]),
        []
    );
}

// -- Tool List -----------------------------------------------------------------

/// `tool line speed description` of every row of the tool list.
fn tools(program: &[&str]) -> Vec<String> {
    let answer = Iso::new().answer("tool_list", "{}", program);
    answer
        .get("rows")
        .items()
        .iter()
        .map(|row| {
            let text = |key: &str| row.get(key).as_str().unwrap_or("").to_string();
            let line = row.get("line").dump();
            format!(
                "{} {line} {} {}",
                text("tool"),
                text("speed"),
                text("description")
            )
            .trim_end()
            .to_string()
        })
        .collect()
}

/// `T` calls a tool only in a block of its own kind: `G99` defines one, `G51` prepares the next,
/// `G62` and `M124` have a tolerance under `T` (640 p. 126-130, 530a p. 481).
#[test]
fn the_tool_list_takes_the_tool_calls_only() {
    assert_eq!(tools(&CLEAN), ["T4 6 3000", "T7 29 2000"]);
    let body = |block: &str| {
        tools(&[
            "%P G71 *",
            block,
            "N20 G01 X+5 F100 M3 *",
            "N99999999 %P G71 *",
        ])
    };
    for no_call in [
        "N10 G99 T4 L+50 R+5 *",
        "N10 G51 T7 *",
        "N10G51T7*",
        "N10 G62 T0,05 *",
        "N10 G62 P01 1 T0,05 *",
        "N10 G01 X+5 F500 M124 T0.01 *",
        "N10 Q5 = Q2 * TAN 30 *",
        "N10 G00 X+1 * ; T5",
    ] {
        assert_eq!(body(no_call), Vec::<String>::new(), "{no_call}");
    }
    assert_eq!(body("N10 T4 G17 S3000 DL+0,2 DR-0,1 *"), ["T4 2 3000"]);
    assert_eq!(body("N10T4G17S3000*"), ["T4 2 3000"]);
    assert_eq!(body("N10 T4.1 G17 S3000 *"), ["T4.1 2 3000"]);
    assert_eq!(
        body("N10 T\"MILL D8\" G17 S3000 * ; FINISH"),
        ["MILL D8 2 3000 FINISH"]
    );
}

/// `SQ5` is the speed in Q5 (a Q parameter stands directly behind any address, 640 p. 271); the
/// square is written with a blank, `SQ 5` (640 p. 302, 304).
#[test]
fn a_speed_in_a_q_parameter_is_no_square() {
    let program = [
        "%P G71 *",
        "N10 Q3 = SQRT ( SQ Q1 + SQ 5 ) *",
        "N20 T4 G17 SQ5 *",
        "N30 G01 X+5 F100 M3 *",
        "N99999999 %P G71 *",
    ];
    assert_eq!(tools(&program), ["T4 3"]);
    let scaled = Iso::new().answer("scale_speed", r#"{"percent": 200}"#, &program);
    assert_eq!(
        scaled.get("text").as_str(),
        Some(program.join("\n").as_str())
    );
    let findings = scaled.get("findings").dump();
    assert!(
        findings.contains(r#""line": 3"#) && findings.contains("SQ5 is not a plain number"),
        "{findings}"
    );
}

/// The names behind the parameters of a cycle describe no tool, in each form of the file.
#[test]
fn the_tool_list_reads_over_a_cycle_definition() {
    let forms: [&[&str]; 3] = [
        &["N20 G200 DRILLING Q200=2 Q206=120 * ;CLEARANCE"],
        &["N20 G200 DRILLING", "Q200=2 ;CLEARANCE", "Q206=120 ;FEED"],
        &[
            "N20 G200 DRILLING ~",
            "Q200=2 ;CLEARANCE ~",
            "Q206=120 ;FEED",
        ],
    ];
    for (at, form) in forms.iter().enumerate() {
        let mut program = vec!["%P G71 *", "N10 T4 G17 S3000 M3 *"];
        program.extend(*form);
        program.extend(["N30 X+10 M99 *", "N99999999 %P G71 *"]);
        // A comment behind the code of the cycle is one near the tool call, as in every dialect.
        let described = if at == 0 { " CLEARANCE" } else { "" };
        assert_eq!(tools(&program), [format!("T4 2 3000{described}")]);
    }
}

// -- Names without quotes ------------------------------------------------------------

/// The form, the block and the name of every entry of the shared list (its page numbers stand
/// there). No name: gEdit does not know the form and has to say that it left the block.
fn name_forms() -> Vec<(String, String, bool)> {
    load("tests/fixtures/heidenhain-iso/name-forms.json")
        .get("forms")
        .items()
        .iter()
        .map(|form| {
            let text = |key: &str| form.get(key).as_str().unwrap_or("").to_string();
            let known = form.get("name").as_str().is_some();
            (text("form"), text("block"), known)
        })
        .collect()
}

/// A program with a tool at 1000 rpm on line 2 and `block` on line 3.
fn around(block: &str) -> [String; 5] {
    [
        "%PLATE G71 *".to_string(),
        "N10 T4 G17 S1000 M3 *".to_string(),
        format!("N20 {block} *"),
        "N30 G01 X+5 F100 *".to_string(),
        "N99999999 %PLATE G71 *".to_string(),
    ]
}

/// The letters `S500` of a file name are no speed: the tool gets half its speed and the block with
/// the name stays as it is. A form gEdit does not know is named in the findings.
#[test]
fn scale_spindle_speeds_leaves_every_name_as_written() {
    let forms = name_forms();
    assert!(forms.len() >= 60);
    for (form, block, known) in forms {
        let program = around(&block);
        let lines: Vec<&str> = program.iter().map(String::as_str).collect();
        let answer = Iso::new().answer("scale_speed", r#"{"percent": 50}"#, &lines);
        let text = answer.get("text").as_str().expect("text").to_string();
        let mut wanted = program.clone();
        wanted[1] = "N10 T4 G17 S500 M3 *".to_string();
        assert_eq!(text, wanted.join("\n"), "{form}");
        let said: Vec<String> = answer
            .get("findings")
            .items()
            .iter()
            .filter(|row| row.get("line").as_int() == Some(3))
            .map(|row| row.get("message").as_str().unwrap_or("").to_string())
            .collect();
        if ["program call", "%:PGM", "CALL PGM"]
            .iter()
            .any(|call| form.starts_with(call))
        {
            // The program with that name is not here, and a tap in it runs at the new speed (5b-01).
            assert_eq!(said.len(), 1, "{form}: {said:?}");
            assert!(
                said[0].contains("S1000 (line 2) was scaled"),
                "{form}: {said:?}"
            );
        } else if known {
            assert_eq!(said, Vec::<String>::new(), "{form}");
        } else {
            assert!(
                said.iter().any(|m| m.contains("left as written")),
                "{form}: {said:?}"
            );
        }
    }
}

/// Neither an error of Check Program nor, for the forms gEdit knows, a second tool.
#[test]
fn a_name_is_no_word_too_many_and_no_tool() {
    for (form, block, known) in name_forms() {
        let program = around(&block);
        let lines: Vec<&str> = program.iter().map(String::as_str).collect();
        assert_eq!(checked(&lines), [], "{form}");
        let all = Iso::new().answer("program_checks", "{}", &lines);
        assert_eq!(all.get("rows").items().len(), 0, "{form}: no stop either");
        if known {
            assert_eq!(tools(&lines), ["T4 2 1000"], "{form}");
        }
    }
}

/// A speed behind an operator, in the definition of a cycle or beside words gEdit does not read
/// is left, and said; the words of a block gEdit reads are scaled.
#[test]
fn a_doubtful_speed_is_left_and_named() {
    let scaled = |block: &str| {
        let program = ["%P G71 *", block, "N99999999 %P G71 *"];
        let answer = Iso::new().answer("scale_speed", r#"{"percent": 50}"#, &program);
        let text = answer.get("text").as_str().expect("text").to_string();
        let said = answer.get("findings").dump();
        (text.lines().nth(1).unwrap_or("").to_string(), said)
    };
    for (block, why) in [
        ("N10 OPEN FILE S500.H *", "does not read every word"),
        ("N10 ABC S500 *", "does not read every word"),
        ("N10 G225 S500 *", "may be part of the name"),
        ("N10 Q1 = 2*S500 *", "stands in a formula"),
    ] {
        let (line, said) = scaled(block);
        assert_eq!(line, block);
        assert!(said.contains(why), "{block}: {said}");
    }
    for (block, wanted) in [
        ("N10 T4 G17 S500 DL+0,1 *", "N10 T4 G17 S250 DL+0,1 *"),
        ("N10T4G17S500M3*", "N10T4G17S250M3*"),
        ("N10 S500 M3 *", "N10 S250 M3 *"),
    ] {
        let (line, said) = scaled(block);
        assert_eq!((line.as_str(), said.as_str()), (wanted, "[]"));
    }
}

/// The words of a formula, a text function and a name count for nothing (640 p. 302, 309–318).
#[test]
fn check_program_counts_no_word_of_a_formula_or_a_text() {
    for block in [
        "Q3=SQ10+SQ20",
        "Q3 = SQ10 + SQ20 + SQ30",
        "Q50 = INSTR( SRC_QS10 SEA_QS13 BEG2 )",
        "Q52 = STRCOMP( SRC_QS12 SEA_QS14 )",
        "Q51 = CFGREAD( KEY_QS11 TAG_QS12 ATR_QS13 IDX3 )",
        "QS11 = TOCHAR( DAT+Q50 DECIMALS4 )",
        "QS1 = \"S1 S2 T1 T2 M0\"",
        "D26 TNC:\\DIR\\T5.TAB",
    ] {
        let program = around(block);
        let lines: Vec<&str> = program.iter().map(String::as_str).collect();
        assert_eq!(checked(&lines), [], "{block}");
        assert_eq!(tools(&lines), ["T4 2 1000"], "{block}");
        let said = Iso::new().answer("scale_speed", r#"{"percent": 50}"#, &lines);
        assert_eq!(said.get("findings").dump(), "[]", "{block}");
    }
    // Two speeds or two tools in a block of words are still a fault.
    let two = checked(&[
        "%P G71 *",
        "N10 T4 T5 G17 S500 S600 *",
        "N99999999 %P G71 *",
    ]);
    assert_eq!(two.len(), 2, "{two:?}");
}

/// The skip mark stands in front of the block number or behind it; the call is one all the same.
#[test]
fn a_tool_call_behind_the_skip_mark_is_in_the_tool_list() {
    for call in [
        "/T5 G17 S500",
        "/ T5 G17 S500",
        "N3/T5 G17 S500",
        "N3 / T5 G17 S500",
        "/N3 T5 G17 S500",
    ] {
        let program = [
            "%P G71 *",
            "N1 T4 G17 S1000 *",
            "N2 G01 X+5 F100 *",
            call,
            "N4 X+10 *",
            "N99999999 %P G71 *",
        ];
        assert_eq!(tools(&program), ["T4 2 1000", "T5 4 500"], "{call}");
    }
}

/// 5d-31: a block that begins with letters gEdit does not know calls no tool and gives the tool in
/// the spindle no speed; `TQ5` is a tool call from a parameter still.
#[test]
fn a_block_that_begins_with_unknown_letters_has_no_word_for_the_tool_list() {
    for block in ["ABC S500", "XY T5 S500"] {
        let program = around(block);
        let lines: Vec<&str> = program.iter().map(String::as_str).collect();
        assert_eq!(tools(&lines), ["T4 2 1000"], "{block}");
        let said = Iso::new().answer("tool_list", "{}", &lines);
        let said = said.get("findings").dump();
        assert!(said.contains("S500 stands in a block"), "{block}: {said}");
    }
    let program = ["%P G71 *", "N10 TQ5 G17 S500 *", "N99999999 %P G71 *"];
    let said = Iso::new().answer("tool_list", "{}", &program);
    let said = said.get("findings").dump();
    assert!(
        said.contains("Tool change with a tool number gEdit cannot read (TQ5)"),
        "{said}"
    );
}

/// `TOOL CALL "NAME"` is printed in turning mode (640 p. 497, 500).
#[test]
fn a_tool_call_in_words_is_in_the_tool_list() {
    let program = [
        "%P G71 *",
        "N10 TOOL CALL \"ROUGH\" *",
        "N20 TOOL CALL 7 *",
        "N99999999 %P G71 *",
    ];
    assert_eq!(tools(&program), ["ROUGH 2", "T7 3"]);
}

/// The stops of Check Program: the codes of the block and nothing inside a string or a name.
#[test]
fn a_stop_in_a_string_or_a_name_is_no_stop() {
    let stops = |block: &str| {
        let program = ["%P G71 *", block, "N99999999 %P G71 *"];
        let answer = Iso::new().answer("program_checks", "{}", &program);
        let rows = answer.get("rows").items().to_vec();
        rows.iter()
            .map(|row| row.get("message").as_str().unwrap_or("").to_string())
            .collect::<Vec<_>>()
    };
    for block in [
        "N10 QS1 = \"M0 T5\" *",
        "N10 D26 TNC:\\D\\M1.TAB *",
        "N10 %M1 *",
    ] {
        assert_eq!(stops(block), Vec::<String>::new(), "{block}");
    }
    assert_eq!(stops("N10 G38 *").len(), 1);
    assert!(stops("N10 G00 X+1 M0 *")[0].starts_with("M0: "));
    assert!(stops("N10G00Z+250M01*")[0].starts_with("M01: "));
    assert!(stops("N10 T\"M1\" G17 M0 *")[0].starts_with("M0: "));
}

/// `G73` cancels the radius compensation (426 p. 245, 530a p. 468).
#[test]
fn a_rotation_ends_the_radius_compensation() {
    let entry = Iso::new();
    let g73 = entry
        .codes
        .items()
        .iter()
        .find(|code| code.get("code").as_str() == Some("G73"))
        .expect("G73")
        .clone();
    assert_eq!(g73.get("sets").get("radiusComp").as_str(), Some("off"));
}

// -- The three fixtures ----------------------------------------------------------

const FIXTURES: [&str; 3] = ["i01-plate.i", "i02-inch.i", "i03-older-cycles.i"];

/// The lines of `tests/fixtures/nc/heidenhain-iso/<name>`, as the app hands them over.
fn fixture(name: &str) -> Vec<String> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/fixtures/nc/heidenhain-iso")
        .join(name);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{name}: {e}"));
    text.lines().map(str::to_string).collect()
}

fn refs(lines: &[String]) -> Vec<&str> {
    lines.iter().map(String::as_str).collect()
}

/// Every command that needs a position refuses each fixture with the one sentence and gives no
/// text and no result back; so does the backplot.
#[test]
fn the_fixtures_are_refused_by_every_command_that_needs_a_position() {
    let refusing: Vec<&str> = commands::COMMANDS
        .iter()
        .filter(|command| command.positions)
        .map(|command| command.name)
        .collect();
    assert_eq!(refusing.len(), 8);
    for name in FIXTURES {
        let lines = fixture(name);
        let program = refs(&lines);
        for command in &refusing {
            let outcome = Iso::new().outcome(command, "{}", &program);
            assert_eq!(
                (outcome.code, outcome.stdout.as_str(), outcome.stderr),
                (1, "", format!("{UNREAD}\n")),
                "{name}: {command}"
            );
        }
        let context = Iso::new().context("{}", lines.len());
        assert_eq!(
            backplot::compute(&context, &lines),
            Err(UNREAD.to_string()),
            "{name}"
        );
    }
}

/// The two `G99` blocks of the first fixture and the one of the third define a tool and call none.
#[test]
fn the_tool_list_of_the_fixtures() {
    let listed = |name| tools(&refs(&fixture(name)));
    assert_eq!(
        listed("i01-plate.i"),
        [
            "T1 12 3200 OUTER CONTOUR IN THREE PASSES",
            "T2 50 2500 HOLES"
        ]
    );
    assert_eq!(
        listed("i02-inch.i"),
        [format!(
            "MILL_0.5 5 2400 {}",
            "WRITTEN FOR GEDIT - SYNTHETIC TEST PROGRAM, NOT FOR A MACHINE"
        )]
    );
    assert_eq!(
        listed("i03-older-cycles.i"),
        ["T3 6 1800", "T4 14 250", "T5 21 2200"]
    );
}

#[test]
fn check_program_finds_nothing_in_the_fixtures() {
    for name in FIXTURES {
        assert_eq!(checked(&refs(&fixture(name))), [], "{name}");
    }
}

/// One fault put into the first fixture gives its own finding and no other.
#[test]
fn check_program_finds_the_fault_put_into_a_fixture() {
    let whole = fixture("i01-plate.i");
    let changed = |change: &dyn Fn(&str) -> Option<String>| -> Vec<(String, String)> {
        let lines: Vec<String> = whole.iter().filter_map(|line| change(line)).collect();
        checked(&refs(&lines))
    };
    // Two M codes too many: the TNC 640 takes four in a block (640 p. 224).
    let codes = changed(&|line| {
        Some(match line {
            "N120 G00 X-20 Y+10 M8 *" => "N120 G00 X-20 Y+10 M8 M91 M126 M140 M94 M120 *".into(),
            other => other.to_string(),
        })
    });
    assert_eq!(codes.len(), 1, "{codes:?}");
    assert_eq!(codes[0].0, "14 blockWords");
    assert!(
        codes[0].1.contains('6') && codes[0].1.contains('4'),
        "{codes:?}"
    );
    // A cycle call in front of every definition.
    let call = changed(&|line| {
        Some(match line {
            "N130 G00 Z+2 *" => "N130 G00 Z+2 M99 *".into(),
            other => other.to_string(),
        })
    });
    assert_eq!(call.len(), 1, "{call:?}");
    assert!(
        call[0].0.starts_with("15 ") && call[0].1.contains("M99"),
        "{call:?}"
    );
}

/// `M2` does not end the file: the subprograms and the last block stand behind it (640 p. 247), and
/// a program without the last block stops the one that calls it (640 p. 253).
#[test]
fn check_program_finds_that_the_last_block_of_a_fixture_is_missing() {
    for (name, start, at) in [
        ("i01-plate.i", "%PLATE_I01 G71 *", 83),
        ("i02-inch.i", "%COVER_I02 G70 *", 19),
        ("i03-older-cycles.i", "%BLOCK_I03 G71 *", 27),
    ] {
        let mut lines = fixture(name);
        assert!(lines.pop().is_some_and(|line| line.starts_with("N999999")));
        assert_eq!(
            checked(&refs(&lines)),
            [(
                format!("{at} programFrame"),
                format!("the file ends here, and the last block of the program {start} (line 1) is missing: the block that repeats its name; the file may be cut short, and a program that calls this one stops with an error")
            )],
            "{name}"
        );
    }
    // A piece of a program that does not hold the first line says nothing about its end.
    assert_eq!(checked(&["N10 G00 Z+100 M2 *", "N20 G98 L1 *"]), []);
}

/// The speed of the tapping cycle of the third fixture stays, those of the drill and the mill go up.
#[test]
fn scale_spindle_speeds_leaves_the_tap_of_a_fixture() {
    let lines = fixture("i03-older-cycles.i");
    let answer = Iso::new().answer("scale_speed", r#"{"percent": 200}"#, &refs(&lines));
    let text = answer.get("text").as_str().expect("text").to_string();
    let changed: Vec<&str> = text
        .lines()
        .zip(&lines)
        .filter(|(new, old)| new != &old.as_str())
        .map(|(new, _)| new)
        .collect();
    assert_eq!(changed, ["N50 T3 G17 S3600 *", "N200 T5 G17 S4400 *"]);
    let findings = answer.get("findings").dump();
    assert!(findings.contains(r#""line": 14"#), "{findings}");
}

/// A tool given by a Q parameter is a tool change, so there is no advice about another profile.
#[test]
fn a_tool_given_by_a_parameter_needs_no_other_profile() {
    let program = ["%P G71 *", "N10 TQ5 G17 S1000 *", "N20 G01 X+1 F100 *"];
    let answer = Iso::new().answer("tool_list", "{}", &program);
    let findings = answer.get("findings");
    assert_eq!(findings.items().len(), 1, "{}", findings.dump());
    assert!(findings.dump().contains("TQ5"), "{}", findings.dump());
}

/// A part or a program called above the cycle call may define the cycle: `M99` calls the one
/// defined last while the program runs, not the one above it in the text (530a p. 303-304).
#[test]
fn a_cycle_call_behind_a_call_is_no_error() {
    let undefined = |body: &[&str]| -> Vec<String> {
        let mut program = vec!["%P G71 *", "N10 T4 G17 S1000 M3 *"];
        program.extend(body);
        program.push("N99999999 %P G71 *");
        let found = checked(&program).into_iter().map(|(at, _)| at);
        found.filter(|at| at.ends_with(" cycleUndefined")).collect()
    };
    let none = [] as [&str; 0];
    let run_it = "N30 G00 X+1 M99 *";
    let part = [
        "N40 M30 *",
        "N50 G98 L1 *",
        "N60 G200 Q200=2 *",
        "N70 G98 L0 *",
    ];
    let label = [&["N20 L1,0 *", run_it][..], &part].concat();
    assert_eq!(undefined(&label), none);
    assert_eq!(undefined(&["N20 %CYCDEF *", run_it]), none);
    // Nothing called above it: an error, as before.
    assert_eq!(undefined(&[run_it]), ["3 cycleUndefined"]);
    assert_eq!(undefined(&["N20 G00 X+0 *", run_it]), ["4 cycleUndefined"]);
    assert_eq!(undefined(&[run_it, "N40 %CYCDEF *"]), ["3 cycleUndefined"]);
}

/// A program called above a cycle call may define a tap, and this run does not read it.
#[test]
fn a_speed_changed_before_a_cycle_of_a_called_program_gets_a_warning() {
    let warned = |body: &[&str]| -> Vec<String> {
        let mut program = vec!["%P G71 *", "N10 T4 G17 S1000 *"];
        program.extend(body);
        program.push("N99999999 %P G71 *");
        let answer = Iso::new().answer("scale_speed", r#"{"percent": 50}"#, &program);
        let findings = answer.get("findings").items().iter();
        findings
            .filter(|f| f.get("message").dump().contains("does not define"))
            .map(|f| f.get("line").dump())
            .collect()
    };
    assert_eq!(warned(&["N20 %TAPDEF *", "N30 G00 X+1 M99 *"]), ["4"]);
    assert_eq!(warned(&["N20 %TAPDEF *", "N30 G79 M3 *"]), ["4"]);
    let none = [] as [&str; 0];
    assert_eq!(warned(&["N20 G00 X+1 M99 *", "N30 %TAPDEF *"]), none);
    assert_eq!(
        warned(&[
            "N20 L1,0 *",
            "N30 X+1 M99 *",
            "N40 G98 L1 *",
            "N50 G200 Q200=2 *"
        ]),
        none
    );
}

/// 5h-06: the overview of the cycles (892905 p.896-901) says which one acts where it is defined and
/// which one runs at a call. A call with nothing but the first kind before it runs no cycle.
#[test]
fn a_call_behind_a_cycle_that_acts_at_its_definition_finds_no_cycle() {
    let drill = "N15 G200 Q200=2 Q201=-20 Q206=150 Q202=5 Q210=0 Q203=+0 Q204=50 *";
    let call = "N30 G00 G40 G90 X+30 Y+20 M99 *";
    for code in [
        "G239", "G600", "G601", "G800", "G801", "G1000", "G1001", "G1002", "G1010", "G1015",
        "G1030", "G1032", "G1033",
    ] {
        let block = format!("N20 {} *", code);
        let alone = [
            "%P G71 *",
            "N10 T1 G17 S500 *",
            "N12 G00 G40 G90 Z+50 M3 *",
            &block,
            call,
            "N99999999 %P G71 *",
        ];
        let found: Vec<String> = checked(&alone).into_iter().map(|(at, _)| at).collect();
        assert_eq!(found, ["5 cycleUndefined"], "{}", code);
        let behind = [
            "%P G71 *",
            "N10 T1 G17 S500 *",
            "N12 G00 G40 G90 Z+50 M3 *",
            drill,
            &block,
            call,
            "N99999999 %P G71 *",
        ];
        assert_eq!(checked(&behind), [], "{}", code);
    }
    // The turning cycles run at the call.
    for code in ["G811", "G830", "G861", "G872", "G880", "G883"] {
        let block = format!("N20 {} *", code);
        let program = [
            "%P G71 *",
            "N10 T1 G17 S500 *",
            "N12 G00 G40 G90 Z+50 M3 *",
            &block,
            call,
            "N99999999 %P G71 *",
        ];
        assert_eq!(checked(&program), [], "{}", code);
    }
}

/// 5h-06: `G830` to `G832` cut a thread, so a speed scaled for them is said on their block. Before,
/// Scale Spindle Speeds passed them without a word.
#[test]
fn a_speed_scaled_for_a_thread_turning_cycle_is_said() {
    for code in ["G830", "G831", "G832"] {
        let block = format!("N20 {} *", code);
        let program = [
            "%P G71 *",
            "N10 T1 G17 S500 *",
            &block,
            "N30 G00 X+30 M99 *",
            "N99999999 %P G71 *",
        ];
        let answer = Iso::new().answer("scale_speed", r#"{"percent": 200}"#, &program);
        let findings = answer.get("findings");
        let said = findings.items().iter().find(|finding| {
            let message = finding.get("message").as_str().unwrap_or("");
            finding.get("line").as_int() == Some(3) && message.contains(code)
        });
        assert!(said.is_some(), "{}: {}", code, findings.dump());
    }
}
