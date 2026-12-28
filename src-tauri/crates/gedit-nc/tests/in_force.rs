//! Translate, Mirror, Rotate and Address Arithmetic ask what is in force at a block, not only what
//! the lines of the run say: a code above a selection that gEdit does not know, a rotary axis at an
//! angle nobody knows, and every other way the program comes to the block (a jump, the next pass of
//! a loop, a call, a block that may be skipped).
//!
//! Each program of the first part was changed without a word before. The programs of the last part
//! are plain ones with jumps, loops and calls, and must go on being changed.

use std::path::{Path, PathBuf};

use gedit_nc::commands;
use gedit_nc::json::{Json, Obj};

const MILL: &str = "fanuc-gcode/defaults";
const LATHE: &str = "fanuc-lathe/defaults";
const MAZAK: &str = "mazak/defaults";
const SERIES_T: &str = "mazak-t/defaults";
const KLARTEXT: &str = "heidenhain-klartext/defaults";
const SINUMERIK: &str = "sinumerik-mill/defaults";
const BROTHER: &str = "brother/defaults";
const HAAS: &str = "haas/defaults";

fn load(path: &Path) -> Json {
    let text =
        std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {}", path.display(), e));
    Json::parse(&text).unwrap_or_else(|e| panic!("{}: {}", path.display(), e))
}

fn object(members: Vec<(&str, Json)>) -> Json {
    let mut out = Obj::new();
    for (key, value) in members {
        out.insert(key, value);
    }
    Json::Obj(out)
}

fn words(members: &[(&str, &str)]) -> Json {
    object(
        members
            .iter()
            .map(|(key, value)| (*key, Json::from(*value)))
            .collect(),
    )
}

/// The commands of the tests, by a short name: X plus 1 but for `translate z` and `add z`.
fn command(name: &str) -> (&'static str, Json) {
    let add = |axis: &str| {
        let mut form = words(&[("operation", "add"), ("operand", "1"), ("decimals", "keep")]);
        if let Json::Obj(form) = &mut form {
            form.insert("addresses", Json::Arr(vec![Json::from(axis)]));
        }
        ("address_arithmetic", form)
    };
    match name {
        "translate" => ("translate", words(&[("dx", "1"), ("dy", ""), ("dz", "")])),
        "translate z" => ("translate", words(&[("dx", ""), ("dy", ""), ("dz", "1")])),
        "mirror" => (
            "mirror",
            words(&[
                ("about", "auto"),
                ("px", "0"),
                ("py", "0"),
                ("z0", "0"),
                ("angle", "0"),
            ]),
        ),
        "expand" => ("expand_cycles", words(&[])),
        "mirror 45" => (
            "mirror",
            words(&[
                ("about", "line"),
                ("px", "0"),
                ("py", "0"),
                ("z0", "0"),
                ("angle", "45"),
            ]),
        ),
        "rotate" => (
            "rotate",
            words(&[("cx", "0"), ("cy", "0"), ("angle", "90")]),
        ),
        "add" => add("X"),
        "add z" => add("Z"),
        _ => panic!("no command {name}"),
    }
}

struct Answer {
    /// `line: text` of every line that changed.
    changed: Vec<String>,
    /// `(line, reason, message)`.
    findings: Vec<(i64, String, String)>,
}

fn run(entry: &str, name: &str, program: &[&str], selection: Option<(usize, usize)>) -> Answer {
    let resolved =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../tests/fixtures/resolved");
    let effective = load(&resolved.join(format!("effective/{entry}.json")));
    let codes = effective.get("codes").as_str().expect("codes");
    let codes = load(&resolved.join(format!("codes/{codes}.json")));
    let texts = |lines: &[&str]| Json::Arr(lines.iter().map(|line| Json::from(*line)).collect());
    let (from, to) = selection.unwrap_or((1, program.len()));
    let mut input = vec![
        ("startLine", Json::Int(from as i64)),
        ("endLine", Json::Int(to as i64)),
    ];
    if selection.is_some() {
        input.push(("scope", Json::from("selection")));
        if from > 1 {
            input.push(("precedingLines", texts(&program[..from - 1])));
        }
        input.push(("followingLines", texts(&program[to..])));
    } else {
        input.push(("scope", Json::from("document")));
    }
    let (command, params) = command(name);
    let context = object(vec![
        ("contract", Json::Int(2)),
        ("input", object(input)),
        ("params", params),
        ("profile", effective.get("profile").clone()),
        ("codes", codes.get("codes").clone()),
        ("machine", effective.get("machine").clone()),
    ]);
    let lines: Vec<String> = program[from - 1..to]
        .iter()
        .map(|l| l.to_string())
        .collect();
    let outcome = commands::run(command, &context, &lines).expect("a command");
    assert_eq!(outcome.code, 0, "{name}: {}", outcome.stderr);
    let result = Json::parse(&outcome.stdout).expect("a result");
    let text = result.get("text").as_str().expect("a text");
    let changed = lines.iter().zip(text.split('\n')).enumerate();
    let changed = changed.filter(|(_, (old, new))| old != new);
    let findings = result.get("findings").items().iter().map(|finding| {
        (
            finding.get("line").as_int().expect("a line"),
            finding.get("reason").as_str().unwrap_or("").to_string(),
            finding.get("message").as_str().unwrap_or("").to_string(),
        )
    });
    Answer {
        changed: changed
            .map(|(at, (_, new))| format!("{}: {}", from + at, new))
            .collect(),
        findings: findings.collect(),
    }
}

/// A run that leaves `line` as written for `reason`, with `said` in the finding.
#[track_caller]
fn leaves(
    entry: &str,
    name: &str,
    program: &[&str],
    selection: Option<(usize, usize)>,
    (line, reason, said): (i64, &str, &str),
) {
    let answer = run(entry, name, program, selection);
    let what = format!("{entry} {name} {selection:?}");
    let same = format!("{line}: ");
    assert!(
        !answer.changed.iter().any(|text| text.starts_with(&same)),
        "{what} changed {:?}",
        answer.changed
    );
    if !name.starts_with("add") {
        assert!(answer.changed.is_empty(), "{what}: {:?}", answer.changed);
    }
    assert!(
        answer
            .findings
            .iter()
            .any(|(at, why, message)| *at == line && why == reason && message.contains(said)),
        "{what}: no {reason} on line {line} with {said:?} in {:?}",
        answer.findings
    );
}

/// A run that changes the selection and warns on `line` of a code outside it, `said`.
#[track_caller]
fn warns(
    entry: &str,
    name: &str,
    program: &[&str],
    selection: (usize, usize),
    (line, said): (i64, &str),
) {
    let answer = run(entry, name, program, Some(selection));
    let what = format!("{entry} {name} {selection:?}: {:?}", answer.findings);
    assert!(!answer.changed.is_empty(), "{what}");
    let notes = answer.findings.iter();
    let notes = notes.filter(|(_, why, _)| why == "unknown-code-note");
    let notes: Vec<_> = notes.map(|(at, _, message)| (*at, message)).collect();
    assert_eq!(notes.len(), 1, "{what}");
    assert_eq!(notes[0].0, line, "{what}");
    let said = format!("{said} is a code gEdit does not know");
    assert!(notes[0].1.starts_with(&said), "{what}");
}

/// A run that changes the selection and says nothing of a code gEdit does not know.
#[track_caller]
fn says_nothing(entry: &str, name: &str, program: &[&str], selection: (usize, usize)) {
    let answer = run(entry, name, program, Some(selection));
    let what = format!("{entry} {name} {selection:?}: {:?}", answer.findings);
    assert!(!answer.changed.is_empty(), "{what}");
    let unknown = |(_, why, _): &(i64, String, String)| why.starts_with("unknown-code");
    assert!(!answer.findings.iter().any(unknown), "{what}");
}

/// A run that changes these lines and lists nothing on them.
#[track_caller]
fn changes(
    entry: &str,
    name: &str,
    program: &[&str],
    selection: Option<(usize, usize)>,
    lines: &[&str],
) {
    let answer = run(entry, name, program, selection);
    let what = format!("{entry} {name} {selection:?}: {:?}", answer.findings);
    assert_eq!(answer.changed, lines, "{what}");
}

// -- a code gEdit does not know, above the selection -----------------------------

const UNKNOWN: [&str; 6] = [
    "O1",
    "G0 X60. Z5.",
    "G88.9",
    "G0 X20. Z3.",
    "G1 Z-10. F0.2",
    "M30",
];

#[test]
fn a_code_nobody_knows_above_the_selection_is_named_in_a_warning() {
    for name in ["translate", "mirror", "add"] {
        // The warning stands on the first block that changes.
        warns(LATHE, name, &UNKNOWN, (4, 6), (4, "G88.9 (line 3)"));
        warns(LATHE, name, &UNKNOWN, (4, 4), (4, "G88.9 (line 3)"));
        says_nothing(LATHE, name, &UNKNOWN, (2, 2));
        // Nothing changed, nothing to check.
        let answer = run(LATHE, name, &UNKNOWN, Some((6, 6)));
        assert!(answer.findings.is_empty(), "{:?}", answer.findings);
    }
    // Inside the text of the run it refuses, as before.
    for name in ["translate", "mirror"] {
        for selection in [None, Some((3, 5))] {
            let said = (3, "unknown-code", "G88.9");
            leaves(LATHE, name, &UNKNOWN, selection, said);
        }
    }
    let mill = [
        "O1",
        "G17 G90 G0 X0. Y0. Z5.",
        "G88.9",
        "G0 X20. Y3.",
        "G1 X10. Y4. F200.",
        "M30",
    ];
    for name in ["translate", "mirror", "rotate", "add"] {
        warns(MILL, name, &mill, (4, 5), (4, "G88.9 (line 3)"));
    }
    let program = ["O1", "G0 X60. Z5.", "G88.9", "G0 X20. Z3.", "M30"];
    warns(
        SERIES_T,
        "translate",
        &program,
        (4, 4),
        (4, "G88.9 (line 3)"),
    );
}

#[test]
fn a_code_nobody_knows_counts_where_the_program_comes_from_it_to_the_selection() {
    let commands = ["translate", "mirror", "rotate", "add"];
    // Below the selection, with a jump back.
    let program = [
        "O1",
        "G17 G90 G0 X0. Y0. Z5.",
        "N10 G0 X20. Y3.",
        "G88.9",
        "IF[#1LT3]GOTO10",
        "M30",
    ];
    for name in commands {
        warns(MILL, name, &program, (3, 3), (3, "G88.9 (line 4)"));
    }
    // Above a program end, and in another program of the file.
    for between in ["M30", "M2", "M99"] {
        let program = [
            "O1",
            "G88.9",
            between,
            "O2",
            "G17 G90 G0 X0. Y0. Z5.",
            "G0 X20. Y3.",
            "M30",
        ];
        for name in commands {
            says_nothing(MILL, name, &program, (6, 6));
        }
    }
    // The other program calls this one below the code, or above it.
    let call = |first: &'static str, second: &'static str| {
        [
            "O1",
            "G17 G90 G0 X0. Y0. Z5.",
            first,
            second,
            "M30",
            "O2",
            "G90 G0 X20. Y3.",
            "M99",
        ]
    };
    for name in commands {
        let program = call("G88.9", "M98 P2");
        warns(MILL, name, &program, (7, 7), (7, "G88.9 (line 3)"));
        says_nothing(MILL, name, &call("M98 P2", "G88.9"), (7, 7));
    }
    // A code in a called program holds behind the call, unless that program is not called.
    let call = |number: &'static str| {
        [
            "O1",
            "G17 G90 G0 X0. Y0. Z5.",
            number,
            "G0 X20. Y3.",
            "M30",
            "O2",
            "G88.9",
            "M99",
        ]
    };
    for name in commands {
        warns(MILL, name, &call("M98 P2"), (4, 4), (4, "G88.9 (line 7)"));
        says_nothing(MILL, name, &call("M1"), (4, 4));
    }
}

#[test]
fn a_code_with_a_variable_number_is_not_known() {
    let program = ["O1", "G17 G90 G0 X0. Y0. Z5.", "G#10", "G0 X20. Y1.", "M30"];
    for name in ["translate", "mirror", "rotate"] {
        leaves(MILL, name, &program, None, (3, "unknown-code", "G#10"));
        warns(MILL, name, &program, (4, 4), (4, "G#10 (line 3)"));
    }
}

#[test]
fn an_m_code_nobody_described_is_no_matter_of_the_position_commands() {
    // On Brother `M6` counts as a move, which made every unknown `M` one of these codes.
    let program = ["O1", "G17 G90 G0 X0. Y0. Z5.", "M888", "G0 X20. Y3.", "M30"];
    for entry in [MILL, BROTHER, MAZAK] {
        for name in ["translate", "mirror", "rotate", "add"] {
            says_nothing(entry, name, &program, (4, 4));
            let answer = run(entry, name, &program, None);
            assert!(!answer.changed.is_empty(), "{entry} {name}");
        }
    }
}

// -- a rotary axis at an angle nobody knows ---------------------------------------

#[test]
fn a_rotary_axis_with_a_variable_refuses_like_a_turned_one() {
    for entry in [MILL, MAZAK, SERIES_T] {
        // A turning program is absolute without a word.
        let start = if entry == SERIES_T { "G99" } else { "G90" };
        for angle in ["B#1", "B[#1*30.]", "B30."] {
            let turn = format!("G0 {angle}");
            let program = [start, "G0 X60. Z5.", &turn, "G0 X20. Z3.", "M30"];
            for selection in [None, Some((4, 4))] {
                leaves(
                    entry,
                    "translate",
                    &program,
                    selection,
                    (4, "rotary-turned", ""),
                );
                leaves(
                    entry,
                    "add",
                    &program,
                    selection,
                    (4, "rotary-without-tcp", ""),
                );
            }
        }
        // Turned back, it is known again.
        let program = [
            start,
            "G0 X60. Z5. B0.",
            "G0 B#1",
            "G0 B0.",
            "G0 X20. Z3.",
            "M30",
        ];
        changes(
            entry,
            "translate",
            &program,
            Some((5, 5)),
            &["5: G0 X21. Z3."],
        );
    }
    let program = [
        "O1",
        "G17 G90 G0 X60. Y5. Z5.",
        "G0 B#1",
        "G0 X20. Y3. Z3.",
        "M30",
    ];
    for entry in [MILL, MAZAK] {
        for name in ["mirror", "rotate"] {
            leaves(entry, name, &program, Some((4, 4)), (4, "rotary-word", ""));
        }
    }
    let program = [
        "N10 G17 G90 G0 X60 Y5 Z5",
        "N20 G0 B=R1",
        "N30 G0 X20 Y3 Z3",
        "N40 M30",
    ];
    leaves(
        SINUMERIK,
        "translate",
        &program,
        Some((3, 3)),
        (3, "rotary-turned", ""),
    );
}

#[test]
fn a_mirror_below_an_axis_nobody_can_place_is_refused() {
    for angle in ["B30.", "B#1"] {
        let turn = format!("G0 {angle}");
        let program = ["O1", "G0 X60. Z5.", &turn, "G0 X20. Z3.", "M30"];
        leaves(LATHE, "mirror", &program, None, (3, "word-unknown", ""));
        let said = format!("{angle} (line 3) is a word gEdit cannot place");
        leaves(
            LATHE,
            "mirror",
            &program,
            Some((4, 4)),
            (4, "word-unknown", &said),
        );
        let back = ["O1", "G0 X60. Z5.", &turn, "G0 B0.", "G0 X20. Z3.", "M30"];
        assert_eq!(
            run(LATHE, "mirror", &back, Some((5, 5))).changed,
            ["5: G0 X20. Z-3."]
        );
    }
}

#[test]
fn a_tilt_at_the_end_of_a_loop_refuses_the_next_pass() {
    for turn in ["G0 B[#1*30.]", "G0 B30."] {
        let program = [
            "O1",
            "G17 G90 G0 X0. Y0. Z50. B0.",
            "#1=0",
            "WHILE[#1LT3]DO1",
            "G0 X20. Y1. Z3.",
            "#1=#1+1",
            turn,
            "END1",
            "M30",
        ];
        for selection in [None, Some((5, 5))] {
            let said = (5, "rotary-turned", "come to this block from line 8 (END1)");
            leaves(MILL, "translate", &program, selection, said);
            let said = (5, "rotary-without-tcp", "from line 8 (END1)");
            leaves(MILL, "add", &program, selection, said);
        }
        for name in ["mirror", "rotate"] {
            leaves(
                MILL,
                name,
                &program,
                Some((5, 5)),
                (5, "rotary-word", "line 8 (END1)"),
            );
        }
    }
    // The same over a jump back to a block number.
    let program = [
        "O1",
        "G17 G90 G0 X0. Y0. Z50. B0.",
        "N10 G0 X20. Y1. Z3.",
        "G0 B[#1*30.]",
        "IF[#1LT3]GOTO10",
        "M30",
    ];
    leaves(
        MILL,
        "translate",
        &program,
        None,
        (3, "rotary-turned", "line 5 (IF[#1LT3]GOTO10)"),
    );
    leaves(
        MILL,
        "add",
        &program,
        None,
        (3, "rotary-without-tcp", "line 5"),
    );
}

#[test]
fn a_loop_that_turns_the_axis_back_is_changed() {
    let program = [
        "O1",
        "G17 G90 G0 X0. Y0. Z50. B0.",
        "WHILE[#1LT3]DO1",
        "G0 X20. Y1. Z3.",
        "#1=#1+1",
        "G0 B#1",
        "G0 B0.",
        "END1",
        "M30",
    ];
    let lines = ["2: G17 G90 G0 X1. Y0. Z50. B0.", "4: G0 X21. Y1. Z3."];
    changes(MILL, "translate", &program, None, &lines);
    changes(MILL, "add", &program, None, &lines);
}

// -- another way to the block -------------------------------------------------------

#[test]
fn a_jump_over_the_end_of_a_frame_leaves_the_block() {
    let program = |on: &'static str, off: &'static str| {
        [
            "O1",
            "G0 X60. Z5.",
            on,
            "G0 X20. Z3.",
            "IF[#1EQ1]GOTO9",
            off,
            "N9 G0 X30. Z3.",
            "M30",
        ]
    };
    for (entry, on, off) in [
        (LATHE, "G12.1", "G13.1"),
        (SERIES_T, "G12.1", "G13.1"),
        (SERIES_T, "G122.1", "G123.1"),
        (SERIES_T, "G7.1 C50.", "G7.1 C0"),
    ] {
        let program = program(on, off);
        for selection in [None, Some((7, 7)), Some((6, 8))] {
            leaves(
                entry,
                "add",
                &program,
                selection,
                (7, "frame", "from line 5 (IF[#1EQ1]GOTO9)"),
            );
            leaves(entry, "translate", &program, selection, (7, "jump", ""));
        }
        let answer = run(entry, "add", &program, None);
        assert_eq!(answer.changed, ["2: G0 X61. Z5."], "{on}");
    }
    // Behind the block where both ways have ended the frame everything is changed again.
    let program = [
        "O1",
        "G0 X60. Z5.",
        "G12.1",
        "IF[#1EQ1]GOTO9",
        "G13.1",
        "N9 G13.1",
        "G0 X30. Z3.",
        "M30",
    ];
    changes(
        LATHE,
        "add",
        &program,
        None,
        &["2: G0 X61. Z5.", "7: G0 X31. Z3."],
    );
    changes(
        LATHE,
        "translate",
        &program,
        Some((7, 7)),
        &["7: G0 X31. Z3."],
    );
}

#[test]
fn a_frame_a_skipped_block_may_leave_open_leaves_the_block() {
    let program = ["O1", "G0 X60. Z5.", "G12.1", "/G13.1", "G0 X30. Z3.", "M30"];
    leaves(
        LATHE,
        "add",
        &program,
        None,
        (5, "frame", "from line 4 (/G13.1)"),
    );
    leaves(LATHE, "add", &program, Some((5, 5)), (5, "frame", ""));
    leaves(
        LATHE,
        "translate",
        &program,
        Some((5, 5)),
        (5, "jump", "line 4 (/G13.1)"),
    );
}

#[test]
fn a_called_part_is_judged_with_what_the_call_brings() {
    let program = [
        "BEGIN PGM A MM",
        "L X+0 Y+0 Z+5 R0 FMAX",
        "LBL 1",
        "L X+10 Y+10 R0 FMAX",
        "LBL 0",
        "CYCL DEF 10.0 ROTATION",
        "CYCL DEF 10.1 ROT+30",
        "CALL LBL 1",
        "CYCL DEF 10.0 ROTATION",
        "CYCL DEF 10.1 ROT+0",
        "L Z+100 R0 FMAX M30",
        "END PGM A MM",
    ];
    for selection in [None, Some((4, 4))] {
        leaves(
            KLARTEXT,
            "add",
            &program,
            selection,
            (4, "frame", "line 8 (CALL LBL 1)"),
        );
    }
    leaves(
        KLARTEXT,
        "translate",
        &program,
        Some((4, 4)),
        (4, "jump", "line 8 (CALL LBL 1)"),
    );

    // The distance mode a called program leaves on is the one behind the call.
    let program = [
        "O1",
        "G90 G0 X0. Y0. Z5.",
        "M98 P2",
        "G0 X20. Y3.",
        "M30",
        "O2",
        "G91 G0 X5.",
        "M99",
    ];
    leaves(
        MILL,
        "add",
        &program,
        None,
        (4, "other-way", "the distance mode is incremental"),
    );
    leaves(
        MILL,
        "add",
        &program,
        Some((4, 4)),
        (4, "other-way", "line 3 (M98 P2)"),
    );
}

#[test]
fn a_called_part_that_ends_a_mode_ends_it_behind_the_call() {
    let program = [
        "O1",
        "G17 G90 G0 X0. Y0. Z50.",
        "M98 P2",
        "G0 X5. Y5.",
        "M98 P3",
        "G0 X20. Y3.",
        "M30",
        "O2",
        "G68 X0. Y0. R30.",
        "M99",
        "O3",
        "G69",
        "M99",
    ];
    // Behind the first call the frame is on, and the row names that call; behind the second not.
    for name in ["translate", "mirror", "rotate"] {
        let said = (4, "jump", "from line 3 (M98 P2)");
        leaves(MILL, name, &program, Some((4, 4)), said);
        assert_eq!(run(MILL, name, &program, Some((6, 6))).changed.len(), 1);
    }
    let lines = ["2: G17 G90 G0 X1. Y0. Z50.", "6: G0 X21. Y3."];
    changes(MILL, "add", &program, None, &lines);
    leaves(
        MILL,
        "add",
        &program,
        None,
        (4, "frame", "from line 3 (M98 P2)"),
    );

    let program = [
        "G17 G90 G0 X0 Y0 Z50",
        "TILT",
        "G0 X5 Y5",
        "HOME",
        "G0 X20 Y3",
        "M30",
        "PROC TILT",
        "CYCLE800(0,\"TC1\",0,57,0,0,0,30,0,0,0,0,0,-1)",
        "RET",
        "PROC HOME",
        "CYCLE800()",
        "RET",
    ];
    for name in ["translate", "mirror", "rotate", "add"] {
        assert_eq!(
            run(SINUMERIK, name, &program, Some((5, 5))).changed.len(),
            1
        );
        assert!(run(SINUMERIK, name, &program, Some((3, 3)))
            .changed
            .is_empty());
    }

    let program = [
        "BEGIN PGM A MM",
        "TOOL CALL 1 Z S1000",
        "L X+0 Y+0 Z+50 R0 FMAX",
        "CALL LBL 1",
        "L X+5 Y+5 R0 FMAX",
        "CALL LBL 2",
        "L X+20 Y+3 R0 FMAX",
        "L Z+100 R0 FMAX M30",
        "LBL 1",
        "PLANE SPATIAL SPA+0 SPB+30 SPC+0 TURN FMAX",
        "LBL 0",
        "LBL 2",
        "PLANE RESET TURN FMAX",
        "LBL 0",
        "END PGM A MM",
    ];
    for name in ["translate", "mirror", "rotate", "add"] {
        assert_eq!(run(KLARTEXT, name, &program, Some((7, 7))).changed.len(), 1);
        assert!(run(KLARTEXT, name, &program, Some((5, 5)))
            .changed
            .is_empty());
    }
}

#[test]
fn a_subprogram_with_save_gives_the_modes_back() {
    // `SAVE`: the modal G commands are saved at the call and hold again behind it (840D sl NC
    // programming, SW 4.94, p. 501-502).
    let program = |head: &'static str, call: &'static str, inside: &'static str| {
        [
            "G17 G90 G0 X0 Y0 Z50",
            call,
            "G0 X20 Y3",
            "M30",
            head,
            "G0 X5 Y5",
            inside,
            "RET",
        ]
    };
    let commands = ["translate", "mirror", "rotate", "add"];
    for (head, call) in [
        ("PROC TASCHE SAVE", "TASCHE"),
        ("PROC TASCHE SAVE DISPLOF", "TASCHE P3"),
        ("PROC TASCHE(REAL T) SAVE", "TASCHE(5)"),
    ] {
        let program = program(head, call, "G91 G18 G0 X20 Y3");
        for name in commands {
            for place in [3, 6] {
                let answer = run(SINUMERIK, name, &program, Some((place, place)));
                let what = format!("{head} {name} {place}: {:?}", answer.findings);
                assert_eq!(answer.changed.len(), 1, "{what}");
            }
        }
    }
    // Without `SAVE` the mode stays on; with it a system frame does.
    let without = program("PROC TASCHE", "TASCHE", "G91 G0 X20 Y3");
    let frame = program("PROC TASCHE SAVE", "TASCHE", "TOROT");
    for name in commands {
        for program in [&without, &frame] {
            let answer = run(SINUMERIK, name, program, Some((3, 3)));
            assert!(answer.changed.is_empty(), "{name}: {:?}", answer.changed);
        }
    }
}

#[test]
fn a_subprogram_with_save_gives_the_programmable_frame_back() {
    // The frame that was active before the call is active again behind it (840D sl basic
    // functions 2012, p. 856).
    let program = |first: &'static str, second: &'static str| {
        [
            "G17 G90 G0 X0 Y0 Z50",
            first,
            second,
            "G0 X20 Y3",
            "M30",
            "PROC EIN",
            "ROT RPL=30",
            "RET",
            "PROC AUS SAVE",
            "ROT",
            "RET",
            "PROC DREHEN SAVE",
            "ROT RPL=30",
            "G0 X5 Y5",
            "RET",
        ]
    };
    for name in ["translate", "mirror", "rotate", "add"] {
        let said = (
            4,
            if name == "add" { "frame" } else { "jump" },
            "line 2 (EIN)",
        );
        leaves(SINUMERIK, name, &program("EIN", "AUS"), Some((4, 4)), said);
        let answer = run(SINUMERIK, name, &program("DREHEN", "M1"), Some((4, 4)));
        assert_eq!(answer.changed.len(), 1, "{name}: {:?}", answer.findings);
    }
}

#[test]
fn a_jump_without_a_known_target_refuses_the_selection() {
    let program = [
        "O1",
        "G17 G90 G0 X0. Y0. Z5.",
        "GOTO#1",
        "G91",
        "N10 G90 G0 X20. Y1.",
        "N20 G1 X30. Y3. F100.",
        "M30",
    ];
    for name in ["translate", "mirror", "rotate"] {
        for selection in [(5, 5), (5, 6), (6, 6)] {
            let answer = run(MILL, name, &program, Some(selection));
            assert!(answer.changed.is_empty(), "{name}: {:?}", answer.changed);
            assert!(!answer.findings.is_empty(), "{name}");
        }
        leaves(
            MILL,
            name,
            &program,
            Some((6, 6)),
            (6, "jump", "GOTO#1 (line 3) does not say"),
        );
    }
    let program = [
        "O1",
        "G0 X60. Z5.",
        "G12.1",
        "GOTO#1",
        "G13.1",
        "N9 G0 X30. Z3.",
        "M30",
    ];
    leaves(
        LATHE,
        "add",
        &program,
        None,
        (6, "frame", "line 4 (GOTO#1)"),
    );
}

#[test]
fn a_tool_that_comes_from_somewhere_else_is_not_where_the_lines_above_leave_it() {
    // Z5. on the first pass, Z50. on the next: no Z can be added to the first move.
    let program = [
        "O1",
        "G17 G90 G0 X0. Y0. Z5.",
        "WHILE[#1LT3]DO1",
        "G0 X20. Y1.",
        "G1 Z-1. F100.",
        "G0 Z50.",
        "#1=#1+1",
        "END1",
        "M30",
    ];
    leaves(
        MILL,
        "translate z",
        &program,
        Some((4, 5)),
        (
            4,
            "selection-start",
            "come to the selection from line 8 (END1)",
        ),
    );
    // Rotated, `X5.` alone needs the Y the tool comes with: 0. on the first pass, 20. on the next.
    let program = [
        "O1",
        "G17 G90 G0 X0. Y0. Z5.",
        "N10 G1 X5. F100.",
        "X6. Y20.",
        "#1=#1+1",
        "IF[#1LT3]GOTO10",
        "M30",
    ];
    leaves(
        MILL,
        "rotate",
        &program,
        Some((3, 3)),
        (3, "position-unknown", ""),
    );
    leaves(MILL, "rotate", &program, None, (6, "position-unknown", ""));
    // Written in every pass, the start of the incremental move is known. Not where `/` can skip it.
    let program = [
        "O1",
        "G17 G90 G0 X0. Y0. Z5.",
        "N10 G0 X10. Y10.",
        "G1 X20. F100.",
        "IF[#1LT3]GOTO10",
        "M30",
    ];
    changes(
        MILL,
        "rotate",
        &program,
        None,
        &["3: N10 G0 X-10. Y10.", "4: G1 X-10. Y20. F100."],
    );
    let mut skipped = program;
    skipped[2] = "/N10 G0 X10. Y10.";
    leaves(MILL, "rotate", &skipped, None, (5, "position-unknown", ""));
    // The jump into the middle of the selection comes from a point that is not moved.
    let program = [
        "O1",
        "G17 G90 G0 X0. Y0. Z5.",
        "G1 X5. Y1. F100.",
        "N10 G1 Y20.",
        "G0 X90.",
        "IF[#1LT3]GOTO10",
        "M30",
    ];
    leaves(
        MILL,
        "translate",
        &program,
        Some((3, 4)),
        (4, "selection-start", "line 6"),
    );
}

#[test]
fn a_mirror_reads_the_arc_and_the_side_of_every_way() {
    let program = [
        "O1",
        "G17 G90 G0 X0. Y0. Z5.",
        "G2 X5. Y5. R5. F100.",
        "N10 X9. Y1. R5.",
        "G0 X0. Y0.",
        "G3 X5. Y5. R5.",
        "IF[#1LT3]GOTO10",
        "M30",
    ];
    leaves(
        MILL,
        "mirror",
        &program,
        Some((3, 5)),
        (4, "selection-start", ""),
    );
}

#[test]
fn a_repeated_motion_code_still_ends_a_cycle_on_another_way() {
    // The jump brings G81 to `N10 G1`, which ends it; behind it both ways are the same.
    let program = [
        "O1",
        "G17 G90 G0 X0. Y0. Z5.",
        "G1 X1. F100.",
        "N10 G1 X2. Y2.",
        "G1 X3. Z4.",
        "G81 X9. Y9. Z-3. R2.",
        "IF[#1LT3]GOTO10",
        "G80",
        "M30",
    ];
    let lines = ["4: N10 G1 X2. Y2.", "5: G1 X3. Z5."];
    changes(MILL, "add z", &program, Some((4, 5)), &lines[1..]);
    // Without a code of its own the block runs under the cycle on that way.
    let mut bare = program;
    bare[3] = "N10 X2. Y2.";
    bare[4] = "X3. Z4.";
    leaves(MILL, "add z", &bare, Some((4, 5)), (5, "other-way", "G81"));
}

#[test]
fn a_shift_above_the_selection_is_named_by_mirror_and_rotate() {
    let program = [
        "O1",
        "G17 G90 G0 X0. Y0. Z5.",
        "G52 X10. Y10.",
        "G0 X20. Y1.",
        "G52 X0. Y0.",
        "G0 X30. Y1.",
        "M30",
    ];
    for name in ["mirror", "rotate"] {
        let answer = run(MILL, name, &program, Some((4, 4)));
        assert_eq!(answer.changed.len(), 1);
        let shift = |(_, reason, message): &(i64, String, String)| {
            reason == "shift-above" && message.starts_with("G52 X10. Y10. (line 3)")
        };
        assert!(answer.findings.iter().any(shift), "{:?}", answer.findings);
        // Taken back, it says nothing.
        let answer = run(MILL, name, &program, Some((6, 6)));
        assert!(!answer
            .findings
            .iter()
            .any(|(_, reason, _)| reason == "shift-above"));
    }
}

#[test]
fn a_called_program_starts_with_what_its_call_brings() {
    // The main program ends with `G91 G28 Z0.` / `M30`; nothing of that holds in the program below.
    let program = [
        "O1",
        "G17 G90 G0 X0. Y0. Z50.",
        "G81 Z-5. R2. F100.",
        "M98 P2",
        "G80",
        "G91 G28 Z0.",
        "M30",
        "O2",
        "X20. Y3.",
        "M99",
    ];
    for (name, line) in [
        ("translate", "9: X21. Y3."),
        ("mirror", "9: X-20. Y3."),
        ("rotate", "9: X-3. Y20."),
        ("add", "9: X21. Y3."),
    ] {
        let answer = run(MILL, name, &program, Some((9, 9)));
        assert_eq!(answer.changed, [line], "{name}: {:?}", answer.findings);
    }
    // Under `G91` at the call it is a distance there.
    let mut distance = program;
    distance[2] = "G91 G81 Z-5. R2. F100.";
    let answer = run(MILL, "add", &distance, Some((9, 9)));
    assert!(answer.changed.is_empty());
    assert_eq!(answer.findings[0].1, "incremental", "{:?}", answer.findings);

    // A table turned at the call stands turned in the called program.
    let program = [
        "O1",
        "G17 G90 G0 X0. Y0. Z50. B0.",
        "G0 B30.",
        "M98 P2",
        "M30",
        "O2",
        "G90 G17 G0 X20. Y3.",
        "M99",
    ];
    for entry in [MILL, MAZAK, BROTHER] {
        for name in ["mirror", "rotate"] {
            let said = (
                7,
                "rotary-word",
                "from line 4 (M98 P2), and then B stands turned",
            );
            leaves(entry, name, &program, Some((7, 7)), said);
        }
        leaves(
            entry,
            "translate",
            &program,
            Some((7, 7)),
            (7, "rotary-turned", ""),
        );
        leaves(
            entry,
            "add",
            &program,
            Some((7, 7)),
            (7, "rotary-without-tcp", ""),
        );
    }
    let turned = [
        "O1",
        "G0 X60. Z5.",
        "G0 C30.",
        "M98 P2",
        "M30",
        "O2",
        "G0 X20. Z3.",
        "M99",
    ];
    let said = (7, "rotary-word", "C stands turned");
    leaves(LATHE, "mirror", &turned, Some((7, 7)), said);
    // Not in a program nothing calls.
    let mut alone = program;
    alone[3] = "M1";
    assert_eq!(run(MILL, "mirror", &alone, Some((7, 7))).changed.len(), 1);
}

#[test]
fn a_turned_block_behind_a_skipped_one_writes_both_words() {
    // Turned, `X30.` moves the tool in Y: with the skip switch off `G0 X5.` has to bring it back.
    let entries = [MILL, HAAS, BROTHER, "mazak/defaults", SINUMERIK];
    for entry in entries {
        let program = |skipped: &'static str, last: &'static str| {
            [
                "O1",
                "G17 G90 G0 X5. Y5. Z1.",
                skipped,
                "G0 Z2.",
                last,
                "M30",
            ]
        };
        for selection in [Some((3, 5)), None] {
            let answer = run(
                entry,
                "rotate",
                &program("/G1 X30. F100.", "G0 X5."),
                selection,
            );
            let last = answer.changed.last().expect("a changed block");
            assert_eq!(last, "5: G0 X-5. Y5.", "{entry} {selection:?}");
        }
        let answer = run(entry, "rotate", &program("/G0 Z2.", "G0 X5."), Some((3, 5)));
        let last = answer.changed.last().expect("a changed block");
        assert_eq!(last, "5: G0 X-5.", "{entry}: nothing left Y5");
    }
    let program = [
        "TOOL CALL 1 Z S3000",
        "L X+5 Y+5 Z+50 R0 FMAX",
        "/L X+30 F100",
        "L X+5 FMAX",
    ];
    let answer = run(KLARTEXT, "rotate", &program, Some((3, 4)));
    assert_eq!(answer.changed.last().unwrap(), "4: L X-5 Y+5 FMAX");
    let program = [
        "G17 G90 G0 X5. Y5. Z50.",
        "IF[#1EQ1]THEN G1 X30. F9.",
        "G0 X5.",
    ];
    let answer = run(MILL, "rotate", &program, Some((2, 3)));
    assert_eq!(answer.changed.last().unwrap(), "3: G0 X-5. Y5.");
}

#[test]
fn a_plain_jump_and_a_plain_loop_change_in_every_dialect() {
    let okuma = "okuma-osp-mill/preset-okuma-real";
    let mills = [MILL, HAAS, BROTHER, "mazak/defaults", SINUMERIK, okuma];
    for entry in mills {
        let (jump, head, last) = match entry {
            SINUMERIK => ("IF R1==1 GOTOF N100", "WHILE R1<3", "ENDWHILE"),
            _ if entry == okuma => ("IF[V1 EQ 1]N100", "N10 G4 F1", "IF[V1 LT 3]N10"),
            _ => ("IF[#1EQ1]GOTO100", "WHILE[#1LT3]DO1", "END1"),
        };
        // Both ways to `N100` leave the tool at Z50.
        let ways = [
            "O1",
            "G17 G90 G0 X0. Y0. Z50.",
            jump,
            "G0 X50. Y50.",
            "G1 Z-5. F100.",
            "G0 Z50.",
            "N100 G0 X20. Y3.",
            "G1 Z-3. F100.",
            "G0 Z50.",
            "M30",
        ];
        let answer = run(entry, "translate z", &ways, Some((7, 9)));
        assert_eq!(answer.changed.len(), 3, "{entry}: {:?}", answer.findings);
        // The selected distance is all that moves the tool in the loop.
        let row = [
            "O1",
            "G17 G90 G0 X0. Y0. Z50.",
            "G91",
            head,
            "G0 X20. Y3.",
            last,
            "M30",
        ];
        for name in ["mirror", "rotate"] {
            let answer = run(entry, name, &row, Some((5, 5)));
            assert_eq!(
                answer.changed.len(),
                1,
                "{entry} {name}: {:?}",
                answer.findings
            );
        }
    }
    for entry in [LATHE, SERIES_T] {
        let ways = [
            "O1",
            "G0 X60. Z50.",
            "IF[#1EQ1]GOTO100",
            "G0 X50. Z5.",
            "G0 Z50.",
            "N100 G0 X20.",
            "G1 Z-3. F0.1",
            "M30",
        ];
        let answer = run(entry, "translate z", &ways, Some((6, 7)));
        assert_eq!(answer.changed.len(), 2, "{entry}: {:?}", answer.findings);
    }
}

#[test]
fn a_contour_in_steps_is_turned() {
    let steps = |head: &'static str, last: &'static str| {
        [
            "O1",
            "G17 G90 G0 X0. Y0. Z50.",
            "G0 Z0.",
            head,
            "G91 G1 Z-1. F100.",
            "G90 X20.",
            "Y20.",
            "X0.",
            "Y0.",
            "#1=#1+1",
            last,
            "G0 Z50.",
            "M30",
        ]
    };
    let turned = [
        "6: G90 X0. Y20.",
        "7: X-20. Y20.",
        "8: X-20. Y0.",
        "9: X0. Y0.",
    ];
    for entry in [MILL, HAAS, "mazak/defaults"] {
        for (head, last) in [
            ("N10 G4 P1", "IF[#1LT3]GOTO10"),
            ("WHILE[#1LT3]DO1", "END1"),
        ] {
            let program = steps(head, last);
            // The contour closes: every pass starts at X0 Y0, whatever is selected.
            for selection in [
                None,
                Some((3, 12)),
                Some((5, 9)),
                Some((4, 10)),
                Some((3, 9)),
            ] {
                let answer = run(entry, "rotate", &program, selection);
                assert_eq!(
                    answer.changed, turned,
                    "{entry} {last} {selection:?}: {:?}",
                    answer.findings
                );
            }
        }
    }
    // It does not close: the second pass starts at Y7.
    let open = |selection| {
        let program = [
            "O1",
            "G17 G90 G0 X10. Y5. Z50.",
            "N10 G1 X20. F100.",
            "Y7.",
            "#1=#1+1",
            "IF[#1LT3]GOTO10",
            "M30",
        ];
        run(MILL, "rotate", &program, selection)
    };
    for (selection, line, text) in [
        (
            None,
            6,
            "line 3 runs again, and its result depends on that point",
        ),
        (Some((3, 4)), 3, "where the tool is at the start"),
    ] {
        let answer = open(selection);
        assert_eq!(answer.changed, Vec::<String>::new());
        let (at, reason, message) = &answer.findings[0];
        assert_eq!((*at, reason.as_str()), (line, "position-unknown"));
        assert!(message.contains(text), "{message}");
    }
    // The first pass has nothing to do in line 3, the second one comes from X20.
    let back = [
        "O1",
        "G17 G90 G0 X0. Y0. Z50.",
        "N10 G0 X0.",
        "G1 X20. F9.",
        "IF[#1LT3]GOTO10",
        "M30",
    ];
    let answer = run(MILL, "rotate", &back, None);
    assert_eq!(answer.changed[0], "3: N10 G0 X0. Y0.");
}

#[test]
fn a_mirrored_block_gets_a_word_only_where_it_holds_on_every_way() {
    let start = "G17 G90 G0 X5. Y5. Z50.";
    // Mirrored in X, the block needs no Y, wherever the tool stands.
    let program = ["O1", start, "/G0 Y7.", "G1 X6. F9.", "M30"];
    let answer = run(MILL, "mirror", &program, Some((4, 4)));
    assert_eq!(answer.changed, ["4: G1 X-6. F9."]);
    // The run leaves the start on the mirror line where it is, so `Y7.` is right on both ways.
    let program = ["O1", "G17 G90 G0 X0. Y0. Z50.", "/G0 X20.", "G0 Y7.", "M30"];
    let answer = run(MILL, "mirror", &program, Some((3, 4)));
    assert_eq!(answer.changed, ["3: /G0 X-20."], "{:?}", answer.findings);
    // The second pass starts at X0: `X0.` is not left at the word of the first one.
    let program = [
        "O1",
        "G17 G90 G0 X0. Y0. Z50.",
        "G0 Y3.",
        "WHILE[#1LT3]DO1",
        "G1 Y7. F9.",
        "G91 G0 X5.",
        "G90",
        "END1",
        "M30",
    ];
    let answer = run(MILL, "mirror", &program, Some((4, 8)));
    assert_eq!(answer.changed, ["6: G91 G0 X-5."]);
    let program = [
        "O1",
        start,
        "N10 G1 Y7. F9.",
        "G0 X5.",
        "G91 G0 X5.",
        "G90",
        "IF[#1LT3]GOTO10",
        "M30",
    ];
    let expected = (3, "position-unknown", "where the tool is at the start");
    leaves(MILL, "mirror", &program, Some((3, 7)), expected);
    // The loop brings the tool back to X5.
    let program = [
        "O1",
        start,
        "N10 G1 Y7. F9.",
        "G0 X9.",
        "G0 X5.",
        "IF[#1LT3]GOTO10",
        "M30",
    ];
    let answer = run(MILL, "mirror", &program, Some((3, 6)));
    let turned = ["3: N10 G1 X-5. Y7. F9.", "4: G0 X-9.", "5: G0 X-5."];
    assert_eq!(answer.changed, turned, "{:?}", answer.findings);
}

#[test]
fn a_cycle_ends_over_the_point_it_is_called_at() {
    let holes = [
        "TOOL CALL 1 Z S3000",
        "L X+0 Y+0 Z+50 R0 FMAX",
        "CYCL DEF 200 DRILLING ~",
        "  Q200=2 ;SET-UP CLEARANCE ~",
        "  Q201=-20 ;DEPTH ~",
        "  Q203=+0 ;SURFACE ~",
        "  Q204=50 ;2ND CLEARANCE",
        "L X+10 Y+10 R0 FMAX M99",
        "LBL 1",
        "L IX+10 R0 FMAX M99",
        "CALL LBL 1 REP 4",
    ];
    for (name, changed) in [("translate", 1), ("mirror", 2), ("rotate", 2)] {
        let answer = run(KLARTEXT, name, &holes, Some((3, 10)));
        assert_eq!(
            answer.changed.len(),
            changed,
            "{name}: {:?}",
            answer.findings
        );
    }
    // Its height is another one: a shift in Z is refused as before.
    let answer = run(KLARTEXT, "translate z", &holes, Some((3, 10)));
    assert_eq!(answer.changed, Vec::<String>::new());
    // A circle of holes (`G70`) ends at its last one.
    let circle = [
        "O1",
        "G17 G90 G0 X0. Y0. Z50.",
        "N10 G91 G0 X5. Y0.",
        "G90 G0 X10. Y10.",
        "G70 I20. J0. L6",
        "IF[#1LT3]GOTO10",
        "M30",
    ];
    let expected = (
        3,
        "selection-start",
        "gEdit cannot tell whether the tool then stands at a point",
    );
    leaves(HAAS, "mirror", &circle, Some((3, 3)), expected);
}

#[test]
fn blocks_of_one_skip_mark_run_together_or_not_at_all() {
    let start = "G17 G90 G0 X0. Y0. Z50.";
    let below = ["G0 X20. Y3.", "G1 Z-3. F9.", "X30.", "M30"];
    let commands = ["translate", "mirror", "rotate", "add"];
    let closed = [
        ["/G68 X0. Y0. R30.", "/G0 X5. Y5.", "/G69"],
        ["/G91 G1 X5. F9.", "/G0 X9.", "/G90 G0 Z50."],
        // `/` is `/1`.
        ["/G68 X0. Y0. R30.", "/G0 X5. Y5.", "/1 G69"],
        ["/2 G68 X0. Y0. R30.", "/2 G69", "/G4 P1"],
    ];
    for part in closed {
        let program = [&["O1", start][..], &part, &below].concat();
        for name in commands {
            let answer = run(MILL, name, &program, Some((6, 8)));
            let count = answer.changed.len();
            assert_eq!(count, 2, "{name} {part:?}: {:?}", answer.findings);
        }
    }
    // Another mark is another switch.
    let part = ["/G68 X0. Y0. R30.", "/G0 X5. Y5.", "/2 G69"];
    let program = [&["O1", start][..], &part, &below].concat();
    for name in commands {
        let reason = match name {
            "add" => "frame",
            _ => "jump",
        };
        let expected = (6, reason, "from line 5 (/2 G69)");
        leaves(MILL, name, &program, Some((6, 8)), expected);
    }
}

#[test]
fn an_unknown_code_above_and_in_the_selection_is_named_once() {
    let program = [
        "O1",
        "G17 G90 G0 X0. Y0. Z50.",
        "G110",
        "G110",
        "G0 X20.",
        "M30",
    ];
    let answer = run(MILL, "add", &program, Some((4, 5)));
    assert_eq!(answer.changed, ["5: G0 X21."]);
    let notes = answer.findings.iter();
    let notes: Vec<_> = notes.filter(|row| row.1 == "unknown-code-note").collect();
    assert_eq!(notes.len(), 1, "{notes:?}");
}

#[test]
fn a_jump_to_a_block_the_program_does_not_have_leads_nowhere() {
    let program = [
        "O1",
        "G17 G90 G0 X9. Y5. Z50.",
        "G1 X30. F9.",
        "Y40.",
        "GOTO 900",
        "M30",
    ];
    let answer = run(MILL, "mirror", &program, Some((4, 4)));
    assert_eq!(answer.changed, ["4: X-30. Y40."], "{:?}", answer.findings);
}

#[test]
fn no_z_is_added_behind_a_retract_when_the_first_block_may_be_skipped() {
    let brother = |body: &[&'static str]| -> Vec<&'static str> {
        [&["O1", "G17 G90 G0 X0. Y0. Z50."][..], body, &["M30"]].concat()
    };
    // `M6` ends the length offset and takes Z to its zero point: `Z51.` would run without one.
    for change in ["T2 M6", "G100 T2", "G30 P2"] {
        let program = brother(&["/X30.", change, "G0 X9. Y9.", "G43 H2 Z50."]);
        let answer = run(BROTHER, "translate z", &program, Some((3, 6)));
        let moved = ["3: /X30.Z51.", "6: G43 H2 Z51."];
        assert_eq!(answer.changed, moved, "{change}: {:?}", answer.findings);
    }
    for (entry, retract) in [
        (KLARTEXT, "L M140 MB MAX"),
        (KLARTEXT, "PLANE SPATIAL SPA+0 SPB+0 SPC+0 TURN MB MAX FMAX"),
        (SINUMERIK, "G74 Z1=0"),
        (SINUMERIK, "G75 Z1=0"),
    ] {
        let program = match entry {
            KLARTEXT => [
                "TOOL CALL 1 Z S3000",
                "L X+0 Y+0 Z+50 R0 FMAX",
                "/L X+30 F100",
                retract,
                "L X+9 Y+9 R0 FMAX",
                "L Z-3 F100",
                "M30",
            ],
            _ => [
                "N1 M8",
                "G17 G90 G0 X0 Y0 Z50",
                "/X30",
                retract,
                "G0 X9 Y9",
                "G0 Z5",
                "M30",
            ],
        };
        let answer = run(entry, "translate z", &program, Some((3, 6)));
        let lines: Vec<&str> = answer.changed.iter().map(|row| &row[..1]).collect();
        assert_eq!(lines, ["3", "6"], "{retract}: {:?}", answer.changed);
    }
    // A distance from there, and a tool change that may be skipped too: the block has to write Z.
    let says = "at a height in Z that is not in the program";
    let program = brother(&["/X30.", "T2 M6", "G91 G0 Z-5.", "G90 G0 Z5."]);
    let expected = (5, "selection-start", says);
    leaves(BROTHER, "translate z", &program, Some((3, 6)), expected);
    let program = brother(&["/X30.", "/T2 M6", "G0 X9. Y9.", "G43 H2 Z5."]);
    leaves(BROTHER, "translate z", &program, Some((3, 6)), expected);
    // The tool change stands above, and the first block writes Z where it runs.
    let program = brother(&["T2 M6", "/G43 H2 Z50.", "G0 X9. Y9.", "G0 Z5."]);
    let answer = run(BROTHER, "translate z", &program, Some((4, 6)));
    let moved = ["4: /G43 H2 Z51.", "6: G0 Z6."];
    assert_eq!(answer.changed, moved, "{:?}", answer.findings);
    let program = brother(&["T2 M6", "/G43 H2 Z50.", "/X30.", "G0 X9. Y9.", "G0 Z5."]);
    let above = (5, "selection-start", says);
    leaves(BROTHER, "translate z", &program, Some((5, 7)), above);
    // Another way that comes in below the first move.
    let program = brother(&[
        "IF[#1EQ1]GOTO20",
        "X30.",
        "T2 M6",
        "N20 G0 X9. Y9.",
        "G43 H2 Z5.",
    ]);
    let expected = (6, "selection-start", says);
    leaves(BROTHER, "translate z", &program, Some((4, 7)), expected);
}

#[test]
fn a_word_that_starts_like_an_axis_is_no_axis() {
    // The `W` of `WHILE` is not the distance in Z.
    for entry in [LATHE, SERIES_T] {
        let row = [
            "O1",
            "G18 G0 X60. Z0.",
            "WHILE[#1LT3]DO1",
            "G0 U-5. W-3.",
            "END1",
        ];
        let answer = run(entry, "mirror", &row, Some((4, 4)));
        assert_eq!(answer.changed, ["4: G0 U-5. W3."], "{:?}", answer.findings);
        let grooves = [
            "O1",
            "G18 G0 X60. Z0.",
            "G0 Z-10.",
            "G0 X42.",
            "WHILE[#1LT3]DO1",
            "G1 X30. F0.1",
            "G0 X42.",
            "G0 W-8.",
            "#1=#1+1",
            "END1",
        ];
        let answer = run(entry, "translate z", &grooves, Some((3, 8)));
        assert_eq!(answer.changed, ["3: G0 Z-9."], "{:?}", answer.findings);
    }
    let row = [
        "N1 G18 G0 X60 Z0",
        "WHILE R1<3",
        "MSG(\"X9 Z50\")",
        "G0 X=IC(-5) Z=IC(-3)",
        "ENDWHILE",
    ];
    let answer = run("sinumerik/defaults", "mirror", &row, Some((4, 4)));
    assert_eq!(answer.changed.len(), 1, "{:?}", answer.findings);
}

#[test]
fn a_loop_that_steps_on_gets_no_word_of_its_own() {
    // The row of holes: an `X11.` in the loop would put every hole at X11.
    let row = |head: &'static str, last: &'static str, start: &'static str| {
        [
            "O1",
            start,
            "G0 Z2.",
            head,
            "G1 Z-5. F100.",
            "G0 Z2.",
            "G91 G0 X10.",
            "G90",
            "#1=#1+1",
            last,
            "M30",
        ]
    };
    let start = "G17 G90 G0 X10. Y10. Z50.";
    for (head, last) in [
        ("WHILE[#1LT3]DO1", "END1"),
        ("N10 G4 P1", "IF[#1LT3]GOTO10"),
    ] {
        for entry in [MILL, HAAS, "mazak/defaults"] {
            let program = row(head, last, start);
            let answer = run(entry, "translate", &program, Some((3, 9)));
            assert_eq!(answer.changed, ["3: G0 X11. Z2."], "{entry} {last}");
            // Selected from the loop on, the first hole starts at the unmoved X10.
            let expected = (
                5,
                "selection-start",
                "gEdit cannot tell whether the tool then stands at a point",
            );
            leaves(entry, "translate", &program, Some((5, 8)), expected);
        }
    }
    let slots = [
        "O1",
        "G17 G90 G0 X10. Y0. Z50.",
        "G0 Y5.",
        "WHILE[#1LT3]DO1",
        "G1 Y20. F100.",
        "G0 Y5.",
        "G91 G0 X5.",
        "G90",
        "END1",
        "M30",
    ];
    let answer = run(MILL, "mirror", &slots, Some((3, 8)));
    assert_eq!(answer.changed, ["3: G0 X-10. Y5.", "7: G91 G0 X-5."]);
    let holes = [
        "TOOL CALL 1 Z S3000",
        "L X+0 Y+0 Z+50 FMAX",
        "L Z+2",
        "LBL 1",
        "L Z-5 F100",
        "L IX+5",
        "L Z+2",
        "CALL LBL 1 REP 3",
    ];
    let answer = run(KLARTEXT, "translate", &holes, Some((3, 7)));
    assert_eq!(answer.changed, ["3: L X+1 Z+2"]);
    let expected = (
        5,
        "selection-start",
        "gEdit cannot tell whether the tool then stands at a point",
    );
    leaves(KLARTEXT, "translate", &holes, Some((5, 7)), expected);
}

#[test]
fn a_start_that_the_text_does_not_give_is_said_once() {
    let warned = |name: &str, body: &[&str]| -> Vec<(i64, String)> {
        let above = ["O1", "G17 G21 G90 G0 X0. Y0. Z50."];
        let below = ["M30", "O2", "G0 X20. Y3.", "M99"];
        let program: Vec<&str> = above.iter().chain(body).chain(&below).copied().collect();
        let last = 2 + body.len();
        let answer = run(MILL, name, &program, Some((4, last)));
        assert!(!answer.changed.is_empty(), "{:?}", answer.findings);
        let found = answer.findings.into_iter();
        let found = found.filter(|(_, reason, _)| reason == "start-unwritten");
        found.map(|(line, _, text)| (line, text)).collect()
    };
    let moves = ["G91 G1 X5. Y7. F9.", "G1 X3. Y2."];
    for (name, done) in [("mirror", "are mirrored"), ("rotate", "are turned")] {
        for start in ["M98 P2", "M98 P77", "G0 X#1 Y3."] {
            let found = warned(name, &[start, moves[0], moves[1]]);
            assert_eq!(found.len(), 1, "{name} {start}");
            assert_eq!(found[0].0, 4);
            assert!(found[0].1.contains(done), "{}", found[0].1);
            // The row names the line that leaves the point open.
            let cause = format!("line 3 ({start}) leaves it open");
            assert!(found[0].1.contains(&cause), "{}", found[0].1);
        }
        assert_eq!(warned(name, &["M98 P2", "G3 X5. Y7. R9. F9."]).len(), 1);
        // A position ends the question, and so does a start that keeps its place.
        let named = ["M98 P2", "G90 G0 X5. Y7.", moves[0]];
        assert_eq!(warned(name, &named), []);
    }
    // A shift of the zero point has its own warning, which says it with the rest.
    let shift = "G10 L2 P1 X10.";
    assert_eq!(warned("mirror", &[shift, moves[0]]), []);
    let program = ["O1", "G17 G90 G0 X0. Y0. Z50.", shift, moves[0], "M30"];
    let answer = run(MILL, "mirror", &program, Some((4, 4)));
    let of = |reason: &str| {
        let mut rows = answer.findings.iter().filter(|row| row.1 == reason);
        rows.next().map(|row| row.2.clone())
    };
    let text = of("shift-above").expect("the shift is named");
    assert!(
        text.contains("the moves from line 4 are mirrored"),
        "{text}"
    );
    // The mirror changes X only: a Y that is not known keeps its value.
    assert_eq!(warned("mirror", &["G0 X0. Y#1", moves[0]]), []);
    assert_eq!(warned("rotate", &["G0 X0. Y#1", moves[0]]).len(), 1);
}

#[test]
fn a_called_program_starts_where_its_caller_left_the_tool() {
    // `O2` stands below a `G91` and is called under `G90`: its blocks name points, and an axis the
    // first move leaves out stands at a point of the caller, which the run does not move.
    let called = |body: &[&str]| -> Vec<String> {
        let above = [
            "O1",
            "G17 G21 G90 G0 X0. Y0. Z50.",
            "M98 P2",
            "G91",
            "M30",
            "O2",
        ];
        let lines = above.iter().chain(body).chain(&["M99"]);
        lines.map(|line| line.to_string()).collect()
    };
    let missing = |name: &str, body: &[&str], selection, line| {
        let program = called(body);
        let program: Vec<&str> = program.iter().map(String::as_str).collect();
        let text = "gEdit cannot tell whether the tool then stands at a point";
        let expected = (line, "selection-start", text);
        leaves(MILL, name, &program, Some(selection), expected);
    };
    let plain = ["G0 X0. Y0.", "G0 Z50."];
    missing("translate z", &plain, (7, 8), 7);
    missing("translate", &["/G0 X0. Y0.", "G0 Z50."], (7, 8), 8);
    missing("translate z", &["/G0 X0. Y0.", "G0 Z50."], (7, 8), 7);
    let in_loop = ["WHILE[#1LT3]DO1", "/G0 X0. Y0.", "G0 Z50.", "END1"];
    missing("translate", &in_loop, (7, 10), 9);
    missing("translate z", &in_loop, (7, 10), 8);
    // The start of the program stands in the selection, its call does not.
    let mode = ["G90", "G0 X5. Y0.", "/G90 G0 Z50."];
    missing("translate z", &mode, (6, 9), 8);
    // The first move names every axis that is shifted: nothing starts at the point of the caller.
    let program = called(&plain);
    let program: Vec<&str> = program.iter().map(String::as_str).collect();
    let answer = run(MILL, "translate", &program, Some((7, 8)));
    assert_eq!(answer.changed.len(), 1, "{:?}", answer.findings);
}

#[test]
fn a_called_program_knows_the_modes_its_caller_wrote() {
    // `G90` stands in line 1; the end of the main program brings another mode back to it.
    for last in ["G91 G0 Z5", "G18", "G70", "G0 Z100"] {
        let program = [
            "G17 G90 G0 X100 Y5",
            "EIN",
            last,
            "M30",
            "PROC EIN",
            "G0 X20 Y3",
            "RET",
        ];
        for name in ["translate", "mirror", "rotate", "add"] {
            let answer = run(SINUMERIK, name, &program, Some((6, 6)));
            assert_eq!(
                answer.changed.len(),
                1,
                "{name} {last}: {:?}",
                answer.findings
            );
        }
    }
    for last in ["G17", "DIAMOF"] {
        let program = [
            "G18 G90 DIAMON G0 X100 Z5",
            "EIN",
            last,
            "M30",
            "PROC EIN",
            "G0 X20 Z3",
            "RET",
        ];
        for name in ["translate", "mirror", "add"] {
            let answer = run("sinumerik/defaults", name, &program, Some((6, 6)));
            assert_eq!(
                answer.changed.len(),
                1,
                "{name} {last}: {:?}",
                answer.findings
            );
        }
    }
    let program = [
        "O1",
        "G17 G90 G0 X100. Y5.",
        "CALL O2",
        "G91 G0 Z5.",
        "M02",
        "O2",
        "G0 X20. Y3.",
        "RTS",
    ];
    for name in ["translate", "mirror", "rotate", "add"] {
        let answer = run(
            "okuma-osp-mill/preset-okuma-real",
            name,
            &program,
            Some((7, 7)),
        );
        assert_eq!(answer.changed.len(), 1, "{name}: {:?}", answer.findings);
    }
    // Where nobody writes the mode, the way out stays the same: `G90` at the top.
    let program = [
        "G17 G0 X100 Y5",
        "EIN",
        "G91 G0 Z5",
        "M30",
        "PROC EIN",
        "G0 X20 Y3",
        "RET",
    ];
    let answer = run(SINUMERIK, "mirror", &program, Some((6, 6)));
    assert!(answer.changed.is_empty(), "{:?}", answer.findings);
}

#[test]
fn a_repeated_call_runs_its_blocks_with_what_the_pass_before_left() {
    let program = |call: &'static str, last: &'static str| {
        [
            "O1",
            "G17 G90 G0 X0. Y0. Z50. B0.",
            call,
            "G69",
            "M30",
            "O2",
            "G0 X20. Y3.",
            last,
            "M99",
        ]
    };
    for call in ["M98 P2 L6", "M98 P60002"] {
        let frame = program(call, "G68 X0. Y0. R#1");
        for name in ["translate", "mirror", "rotate"] {
            leaves(
                MILL,
                name,
                &frame,
                Some((7, 7)),
                (7, "jump", "line 9 (M99)"),
            );
        }
        leaves(MILL, "add", &frame, None, (7, "frame", "line 9 (M99)"));
        let turned = program(call, "G0 B30.");
        for name in ["mirror", "rotate"] {
            let said = (7, "rotary-word", "line 9 (M99)");
            leaves(MILL, name, &turned, Some((7, 7)), said);
        }
    }
    let once = program("M98 P2", "G68 X0. Y0. R#1");
    for name in ["translate", "mirror", "rotate", "add"] {
        assert_eq!(run(MILL, name, &once, Some((7, 7))).changed.len(), 1);
    }
    let program = [
        "BEGIN PGM A MM",
        "TOOL CALL 1 Z S1000",
        "L X+0 Y+0 Z+50 R0 FMAX",
        "CALL LBL 2 REP 3",
        "L Z+100 R0 FMAX M30",
        "LBL 2",
        "L X+20 Y+3 R0 FMAX",
        "CYCL DEF 10.0 ROTATION",
        "CYCL DEF 10.1 ROT+30",
        "LBL 0",
        "END PGM A MM",
    ];
    for name in ["translate", "mirror", "rotate"] {
        leaves(
            KLARTEXT,
            name,
            &program,
            Some((7, 7)),
            (7, "jump", "line 10"),
        );
    }
    leaves(KLARTEXT, "add", &program, Some((7, 7)), (7, "frame", ""));
}

/// A main program that ends in `M99` starts again (0i-F Plus, B-64694EN, p. 277), a subprogram of
/// another file goes back. The text does not say which it is: one warning, and the change.
#[test]
fn a_program_nobody_calls_that_ends_in_m99_is_changed_with_one_warning() {
    let home = [
        "O2",
        "G17 G90 G0 X50. Y3.",
        "G0 X20. Y3.",
        "G1 Z-5. F100.",
        "G91 G28 Z0.",
        "M99",
    ];
    let below = [
        "O1",
        "G17 G90 G0 X0. Y0. Z50.",
        "M30",
        "O2",
        "G0 X20. Y3.",
        "G0 X30. Y3.",
        "G91 G28 Z0.",
        "M99",
    ];
    let frame = ["O1", "G17 G90 G0 X20. Y3.", "G68 X0. Y0. R30.", "M99"];
    let turned = ["O1", "G17 G90 G0 X20. Y3.", "G0 B30.", "M99"];
    let warned = |name: &str, program: &[&str], selection, wanted: Option<(i64, &str)>| {
        let answer = run(MILL, name, program, Some(selection));
        assert!(
            !answer.changed.is_empty(),
            "{name} {program:?} {:?}",
            answer.findings
        );
        let rows = answer.findings.iter();
        let rows: Vec<_> = rows
            .filter(|(_, reason, _)| reason == "program-again")
            .collect();
        assert_eq!(
            rows.len(),
            usize::from(wanted.is_some()),
            "{name} {program:?} {rows:?}"
        );
        if let Some((line, text)) = wanted {
            assert_eq!(rows[0].0, line, "{name} {rows:?}");
            assert!(rows[0].2.contains(text), "{name} {rows:?}");
        }
    };
    for name in ["translate", "mirror", "rotate", "add"] {
        warned(name, &below, (5, 6), Some((5, "line 8 (M99) under G91")));
        warned(name, &below, (6, 6), Some((6, "line 8 (M99) under G91")));
        // The program sets its mode itself.
        warned(name, &home, (3, 4), None);
        // Called in the file: the calls say what runs.
        let mut called = below.to_vec();
        called.insert(2, "M98 P2");
        warned(name, &called, (6, 7), None);
        warned(
            name,
            &frame,
            (2, 2),
            Some((2, "line 4 (M99) with G68 still on")),
        );
    }
    for name in ["mirror", "rotate"] {
        warned(
            name,
            &turned,
            (2, 2),
            Some((2, "line 4 (M99) with B turned")),
        );
    }
    // `M99 P2` and a jump back say themselves that the program goes on there.
    for back in ["M99 P2", "GOTO2"] {
        let program = [
            "O1",
            "N1 G17 G90 G0 X0. Y0.",
            "N2 G0 X20. Y3.",
            "G91 G0 Z5.",
            back,
        ];
        for name in ["translate", "mirror", "rotate"] {
            leaves(MILL, name, &program, Some((3, 3)), (3, "jump", "line 5"));
        }
        leaves(
            MILL,
            "add",
            &program,
            Some((3, 3)),
            (3, "other-way", "line 5"),
        );
    }
}

#[test]
fn a_block_left_under_g91_is_not_called_right_where_g90_reaches_it() {
    let program = [
        "O1",
        "G17 G90 G0 X0. Y0. Z50.",
        "IF[#1EQ1]GOTO9",
        "G91",
        "N9 G0 X20. Y3.",
        "M30",
    ];
    for selection in [None, Some((5, 5))] {
        let answer = run(MILL, "add", &program, selection);
        let rows = answer.findings.iter().filter(|(line, _, _)| *line == 5);
        let rows: Vec<_> = rows.collect();
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert_eq!(rows[0].1, "other-way");
        assert!(rows[0].2.contains("line 3 (IF[#1EQ1]GOTO9)"), "{rows:?}");
    }
}

// -- what goes on being changed ---------------------------------------------------------

#[test]
fn plain_programs_with_ways_of_their_own_are_changed() {
    // A loop with the same in force on every pass.
    let program = [
        "O1",
        "G17 G90 G0 X0. Y0. Z5.",
        "WHILE[#1LT3]DO1",
        "G0 X20. Y1. Z3.",
        "G1 X30. Y2. F100.",
        "#1=#1+1",
        "END1",
        "M30",
    ];
    let lines = ["4: G0 X21. Y1. Z3.", "5: G1 X31. Y2. F100."];
    changes(MILL, "translate", &program, Some((4, 5)), &lines);
    changes(MILL, "add", &program, Some((4, 5)), &lines);
    let turned = ["4: G0 X-1. Y20. Z3.", "5: G1 X-2. Y30. F100."];
    changes(MILL, "rotate", &program, Some((4, 5)), &turned);

    // A jump to a block that is not there: the control stops with an alarm, no block is reached.
    let program = [
        "O1",
        "G17 G90 G0 X0. Y0. Z5.",
        "IF[#1GT3]GOTO900",
        "N10 G0 X20. Y1.",
        "M30",
    ];
    changes(
        MILL,
        "translate",
        &program,
        Some((4, 4)),
        &["4: N10 G0 X21. Y1."],
    );
    let program = [
        "BEGIN PGM A MM",
        "L X+0 Y+0 Z+5 R0 FMAX",
        "CALL LBL 7",
        "LBL 71",
        "L X+10 Y+10 R0 FMAX",
        "LBL 0",
        "END PGM A MM",
    ];
    let lines = ["5: L X+11 Y+10 R0 FMAX"];
    changes(KLARTEXT, "translate", &program, Some((5, 5)), &lines);

    // Hole positions in a program that is called with the cycle in force.
    let program = [
        "O1",
        "G17 G90 G0 X0. Y0. Z5.",
        "G81 X0. Y0. Z-10. R2. F100.",
        "M98 P2",
        "G80",
        "M30",
        "O2",
        "G90 X10. Y10.",
        "X20. Y10.",
        "M99",
    ];
    let lines = ["8: G90 X11. Y10.", "9: X21. Y10."];
    changes(MILL, "translate", &program, Some((8, 9)), &lines);
    changes(MILL, "add", &program, Some((8, 9)), &lines);

    // A pattern called with one cycle after the other.
    let program = [
        "BEGIN PGM A MM",
        "TOOL CALL 1 Z S1000",
        "L X+0 Y+0 Z+50 R0 FMAX M3",
        "CYCL DEF 7.0 DATUM SHIFT",
        "CALL LBL 1",
        "TOOL CALL 2 Z S500",
        "L Z+50 R0 FMAX M3",
        "CALL LBL 1",
        "L Z+100 R0 FMAX M30",
        "LBL 1",
        "L X+10 Y+10 R0 FMAX M99",
        "L X+20 Y+10 R0 FMAX M99",
        "LBL 0",
        "END PGM A MM",
    ];
    let lines = ["11: L X+11 Y+10 R0 FMAX M99", "12: L X+21 Y+10 R0 FMAX M99"];
    let program: Vec<&str> = program
        .into_iter()
        .filter(|line| !line.contains("DATUM"))
        .collect();
    let lines = lines.map(|line| {
        let (number, text) = line.split_once(": ").expect("a line");
        format!("{}: {}", number.parse::<i64>().expect("a number") - 1, text)
    });
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    changes(KLARTEXT, "translate", &program, Some((10, 11)), &lines);

    // A skipped stop, a machine code nobody described, a jump past a block without a mode.
    let program = [
        "O1",
        "G17 G90 G0 X0. Y0. Z5.",
        "/M1",
        "M888",
        "IF[#1EQ1]GOTO9",
        "G0 X50. Y5.",
        "N9 G0 X20. Y1. Z3.",
        "M30",
    ];
    changes(
        MILL,
        "translate",
        &program,
        Some((7, 7)),
        &["7: N9 G0 X21. Y1. Z3."],
    );
    changes(
        MILL,
        "add",
        &program,
        None,
        &[
            "2: G17 G90 G0 X1. Y0. Z5.",
            "6: G0 X51. Y5.",
            "7: N9 G0 X21. Y1. Z3.",
        ],
    );
}

#[test]
fn a_macro_called_at_every_position_counts_on_every_way() {
    let program = |end: &'static str| {
        [
            "O1",
            "G17 G90 G0 X0. Y0. Z50.",
            "G66 P9010 A1.",
            end,
            "G67",
            "N9 X20. Y3.",
            "M30",
        ]
    };
    for entry in [MILL, MAZAK] {
        let jump = program("IF[#1EQ1]GOTO9");
        for name in ["translate", "mirror", "rotate"] {
            leaves(entry, name, &jump, Some((6, 6)), (6, "jump", "line 4"));
        }
        let said = (6, "other-way", "the program that G66 calls runs behind");
        leaves(entry, "add", &jump, Some((6, 6)), said);
        for name in ["translate", "mirror", "rotate", "add"] {
            let answer = run(entry, name, &program("M1"), Some((6, 6)));
            assert_eq!(answer.changed.len(), 1, "{name}: {:?}", answer.findings);
        }
    }
}

#[test]
fn a_table_turned_in_machine_coordinates_stands_turned() {
    let program = |turn: &'static str| ["O1", "G17 G90 G0 X0. Y0. Z50.", turn, "G0 X20. Y3."];
    for entry in [MILL, HAAS, MAZAK, BROTHER] {
        let turned = program("G53 G0 B30.");
        for name in ["mirror", "rotate"] {
            leaves(entry, name, &turned, Some((4, 4)), (4, "rotary-word", ""));
        }
        leaves(
            entry,
            "translate",
            &turned,
            Some((4, 4)),
            (4, "rotary-turned", ""),
        );
        leaves(
            entry,
            "add",
            &turned,
            Some((4, 4)),
            (4, "rotary-without-tcp", ""),
        );
        for name in ["translate", "mirror", "rotate", "add"] {
            for back in ["G53 G0 B0.", "G91 G28 B0.\nG90"] {
                let lines: Vec<&str> = program(back).join("\n").leak().split('\n').collect();
                let last = lines.len();
                let answer = run(entry, name, &lines, Some((last, last)));
                assert_eq!(
                    answer.changed.len(),
                    1,
                    "{entry} {name} {back}: {:?}",
                    answer.findings
                );
            }
        }
    }
}

/// The next pass starts where the pass before ended, and the run moves that point too.
#[test]
fn a_distance_in_a_loop_starts_where_the_pass_before_ended() {
    let mill = |start: &'static str, behind: &'static str| {
        [
            "O1",
            start,
            "G91",
            "WHILE[#1LT3]DO1",
            "G0 X20. Y3.",
            behind,
            "END1",
            "M30",
        ]
    };
    let centre = "G17 G90 G0 X0. Y0. Z50.";
    let call = |start: &'static str, call: &'static str| {
        [
            "O1",
            start,
            call,
            "M30",
            "O2",
            "G91 G0 X20. Y3.",
            "G90",
            "M99",
        ]
    };
    let label = [
        "BEGIN PGM A MM",
        "TOOL CALL 1 Z S1000",
        "L X+0 Y+0 Z+50 R0 FMAX",
        "LBL 1",
        "L IX+20 IY+3 R0 FMAX",
        "LBL 0",
        "CALL LBL 1 REP 5",
        "L Z+100 R0 FMAX M30",
        "END PGM A MM",
    ];
    let back = [
        "G17 G90 G0 X0 Y0 Z50",
        "G91",
        "ANF: G0 X20 Y3",
        "R1=R1+1",
        "IF R1<5 GOTOB ANF",
        "M30",
    ];
    for name in ["mirror", "rotate"] {
        let changes = |entry: &str, program: &[&str], selection| {
            let answer = run(entry, name, program, Some(selection));
            let what = format!("{entry} {name} {program:?} {:?}", answer.findings);
            assert_eq!(answer.changed.len(), 1, "{what}");
        };
        changes(MILL, &mill(centre, "#1=#1+1"), (5, 5));
        changes(MILL, &mill(centre, "#1=#1+1"), (4, 7));
        for repeat in ["M98 P2", "M98 P2 L5"] {
            changes(MILL, &call(centre, repeat), (5, 8));
            changes(MILL, &call(centre, repeat), (6, 6));
        }
        changes(KLARTEXT, &label, (5, 5));
        changes(SINUMERIK, &back, (3, 3));
        // The first pass starts beside the line and the centre, another block of the loop moves
        // the tool on, or the text does not say where it goes.
        let off = "G17 G90 G0 X7. Y5. Z50.";
        let said = (5, "selection-start", "");
        leaves(MILL, name, &mill(off, "#1=#1+1"), Some((5, 5)), said);
        for behind in [
            "G0 X1.",
            "G28 X0. Y0.",
            "M98 P9",
            "G81 X1. Y1. Z-3. R2.",
            "/G0 X1.",
        ] {
            leaves(MILL, name, &mill(centre, behind), Some((5, 5)), said);
        }
        let said = (6, "selection-start", "");
        leaves(MILL, name, &call(off, "M98 P2 L5"), Some((6, 6)), said);
    }
    // A block above the selection moves on from the point the pass before ends in.
    let between = [
        "O1",
        centre,
        "N10 G91",
        "G1 X5. F100.",
        "G90 G0 X20. Y3.",
        "IF[#1LT3]GOTO10",
        "M30",
    ];
    let mut inside = between;
    inside[4] = "G91 G2 X4. Y4. R9.";
    for name in ["mirror", "rotate"] {
        leaves(
            MILL,
            name,
            &inside,
            Some((5, 5)),
            (5, "selection-start", ""),
        );
    }
}

/// `FUNCTION POLARKIN` is no code word, and gEdit has no entry for it: the warning comes on every
/// way that leads from it to the selection, as for an unknown `G`.
#[test]
fn an_unknown_keyword_warns_on_every_way_to_the_selection() {
    let word = "FUNCTION POLARKIN AXES X Z C MODE: KEEP POLE: ALLOWED";
    let head = [
        "BEGIN PGM A MM",
        "TOOL CALL 1 Z S1000",
        "L X+0 Y+0 Z+50 R0 FMAX",
    ];
    let program = |lines: &[&'static str]| {
        let mut out = head.to_vec();
        out.extend(lines);
        out.push("END PGM A MM");
        out
    };
    let by_label = program(&["LBL 1", "L X+20 Y+3 R0 FMAX", word, "CALL LBL 1 REP 2"]);
    let by_call = program(&[
        word,
        "CALL LBL 1",
        "L Z+100 R0 FMAX M30",
        "LBL 1",
        "L X+20 Y+3 R0 FMAX",
        "LBL 0",
    ]);
    let above = program(&[word, "L X+20 Y+3 R0 FMAX"]);
    let below = program(&["L X+20 Y+3 R0 FMAX", word, "L X+30 Y+3 R0 FMAX"]);
    let ended = program(&[word, "L Z+100 R0 FMAX M30", "L X+20 Y+3 R0 FMAX"]);
    let known = program(&[
        "LBL 1",
        "L X+20 Y+3 R0 FMAX",
        "FUNCTION RESET TCPM",
        "CALL LBL 1 REP 2",
    ]);
    for name in ["translate", "mirror", "rotate", "add"] {
        let warned = |program: &[&str], line: usize| {
            let answer = run(KLARTEXT, name, program, Some((line, line)));
            let what = format!("{name} {program:?} {:?}", answer.findings);
            assert_eq!(answer.changed.len(), 1, "{what}");
            let row = answer.findings.iter();
            let mut row = row.filter(|(_, reason, _)| reason == "unknown-code-note");
            let text = row.next().map(|(_, _, text)| text.clone());
            assert!(row.next().is_none(), "{what}");
            text.unwrap_or_default()
        };
        assert!(
            warned(&by_label, 5).starts_with("FUNCTION (line 6)"),
            "{name}"
        );
        assert!(
            warned(&by_call, 8).starts_with("FUNCTION (line 4)"),
            "{name}"
        );
        assert!(warned(&above, 5).starts_with("FUNCTION (line 4)"), "{name}");
        assert_eq!(warned(&below, 4), "", "{name}");
        assert_eq!(warned(&ended, 6), "", "{name}");
        assert_eq!(warned(&known, 5), "", "{name}");
    }
}

/// Another way counts where it brings an axis the command changes from another place.
#[test]
fn a_way_that_brings_the_same_height_does_not_refuse_a_shift_in_z() {
    let program = |start: &'static str| {
        [
            "O1",
            start,
            "IF[#1EQ1]GOTO100",
            "G0 X50. Y50.",
            "G1 Z-5. F100.",
            "G0 Z50.",
            "N100 G0 X20. Y3.",
            "G1 Z-3. F100.",
            "G0 Z50.",
            "M30",
        ]
    };
    let answer = run(
        MILL,
        "translate z",
        &program("G17 G90 G0 X0. Y0. Z50."),
        Some((7, 9)),
    );
    let moved = ["7: N100 G0 X20. Y3. Z51.", "8: G1 Z-2. F100.", "9: G0 Z51."];
    assert_eq!(answer.changed, moved, "{:?}", answer.findings);
    // From the block above the label on: the label is in the selection.
    let answer = run(
        MILL,
        "translate z",
        &program("G17 G90 G0 X0. Y0. Z50."),
        Some((8, 9)),
    );
    assert_eq!(answer.changed.len(), 2, "{:?}", answer.findings);
    for start in ["G17 G90 G0 X0. Y0. Z60.", "G17 G90 G0 X0. Y0. Z#5"] {
        let said = (7, "selection-start", "line 3 (IF[#1EQ1]GOTO100)");
        leaves(MILL, "translate z", &program(start), Some((7, 9)), said);
    }
}

/// `Z5.` is a height under `G90` and a distance under `G91`: where the tool stands behind that
/// block depends on the way.
#[test]
fn a_block_above_that_runs_in_both_distance_modes_leaves_the_position_open() {
    let program = [
        "O1",
        "G17 G90 G0 X0. Y0. Z50.",
        "G91 G0 X0.",
        "/G90",
        "G0 X0. Y0. Z5.",
        "G90 G0 X20.",
        "M30",
    ];
    let said = (6, "selection-start", "line 4 (/G90)");
    leaves(MILL, "translate z", &program, Some((6, 6)), said);
    leaves(
        MILL,
        "rotate",
        &program,
        Some((6, 6)),
        (6, "position-unknown", ""),
    );
    let mut plain = program;
    plain[2] = "G90 G0 X0.";
    for name in ["translate z", "rotate"] {
        assert_eq!(run(MILL, name, &plain, Some((6, 6))).changed.len(), 1);
    }
}

/// The way parts above the selection and comes together there again: a jump, a block that may be
/// skipped, a loop that does not run.
#[test]
fn a_position_that_parts_above_the_selection_stays_open() {
    let start = "G17 G90 G0 X0. Y3. Z50.";
    let jump = [
        "O1",
        start,
        "IF[#1EQ1]GOTO5",
        "G0 Y0.",
        "N5 #1=#1+1",
        "G91 G0 X0. Y7.",
        "M30",
    ];
    let skip = ["O1", start, "/G0 Y0.", "#1=#1+1", "G91 G0 X0. Y7.", "M30"];
    let said = |line| (line, "selection-start", "line 3");
    leaves(MILL, "rotate", &jump, Some((6, 6)), said(6));
    leaves(MILL, "rotate", &skip, Some((5, 5)), said(5));
    // Both ways end in the centre.
    for (program, line) in [(&jump[..], 6), (&skip[..], 5)] {
        let mut program = program.to_vec();
        program[1] = "G17 G90 G0 X0. Y0. Z50.";
        let answer = run(MILL, "rotate", &program, Some((line, line)));
        assert_eq!(answer.changed.len(), 1, "{program:?} {:?}", answer.findings);
    }
    let looped = [
        "O1",
        "G17 G90 G0 X7. Y5. Z50.",
        "WHILE[#1LT3]DO1",
        "G1 X20. F9.",
        "END1",
        "G0 Y0.",
        "M30",
    ];
    // Rotate and Mirror write the axis the block leaves out.
    leaves(
        MILL,
        "rotate",
        &looped,
        Some((6, 6)),
        (6, "position-unknown", ""),
    );
    leaves(
        MILL,
        "mirror",
        &looped,
        Some((6, 6)),
        (6, "position-unknown", ""),
    );
}

/// The word Translate adds to a block without the shifted axis holds on every way to it.
#[test]
fn an_added_word_counts_on_every_way_to_the_block() {
    // The called program moves in X before the next pass.
    let called = [
        "O1",
        "G17 G90 G0 X7. Y5. Z50.",
        "WHILE[#1LT3]DO1",
        "G0 Z5.",
        "M98 P3",
        "G1 Z50. F9.",
        "END1",
        "M30",
        "O3",
        "G0 X20. Y0. Z50.",
        "M99",
    ];
    leaves(
        MILL,
        "translate",
        &called,
        Some((4, 4)),
        (4, "selection-start", "line 7 (END1)"),
    );
    let mut plain = called;
    plain[9] = "G0 Y0. Z50.";
    assert_eq!(
        run(MILL, "translate", &plain, Some((4, 4))).changed.len(),
        1
    );
    // The whole loop is selected: its last height counts for the next pass.
    let looped = |height: &'static str| {
        [
            "O1",
            "G17 G90 G0 X0. Y0. Z50.",
            "WHILE[#1LT3]DO1",
            "G4 X2.",
            "G0 X20. Y3.",
            "G1 Z-3. F100.",
            height,
            "END1",
            "M30",
        ]
    };
    let said = (5, "selection-start", "line 8 (END1)");
    leaves(MILL, "translate z", &looped("G0 Z5."), Some((3, 8)), said);
    let answer = run(MILL, "translate z", &looped("G0 Z50."), Some((3, 8)));
    assert_eq!(answer.changed.len(), 3, "{:?}", answer.findings);
}

/// With the skip switch on, a `/` block at the start of a selection does not bring the tool to a
/// point of the run.
#[test]
fn a_block_that_may_be_skipped_does_not_start_a_selection() {
    let program = |second: &'static str| {
        [
            "O1",
            "G17 G90 G0 X30. Y30. Z50.",
            "/G0 X20. Y3.",
            second,
            "M30",
        ]
    };
    for (name, second) in [
        ("translate", "G1 Z-3. F100."),
        ("mirror", "G91 G1 X5. F100."),
        ("rotate", "G91 G1 X5. F100."),
    ] {
        let said = (4, "selection-start", "line 3 (/G0 X20. Y3.)");
        leaves(MILL, name, &program(second), Some((3, 4)), said);
    }
    for name in ["translate", "mirror", "rotate"] {
        // Both run or none, and a block that writes the position itself.
        let answer = run(MILL, name, &program("/G1 Z-3. F100."), Some((3, 4)));
        assert_eq!(answer.changed.len(), 1, "{name} {:?}", answer.findings);
        let answer = run(MILL, name, &program("G1 X5. Y9. F100."), Some((3, 4)));
        assert_eq!(answer.changed.len(), 2, "{name} {:?}", answer.findings);
    }
}

#[test]
fn a_target_that_is_not_there_is_no_way() {
    let commands = ["translate", "mirror", "rotate", "add"];
    let program = [
        "O1",
        "G17 G90 G0 X0. Y0. Z50.",
        "M97 P900",
        "N10 G0 X20. Y3.",
        "M30",
    ];
    let label = |define: &'static str| {
        [
            "G17 G90 G0 X0 Y0 Z50",
            define,
            "IF R1==1 GOTOF NOWHERE",
            "LAST: G0 X20 Y3",
            "M30",
        ]
    };
    for name in commands {
        let answer = run(HAAS, name, &program, Some((4, 4)));
        assert_eq!(answer.changed.len(), 1, "{name}: {:?}", answer.findings);
        let answer = run(SINUMERIK, name, &label("R1=1"), Some((4, 4)));
        assert_eq!(answer.changed.len(), 1, "{name}: {:?}", answer.findings);
    }
    // A text variable the program sets may name any label.
    let variable = label("NOWHERE=\"LAST\"");
    for name in ["translate", "mirror", "rotate"] {
        let said = (4, "jump", "GOTOF NOWHERE");
        leaves(SINUMERIK, name, &variable, Some((4, 4)), said);
    }
}

#[test]
fn a_word_that_only_names_an_axis_turns_nothing() {
    let program = [
        "BEGIN PGM A MM",
        "TOOL CALL 1 Z S1000",
        "L X+0 Y+0 Z+50 R0 FMAX",
        "M138 A C",
        "L X+20 Y+3 R0 FMAX",
        "END PGM A MM",
    ];
    for name in ["translate", "mirror", "rotate", "add"] {
        let answer = run(KLARTEXT, name, &program, Some((5, 5)));
        assert_eq!(answer.changed.len(), 1, "{name}: {:?}", answer.findings);
    }
}

/// Between `G66.1` and `G67` the words of a block are arguments, but its G code takes effect for
/// the blocks behind (B-64694EN, p. 487): under a rotation nobody knows no position is changed.
#[test]
fn a_frame_among_the_arguments_of_a_macro_stays_in_force() {
    let of_a_mill = [
        "G68 X0 Y0 R45.",
        "G51 X0 Y0 P2.",
        "G51.1 X0",
        "G68.2 X0 Y0 Z0 I0 J0 K0",
    ];
    let of_a_lathe = ["G12.1"];
    let mut cases: Vec<(&str, &str)> = Vec::new();
    for entry in [MILL, HAAS, MAZAK] {
        cases.extend(of_a_mill.iter().map(|code| (entry, *code)));
    }
    for entry in [MILL, MAZAK, LATHE, SERIES_T] {
        cases.extend(of_a_lathe.iter().map(|code| (entry, *code)));
    }
    for (entry, code) in cases {
        let turning = entry == LATHE || entry == SERIES_T;
        let (head, position) = match turning {
            true => ("G21 G0 X60. Z50.", "G0 X20. Z7."),
            false => ("G17 G21 G90 G0 X0. Y0.", "G0 X10. Y10."),
        };
        let program = [head, "G66.1 P1", code, "G67", position, "M30"];
        let said = "coordinate ";
        leaves(
            entry,
            "translate",
            &program,
            Some((5, 5)),
            (5, "frame", said),
        );
        leaves(entry, "add", &program, None, (5, "frame", said));
        leaves(entry, "add", &program, Some((5, 5)), (5, "frame", said));
    }
    // Without the code the block is changed.
    let program = [
        "G17 G21 G90 G0 X0. Y0.",
        "G66.1 P1",
        "X1.",
        "G67",
        "G0 X10. Y10.",
        "M30",
    ];
    changes(
        MILL,
        "translate",
        &program,
        Some((5, 5)),
        &["5: G0 X11. Y10."],
    );
}

/// Macro calls nest, and each `G67` ends the last one (B-64694EN, p. 483-484 and 487): behind one
/// `G67` the outer macro still runs, and the words behind an outer `G66.1` are its arguments.
#[test]
fn one_end_of_two_macro_calls_leaves_the_outer_one_in_force() {
    let names = ["translate", "mirror", "rotate"];
    for entry in [MILL, HAAS, MAZAK] {
        for call in ["G66.1", "G66"] {
            let (outer, inner) = (format!("{call} P1"), format!("{call} P2"));
            let head = "G17 G21 G90 G0 X10. Y0. F100.";
            let nested = [
                head,
                &outer,
                &inner,
                "G67",
                "X20. F30.",
                "G67",
                "X40.",
                "M30",
            ];
            for name in names {
                for selection in [None, Some((5, 5))] {
                    let answer = run(entry, name, &nested, selection);
                    let what = format!("{entry} {name} {call} {selection:?}: {:?}", answer.changed);
                    assert!(
                        !answer.changed.iter().any(|t| t.starts_with("5: ")),
                        "{what}"
                    );
                    assert!(answer.findings.iter().any(|(at, ..)| *at == 5), "{what}");
                }
            }
            // A jump over the inner end, and a loop: the walk counts the same calls.
            let skipped = [head, &outer, &inner, "/G67", "G67", "G0 X20.", "M30"];
            for name in names {
                let answer = run(entry, name, &skipped, Some((6, 6)));
                assert!(
                    answer.changed.is_empty(),
                    "{entry} {name}: {:?}",
                    answer.changed
                );
            }
            // Behind the second end the program is a plain one again.
            let answer = run(entry, "translate", &nested, Some((7, 7)));
            assert_eq!(
                answer.changed,
                ["7: X41."],
                "{entry} {call}: {:?}",
                answer.findings
            );
        }
        // Seventeen calls and sixteen ends: one is on, deeper than anybody counts.
        let mut deep = vec!["G17 G21 G90 G0 X10. Y0. F100."];
        deep.extend(["G66.1 P1"; 17]);
        deep.extend(["G67"; 16]);
        deep.extend(["G0 X20.", "M30"]);
        for name in names {
            let answer = run(entry, name, &deep, Some((35, 35)));
            assert!(
                answer.changed.is_empty(),
                "{entry} {name}: {:?}",
                answer.changed
            );
        }
    }
}

/// A macro call that is still on when its block runs again: the walk must come to an end.
#[test]
fn a_macro_call_switched_on_with_every_pass_comes_back() {
    let okuma_mill = "okuma-osp-mill/preset-okuma-real";
    let okuma = "okuma-osp/defaults";
    let head = "G21 G90 G0 X60. Z50.";
    let mut programs: Vec<(&str, Vec<String>, (usize, usize))> = Vec::new();
    let mut add = |entry, lines: &[&str], line| {
        let lines = lines.iter().map(|line| line.to_string()).collect();
        programs.push((entry, lines, (line, line)));
    };
    for (entry, on, off) in [
        (SERIES_T, "G66 P9010 A1.", "G67"),
        (SERIES_T, "G66.1 P9010 A1.", "G67"),
        (SERIES_T, "G130 P9010", "G67"),
        (BROTHER, "G66 P9010 A1.", "G67"),
        (MAZAK, "G130 P9", "G67"),
        (MILL, "G66 P9010 A1.", "G67"),
        (HAAS, "G66 P9010 A1.", "G67"),
        (okuma_mill, "MODIN O2", "MODOUT"),
        (okuma_mill, "G101 X1", "G100"),
        (okuma, "MODIN O2", "MODOUT"),
        (okuma, "G169 X1", "MODOUT"),
    ] {
        let position = "G0 X20. Z7.";
        let skipped = format!("/{off}");
        let (jump, target) = match entry.starts_with("okuma") {
            true => ("IF[V1 LT 3]N10", "N10 G0 X20. Z7."),
            false => ("IF[#1LT3]GOTO10", "N10 G0 X20. Z7."),
        };
        if !entry.starts_with("okuma") {
            add(
                entry,
                &["O1", head, "WHILE[#1LT3]DO1", position, on, "END1", "M30"],
                4,
            );
            add(
                entry,
                &["O1", head, "M98 P2 L3", "M30", "O2", position, on, "M99"],
                6,
            );
            add(entry, &["O1", head, position, on, "M99"], 3);
        }
        add(entry, &["O1", head, target, on, jump, off, "M30"], 3);
        add(
            entry,
            &["O1", head, target, on, position, &skipped, jump, "M30"],
            3,
        );
    }
    for (entry, lines, selection) in &programs {
        let program: Vec<&str> = lines.iter().map(String::as_str).collect();
        for name in ["translate", "mirror", "rotate", "add"] {
            for selection in [None, Some(*selection)] {
                let start = std::time::Instant::now();
                run(entry, name, &program, selection);
                let took = start.elapsed();
                // Milliseconds; without an end of the walk it is minutes, also on a slow machine.
                assert!(took.as_secs() < 60, "{entry} {name} {program:?}: {took:?}");
            }
        }
    }
    // The next pass runs the block under the call.
    let program = [
        "O1",
        head,
        "WHILE[#1LT3]DO1",
        "G0 X20. Z7.",
        "G66 P9010 A1.",
        "END1",
        "M30",
    ];
    for entry in [SERIES_T, BROTHER] {
        leaves(
            entry,
            "translate",
            &program,
            Some((4, 4)),
            (4, "jump", "line 6 (END1)"),
        );
    }
}

/// Every mix of modes behind nine skip marks is another state: the walk stops at its limit,
/// nothing changes and the message says why. How many blocks it reads until then is counted in
/// `in_force.rs`: seconds would say how fast the machine is.
#[test]
fn a_program_beyond_the_limit_of_the_walk_is_left_as_written() {
    let mut program = vec![
        "O1",
        "G17 G90 G0 X0. Y0. Z5. A0. B0. C0.",
        "WHILE[#1LT3]DO1",
        "G0 X20. Y3.",
    ];
    program.extend([
        "/1 G91",
        "/2 G90",
        "/3 G18",
        "/4 G17",
        "/5 G20",
        "/6 G21",
        "/7 G68 X0. Y0. R30.",
        "/8 G69",
        "/9 G43.4 H1",
        "/1 G49",
        "/2 G41 D1",
        "/3 G40",
        "/4 G0 B30.",
        "/5 G0 B0.",
        "/6 G0 A30.",
        "/7 G0 A0.",
        "/8 G0 C30.",
        "/9 G0 C0.",
        "/1 G51.1 X0.",
        "/2 G50.1",
        "/3 G16",
        "/4 G15",
        "/5 G66 P1",
        "/6 G67",
        "/7 G2 X1. Y1. R9.",
        "/8 G1",
        "/9 G81 Z-3. R2.",
        "/1 G80",
    ]);
    program.extend(["END1", "M30"]);
    for (name, reason) in [
        ("translate", "jump"),
        ("mirror", "jump"),
        ("rotate", "jump"),
        ("add", "frame"),
    ] {
        let answer = run(MILL, name, &program, Some((4, 4)));
        assert!(answer.changed.is_empty(), "{name}: {:?}", answer.changed);
        assert_eq!(
            answer.findings[0].1, reason,
            "{name}: {:?}",
            answer.findings
        );
        if name == "mirror" || name == "rotate" {
            let said = "Copy the part you want to change";
            assert!(answer.findings[0].2.contains(said), "{:?}", answer.findings);
        }
    }
}

#[test]
fn a_program_with_too_many_ways_ends_and_says_so() {
    // Every jump goes to a number, and every block between them changes the state.
    let mut lines: Vec<String> = vec!["O1".to_string(), "G17 G90 G0 X0. Y0. Z5.".to_string()];
    for at in 0..400 {
        lines.push(format!("N{} G0 X1. Y1.", 10 + at));
        lines.push(["G90", "G91", "G18", "G17", "G20", "G21", "G43.4", "G49"][at % 8].to_string());
        lines.push(format!("IF[#1EQ{at}]GOTO{}", 10 + (at * 37) % 400));
    }
    lines.push("M30".to_string());
    let program: Vec<&str> = lines.iter().map(String::as_str).collect();
    for name in ["translate", "add"] {
        let answer = run(MILL, name, &program, None);
        assert!(!answer.findings.is_empty());
    }
}

/// Mirror and Rotate do not move the point where the lines above a selection leave the tool, so a
/// selection cannot start with a move along Z at that point.
#[test]
fn a_selection_that_starts_along_z_at_an_unmoved_point_is_refused() {
    let plunge = [
        "G17 G90 G0 X30. Y10. Z50.",
        "G1 Z-5. F100.",
        "X50.",
        "Y40.",
        "G0 Z50.",
        "M30",
    ];
    let klartext = [
        "BEGIN PGM A MM",
        "TOOL CALL 1 Z S3000",
        "L X+30 Y+10 R0 FMAX",
        "L Z+50 R0 FMAX",
        "L Z-5 F100",
        "L X+50",
        "L Y+40",
        "END PGM A MM",
    ];
    let cycle = [
        "G17 G90 G0 X30. Y10. Z50.",
        "G81 Z-10. R2. F100.",
        "X50. Y40.",
        "G80",
        "M30",
    ];
    // The way up does no harm, the way down behind it does.
    let up = [
        "G17 G90 G0 X30. Y10. Z5.",
        "G0 Z50.",
        "G1 Z-5. F100.",
        "X50. Y40.",
        "M30",
    ];
    for name in ["mirror", "rotate"] {
        for (entry, program, selection, line, from) in [
            (
                MILL,
                &plunge[..],
                (2, 5),
                2,
                "line 1 (G17 G90 G0 X30. Y10. Z50.)",
            ),
            (HAAS, &plunge[..], (2, 5), 2, "line 1 ("),
            (MAZAK, &plunge[..], (2, 5), 2, "line 1 ("),
            (BROTHER, &plunge[..], (2, 5), 2, "line 1 ("),
            (SINUMERIK, &plunge[..], (2, 5), 2, "line 1 ("),
            (
                KLARTEXT,
                &klartext[..],
                (5, 7),
                5,
                "line 3 (L X+30 Y+10 R0 FMAX)",
            ),
            (MILL, &cycle[..], (2, 4), 2, "line 1 ("),
            (MILL, &up[..], (2, 4), 3, "line 1 ("),
        ] {
            leaves(
                entry,
                name,
                program,
                Some(selection),
                (line, "selection-start", from),
            );
        }
    }
}

#[test]
fn a_selection_that_starts_along_z_where_the_point_stays_is_changed() {
    let on_the_line = ["G17 G90 G0 X0. Y0. Z50.", "G1 Z-5. F100.", "X50.", "M30"];
    let mirrored = run(MILL, "mirror", &on_the_line, Some((2, 3)));
    assert_eq!(mirrored.changed, ["3: X-50."], "{:?}", mirrored.findings);
    let turned = run(MILL, "rotate", &on_the_line, Some((2, 3)));
    assert_eq!(turned.changed, ["3: X0. Y50."], "{:?}", turned.findings);
    // Up at the old point, then a move to a new one.
    let up = ["G17 G90 G0 X30. Y10. Z5.", "G0 Z50.", "X50. Y40.", "M30"];
    let turned = run(MILL, "rotate", &up, Some((2, 3)));
    assert_eq!(turned.changed, ["3: X-40. Y50."], "{:?}", turned.findings);
    // A cycle that stores its values and drills nothing.
    let stored = [
        "G17 G90 G0 X30. Y10. Z50.",
        "G81 Z-10. R2. F100. K0",
        "X50. Y40.",
        "G80",
        "M30",
    ];
    let turned = run(MILL, "rotate", &stored, Some((2, 4)));
    assert_eq!(turned.changed, ["3: X-40. Y50."], "{:?}", turned.findings);
    // The whole program moves the point too.
    let whole = run(MILL, "rotate", &on_the_line, None);
    assert_eq!(whole.changed.len(), 1, "{:?}", whole.findings);
}

#[test]
fn a_plunge_that_gets_a_word_of_the_plane_is_named() {
    let program = ["G17 G90 G0 X30. Y10. Z50.", "G1 Z-5. F100.", "X50.", "M30"];
    let answer = run(MILL, "translate", &program, Some((2, 3)));
    assert_eq!(answer.changed, ["2: G1 X31. Z-5. F100.", "3: X51."]);
    let said = answer.findings.iter().find(|f| f.1 == "sideways");
    let said = said.expect("a warning");
    assert_eq!(said.0, 2);
    assert!(
        said.2.contains("line 1 (G17 G90 G0 X30. Y10. Z50.)"),
        "{}",
        said.2
    );
    let plane = ["G17 G90 G0 X30. Y10. Z50.", "G1 Y20. F100.", "M30"];
    let answer = run(MILL, "translate", &plane, Some((2, 2)));
    assert_eq!(answer.changed, ["2: G1 X31. Y20. F100."]);
    assert!(answer.findings.iter().all(|f| f.1 != "sideways"));
}

/// The first move behind a selection can take a value from its end, and that end has moved.
#[test]
fn the_first_move_behind_a_selection_that_takes_its_end_is_named() {
    let program = |behind: &[&'static str]| {
        let mut out = vec!["G17 G90 G0 X30. Y10. Z50.", "X50. Y20."];
        out.extend(behind);
        out.push("M30");
        out
    };
    let warned = |entry: &str, name: &str, lines: &[&str]| {
        let answer = run(entry, name, lines, Some((1, 2)));
        assert!(!answer.changed.is_empty(), "{name}: {:?}", answer.findings);
        let said = answer.findings.iter().find(|f| f.1 == "move-behind");
        said.map(|(line, _, text)| (*line, text.clone()))
    };
    for (name, lines, line, says) in [
        ("rotate", program(&["G1 X10. F100."]), 3, "writes no Y"),
        ("mirror", program(&["G1 Y10. F100."]), 3, "writes no X"),
        ("translate", program(&["G1 Y10. F100."]), 3, "writes no X"),
        (
            "rotate",
            program(&["G1 Z-5. F100.", "Y3."]),
            4,
            "writes no X",
        ),
        (
            "translate",
            program(&["G91 G1 X10. F100."]),
            3,
            "counts from",
        ),
        (
            "mirror",
            program(&["G2 X10. Y5. R30. F100."]),
            3,
            "counts from",
        ),
        (
            "rotate",
            program(&["/G0 X1. Y1.", "G0 X3."]),
            4,
            "writes no Y",
        ),
    ] {
        let (at, text) = warned(MILL, name, &lines).unwrap_or_else(|| panic!("{name} {lines:?}"));
        assert_eq!(at, line, "{name}: {text}");
        assert!(text.contains(says), "{name}: {text}");
    }
    for (name, lines) in [
        ("rotate", program(&["G1 X10. Y5. F100.", "X3."])),
        ("mirror", program(&["G1 X10. F100."])),
        ("translate", program(&["G1 X10. F100."])),
        ("rotate", program(&["GOTO 9", "X3.", "N9 G0 X1. Y1."])),
        ("rotate", program(&["G91 G28 X0. Y0.", "G90 G0 X3."])),
        (
            "rotate",
            vec!["G17 G90 G0 X30. Y10. Z50.", "X0. Y0.", "X3."],
        ),
    ] {
        assert_eq!(warned(MILL, name, &lines), None, "{name} {lines:?}");
    }
    // On a lathe the plane is Z and X.
    let turning = ["G18 G90 G0 X30. Z5.", "G1 Z-20. F.1", "X40.", "M30"];
    let said = warned(LATHE, "translate z", &turning);
    assert!(said.is_some_and(|(line, _)| line == 3));
}

/// Behind a retract that gEdit does not follow the tool is not at the last Z of the program.
#[test]
fn no_z_is_added_behind_a_retract_above_the_selection() {
    let iso = ["G17 G90 G0 X0. Y0. Z50.", "", "G0 X9. Y9.", "G0 Z5.", "M30"];
    let klartext = [
        "TOOL CALL 1 Z S3000\nL X+0 Y+0 Z+50 R0 FMAX",
        "",
        "L X+9 Y+9 R0 FMAX",
        "L Z+5 R0 FMAX",
        "M30",
    ];
    let program = |entry: &str, retract: &'static str| -> Vec<&'static str> {
        let mut lines = if entry == KLARTEXT { klartext } else { iso };
        lines[1] = retract;
        lines.iter().flat_map(|line| line.split('\n')).collect()
    };
    let swivel = "CYCLE800(1,\"T\",0,57,0,0,0,0,0,0,0,0,0,-1)";
    for (entry, retract) in [
        (BROTHER, "T2 M6"),
        (BROTHER, "G100 T2"),
        (BROTHER, "G30 P2"),
        (MILL, "G91 G28\nG90"),
        (HAAS, "G28"),
        (MAZAK, "G30 P2"),
        (KLARTEXT, "L M140 MB MAX"),
        (KLARTEXT, "PLANE RESET TURN MB MAX FMAX"),
        (SINUMERIK, "G74 Z1=0"),
        (SINUMERIK, "G75 X1=0 Z1=0 FP=2"),
        (SINUMERIK, swivel),
    ] {
        let lines = program(entry, retract);
        let to = lines.len() - 1;
        let answer = run(entry, "translate z", &lines, Some((to - 1, to)));
        assert_eq!(answer.changed.len(), 1, "{retract}: {:?}", answer.findings);
        assert!(answer.changed[0].starts_with(&to.to_string()), "{retract}");
        // The retract may stand in the selection, above its first move.
        let answer = run(entry, "translate z", &lines, Some((to - 2, to)));
        assert_eq!(answer.changed.len(), 1, "{retract}: {:?}", answer.findings);
    }
    // Nothing that takes Z away: the word is added as before.
    let still = "CYCLE800(0,\"T\",0,57,0,0,0,0,0,0,0,0,0,-1)";
    for (entry, block) in [
        (MILL, "G91 G28 X0. Y0.\nG90"),
        (MILL, "G53"),
        (SINUMERIK, "G74 X1=0 Y1=0"),
        (SINUMERIK, still),
        (KLARTEXT, "PLANE RESET STAY"),
    ] {
        let lines = program(entry, block);
        let to = lines.len() - 1;
        let answer = run(entry, "translate z", &lines, Some((to - 1, to)));
        assert_eq!(answer.changed.len(), 2, "{block}: {:?}", answer.findings);
    }
    // Up to the machine, or to a variable: the row names the line.
    let open = "CYCLE800(R1,\"T\",0,57,0,0,0,0,0,0,0,0,0,-1)";
    for (entry, block) in [(MILL, "T2 M6"), (HAAS, "G37"), (SINUMERIK, open)] {
        let lines = program(entry, block);
        let answer = run(entry, "translate z", &lines, Some((3, 4)));
        assert!(answer.changed.is_empty(), "{block}");
        assert!(
            answer.findings[0].2.contains("behind line 2 ("),
            "{:?}",
            answer.findings
        );
    }
    let lines = [
        "G17 G90 G0 X0. Y0. Z50.",
        "T2 M6",
        "G91 G0 Z-5.",
        "G90 G0 Z5.",
        "M30",
    ];
    let expected = (3, "selection-start", "behind line 2 (T2 M6)");
    leaves(BROTHER, "translate z", &lines, Some((3, 4)), expected);
}

const OKUMA_MILL: &str = "okuma-osp-mill/preset-okuma-real";

/// `G54 G0 X5. Y5.` / `G55` / `G0 X20.` turned by 90 degrees took its other word from the point
/// under `G54`.
#[test]
fn a_word_under_another_zero_point_is_no_position_for_rotate() {
    let start = "G17 G90 G54 G0 X5. Y5. Z50.";
    let tool = "TOOL CALL 1 Z S3000\nL X+5 Y+5 Z+50 R0 FMAX";
    let datum = "CYCL DEF 247 DATUM SETTING Q339=2";
    for (entry, above, change, block) in [
        (MILL, start, "G55", "G0 X20."),
        (MILL, start, "G54.1 P1", "G0 X20."),
        (HAAS, start, "G154 P3", "G0 X20."),
        (HAAS, start, "G110", "G0 X20."),
        (MAZAK, start, "G54.1 P2", "G0 X20."),
        (BROTHER, start, "G54.1 P2", "G0 X20."),
        (SINUMERIK, start, "G55", "G0 X20"),
        (SINUMERIK, start, "G500", "G0 X20"),
        (SINUMERIK, start, "G505", "G0 X20"),
        (
            OKUMA_MILL,
            "G17 G90 G15 H1\nG0 X5. Y5. Z50.",
            "G15 H2",
            "G0 X20.",
        ),
        (KLARTEXT, tool, datum, "L X+20 R0 FMAX"),
    ] {
        let text = format!("{above}\n{change}\n{block}\nM30");
        let lines: Vec<&str> = text.lines().collect();
        let at = lines.len() - 1;
        let named = format!("line {} ({change}) sets the zero point", at - 1);
        let expected = (at as i64, "position-unknown", named.as_str());
        leaves(entry, "rotate", &lines, None, expected);
        leaves(entry, "rotate", &lines, Some((at, at)), expected);
    }
    // The change in the block itself, and a plunge at the point under the old zero point.
    let expected = (2, "position-unknown", "line 2 (G55 G0 X20.)");
    leaves(
        MILL,
        "rotate",
        &[start, "G55 G0 X20.", "M30"],
        None,
        expected,
    );
    let lines = [start, "G55", "G1 Z-5. F100.", "G0 X20. Y1.", "M30"];
    let expected = (3, "position-unknown", "line 2 (G55)");
    leaves(MILL, "rotate", &lines, None, expected);
}

#[test]
fn a_block_that_needs_no_word_of_the_old_zero_point_is_turned_as_before() {
    let start = "G17 G90 G54 G0 X5. Y5. Z50.";
    let changed = |name: &str, lines: &[&str]| run(MILL, name, lines, None).changed;
    // Both words.
    let lines = [start, "G55", "G43 H1 Z50.", "G0 X20. Y1.", "X3.", "M30"];
    let expected = [
        "1: G17 G90 G54 G0 X-5. Y5. Z50.",
        "4: G0 X-1. Y20.",
        "5: X-1. Y3.",
    ];
    assert_eq!(changed("rotate", &lines), expected);
    // The same zero point once more is no change.
    let lines = [start, "G54", "G0 X20.", "M30"];
    let expected = ["1: G17 G90 G54 G0 X-5. Y5. Z50.", "3: G0 X-5. Y20."];
    assert_eq!(changed("rotate", &lines), expected);
    // A mirror needs no more than the word the block writes.
    let lines = [start, "G55", "G0 X20.", "M30"];
    let expected = ["1: G17 G90 G54 G0 X-5. Y5. Z50.", "3: G0 X-20."];
    assert_eq!(changed("mirror", &lines), expected);
    // Translate moves every point by the same way, under every zero point.
    let expected = ["1: G17 G90 G54 G0 X6. Y5. Z50.", "3: G0 X21."];
    assert_eq!(changed("translate", &lines), expected);
}

/// The moves behind the plunge write no X: the run changed no word and said "no word needed a
/// change", although the whole contour stands at the unmirrored X5.
#[test]
fn a_contour_behind_a_plunge_is_not_left_unmirrored() {
    let start = "G17 G90 G0 X5. Y5. Z50.";
    let lines = [start, "G1 Z-3. F100.", "Y20.", "G0 Z50.", "M30"];
    let expected = (2, "selection-start", "where line 1 (");
    leaves(MILL, "mirror", &lines, Some((2, 4)), expected);
    let lines = [start, "G1 Z-3. F100.", "/X0. Y0.", "Y20.", "M30"];
    leaves(MILL, "mirror", &lines, Some((2, 4)), expected);
    // `Z2.` goes down where the `/` block is left out.
    let lines = [start, "/G0 Z-5.", "G1 Z2. F100.", "X20. Y3.", "M30"];
    let expected = (3, "selection-start", "where line 1 (");
    leaves(MILL, "mirror", &lines, Some((3, 4)), expected);
    let lines = [start, "/G1 Z-5. F100.", "G0 Z50.", "X20. Y3.", "M30"];
    let answer = run(MILL, "mirror", &lines, Some((3, 4)));
    assert_eq!(answer.changed, ["4: X-20. Y3."], "{:?}", answer.findings);
    let lines = [start, "G1 Z-3. F100.", "G0 Z50.", "M30"];
    let answer = run(MILL, "mirror", &lines, Some((2, 3)));
    assert!(answer.findings.is_empty(), "{:?}", answer.findings);
}

/// The number of the datum stands behind `Q339`, not in a word.
#[test]
fn two_datums_of_one_cycle_are_two_zero_points() {
    let program = |first: &str, second: &str| {
        [
            "TOOL CALL 1 Z S3000".to_string(),
            format!("CYCL DEF 247 DATUM SETTING Q339={first}"),
            "L X+5 Y+0 Z+50 R0 FMAX".to_string(),
            format!("CYCL DEF 247 DATUM SETTING Q339={second}"),
            "L Y+3 R0 FMAX".to_string(),
            "M30".to_string(),
        ]
    };
    for (first, second) in [("1", "2"), ("Q5", "Q5")] {
        let lines = program(first, second);
        let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
        let expected = (5, "position-unknown", "line 4 (CYCL DEF 247");
        leaves(KLARTEXT, "rotate", &lines, None, expected);
        leaves(KLARTEXT, "mirror", &lines, None, expected);
    }
    let lines = program("+2 ;DATUM NUMBER", "+2 ;DATUM NUMBER");
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    let answer = run(KLARTEXT, "rotate", &lines, None);
    let expected = ["3: L X+0 Y+5 Z+50 R0 FMAX", "5: L X-3 Y+5 R0 FMAX"];
    assert_eq!(answer.changed, expected, "{:?}", answer.findings);
}

#[test]
fn a_word_under_another_zero_point_is_no_position_for_mirror() {
    let start = "G17 G90 G54 G0 X5. Y5. Z50.";
    for change in ["G55", "G52 X10. Y0.", "G92 X10.", "G10 L2 P1 X10. Y0."] {
        let lines = [start, change, "G0 Y20.", "X3.", "M30"];
        let named = format!("line 2 ({change}) sets the zero point");
        let expected = (3, "position-unknown", named.as_str());
        leaves(MILL, "mirror", &lines, Some((3, 4)), expected);
    }
    for block in [
        "G0 Y20.",
        "G1 Z-5. F100.",
        "G2 X20. Y1. R30. F100.",
        "G91 G1 X20. F100.",
        "G81 Z-5. R2. F100.",
    ] {
        let lines = [start, "G55", block, "G90 G0 X50. Y1.", "M30"];
        let expected = (3, "position-unknown", "line 2 (G55)");
        leaves(MILL, "mirror", &lines, None, expected);
    }
    // On a lathe the mirror needs Z.
    let lines = [
        "G54 G0 X30. Z5.",
        "G55",
        "G1 X20. F.1",
        "G0 X30. Z1.",
        "M30",
    ];
    let expected = (3, "position-unknown", "line 2 (G55)");
    leaves(SERIES_T, "mirror", &lines, None, expected);
    // A pole above the change.
    let lines = [
        "TOOL CALL 1 Z S3000",
        "L X+5 Y+5 Z+50 R0 FMAX",
        "CC X+0 Y+0",
        "CYCL DEF 247 DATUM SETTING Q339=2",
        "LP PR+10 PA+30 R0 FMAX",
        "M30",
    ];
    let expected = (5, "position-unknown", "the pole of this block stands above");
    leaves(KLARTEXT, "mirror", &lines, None, expected);
    leaves(KLARTEXT, "rotate", &lines, None, expected);
}

/// `[G0 Y20.` behind `G0 X#1` runs at the X the lines above leave, which nobody can mirror (5a-34).
#[test]
fn a_first_move_at_a_mirrored_axis_nobody_knows_is_refused() {
    let start = "G17 G90 G54 G0 X5. Y5. Z50.";
    let refused = |entry: &str, above: &[&str], first: &str, x: &str| {
        let mut lines = above.to_vec();
        lines.extend([first, x]);
        let at = above.len() + 1;
        let expected = (at as i64, "position-unknown", "");
        for name in ["mirror", "rotate"] {
            leaves(entry, name, &lines, Some((at, at + 1)), expected);
        }
    };
    for entry in [MILL, HAAS, MAZAK, BROTHER] {
        refused(entry, &[start, "G0 X#1 Y5."], "G0 Y20.", "X3.");
        refused(entry, &[start, "M98 P100"], "G0 Y20.", "X3.");
        refused(entry, &[start, "G0 X#1 Y5."], "G1 Y20. F100.", "X3.");
        refused(
            entry,
            &[start, "G0 X#1 Y5."],
            "G81 Y20. Z-5. R2. F100.",
            "X3.",
        );
    }
    refused(
        OKUMA_MILL,
        &["G17 G90 G0 X5. Y5. Z50.", "G0 X=V1"],
        "G0 Y20.",
        "X3.",
    );
    refused(
        SINUMERIK,
        &["G17 G90 G54 G0 X5 Y5 Z50", "G0 X=R1"],
        "G0 Y20",
        "X3",
    );
    let above = [
        "TOOL CALL 1 Z S3000",
        "L X+5 Y+5 Z+50 R0 FMAX",
        "L X+Q1 R0 FMAX",
    ];
    refused(KLARTEXT, &above, "L Y+20 R0 FMAX", "L X+3");

    // The mirrored axis is written, or it is the other one that nobody knows.
    let lines = [start, "G0 X#1 Y5.", "G0 X4. Y20.", "X3."];
    changes(
        MILL,
        "mirror",
        &lines,
        Some((3, 4)),
        &["3: G0 X-4. Y20.", "4: X-3."],
    );
    let lines = [start, "G0 X5. Y#1", "G0 X4.", "Y3."];
    changes(MILL, "mirror", &lines, Some((3, 4)), &["3: G0 X-4."]);
    // At home, or at a place of the machine, the tool stands at no point of the part.
    for home in ["G28 X0. Y0.", "G91 G28 X0. Y0.", "G53 G0 X0. Y0."] {
        let lines = [start, home, "G90 G0 Y20.", "X3."];
        changes(MILL, "mirror", &lines, Some((3, 4)), &["4: X-3."]);
        let answer = run(MILL, "mirror", &lines, Some((3, 4)));
        let said = |(_, reason, _): &(i64, String, String)| reason == "start-unwritten";
        assert!(!answer.findings.iter().any(said), "{:?}", answer.findings);
    }
    // A subprogram alone in its file: nothing says where the call leaves the tool.
    let lines = ["O2", "G90 G17 G0 Y20.", "X3.", "M99"];
    let answer = run(MILL, "mirror", &lines, Some((2, 3)));
    assert_eq!(answer.changed, ["3: X-3."]);
    let rows: Vec<_> = answer
        .findings
        .iter()
        .map(|row| (row.0, row.1.as_str()))
        .collect();
    assert!(rows.contains(&(2, "start-unwritten")), "{rows:?}");
    // The return of the program above says nothing for the next one.
    let lines = [start, "G28 X0. Y0.", "M30", "O2", "G0 Y20.", "X3.", "M99"];
    leaves(
        MILL,
        "mirror",
        &lines,
        Some((5, 6)),
        (5, "position-unknown", ""),
    );
    // The end of a distance from a point nobody knows.
    let lines = [start, "G0 X#1", "G91 G1 X10. F100.", "G90 Y5.", "X50. Y2."];
    leaves(
        MILL,
        "mirror",
        &lines,
        Some((4, 5)),
        (4, "position-unknown", ""),
    );
}

/// `/G0 X5.` behind `G55`, passed over, leaves the tool at the X5 of `G54`: the numbers are the
/// same, the places are not.
#[test]
fn a_skipped_word_behind_a_new_zero_point_is_not_the_old_position() {
    let start = "G17 G90 G54 G0 X5. Y5. Z50.";
    for (name, word) in [("translate", "/G0 X5."), ("translate z", "/G0 Z50.")] {
        for change in ["G55", "G54.1 P2", "G52 X0. Z3."] {
            let lines = [start, change, word, "G0 Y7.", "M30"];
            let named = format!("line 3 ({word})");
            let expected = (4, "selection-start", named.as_str());
            leaves(MILL, name, &lines, Some((4, 4)), expected);
        }
        // Without the new zero point, or with a block that always runs, the word is added.
        for lines in [
            [start, "G4 P1", word, "G0 Y7.", "M30"],
            [start, "G55", &word[1..], "G0 Y7.", "M30"],
        ] {
            let answer = run(MILL, name, &lines, Some((4, 4)));
            assert_eq!(answer.changed.len(), 1, "{:?}", answer.findings);
        }
    }
}

/// A cycle or a called program behind the retract has moved Z since: the tool is not up there any
/// longer, and the first cut stayed at the old height without a word.
#[test]
fn a_cycle_or_a_call_ends_the_retract_above_a_selection() {
    let mill = "G17 G90 G54 G0 X0. Y7. Z50.";
    let hole = "G99 G81 X20. Y7. Z-5. R2. F100.\nG80";
    let cut = "G1 X0. Y20. F200.\nZ-5.\nX30.\nM30";
    let tool = "TOOL CALL 1 Z S3000\nL X+0 Y+7 Z+50 R0 FMAX";
    let line = "L X+0 Y+20 F200\nL Z-5\nL X+30\nM30";
    let drill =
        "CYCL DEF 200 DRILLING Q200=2 Q201=-5 Q206=150 Q202=5 Q210=0 Q203=+0 Q204=50 Q211=0\n\
                 L M140 MB MAX\nL X+5 Y+5 R0 FMAX M99";
    let cases = [
        (BROTHER, format!("{mill}\nT2 M6\n{hole}"), cut),
        (BROTHER, format!("{mill}\nG100 T2\n{hole}"), cut),
        (BROTHER, format!("{mill}\nG100 T2\nM98 P2"), cut),
        (BROTHER, format!("{mill}\nT2 M6\n/{hole}"), cut),
        (MILL, format!("{mill}\nG30 P2\n{hole}"), cut),
        (
            SINUMERIK,
            format!("{mill}\nG74 Z1=0\nG0 X5 Y5\nCYCLE81(10,0,2,-5)"),
            cut,
        ),
        (KLARTEXT, format!("{tool}\n{drill}"), line),
        (KLARTEXT, format!("{tool}\nL M140 MB MAX\nCALL LBL 2"), line),
        // `M99` without a cycle in the lines above.
        (
            KLARTEXT,
            format!("{tool}\nL M140 MB MAX\nL X+5 Y+5 R0 FMAX M99"),
            line,
        ),
    ];
    for (entry, above, below) in cases {
        let first = above.lines().count() as i64 + 1;
        let text = format!("{above}\n{below}");
        let lines: Vec<&str> = text.lines().collect();
        let expected = (first, "selection-start", "");
        leaves(
            entry,
            "translate z",
            &lines,
            Some((first as usize, first as usize + 2)),
            expected,
        );
    }
}

/// One tool, selected from its change to the next: a rapid move to a safe height, a retract or a
/// rise in front of the first X and Y is no plunge.
#[test]
fn a_rapid_move_along_z_in_front_of_the_first_point_is_no_plunge() {
    let mill = "G17 G90 G54 G0 X5. Y5. Z50.\nG1 Z-5. F100.\nX50.";
    let tool = "TOOL CALL 1 Z S3000\nL X+5 Y+5 Z+50 R0 FMAX\nL Z-5 F100\nL X+50";
    let hole = "G17 G90 G54 G0 X5. Y5. Z50.\nG98 G81 X30. Y7. Z-5. R2. F100.\nX50.\nG80";
    let next = "TOOL CALL 2 Z S1\nL Z+100 R0 FMAX\nL X+60 Y+40 FMAX\nL Z-5 F100\nL X+70";
    let from_change = "T2 M6\nG43 H2 Z50.\nG0 X60. Y40.\nG1 Z-5. F100.\nX70.";
    let from_home = "G91 G28 Z0.\nT2 M6\nG90 G54\nG43 H2 Z50.\nG0 X60. Y40.\nG1 Z-5. F100.";
    let from_retract = "G0 Z50. M9\nG91 G28 Z0.\nG90\nT2 M6\nG54\nG0 X60. Y40.\nG43 H2 Z5.";
    let drill =
        "CYCL DEF 200 DRILLING Q200=2 Q201=-5 Q206=150 Q202=5 Q210=0 Q203=+0 Q204=50 Q211=0";
    let cases = [
        (MILL, format!("{mill}\nG0 Z100."), from_change),
        (MILL, format!("{mill}\nG0 Z100."), from_home),
        (MILL, hole.to_string(), from_retract),
        (
            MILL,
            "G17 G90 G54 G0 X30. Y7.".to_string(),
            "G91 G0 Z10.\nG90 X50. Y40.",
        ),
        (
            MILL,
            "G17 G90 G54 G0 X5. Y5. Z50.\nG1 Z-5. F100.".to_string(),
            "G1 Z5.\nG0 X60. Y40.",
        ),
        // A distance up from a height the text does not give.
        (
            MILL,
            "G17 G90 G54 G0 X5. Y5.".to_string(),
            "G91 G1 Z50. F100.\nG90 G0 X60. Y40.",
        ),
        (KLARTEXT, format!("{tool}\nL Z+250 FMAX"), next),
        (KLARTEXT, format!("{tool}\nL Z-1 R0 FMAX M91"), next),
        (KLARTEXT, format!("{tool}\nL M140 MB MAX"), next),
        (
            KLARTEXT,
            format!("TOOL CALL 1 Z S3000\n{drill}\nL X+50 Y+5 R0 FMAX M99"),
            "L Z+100 R0 FMAX\nL X+60 Y+40 FMAX\nL Z-5 F100",
        ),
        (
            SINUMERIK,
            format!("{mill}\nG0 Z250"),
            "T2 M6\nG54 D1\nG0 Z100\nX60 Y40\nG1 Z-5 F100",
        ),
        (
            SINUMERIK,
            "G17 G90 G54 G0 X5 Y5 Z50\nCYCLE81(10,0,2,-5)".to_string(),
            "G0 Z100\nT2 M6\nX60 Y40\nG1 Z-5 F100",
        ),
    ];
    for (entry, above, selected) in cases {
        let first = above.lines().count() + 1;
        let last = first + selected.lines().count() - 1;
        let text = format!("{above}\n{selected}\nM30");
        let lines: Vec<&str> = text.lines().collect();
        for name in ["mirror", "rotate"] {
            let answer = run(entry, name, &lines, Some((first, last)));
            assert!(
                !answer.changed.is_empty(),
                "{entry} {name} {above}: {:?}",
                answer.findings
            );
        }
    }
    let fixtures = [
        ("nc/fanuc/f08-tapping.MIN", MILL, 14, 22),
        ("nc/heidenhain/h04-cycle-feeds.h", KLARTEXT, 32, 41),
        ("nc/heidenhain/h04-cycle-feeds.h", KLARTEXT, 42, 51),
    ];
    for (file, entry, from, to) in fixtures {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let path = root.join("../../../tests/fixtures").join(file);
        let text = std::fs::read_to_string(&path).expect("the fixture");
        let lines: Vec<&str> = text.lines().collect();
        for name in ["mirror", "rotate"] {
            let answer = run(entry, name, &lines, Some((from, to)));
            assert!(!answer.changed.is_empty(), "{file}: {:?}", answer.findings);
        }
    }
}

/// The row names the line above only where a selection can start there: a rapid move of the same
/// tool. Else the last cut of the tool before would be turned as well.
#[test]
fn a_plunge_names_the_line_to_start_at_only_where_one_can_start_there() {
    let start = "G17 G90 G54 G0 X5. Y5. Z50.";
    let lines = [start, "G0 Z5.", "G1 Z-5. F100.", "X50.", "M30"];
    let expected = (
        3,
        "selection-start",
        "where line 1 (G17 G90 G54 G0 X5. Y5. Z50.)",
    );
    leaves(MILL, "rotate", &lines, Some((2, 4)), expected);
    let write = "Write X and Y in a move of its own in front of the plunge";
    for (lines, from) in [
        (
            vec![
                start,
                "G0 Z100.",
                "T2 M6",
                "G43 H2 Z50.",
                "G1 Z-5. F100.",
                "X60.",
                "M30",
            ],
            5,
        ),
        (vec![start, "G1 X50. F100.", "Z-5.", "X60.", "M30"], 3),
    ] {
        for name in ["mirror", "rotate"] {
            let answer = run(MILL, name, &lines, Some((from, from + 1)));
            let rows: Vec<&String> = answer.findings.iter().map(|(_, _, text)| text).collect();
            assert!(rows[0].contains(write), "{rows:?}");
            assert!(!rows[0].contains("line "), "{rows:?}");
            assert!(answer.changed.is_empty());
        }
    }
}

/// `MB+50` is a distance from the height above, and so is `G91 G0 Z-100.` behind a tool change.
#[test]
fn a_retract_by_a_distance_refuses_the_first_move_without_z() {
    let tool = "TOOL CALL 1 Z S3000\nL X+0 Y+7 Z+50 R0 FMAX";
    let line = "L X+0 Y+20 F200\nL Z-5\nL X+30\nM30";
    let mill = "G17 G90 G54 G0 X0. Y7. Z50.";
    let cut = "G1 X0. Y20. F200.\nZ-5.\nX30.\nM30";
    let swivel = "CYCLE800(5,\"T\",0,57,0,0,0,0,0,0,0,0,0,-1)";
    for (entry, start, above, below) in [
        (KLARTEXT, tool, "L M140 MB+50", line),
        (KLARTEXT, tool, "L M140 MB Q1", line),
        (KLARTEXT, tool, "PLANE RESET TURN MB50 FMAX", line),
        (BROTHER, mill, "G100 T2\nG91 G0 Z-100.\nG90", cut),
        (SINUMERIK, mill, swivel, cut),
    ] {
        let retract = above.lines().next().unwrap_or_default();
        let named = format!("behind line {} ({retract})", start.lines().count() + 1);
        let text = format!("{start}\n{above}\n{below}");
        let lines: Vec<&str> = text.lines().collect();
        let to = lines.len() - 1;
        let expected = (to as i64 - 2, "selection-start", named.as_str());
        leaves(entry, "translate z", &lines, Some((to - 2, to)), expected);
    }
    // With a Z of the selection in front of it, nothing above counts.
    let lines = [
        "TOOL CALL 1 Z S3000",
        "L X+0 Y+7 Z+50 R0 FMAX",
        "L Z-5 F200",
        "L M140 MB+50",
        "L X+9 R0 FMAX",
        "M30",
    ];
    let answer = run(KLARTEXT, "translate z", &lines, Some((3, 5)));
    assert_eq!(answer.changed, ["3: L Z-4 F200"], "{:?}", answer.findings);
}

/// The second pass of a loop starts behind `G55`: X is still the one of `G54` there.
#[test]
fn a_loop_that_comes_back_behind_another_zero_point_is_refused() {
    let start = "G17 G21 G90 G54 G0 X30. Y7. Z50.";
    let while_loop = [start, "WHILE[#1LT3]DO1", "G1 Y9.", "G55", "END1", "M30"];
    let jump = [start, "N5 G1 Y9.", "G55", "IF[#1LT3]GOTO5", "M30"];
    let said = "has set the zero point by then. Line";
    for name in ["mirror", "rotate"] {
        let expected = (5, "position-unknown", said);
        leaves(MILL, name, &while_loop, None, expected);
        let expected = (4, "position-unknown", said);
        leaves(MILL, name, &jump, None, expected);
        // Behind `G55` the loop writes both axes before it goes back.
        let written = [
            start,
            "WHILE[#1LT3]DO1",
            "G1 Y9.",
            "G55",
            "G0 X30. Y7.",
            "END1",
            "M30",
        ];
        let answer = run(MILL, name, &written, None);
        assert!(!answer.changed.is_empty(), "{name}: {:?}", answer.findings);
    }
}

/// What a row says is so: behind a call the tool comes from the called program, and only the axes a
/// block does not write are missing.
#[test]
fn a_row_says_only_what_the_program_shows() {
    let above = ["G17 G90 G54 G0 X5. Y5. Z50.", "G0 X30. Y7.", "X10."];
    let called = ["M98 P2", "G90 X3.", "M30", "O2", "G0 X1. Y1.", "M99"];
    let missing = ["G65 P77", "G90 X3.", "M30"];
    let plain = ["M8", "G90 X3.", "M30"];
    for (below, warns) in [(&called[..], 0), (&missing[..], 0), (&plain[..], 1)] {
        let lines = [&above[..], below].concat();
        let answer = run(MILL, "rotate", &lines, Some((2, 3)));
        assert_eq!(answer.changed.len(), 2, "{below:?}");
        let rows = answer.findings.iter();
        let rows = rows.filter(|(_, reason, _)| reason == "move-behind");
        assert_eq!(rows.count(), warns, "{below:?}: {:?}", answer.findings);
    }
    let lines = ["G17 G90 G54 G0 X5. Y5. Z50.", "G55 G0 X9.", "M30"];
    let expected = (2, "position-unknown", "always runs writes Y. ");
    leaves(MILL, "rotate", &lines, None, expected);
    // The jump comes from a point that the run has moved: the row does not say that it has not.
    let lines = [
        "TOOL CALL 1 Z S3000",
        "L X+5 Y+5 Z+50 R0 FMAX",
        "LBL 10",
        "L Z-5 F100",
        "L Y+5 Z+50",
        "CALL LBL 10 REP 2",
        "M30",
    ];
    let said = "gEdit cannot tell whether the tool then stands at a point";
    let expected = (4, "selection-start", said);
    leaves(KLARTEXT, "rotate", &lines, Some((2, 4)), expected);
}

/// A drilling cycle leaves the tool over the hole, at the point of the old zero point, and a Z of
/// the old zero point does not tell whether a feed move behind the new one goes up.
#[test]
fn a_cycle_or_a_higher_z_does_not_settle_the_new_zero_point() {
    let drilled = [
        "G17 G90 G54 G0 X5. Y5. Z50.",
        "G505",
        "CYCLE81(10,0,2,-5)",
        "G0 Y5.",
        "M30",
    ];
    let raised = [
        "G17 G90 G54 G0 X5. Y5. Z50.",
        "G1 Z-5. F100.",
        "G55",
        "G1 Z-3. F100.",
        "G0 X8. Y7.",
        "M30",
    ];
    for name in ["mirror", "rotate"] {
        let expected = (4, "position-unknown", "line 2 (G505) sets the zero point");
        leaves(SINUMERIK, name, &drilled, Some((4, 4)), expected);
        let expected = (4, "position-unknown", "line 3 (G55) sets the zero point");
        leaves(MILL, name, &raised, None, expected);
    }
}

/// Without `G0` or `G1` in the text the move along Z may be a cut.
#[test]
fn a_move_along_z_of_an_unknown_kind_is_a_plunge() {
    let lines = [
        "G17 G21 G90 G54",
        "X30. Y7.",
        "Z-5. F100.",
        "X50.",
        "Y40.",
        "M30",
    ];
    for name in ["mirror", "rotate"] {
        let said = "the tool cuts along Z where the lines above leave it";
        let expected = (3, "selection-start", said);
        leaves(MILL, name, &lines, Some((3, 5)), expected);
    }
}

/// At rapid down along Z and then at feed: the cut starts at the unturned point. Where the next
/// move of the plane is at rapid, the tool has only gone to a height.
#[test]
fn a_rapid_move_down_in_front_of_a_cut_is_refused() {
    let start = "G17 G90 G54 G0 X-20. Y5. Z50.";
    let said = "the tool goes down at rapid where line 1 (G17 G90 G54 G0 X-20. Y5. Z50.) leaves it";
    let cut = [start, "G0 Z-5.", "G1 X50. F100.", "G0 Z50.", "M30"];
    let skipped = [start, "G0 Z5.", "/G0 X10. Y3.", "G1 X50. Y3. F100.", "M30"];
    let klartext = [
        "TOOL CALL 1 Z S3000",
        "L X-20 Y+5 Z+50 R0 FMAX",
        "L Z-5 R0 FMAX",
        "L X+50 F100",
        "M30",
    ];
    let zero = [start, "G55", "G0 Z-5.", "G1 X50. Y3. F100.", "M30"];
    for name in ["mirror", "rotate"] {
        let expected = (2, "selection-start", said);
        leaves(MILL, name, &cut, Some((2, 4)), expected);
        leaves(MILL, name, &skipped, Some((2, 4)), expected);
        let expected = (
            3,
            "selection-start",
            "the tool goes down at rapid where line 2",
        );
        leaves(KLARTEXT, name, &klartext, Some((3, 4)), expected);
        let expected = (3, "position-unknown", "line 2 (G55) sets the zero point");
        leaves(MILL, name, &zero, None, expected);
        for (first, next) in [
            ("G0 Z5.", "X50. Y3."),
            ("G0 Z80.", "G1 X50. Y3. F100."),
            ("G0 Z5.", "G81 X50. Y3. Z-5. R2. F100."),
        ] {
            let lines = [start, first, next, "G80", "M30"];
            let answer = run(MILL, name, &lines, Some((2, 4)));
            assert_eq!(answer.changed.len(), 1, "{next}: {:?}", answer.findings);
        }
    }
}

/// `G54` again in a program that has no other zero point is no change, behind a jump, a loop and a
/// `/` line too. Another zero point, a shift or a called program anywhere takes that away.
#[test]
fn the_only_zero_point_of_a_program_again_is_no_change() {
    let start = "G17 G21 G90 G54 G0 X30. Y7. Z50.";
    let head = [start, "WHILE[#1LT3]DO1", "G1 Y9."];
    let kept: [&[&str]; 3] = [
        &["WHILE[#1LT3]DO1", "G1 Y9.", "G54", "END1", "M30"],
        &["/G54", "G0 X5.", "M30"],
        &["IF[#1EQ1]GOTO2", "G0 X30. Y7.", "N2 G54", "G0 X5.", "M30"],
    ];
    let open: [&[&str]; 4] = [
        &["G54", "END1", "G55 G0 X1. Y1.", "M30"],
        &["G55", "G54", "END1", "M30"],
        &["G54", "END1", "G52 X10. Y0.", "M30"],
        &["G54", "END1", "M98 P77", "M30"],
    ];
    for name in ["mirror", "rotate"] {
        for below in kept {
            let answer = run(MILL, name, &[&[start][..], below].concat(), None);
            assert!(
                !answer.changed.is_empty(),
                "{below:?}: {:?}",
                answer.findings
            );
        }
        for below in open {
            let lines = [&head[..], below].concat();
            let end = lines.iter().position(|line| *line == "END1").unwrap_or(0) as i64 + 1;
            let expected = (end, "position-unknown", "has set the zero point by then");
            leaves(MILL, name, &lines, Some((1, end as usize)), expected);
        }
    }
    let late = ["G17 G21 G90 G0 X30. Y7. Z50.", "G54", "G0 X5.", "M30"];
    let expected = (3, "position-unknown", "line 2 (G54) sets the zero point");
    leaves(MILL, "rotate", &late, None, expected);
}

const OKUMA: &str = "okuma-osp-mill/preset-okuma-10um";
const UNTURNED: &str = "the tool cuts along Z where";

/// The programs are changed, by Mirror and by Rotate.
fn both_change(entry: &str, lines: &[&str], selection: (usize, usize)) {
    for name in ["mirror", "rotate"] {
        let answer = run(entry, name, lines, Some(selection));
        assert!(
            !answer.changed.is_empty(),
            "{lines:?}: {:?}",
            answer.findings
        );
    }
}

fn both_leave(entry: &str, lines: &[&str], selection: (usize, usize), line: i64, said: &str) {
    for name in ["mirror", "rotate"] {
        leaves(
            entry,
            name,
            lines,
            Some(selection),
            (line, "selection-start", said),
        );
    }
}

/// Behind a tool change and behind a retract the lines above do not say how high the tool stands:
/// a feed move there may go down, whatever Z they wrote last (5a-38).
#[test]
fn a_height_from_in_front_of_a_tool_change_or_a_retract_is_not_known() {
    let start = "G17 G90 G54 G0 X30. Y7. Z50.";
    let own = |away: &'static str| [start, "G1 Z-20. F100.", away, "G1 Z-5.", "X50.", "M30"];
    for (entry, away) in [
        (MILL, "G30 P2"),
        (MILL, "G91 G28 Z0. G90"),
        (HAAS, "T2 M6"),
        (MAZAK, "T2 M6"),
        (BROTHER, "T2 M6"),
        (SINUMERIK, "T2 M6"),
        (SINUMERIK, "SUPA G0 Z=300 D0"),
    ] {
        both_leave(entry, &own(away), (4, 5), 4, UNTURNED);
    }
    for away in ["L M140 MB MAX", "TOOL CALL 2 Z S3000"] {
        let klartext = [
            "TOOL CALL 1 Z S3000",
            "L X+30 Y+7 Z+50 R0 FMAX",
            "L Z-20 F100",
            away,
            "L Z-5 F100",
            "L X+50",
            "M30",
        ];
        both_leave(KLARTEXT, &klartext, (5, 6), 5, UNTURNED);
    }
    // Without the change the way goes up from Z-20.
    both_change(MILL, &own("M8"), (4, 5));
    let okuma = |away: &'static str| {
        let start = "G17 G90 G15 H1 G0 X30. Y7. Z50.";
        [start, "G1 Z-20. F100.", away, "G1 Z-5.", "X50. Y9.", "M02"]
    };
    both_leave(OKUMA, &okuma("T2 M06"), (4, 5), 4, UNTURNED);
    both_change(OKUMA, &okuma("M08"), (4, 5));
}

/// `POS[Z]=` moves the tool along Z at its own feed, and a measuring `G37 Z` goes down there too
/// (5a-39).
#[test]
fn a_way_down_written_in_another_way_counts() {
    let start = "G17 G90 G54 G0 X30 Y7 Z50";
    for down in [
        "POS[Z]=-5",
        "POSA[Z]=-5 FA[Z]=100",
        "POS[Z]=IC(-55)",
        "POSP[Z]=(-5,2,2)",
    ] {
        for next in ["G1 X50 Y9 F100", "G0 X50 Y9"] {
            let lines = [start, down, next, "M30"];
            both_leave(SINUMERIK, &lines, (2, 3), 2, UNTURNED);
        }
    }
    for up in ["POS[Z]=80", "POS[Z]=IC(5)"] {
        both_change(SINUMERIK, &[start, up, "G1 X50 Y9 F100", "M30"], (2, 3));
    }
    // It says how high the tool stands, too.
    both_change(
        SINUMERIK,
        &[start, "POS[Z]=-5", "G1 Z2 F100", "G0 X50 Y9", "M30"],
        (3, 4),
    );
    let start = "G17 G90 G54 G0 X30. Y7. Z50.";
    for (entry, measure) in [(HAAS, "G37 Z-5. H1"), (MAZAK, "G37 Z-5.")] {
        let said = "the tool goes down at rapid where line 1";
        let lines = [start, measure, "G1 X50. F100.", "Y9.", "M30"];
        both_leave(entry, &lines, (2, 4), 2, said);
    }
}

/// The block a Sinumerik or Klartext cycle is called at is a move with its own feed. A cycle of the
/// Fanuc kind goes to its hole at rapid (5a-44).
#[test]
fn a_cut_to_the_hole_of_a_called_cycle_starts_at_the_unturned_point() {
    let said = "the tool goes down at rapid where line";
    let sinumerik = |to: &'static str| {
        let start = "G17 G90 G71 G54 G0 X30 Y7 Z50";
        [
            start,
            "G0 Z-5",
            "MCALL CYCLE81(5,0,2,-9)",
            to,
            "MCALL",
            "M30",
        ]
    };
    both_leave(SINUMERIK, &sinumerik("G1 X50 Y5 F100"), (2, 5), 2, said);
    both_change(SINUMERIK, &sinumerik("G0 X50 Y5"), (2, 5));
    let cycle =
        "CYCL DEF 200 DRILLING Q200=2 Q201=-5 Q206=150 Q202=5 Q210=0 Q203=+0 Q204=50 Q211=0";
    let klartext = |to: &'static str| {
        let start = "L X+30 Y+7 Z+50 R0 FMAX";
        [
            "TOOL CALL 1 Z S3000",
            start,
            cycle,
            "L Z-5 R0 FMAX",
            to,
            "M30",
        ]
    };
    for to in [
        "L X+50 Y+5 F100 M99",
        "L X+50 Y+5 F100 M89",
        "CYCL CALL POS X+50 Y+5 Z+0 F100",
    ] {
        both_leave(KLARTEXT, &klartext(to), (3, 5), 4, said);
    }
    both_change(KLARTEXT, &klartext("L X+50 Y+5 FMAX M99"), (3, 5));
    let start = "G17 G90 G54 G0 X30. Y7. Z50.";
    let fanuc = [
        start,
        "G0 Z5.",
        "G1 G81 X50. Y5. Z-9. R2. F100.",
        "G80",
        "M30",
    ];
    both_change(MILL, &fanuc, (2, 4));
    both_change(HAAS, &fanuc, (2, 4));
}

/// What stands in front of a rapid move down, and what comes next, is asked on every way
/// (5a-45).
#[test]
fn a_rapid_move_down_is_judged_on_every_way() {
    let start = "G17 G90 G54 G0 X30. Y7. Z50.";
    let said = "the tool goes down at rapid where";
    // The program that is called may leave the tool anywhere.
    let called = |next: &'static str| [start, "G0 Z-5.", "M98 P2", "G0 Z-5.", next, "M30"];
    for name in ["mirror", "rotate"] {
        for entry in [MILL, HAAS] {
            let cut = run(entry, name, &called("G1 X50. Y5. F100."), Some((4, 5)));
            let warned = |answer: &Answer| {
                let mut found = answer.findings.iter();
                found.any(|(line, reason, _)| (*line, reason.as_str()) == (4, "start-unwritten"))
            };
            assert!(
                warned(&cut) && !cut.changed.is_empty(),
                "{:?}",
                cut.findings
            );
            let air = run(entry, name, &called("G0 X50. Y5."), Some((4, 5)));
            assert!(
                !warned(&air) && !air.changed.is_empty(),
                "{:?}",
                air.findings
            );
        }
    }
    // The second pass comes down from Z90.
    let pass = |first: &'static str, next: &'static str| {
        let head = [start, "G0 Z-5.", "WHILE[#1LT3]DO1", first, next];
        [&head[..], &["G0 Z90.", "X30. Y7.", "END1", "M30"]].concat()
    };
    let other = "the program can also come to the selection from line 8 (END1)";
    both_leave(MILL, &pass("G0 Z2.", "G1 X50. Y5. F100."), (4, 5), 4, other);
    both_leave(MILL, &pass("G1 Z2. F50.", "G0 X50. Y5."), (4, 5), 4, other);
    both_change(MILL, &pass("G0 Z90.", "G1 X50. Y5. F100."), (4, 5));
    // The jump goes past the rapid move.
    let jump = |cut: &'static str| {
        [
            start,
            "G0 Z-5.",
            "IF[#1EQ1]GOTO5",
            "G0 X50. Y5.",
            cut,
            "M30",
        ]
    };
    both_leave(MILL, &jump("N5 G1 X60. Y8. F100."), (2, 5), 2, said);
    both_change(MILL, &jump("N5 G0 X60. Y8."), (2, 5));
    let sinumerik = [
        "G17 G90 G54 G0 X30 Y7 Z50",
        "G0 Z-5",
        "IF R1==1 GOTOF LAB5",
        "G0 X50 Y5",
        "LAB5: G1 X60 Y8 F100",
        "M30",
    ];
    both_leave(SINUMERIK, &sinumerik, (2, 5), 2, said);
    let klartext = [
        "TOOL CALL 1 Z S3000",
        "L X+30 Y+7 Z+50 R0 FMAX",
        "L Z-5 R0 FMAX",
        "FN 9: IF +Q1 EQU +1 GOTO LBL 5",
        "L X+50 Y+5 FMAX",
        "LBL 5",
        "L X+60 Y+8 F100",
        "M30",
    ];
    both_leave(KLARTEXT, &klartext, (3, 7), 3, said);
}

/// A number that is a distance on one way and a point on another is a way up only where it is one as
/// both (5a-46).
#[test]
fn a_way_up_by_a_distance_that_is_a_point_on_another_way() {
    let cut = "G1 Z5. F100.";
    let end = "G90 G0 X50. Y5.";
    let unknown = "G17 G90 G54 G0 X30. Y7.";
    let low = "G17 G90 G54 G0 X30. Y7. Z2.";
    for entry in [MILL, HAAS, MAZAK, BROTHER] {
        both_leave(
            entry,
            &[unknown, "/G91", cut, end, "M30"],
            (3, 4),
            3,
            UNTURNED,
        );
        both_change(entry, &[low, "/G91", cut, end, "M30"], (3, 4));
        both_change(entry, &[unknown, "G91", cut, end, "M30"], (3, 4));
    }
    let jump = [unknown, "IF[#1EQ1]GOTO5", "G91", "N5", cut, end, "M30"];
    both_leave(MILL, &jump, (5, 6), 5, UNTURNED);
    let pass = [
        unknown,
        "G91",
        "N5",
        cut,
        end,
        "G0 Z50. X30. Y7.",
        "IF[#1LT3]GOTO5",
        "M30",
    ];
    let other = "the program can also come to the selection from line 7 (IF[#1LT3]GOTO5)";
    both_leave(MILL, &pass, (4, 5), 4, other);
    // The word says itself that it is a distance.
    let own = [
        "G17 G90 G54 G0 X30 Y7",
        "/G91",
        "G1 Z=IC(5) F100",
        "G90 G0 X50 Y5",
        "M30",
    ];
    both_change(SINUMERIK, &own, (3, 4));
}

/// Where the text shows how high the tool stands, a way up behind a cycle and a call passes, and so
/// does a way down in the air where the same tool has been lower at the same point (5a-43).
#[test]
fn a_way_the_text_shows_to_be_free_is_changed() {
    let start = "G17 G90 G54 G0 X5. Y5. Z50.";
    let drilled = |cycle: &'static str, up: &'static str, next: &'static str| {
        [start, cycle, "G80", up, next, "M30"]
    };
    let (to_r, to_start) = (
        "G99 G81 X30. Y7. Z-5. R2. F100.",
        "G98 G81 X30. Y7. Z-5. R2. F100.",
    );
    for entry in [MILL, HAAS, MAZAK, BROTHER] {
        both_change(
            entry,
            &drilled(to_r, "G1 Z30. F5000.", "G0 X60. Y9."),
            (4, 5),
        );
        both_change(entry, &drilled(to_start, "G0 Z50.", "G1 X5. F100."), (4, 5));
        both_leave(
            entry,
            &drilled(to_r, "G1 Z1. F100.", "G0 X60. Y9."),
            (4, 5),
            4,
            UNTURNED,
        );
        // The tool stands at Z50, and it has been at the R point.
        both_change(
            entry,
            &drilled(to_start, "G1 Z30. F5000.", "G0 X60. Y9."),
            (4, 5),
        );
        both_leave(
            entry,
            &drilled(to_start, "G1 Z1. F100.", "G0 X60. Y9."),
            (4, 5),
            4,
            UNTURNED,
        );
    }
    // The mode is not written: the tool stands at Z50 or at Z2.
    let either = "G81 X30. Y7. Z-5. R2. F100.";
    both_change(MILL, &drilled(either, "G0 Z50.", "G1 X5. F100."), (4, 5));
    both_leave(
        MILL,
        &drilled(either, "G1 Z30. F100.", "G1 X60. Y9."),
        (4, 5),
        4,
        UNTURNED,
    );

    let start = "G17 G90 G54 G0 X30. Y7. Z50.";
    // The program that is called stands in the file.
    let called = [
        start,
        "M98 P2",
        "G1 Z30. F5000.",
        "G0 X60. Y9.",
        "M30",
        "O2",
        "G0 Z20.",
        "M99",
    ];
    for name in ["mirror", "rotate"] {
        let answer = run(MILL, name, &called, Some((3, 4)));
        let warned = answer
            .findings
            .iter()
            .any(|(_, reason, _)| reason == "start-unwritten");
        assert!(
            !warned && !answer.changed.is_empty(),
            "{:?}",
            answer.findings
        );
    }
    // The tool goes back up in front of the cut.
    for up in ["G0 Z50.", "G91 G28 Z0."] {
        both_change(
            MILL,
            &[start, "G0 Z-5.", up, "G90 G1 X60. Y9. F100.", "M30"],
            (2, 4),
        );
    }
    let said = "the tool goes down at rapid where";
    let low = [start, "G0 Z-5.", "G0 Z20.", "G1 X60. Y9. F100.", "M30"];
    both_leave(MILL, &low, (2, 4), 2, said);
    // The same tool has been lower at the same point.
    let again = [
        start,
        "G1 Z-5. F100.",
        "G91 G28 Z0.",
        "G90",
        "G1 Z10. F5000.",
        "G0 X60. Y9.",
    ];
    both_change(MILL, &again, (4, 6));
    // Another tool may be wider: behind a drill this is a counterbore.
    let change = [
        "T2 M6",
        "G43 H2 Z50.",
        "G1 Z10. F5000.",
        "G0 X60. Y9.",
        "M30",
    ];
    let hole = [start, "G1 Z-5. F100.", "G0 Z100."];
    both_leave(MILL, &[&hole[..], &change].concat(), (4, 7), 6, UNTURNED);
    both_leave(MILL, &[&[start][..], &change].concat(), (2, 5), 4, UNTURNED);
}

/// A guard: this held before the rule about the heights, too. `Z-31` without a point is 31 mm on
/// one machine and 0.031 mm on another: whether it is above `Z-3.5` nobody can say until a machine
/// is chosen.
#[test]
fn a_height_that_depends_on_the_machine_is_no_way_up() {
    let start = "G17 G90 G54 G0 X30. Y7. Z50.";
    for (above, below) in [("G1 Z-3.5 F100.", "G1 Z-31"), ("G1 Z-31 F100.", "G1 Z-3.5")] {
        let lines = [start, above, below, "G0 X40. Y9.", "M30"];
        both_leave(MILL, &lines, (3, 4), 3, UNTURNED);
    }
}

/// Nothing is changed, or a finding says where the tool cuts at the point as written.
fn not_silent(entry: &str, lines: &[&str], selection: (usize, usize)) {
    for name in ["mirror", "rotate"] {
        let answer = run(entry, name, lines, Some(selection));
        let mut findings = answer.findings.iter();
        let said = findings.any(|(_, reason, _)| {
            ["selection-start", "start-unwritten"].contains(&reason.as_str())
        });
        assert!(said, "{entry} {name} {lines:?}: {:?}", answer.findings);
    }
}

/// The start of a milling program in the words of the control, and its cut and its way up.
fn begins(entry: &str) -> (&'static [&'static str], &'static str, &'static str) {
    match entry {
        KLARTEXT => (
            &["TOOL CALL 1 Z S3000", "L X+30 Y+7 Z+50 R0 FMAX"],
            "L Z-5 F100",
            "L Z+50 FMAX",
        ),
        SINUMERIK => (&["G17 G90 G54 G0 X30 Y7 Z50"], "G1 Z-5 F100", "G0 Z50"),
        OKUMA => (
            &["G17 G90 G15 H1 G0 X31. Y7. Z50.", "X30."],
            "G1 Z-5. F100.",
            "G0 Z50.",
        ),
        _ => (
            &["G17 G90 G54 G0 X30. Y7. Z50."],
            "G1 Z-5. F100.",
            "G0 Z50.",
        ),
    }
}

/// `[G1 Z0. F100.` / `G0 X60. Y9.]` behind a cut at the same point and `between`.
fn cuts_again<'a>(entry: &str, between: &[&'a str]) -> (Vec<&'a str>, (usize, usize)) {
    let (start, cut, up) = begins(entry);
    let again: &[&str] = match entry {
        KLARTEXT => &["L Z+0 F100", "L X+60 Y+9 FMAX", "M30"],
        SINUMERIK => &["G1 Z0 F100", "G0 X60 Y9", "M30"],
        _ => &["G1 Z0. F100.", "G0 X60. Y9.", "M30"],
    };
    let mut lines = [start, &[cut, up]].concat();
    lines.extend(between);
    let first = lines.len() + 1;
    lines.extend(again);
    (lines, (first, first + 1))
}

/// A height the tool has been at says nothing any more when the table has turned since (5a-43).
#[test]
fn a_height_from_another_table_position_says_nothing() {
    for entry in [MILL, HAAS, MAZAK, BROTHER, OKUMA, SINUMERIK, KLARTEXT] {
        let turns: &[[&str; 2]] = match entry {
            KLARTEXT => &[
                ["L B+90 R0 FMAX", "L B+0 FMAX"],
                ["L A+90 R0 FMAX", "L A+0 FMAX"],
            ],
            SINUMERIK => &[
                ["G0 B90", "G0 B0"],
                ["G0 A90", "G0 A0"],
                ["G0 B90", "G53 G0 B0"],
            ],
            OKUMA => &[["G0 B90.", "G0 B0."], ["G0 A90.", "G0 A0."]],
            _ => &[
                ["G0 B90.", "G0 B0."],
                ["A90.", "A0."],
                ["G0 B90.", "G53 G0 B0."],
                ["G0 B90.", "G28 B0."],
            ],
        };
        for [turn, back] in turns {
            let (lines, (first, last)) = cuts_again(entry, &[back]);
            let lines = [&[*turn][..], &lines].concat();
            not_silent(entry, &lines, (first + 1, last + 1));
        }
        let (lines, at) = cuts_again(entry, &[]);
        both_change(entry, &lines, at);
    }
    // The table turns in the selection, and behind a drilling cycle.
    let start = "G17 G90 G54 G0 X30. Y7. Z50.";
    let cut = "G1 Z-5. F100.";
    let (again, next) = ("G1 Z2. F500.", "G0 X60. Y9.");
    let turned = [start, cut, "G0 Z50.", "G0 B0.", again, next, "M30"];
    not_silent(MILL, &turned, (3, 6));
    let same = [start, cut, "G0 Z50.", "M8", again, next, "M30"];
    both_change(MILL, &same, (3, 6));
    let cycle = "G98 G81 X30. Y7. Z-15. R2. F100.";
    let drilled = [start, cycle, "G80", "G0 B0.", again, next, "M30"];
    not_silent(MILL, &drilled, (5, 6));
    let start = "G17 G90 G54 G0 X30. Y7. Z50. B90.";
    let turned = [start, cut, "G0 Z50.", "G1 Z0. B0. F100.", next, "M30"];
    not_silent(MILL, &turned, (4, 5));
}

/// The same behind every block gEdit does not know to leave the tool, the table and the zero as they
/// are: an axis that moves beside X, Y and Z, a cycle with a centre of its own, a value for the
/// control, another program (5a-43).
#[test]
fn a_height_counts_only_behind_blocks_that_are_known_to_do_no_harm() {
    let blocks: &[(&str, &[&str])] = &[
        (
            MILL,
            &[
                "G10 L10 P1 R50.",
                "#5223=-20.",
                "#2001=50.",
                "IF[#1EQ1]THEN #5223=-20.",
                "G54.4 P1",
                "G54.2 P1",
                "G49",
                "G43 H2 Z50.",
                "W-20.",
                "M123",
                "G20",
                "M30\nO2",
                "G66 P9100\nG0 Z50.\nG67",
            ],
        ),
        (
            HAAS,
            &[
                "G70 I20. J0. L6",
                "G71 X50. Y50. I20. J5. K30. L6",
                "G47 P0 X80. Y80. I0. J5. R2. Z-1. F100. (A)",
                "U5.",
            ],
        ),
        (BROTHER, &["G36 X50. Y50. I20. J0. K6", "G22 I5. J5."]),
        (
            OKUMA,
            &["VZOFZ[1]=50.", "VTOFH[1]=50.", "M60", "G30 P1", "W-20."],
        ),
        (
            SINUMERIK,
            &[
                "POS[X]=80",
                "POSA[X]=80",
                "POCKET4(50,0,1,-5,20,80,80,2,0.2,0.2,100,50,0,21,1,1)",
                "LONGHOLE(50,0,1,-5,,4,30,80,80,20,45,90,100,100,2)",
                "$P_UIFR[1,Z,TR]=20",
                "$TC_DP3[1,1]=50",
                "TOFFL=5",
            ],
        ),
        (
            KLARTEXT,
            &[
                "CYCL DEF 12.0 PGM CALL\nCYCL DEF 12.1 PGM X.H\nL M99",
                "PLANE RESET STAY",
            ],
        ),
    ];
    for (entry, between) in blocks {
        for between in *between {
            let (lines, at) = cuts_again(entry, &between.split('\n').collect::<Vec<_>>());
            not_silent(entry, &lines, at);
        }
    }
    let known: &[(&str, &[&str])] = &[
        (
            MILL,
            &[
                "(FINISH)",
                "S3000 M3",
                "M9",
                "M1",
                "G4 X1.",
                "G4 P500",
                "G94",
                "G40 G80 G90",
                "G91 G28 Z0.\nG90",
                "G53 G0 Z0.",
                "#1=5",
                "G61\nG64",
                "/M8",
            ],
        ),
        (
            SINUMERIK,
            &["MSG(\"FINISH\")", "R1=5", "S1000 M3", "G4 F1", "G64", "G40"],
        ),
        (
            KLARTEXT,
            &["; FINISH", "* - FINISH", "Q1 = 5", "M8", "L R0 F500"],
        ),
        (OKUMA, &["(FINISH)", "V1=5", "M08", "G04 F1.", "G40 G80"]),
    ];
    for (entry, between) in known {
        for between in *between {
            let (lines, at) = cuts_again(entry, &between.split('\n').collect::<Vec<_>>());
            both_change(entry, &lines, at);
        }
    }
    // The same point in several depths, and a contour with radius compensation in between.
    let depths = [
        "G17 G90 G54 G0 X30. Y7. Z50.",
        "G1 Z-5. F100.",
        "G41 D1 X40.",
        "Y20.",
        "G40 X30. Y7.",
        "G0 Z50.",
        "G1 Z-5. F1000.",
        "Z20.",
        "G0 X60. Y9.",
        "M30",
    ];
    both_change(MILL, &depths, (8, 9));
    // A return in X and Y leaves the tool at its height.
    let away = [
        "G17 G90 G54 G0 X30. Y7. Z50.",
        "G1 Z-5. F100.",
        "G91 G28 X0. Y0.",
        "G90 G0 X30. Y7.",
        "G1 Z-3. F100.",
        "G0 X60. Y9.",
        "M30",
    ];
    both_change(MILL, &away, (5, 6));
}

/// A rapid move down is taken back only by a way up in the same setup (5a-43).
#[test]
fn a_way_back_up_counts_only_with_the_same_tool_table_and_zero() {
    let said = "the tool goes down at rapid where";
    let start = "G17 G90 G54 G0 X30. Y7. Z50.";
    let back = |between: &'static str| {
        let cut = "G1 X60. Y9. F100.";
        [start, "G0 Z-5.", between, "G0 Z50.", cut, "M30"]
    };
    for between in ["G0 B0.", "G43 H2", "T2 M6", "M123", "G55", "W-20."] {
        both_leave(MILL, &back(between), (2, 5), 2, said);
    }
    for between in ["M8", "S2000 M3", "(UP)", "G4 X1."] {
        both_change(MILL, &back(between), (2, 5));
    }
    let offset = [start, "G0 Z-5.", "G43 H2 Z50.", "G1 X60. Y9. F100.", "M30"];
    both_leave(MILL, &offset, (2, 4), 2, said);
    let sinumerik = [
        "G17 G90 G54 G0 X30 Y7 Z50",
        "G0 Z-5",
        "POS[X]=80",
        "G0 Z50",
        "G1 X60 Y9 F100",
        "M30",
    ];
    both_leave(SINUMERIK, &sinumerik, (2, 5), 2, said);
    // On the ways of a jump, too.
    let jump = |between: &'static str| {
        let head = [start, "G0 Z-5.", "IF[#1EQ1]GOTO5", "M9", between, "G0 Z50."];
        [&head[..], &["G1 X60. Y9. F100.", "M30"]].concat()
    };
    both_leave(MILL, &jump("N5 G0 B0."), (2, 7), 2, said);
    both_change(MILL, &jump("N5 M8"), (2, 7));
}

/// A loop whose first block with X and Y takes over the `G0` in front of it goes there at rapid in the
/// first pass, and the later passes start at a point the run turns (5a-43).
#[test]
fn a_block_goes_at_the_motion_of_the_way_from_the_fall() {
    let looped = |first: &'static str| {
        let start = "G17 G90 G54 G0 X30. Y7. Z50.";
        let head = [start, first, "#1=0", "WHILE[#1LT3]DO1", "X10. Y20."];
        let rest = ["G1 Z-3. F100.", "Z2.", "#1=#1+1", "END1", "G0 Z50.", "M30"];
        [&head[..], &rest].concat()
    };
    for entry in [MILL, HAAS, MAZAK] {
        both_change(entry, &looped("G0 Z2."), (2, 10));
        // The block says itself that it cuts.
        let mut cuts = looped("G0 Z2.");
        cuts[4] = "G1 X10. Y20. F100.";
        both_leave(
            entry,
            &cuts,
            (2, 10),
            2,
            "the tool goes down at rapid where",
        );
    }
}

/// `-1` inch is below `-5` mm (5a-43).
#[test]
fn a_height_in_other_units_does_not_count() {
    let lines = [
        "G17 G21 G90 G54 G0 X30. Y7. Z50.",
        "G1 Z-5. F100.",
        "G0 Z50.",
        "G20",
        "G1 Z-1. F10.",
        "G0 X2. Y1.",
        "M30",
    ];
    for entry in [MILL, HAAS, MAZAK] {
        not_silent(entry, &lines, (5, 6));
    }
}

/// No manual says which axes a `G28` or `G30` without an axis word moves (5a-43).
#[test]
fn a_return_without_an_axis_is_no_way_up() {
    let start = "G17 G90 G54 G0 X30. Y7. Z50.";
    let back = |home: &'static str| [start, "G0 Z-5.", home, "G90 G1 X60. Y9. F100.", "M30"];
    for entry in [MILL, HAAS, MAZAK, BROTHER] {
        for home in ["G28", "G30", "G30 P2", "G91 G28"] {
            not_silent(entry, &back(home), (2, 4));
        }
        both_change(entry, &back("G91 G28 Z0."), (2, 4));
    }
}

/// A dwell in the block of a move does not hide the move (5a-43).
#[test]
fn a_move_with_a_dwell_goes_to_another_point() {
    for entry in [MILL, HAAS, MAZAK, BROTHER] {
        for between in [
            "G0 X40. G4 P500",
            "G4 P500 G0 X40.",
            "G1 X40. F100. G4 P500",
        ] {
            let (lines, at) = cuts_again(entry, &[between]);
            // A Haas says that the point is not known, as it did before the rule.
            not_silent(entry, &lines, at);
            if entry != HAAS {
                both_leave(entry, &lines, at, at.0 as i64, UNTURNED);
            }
        }
        let (lines, at) = cuts_again(entry, &["G4 X1."]);
        both_change(entry, &lines, at);
    }
}

/// A calculation changes no tool, no table and no zero, whatever functions it uses (5a-43).
#[test]
fn a_calculation_with_a_function_keeps_the_height() {
    let known: &[(&str, &[&str])] = &[
        (
            MILL,
            &[
                "#2=20.*COS[#1]",
                "#2=SQRT[ABS[#1]]",
                "#2=#5023",
                "#2=LN[#1]",
            ],
        ),
        (HAAS, &["#2=COS[#1]"]),
        (MAZAK, &["#2=COS[#1]"]),
        (BROTHER, &["#2=COS[#1]"]),
        (OKUMA, &["VC1=SIN[30]", "V1=SQRT[V2]"]),
        (
            SINUMERIK,
            &["R2=R1 DIV 2", "R2=SIN(R1)", "R2=2*PI", "R2=ABS(R1)+POT(R3)"],
        ),
        (
            KLARTEXT,
            &[
                "Q1 = SIN Q2 * 5",
                "Q1 = LN Q2",
                "Q1 = PI * Q2",
                "Q1 = SQRT Q2",
            ],
        ),
    ];
    for (entry, between) in known {
        for between in *between {
            let (lines, at) = cuts_again(entry, &[between]);
            both_change(entry, &lines, at);
        }
    }
    for (entry, between) in [
        (MILL, "#5223=COS[#1]"),
        (OKUMA, "VZOFZ[1]=ABS[V1]"),
        (SINUMERIK, "$P_UIFR[1,Z,TR]=ABS(R1)"),
        (SINUMERIK, "SIN2(R1)"),
    ] {
        let (lines, at) = cuts_again(entry, &[between]);
        not_silent(entry, &lines, at);
    }
}

/// An offset or a zero point written again while it is in force changes nothing (5a-43).
#[test]
fn an_offset_that_is_in_force_already_keeps_the_height() {
    let sinumerik = |between: &'static [&'static str]| {
        let head = ["G17 G90 G54 G0 X30 Y7 Z50 D1", "G1 Z-5 F100"];
        let tail = ["G1 Z2 F2000", "G0 X60 Y9", "M30"];
        let first = head.len() + between.len() + 1;
        ([&head[..], between, &tail].concat(), (first, first + 1))
    };
    for between in [
        &["G41 D1 X40", "Y20", "G40 X30"][..],
        &["D1"],
        &["G54"],
        &["/D1"],
    ] {
        let (lines, at) = sinumerik(between);
        both_change(SINUMERIK, &lines, at);
    }
    for between in [
        &["D2"][..],
        &["D2", "D1"],
        &["D0", "D1"],
        &["/D2", "D1"],
        &["T2", "D1"],
        &["T2 M6", "D1"],
        &["$TC_DP3[1,1]=50", "D1"],
        &["D=R1"],
        &["IF R1==1 GOTOF E1", "D2", "E1:", "D1"],
    ] {
        let (lines, at) = sinumerik(between);
        not_silent(SINUMERIK, &lines, at);
    }
    let fanuc = |between: &'static [&'static str]| {
        let head = ["G17 G90 G54 G0 X30. Y7.", "G43 H1 Z50.", "G1 Z-5. F100."];
        let tail = ["G1 Z2. F2000.", "G0 X60. Y9.", "M30"];
        let first = head.len() + between.len() + 1;
        ([&head[..], between, &tail].concat(), (first, first + 1))
    };
    for entry in [MILL, HAAS, MAZAK, BROTHER] {
        for between in [&["G43 H1"][..], &["H1"], &["G54"]] {
            let (lines, at) = fanuc(between);
            both_change(entry, &lines, at);
        }
        for between in [
            &["G43 H2"][..],
            &["H2", "H1"],
            &["G44 H1"],
            &["G49", "G43 H1"],
            &["T2 M6", "G43 H1"],
            &["M98 P2", "G43 H1"],
            &["G55", "G54", "X30. Y7."],
        ] {
            let (lines, at) = fanuc(between);
            not_silent(entry, &lines, at);
        }
    }
    // A Haas refuses `G10` by another rule.
    let (lines, at) = fanuc(&["G10 L10 P1 R50.", "G43 H1"]);
    not_silent(MILL, &lines, at);
    let (start, cut, _) = begins(OKUMA);
    let okuma = |zero: &'static str| {
        let tail = [zero, "G1 Z2. F2000.", "G0 X60. Y9.", "M02"];
        [start, &[cut], &tail].concat()
    };
    both_change(OKUMA, &okuma("G15 H1"), (5, 6));
}

/// Only the time of a dwell keeps the point: every other X in the block of a `G4` is a move, and
/// two times in one block are no time gEdit knows (5a-43).
#[test]
fn only_the_time_of_a_dwell_keeps_the_point() {
    for (entry, between) in [
        (OKUMA, "X40. G4 F1"),
        (SINUMERIK, "X40 G4 F1"),
        (SINUMERIK, "X=IC(10) G4 F1"),
        (SINUMERIK, "G4 S3 X40"),
        (MILL, "X40. G4 P500"),
        (MILL, "X40. Y20. G4 P500"),
        (MAZAK, "X40. Y20. G4 P500"),
        (BROTHER, "X40. Y20. G4 P500"),
        (HAAS, "X40. Y20. G4 P500"),
        (HAAS, "G4 X1."),
    ] {
        let (lines, at) = cuts_again(entry, &[between]);
        not_silent(entry, &lines, at);
    }
    for entry in [MILL, MAZAK, BROTHER] {
        let (lines, at) = cuts_again(entry, &["G4 X1."]);
        both_change(entry, &lines, at);
    }
}

/// An `H` belongs to the length, unless the code of the zero point takes it (Okuma `G15 H1`)
/// (5a-43).
#[test]
fn an_h_beside_a_zero_point_is_the_length_of_the_tool() {
    let fanuc = |between: &[&'static str]| {
        let head = ["G17 G90 G54 G0 X30. Y7.", "G43 H1 Z50.", "X30."];
        let tail = ["G1 Z0. F100.", "G0 X60. Y9.", "M30"];
        let first = head.len() + between.len() + 1;
        ([&head[..], between, &tail].concat(), (first, first + 1))
    };
    for entry in [MILL, HAAS, MAZAK, BROTHER] {
        let cut = ["G1 Z-5. F100.", "G0 Z50."];
        let (lines, at) = fanuc(&[&cut[..], &["G54 H2"]].concat());
        not_silent(entry, &lines, at);
        let other = ["G54 H2", "G0 Z50.", "X30."];
        let (lines, at) = fanuc(&[&other[..], &cut, &["G43 H1"]].concat());
        not_silent(entry, &lines, at);
        let (lines, at) = fanuc(&[&cut[..], &["G43 H1"]].concat());
        both_change(entry, &lines, at);
    }
}

/// Two numbers or two codes of one kind in a block: which one is in force behind it is a matter of
/// the control (5a-43).
#[test]
fn two_offsets_in_one_block_are_not_known() {
    let okuma = |between: &'static str| {
        [
            "G17 G90 G15 H1 G0 X30. Y7.",
            "G56 H1 Z50.",
            "X30.",
            "G1 Z-5. F100",
            "G0 Z50.",
            between,
            "G1 Z0. F100",
            "G0 X60. Y9.",
            "M02",
        ]
    };
    both_change(OKUMA, &okuma("G56 H1"), (7, 8));
    for between in ["G56 H2 G15 H1", "G56 H1 G53"] {
        not_silent(OKUMA, &okuma(between), (7, 8));
    }
    let fanuc = |between: &'static str| {
        [
            "G17 G90 G54 G0 X30. Y7.",
            "G43 H1 Z50.",
            "X30.",
            "G1 Z-5. F100.",
            "G0 Z50.",
            between,
            "G1 Z0. F100.",
            "G0 X60. Y9.",
            "M30",
        ]
    };
    for entry in [MILL, HAAS, MAZAK, BROTHER] {
        for between in [
            "G43 H1 G49",
            "G49 G43 H1",
            "G43 H2 H1",
            "G43 H1 H2",
            "G54 G55",
        ] {
            not_silent(entry, &fanuc(between), (7, 8));
        }
    }
    let sinumerik = |between: &'static str| {
        [
            "G17 G90 G54 G0 X30 Y7 D1",
            "Z50",
            "X30",
            "G1 Z-5 F100",
            "G0 Z50",
            between,
            "G1 Z0 F100",
            "G0 X60 Y9",
            "M30",
        ]
    };
    both_change(SINUMERIK, &sinumerik("G54 D1"), (7, 8));
    for between in ["D2 D1", "D1 D2", "G54 G500"] {
        not_silent(SINUMERIK, &sinumerik(between), (7, 8));
    }
}

/// Klartext `M103` slows the feed on the way down and moves nothing. The one of the Okuma mill
/// chooses a pallet (5a-71).
#[test]
fn a_slower_feed_downwards_keeps_the_height() {
    let klartext = [
        "TOOL CALL 1 Z S3000",
        "L X+30 Y+7 Z+50 R0 FMAX",
        "L Z-5 F100 M103 F20",
        "L Z+50 FMAX",
        "L Z-5 F100",
        "L X+60 Y+9 FMAX",
        "M30",
    ];
    both_change(KLARTEXT, &klartext, (5, 6));
    let okuma = [
        "G17 G90 G15 H1 G0 X31. Y7. Z50.",
        "X30.",
        "G1 Z-5. F100.",
        "M103",
        "G0 Z50.",
        "G1 Z-5. F100.",
        "G0 X60. Y9.",
        "M2",
    ];
    not_silent(OKUMA, &okuma, (6, 7));
}

/// The R point of a cycle that runs counts in the units and in the mode it was written in (5a-43).
#[test]
fn an_r_point_in_other_units_or_under_g91_does_not_count() {
    let lines = |entry: &str, between: &'static str| {
        // The Brother data has no `G20` and `G21`.
        let start = match entry {
            BROTHER => "G17 G90 G54 G0 X30. Y7. Z50.",
            _ => "G17 G21 G90 G54 G0 X30. Y7. Z50.",
        };
        [
            start,
            "G98 G81 X30. Z-10. R-5. F100.",
            between,
            "G90 G80",
            "G1 Z-1. F10.",
            "G0 X2. Y1.",
            "M30",
        ]
    };
    for entry in [MILL, HAAS, MAZAK, BROTHER] {
        not_silent(entry, &lines(entry, "G91 X10."), (5, 6));
        if entry != BROTHER {
            not_silent(entry, &lines(entry, "G20 X1.5"), (5, 6));
        }
        both_change(entry, &lines(entry, "X40."), (5, 6));
        both_change(entry, &lines(entry, "G90 X40."), (5, 6));
    }
}

/// `G53`, `G28` and `G30` take the length of the tool off, so `G43 H1` behind them moves the zero
/// of Z again (5a-43).
#[test]
fn a_machine_position_takes_the_length_of_the_tool_off() {
    for entry in [MILL, HAAS, MAZAK, BROTHER] {
        for home in ["G53 G0 Z0.", "G28 Z0."] {
            let lines = [
                "G17 G90 G54 G0 X30. Y7.",
                "G43 H1 Z50.",
                home,
                "G0 Z50.",
                "X30. Y7.",
                "G1 Z-5. F100.",
                "G0 Z50.",
                "G43 H1",
                "G1 Z0. F100.",
                "G0 X60. Y9.",
                "M30",
            ];
            not_silent(entry, &lines, (9, 10));
        }
    }
}

/// Whether the tool goes down in the block of a dwell is not known, so the depth does not count
/// (5a-43).
#[test]
fn a_depth_in_the_block_of_a_dwell_does_not_count() {
    let lines = |down: &'static str| {
        [
            "G17 G90 G15 H1 G0 X31. Y7. Z50.",
            "X30.",
            down,
            "G0 Z50.",
            "G1 Z0. F100",
            "G0 X60. Y9.",
            "M02",
        ]
    };
    both_change(OKUMA, &lines("G1 Z-5. F100"), (5, 6));
    for down in ["G4 F1 Z-5.", "Z-5. G4 F1"] {
        not_silent(OKUMA, &lines(down), (5, 6));
    }
}

// -- where the tool stands behind a cycle, a pattern or a word gEdit does not read (5a-67, 5a-62) --

/// The program of a control: the start with both axes at 50, `cut`, a move in X alone.
fn behind<'a>(entry: &str, cut: &[&'a str]) -> Vec<&'a str> {
    let (start, x): (&[&str], &str) = match entry {
        KLARTEXT => (
            &[
                "BEGIN PGM A MM",
                "TOOL CALL 1 Z S1000",
                "L Z+50 R0 FMAX M3",
                "L X+50 Y+50 R0 FMAX",
            ],
            "L X+20 F500",
        ),
        SINUMERIK => (
            &["G17 G90 G94", "S3000 M3", "G0 X50 Y50", "Z50"],
            "G90 G1 X20 F500",
        ),
        OKUMA => (
            &[
                "G17 G90 G94 G15 H1",
                "S1000 M3",
                "G0 X50. Y50.",
                "G56 H1 Z50.",
            ],
            "G90 G1 X20. F500",
        ),
        _ => (
            &["G17 G90 G94 G54", "S1000 M3", "G0 X50. Y50.", "G43 H1 Z50."],
            "G90 G1 X20. F500.",
        ),
    };
    let end = if entry == KLARTEXT {
        "END PGM A MM"
    } else {
        "M30"
    };
    [start, cut, &[x, end]].concat()
}

/// The move in X alone behind `cut`, selected by itself, is left as written: Rotate and Mirror
/// need the Y the tool stands at, and it is not known.
#[track_caller]
fn not_known_behind(entry: &str, cut: &[&str]) {
    let program = behind(entry, cut);
    let at = program.len() - 1;
    for name in ["rotate", "mirror 45"] {
        let answer = run(entry, name, &program, Some((at, at)));
        let what = format!("{entry} {name} behind {cut:?}: {:?}", answer.findings);
        assert!(answer.changed.is_empty(), "{what} {:?}", answer.changed);
        let refused = |(line, why, _): &(i64, String, String)| {
            *line == at as i64 && why == "position-unknown"
        };
        assert!(answer.findings.iter().any(refused), "{what}");
    }
}

/// The same move is changed: the tool stands at `y` behind `cut`.
#[track_caller]
fn known_behind(entry: &str, cut: &[&str], y: &str) {
    let program = behind(entry, cut);
    let at = program.len() - 1;
    for name in ["rotate", "mirror 45"] {
        let answer = run(entry, name, &program, Some((at, at)));
        let what = format!("{entry} {name} behind {cut:?}: {:?}", answer.findings);
        assert_eq!(answer.changed.len(), 1, "{what}");
        let sign = if name == "rotate" { "-" } else { "" };
        let new = &answer.changed[0];
        let found = new.split([' ', '+']).any(|word| {
            let x = word.strip_prefix('X').unwrap_or(word);
            x.trim_end_matches('.') == format!("{sign}{y}")
        });
        assert!(found, "{what} {new}");
    }
}

const POCKET3: &str = "POCKET3(50,0,2,-10,60,40,5,60,40,0,3,0.2,0.1,800,200,0,11)";

/// A Sinumerik cycle with positions of its own leaves the tool where the block does not say. The
/// manual gives no end position (840D sl NC programming, SW 4.94, p. 1033 for `POCKET3`).
#[test]
fn a_sinumerik_pocket_moves_the_tool_away() {
    not_known_behind(SINUMERIK, &[POCKET3]);
    not_known_behind(
        SINUMERIK,
        &["CYCLE76(50,0,2,-10,,60,40,5,60,40,0,3,0.2,0.1,800,200)"],
    );
    not_known_behind(
        SINUMERIK,
        &["CYCLE72(\"C1\",50,0,2,-10,5,0,0,500,200,11,41)"],
    );
    // Engraving, contour pocket, its predrilling and the open slot: no page says where they end in
    // the plane (p. 1045-1054, 1118-1120).
    for cut in [
        "CYCLE60(\"PART 1\",50,0,2,-0.3,,60,40,0,,,8,2,100,400,0,1252,0,100,10,2)",
        "CYCLE63(\"CUTS\",11,50,0,2,-10,800,200,5,3,0.2,0.1,0,0,0,4,1,3)",
        "CYCLE64(\"HOLES\",0,50,0,2,-10,150,5,0.2,0.1,0,\"MILL\",1,0,0,10,0)",
        "CYCLE899(50,0,2,-10,80,20,60,40,0,5,1.5,0.2,0.1,800,0,1001)",
    ] {
        not_known_behind(SINUMERIK, &["CYCLE62(\"C1\",0)", cut]);
        let modal = format!("MCALL {cut}");
        not_known_behind(SINUMERIK, &[&modal, "X60 Y40", "MCALL"]);
    }
    not_known_behind(SINUMERIK, &["HOLES2(0,0,30,0,60,6)"]);
}

/// The refusal names the line that moved the tool, the last one of several. Mirror about the Y axis
/// needs the X of a move in Y alone.
#[test]
fn the_refusal_names_the_cycle_that_moved_the_tool() {
    let pocket = |line| format!("line {line} (POCKET3(50,0,2,-10");
    for (cut, line) in [(&[POCKET3][..], 5), (&[POCKET3, "Z50", POCKET3][..], 7)] {
        let program = behind(SINUMERIK, cut);
        let at = program.len() - 1;
        leaves(
            SINUMERIK,
            "rotate",
            &program,
            Some((at, at)),
            (at as i64, "position-unknown", &pocket(line)),
        );
    }
    let program = [
        "G17 G90 G94",
        "G0 X50 Y50",
        "Z50",
        POCKET3,
        "G1 Y20 F500",
        "M30",
    ];
    leaves(
        SINUMERIK,
        "mirror",
        &program,
        Some((5, 5)),
        (5, "position-unknown", &pocket(4)),
    );
}

/// The line that is named is the one that has moved the axis of the refusal, and the text says in
/// which axes: a later line that moves Z or X alone has not opened Y.
#[test]
fn the_refusal_names_the_line_that_moved_the_axis() {
    let names = |cut: &[&str], first: &str, says: &str| {
        let start = ["G17 G90 G94", "S3000 M3", "G0 X50 Y50", "Z50"];
        let program = [&start[..], cut, &[first, "M30"]].concat();
        let at = program.len() - 1;
        leaves(
            SINUMERIK,
            "rotate",
            &program,
            Some((at, at)),
            (at as i64, "position-unknown", says),
        );
    };
    let y = format!("line 5 ({POCKET3}) moves the tool in Y, and gEdit");
    names(&[POCKET3, "G74 Z1=0"], "G1 X20 F500", &y);
    names(&[POCKET3, "G0 X70", "POS[X]=20"], "G1 X20 F500", &y);
    names(
        &["POS[X]=20"],
        "G1 Y20 F500",
        "line 5 (POS[X]=20) moves the tool in X, and gEdit",
    );
}

/// A modal cycle runs at the positions below it: the block that switches it off stands where the
/// last pocket ended. A drilling cycle ends over its hole.
#[test]
fn a_modal_pocket_moves_the_tool_away_where_it_runs() {
    let modal = format!("MCALL {POCKET3}");
    not_known_behind(SINUMERIK, &[&modal, "X60 Y40", "MCALL"]);
    known_behind(SINUMERIK, &[&modal, "MCALL"], "50");
    known_behind(
        SINUMERIK,
        &["MCALL CYCLE81(50,0,2,-5)", "X60 Y40", "MCALL"],
        "40",
    );
    not_known_behind(
        SINUMERIK,
        &["MCALL CYCLE81(50,0,2,-5)", "HOLES1(0,0,0,10,10,3)", "MCALL"],
    );
}

/// Both axes written again: the tool stands there, whatever ran above.
#[test]
fn a_position_written_again_counts_behind_a_pocket() {
    known_behind(SINUMERIK, &[POCKET3, "G0 X11 Y12"], "12");
    known_behind(
        KLARTEXT,
        &[
            "CYCL DEF 256 STUD Q218=60 Q219=20",
            "CYCL CALL",
            "L X+11 Y+12 R0 FMAX",
        ],
        "12",
    );
}

/// A selection that starts from where the pocket left the tool, with a distance, an arc, a plunge or
/// a hole, is refused as it was while the tool was taken for standing at the call: that point is not
/// known, and it does not move with the selection either.
#[test]
fn a_selection_that_starts_behind_a_pocket_goes_on_being_refused() {
    for first in [
        "G91 G1 X20 F500",
        "G2 X30 Y30 CR=40 F100",
        "G1 Z-5 F100",
        "CYCLE81(50,0,2,-5)",
    ] {
        let start = ["G17 G90 G94", "G0 X50 Y30", "Z50", POCKET3, first];
        let program = [&start[..], &["G90 X30 Y40", "M30"]].concat();
        for name in ["rotate", "mirror", "mirror 45"] {
            let said = if first.starts_with("G1 Z") || first.starts_with('C') {
                "where the lines above leave it"
            } else {
                "that point is not moved with the selection"
            };
            leaves(
                SINUMERIK,
                name,
                &program,
                Some((5, 6)),
                (5, "selection-start", said),
            );
        }
    }
}

/// The drilling cycles of every control end over the hole, so a pattern with one axis in a block
/// goes on being changed.
#[test]
fn a_drilling_cycle_ends_over_its_hole() {
    for entry in [MILL, HAAS, MAZAK, BROTHER] {
        let drill = "G98 G81 X60. Y40. Z-5. R2. F100.";
        known_behind(entry, &[drill, "X70.", "G80"], "40");
        known_behind(
            entry,
            &["G98 G83 X60. Y40. Z-5. R2. Q1. F100.", "Y45.", "G80"],
            "45",
        );
        known_behind(
            entry,
            &["G98 G76 X60. Y40. Z-5. R2. Q1. F100.", "G80"],
            "40",
        );
    }
    for code in ["G81", "G281", "G284"] {
        let drill = format!("{code} X60. Y40. Z-5. R2. F100");
        known_behind(OKUMA, &["G71 Z50.", &drill, "X70.", "G80"], "40");
    }
    for call in [
        "CYCLE81(50,0,2,-5)",
        "CYCLE840(50,0,2,-5,,0.5,4,3,0,0)",
        "CYCLE86(50,0,2,-5)",
    ] {
        known_behind(SINUMERIK, &["X60 Y40", call], "40");
    }
    let drill =
        "CYCL DEF 200 DRILLING Q200=2 Q201=-5 Q206=100 Q202=2 Q210=0 Q203=+0 Q204=50 Q211=0";
    known_behind(KLARTEXT, &[drill, "CYCL CALL"], "50");
    known_behind(
        KLARTEXT,
        &[drill, "L X+60 Y+40 R0 FMAX M99", "L X+70 M99"],
        "40",
    );
    known_behind(
        KLARTEXT,
        &[drill, "L X+60 Y+40 R0 FMAX M89", "L X+70", "M99"],
        "40",
    );
}

/// The cycles of Klartext that end where they were called, and those the manual says end somewhere
/// else, says nothing of, or gEdit has no description of (TNC 640, cycles, 892905-18: 252 back to
/// the middle p. 179-180, 253 p. 187, 256 p. 197-198).
#[test]
fn a_klartext_cycle_counts_where_it_is_called() {
    let calls: [&[&str]; 3] = [
        &["CYCL CALL"],
        &["L X+60 Y+40 R0 FMAX M99"],
        &["L X+60 Y+40 R0 FMAX M89", "L X+60 Y+40", "M99"],
    ];
    let slots = [
        "CYCL DEF 253 SLOT Q218=60 Q219=20",
        "CYCL DEF 256 STUD Q218=60 Q219=20",
        "CYCL DEF 232 FACE MILLING Q225=+0 Q226=+0 Q227=+0 Q218=60 Q219=20",
        "CYCL DEF 272 OCM Q200=2",
        "CYCL DEF 999 OWN Q200=2",
        "SEL CYCLE \"A.H\"",
    ];
    for define in slots {
        // Defined and not called: the tool stays.
        known_behind(KLARTEXT, &[define], "50");
        for call in calls {
            not_known_behind(KLARTEXT, &[&[define], call].concat());
        }
    }
    // The pockets go back to the point they were called at.
    for pocket in [
        "CYCL DEF 251 POCKET Q218=60 Q219=20 Q201=-5",
        "CYCL DEF 252 POCKET Q223=60 Q201=-5",
    ] {
        known_behind(KLARTEXT, &[pocket, "CYCL CALL"], "50");
        known_behind(KLARTEXT, &[pocket, "L X+60 Y+40 R0 FMAX M99"], "40");
    }
}

/// A call on a pattern, on a position of its own and of a program (cycle 12).
#[test]
fn a_klartext_pattern_or_program_moves_the_tool_away() {
    let drill =
        "CYCL DEF 200 DRILLING Q200=2 Q201=-5 Q206=100 Q202=2 Q210=0 Q203=+0 Q204=50 Q211=0";
    let circle = "PATTERN DEF CIRC1 (X+0 Y+0 D50 START+45 NUM8 Z+0)";
    not_known_behind(KLARTEXT, &[drill, circle, "CYCL CALL PAT FMAX"]);
    // The definition alone moves nothing, and its `Y+0` is no place of the tool.
    known_behind(KLARTEXT, &[drill, circle], "50");
    for shape in ["POS", "ROW", "PAT", "FRAME", "CIRC", "PITCHCIRC"] {
        for open in [" (", "( ", "("] {
            let one = format!("{shape}1{open}X+2 Y+5 Z+0)");
            let row = format!("{one} ~");
            known_behind(KLARTEXT, &["PATTERN DEF ~", &row, &one], "50");
        }
    }
    not_known_behind(KLARTEXT, &[drill, "CYCL CALL POS X+60 Y+40 Z+0 FMAX"]);
    let holes = "CYCL DEF 220 POLAR PATTERN Q216=+0 Q217=+0 Q244=80 Q245=+0 Q241=8";
    not_known_behind(KLARTEXT, &[drill, holes]);
    let program = ["CYCL DEF 12.0 PGM CALL", "CYCL DEF 12.1 PGM ABC"];
    known_behind(KLARTEXT, &program, "50");
    not_known_behind(KLARTEXT, &[&program[..], &["CYCL CALL"]].concat());
    not_known_behind(
        KLARTEXT,
        &[&program[..], &["L X+60 Y+40 R0 FMAX M99"]].concat(),
    );
}

/// A pocket or a circle of holes of the other controls, with and without a radius in the block, and
/// the cycles nobody describes.
#[test]
fn a_pocket_or_a_circle_of_holes_moves_the_tool_away() {
    not_known_behind(HAAS, &["G12 I10. Z-5. F100."]);
    not_known_behind(HAAS, &["G150 P5 X50. Y50. Z-5. R2. I3. Q1. D1 F100."]);
    not_known_behind(HAAS, &["G153 X60. Y40."]);
    let modal = ["G81 Z-5. R2. F100. L0", "G70 I20. J0. L6", "G80"];
    not_known_behind(HAAS, &modal);
    not_known_behind(
        MAZAK,
        &["G81 Z-5. R2. F100. L0", "G34.1 X0. Y0. I20. J0. K6", "G80"],
    );
    // The offset makes the move longer or shorter than it is written.
    not_known_behind(MAZAK, &["G45 Y40. D1"]);
    known_behind(MAZAK, &["G45 X60. D1"], "50");
    not_known_behind(MAZAK, &["G48 G0 X60. Y40. D1"]);
    not_known_behind(
        BROTHER,
        &["G81 Z-5. R2. F100. K0", "G36 X0. Y0. I20. J0. K6", "G80"],
    );
    not_known_behind(OKUMA, &["G33 X60. Y40. Z-5. R2. F100", "G80"]);
    not_known_behind(
        OKUMA,
        &["G81 Z-5. R2. F100 NCYL", "BHC X0. Y0. I20. J0. K6", "G80"],
    );
}

/// In a column of pockets the refusal names the cycle, not the open Y: with `X60 Y20` written out the
/// block would still be refused.
#[test]
fn a_column_of_pockets_is_refused_for_the_cycle() {
    let modal = format!("MCALL {POCKET3}");
    let program = [
        "G17 G90 G94",
        "G0 X50 Y50 Z50",
        &modal,
        "X20 Y20",
        "X60",
        "MCALL",
        "M30",
    ];
    let answer = run(SINUMERIK, "rotate", &program, None);
    let reasons: Vec<&str> = answer
        .findings
        .iter()
        .map(|(_, why, _)| why.as_str())
        .collect();
    assert_eq!(reasons, ["cycle-position"; 3], "{:?}", answer.findings);
}

/// The Fanuc mill: a grinding cycle cuts in along an axis its block does not write (B-64484EN-2,
/// p. 125-126 and 131-135), `G37` ends where the sensor answers, and a repeated subprogram where its
/// last run ends. A code that moves nothing, or not that axis, keeps the point.
#[test]
fn a_fanuc_code_that_moves_an_axis_by_other_words_moves_the_tool_away() {
    for cycle in ["G75", "G77", "G78", "G79"] {
        let block = format!("{cycle} I1. J1. K5. X60. R100. F1000.");
        not_known_behind(MILL, &[&block]);
        not_known_behind(MILL, &[&block, "M8", "G0 Z50."]);
        known_behind(MILL, &[&block, "G0 X60. Y40."], "40");
    }
    not_known_behind(MILL, &["G72.1 P100 L3 X60. Y40. R30."]);
    not_known_behind(MILL, &["G72.2 P100 L3 I10. J5."]);
    not_known_behind(MILL, &["G2.2 X60. I10. J5. R10. F100."]);
    for code in ["G37 Y40.", "G45 Y40. D5", "G48 G0 X60. Y40. D5"] {
        not_known_behind(MILL, &[code]);
    }
    let kept = [
        "G37 Z-50.",
        "G45 X60. D5",
        "G81.1 Z-5. Q-10. R2. F100.",
        "G40.1",
        "G160",
    ];
    for code in kept {
        known_behind(MILL, &[code], "50");
    }
    // An arc in the plane of X and Z does not touch Y.
    known_behind(BROTHER, &["G102 X60. Z-5. I7. K8. F200."], "50");
}

/// A program of the user, or a cycle nobody describes, called at every position (Sinumerik `MCALL`
/// with a name). A block that only sets something keeps the point.
#[test]
fn a_program_called_at_every_position_moves_the_tool_away() {
    for call in ["L10", "MYDRILL(5)", "ABC", "CYCLE977(1,2)"] {
        let modal = format!("MCALL {call}");
        not_known_behind(SINUMERIK, &[&modal, "X60 Y40", "MCALL"]);
    }
    known_behind(
        SINUMERIK,
        &["MCALL CYCLE82(50,0,2,-5)", "X60 Y40", "MCALL"],
        "40",
    );
    known_behind(SINUMERIK, &["MCALL ABC", "MCALL"], "50");
    known_behind(SINUMERIK, &["CYCLE832(0.05,1)"], "50");
    known_behind(SINUMERIK, &["CYCLE800()"], "50");
}

/// Words that move the tool and are no position to gEdit (Sinumerik).
#[test]
fn a_sinumerik_word_that_is_not_read_moves_the_tool_away() {
    not_known_behind(SINUMERIK, &["G0 RP=50 AP=30"]);
    not_known_behind(SINUMERIK, &["G111 X0 Y0", "G0 RP=50 AP=30"]);
    not_known_behind(SINUMERIK, &["G74 X1=0 Y1=0"]);
    not_known_behind(SINUMERIK, &["G75 FP=1 Y1=0"]);
    not_known_behind(SINUMERIK, &["POS[Y]=20"]);
    not_known_behind(SINUMERIK, &["POSA[Y]=20"]);
    not_known_behind(
        SINUMERIK,
        &["AA:", "X20 Y30", "BB:", "X50 Y50", "REPEAT AA BB"],
    );
    not_known_behind(SINUMERIK, &["AA: X20 Y30", "X50 Y50", "REPEATB AA"]);
    // Measuring stops at the touch, or goes on to the written end.
    not_known_behind(SINUMERIK, &["MEAS=1 G1 Y40 F100"]);
    not_known_behind(SINUMERIK, &["MEASA[Y]=(1,1) G1 Y40 F100"]);
    known_behind(SINUMERIK, &["MEAW=1 G1 Y40 F100"], "40");
    known_behind(SINUMERIK, &["MEAS=1 G1 Z-10 F100"], "50");
    // The turn needs Y alone: X moved, and the block writes it again.
    known_behind(SINUMERIK, &["POS[X]=20"], "50");
    known_behind(
        SINUMERIK,
        &["AA:", "X20 Y30", "X50 Y50", "REPEAT AA P=2"],
        "50",
    );
}

/// A straight line with an angle writes one axis, and the control calculates the other (`ANG=`, 840D
/// sl NC programming, SW 4.94, p. 211-215; Mazak `,A45.`). What the block writes counts.
#[test]
fn a_line_with_an_angle_moves_the_axis_it_leaves_out() {
    not_known_behind(SINUMERIK, &["G1 X60 ANG=45 F500"]);
    not_known_behind(SINUMERIK, &["G1 ANG=45 F500", "X60 ANG=10"]);
    not_known_behind(SINUMERIK, &["AX[Y]=60"]);
    not_known_behind(SINUMERIK, &["OS[Y]=1"]);
    not_known_behind(SINUMERIK, &["POLY PO[X]=(60) PO[Y]=(40,2)"]);
    not_known_behind(MAZAK, &["G1 X60. ,A45. F500."]);
    known_behind(SINUMERIK, &["G1 Y40 ANG=45 F500"], "40");
    known_behind(SINUMERIK, &["G1 X60 Y40 ANG=45 F500"], "40");
    // Words that say something else about the move.
    known_behind(SINUMERIK, &["G1 X60 FFWON FA[Y]=100 F=500"], "50");
    known_behind(SINUMERIK, &["G1 X60 S2=500 M1=3 OVR=50 D1 F500"], "50");
    known_behind(HAAS, &["G1 X60. ,R5. F500."], "50");
    known_behind(KLARTEXT, &["L X+60 R0 F AUTO M8 M120 LA3"], "50");
}

/// A free contour element ends where the control calculates it, its pole moves nothing, and a
/// probing cycle ends where its data says (Klartext).
#[test]
fn a_free_contour_element_ends_where_the_control_calculates() {
    for cut in [
        "FL X+10",
        "FC DR+ R10",
        "FLT",
        "FCT DR+ R15 CCX+50",
        "DEP LT LEN20 F100",
    ] {
        not_known_behind(KLARTEXT, &[cut]);
    }
    known_behind(KLARTEXT, &["FL X+10 Y+12"], "12");
    known_behind(KLARTEXT, &["FPOL X+20 Y+30"], "50");
    // Cycles 0 and 1 go back to the written position (TNC 640, cycles, 892905-18, p. 736-737).
    for probe in ["Z-", "X-"] {
        let line = format!("TCH PROBE 0.0 REF PLANE Q5 {probe}");
        known_behind(KLARTEXT, &[&line, "TCH PROBE 0.1 X+5 Y+8 Z-5"], "8");
    }
    not_known_behind(KLARTEXT, &["TCH PROBE 412 DATUM INSIDE CIRCLE Q321=+5"]);
}

/// Expand Drilling Cycles leaves out the position of a hole the tool stands over already. Behind a
/// cycle that has moved the tool it writes it: `G98 Z2.` drilled where the cycle had ended.
#[test]
fn expand_writes_the_position_of_a_hole_behind_a_cycle_that_moved_the_tool() {
    let program = |cycle: &'static str| {
        [
            "G17 G90 G94 G54",
            "S1000 M3",
            "G0 X50. Y50.",
            "G43 H1 Z50.",
            cycle,
            "G0 Z50.",
            "G98 G81 X50. Y50. Z-5. R2. F100.",
            "G80",
            "M30",
        ]
    };
    let first = |cycle| run(HAAS, "expand", &program(cycle), Some((7, 8))).changed[0].clone();
    assert_eq!(first("G153"), "7: G98 X50. Y50.");
    assert_eq!(first("M8"), "7: G98 Z2.");
    // A measuring move along Z leaves X and Y where they were: the hole has its position.
    let measured = [
        "G17 G90 G94",
        "S1000 M3",
        "G0 X50 Y50",
        "Z50",
        "MEAS=1 G1 Z-10 F100",
        "G0 Z50",
        "CYCLE81(50,0,2,-5)",
        "M30",
    ];
    let answer = run(SINUMERIK, "expand", &measured, Some((7, 7)));
    assert!(!answer.changed.is_empty(), "{:?}", answer.findings);
}
