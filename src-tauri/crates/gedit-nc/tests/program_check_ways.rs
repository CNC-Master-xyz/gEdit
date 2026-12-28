//! Check Program along the ways of a program: a finding that rests on something further up stays
//! only where a run brings it there (`check_ways.rs`).

use std::path::PathBuf;

use gedit_nc::commands;
use gedit_nc::json::Json;

const MILL: &str = "fanuc-gcode";
const LATHE: &str = "fanuc-lathe";
const KLARTEXT: &str = "heidenhain-klartext";
const SINUMERIK: &str = "sinumerik-mill";
const MAZAK: &str = "mazak";
const HAAS: &str = "haas";
const OKUMA_MILL: &str = "okuma-osp-mill";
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

// -- in doubt the finding stays -----------------------------------------------------

/// The words the control has itself run no program, so nothing behind them is unknown.
#[test]
fn a_word_of_the_control_is_no_call() {
    let blank = [
        "%_N_WELLE_MPF",
        r#"WORKPIECE(,,,"CYLINDER",192,0,-120,-90,50)"#,
        "G18 G54 G71 G90 G95",
        "T1 D1",
        "G96 S200 M4",
        "G0 X52 Z0",
        "G1 X-1.6 F0.2",
        "G0 X100 Z100",
        "M5",
        "M30",
    ];
    let clamp = |program: &[&str]| found_in("sinumerik", &["cssClamp"], program, None);
    assert_eq!(clamp(&blank), ["5 cssClamp"]);
    let group = [
        "%_N_TASCHE_MPF",
        r#"T="FRAESER" M6"#,
        r#"GROUP_BEGIN(0,"TASCHE",0,0)"#,
        "S3000",
        "G0 X0 Y0 Z5",
        "G1 Z-5 F200",
        "GROUP_END(0,0)",
        "G0 Z100",
        "S3000 M3",
        "M30",
    ];
    assert_eq!(spindle(SINUMERIK, &group), ["6 toolChangeSpindle"]);
    let behind = |word: &str| {
        let program = [
            "M6 T1",
            "S1000 M3",
            "G1 X1 F100",
            "M5",
            word,
            "G1 X20 F100",
            "M30",
        ];
        spindle(SINUMERIK, &program)
    };
    for word in [
        "SPCON",
        "FGROUP(X,Y)",
        "GETD(X)",
        "PRESETON(X,0)",
        "WHEN $AA_IM[X]>5 DO DELDTG",
        "SETINT(1) PRIO=1 SUB1",
        "G64 ADIS=1",
        "TANGON(C,0)",
        "UPATH",
        "CYCLE9999(1)",
        "MCALL CYCLE81(1,2,3)",
        "MACHINE_A=1",
        "EXTERN SUB1(REAL)",
    ] {
        assert!(behind(word).contains(&"6 spindleOff".to_string()), "{word}");
    }
    for call in [
        "SPINDELEIN",
        "SPINDELEIN P2",
        "SUB1(1,2)",
        "L10",
        "L100 P2",
        r#"CALL "SUB""#,
        "PCALL SUB(1)",
        r#"EXTCALL "A""#,
        "MCALL SUB1",
        // A label in front changes nothing.
        "MARK1: SPINDELEIN",
        "MARK1: L100",
        "N50 MARK1: SUB1(1,2)",
    ] {
        assert_eq!(behind(call), NONE, "{call}");
    }
}

/// A `%` in a text runs no program.
#[test]
fn a_percent_sign_in_a_text_is_no_call() {
    for (text, found) in [
        (r##"#MSG ["LOAD 100%"]"##, vec!["7 spindleOff"]),
        (r##"#WRITE ["X %D",P1]"##, vec!["7 spindleOff"]),
        ("L BOHRUNG", vec![]),
    ] {
        let program = [
            "%TEIL",
            "T1 M6",
            "S1000 M3",
            "G1 X1 F100",
            "M5",
            text,
            "G1 X20 F100",
            "M30",
        ];
        assert_eq!(spindle("fagor-8065", &program), found, "{text}");
    }
}

/// Fagor 8065: a spindle with a name (`M3.S1`) is followed over a call like the plain one.
#[test]
fn a_named_spindle_is_not_known_behind_a_program_of_another_file() {
    let cut = |blocks: &[&'static str]| {
        let mut program = vec!["%TEIL", "S1=1000 M3.S1", "G1 X1 F100"];
        program.extend(blocks);
        program.extend(["G1 X20 F100", "M30"]);
        spindle("fagor-8065", &program)
    };
    assert_eq!(cut(&["M5.S1"]), ["5 spindleOff"]);
    assert_eq!(cut(&["M5.S1", "L BOHRUNG"]), NONE);
    // The other program may have started another spindle, and this stops only one.
    assert_eq!(cut(&["L BOHRUNG", "M5.S1"]), NONE);
    // The other spindle still turns.
    assert_eq!(cut(&["S2=500 M3.S2", "M5.S1"]), NONE);
    assert_eq!(cut(&["S2=500 M3.S2", "M5.S1", "M5.S2"]), ["7 spindleOff"]);
}

/// A check that reports once names the first block a run comes to.
#[test]
fn a_check_that_reports_once_looks_at_the_later_blocks() {
    let clamp = [
        "O1000 (WELLE)",
        "(OP 10 FERTIG, NUR OP 20)",
        "GOTO 200",
        "N100 T0101 (OP 10)",
        "G96 S200 M3",
        "G0 X52. Z2.",
        "G1 Z-50. F0.2",
        "G0 X100. Z100. M5",
        "N200 T0202 (OP 20)",
        "G96 S250 M3",
        "G0 X52. Z2.",
        "G1 X-1. F0.15",
        "G0 X100. Z100. M5",
        "M30",
    ];
    assert_eq!(
        found_in(LATHE, &["cssClamp"], &clamp, None),
        ["10 cssClamp"]
    );
    let answer = report(LATHE, &clamp, None).dump();
    assert!(
        answer.contains("G96: constant surface speed with no"),
        "{answer}"
    );
    let thread = [
        "O1000",
        "G50 S2000",
        "GOTO 200",
        "N100 T0101",
        "G96 S200 M3",
        "G0 X52. Z2.",
        "G76 P010060 Q100 R0.1",
        "G0 X100. Z100.",
        "N200 T0202",
        "G96 S250 M3",
        "G0 X52. Z2.",
        "G0 Z3.",
        "G76 P010060 Q100 R0.1",
        "G0 X100. Z100. M5",
        "M30",
    ];
    let found = found_in(LATHE, &["threadUnderCss"], &thread, None);
    assert_eq!(found, ["13 threadUnderCss"]);
    // The clamp that is written above the later one can be jumped over too.
    let behind = [
        "O1000",
        "GOTO 10",
        "G96 S200 M3",
        "G50 S2000",
        "N10 G96 S200 M3",
        "M30",
    ];
    let found = found_in(LATHE, &["cssClamp"], &behind, None);
    assert_eq!(found, ["5 cssClamp"]);
    let behind = [
        "O1000",
        "G50 S2000",
        "G96 S200 M3",
        "GOTO 10",
        "G92 X20. Z-10. F1.5",
        "G97 S500 M3",
        "N10 G92 X20. Z-10. F1.5",
        "M30",
    ];
    let found = found_in(LATHE, &["threadUnderCss"], &behind, None);
    assert_eq!(found, ["7 threadUnderCss"]);
    // A loop comes back to a block above the finding, and another program of the file may start
    // with no clamp although the one above it has one.
    let behind = [
        "O1000",
        "N10 G92 X20. Z-10. F1.5",
        "G96 S200 M3",
        "GOTO 10",
        "G96 S200 M3",
        "G92 X20. Z-10. F1.5",
        "M30",
    ];
    let found = found_in(LATHE, &["threadUnderCss"], &behind, None);
    assert_eq!(found, ["2 threadUnderCss"]);
    let behind = [
        "O1000",
        "M30",
        "G96 S200 M3",
        "M30",
        "O2000",
        "G50 S2000",
        "M99",
        "O3000",
        "G96 S200 M3",
        "M99",
    ];
    let found = found_in(LATHE, &["cssClamp"], &behind, None);
    assert_eq!(found, ["9 cssClamp"]);
    // Which move leaves the tapping is another one on every way: the finding stays as written.
    let tap = [
        "S500 M3",
        "G331 Z-10 K1",
        "G332 Z5 K1",
        "GOTOF A1",
        "G1 X5 F100",
        "A1: G1 X10",
        "M30",
    ];
    let found = found_in(SINUMERIK, &["speedAfterTapping"], &tap, None);
    assert_eq!(found, ["5 speedAfterTapping"]);
    // Without a tapping move a run comes to, it goes.
    let mut dead = tap;
    dead[0] = "GOTOF A1";
    assert_eq!(
        found_in(SINUMERIK, &["speedAfterTapping"], &dead, None),
        NONE
    );
}

/// Behind an end inside a branch nobody reads, the program goes on.
#[test]
fn a_program_with_a_branch_that_is_not_read_is_judged_as_written() {
    let fagor = [
        "%TEIL",
        "T1 M6",
        "S1000 M3",
        "G1 X1 F100",
        "L BOHRUNG",
        "$IF [P1 EQ 1]",
        "M30",
        "$ENDIF",
        "S1000 M3",
        "G1 X10 F100",
        "M5",
        "G1 X20 F100",
        "M30",
    ];
    assert_eq!(spindle("fagor-8065", &fagor), ["12 spindleOff"]);
    let mut jump = fagor;
    (jump[5], jump[7]) = ("$IF [P1 EQ 1] $GOTO N100", "N100:");
    assert_eq!(spindle("fagor-8065", &jump), ["12 spindleOff"]);

    let then = [
        "O0001",
        "T1 M6",
        "G43 H1",
        "S1000 M3",
        "IF [#1 EQ 1] THEN",
        "#2=5",
        "GOTO 100",
        "ELSE",
        "#2=6",
        "ENDIF",
        "G41 D1",
        "G1 X5. F100.",
        "G31 X10. F10",
        "G40",
        "N100 M30",
    ];
    assert_eq!(conflicts(MILL, &then), ["13 stateConflicts"]);

    let label = [
        "O0001",
        "T1 M6",
        "S1000 M3",
        "WHILE [#1 LT 5] DO1",
        "#1=#1+1",
        "END1",
        "LGOTO[NACH]",
        "M30",
        "LBL[NACH]",
        "M5",
        "G1 X20. F100.",
        "M30",
    ];
    assert_eq!(spindle(MILL, &label), ["11 spindleOff"]);
}

/// Fagor: what a part leaves in force that `LL` or `#CALL` runs is not read, also where another call
/// in the file is.
#[test]
fn a_called_part_of_a_fagor_is_judged_as_written() {
    for call in ["LL BOHREN", "#CALL BOHREN", "#PCALL BOHREN"] {
        let program = [
            "%L BOHREN",
            "G99 G81 Z5 I-10",
            "X10 Y10",
            "#RET",
            "%TEIL",
            "T1 M6",
            "S1000 M3",
            call,
            "T2 M6",
            "S1000 M3",
            "G80",
            "L KONTUR",
            "M30",
        ];
        let found = found_in("fagor-8065", &["toolChangeInCycle"], &program, None);
        assert!(
            found.contains(&"9 toolChangeInCycle".to_string()),
            "{call}: {found:?}"
        );
    }
}

/// `CALL BLOCK` without a program runs a part of this one (840D sl NC programming, SW 4.94,
/// p. 531-532). With the labels in variables nobody knows which.
#[test]
fn a_called_part_with_its_labels_in_variables_is_judged_as_written() {
    let program = |call: &'static str| {
        [
            "DEF STRING[20] STARTLABEL, ENDLABEL",
            "G97 S1000 M3",
            "G1 X1 F100",
            "STARTLABEL=\"LABEL_1\" ENDLABEL=\"LABEL_2\"",
            call,
            "M30",
            "LABEL_1: G0 X5",
            "M5",
            "G1 X20 F100",
            "S1000 M3",
            "LABEL_2: G0 X7",
            "M30",
        ]
    };
    for call in [
        "CALL BLOCK STARTLABEL TO ENDLABEL",
        "CALL BLOCK LABEL_1 TO LABEL_2",
    ] {
        assert_eq!(
            spindle(SINUMERIK, &program(call)),
            ["9 spindleOff"],
            "{call}"
        );
    }
    let behind = |call: &'static str| ["M5", call, "G1 X5 F100", "S1000 M3", "M30"];
    let part = behind("CALL BLOCK STARTLABEL TO ENDLABEL");
    assert_eq!(spindle(SINUMERIK, &part), ["3 spindleOff"]);
    // The part of another program.
    let other = behind("CALL \"KONTUR\" BLOCK LABEL_1 TO LABEL_2");
    assert_eq!(spindle(SINUMERIK, &other), NONE);
}

/// `Q` (Mazak: `H`) starts the called program at a block (30i-B, B-64484EN, p. 332-333).
#[test]
fn a_call_with_half_a_target_is_judged_as_written() {
    let program = |call: &'static str| {
        [
            "O1",
            "S1000 M3",
            "G3 X10. R5. F100.",
            "#1=100",
            call,
            "M30",
            "O2",
            "G0 X1.",
            "M99",
            "N100 M5",
            "G1 X20. F100.",
            "S1000 M3",
            "M99",
        ]
    };
    for (dialect, call) in [
        (MILL, "M98 P2 Q#1"),
        (MILL, "M98 P#1 Q100"),
        (MILL, "M98 P2 Q100"),
        ("mazak", "M98 P2 H#1"),
        ("mazak", "M98 P2 H100"),
    ] {
        assert_eq!(
            spindle(dialect, &program(call)),
            ["11 spindleOff"],
            "{dialect} {call}"
        );
    }
    // No run comes to the block without the `Q`.
    assert_eq!(spindle(MILL, &program("M98 P2")), NONE);
}

/// `WHILE [..] DO1` ... `END1` of an Okuma (OSP-P300, LG32-164-R30, p. 655-660).
#[test]
fn an_okuma_loop_is_judged_as_written() {
    for dialect in ["okuma-osp", "okuma-osp-mill"] {
        let program = [
            "S1000 M3",
            "G1 X10 F0.2",
            "M5",
            "WHILE [V1 LT 5] DO1",
            "GOTO N90",
            "END1",
            "G1 X20 F0.2",
            "N90 M02",
        ];
        assert_eq!(spindle(dialect, &program), ["7 spindleOff"], "{dialect}");
    }
}

/// `L3` and `L3,0` run the part once, `L3,1` twice: only then the `M05` behind the cut of the part
/// comes to that cut again.
#[test]
fn a_part_that_runs_once_is_not_entered_with_what_it_left() {
    let of = |call: &str| {
        let program = [
            "%T G71 *",
            "T1 G17 S1000 *",
            "M03 *",
            "L2,0 *",
            call,
            "M30 *",
            "G98 L2 *",
            "G01 X+9 F100 *",
            "M05 *",
            "%WECHSEL *",
            "G01 X+10 F100 *",
            "G98 L0 *",
            "G98 L3 *",
            "G01 X+13 F100 *",
            "M05 *",
            "G98 L0 *",
            "N99999999 %T G71 *",
        ];
        spindle("heidenhain-iso", &program)
    };
    assert_eq!(of("L3,0 *"), NONE);
    assert_eq!(of("L3 *"), NONE);
    assert_eq!(of("L3,1 *"), ["14 spindleOff"]);
    assert_eq!(of("L3,Q1 *"), ["14 spindleOff"]);
}

/// `RETB` and a target put together in the block lead to a block of the caller nobody reads here.
#[test]
fn a_return_to_a_block_that_is_not_read_keeps_the_finding() {
    for back in [
        "RET(\"ZIEL1\")",
        "RETB(\"ZIEL1\")",
        "RET(\"ZIEL\"<<R1)",
        "RET(\"ZIEL\" << R1)",
    ] {
        let program = [
            "%_N_A_MPF",
            "S1000 M3",
            "SUB1",
            "G0 X3",
            "M30",
            "ZIEL1: M5",
            "G1 X20 F100",
            "M30",
            "%_N_SUB1_SPF",
            "G0 X1",
            back,
        ];
        assert_eq!(spindle(SINUMERIK, &program), ["7 spindleOff"], "{back}");
    }
}

/// A program nothing else comes to runs when it is chosen.
#[test]
fn a_program_that_only_calls_itself_is_a_start_too() {
    let work = [
        "%_N_TEIL_SPF",
        ";$PATH=/_N_WKS_DIR/_N_TEIL_WPD",
        "G91 G1 X5 F100",
        "G90",
        "M17",
        "%_N_TEIL_MPF",
        ";$PATH=/_N_WKS_DIR/_N_TEIL_WPD",
        "T1 M6",
        "S1000 M3",
        "G1 X1 F100",
        "M5",
        "G1 X20 F100",
        "S1000 M3",
        "TEIL",
        "G0 Z100",
        "M30",
    ];
    assert_eq!(spindle(SINUMERIK, &work), ["12 spindleOff"]);
    let itself = [
        "O0001",
        "G0 X0.",
        "M30",
        "O0002",
        "T1 M6",
        "S1000 M3",
        "G1 X1. F100.",
        "M5",
        "G1 X20. F100.",
        "S1000 M3",
        "M98 P2",
        "M30",
    ];
    assert_eq!(spindle(MILL, &itself), ["9 spindleOff"]);
    // Called from a block no run comes to.
    let dead = [
        "O0001",
        "GOTO 100",
        "M98 P2",
        "N100 M30",
        "O0002",
        "T1 M6",
        "S1000 M3",
        "G1 X1. F100.",
        "M5",
        "G1 X20. F100.",
        "S1000 M3",
        "M99",
    ];
    assert_eq!(spindle(MILL, &dead), ["10 spindleOff"]);
}

/// `M98 P#1` may run the next program with the spindle on. That one may be a program of its own too.
#[test]
fn a_program_only_an_unknown_call_can_run_is_a_start_too() {
    let program = |calls: &[&'static str], first_end: &[&'static str], end: &'static str| {
        let mut out = vec!["O0001", "G97 S1000 M3", "G1 X10. F100."];
        out.extend(calls);
        out.extend(first_end);
        let cut = out.len() + 2;
        out.extend(["O0002", "G1 X20. F100.", "S1000 M3", "G1 X30.", end]);
        (out, format!("{cut} spindleOff"))
    };
    for dialect in [MILL, LATHE] {
        for end in ["M30", "M99"] {
            // The first program may have no end: then it leads into the second one.
            for first_end in [vec!["M5", "M30"], vec!["M30"], vec!["M99"], vec![]] {
                for call in ["M98 P#1", "M98 P500"] {
                    let (lines, cut) = program(&[call], &first_end, end);
                    assert_eq!(spindle(dialect, &lines), [cut], "{dialect} {lines:?}");
                }
            }
        }
        // A call that names the program runs it with the spindle on.
        for calls in [
            vec!["M98 P2"],
            vec!["M98 P2", "M98 P#1"],
            vec!["M98 P#1", "S1000 M3", "M98 P2"],
        ] {
            let (lines, _) = program(&calls, &["M30"], "M99");
            assert_eq!(spindle(dialect, &lines), NONE, "{dialect} {lines:?}");
        }
    }
}

/// `G27` under a length offset goes to another place (B-64694EN, p. 145). The finding names the `G43`
/// a run comes from.
#[test]
fn the_place_a_reference_check_goes_to_names_the_offset_of_its_way() {
    let program = [
        "O0001",
        "G43 H1 Z50.",
        "GOTO 10",
        "G43 H2 Z50.",
        "N10 G27 Z0.",
        "G49",
        "M30",
    ];
    let answer = report(MILL, &program, None);
    let rows = answer.get("rows").items().iter();
    let said = rows.filter(|row| row.get("checkId").as_str() == Some("stateConflicts"));
    let said: Vec<&str> = said.filter_map(|row| row.get("message").as_str()).collect();
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].contains("a tool length offset is on (G43, line 2), and the control adds it"),
        "{said:?}"
    );
}

/// Another line that opens the same frame keeps the finding.
#[test]
fn a_frame_from_another_line_keeps_the_finding() {
    let mirror = [
        "O0001",
        "T1 M6",
        "IF [#1 EQ 1] GOTO 10",
        "G51.1 X0",
        "GOTO 20",
        "N10 G51.1 Y0",
        "GOTO 30",
        "N20 G68.2 X0 Y0 Z0 I0 J0 K0",
        "N30 M30",
    ];
    assert_eq!(conflicts(MILL, &mirror), ["8 stateConflicts"]);
    let answer = report(MILL, &mirror, None).dump();
    assert!(
        answer.contains("the frame of G51.1 (line 4) is open"),
        "{answer}"
    );
    let turned = [
        "O0001",
        "T1 M6",
        "G17",
        "G68 X0. Y0. R30.",
        "GOTO 20",
        "G68 X0. Y0. R60.",
        "N20 G43.4 H1",
        "M30",
    ];
    assert_eq!(conflicts(MILL, &turned), ["7 stateConflicts"]);
    // With the only one jumped over there is none.
    let mut none = turned;
    none[3] = "G0 X0. Y0.";
    assert_eq!(conflicts(MILL, &none), NONE);
}

/// More stops than are followed: the finding stays as it was written.
#[test]
fn a_cause_that_is_not_followed_keeps_the_finding() {
    let mut program: Vec<String> = vec!["O0001".to_string()];
    for tool in 1..=600 {
        program.push(format!("T{} M6", tool % 90 + 1));
        program.extend(["S1000 M3", "G1 X1. F100.", "M5"].map(str::to_string));
    }
    let end = ["M5", "GOTO 10", "T95 M6", "N10 G1 X20. F100.", "M30"];
    program.extend(end.map(str::to_string));
    let program: Vec<&str> = program.iter().map(String::as_str).collect();
    assert_eq!(spindle(MILL, &program), ["2405 toolChangeSpindle"]);
}

/// A tool change on a Brother leaves the turning spindle as it is.
#[test]
fn a_tool_change_in_a_called_part_ends_no_stop() {
    let program = [
        "O0001",
        "T1 M6",
        "S1000 M3",
        "G1 X1. F100",
        "M5",
        "M98 H903",
        "G1 X4. F100",
        "S1000 M3",
        "G1 X5.",
        "G0 Z100.",
        "M30",
        "N903",
        "T22 M6",
        "M99",
    ];
    assert_eq!(spindle("brother", &program), ["7 spindleOff"]);
}

/// So does an `M5` in it, behind the end of another program.
#[test]
fn a_stop_in_a_called_part_is_a_cause() {
    let program = [
        "O0001",
        "S1000 M3",
        "G1 X1. F100",
        "T5 M6",
        "M98 P2",
        "G1 X8. F100",
        "M30",
        "O0002",
        "S1000 M3",
        "IF [#1 EQ 1] GOTO 30",
        "M99",
        "N30 M5",
        "M99",
    ];
    assert_eq!(spindle("brother", &program), ["6 spindleOff"]);
    assert_eq!(spindle(MILL, &program), ["6 spindleOff"]);
}

/// The second time a called program starts with what it left the first time.
#[test]
fn a_repeated_call_starts_with_what_it_left() {
    let check = |call: &'static str| {
        let program = [
            "%_N_TEIL_MPF",
            "S1000 M3",
            call,
            "M30",
            "MCALL CYCLE81(5,0,2,-11)",
            "M30",
            "%_N_LOCH_SPF",
            "T14 M6",
            "MCALL CYCLE81(5,0,2,-16)",
            "M17",
        ];
        found_in(SINUMERIK, &["toolChangeInCycle"], &program, None)
    };
    assert_eq!(check("LOCH P3"), ["8 toolChangeInCycle"]);
    assert_eq!(check("LOCH"), NONE);
}

/// What names a program runs none yet, and a label is always one of this program.
#[test]
fn a_klartext_program_runs_where_it_is_called() {
    let stopped = |call: &'static str| {
        let program = [
            "0 BEGIN PGM A MM",
            "1 TOOL CALL 1 Z S1000",
            "2 M3",
            "3 L X+1 F100",
            "4 M5",
            call,
            "6 L X+20 F100",
            "7 M30",
            "8 LBL 1",
            "9 L Z+50 FMAX",
            "10 LBL 0",
            "11 END PGM A MM",
        ];
        spindle(KLARTEXT, &program)
    };
    assert_eq!(stopped(r#"5 SEL PGM "TNC:\WORK\B.H""#), ["7 spindleOff"]);
    assert_eq!(stopped("5 CALL LBL Q5"), ["7 spindleOff"]);
    assert_eq!(stopped("5 CALL SELECTED PGM"), NONE);
    assert_eq!(stopped(r#"5 CALL PGM "TNC:\WORK\B.H""#), NONE);
    // DIN/ISO: `%:PGM:` selects, `%<>%` runs.
    let iso = |call: &'static str| {
        let program = [
            "%A G71 *",
            "N10 T1 G17 S1000 *",
            "N20 M3 *",
            "N30 G01 X+1 F100 *",
            "N40 M5 *",
            call,
            "N60 G01 X+20 F100 *",
            "N70 M30 *",
            "N80 G98 L1 *",
            "N90 G00 Z+50 *",
            "N95 G98 L0 *",
            "N99 %A G71 *",
        ];
        spindle("heidenhain-iso", &program)
    };
    assert_eq!(iso(r#"N50 %:PGM: "TNC:\B.I" *"#), ["7 spindleOff"]);
    assert_eq!(iso("N50 %<>% *"), NONE);
    assert_eq!(iso("N50 L Q5 *"), ["7 spindleOff"]);
}

/// The modal call is in force behind a program of another file, wherever the tool change stands.
#[test]
fn a_modal_call_stays_in_force_behind_a_program_of_another_file() {
    let check = |program: &[&str]| found_in(SINUMERIK, &["toolChangeInCycle"], program, None);
    let below = [
        "%_N_TEIL_MPF",
        "T1 M6",
        "S1000 M3",
        "G1 X1 F100",
        "MCALL CYCLE81(10,0,2,-20)",
        "LOCHBILD",
        "WERKZEUG2",
        "M30",
        "%_N_WERKZEUG2_SPF",
        "T2 M6",
        "M17",
    ];
    assert_eq!(check(&below), ["10 toolChangeInCycle"]);
    let mut here = below;
    here[6] = "T2 M6";
    here[9] = "G0 Z100";
    assert_eq!(check(&here), ["7 toolChangeInCycle"]);
}

/// Findings that go again leave the place to the ones that stay.
#[test]
fn a_finding_that_goes_takes_no_place_in_the_list() {
    let mut program = vec!["O0001", "T1 M6", "S1000 M3", "G1 X1. F100.", "GOTO 10"];
    for _ in 0..10_050 {
        program.extend(["G41 D1", "G31 X10. F10", "G40"]);
    }
    let first = program.len() as i64;
    program.extend(["N10 G41 D1", "G31 X10. F10", "G40", "M30"]);
    let found = conflicts(MILL, &program);
    assert_eq!(found, [format!("{} stateConflicts", first + 2)]);
}

/// A definition the code data does not describe replaces the cycle before it where a run comes to
/// it, and one nobody knows says nothing.
#[test]
fn a_cycle_without_data_replaces_the_one_before_it() {
    let program = |jump: &'static str, definition: &'static str, call: &'static str| {
        [
            "0 BEGIN PGM A MM",
            "1 TOOL CALL 1 Z S1000",
            "2 M3",
            "3 L X+1 F100",
            "4 M5",
            // It starts the spindle itself.
            "5 CYCL DEF 207 RIGID TAPPING NEW ~ Q200=+2 ~ Q201=-20 ~ Q239=+1",
            jump,
            definition,
            "8 LBL 1",
            call,
            "10 M30",
            "11 END PGM A MM",
        ]
    };
    let turning = "7 CYCL DEF 272 OCM ROUGHING ~ Q202=+1";
    for jump in ["6 FN 9: IF +Q1 EQU +0 GOTO LBL 1", "6 L Z+100 FMAX"] {
        let calls = |definition| spindle(KLARTEXT, &program(jump, definition, "9 CYCL CALL"));
        assert_eq!(calls(turning), ["10 spindleOff"], "{jump}");
        assert_eq!(calls("7 CYCL DEF 892 CHECK IMBALANCE"), NONE, "{jump}");
        assert_eq!(calls("7 L Z+99 FMAX"), NONE, "{jump}");
    }
    // With no cycle before it, 272 defines one, and a jump over it does not.
    let undefined = |jump: &'static str, definition: &'static str| {
        let mut program = program(jump, definition, "9 CYCL CALL M3");
        program[5] = "5 L Z+98 FMAX";
        found_in(KLARTEXT, &["cycleUndefined"], &program, None)
    };
    assert_eq!(undefined("6 L Z+100 FMAX", turning), NONE);
    assert_eq!(
        undefined("6 L Z+100 FMAX", "7 L Z+99 FMAX"),
        ["10 cycleUndefined"]
    );
}

// -- two compensations at a time (5c-69) ------------------------------------------

/// `G43` ends only the compensation of `G44`, and nothing else does (Okuma machining centre,
/// MG33-018-R11, p. 117); `G15` is refused under both (p. 60, p. 118).
#[test]
fn g43_of_an_okuma_mill_leaves_g41_on_p117() {
    let program = |body: &[&'static str]| [&["O0150", "G90 G17"], body, &["M02"]].concat();
    let found = |body: &[&'static str]| conflicts(OKUMA_MILL, &program(body));
    let g41 = "G41 D1 G1 X10 F500";
    let g44 = "G44 X10 Y10 Z10 I1 J1 K1 D2";
    assert_eq!(found(&[g41, "G43", "G15 H2"]), ["5 stateConflicts"]);
    let answer = report(OKUMA_MILL, &program(&[g41, "G43", "G15 H2"]), None).dump();
    assert!(
        answer.contains("radius compensation is on (G41, line 3)"),
        "{answer}"
    );
    assert_eq!(found(&[g41, "G43", "G40", "G15 H2"]), NONE);
    assert_eq!(found(&[g44, "G43", "G15 H2"]), NONE);
    // `G40` ends the other one only.
    assert_eq!(found(&[g44, "G40", "G15 H2"]), ["5 stateConflicts"]);
    // Behind the end of a program only a jump comes here: what stood above does not count.
    assert_eq!(found(&[g41, "M02", "N100 G43", "G15 H2"]), NONE);
}

/// Each of the two is followed along the ways by itself.
#[test]
fn a_jump_over_g41_or_g44_is_read_for_each() {
    let program = |first: &'static str, second: &'static str| {
        [
            "O0150", "G90 G17", first, "GOTO N10", second, "N10 G43", "G15 H2", "M02",
        ]
    };
    let g41 = "G41 D1 G1 X10 F500";
    let g44 = "G44 X10 Y10 Z10 I1 J1 K1 D2";
    assert_eq!(
        conflicts(OKUMA_MILL, &program(g41, "G4 F1")),
        ["7 stateConflicts"]
    );
    assert_eq!(conflicts(OKUMA_MILL, &program("G4 F1", g41)), NONE);
    assert_eq!(conflicts(OKUMA_MILL, &program(g44, "G4 F1")), NONE);
    // The jumped-over one gives way to the one that is on.
    let mut both = program(g41, g44);
    both[5] = "N10 G4 F1";
    assert_eq!(conflicts(OKUMA_MILL, &both), ["7 stateConflicts"]);
    let answer = report(OKUMA_MILL, &both, None).dump();
    assert!(
        answer.contains("radius compensation is on (G41, line 3)"),
        "{answer}"
    );
}

// -- a frame that is opened again (5c-73) -----------------------------------------

const PLANE: &str = "G68.2 X0 Y0 Z0 I0 J30. K0";

/// A Mazak takes `G68.2` and `G68.3` only behind `G69` (Mazatrol SmoothG EIA/ISO, H749PB0026E,
/// p. 558 and p. 563, restriction 20: alarm 1806).
#[test]
fn a_mazak_refuses_a_tilted_plane_in_a_tilted_plane_p563() {
    let program = |first: &'static str, second: &'static str, third: &'static str| {
        ["O0001", first, "G0 X1.", second, "G0 X2.", third, "M30"]
    };
    let from_tool = "G68.3 X0 Y0 Z0";
    for (first, third) in [
        (PLANE, PLANE),
        (from_tool, from_tool),
        (PLANE, from_tool),
        (from_tool, PLANE),
        ("G68 X0 Y0 R30.", PLANE),
    ] {
        let twice = program(first, "G0 Y1.", third);
        assert_eq!(
            conflicts(MAZAK, &twice),
            ["6 stateConflicts"],
            "{first} {third}"
        );
        assert_eq!(conflicts(MAZAK, &program(first, "G69", third)), NONE);
    }
    let answer = report(MAZAK, &program(PLANE, "G0 Y1.", PLANE), None).dump();
    assert!(
        answer.contains("G68.2: the control refuses it while the frame of G68.2 (line 2) is open"),
        "{answer}"
    );
    // The first plane stands above the selection.
    let answer = found_in(
        MAZAK,
        &["stateConflicts"],
        &program(PLANE, "G0 Y1.", PLANE),
        Some((5, 7)),
    );
    assert_eq!(answer, ["6 stateConflicts"]);
    // A plane on top of the one in force is `G68.4`, also twice (p. 553).
    let more = "G68.4 X0 Y0 Z0 I0 J30. K0";
    assert_eq!(conflicts(MAZAK, &program(PLANE, more, more)), NONE);
    assert_eq!(
        conflicts(MAZAK, &program("G0 Z1.", more, more)),
        ["4 stateConflicts"]
    );
}

/// The modes a Mazak takes `G68.2` and `G68.3` in are a list: a tool length offset is in it, radius
/// compensation, a cycle and constant surface speed are not (H749PB0026E, p. 558). No other G code
/// may stand in the block (p. 541, note 4).
#[test]
fn a_mazak_takes_a_tilted_plane_under_a_length_offset_p558_p541() {
    for plane in [PLANE, "G68.3 X0 Y0 Z0 R30."] {
        let program = |before: &'static str| ["O0001", before, plane, "G69", "M30"];
        for before in ["G43 H1 Z50.", "G44 H1 Z50.", "G49", "G40", "G80"] {
            assert_eq!(conflicts(MAZAK, &program(before)), NONE, "{before} {plane}");
        }
        for before in ["G41 D1 X1.", "G81 Z-5. R2. F100", "G96 S100"] {
            let found = conflicts(MAZAK, &program(before));
            assert_eq!(found, ["3 stateConflicts"], "{before} {plane}");
        }
        let alone = |block: &str| {
            let program = ["O0001", block, "G69", "M30"];
            found_in(MAZAK, &["aloneInBlock"], &program, None)
        };
        assert_eq!(alone(plane), NONE, "{plane}");
        for block in [format!("{plane} G0"), format!("G90 {plane}")] {
            assert_eq!(alone(&block), ["2 aloneInBlock"], "{block}");
        }
    }
}

/// `P2` and `P3` give one plane in several blocks (H749PB0026E, p. 546 and p. 548).
#[test]
fn the_blocks_of_one_plane_of_a_mazak_are_no_second_plane_p546_p548() {
    let points = [
        "G68.2 P2 Q1 X0 Y0 Z0",
        "G68.2 P2 Q2 X1. Y0 Z0",
        "G68.2 P2 Q3 X0 Y1. Z-1.",
    ];
    let vectors = ["G68.2 P3 Q1 X0 Y0 Z0 I1. J0 K0", "G68.2 P3 Q2 I0 J0 K1."];
    let shifted = [&["G68.2 P2 X5. Y5. Z0 R10."], &points[..]].concat();
    let program = |body: &[&[&'static str]]| [&["O0001"], &body.concat()[..], &["M30"]].concat();
    for plane in [&points[..], &vectors[..], &shifted[..]] {
        assert_eq!(conflicts(MAZAK, &program(&[plane])), NONE, "{plane:?}");
        let twice = program(&[plane, &["G69"], plane]);
        assert_eq!(conflicts(MAZAK, &twice), NONE, "{plane:?}");
        // In a plane that is open, the first block is the one that is refused.
        for open in [PLANE, "G68.3 X0 Y0 Z0", "G68 X0 Y0 R30."] {
            let inside = program(&[&[open, "G0 X1."], plane]);
            assert_eq!(conflicts(MAZAK, &inside), ["4 stateConflicts"], "{plane:?}");
        }
        let again = format!("{} stateConflicts", plane.len() + 3);
        let twice = program(&[plane, &["G0 X1."], plane]);
        assert_eq!(conflicts(MAZAK, &twice), [again], "{plane:?}");
    }
    let mixed = program(&[&points, &["G0 X1."], &vectors]);
    assert_eq!(conflicts(MAZAK, &mixed), ["6 stateConflicts"]);
    // The same angles twice are two planes.
    let angles = program(&[&["G68.2 P1 Q123 X0 Y0 Z0 I30.", "G68.2 P1 Q123 X0 Y0 Z0 I30."]]);
    assert_eq!(conflicts(MAZAK, &angles), ["3 stateConflicts"]);
}

/// A Fanuc takes `G68.2` in a tilted plane when parameter 11221 bit 0 is set (0i-F Plus,
/// B-64694EN, p. 331; B-64700EN, p. 535), and `G68.4` runs only with that bit (p. 333). `G68.3` in
/// `G68.3` is an example of the manual (p. 328 to 330). The program does not show the parameter, so
/// nothing is said. The Haas list has these codes from the Fanuc one, and no Haas page on them is
/// at hand.
#[test]
fn a_second_tilted_plane_on_a_fanuc_is_not_reported_p328_p331() {
    let from_tool = "G68.3 X0 Y0 Z0";
    let more = "G68.4 X0 Y0 Z0 I0 J30. K0";
    for (dialect, turn, off) in [
        (MILL, "G68 X0 Y0 R30.", "G69"),
        (HAAS, "G68 X0 Y0 R30.", "G69"),
        (LATHE, "G68.1 X0 Y0 R30.", "G69.1"),
    ] {
        let found = |first: &'static str, second: &'static str| {
            conflicts(dialect, &["O0001", first, "G0 X1.", second, off, "M30"])
        };
        for (first, second) in [
            (PLANE, PLANE),
            (from_tool, from_tool),
            (from_tool, PLANE),
            (more, PLANE),
        ] {
            assert_eq!(found(first, second), NONE, "{dialect} {first} {second}");
        }
        // Three points (p. 312) or two vectors (p. 315) are one plane.
        let points = [
            "O0001",
            "G68.2 P2 Q1 X0 Y0 Z0",
            "G68.2 P2 Q2 X1. Y0 Z0",
            "G68.2 P2 Q3 X0 Y1. Z-1.",
            off,
            "G68.2 P3 Q1 X0 Y0 Z0 I1. J0 K0",
            "G68.2 P3 Q2 I0 J0 K1.",
            off,
            "M30",
        ];
        assert_eq!(conflicts(dialect, &points), NONE, "{dialect}");
        // Refused with any parameter: a plane in a rotation, and `G68.3` in the plane of another
        // code (p. 364).
        for (first, second) in [
            (turn, PLANE),
            (turn, from_tool),
            (PLANE, from_tool),
            (more, from_tool),
        ] {
            assert_eq!(
                found(first, second),
                ["4 stateConflicts"],
                "{dialect} {first} {second}"
            );
        }
    }
}

/// `COPY` or `G11` behind `COPY` is an alarm; `COPY` and `G11` in `G11` are right (Okuma
/// machining centre, MG33-018-R11, p. 62 and p. 64).
#[test]
fn copy_in_copy_of_an_okuma_mill_is_refused_p64() {
    let copy = "COPY X10 Y10 P30 Q4";
    let end = "COPYE X5 P10";
    let program = |first: &'static str, second: &'static str| {
        [
            "O0150",
            "G90 G17",
            first,
            "G1 X30 F100",
            second,
            "G1 X40",
            end,
            "M02",
        ]
    };
    assert_eq!(
        conflicts(OKUMA_MILL, &program(copy, copy)),
        ["5 stateConflicts"]
    );
    let answer = report(OKUMA_MILL, &program(copy, copy), None).dump();
    assert!(
        answer.contains("COPY: the control refuses it while the frame of COPY (line 3) is open"),
        "{answer}"
    );
    assert_eq!(
        conflicts(OKUMA_MILL, &program(copy, "G11 X1 Y1")),
        ["5 stateConflicts"]
    );
    assert_eq!(conflicts(OKUMA_MILL, &program("G11 X1 Y1", copy)), NONE);
    assert_eq!(
        conflicts(OKUMA_MILL, &program("G11 X1 Y1", "G11 X2 Y2")),
        NONE
    );
    let after = [
        "O0150", "G90 G17", copy, "G1 X30", end, copy, "G1 X30", end, "M02",
    ];
    assert_eq!(conflicts(OKUMA_MILL, &after), NONE);
}

/// What the end of a program leaves of its frames is a matter of the machine.
#[test]
fn a_frame_of_the_program_above_is_not_the_first_of_two() {
    for (start, first) in [("O0002", PLANE), ("G0 X5.", PLANE), (PLANE, "G69")] {
        let program = ["O0001", PLANE, "G0 X1.", "M30", start, first, "G69", "M30"];
        assert_eq!(conflicts(MAZAK, &program), NONE, "{start} {first}");
    }
    let copy = "COPY X10 Y10 P30 Q4";
    let program = [
        "O0150", "G90", copy, "M02", "O0151", copy, "COPYE X5", "M02",
    ];
    assert_eq!(conflicts(OKUMA_MILL, &program), NONE);
    // An end that a skip mark can switch off is none.
    let program = ["O0001", PLANE, "/M30", PLANE, "G69", "M30"];
    assert_eq!(conflicts(MAZAK, &program), ["4 stateConflicts"]);
}

/// The first of two frames is jumped over, or comes from another line.
#[test]
fn a_frame_opened_again_is_followed_along_the_ways() {
    let program = |jump: &'static str| {
        [
            "O0001",
            jump,
            PLANE,
            "G0 X1.",
            "N10 G68.2 X1. Y0 Z0 I0 J60. K0",
            "G69",
            "M30",
        ]
    };
    assert_eq!(conflicts(MAZAK, &program("G4 P1")), ["5 stateConflicts"]);
    // Two sides can be written so, one of them for each value of `#1`.
    assert_eq!(
        conflicts(MAZAK, &program("IF [#1 EQ 1] GOTO 10")),
        NONE
    );
    assert_eq!(conflicts(MAZAK, &program("GOTO 10")), NONE);
    let another = [
        "O0001",
        "G68.3 X0 Y0 Z0",
        "GOTO 10",
        "G69",
        PLANE,
        "N10 G68.2 X1. Y0 Z0 I0 J60. K0",
        "G69",
        "M30",
    ];
    assert_eq!(conflicts(MAZAK, &another), ["6 stateConflicts"]);
    let answer = report(MAZAK, &another, None).dump();
    assert!(
        answer.contains("the frame of G68.3 (line 2) is open"),
        "{answer}"
    );
}

/// How a dialect writes a program whose sides are chosen, repeated and called.
struct Words {
    dialect: &'static str,
    start: &'static str,
    /// Two frames that the control refuses one inside the other, and what ends them.
    planes: [&'static str; 2],
    off: &'static str,
    /// A condition and a jump to `N10`, a jump to `N20` and to `N30`, a loop back to `N5`.
    when: &'static str,
    to_20: &'static str,
    to_30: &'static str,
    again: &'static str,
    call: &'static str,
    back: &'static str,
    end: &'static str,
}

const MAZAK_WORDS: Words = Words {
    dialect: MAZAK,
    start: "O0001",
    planes: [PLANE, "G68.2 X0 Y0 Z0 I0 J60. K0"],
    off: "G69",
    when: "IF[#1EQ1]GOTO10",
    to_20: "GOTO20",
    to_30: "GOTO30",
    again: "IF[#1LT6]GOTO5",
    call: "M98 P0200",
    back: "M99",
    end: "M30",
};

const LATHE_WORDS: Words = Words {
    dialect: "okuma-osp",
    start: "O0150",
    planes: ["G127 B30", "G127 B45"],
    off: "G126",
    when: "IF [V1 EQ 1] N10",
    to_20: "GOTO N20",
    to_30: "GOTO N30",
    again: "IF [V1 LT 6] N5",
    call: "CALL O0200",
    back: "RTS",
    end: "M02",
};

const COPY_WORDS: Words = Words {
    dialect: OKUMA_MILL,
    start: "O0150",
    planes: ["COPY X10 Y10 P30 Q4", "COPY X20 Y20 P30 Q2"],
    off: "COPYE X5",
    when: "IF [VC1 EQ 1] N10",
    again: "IF [VC1 LT 6] N5",
    ..LATHE_WORDS
};

/// The shapes of a right program with several frames, each closed before the next one: `first` and
/// `other` are frames the control refuses one inside the other.
fn closed_on_every_way(w: &Words, first: &str, other: &str) -> Vec<(&'static str, Vec<String>)> {
    let lines = |parts: &[&[&str]]| -> Vec<String> {
        parts.concat().iter().map(|line| line.to_string()).collect()
    };
    let numbered = |number: &str, code: &str| format!("{number} {code}");
    let (n10, n5) = (numbered("N10", other), numbered("N5", w.when));
    // `N10` stands on the second frame: the choice of one of two.
    let choice = [w.when, first, w.to_20, n10.as_str(), "N20 G0 X1"];
    let looped = [n5.as_str(), first, w.to_20, n10.as_str(), "N20 G0 X1"];
    vec![
        (
            "a closed one above, then a choice",
            lines(&[&[w.start, first, "G0 X2", w.off], &choice, &[w.off, w.end]]),
        ),
        (
            "a choice in a loop",
            lines(&[&[w.start, "G0 X2"], &looped, &[w.off, w.again, w.end]]),
        ),
        (
            "a choice in a called program",
            lines(&[
                &[w.start, w.call, "G0 X2", w.call, w.end, "O0200"],
                &choice,
                &[w.off, w.back],
            ]),
        ),
        (
            "the called program closes it",
            lines(&[
                &[w.start, first, w.call, other, w.call, w.end],
                &["O0200", "G0 X1", w.off, w.back],
            ]),
        ),
        (
            "closed behind a jump back",
            lines(&[
                &[w.start, first, w.to_20, &n10, "G0 X1", w.off, w.to_30],
                &[&numbered("N20", w.off)],
                &[w.to_20.replace("20", "10").as_str()],
                &[&numbered("N30", w.end)],
            ]),
        ),
    ]
}

/// A frame that is closed on every way to the next one is not open there, wherever the closing code
/// stands: Mazak `G69` (H749PB0026E, p. 561, 563), Okuma lathe `G126` (LG32-163-R10, p. 210), Okuma
/// machining centre `COPYE` (MG33-018-R11, p. 64).
#[test]
fn a_frame_closed_on_every_way_is_not_the_first_of_two() {
    for words in [MAZAK_WORDS, LATHE_WORDS, COPY_WORDS] {
        let [first, other] = words.planes;
        for (shape, program) in closed_on_every_way(&words, first, other) {
            let program: Vec<&str> = program.iter().map(String::as_str).collect();
            let found = conflicts(words.dialect, &program);
            assert_eq!(found, NONE, "{} {shape}: {program:#?}", words.dialect);
        }
    }
    // A main program that `M99` starts again.
    let program = |off: &'static str| {
        [
            "O0001", "GOTO10", PLANE, "N10 G4 P1", PLANE, off, "M99",
        ]
    };
    assert_eq!(conflicts(MAZAK, &program("G69")), NONE);
    // No frame is the first of two for itself.
    assert_eq!(conflicts(MAZAK, &program("G0 X1.")), NONE);
}

/// The same with two codes: a rotation, then a tilted plane.
#[test]
fn a_rotation_closed_on_every_way_is_not_open_under_a_tilted_plane() {
    let turn = "G68 X0 Y0 R30.";
    for dialect in [MAZAK, MILL, HAAS] {
        let words = Words {
            dialect,
            ..MAZAK_WORDS
        };
        for (first, other) in [(turn, PLANE), (PLANE, turn)] {
            for (shape, program) in closed_on_every_way(&words, first, other) {
                let program: Vec<&str> = program.iter().map(String::as_str).collect();
                let found = conflicts(dialect, &program);
                assert_eq!(found, NONE, "{dialect} {shape}: {program:#?}");
            }
        }
        // Where one is open, the finding names the one that a run brings there.
        for (skip, line) in [("IF[#1EQ1]GOTO10", 4), ("GOTO10", 2)] {
            let program = [
                "O0001",
                turn,
                skip,
                turn,
                "N10 G0 X1.",
                PLANE,
                "G69",
                "M30",
            ];
            let found = conflicts(dialect, &program);
            assert_eq!(found, ["6 stateConflicts"], "{dialect} {skip}");
            let answer = report(dialect, &program, None).dump();
            let named = format!("G68 (line {line})");
            assert!(answer.contains(&named), "{dialect} {answer}");
        }
    }
}

/// `G50.1 X0.` ends the mirror image of `X` alone, and `G7.1 C0` the cylinder of `C`.
#[test]
fn a_frame_with_axes_is_closed_axis_by_axis_on_the_way() {
    let program = |opens: &'static str, first: &'static str, second: &'static str| {
        [
            "O0001",
            opens,
            "M98 P0200",
            PLANE,
            "G69",
            "M30",
            "O0200",
            first,
            "G0 X1.",
            second,
            "M99",
        ]
    };
    let nothing = "G4 P1";
    for dialect in [MAZAK, MILL] {
        for (opens, first, second, left) in [
            ("G51.1 X0.", "G50.1 X0.", nothing, false),
            ("G51.1 X0. Y0.", "G50.1 X0.", "G50.1 Y0.", false),
            ("G51.1 X0. Y0.", "G50.1 X0.", nothing, true),
            ("G51.1 X0. Y0.", "G50.1", nothing, false),
            ("G7.1 C20.", "G7.1 C0", nothing, false),
            ("G7.1 C20.", nothing, nothing, true),
            ("G51 X0 Y0 P2.", "G50", nothing, false),
            ("G12.1", "G13.1", nothing, false),
            ("G12.1", nothing, nothing, true),
        ] {
            let found = conflicts(dialect, &program(opens, first, second));
            let expected = [String::from("4 stateConflicts")];
            let expected = &expected[..usize::from(left)];
            assert_eq!(found, expected, "{dialect} {opens} {first} {second}");
        }
    }
}

/// `code:` names a code of a modal group as well: `G94` ends `G95`, `G54` ends `G54.1` (Mazak).
#[test]
fn a_modal_code_is_ended_by_another_of_its_group_on_the_way() {
    let program = |first: &'static str, second: &'static str, asks: &'static str| {
        [
            "O0001", first, "M98 P0200", asks, "M30", "O0200", second, "G0 X1.", "M99",
        ]
    };
    for (first, second, asks) in [
        ("G95", "G94", "G43.4 H1 Z50."),
        ("G54.1 P1", "G54", "G52 X1."),
    ] {
        let found = conflicts(MAZAK, &program(first, second, asks));
        assert_eq!(found, NONE, "{first} {second}");
        let found = conflicts(MAZAK, &program(first, "G4 P1", asks));
        assert_eq!(found, ["4 stateConflicts"], "{first}");
    }
}

/// Whether a frame is opened twice is only said where every way to the second one leaves the first
/// one open.
#[test]
fn a_frame_opened_twice_is_not_reported_in_doubt() {
    let between = |lines: &[&'static str]| {
        [&["O0001", PLANE, "G0 X1."], lines, &[PLANE, "G69", "M30"]].concat()
    };
    assert_eq!(
        conflicts(MAZAK, &between(&["G0 X2."])),
        ["5 stateConflicts"]
    );
    for lines in [
        // A program of another file.
        &["M98 P9001"][..],
        &["G65 P9001 A1."],
        // The end may run or not.
        &["/G69"],
        &["IF[#1EQ1]GOTO10", "G69", "N10 G4 P1"],
        // A branch that is not read.
        &["IF[#1EQ1]THEN", "G69", "ENDIF"],
    ] {
        assert_eq!(conflicts(MAZAK, &between(lines)), NONE, "{lines:?}");
    }
    // One of two sides, by the switch on the panel or by a variable.
    for sides in [
        &["/G68.2 X0 Y0 Z0 I0 J30. K0", PLANE][..],
        &[
            "IF[#1NE1]GOTO10",
            PLANE,
            "N10 G4 P1",
            "IF[#1NE2]GOTO20",
            PLANE,
            "N20 G53.1",
        ],
    ] {
        let program = [&["O0001"], sides, &["G69", "M30"]].concat();
        assert_eq!(conflicts(MAZAK, &program), NONE, "{sides:?}");
    }
    // A skip mark elsewhere, or a called program that leaves the frame alone, is no doubt.
    for lines in [&["/M8"][..], &["M98 P0200"]] {
        let program = [&between(lines)[..], &["O0200", "G0 X5.", "M99"]].concat();
        assert_eq!(
            conflicts(MAZAK, &program),
            ["5 stateConflicts"],
            "{lines:?}"
        );
    }
}

/// The blocks of `G68.2 P2` and `P3` stand right behind each other, `Q0` or no `Q` begins a set of
/// `P2` and may be left out (H749PB0026E, p. 546 and 548; H740PB6043G, p. 488), and a point behind
/// `P` or `Q` is left out (p. 541, note 3).
#[test]
fn each_set_of_blocks_of_a_mazak_begins_a_plane_p546_p541() {
    let points = [
        "G68.2 P2 Q1 X0 Y0 Z0",
        "G68.2 P2 Q2 X1. Y0 Z0",
        "G68.2 P2 Q3 X0 Y1. Z-1.",
    ];
    let shift = "G68.2 P2 X5. Y5. Z0 R10.";
    let shift_0 = "G68.2 P2 Q0 X5. Y5. Z0 R10.";
    let shifted = [&[shift], &points[..]].concat();
    let shifted_0 = [&[shift_0], &points[..]].concat();
    let program = |body: &[&[&'static str]]| [&["O0001"], &body.concat()[..], &["M30"]].concat();
    for second in [&shifted, &shifted_0] {
        let closed = program(&[&points, &["G69"], second, &["G69"]]);
        assert_eq!(conflicts(MAZAK, &closed), NONE);
        let other = program(&[&points, &["M30", "O0002"], second, &["G69"]]);
        assert_eq!(conflicts(MAZAK, &other), NONE);
        // Without `G69` the first block of the second set is the one that is refused.
        for between in [&["G53.1"][..], &["G0 X1."], &[]] {
            let twice = program(&[&points, between, second]);
            let at = format!("{} stateConflicts", 5 + between.len());
            assert_eq!(conflicts(MAZAK, &twice), [at], "{between:?}");
        }
    }
    let twice = program(&[&points, &points]);
    assert_eq!(conflicts(MAZAK, &twice), ["5 stateConflicts"]);
    // Written with a point, or with values gEdit does not read.
    for set in [
        [
            "G68.2 P2. Q1. X0 Y0 Z0",
            "G68.2 P2. Q2. X1. Y0 Z0",
            "G68.2 P2. Q3. X0 Y1. Z-1.",
        ],
        [
            "G68.2 P2 Q#1 X0 Y0 Z0",
            "G68.2 P2 Q#2 X1. Y0 Z0",
            "G68.2 P2 Q[1+2] X0 Y1. Z-1.",
        ],
        [
            "G68.2 P#10 Q1 X0 Y0 Z0",
            "G68.2 P#10 Q2 X1. Y0 Z0",
            "G68.2 P#10 Q3 X0 Y1. Z-1.",
        ],
        [
            "G68.2 P2 Q[1] X0 Y0 Z0",
            "G68.2 P2 Q[#1+1] X1. Y0 Z0",
            "G68.2 P2 Q[#1+2] X0 Y1. Z-1.",
        ],
    ] {
        assert_eq!(conflicts(MAZAK, &program(&[&set])), NONE, "{set:?}");
        let again = program(&[&set, &["G69"], &set]);
        assert_eq!(conflicts(MAZAK, &again), NONE, "{set:?}");
    }
}

/// `G68.3` may be written under a tool length offset, with an example (Fanuc 0i-F Plus, B-64694EN,
/// p. 326). For `G68.2` the pages differ with the option (p. 331 and 363 against p. 358), so it is
/// still reported, and so is `G68.3` under radius compensation (p. 364).
#[test]
fn a_fanuc_takes_g68_3_under_a_length_offset_p326() {
    let from_tool = "G68.3 X0 Y0 Z0";
    for dialect in [MILL, HAAS] {
        let found = |before: &'static str, plane: &'static str| {
            conflicts(dialect, &["O0001", before, plane, "G69", "M30"])
        };
        let offset = "G43 H1 Z50.";
        assert_eq!(found(offset, from_tool), NONE, "{dialect}");
        assert_eq!(found(offset, PLANE), ["3 stateConflicts"], "{dialect}");
        let turned = found("G41 D1 X1.", from_tool);
        assert_eq!(turned, ["3 stateConflicts"], "{dialect}");
    }
}
