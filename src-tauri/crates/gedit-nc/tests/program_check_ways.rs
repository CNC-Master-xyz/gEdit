//! Check Program along the ways of a program: a finding that rests on something further up stays
//! only where a run brings it there (`check_ways.rs`).

use std::path::PathBuf;

use gedit_nc::commands;
use gedit_nc::json::Json;

const MILL: &str = "fanuc-gcode";
const LATHE: &str = "fanuc-lathe";
const KLARTEXT: &str = "heidenhain-klartext";
const SINUMERIK: &str = "sinumerik-mill";
const NONE: [&str; 0] = [];

fn load(path: &str) -> Json {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let text = std::fs::read_to_string(root.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
    Json::parse(&text).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// `line checkId` of the findings of one of `checks` ([`report`]).
fn found_in(
    dialect: &str,
    checks: &[&str],
    program: &[&str],
    selection: Option<(usize, usize)>,
) -> Vec<String> {
    let answer = report(dialect, program, selection);
    let rows = answer.get("rows").items().iter();
    rows.filter_map(|row| {
        let check = row
            .get("checkId")
            .as_str()
            .filter(|id| checks.contains(id))?;
        Some(format!("{} {check}", row.get("line").as_int()?))
    })
    .collect()
}

/// The report on the lines `from` to `to` of a program. The lines around a selection are handed over
/// as the app does.
fn report(dialect: &str, program: &[&str], selection: Option<(usize, usize)>) -> Json {
    let effective = load(&format!(
        "tests/fixtures/resolved/effective/{dialect}/defaults.json"
    ));
    let codes = effective.get("codes").as_str().expect("a code database");
    let codes = load(&format!("tests/fixtures/resolved/codes/{codes}.json"));
    let list = |lines: &[&str]| Json::Arr(lines.iter().map(|l| Json::from(*l)).collect());
    let (from, to) = selection.unwrap_or((1, program.len()));
    let around = match selection {
        None => r#""scope": "document""#.to_string(),
        Some(_) => format!(
            r#""scope": "selection", "precedingLines": {}, "followingLines": {}"#,
            list(&program[..from - 1]).dump(),
            list(&program[to..]).dump(),
        ),
    };
    let context = format!(
        r#"{{"contract": 2, "params": {{}}, "cursor": {{"line": 1, "column": 1}},
            "document": {{"path": null, "name": "input", "encoding": "utf-8", "hasBom": false,
                          "lineEnding": "lf", "modified": false, "profile": "{dialect}"}},
            "input": {{{around}, "startLine": {from}, "endLine": {to}}},
            "profile": {}, "codes": {}, "machine": {}}}"#,
        effective.get("profile").dump(),
        codes.get("codes").dump(),
        effective.get("machine").dump(),
    );
    let context = Json::parse(&context).expect("a context");
    let lines: Vec<String> = program[from - 1..to]
        .iter()
        .map(|l| l.to_string())
        .collect();
    let outcome = commands::run("program_checks", &context, &lines).expect("a command");
    assert_eq!((outcome.code, outcome.stderr.as_str()), (0, ""));
    Json::parse(&outcome.stdout).expect("a report")
}

const SPINDLE: [&str; 2] = ["spindleOff", "toolChangeSpindle"];

fn spindle(dialect: &str, program: &[&str]) -> Vec<String> {
    found_in(dialect, &SPINDLE, program, None)
}

fn conflicts(dialect: &str, program: &[&str]) -> Vec<String> {
    found_in(dialect, &["stateConflicts"], program, None)
}

// -- findings no run comes to (5c-10) ---------------------------------------------

#[test]
fn a_stop_that_is_jumped_over_stops_nothing() {
    let program = |jump: &'static str, stop: &'static str| {
        [
            "O0001",
            "M3 S500",
            "G1 X1. F100.",
            jump,
            stop,
            "N100 G1 X10.",
            "M30",
        ]
    };
    // No run comes to line 5.
    assert_eq!(spindle(MILL, &program("GOTO 100", "N50 M5")), NONE);
    // With a condition one does, and without a jump every run.
    for jump in ["IF [#1 EQ 1] GOTO 100", "G4 P100", "/GOTO 100"] {
        assert_eq!(
            spindle(MILL, &program(jump, "N50 M5")),
            ["6 spindleOff"],
            "{jump}"
        );
    }
}

#[test]
fn a_cut_no_run_comes_to_gives_no_finding() {
    let program = [
        "O0001",
        "M3 S500",
        "G1 X1. F100.",
        "GOTO 100",
        "N50 M5",
        "G1 X10.",
        "N100 G0 Z100.",
        "M30",
    ];
    assert_eq!(spindle(MILL, &program), NONE);
    // A jump to the stop brings a run there.
    let mut reached = program;
    reached[2] = "IF [#1 EQ 1] GOTO 50";
    assert_eq!(spindle(MILL, &reached), ["6 spindleOff"]);
    // Nobody knows where this one goes.
    reached[2] = "IF [#1 EQ 1] GOTO #2";
    assert_eq!(spindle(MILL, &reached), ["6 spindleOff"]);
}

#[test]
fn the_finding_goes_to_the_first_cut_a_run_comes_to() {
    let program = [
        "O0001",
        "M3 S500",
        "G1 X1. F100.",
        "M5",
        "GOTO 100",
        "G1 X10.",
        "N100 G1 X20.",
        "M30",
    ];
    assert_eq!(spindle(MILL, &program), ["7 spindleOff"]);
}

#[test]
fn another_cause_that_reaches_the_block_keeps_the_finding() {
    let program = [
        "O0001",
        "M3 S500",
        "G1 X1. F100.",
        "M5",
        "GOTO 100",
        "N50 M5",
        "N100 G1 X20.",
        "M30",
    ];
    let messages = |dialect: &str, checks: &[&str], program: &[&str]| {
        let answer = report(dialect, program, None);
        let rows = answer.get("rows").items().iter();
        let rows = rows.filter(|row| checks.contains(&row.get("checkId").as_str().unwrap_or("")));
        rows.map(|row| {
            let message = row.get("message").as_str().unwrap_or("");
            format!("{} {message}", row.get("line").as_int().unwrap_or(0))
        })
        .collect::<Vec<String>>()
    };
    assert_eq!(
        messages(MILL, &SPINDLE, &program),
        ["7 N100 G1 X20.: a cut while the spindle is stopped (M5 on line 4)"]
    );
    // A tool change is another check.
    let mut change = program;
    change[3] = "T2 M6";
    assert_eq!(spindle(MILL, &change), ["7 toolChangeSpindle"]);
    // The spindle runs where the run comes from.
    change[3] = "M3";
    assert_eq!(spindle(MILL, &change), NONE);

    // The start of the program is a cause too, where the program starts the spindle at all.
    let mut first = [
        "O0001",
        "GOTO 100",
        "N50 M5",
        "N100 G1 X20. F100.",
        "M3",
        "M30",
    ];
    assert_eq!(
        messages(MILL, &SPINDLE, &first),
        ["4 N100 G1 X20. F100.: a cut before the program starts a spindle"]
    );
    first[4] = "G0 X0.";
    assert_eq!(spindle(MILL, &first), NONE);

    // The same for a state that a code is refused in.
    let conflict = [
        "O0001",
        "G41 D1 G1 X5. F100.",
        "GOTO 100",
        "N50 G42 D1",
        "N100 G31 Z-5. F50.",
        "M30",
    ];
    assert_eq!(
        messages(MILL, &["stateConflicts"], &conflict),
        ["5 G31: the control refuses it while radius compensation is on (G41, line 2)"]
    );
    // A subprogram is cut into with the spindle its caller stopped.
    let called = [
        "O0001",
        "M3 S500",
        "M5",
        "M98 P100",
        "M30",
        "O0100",
        "G1 X10. F100.",
        "M3",
        "M99",
    ];
    assert_eq!(
        messages(MILL, &SPINDLE, &called),
        ["7 G1 X10. F100.: a cut while the spindle is stopped (M5 on line 3)"]
    );
}

#[test]
fn a_subprogram_runs_with_the_spindle_of_its_caller() {
    let program = |start: &'static str, second: &'static str| {
        [
            "O0001",
            start,
            "M98 P100",
            second,
            "M30",
            "O0100",
            "G1 X10. F100.",
            "M5",
            "M3 S900",
            "M99",
        ]
    };
    // The subprogram starts the spindle again, so its first cut was reported.
    assert_eq!(spindle(MILL, &program("M3 S500", "G0 Z100.")), NONE);
    assert_eq!(
        spindle(MILL, &program("G0 X0.", "G0 Z100.")),
        ["7 spindleOff"]
    );
    // One of the two calls is enough.
    let mut twice = program("G0 X0.", "M3 S500").to_vec();
    twice.insert(4, "M98 P100");
    assert_eq!(spindle(MILL, &twice), ["8 spindleOff"]);
}

#[test]
fn a_state_that_does_not_reach_the_code_is_no_conflict() {
    // Refused with the compensation on (`conflicts`).
    let program = |jump: &'static str| {
        [
            "O0001",
            "G0 X0. Y0.",
            jump,
            "N40 G41 D1 G1 X5. F100.",
            "N100 G31 Z-5. F50.",
            "M30",
        ]
    };
    let before = conflicts(MILL, &program("G4 P1"));
    assert_eq!(before.len(), 1, "{before:?}");
    assert_eq!(conflicts(MILL, &program("IF [#1 EQ 1] GOTO 100")), before);
    assert_eq!(conflicts(MILL, &program("GOTO 100")), NONE);
}

#[test]
fn a_tool_change_behind_a_jumped_over_cycle() {
    let program = |jump: &'static str| {
        [
            "O0001",
            "M3 S500",
            "G0 X0. Y0.",
            jump,
            "G81 X5. Z-5. R2. F100.",
            "N100 T2 M6",
            "M30",
        ]
    };
    let found = |jump| found_in(MILL, &["toolChangeInCycle"], &program(jump), None);
    assert_eq!(found("G4 P1"), ["6 toolChangeInCycle"]);
    assert_eq!(found("GOTO 100"), NONE);
}

#[test]
fn a_loop_and_a_branch_keep_the_finding() {
    let program = [
        "O0001",
        "M3 S500",
        "WHILE [#1 LT 5] DO1",
        "M5",
        "G1 X10. F100.",
        "END1",
        "M30",
    ];
    assert_eq!(spindle(MILL, &program), ["5 spindleOff"]);
    // The stop stands in the other branch.
    let branch = [
        "%_N_PART_MPF",
        "M3 S500",
        "IF R1==1",
        "M5",
        "ELSE",
        "G1 X10 F100",
        "ENDIF",
        "M30",
    ];
    assert_eq!(spindle(SINUMERIK, &branch), NONE);
    let mut behind = branch;
    behind.swap(5, 6);
    behind[4] = "G0 Z100";
    assert_eq!(spindle(SINUMERIK, &behind), ["7 spindleOff"]);
}

#[test]
fn a_program_without_a_jump_is_read_as_it_is_written() {
    // Behind the end nothing runs, but the finding was there before and stays.
    let program = ["O0001", "M3 S500", "M30", "M5", "G1 X10. F100."];
    assert_eq!(spindle(MILL, &program), ["5 spindleOff"]);
}

#[test]
fn a_selection_asks_the_lines_around_it() {
    let program = [
        "O0001",
        "M3 S500",
        "GOTO 200",
        "N50 M5",
        "G1 X10. F100.",
        "M30",
        "N200 G0 X0.",
        "GOTO 50",
    ];
    let of = |program: &[&str]| found_in(MILL, &SPINDLE, program, Some((4, 5)));
    assert_eq!(of(&program), ["5 spindleOff"]);
    let mut away = program;
    away[7] = "M30";
    assert_eq!(of(&away), NONE);
}

// -- a call of a program that is not in the file (5c-68) ----------------------------

#[test]
fn behind_a_program_of_another_file_the_spindle_is_not_known() {
    for call in ["M98 P100", "M198 P100", "G65 P9010 A1.", "M98 P#1"] {
        let program = ["O0001", "M3 S500", "M5", call, "G1 X10. F100.", "M30"];
        assert_eq!(spindle(MILL, &program), NONE, "{call}");
        let change = ["O0001", "T2 M6", call, "G1 X10. F100.", "M30"];
        assert_eq!(spindle(MILL, &change), NONE, "{call}");
        // Where the call is skipped, nobody started the spindle.
        let skipped = format!("/{call}");
        let program = ["O0001", "M3 S500", "M5", &skipped, "G1 X10. F100.", "M30"];
        assert_eq!(spindle(MILL, &program), ["5 spindleOff"], "{call}");
        // The program stops it again behind the call.
        let again = ["O0001", "M3 S500", call, "M5", "G1 X10. F100.", "M30"];
        assert_eq!(spindle(MILL, &again), ["5 spindleOff"], "{call}");
    }
    let klartext = [
        "0 BEGIN PGM T MM",
        "1 TOOL CALL 5 Z S1000",
        "2 CALL PGM START",
        "3 L X+10 F100",
        "4 END PGM T MM",
    ];
    assert_eq!(spindle(KLARTEXT, &klartext), NONE);
    let sinumerik = ["%_N_PART_MPF", "M5", "START_UP", "G1 X10 F100", "M3", "M30"];
    assert_eq!(spindle(SINUMERIK, &sinumerik), NONE);
}

#[test]
fn a_program_in_the_file_says_what_it_does_with_the_spindle() {
    let program = |body: &'static str| {
        [
            "O0001",
            "T2 M6",
            "M98 P100",
            "G1 X10. F100.",
            "M30",
            "O0100",
            body,
            "M99",
        ]
    };
    assert_eq!(spindle(MILL, &program("M3 S500")), NONE);
    assert_eq!(spindle(MILL, &program("G0 Z100.")), ["4 toolChangeSpindle"]);
    // `/` may leave the start out.
    assert_eq!(spindle(MILL, &program("/M3 S500")), ["4 toolChangeSpindle"]);
    let klartext = |body: &'static str| {
        [
            "0 BEGIN PGM T MM",
            "1 TOOL CALL 5 Z S1000",
            "2 CALL LBL 1",
            "3 L X+10 F100",
            "4 M30",
            "5 LBL 1",
            body,
            "7 LBL 0",
            "8 END PGM T MM",
        ]
    };
    assert_eq!(spindle(KLARTEXT, &klartext("6 L Z+10 FMAX M3")), NONE);
    assert_eq!(
        spindle(KLARTEXT, &klartext("6 L Z+10 FMAX")),
        ["4 toolChangeSpindle"]
    );
}

#[test]
fn what_one_call_brings_does_not_come_back_to_another() {
    // Both ways call O100: the one with the stop comes back to line 6, the other to line 8.
    let program = [
        "O0001",
        "M3 S500",
        "IF [#1 EQ 1] GOTO 50",
        "M5",
        "M98 P100",
        "GOTO 90",
        "N50 M98 P100",
        "G1 X10. F100.",
        "N90 M30",
        "O0100",
        "G0 X0.",
        "M99",
    ];
    assert_eq!(spindle(MILL, &program), NONE);
    // A jump from the first way into the second one.
    let mut joined = program;
    joined[5] = "GOTO 50";
    assert_eq!(spindle(MILL, &joined), ["8 spindleOff"]);
}

#[test]
fn a_repeated_part_is_no_program_of_another_file() {
    let program = [
        "0 BEGIN PGM T MM",
        "1 TOOL CALL 5 Z S1000",
        "2 LBL 1",
        "3 L Z+10 FMAX",
        "4 CALL LBL 1 REP 2",
        "5 L X+10 F100",
        "6 END PGM T MM",
    ];
    assert_eq!(spindle(KLARTEXT, &program), ["6 toolChangeSpindle"]);
}

#[test]
fn the_cancelled_offset_and_the_speed_limit_behind_a_call() {
    let cut = |call: &'static str| {
        [
            "O0001",
            "T0101",
            "M3 S500",
            "T0100",
            call,
            "G1 X10. F0.2",
            "M30",
        ]
    };
    let offset = |call| found_in(LATHE, &["offsetCancelCut"], &cut(call), None);
    assert_eq!(offset("G0 X50."), ["6 offsetCancelCut"]);
    assert_eq!(offset("M98 P100"), NONE);

    let speed = |call: &'static str| ["O0001", "T0101", call, "G96 S200 M3", "M30"];
    let limit = |call| found_in(LATHE, &["cssClamp"], &speed(call), None);
    assert_eq!(limit("G0 X50."), ["4 cssClamp"]);
    assert_eq!(limit("M98 P100"), NONE);
}

#[test]
fn the_compensation_stays_as_the_program_wrote_it_behind_a_call() {
    let program = [
        "O0001",
        "G41 D1 G1 X5. F100.",
        "M98 P100",
        "G31 Z-5. F50.",
        "M30",
    ];
    assert_eq!(conflicts(MILL, &program), ["4 stateConflicts"]);
}
