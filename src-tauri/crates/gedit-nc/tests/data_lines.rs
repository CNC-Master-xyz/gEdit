//! The lines of a data entry (Fanuc `G10 L52` … `G11`) and the built-in commands: what stands
//! there is written into the control, so no command may read a tool, a feed or a position from it.
//! Each program is run twice, once with the data lines as they are and once with nothing but plain
//! parameter numbers in them, and the two answers have to be the same.

use std::path::{Path, PathBuf};

use gedit_nc::backplot;
use gedit_nc::commands;
use gedit_nc::json::{Json, Obj};
use gedit_nc::{lex, run};

const MILL: &str = "fanuc-gcode";
const LATHE: &str = "fanuc-lathe";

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

/// The context of a run on the lines `from` to the last of `program`.
fn context(id: &str, params: &[(&str, Json)], program: &[&str], from: usize) -> Json {
    let resolved =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../tests/fixtures/resolved");
    let effective = load(&resolved.join(format!("effective/{id}/defaults.json")));
    let codes = effective.get("codes").as_str().expect("codes");
    let codes = load(&resolved.join(format!("codes/{codes}.json")));
    let texts = |lines: &[&str]| Json::Arr(lines.iter().map(|line| Json::from(*line)).collect());
    let mut input = vec![
        ("startLine", Json::Int(from as i64)),
        ("endLine", Json::Int(program.len() as i64)),
        (
            "scope",
            Json::from(if from > 1 { "selection" } else { "document" }),
        ),
    ];
    if from > 1 {
        input.push(("precedingLines", texts(&program[..from - 1])));
        input.push(("followingLines", texts(&[])));
    }
    object(vec![
        ("contract", Json::Int(2)),
        ("input", object(input)),
        ("params", object(params.to_vec())),
        ("profile", effective.get("profile").clone()),
        ("codes", codes.get("codes").clone()),
        ("machine", effective.get("machine").clone()),
    ])
}

/// What `command` answers for the lines `from` to the last of `program`.
fn answer(id: &str, command: &str, params: &[(&str, Json)], program: &[&str], from: usize) -> Json {
    let context = context(id, params, program, from);
    let lines: Vec<String> = program[from - 1..].iter().map(|l| l.to_string()).collect();
    let outcome = commands::run(command, &context, &lines).expect("a command");
    assert_eq!(outcome.code, 0, "{command}: {}", outcome.stderr);
    Json::parse(&outcome.stdout).expect("a JSON answer")
}

/// `program` with every line behind a `G10 L` up to the next `G11` as a plain parameter line.
fn emptied<'a>(program: &[&'a str]) -> Vec<&'a str> {
    let mut on = false;
    let mut out = Vec::new();
    for line in program {
        let ends = line.contains("G11");
        out.push(if on && !ends { "N9999 R1" } else { *line });
        on = (on && !ends) || line.contains("G10 L");
    }
    out
}

/// Tool List, the whole program and a selection below the data: no tool, no unit and no
/// description of a data line.
#[test]
fn the_tool_list_reads_nothing_from_a_data_line() {
    let program = [
        "O1",
        "G21 G99",
        "G97 S1000 M3",
        "G10 L75 P1",
        "N1 T303 (DRILL)",
        "G96 G20 G98 S250 F900.",
        "G11",
        "T0404 M6",
        "G1 X20. F0.1",
        "M30",
    ];
    for id in [MILL, LATHE] {
        for from in [1, 7, 8] {
            let got = answer(id, "tool_list", &[], &program, from);
            let want = answer(id, "tool_list", &[], &emptied(&program), from);
            assert_eq!(got.dump(), want.dump(), "{id} from line {from}");
            assert!(!got.dump().contains("DRILL"), "{id} from line {from}");
        }
    }
}

/// The commands on contours ask which block numbers the program has: a parameter number is none.
#[test]
fn a_parameter_number_is_no_block_number() {
    let effective = "../../../tests/fixtures/resolved/effective/fanuc-lathe/defaults.json";
    let effective = load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(effective));
    let profile = lex::compile_profile(effective.get("profile")).expect("a profile");
    let lines = |lines: &[&str]| -> Vec<String> { lines.iter().map(|l| l.to_string()).collect() };
    // The entry opens above the scope and runs on into it.
    let above = lines(&["N10 G10 L52", "N100 P1 R20000"]);
    let scope = lines(&["N110 R1", "N20 G11", "N100 G0 X20."]);
    let below = lines(&["G10 L75 P1", "N30 (POCKET)", "G11", "N40 M30"]);
    let found = run::block_numbers(&profile, &above, &scope, 3, &below, &[]);
    assert_eq!(found.scope, [("100".to_string(), vec![5])]);
    assert_eq!(found.outside, ["10", "40"]);
    assert_eq!(found.carried.len(), 3);
}

/// The part of an answer that says what was read: the rows, the text and the findings.
fn read_of(answer: &Json) -> String {
    let of = |key: &str| answer.get(key).dump();
    format!("{} {} {}", of("rows"), of("text"), of("findings"))
}

/// A program with a position word on its data lines, for the commands that follow the positions.
const POSITIONS: [&str; 12] = [
    "O1",
    "G21 G90 G17 G54 G94",
    "G0 X10. Y10. Z5.",
    "G1 X20. F200.",
    "G10 L75 P1",
    "N1 X900. Y900. Z900.",
    "G91 G2 X800. F9000.",
    "N2 Z-700. R5",
    "G11",
    "G0 X30. Y20. Z50.",
    "G1 X40. Y20. Z1.",
    "M30",
];

/// Extents, Statistics and Time and the Backplot: a data line is no position and no motion.
#[test]
fn the_reports_find_no_position_on_a_data_line() {
    let time = [
        ("motionUnits", Json::from("mm")),
        ("rapidX", Json::Int(30000)),
        ("rapidY", Json::Int(30000)),
        ("rapidZ", Json::Int(20000)),
        ("rapidKind", Json::from("straight")),
        ("toolChange", Json::Int(4)),
    ];
    let plain = emptied(&POSITIONS);
    for (command, params) in [("extents", &[][..]), ("time_estimate", &time[..])] {
        for from in [1, 4, 7, 10] {
            let got = answer(MILL, command, params, &POSITIONS, from);
            let want = answer(MILL, command, params, &plain, from);
            assert_eq!(read_of(&got), read_of(&want), "{command} from {from}");
            for value in ["900", "800", "700"] {
                assert!(
                    !read_of(&got).contains(value),
                    "{command} from {from}: {value}"
                );
            }
        }
    }
    let plot = |program: &[&str]| {
        let lines: Vec<String> = program.iter().map(|line| line.to_string()).collect();
        backplot::compute(&context(MILL, &[], program, 1), &lines).expect("a backplot")
    };
    assert_eq!(plot(&POSITIONS), plot(&plain));
}

/// Translate, Rotate and Mirror: the value of a data line stays, for the whole program and for a
/// selection that starts inside the data, and the program below it is changed as without the data.
#[test]
fn no_command_moves_the_value_of_a_data_line() {
    let shift = [
        ("dx", Json::from("1")),
        ("dy", Json::from("2")),
        ("dz", Json::from("3")),
    ];
    let turn = [
        ("cx", Json::from("0")),
        ("cy", Json::from("0")),
        ("angle", Json::from("90")),
    ];
    let flip = [
        ("about", Json::from("auto")),
        ("px", Json::from("0")),
        ("py", Json::from("0")),
        ("z0", Json::from("0")),
        ("angle", Json::from("0")),
    ];
    let plain = emptied(&POSITIONS);
    let commands = [
        ("translate", &shift[..]),
        ("rotate", &turn[..]),
        ("mirror", &flip[..]),
    ];
    for (command, params) in commands {
        // With the `G10` itself in the scope the command refuses: the block may set an offset.
        for from in [1, 4, 6, 7, 8, 9] {
            let changed = |program: &[&str]| -> (Vec<String>, String) {
                let ran = answer(MILL, command, params, program, from);
                let text = ran.get("text").as_str().expect("a text");
                let lines = text.split('\n').map(str::to_string).collect();
                (lines, ran.get("findings").dump())
            };
            let ((got, said), (want, plainly)) = (changed(&POSITIONS), changed(&plain));
            let what = format!("{command} from {from}: {got:?} {said}");
            assert_eq!(said, plainly, "{what}");
            assert_eq!(got[..] != POSITIONS[from - 1..], from > 5, "{what}");
            for (at, line) in got.iter().enumerate() {
                let number = from + at;
                if (6..=9).contains(&number) {
                    assert_eq!(line, POSITIONS[number - 1], "{what}");
                } else {
                    assert_eq!(line, &want[at], "{what}");
                }
            }
        }
    }
}

/// Expand Cycles drills no hole on a data line, and leaves the line.
#[test]
fn a_cycle_drills_no_hole_on_a_data_line() {
    let params = [
        ("peckRetract", Json::from("0.25")),
        ("peckClearance", Json::from("0.25")),
        ("motionUnits", Json::from("mm")),
    ];
    let program = [
        "O1",
        "G21 G90 G17 G54 G94",
        "G0 X10. Y10. Z5.",
        "G98 G81 X20. Z-5. R2. F100.",
        "G10 L75 P1",
        "N1 X900. Y900.",
        "G83 X800. Q3.",
        "G11",
        "X30.",
        "G80",
        "M30",
    ];
    let plain = emptied(&program);
    for from in [1, 6] {
        let got = answer(MILL, "expand_cycles", &params, &program, from);
        let want = answer(MILL, "expand_cycles", &params, &plain, from);
        let text = |answer: &Json| answer.get("text").as_str().expect("a text").to_string();
        let kept = text(&got)
            .replace("N1 X900. Y900.", "N9999 R1")
            .replace("G83 X800. Q3.", "N9999 R1");
        assert_eq!(kept, text(&want), "from {from}");
        assert!(
            text(&got).contains("N1 X900. Y900.") == (from <= 6),
            "from {from}"
        );
        assert_eq!(
            got.get("findings").dump(),
            want.get("findings").dump(),
            "from {from}"
        );
    }
}

/// A block a jump goes to and the contour a cycle names are blocks of the program: a parameter with
/// the same number takes no part.
#[test]
fn a_parameter_number_is_no_target() {
    let shift = [
        ("dx", Json::from("1")),
        ("dy", Json::from("")),
        ("dz", Json::from("1")),
    ];
    let contour = [
        "O1",
        "G21 G18 G99 G97 S500 M3",
        "G10 L52",
        "N100 P1 R20000",
        "N110 R1",
        "G11",
        "T0101",
        "G0 X60. Z2.",
        "G71 U2. R1.",
        "G71 P100 Q110 U0.4 W0.1 F0.2",
        "N100 G0 X20.",
        "N110 G1 X50. Z-10. F0.1",
        "G70 P100 Q110",
        "M30",
    ];
    let jump = |to: &'static str| {
        [
            "O1",
            "G21 G90 G17 G54 G94",
            "G0 X10. Y10. Z5.",
            to,
            "G91",
            "G10 L52",
            "N100 P1 R1",
            "N200 P1 R1",
            "G11",
            "G90 G1 X30. F100.",
            "N100 G1 X40.",
            "N200 G1 Y40.",
            "M30",
        ]
    };
    let known = jump("IF [#1 EQ 1] GOTO 100");
    let unknown = jump("IF [#1 EQ 1] GOTO #2");
    for (id, program) in [
        (LATHE, &contour[..]),
        (MILL, &known[..]),
        (MILL, &unknown[..]),
    ] {
        for from in [1, 7, 10] {
            let got = answer(id, "translate", &shift, program, from);
            let want = answer(id, "translate", &shift, &emptied(program), from);
            let same = |answer: &Json| answer.get("findings").dump();
            assert_eq!(same(&got), same(&want), "{} from {from}", program[3]);
        }
    }
}

/// The lines `from` to `to` of `program`, run by `command`: the text it answers and its findings.
fn on_lines(
    command: &str,
    params: &[(&str, Json)],
    program: &[&str],
    range: (usize, usize),
) -> (Vec<String>, Json) {
    on_lines_of(MILL, command, params, program, range)
}

fn on_lines_of(
    id: &str,
    command: &str,
    params: &[(&str, Json)],
    program: &[&str],
    (from, to): (usize, usize),
) -> (Vec<String>, Json) {
    let context = context(id, params, program, from);
    let mut input = context.get("input").as_obj().expect("an input").clone();
    input.insert("endLine", Json::Int(to as i64));
    if (from, to) != (1, program.len()) {
        let texts =
            |lines: &[&str]| Json::Arr(lines.iter().map(|line| Json::from(*line)).collect());
        input.insert("scope", Json::from("selection"));
        input.insert("precedingLines", texts(&program[..from - 1]));
        input.insert("followingLines", texts(&program[to..]));
    }
    let mut whole = context.as_obj().expect("a context").clone();
    whole.insert("input", Json::Obj(input));
    let lines: Vec<String> = program[from - 1..to]
        .iter()
        .map(|l| l.to_string())
        .collect();
    let outcome = commands::run(command, &Json::Obj(whole), &lines).expect("a command");
    assert_eq!(outcome.code, 0, "{command}: {}", outcome.stderr);
    let answer = Json::parse(&outcome.stdout).expect("a JSON answer");
    let text = answer.get("text").as_str().unwrap_or("").to_string();
    (text.split('\n').map(str::to_string).collect(), answer)
}

/// The rows of an answer about a data entry without its end code: (line, severity, message).
fn open_rows(answer: &Json) -> Vec<(i64, String, String)> {
    let text = |row: &Json, key: &str| row.get(key).as_str().unwrap_or("").to_string();
    let rows = answer.get("findings").items().iter();
    rows.filter(|row| text(row, "message").contains("has no G11"))
        .map(|row| {
            let line = row.get("line").as_int().expect("a line");
            (line, text(row, "severity"), text(row, "message"))
        })
        .collect()
}

/// The warning at an opening block below the scope, whose data has no end.
fn behind(opening: &str, line: i64, changed: bool) -> String {
    format!(
        "The data that starts with {opening} on line {line} has no G11, so gEdit cannot see what the program does behind it. {}.",
        if changed {
            "Undo the change, add the G11 and run the command again, or check the moves, taps and threads below it: they may go on from a position, a feed or a speed changed here"
        } else {
            "Add the G11 and run the command again"
        }
    )
}

/// The commands that change a program, each with a form that changes something.
fn changing() -> Vec<(&'static str, Vec<(&'static str, Json)>)> {
    let text = |rows: &[(&'static str, &str)]| -> Vec<(&'static str, Json)> {
        rows.iter()
            .map(|(key, value)| (*key, Json::from(*value)))
            .collect()
    };
    let mut add = text(&[("operation", "add"), ("operand", "2")]);
    add.push(("addresses", Json::Arr(vec![Json::from("X")])));
    let flip = [
        ("about", "auto"),
        ("px", "0"),
        ("py", "0"),
        ("z0", "0"),
        ("angle", "0"),
    ];
    let drill = [
        ("peckRetract", "0.25"),
        ("peckClearance", "0.25"),
        ("motionUnits", "mm"),
    ];
    vec![
        ("translate", text(&[("dx", "1"), ("dy", "2"), ("dz", "3")])),
        ("rotate", text(&[("cx", "0"), ("cy", "0"), ("angle", "90")])),
        ("mirror", text(&flip)),
        ("expand_cycles", text(&drill)),
        ("scale_feed", text(&[("percent", "200")])),
        ("scale_speed", text(&[("percent", "200")])),
        ("address_arithmetic", add),
    ]
}

/// The reports with a form.
fn reports() -> Vec<(&'static str, Vec<(&'static str, Json)>)> {
    let time = vec![
        ("motionUnits", Json::from("mm")),
        ("rapidX", Json::Int(30000)),
        ("rapidY", Json::Int(30000)),
        ("rapidZ", Json::Int(20000)),
        ("rapidKind", Json::from("straight")),
        ("toolChange", Json::Int(4)),
    ];
    vec![("extents", Vec::new()), ("time_estimate", time)]
}

/// Two programs in one file, the first with a tool life group whose `G11` is missing.
const OPEN: [&str; 17] = [
    "%",
    "O1",
    "G10 L3 P1",
    "T1 L50",
    "G90 G54 G21 G94 G17",
    "G0 X10. Y10. Z5.",
    "G98 G81 X20. Z-5. R2. F100.",
    "G80",
    "M30",
    "",
    "O2",
    "G90 G54 G21 G94 G17",
    "G0 X10. Y10. Z5.",
    "G98 G81 X20. Z-5. R2. F200.",
    "G80",
    "M30",
    "%",
];

/// Without its `G11` nobody knows where the data ends: a command that would leave the lines
/// below as they are, or change them, does neither and says why, at the `G10`.
#[test]
fn a_data_entry_without_its_end_code_refuses_the_change() {
    let zero = |keys: &[&'static str]| -> Vec<(&'static str, Json)> {
        keys.iter().map(|key| (*key, Json::from("0"))).collect()
    };
    let mut shift = zero(&["dy", "dz"]);
    shift.push(("dx", Json::from("5")));
    let mut turn = zero(&["cx", "cy"]);
    turn.push(("angle", Json::from("90")));
    let mut flip = zero(&["px", "py", "z0", "angle"]);
    flip.push(("about", Json::from("auto")));
    let drill = vec![
        ("peckRetract", Json::from("0.25")),
        ("peckClearance", Json::from("0.25")),
        ("motionUnits", Json::from("mm")),
    ];
    let closed: Vec<&str> = OPEN
        .iter()
        .map(|line| if *line == "T1 L50" { "G11" } else { *line })
        .collect();
    for (command, params) in [
        ("translate", shift),
        ("rotate", turn),
        ("mirror", flip),
        ("expand_cycles", drill),
    ] {
        // The whole file, a part of the data and a scope that runs on into the next program.
        for (from, to) in [(1, 17), (3, 3), (5, 9), (5, 17), (7, 7)] {
            let (text, answer) = on_lines(command, &params, &OPEN, (from, to));
            let what = format!("{command}, lines {from} to {to}: {}", answer.dump());
            assert_eq!(text, OPEN[from - 1..to], "{what}");
            let rows = answer.get("findings").items();
            assert_eq!(rows.len(), 1, "{what}");
            assert_eq!(
                rows[0].get("reason").as_str(),
                Some("data-entry-open"),
                "{what}"
            );
            let open = "that starts with G10 L3 on line 3 has no G11, so gEdit cannot tell where the program goes on.";
            assert_eq!(
                open_rows(&answer),
                [(
                    3,
                    "error".to_string(),
                    format!("The data {open} Add the G11, or select only lines above line 3 or in the next program.")
                )],
                "{what}"
            );
            let message = answer.get("message").as_str().expect("a message");
            assert!(
                message.starts_with(&format!("Nothing was changed: the data {open}")),
                "{what}"
            );
        }
        // The program below is changed as ever, and so is one whose `G11` stands below the scope.
        let (text, answer) = on_lines(command, &params, &OPEN, (11, 17));
        assert_ne!(text, OPEN[10..], "{command}: {}", answer.dump());
        assert_eq!(open_rows(&answer), []);
        let (text, answer) = on_lines(command, &params, &closed, (5, 17));
        assert_ne!(text, OPEN[4..], "{command}: {}", answer.dump());
        assert_eq!(open_rows(&answer), []);
        let mut late = OPEN;
        late[8] = "G11";
        let (text, answer) = on_lines(command, &params, &late, (5, 8));
        assert_eq!(text, OPEN[4..8], "{command}: {}", answer.dump());
        assert_eq!(open_rows(&answer), []);
    }
}

/// The reports read on, without the lines that count as data, and say so at the `G10`.
#[test]
fn a_report_names_a_data_entry_without_its_end_code() {
    let time = [
        ("motionUnits", Json::from("mm")),
        ("rapidX", Json::Int(30000)),
        ("rapidY", Json::Int(30000)),
        ("rapidZ", Json::Int(20000)),
        ("rapidKind", Json::from("straight")),
        ("toolChange", Json::Int(4)),
    ];
    let said = |left: &str| {
        format!("The data that starts with G10 L3 on line 3 has no G11, so gEdit reads every line below it, up to the next G11, the next program or the end of the file, as data: nothing there is {left}. Check whether the G11 is missing.")
    };
    for (command, params) in [("extents", &[][..]), ("time_estimate", &time[..])] {
        for scope in [(1, 17), (5, 9)] {
            let (_, answer) = on_lines(command, params, &OPEN, scope);
            let want = [(3, "warning".to_string(), said("counted"))];
            assert_eq!(open_rows(&answer), want, "{command} {scope:?}");
            assert!(answer.dump().contains("\"data-entry-open\""), "{command}");
        }
        let (_, answer) = on_lines(command, params, &OPEN, (11, 17));
        assert_eq!(open_rows(&answer), [], "{command}");
    }
    let lines: Vec<String> = OPEN.iter().map(|line| line.to_string()).collect();
    let plot = backplot::compute(&context(MILL, &[], &OPEN, 1), &lines).expect("a backplot");
    let plot = Json::parse(&plot).expect("a JSON answer");
    let open: Vec<&Json> = plot
        .get("notDrawn")
        .items()
        .iter()
        .filter(|row| row.get("reason").as_str() == Some("data-entry-open"))
        .collect();
    assert_eq!(open.len(), 1, "{}", plot.dump());
    assert_eq!(open[0].get("line").as_int(), Some(3));
    assert_eq!(open[0].get("detail").as_str(), Some(said("drawn").as_str()));
}

/// Scale Feed, Scale Speed and Address Arithmetic look for the taps of the whole program. Behind a
/// `G10` without its `G11` they see none, and a changed speed or feed would spoil the thread there.
#[test]
fn no_speed_and_no_feed_is_scaled_in_front_of_an_unread_tap() {
    let program = [
        "O1",
        "G21 G90 G17 G54 G94",
        "S500 M3 F500.",
        "G0 X10. Y10. Z5.",
        "G10 L50",
        "N1 R1",
        "G98 G84 X20. Z-5. R2.",
        "G80",
        "M30",
        "O2",
        "S500 M3 F500.",
        "M30",
    ];
    let percent = [("percent", Json::from("200"))];
    let twice = [
        ("addresses", Json::Arr(vec![Json::from("F")])),
        ("operation", Json::from("multiply")),
        ("operand", Json::from("2")),
    ];
    for (command, params) in [
        ("scale_speed", &percent[..]),
        ("scale_feed", &percent[..]),
        ("address_arithmetic", &twice[..]),
    ] {
        for (from, to) in [(1, 12), (1, 9), (3, 6), (7, 9)] {
            let (text, answer) = on_lines(command, params, &program, (from, to));
            let what = format!("{command}, lines {from} to {to}: {}", answer.dump());
            assert_eq!(text, program[from - 1..to], "{what}");
            let rows = open_rows(&answer);
            assert_eq!(rows.len(), 1, "{what}");
            assert_eq!((rows[0].0, rows[0].1.as_str()), (5, "error"), "{what}");
            let message = answer.get("message").as_str().expect("a message");
            assert!(
                message.starts_with(
                    "Nothing was changed: the data that starts with G10 L50 on line 5 has no G11"
                ),
                "{what}"
            );
        }
        // Above the data in the same program: changed, with a warning.
        let (text, answer) = on_lines(command, params, &program, (1, 4));
        assert_ne!(text, program[..4], "{command}: {}", answer.dump());
        let rows = open_rows(&answer);
        assert_eq!(rows.len(), 1, "{command}: {}", answer.dump());
        assert_eq!((rows[0].0, rows[0].1.as_str()), (5, "warning"));
        assert_eq!(rows[0].2, behind("G10 L50", 5, true));
        // Nothing to change there: nothing to say.
        let (text, answer) = on_lines(command, params, &program, (4, 4));
        assert_eq!(text, program[3..4], "{command}: {}", answer.dump());
        assert_eq!(open_rows(&answer), [], "{command}");
        // The program below is no concern of that data.
        let (text, answer) = on_lines(command, params, &program, (10, 12));
        assert_ne!(text, program[9..], "{command}: {}", answer.dump());
        assert_eq!(open_rows(&answer), [], "{command}");
    }
}

/// A parameter is set at the start and put back at the end, and the first `G11` is missing.
const TWICE: [&str; 16] = [
    "O1",
    "G90 G54 G21 G94 G17",
    "G0 X0. Y0. Z50.",
    "S500 M3",
    "G10 L52",
    "N1420 P1 R20000",
    "G0 X10. Y10. Z5.",
    "G1 X20. Y10. F500.",
    "G98 G81 X30. Y10. Z-5. R2. F500.",
    "G80",
    "G10 L52",
    "N1420 P1 R10000",
    "G11",
    "G0 X40. Y40. Z5.",
    "G1 X50. F500.",
    "M30",
];

/// The same on a lathe, where Rotate and Expand Drilling Cycles do not run.
const TWICE_LATHE: [&str; 13] = [
    "O1",
    "G21 G18 G99 G97 S500 M3",
    "G0 X60. Z2.",
    "G10 L3 P1",
    "T1 L50",
    "G0 X50. Z1.",
    "G1 Z-10. F0.2",
    "G10 L52",
    "N1420 P1 R10000",
    "G11",
    "G0 X40. Z1.",
    "G1 Z-20. F0.2",
    "M30",
];

/// The control takes no other block between `G10 L52` and its `G11`: a second opening block says
/// that the first one has no end, although a `G11` stands further down.
#[test]
fn a_second_data_block_does_not_end_the_first() {
    // From 11 (8 on the lathe) on the scope stands below the open entry: what the lines behind it
    // set, here also a `G91`, was never read.
    let mill = [
        (1, 16),
        (7, 15),
        (7, 8),
        (5, 6),
        (11, 15),
        (12, 15),
        (14, 15),
        (15, 15),
    ];
    let lathe = [
        (1, 13),
        (6, 12),
        (6, 7),
        (4, 5),
        (8, 12),
        (9, 12),
        (11, 12),
        (12, 12),
    ];
    let mut unread = TWICE;
    unread[9] = "G80 G91";
    for (id, program, scopes, first, code) in [
        (MILL, &TWICE[..], mill, 5, "G10 L52"),
        (MILL, &unread[..], mill, 5, "G10 L52"),
        (LATHE, &TWICE_LATHE[..], lathe, 4, "G10 L3"),
    ] {
        for (command, params) in changing() {
            if id == LATHE && ["rotate", "expand_cycles"].contains(&command) {
                continue;
            }
            for (from, to) in scopes {
                let (text, answer) = on_lines_of(id, command, &params, program, (from, to));
                let what = format!("{id} {command}, lines {from} to {to}: {}", answer.dump());
                assert_eq!(text, program[from - 1..to], "{what}");
                let rows = open_rows(&answer);
                assert_eq!(rows.len(), 1, "{what}");
                assert_eq!((rows[0].0, rows[0].1.as_str()), (first, "error"), "{what}");
                assert!(rows[0].2.contains(code), "{what}");
            }
            // The next program is changed as if the first one were not there.
            let next = match id {
                MILL => &OPEN[10..],
                _ => &[
                    "O2",
                    "G21 G18 G99 G97 S500 M3",
                    "G0 X60. Z2.",
                    "G1 X50. Z-1. F0.2",
                    "M30",
                ],
            };
            let mut file = program.to_vec();
            file.extend(["", "(NEXT)"]);
            file.extend(next);
            let (from, last) = (program.len() + 1, file.len());
            let (text, answer) = on_lines_of(id, command, &params, &file, (from, last));
            let mut closed = file.clone();
            closed[first as usize] = "G11";
            let (want, _) = on_lines_of(id, command, &params, &closed, (from, last));
            let what = format!("{id} {command}: {}", answer.dump());
            assert_eq!(text, want, "{what}");
            assert_eq!(open_rows(&answer), [], "{what}");
            // The whole file: the row of the open one, and nothing is changed.
            let (text, answer) = on_lines_of(id, command, &params, &file, (1, last));
            let lines: Vec<i64> = open_rows(&answer).iter().map(|row| row.0).collect();
            assert_eq!(text, file, "{id} {command}: {}", answer.dump());
            assert_eq!(lines, [first], "{id} {command}: {}", answer.dump());
        }
        for (command, params) in reports() {
            for (from, to) in scopes {
                let (_, answer) = on_lines_of(id, command, &params, program, (from, to));
                let rows = open_rows(&answer);
                let what = format!("{id} {command}, lines {from} to {to}: {}", answer.dump());
                assert_eq!(rows.len(), 1, "{what}");
                assert_eq!(
                    (rows[0].0, rows[0].1.as_str()),
                    (first, "warning"),
                    "{what}"
                );
            }
        }
        let lines: Vec<String> = program.iter().map(|line| line.to_string()).collect();
        let plot = backplot::compute(&context(id, &[], program, 1), &lines).expect("a backplot");
        assert!(plot.contains("\"data-entry-open\""), "{id}: {plot}");
        // The second one has no end either: a row for each.
        let mut both = program.to_vec();
        let end = both.iter().position(|line| *line == "G11").expect("a G11");
        both[end] = "M9";
        let second = (end - 1) as i64;
        let all = changing().into_iter().chain(reports());
        for (command, params) in all {
            if id == LATHE && ["rotate", "expand_cycles"].contains(&command) {
                continue;
            }
            let (_, answer) = on_lines_of(id, command, &params, &both, (1, both.len()));
            let lines: Vec<i64> = open_rows(&answer).iter().map(|row| row.0).collect();
            assert_eq!(lines, [first, second], "{id} {command}: {}", answer.dump());
        }
    }
}

/// Above an open data entry a selection is changed, and the lines behind the `G10` are not known:
/// a move that takes an axis from the selection is not named, so the `G10` is.
#[test]
fn a_change_above_an_open_data_entry_says_that_the_rest_is_not_read() {
    let program = [
        "O1",
        "G90 G54 G21 G94 G17",
        "A0. B0. C0.",
        "S500 M3",
        "G0 X10. Y10. Z5.",
        "G98 G81 X20. Y30. Z-5. R2. F500.",
        "G80",
        "G10 L50",
        "N1 R1",
        "G4 P1",
        "G1 X5. F500.",
        "M30",
    ];
    let mut closed = program;
    closed[9] = "G11";
    for (command, params) in changing() {
        let (from, to) = (4, 7);
        let (text, answer) = on_lines(command, &params, &program, (from, to));
        let what = format!("{command}: {}", answer.dump());
        assert_ne!(text, program[from - 1..to], "{what}");
        let want = [(8, "warning".to_string(), behind("G10 L50", 8, true))];
        assert_eq!(open_rows(&answer), want, "{what}");
        let (_, answer) = on_lines(command, &params, &closed, (from, to));
        assert_eq!(open_rows(&answer), [], "{command}: {}", answer.dump());
    }
}

/// A rotary axis the program turns behind the open data: what waits on the lines below is refused
/// or left, as where they were not sent.
#[test]
fn a_rotary_axis_behind_an_open_data_entry_is_not_known() {
    let mill = [
        "O1",
        "G90 G54 G21 G94 G17",
        "S500 M3",
        "G0 X10. Y10. Z5.",
        "G1 X20. Y30. F500.",
        "G10 L50",
        "N1 R1",
        "G4 P1",
        "G0 B90.",
        "G0 X5. Y5. Z5.",
        "M30",
    ];
    for id in [MILL, "haas", "mazak"] {
        for (command, params) in changing() {
            let reason = match command {
                "translate" => "selection-below",
                "address_arithmetic" => "rotary-without-tcp",
                _ => continue,
            };
            let (text, answer) = on_lines_of(id, command, &params, &mill, (4, 5));
            let what = format!("{id} {command}: {}", answer.dump());
            assert_eq!(text, mill[3..5], "{what}");
            let rows = answer.get("findings").items();
            assert_eq!(rows.len(), 3, "{what}");
            assert_eq!(rows[0].get("reason").as_str(), Some(reason), "{what}");
            let want = [(6, "warning".to_string(), behind("G10 L50", 6, false))];
            assert_eq!(open_rows(&answer), want, "{what}");
        }
    }
}

/// The numbers of a contour (`P100`) may stand again behind the open `G10`, so Mirror leaves the
/// roughing cycle. The row at the `G10` says why: the whole contour is selected.
#[test]
fn a_roughing_cycle_above_an_open_data_entry_is_left_with_its_reason() {
    let program = [
        "O1",
        "G21 G18 G99 G97 S500 M3",
        "C0.",
        "G0 X60. Z2.",
        "G71 U2. R0.5",
        "G71 P100 Q200 U0.4 W0.1 F0.2",
        "N100 G0 X20.",
        "G1 Z-20.",
        "N200 X60.",
        "G70 P100 Q200",
        "G0 X100. Z50.",
        "G10 L52",
        "N1420 P1 R5",
        "G4 P1",
        "G0 X40. Z1.",
        "M30",
    ];
    let (_, flip) = changing().swap_remove(2);
    let (text, answer) = on_lines_of(LATHE, "mirror", &flip, &program, (4, 10));
    assert_eq!(text, program[3..10], "{}", answer.dump());
    let row = (12, "warning".to_string(), behind("G10 L52", 12, false));
    assert_eq!(open_rows(&answer), [row], "{}", answer.dump());
    let mut closed = program;
    closed[13] = "G11";
    let (text, answer) = on_lines_of(LATHE, "mirror", &flip, &closed, (4, 10));
    assert_ne!(text, closed[3..10], "{}", answer.dump());
    assert_eq!(open_rows(&answer), []);
}

/// 5b-77: the open data may stand in another program of the file, which the selected lines call or
/// which stands behind their `M30`, where a tap runs at their speed too. The commands said nothing there, though the speed and the feed are in force where the data starts.
#[test]
fn an_open_data_entry_of_a_called_program_is_named_where_the_value_is_in_force() {
    let program = [
        "O1",
        "S500 M3",
        "G1 X1. F500.",
        "M98 P2",
        "M30",
        "O2",
        "G10 L52",
        "N1 R2",
        "G84 X1. Z-10. R2. F100.",
        "G80",
        "M99",
    ];
    // The called program may stand above the selected lines as well.
    let above = [
        "O2",
        "G10 L52",
        "N1 R2",
        "G84 X1. Z-10. R2. F100.",
        "M99",
        "O1",
        "S500 M3",
        "G1 X1. F500.",
        "M98 P2",
        "M30",
    ];
    let half = ("percent", Json::Int(50));
    let times = [
        ("operation", Json::from("multiply")),
        ("operand", Json::from("0.5")),
        ("addresses", Json::Arr(vec![Json::from("F")])),
    ];
    type Run<'r> = (&'r str, &'r [(&'r str, Json)], &'r str);
    let runs: [Run; 3] = [
        ("scale_speed", std::slice::from_ref(&half), "S500"),
        ("scale_feed", std::slice::from_ref(&half), "F500."),
        ("address_arithmetic", &times, "F500."),
    ];
    let said = |answer: &Json| -> Vec<(i64, String)> {
        let rows = answer.get("findings").items().iter();
        rows.filter(|row| row.dump().contains("has no G11"))
            .map(|row| {
                let text = row.get("message").as_str().unwrap_or("");
                (row.get("line").as_int().unwrap_or(0), text.to_string())
            })
            .collect()
    };
    for id in [MILL, LATHE] {
        for (command, params, word) in runs {
            for (program, lines, open) in [(&program[..], (2, 4), 7), (&above[..], (7, 9), 2)] {
                let (text, answer) = on_lines_of(id, command, params, program, lines);
                let what = format!("{id} {command}: {}", answer.dump());
                assert_ne!(text, program[lines.0 - 1..lines.1], "{what}");
                let rows = said(&answer);
                assert_eq!(rows.len(), 1, "{what}");
                assert_eq!(rows[0].0, open, "{what}");
                assert!(rows[0].1.contains(&format!("{word} (line ")), "{what}");
                assert!(rows[0].1.contains("is in force there"), "{what}");
            }
            let mut alone = program;
            alone[3] = "G4 P1";
            let (_, answer) = on_lines_of(id, command, params, &alone, (2, 4));
            assert_eq!(said(&answer).len(), 1, "{id} {command}: {}", answer.dump());
            // Closed, or with a value of its own in front: nothing to say.
            let mut closed = program;
            closed[8] = "G11";
            let mut own = program;
            own[5] = "O2 S300 F300.";
            for (program, lines) in [(&closed, (2, 4)), (&own, (2, 4))] {
                let (text, answer) = on_lines_of(id, command, params, program, lines);
                let what = format!("{id} {command}: {}", answer.dump());
                assert_ne!(text, program[lines.0 - 1..lines.1], "{what}");
                assert_eq!(said(&answer), [], "{what}");
            }
        }
    }
}
