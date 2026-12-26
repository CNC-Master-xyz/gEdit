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
        format!("gEdit does not read the {what} of Fagor CNC 8065/8070, milling programs yet.");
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
        Some("gEdit does not read the positions of Fagor CNC 8065/8070, milling programs yet.")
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
        assert_eq!(findings(&[], &lines), Vec::<String>::new(), "{path:?}");
        read += 1;
    }
    assert_eq!(read, 8);
}

#[test]
fn dollar_words_must_stand_in_pairs() {
    let program = [
        "%A",
        "N10 $IF P1>2",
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
            "7: $GOTO N20: N20 stands on 2 lines (lines 4, 5)",
            "8: $GOTO N99: no block N99 in this program",
            "9: $GOTO [B]: no block [B] in this program",
            "12: #RPT N77: no block N77 in this program",
            "15: #RPT [C]: [C] stands on 2 lines (lines 13, 14)",
            "16: #ABORT N66: no block N66 in this program",
        ]
    );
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
