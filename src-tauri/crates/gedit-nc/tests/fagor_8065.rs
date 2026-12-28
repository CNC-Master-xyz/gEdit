//! Fagor CNC 8065/8070, milling (D7.7): the reader and the commands on the built-in profile and the
//! code file of the dialect. `src/lib/core/nc/fagor.test.ts` reads the same golden lines
//! (`tests/fixtures/fagor-8065/reader.json`). Every program is synthetic; the forms and their manual
//! pages are in `docs/planning/syntax/syntax-fagor.md`.

use std::path::PathBuf;

use gedit_nc::json::{Json, Obj};
use gedit_nc::lex::{self, Kind, LineState, Token};
use gedit_nc::script::Outcome;
use gedit_nc::{backplot, commands};

fn load(path: &str) -> Json {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let text = std::fs::read_to_string(root.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
    json(&text)
}

fn json(text: &str) -> Json {
    Json::parse(text).unwrap_or_else(|e| panic!("{text}: {e}"))
}

fn object(members: Vec<(&str, Json)>) -> Json {
    let mut out = Obj::new();
    for (name, value) in members {
        out.insert(name, value);
    }
    Json::Obj(out)
}

fn built_in() -> Json {
    load("src/lib/data/profiles/fagor-8065.json")
}

/// The profile without the member `name` of its `syntax`.
fn without(profile: &Json, name: &str) -> Json {
    let drop = |json: &Json, key: &str, value: Option<Json>| {
        let mut out = Obj::new();
        for (member, old) in json.as_obj().expect("an object").iter() {
            if member != key {
                out.insert(member, old.clone());
            } else if let Some(value) = &value {
                out.insert(member, value.clone());
            }
        }
        Json::Obj(out)
    };
    let syntax = drop(profile.get("syntax"), name, None);
    drop(profile, "syntax", Some(syntax))
}

/// The program `lines` in full, or below the lines `above` as a selection.
fn context(profile: &Json, params: &str, above: &[&str], lines: usize) -> Json {
    let start = above.len() as i64 + 1;
    let mut input = vec![
        ("startLine", Json::Int(start)),
        ("endLine", Json::Int(start + lines as i64 - 1)),
    ];
    if above.is_empty() {
        input.push(("scope", Json::from("document")));
    } else {
        input.push(("scope", Json::from("selection")));
        let above = above.iter().map(|line| Json::from(*line)).collect();
        input.push(("precedingLines", Json::Arr(above)));
        input.push(("followingLines", Json::Arr(Vec::new())));
    }
    object(vec![
        ("contract", Json::Int(2)),
        (
            "document",
            json(
                r#"{"path": null, "name": "part.nc", "profile": "fagor-8065", "encoding": "utf-8",
                    "hasBom": false, "lineEnding": "lf", "modified": false}"#,
            ),
        ),
        ("input", object(input)),
        ("cursor", json(r#"{"line": 1, "column": 1}"#)),
        ("params", json(params)),
        ("profile", profile.clone()),
        (
            "codes",
            load("src/lib/data/codes/fagor-8065.json")
                .get("codes")
                .clone(),
        ),
        ("machine", json("{}")),
    ])
}

fn run(profile: &Json, command: &str, params: &str, above: &[&str], program: &[&str]) -> Outcome {
    let input: Vec<String> = program.iter().map(|line| line.to_string()).collect();
    let context = context(profile, params, above, input.len());
    commands::run(command, &context, &input).expect("a command")
}

fn answer(command: &str, params: &str, above: &[&str], program: &[&str]) -> Json {
    let outcome = run(&built_in(), command, params, above, program);
    assert_eq!((outcome.code, outcome.stderr.as_str()), (0, ""));
    json(&outcome.stdout)
}

// -- the reader --------------------------------------------------------------

/// `kind:text|address|value|index …|mark …`, as the shared file writes a token.
fn written(token: &Token) -> String {
    let mut out = format!("{}:{}", token.kind.as_str(), token.text);
    if token.address.is_some() || token.value_text.is_some() {
        out += &format!(
            "|{}|{}",
            token.address.as_deref().unwrap_or(""),
            token.value_text.as_deref().unwrap_or("")
        );
    }
    if let Some(index) = &token.index {
        out += &format!("|index {index}");
    }
    if let Some(mark) = &token.mark {
        out += &format!("|mark {mark}");
    }
    out
}

#[test]
fn every_line_reads_as_the_golden_typescript_reads_too() {
    let cp = lex::compile_profile(&built_in()).expect("the profile compiles");
    let golden = load("tests/fixtures/fagor-8065/reader.json");
    assert!(golden.get("lines").items().len() > 60);
    let mut state: Option<LineState> = None;
    for row in golden.get("lines").items() {
        let line = row.get("line").as_str().expect("line");
        let inside = state.is_some_and(|state| state.comment);
        let (tokens, next) = lex::tokenize_line(line, &cp, state);
        state = Some(next);
        let got: Vec<String> = tokens
            .iter()
            .filter(|token| token.kind != Kind::Whitespace)
            .map(written)
            .collect();
        let want: Vec<&str> = row
            .get("tokens")
            .items()
            .iter()
            .filter_map(Json::as_str)
            .collect();
        assert_eq!(got, want, "{line}");
        assert_eq!(
            Some(lex::mask_comments_in(line, &cp, inside).as_str()),
            row.get("mask").as_str(),
            "{line}"
        );
        assert_eq!(next.comment, row.get("comment").is_true(), "{line}");
        let block = match lex::block_number_of(line, &cp) {
            Some(block) => {
                let mut found = vec![
                    Json::from(block.text),
                    Json::from(block.start),
                    Json::from(block.end),
                ];
                found.extend(block.mark.map(Json::from));
                Json::Arr(found)
            }
            None => Json::Null,
        };
        assert_eq!(&block, row.get("block"), "{line}");
    }
}

// -- the commands that refuse ------------------------------------------------

const PART: [&str; 9] = [
    "%PLATE",
    "N10 G90 G71 G54",
    "N20 T4 D1 M6",
    "N30 S3000 M3.S1",
    "N40 G0 X0 Y0 Z50",
    "N50 G81 Z2 I-12.5 F200",
    "N60 X30",
    "N70 G80 Z100",
    "N80 M30",
];

/// The whole program is refused before the form is read, with one sentence and no result, and
/// it is the switch `member` of the profile that says so.
fn refuses(command: &str, member: &str, what: &str) {
    let profile = built_in();
    let outcome = run(&profile, command, "{}", &[], &PART);
    let said =
        format!("gEdit does not yet read the {what} of programs for Fagor CNC 8065/8070, milling.");
    assert_eq!(
        (outcome.code, outcome.stdout.as_str()),
        (1, ""),
        "{command}"
    );
    assert_eq!(outcome.stderr, format!("{said}\n"), "{command}");
    let read = run(&without(&profile, member), command, "{}", &[], &PART);
    assert!(!read.stderr.contains(&said), "{command}: {}", read.stderr);
}

#[test]
fn every_command_that_needs_the_positions_refuses() {
    let mut names = Vec::new();
    for command in commands::COMMANDS
        .iter()
        .filter(|command| command.positions)
    {
        refuses(command.name, "positionsUnread", "positions");
        names.push(command.name);
    }
    assert_eq!(
        names,
        [
            "address_arithmetic",
            "expand_cycles",
            "extents",
            "mirror",
            "rotate",
            "scale_feed",
            "time_estimate",
            "translate"
        ]
    );
}

#[test]
fn scale_spindle_speeds_refuses() {
    refuses("scale_speed", "speedsUnread", "spindle speeds");
}

#[test]
fn the_backplot_refuses() {
    let lines: Vec<String> = PART.iter().map(|line| line.to_string()).collect();
    let refusal = backplot::compute(&context(&built_in(), "{}", &[], lines.len()), &lines);
    assert_eq!(
        refusal.err().as_deref(),
        Some("gEdit does not yet read the positions of programs for Fagor CNC 8065/8070, milling.")
    );
}

// -- the tool list -----------------------------------------------------------

/// The rows of the tool list as `tool|description|line|feed|speed`.
fn tools(above: &[&str], program: &[&str]) -> Vec<String> {
    let answer = answer("tool_list", "{}", above, program);
    let text = |row: &Json, name: &str| match row.get(name) {
        Json::Int(number) => number.to_string(),
        value => value.as_str().unwrap_or("").to_string(),
    };
    let rows = answer.get("rows").items().iter();
    rows.map(|row| {
        ["tool", "description", "line", "feed", "speed"]
            .map(|name| text(row, name))
            .join("|")
    })
    .collect()
}

#[test]
fn the_tool_list_reads_t_and_m6_in_one_block_or_two() {
    let program = [
        "%PLATE",
        "N10 T1 D1",
        "N20 M6 (FACE MILL)",
        "N30 S2400 M3.S1 F900",
        "N40 G1 X10",
        "N50 T2 D1 M6 ; DRILL 8",
        "N60 S1800 M3 F210",
        "N70 G1 X20",
        "N80 T3",
        "N90 M30",
    ];
    assert_eq!(
        tools(&[], &program),
        ["T1|FACE MILL|3|900|2400", "T2|DRILL 8|6|210|1800"]
    );
}

#[test]
fn the_tool_list_leaves_a_comment_block_out() {
    let program = [
        "%PLATE",
        "#COMMENT BEGIN",
        "T9 M6 S5 F5",
        "#COMMENT END",
        "T2 M6 (DRILL)",
        "S500 F100 M3",
        "M30",
    ];
    assert_eq!(tools(&[], &program), ["T2|DRILL|5|100|500"]);
    // A selection that begins inside the comment.
    assert_eq!(tools(&program[..2], &program[2..]), ["T2|DRILL|5|100|500"]);
}

#[test]
fn words_handed_to_a_call_are_no_feed_and_no_speed() {
    let program = [
        "T2 M6 (DRILL)",
        "S500 F100 M3",
        "#PCALL SLOT S5 F6",
        "G180 F7 S8",
        "G160 X1 S2",
        "M30",
    ];
    assert_eq!(tools(&[], &program), ["T2|DRILL|1|100|500"]);
}

/// `S` with `M19`, a preset or a reference run is an angle, a position or an order, wherever it
/// stands in the block and with a spindle behind the point.
#[test]
fn an_angle_of_the_spindle_is_no_speed() {
    for line in [
        "M19 S45",
        "M19.POS S45",
        "M19.NEG S45",
        "M19.S1 S45",
        "N5 S45 M19",
        "S45 M19.POS",
        "S45 M19.POS.S1",
        "G74 S1",
        "G72 S2",
        "G112 S2",
        "G130 S50",
        "G132 S50",
        "G174 S180",
    ] {
        let program = ["%A", "T1 D1 M6", "S1000 M3", line, "M30"];
        assert_eq!(tools(&[], &program), ["T1||2||1000"], "{line}");
    }
    // A speed in the block of a call stands in front of it and is one.
    let call = ["%A", "T1 M6", "S1000 M3 #PCALL SLOT S5 T3", "M30"];
    assert_eq!(tools(&[], &call), ["T1||2||1000"]);
}

/// The pages write the value of these functions behind them, and page 184 says that an `S` in front
/// of `G72` is the spindle speed.
#[test]
fn a_speed_in_front_of_a_function_stays_the_speed() {
    for line in [
        "N10 G97 S1500 M3 G72 S2",
        "S1500 M3 G72",
        "S1500 M3 G74 Z1",
        "S1500 M3 G74 S1",
        "S1500 M3 G112 X2",
        "S1500 M3 G130 X50",
        "S1500 M3 G132 X50 S20",
        "S1500 M3 G174 X100",
        "S1500 M3 G92 X0",
        "G92 X0 Y0 S1500 M3",
    ] {
        let program = ["%A", "T1 D1 M6", line, "G1 X10 F100", "M30"];
        assert_eq!(tools(&[], &program), ["T1||2|100|1500"], "{line}");
    }
}

/// `G192`: the `S` of the block is the limit, and the list says that it left one out.
#[test]
fn the_limit_of_the_speed_is_a_limit_and_is_said() {
    for line in ["G192 S3000", "S3000 G192", "G97 S1500 M3 G192 S3000"] {
        let program = ["%A", "T1 D1 M6", line, "S1000 M3", "M30"];
        assert_eq!(tools(&[], &program), ["T1||2||1000"], "{line}");
        let answer = answer("tool_list", "{}", &[], &program);
        let said = answer.get("findings").items().iter();
        let said: Vec<&str> = said.filter_map(|f| f.get("message").as_str()).collect();
        assert!(
            said.iter().any(|m| m.contains("speed limit")),
            "{line}: {said:?}"
        );
    }
    // A limit that stands is a clamp for the constant cutting speed.
    let clamp = |line| {
        let program = ["%A", "T1 D1 M6", line, "G96 S200 M3", "M30"];
        all(&program)
            .iter()
            .any(|m| m.contains("no spindle speed clamp"))
    };
    assert!(clamp("G97"));
    assert!(!clamp("G192 S3000"));
}

/// A `T` behind a call, a pattern of points or a probing cycle is a value of it: the tool that waits
/// in the magazine stays the one the change loads.
#[test]
fn a_t_that_belongs_to_a_code_calls_no_tool() {
    for line in [
        "#PROBE 3 X10 Y10 Z0 B5 K2 F100 T1 D1",
        "#PROBE 3 X10 T[P1]",
        "#PCALL SLOT A1 T3",
        "N5 X10 #MCALL SLOT T3",
        "G160 X100 I25 K5 T3",
        "G180 T=P4",
    ] {
        let program = ["%P", "T1 M6", "T2", line, "M6", "M30"];
        assert_eq!(tools(&[], &program), ["T1||2||", "T2||5||"], "{line}");
        let answer = answer("tool_list", "{}", &[], &program);
        assert!(answer.get("findings").items().is_empty(), "{line}");
    }
    let before = ["%P", "T3 M6 #PCALL SLOT A1 T4", "M30"];
    assert_eq!(tools(&[], &before), ["T3||2||"]);
    let unread = answer("tool_list", "{}", &[], &["%P", "T[P1]", "M6", "M30"]);
    assert_eq!(unread.get("findings").items().len(), 1);
}

/// The time feed is `G93` here, and the `F` of a tap is a feed.
#[test]
fn the_tool_list_names_the_codes_of_this_control() {
    let program = [
        "%A",
        "T1 M6",
        "S100 F100",
        "G1 X1",
        "G93 F5",
        "G94",
        "G63 Z-10 F150 S100",
        "M30",
    ];
    assert_eq!(tools(&[], &program), ["T1||2|100-150|100"]);
    let answer = answer("tool_list", "{}", &[], &program);
    let said: Vec<&str> = answer
        .get("findings")
        .items()
        .iter()
        .filter_map(|row| row.get("message").as_str())
        .collect();
    assert_eq!(
        said,
        ["T1: the feed of 1 block is in G93, not per minute, so it is not in the range."]
    );
}

// -- Check Program -----------------------------------------------------------

/// The findings as `line: message`, without the note that a selection gives.
fn findings(above: &[&str], program: &[&str]) -> Vec<String> {
    let answer = answer("program_checks", "{}", above, program);
    let rows = answer.get("rows").items().iter();
    rows.filter(|row| row.get("severity").as_str() != Some("info"))
        .map(|row| {
            let Json::Int(line) = row.get("line") else {
                panic!("a row without a line");
            };
            format!("{line}: {}", row.get("message").as_str().unwrap_or(""))
        })
        .collect()
}

#[test]
fn the_fixture_programs_have_no_findings() {
    let folder =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../tests/fixtures/nc/fagor-8065");
    let mut read = 0;
    for entry in std::fs::read_dir(&folder).expect("the folder") {
        let path = entry.expect("an entry").path();
        let text = std::fs::read_to_string(&path).expect("a program");
        let lines: Vec<&str> = text.lines().collect();
        // This one calls parts it does not have, for the words in their names.
        let missing = match path.ends_with("f08-words.nc") {
            true => vec![format!("10: {}", no_part("T7_M6"))],
            false => Vec::new(),
        };
        assert_eq!(findings(&[], &lines), missing, "{path:?}");
        read += 1;
    }
    assert_eq!(read, 8);
}

#[test]
fn dollar_words_must_stand_in_pairs() {
    let program = [
        "%A",
        "N10: $IF P1>2",
        "X1",
        "$FOR P1=1,2,1",
        "$ENDIF",
        "$ENDFOR",
        "$ELSE",
        "$CASE 1",
        "$IF P1>2 $GOTO N10",
        "$DO",
        "M30",
    ];
    assert_eq!(
        findings(&[], &program),
        [
            "5: $ENDIF: the $FOR on line 4 is still open inside it",
            "6: $ENDFOR: closes no open $FOR",
            "7: $ELSE: stands in no open $IF",
            "8: $CASE: stands in no open $SWITCH",
            "10: $DO: no $ENDDO follows in the program",
        ]
    );
    // A selection may begin or end inside a pair.
    assert!(findings(&program[..4], &program[4..]).is_empty());
}

#[test]
fn a_comment_over_several_lines_must_be_closed_and_opened() {
    let program = [
        "%A",
        "#COMMENT END",
        "#COMMENT BEGIN",
        "T1 M6 (ABC [",
        "M30",
    ];
    assert_eq!(
        findings(&[], &program),
        [
            "2: #COMMENT END: no comment is open here",
            "3: the comment that starts here is never closed; everything below it is comment",
        ]
    );
    let closed = [
        "%A",
        "#COMMENT BEGIN",
        "(ABC \" [ $ENDIF",
        "#COMMENT END",
        "M30",
    ];
    assert!(findings(&[], &closed).is_empty());
    assert!(findings(&closed[..2], &closed[2..]).is_empty());
}

#[test]
fn a_jump_target_is_a_number_a_marked_number_or_a_name() {
    let program = [
        "%A",
        "N10 X1",
        "N10: X2",
        "N20 X3",
        "N20 X4",
        "$GOTO N10",
        "$GOTO N20",
        "$GOTO N99",
        "$GOTO [B]",
        "$GOTO [A]",
        "[A] X1",
        "#RPT [N10,N77]",
        "[C] X2",
        "[C] X3",
        "#RPT [[A],[C]]",
        "#ABORT N66",
        "$GOTO N[P1]",
        "#MSG [\"$GOTO N55\"]",
        "M30",
    ];
    assert_eq!(
        findings(&[], &program),
        [
            "7: $GOTO N20: N20 on line 4 has no \":\" behind it, and the target of a jump needs it (N20:)",
            "8: $GOTO N99: no block N99 in this program",
            "9: $GOTO [B]: no block [B] in this program",
            "12: #RPT N77: no block N77 in this program",
            "15: #RPT [C]: [C] stands on 2 lines (lines 13, 14); the control stops with an alarm for a number or a label that stands twice",
            "16: #ABORT N66: no block N66 in this program",
        ]
    );
}

/// The `M` of the pocket `G87` is the kind of corner: no end, no stop.
#[test]
fn a_word_of_a_cycle_is_no_program_end() {
    for kind in ["M0", "M1", "M2"] {
        let pocket = format!("N5 G87 Z2 I-20 D4 J50 K30 {kind} Q5 B5");
        let program = [
            "%POCKET",
            "T1 D1 M6",
            "S1000 M3 F100",
            &pocket,
            "X100 Y20",
            "G80",
            "M30",
        ];
        assert_eq!(all(&program), Vec::<String>::new(), "{kind}");
    }
    for call in ["#PCALL SLOT M30", "G180 M2", "#PROBE 1 B5 M2"] {
        assert_eq!(
            all(&["%A", call, "X1", "M30"]),
            Vec::<String>::new(),
            "{call}"
        );
    }
    // An end in front of a call is one.
    assert_eq!(all(&["%A", "M30 G180 A2", "X1"]).len(), 1);
}

/// Every finding, the notes too.
fn all(program: &[&str]) -> Vec<String> {
    let answer = answer("program_checks", "{}", &[], program);
    let rows = answer.get("rows").items().iter();
    rows.map(|row| row.get("message").as_str().unwrap_or("").to_string())
        .collect()
}

#[test]
fn a_calculated_target_is_not_missed() {
    for jump in ["$GOTO NP1", "$GOTO N[P1+1]", "$IF P1==1 $GOTO NP1"] {
        let program = ["%A", "P1=20", jump, "N20: G0 X0", "M30"];
        assert!(findings(&[], &program).is_empty(), "{jump}");
    }
}

/// The manual recommends the targets of `#ABORT` outside the main program.
#[test]
fn a_target_of_abort_may_stand_above_the_main_program() {
    let program = [
        "N500: G0 Z100",
        "[OUT] M30",
        "%MAIN",
        "N1 G1 X1 F100",
        "N2 #ABORT N500",
        "N3 #ABORT [OUT]",
        "N4 M30",
    ];
    let missing = |rows: Vec<String>| rows.iter().any(|row| row.contains("no block"));
    assert!(!missing(findings(&[], &program)));
    // A jump stays in its own program.
    let mut jump = program;
    jump[4] = "N2 $GOTO N500";
    assert!(missing(findings(&[], &jump)));
    let mut plain = program;
    plain[0] = "N500 G0 Z100";
    assert!(missing(findings(&[], &plain)));
}

/// The number with the colon stands above the main program, the same number without one inside it.
#[test]
fn a_target_of_abort_in_two_parts_is_said_as_it_is() {
    let program = [
        "N10: T1 D1",
        "N20 M30",
        "%MAIN",
        "N10 G90",
        "N20 #ABORT N10",
        "N30 X1",
        "N40 M30",
    ];
    assert_eq!(findings(&[], &program), Vec::<String>::new());
    let said = |program: &[&str]| {
        let rows = all(program).into_iter();
        rows.filter(|row| row.contains("#ABORT"))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        said(&program),
        ["#ABORT N10: N10 stands in two parts of the file, as N10: on line 1 and without the \":\" on line 4"]
    );
    // A jump stays in its own program, where the colon is missing.
    let mut jump = program;
    jump[4] = "N20 $GOTO N10";
    assert_eq!(findings(&[], &jump).len(), 1);
    let mut other = program;
    other[3] = "N15 G90";
    assert_eq!(said(&other), Vec::<String>::new());
}

#[test]
fn a_target_without_the_colon_is_said() {
    let program = [
        "%A",
        "N50 G1 X1 F100",
        "N60 X2",
        "$IF P1==1 $GOTO N50",
        "#ABORT N60",
        "M30",
    ];
    assert_eq!(
        findings(&[], &program),
        [
            "4: $GOTO N50: N50 on line 2 has no \":\" behind it, and the target of a jump needs it (N50:)",
            "5: #ABORT N60: N60 on line 3 has no \":\" behind it, and the target of a jump needs it (N60:)",
        ]
    );
    // The manuals disagree about the repeat: a note, no error.
    let repeat = ["%A", "N5 G1 X1 F100", "N7 X2", "#RPT [N5,N7]", "M30"];
    assert!(findings(&[], &repeat).is_empty());
    assert_eq!(all(&repeat).len(), 2);
    let marked = ["%A", "N5: G1 X1 F100", "N7: X2", "#RPT [N5,N7]", "M30"];
    assert!(all(&marked).is_empty());
}

#[test]
fn a_target_that_stands_twice_is_an_alarm() {
    let program = [
        "%A",
        "N50: G1 X1 F100",
        "N50: X2",
        "$IF P1==1 $GOTO N50",
        "M30",
    ];
    assert_eq!(
        findings(&[], &program),
        ["4: $GOTO N50: N50 stands on 2 lines (lines 2, 3); the control stops with an alarm for a number or a label that stands twice"]
    );
}

/// A canned cycle and `G63` start a stopped spindle themselves.
#[test]
fn a_cycle_needs_no_spindle_start() {
    for cycle in [
        "G81 Z2 I-20",
        "G84 Z2 I-20",
        "G87 Z2 I-20 J50 K30",
        "G63 Z-10",
    ] {
        let program = ["%A", "T1 D1 M6", "F100 S500", cycle, "X10", "G80", "M30"];
        assert_eq!(findings(&[], &program), Vec::<String>::new(), "{cycle}");
    }
}

#[test]
fn a_bracket_in_a_text_is_text() {
    let program = [
        "%A",
        "X[P1",
        "#MSG [\"PART 1]\"]",
        "#MSG [\"A \\\"B[\\\" \"]",
        "X1]",
        "M30",
    ];
    assert_eq!(
        findings(&[], &program),
        [
            "2: X[P1: a [ is opened and not closed on its line",
            "5: X1]: a ] with no [ before it",
        ]
    );
}

/// `M3.S1` and a macro may start the spindle; without them the check says that none runs.
#[test]
fn a_named_spindle_is_no_missing_spindle_start() {
    let cut = |start: &str| findings(&[], &["%A", "T1 M6", start, "G1 X10 F100", "M30"]);
    assert_eq!(
        cut("S1000"),
        ["4: G1 X10 F100: the first cut after the tool change on line 2 (T1 M6), and no spindle start between them"]
    );
    for start in ["S1000 M3", "S1=1000 M3.S1", "S1000 M3.POS", "\"SPIN\""] {
        assert!(cut(start).is_empty(), "{start}: {:?}", cut(start));
    }
    let stopped = [
        "%A",
        "S1000 M3",
        "S2=500 M3.S2",
        "M5.S2",
        "G1 X10 F100",
        "M30",
    ];
    assert!(findings(&[], &stopped).is_empty());
}

/// 5d-51: every spindle is counted under its name. A finding comes where the only spindle that can
/// turn is stopped; nothing is said where another one still turns or where the master, a parameter
/// of the machine, decides it.
#[test]
fn a_named_spindle_that_is_stopped_is_a_stopped_spindle() {
    let cut = |lines: &[&str]| {
        let mut program = vec!["%A"];
        program.extend(lines);
        program.extend(["G1 X10 F100", "M30"]);
        findings(&[], &program)
    };
    for (lines, stop) in [
        (&["S1=1000 M3.S1", "M5.S1"][..], "M5.S1 on line 3"),
        // Whichever spindle is the master: `M5` and a tool change are for the one that turns.
        (&["S1=1500 M3.S1", "M5"], "M5 on line 3"),
        (&["S1=1500 M3", "M5"], "M5 on line 3"),
        (
            &["S1000 M3.S", "S1=500 M4.S1", "M5.S1", "M5.S"],
            "M5.S on line 5",
        ),
        (
            &["S1000 M3.S", "S1=500 M4.S1", "M5", "M5.S1", "M5.S"],
            "M5.S on line 6",
        ),
        // `M3` starts the spindle whose S stands in the block, else the master (p. 130).
        (&["S1000 M3", "M5.S"], "M5.S on line 3"),
        (&["S1=1500 M3", "M5.S1"], "M5.S1 on line 3"),
        (&["S1=1500", "M3", "M5.S1"], "M5.S1 on line 4"),
        (&["#MASTER S2", "M3", "M5.S2"], "M5.S2 on line 4"),
        (&["#MASTER S1", "S1000 M3", "M5"], "M5 on line 4"),
        (
            &["#MASTER S1", "S1=900 M3.S1", "S2=900 M3.S2", "M5.S2", "M5"],
            "M5 on line 6",
        ),
        // The last one that stopped a spindle is named.
        (&["S1=1000 M3.S1", "M5.S1", "M5.S2"], "M5.S1 on line 3"),
        (
            &["S1000 M3.POS", "S1=1000 M3.S1", "M5.S1"],
            "M5.S1 on line 4",
        ),
    ] {
        let at = lines.len() + 2;
        let said = format!("{at}: G1 X10 F100: a cut while the spindle is stopped ({stop})");
        assert_eq!(cut(lines), [said], "{lines:?}");
    }
    for running in [
        &["S1=1000 M3.S1"][..],
        &["S1000 M3", "S1=1000 M3.S1", "M5.S1"],
        &["S1000 M3.S", "S1=1000 M3.S1", "M5.S"],
        &["S1000 M3", "M5.S1"],
        &["S1=900 M3.S1", "S2=900 M3.S2", "M5"],
        &["S1=900 M3.S1", "S2=900 M3.S2", "M5", "M5"],
        // The master is S1 or it is not.
        &["S1=900 M3.S1", "S2=900 M3.S2", "M5", "M5.S1"],
        &["M3", "M5.S1"],
        &["#MASTER S2", "S1=900 M3.S1", "M5"],
        &["S1000 M3", "M5", "M3.POS"],
        &["S1=1000 M3.S1", "M5.S1", "M3.POS"],
        &["S1=1000 M3.S1", "M5.S1", "\"START\""],
        &["S1=1000 M3.S1", "\"STOP\"", "M5.S1"],
    ] {
        assert!(cut(running).is_empty(), "{running:?}: {:?}", cut(running));
    }
}

/// 5d-51: a tool change stops the spindle that turns, whatever its name; of two it stops one.
#[test]
fn a_tool_change_stops_a_named_spindle() {
    let program = |lines: &[&str]| {
        let mut program = vec!["%P", "T1 M6"];
        program.extend(lines);
        program.extend(["T2 M6", "G1 X2", "M30"]);
        findings(&[], &program)
    };
    let said = |at: usize| {
        let change = at - 1;
        format!(
            "{at}: G1 X2: the first cut after the tool change on line {change} (T2 M6), and no \
             spindle start between them"
        )
    };
    let one = ["S1=1500 M3.S1", "G1 X1 F100"];
    assert_eq!(program(&one), [said(6)]);
    assert_eq!(program(&["S1500 M3.S", "G1 X1 F100"]), [said(6)]);
    // A stop of a spindle that does not turn is no other stop.
    let mut stop = vec!["%P", "T1 M6", "S1=1500 M3.S1", "G1 X1 F100"];
    stop.extend(["T2 M6", "M5.S2", "G1 X2", "M30"]);
    assert_eq!(findings(&[], &stop).len(), 1);
    assert!(findings(&[], &stop)[0].contains("after the tool change on line 5"));
    // Each tool with the spindle it runs in.
    let two = ["S1=900 M3.S1", "G1 X1 F100", "T3 M6", "S2=900 M3.S2", "X3"];
    assert_eq!(program(&two), [said(9)]);
    // Of two that turn one goes on turning, also behind the next change.
    let both = ["S1=900 M3.S1", "S2=900 M3.S2", "G1 X1 F100"];
    assert_eq!(program(&both), Vec::<String>::new());
    let both = ["S1=900 M3.S1", "S2=900 M3.S2", "G1 X1 F100", "T3 M6", "X3"];
    assert_eq!(program(&both), Vec::<String>::new());
}

/// 5d-51: the next program starts with no spindle in force; behind an end nobody can know.
#[test]
fn the_end_of_a_program_with_two_spindles() {
    let first = ["%A", "S1=900 M3.S1", "S2=900 M3.S2", "G1 X1 F100", "M30"];
    let next = ["%B", "G1 X2 F100", "S1=900 M3.S1", "X3", "M30"];
    assert_eq!(
        findings(&[], &[first, next].concat()),
        ["7: G1 X2 F100: a cut before the program starts a spindle"]
    );
    let behind = [
        "%A",
        "S1=900 M3.S1",
        "S2=900 M3.S2",
        "M5.S1",
        "M30",
        "G1 X1 F100",
        "M30",
    ];
    let said = findings(&[], &behind);
    assert!(said.iter().all(|row| !row.contains("spindle")), "{said:?}");
}

// -- what is not read where it runs (5d-50) ------------------------------------

fn no_part(name: &str) -> String {
    format!(
        "LL {name}: no part %L {name} in this file. LL finds a part of the same file only; the \
         control stops here with an error"
    )
}

/// 8065 programming manual p. 215-221; error 1160 (error manual p. 30).
#[test]
fn a_part_that_is_not_in_the_file_is_an_error() {
    let program = |call: &str| -> Vec<String> {
        let lines = [
            "%L SLOT",
            "G1 X1 F100",
            "M17",
            "%L SUB2",
            "#RET",
            "%MAIN",
            call,
            "M30",
        ];
        findings(&[], &lines)
    };
    for (call, name) in [
        ("LL POCKET", "POCKET"),
        ("N10 LL POCKET", "POCKET"),
        ("/N10 LL MAIN", "MAIN"),
    ] {
        assert_eq!(program(call), [format!("7: {}", no_part(name))], "{call}");
    }
    for call in [
        "LL SLOT",
        "LL slot",
        "LL SUB2.NC",
        // A file may have the name.
        "#CALL POCKET",
        "#PCALL POCKET A1",
        "#MCALL POCKET",
        "L POCKET",
        // A folder, or a name in a parameter.
        "LL C:\\PRG\\POCKET.NC",
        "LL P5",
        "; LL POCKET",
        "#MSG [\"LL POCKET\"]",
    ] {
        assert_eq!(program(call), Vec::<String>::new(), "{call}");
    }
    // Below the main program, and a file without a head: a part of a program.
    let below = ["%MAIN", "LL SLOT", "M30", "%L SLOT", "M17"];
    assert_eq!(findings(&[], &below), Vec::<String>::new());
    assert_eq!(findings(&[], &["LL SLOT", "M30"]), Vec::<String>::new());
    // A selection does not show the parts of the file.
    assert_eq!(findings(&["%MAIN"], &["LL SLOT"]), Vec::<String>::new());
}

/// A stopped spindle, one of the lines in `runs`, and a cut.
fn cut_behind(parts: &[&str], runs: &str) -> Vec<String> {
    let main = [
        "%MAIN",
        "T1 M6",
        "S1000 M3",
        "G1 X1 F100",
        "M5",
        runs,
        "G1 X2 F100",
        "M30",
    ];
    findings(&[], &[parts, &main].concat())
}

#[test]
fn the_state_behind_a_call_a_stored_text_or_the_turret_is_not_known() {
    let stopped = ["7: G1 X2 F100: a cut while the spindle is stopped (M5 on line 5)"];
    assert_eq!(cut_behind(&[], "G0 Z100"), stopped);
    // `S1000 M3` can stand in each of them.
    for runs in [
        "\"START\"",
        "L START.NC",
        "#CALL START",
        "#PCALL START A1",
        "#EXEC [\"START.NC\"]",
        "#ROTATEMZ1 P5",
        "#ROTATEMZ1 +3",
    ] {
        assert_eq!(cut_behind(&[], runs), Vec::<String>::new(), "{runs}");
    }
    // A part of the file is read: one that starts the spindle, and one that only moves.
    let start = ["%L START", "S1000 M3", "M17"];
    assert_eq!(cut_behind(&start, "LL START"), Vec::<String>::new());
    assert_eq!(cut_behind(&start, "#CALL START"), Vec::<String>::new());
    let moves = ["%L UP", "G0 Z100 M9", "M17"];
    let stopped = ["10: G1 X2 F100: a cut while the spindle is stopped (M5 on line 8)"];
    assert_eq!(cut_behind(&moves, "LL UP"), stopped);
    // It may leave a rapid move in force.
    let mut main = vec!["%L UP", "G0 Z100", "M17", "%MAIN", "S1000 M3", "G1 X1 F100"];
    main.extend(["M5", "LL UP", "X2", "M30"]);
    assert_eq!(findings(&[], &main), Vec::<String>::new());
    main[7] = "G4 K1";
    assert_eq!(findings(&[], &main).len(), 1);
    // The next code of the program is known again.
    let known = ["%MAIN", "S1000 M3", "\"X\"", "M5", "G1 X2 F100", "M30"];
    assert_eq!(findings(&[], &known).len(), 1);
}

#[test]
fn an_end_in_a_stored_text_or_a_called_part_is_no_missing_end() {
    let part = |last: &str| {
        let lines = [
            "%L END",
            "M30",
            "%L UP",
            "G0 Z100",
            "M17",
            "%L SLOT",
            "G1 X1 F100",
            last,
            "%MAIN",
            "M30",
        ];
        findings(&[], &lines)
    };
    for last in ["\"END\"", "LL END", "L END.NC", "#CALL END"] {
        assert_eq!(part(last), Vec::<String>::new(), "{last}");
    }
    for last in ["G0 Z100", "LL UP", "#ROTATEMZ1 P5"] {
        let found = part(last);
        assert_eq!(found.len(), 1, "{last}: {found:?}");
        assert!(found[0].contains("has no end code"), "{found:?}");
    }
    // The text of this file is read: it ends nothing.
    let text = ["%L A", "#DEF \"UP\"=\"G0 Z100\"", "\"UP\"", "%MAIN", "M30"];
    assert_eq!(findings(&[], &text).len(), 1);
}

/// The warnings of the tool list as `line: message`.
fn list_says(above: &[&str], program: &[&str]) -> Vec<String> {
    let answer = answer("tool_list", "{}", above, program);
    let rows = answer.get("findings").items().iter();
    rows.map(|row| {
        let Json::Int(line) = row.get("line") else {
            panic!("a row without a line");
        };
        format!("{line}: {}", row.get("message").as_str().unwrap_or(""))
    })
    .collect()
}

#[test]
fn the_tool_list_says_where_it_does_not_follow_the_program() {
    let row = |line: i64, what: &str| {
        format!(
            "{line}: {what}. The list reads each line where it stands and does not follow stored \
             texts, called parts and the turret: a tool can be missing here, and a feed or a speed \
             can stand with another tool."
        )
    };
    let main = |runs: &str| list_says(&[], &["%MAIN", "T1 M6", runs, "S1000 M3", "M30"]);
    for runs in ["\"NEXT\"", "#ROTATEMZ1 P5"] {
        assert_eq!(main(runs), [row(3, &format!("{runs} can change the tool"))]);
    }
    // A file is no part of this program, on this control as on every other one.
    for runs in ["L NEXT.NC", "#CALL NEXT", "LL NEXT", "G0 Z100"] {
        assert_eq!(main(runs), Vec::<String>::new(), "{runs}");
    }
    let program = [
        "%L UP",
        "G0 Z100",
        "M17",
        "%L CHANGE",
        "T2 M6",
        "M17",
        "%MAIN",
        "#DEF \"HOME\"=\"G0 Z200\" \"COOL\"=\"M8\" \"NEXT\"=\"T3 M6\"",
        "T1 M6",
        "\"HOME\"",
        "\"COOL\"",
        "LL UP",
        "LL CHANGE",
        "\"NEXT\"",
        "#ROTATEMZ1 P5",
        "M30",
    ];
    let said = row(13, "LL CHANGE can change the tool, and so can 2 more lines");
    assert_eq!(list_says(&[], &program), [said]);
    // Only the lines of the selection.
    let said = row(14, "\"NEXT\" can change the tool, and so can 1 more line");
    assert_eq!(list_says(&program[..13], &program[13..]), [said]);
}

/// 5h-06: `G160` to `G162` have no word `F` (8070 cycles, p.48-56), `G163` to `G165` have one, the
/// feed along the circle. Neither takes a point to leave out for a tool or a speed.
#[test]
fn a_hole_pattern_gives_the_tool_no_other_speed() {
    for (line, row) in [
        ("G160 A30 X100 K5 S3", "T1||2||1000"),
        ("G161 X100 I25 Y60 J20 S3", "T1||2||1000"),
        ("G162 X100 I25 Y60 J20 S3", "T1||2||1000"),
        ("G163 X30 Y0 K6 C1 F400 S3", "T1||2|400|1000"),
        ("G164 X30 Y0 B120 K4 C2 F400 S3", "T1||2|400|1000"),
        ("G165 X30 Y0 A20 C1 F400", "T1||2|400|1000"),
    ] {
        let program = [
            "%P",
            "T1 M6",
            "G0 X0 Y0 S1000 M3",
            "G81 Z2 I-20",
            line,
            "G80",
            "M30",
        ];
        assert_eq!(tools(&[], &program), [row], "{line}");
    }
}
