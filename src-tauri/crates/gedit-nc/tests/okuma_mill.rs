//! Short programs of the Okuma OSP machining centre, each a case a built-in command once got
//! wrong or refused without a reason. Facts: `docs/planning/syntax/syntax-okuma-mc.md`; the
//! page numbers are those of the OSP-P200M programming manual.
//!
//! The context is the resolved profile, code database and machine of the dialect, as the app
//! hands them over.

use std::path::{Path, PathBuf};

use gedit_nc::commands;
use gedit_nc::json::{Json, Obj};

const OKUMA_MILL: &str = "okuma-osp-mill";

fn load(path: &Path) -> Json {
    let text =
        std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {}", path.display(), e));
    Json::parse(&text).unwrap_or_else(|e| panic!("{}: {}", path.display(), e))
}

fn object(pairs: &[(&str, Json)]) -> Json {
    let mut out = Obj::new();
    for (key, value) in pairs {
        out.insert(*key, value.clone());
    }
    Json::Obj(out)
}

/// What a command answered: the text, the message and the findings.
struct Answer {
    before: String,
    payload: Json,
}

impl Answer {
    fn text(&self) -> &str {
        self.payload.get("text").as_str().unwrap_or("")
    }

    /// `line reason` of every finding, in their order.
    fn findings(&self) -> Vec<String> {
        self.payload
            .get("findings")
            .items()
            .iter()
            .map(|finding| {
                format!(
                    "{} {}",
                    finding.get("line").dump(),
                    finding.get("reason").as_str().unwrap_or("")
                )
            })
            .collect()
    }

    /// The messages of the findings on `line`, joined.
    fn said(&self, line: i64) -> String {
        let findings = self.payload.get("findings");
        let texts: Vec<&str> = findings
            .items()
            .iter()
            .filter(|finding| finding.get("line").as_int() == Some(line))
            .filter_map(|finding| finding.get("message").as_str())
            .collect();
        texts.join(" ")
    }

    /// The command changed nothing, for the reasons `findings` (`line reason` each).
    #[track_caller]
    fn refused(&self, findings: &[&str]) {
        assert_eq!(self.text(), self.before, "the text was changed");
        assert_eq!(self.findings(), findings, "{}", self.payload.dump());
    }

    /// The command wrote `lines`.
    #[track_caller]
    fn wrote(&self, lines: &[&str]) {
        assert_eq!(
            self.text().split('\n').collect::<Vec<_>>(),
            lines,
            "{}",
            self.payload.dump()
        );
    }
}

/// Runs `command` on the lines `from` to `to` of `program` (`None`: the whole document).
fn run(
    command: &str,
    params: &[(&str, Json)],
    program: &[&str],
    selection: Option<(usize, usize)>,
) -> Answer {
    let resolved =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../tests/fixtures/resolved");
    // An Okuma number is not read without the unit system of its machine.
    let effective = load(&resolved.join(format!("effective/{}/preset-okuma-1mm.json", OKUMA_MILL)));
    let codes = effective.get("codes").as_str().expect("codes");
    let codes = load(&resolved.join(format!("codes/{}.json", codes)));
    let texts = |lines: &[&str]| Json::Arr(lines.iter().map(|line| Json::from(*line)).collect());
    let (from, to) = selection.unwrap_or((1, program.len()));
    let mut scope = vec![
        ("scope", Json::from("document")),
        ("startLine", Json::Int(from as i64)),
        ("endLine", Json::Int(to as i64)),
    ];
    if selection.is_some() {
        scope[0].1 = Json::from("selection");
        scope.push(("precedingLines", texts(&program[..from - 1])));
        scope.push(("followingLines", texts(&program[to..])));
    }
    let context = object(&[
        ("contract", Json::Int(2)),
        (
            "document",
            object(&[
                ("path", Json::Null),
                ("name", Json::from("input.nc")),
                ("profile", Json::from(OKUMA_MILL)),
                ("encoding", Json::from("utf-8")),
                ("hasBom", Json::Bool(false)),
                ("lineEnding", Json::from("lf")),
                ("modified", Json::Bool(false)),
            ]),
        ),
        ("input", object(&scope)),
        (
            "cursor",
            object(&[("line", Json::Int(1)), ("column", Json::Int(1))]),
        ),
        ("params", object(params)),
        ("profile", effective.get("profile").clone()),
        ("codes", Json::Arr(codes.get("codes").items().to_vec())),
        ("machine", effective.get("machine").clone()),
    ]);
    let input: Vec<String> = program[from - 1..to]
        .iter()
        .map(|line| line.to_string())
        .collect();
    let outcome = commands::run(command, &context, &input).expect("a command");
    assert_eq!((outcome.code, outcome.stderr.as_str()), (0, ""));
    Answer {
        before: input.join("\n"),
        payload: Json::parse(&outcome.stdout).expect("a JSON answer"),
    }
}

type Lines = Option<(usize, usize)>;

/// Translate by `(x, y, z)`.
fn translate(shift: (i64, i64, i64), program: &[&str], selection: Lines) -> Answer {
    let params = [
        ("dx", Json::Int(shift.0)),
        ("dy", Json::Int(shift.1)),
        ("dz", Json::Int(shift.2)),
    ];
    run("translate", &params, program, selection)
}

fn rotate(program: &[&str], selection: Lines) -> Answer {
    run("rotate", &[("angle", Json::Int(90))], program, selection)
}

/// Mirrors X about X0.
fn mirror(program: &[&str], selection: Lines) -> Answer {
    run(
        "mirror",
        &[("about", Json::from("y-axis"))],
        program,
        selection,
    )
}

/// Address Arithmetic: adds `operand` to the words `axes`.
fn add(operand: i64, axes: &[&str], program: &[&str], selection: Lines) -> Answer {
    let addresses = Json::Arr(axes.iter().map(|axis| Json::from(*axis)).collect());
    let params = [
        ("operation", Json::from("add")),
        ("operand", Json::Int(operand)),
        ("addresses", addresses),
    ];
    run("address_arithmetic", &params, program, selection)
}

// ---------------------------------------------------------------------------
// G15 H0 and G16: the coordinate system the positions are in (11-60)
// ---------------------------------------------------------------------------

const MACHINE_SYSTEM: [&str; 8] = [
    "G0 G90 G17",
    "G15 H0",
    "G0 X100 Y50 Z300",
    "G1 X90 F100",
    "G15 H1",
    "G0 X10 Y10 Z5",
    "G16 H0 G0 X0 Y0",
    "G0 X20 Y20 Z20",
];

/// The program with line 6 and line 8 replaced.
fn machine_system<'a>(first: &'a str, last: &'a str) -> Vec<&'a str> {
    let mut lines = MACHINE_SYSTEM.to_vec();
    lines[5] = first;
    lines[7] = last;
    lines
}

const MACHINE_ROWS: [&str; 3] = [
    "3 machine-position",
    "4 machine-position",
    "7 machine-position",
];

#[test]
fn positions_under_g15_h0_are_left_as_written() {
    let answer = translate((10, 0, 0), &MACHINE_SYSTEM, None);
    answer.wrote(&machine_system("G0 X20 Y10 Z5", "G0 X30 Y20 Z20"));
    assert_eq!(answer.findings(), MACHINE_ROWS);

    let answer = rotate(&MACHINE_SYSTEM, None);
    answer.wrote(&machine_system("G0 X-10 Y10 Z5", "G0 X-20 Y20 Z20"));
    assert_eq!(answer.findings(), MACHINE_ROWS);

    let answer = mirror(&MACHINE_SYSTEM, None);
    answer.wrote(&machine_system("G0 X-10 Y10 Z5", "G0 X-20 Y20 Z20"));
    for row in MACHINE_ROWS {
        assert!(answer.findings().contains(&row.to_string()), "{}", row);
    }

    let answer = add(10, &["X"], &MACHINE_SYSTEM, None);
    answer.wrote(&machine_system("G0 X20 Y10 Z5", "G0 X30 Y20 Z20"));
    assert_eq!(answer.findings(), MACHINE_ROWS);
    assert!(
        answer.said(3).contains("G15 (line 2)"),
        "{}",
        answer.said(3)
    );
}

#[test]
fn g15_h0_above_the_selection_counts_and_every_other_number_ends_it() {
    translate((10, 0, 0), &MACHINE_SYSTEM, Some((3, 4)))
        .refused(&["3 machine-position", "4 machine-position"]);
    for (system, moved) in [("G15 H00", false), ("G15 H1", true), ("G15 H20", true)] {
        let program = ["G0 G90 G17", system, "G0 X100 Y50 Z300"];
        let answer = translate((10, 0, 0), &program, None);
        assert_eq!(answer.text() != answer.before, moved, "{}", system);
    }
    // `G16 Hn` is for its block alone: the machine system is in force again behind it.
    let program = ["G0 G90 G17", "G15 H0", "G16 H1 X1 Y1 Z1", "X9"];
    let answer = add(5, &["X"], &program, None);
    answer.refused(&["3 frame", "4 machine-position"]);
}

#[test]
fn a_position_is_not_known_after_the_machine_system() {
    // The tool stands at X9 Y4 of the machine: where that is in the program is not known.
    let program = [
        "G0 G90 G17",
        "G15 H1",
        "X0 Y0 Z100",
        "G15 H0",
        "X9 Y4",
        "G15 H1",
        "X30",
    ];
    rotate(&program, Some((7, 7))).refused(&["7 position-unknown"]);
    let extents = run("extents", &[], &program[..5], None);
    assert!(
        !extents.payload.dump().contains("\"max\":9"),
        "{}",
        extents.payload.dump()
    );
}

#[test]
fn a_mirror_does_not_keep_an_arc_code_that_stands_in_a_machine_block() {
    // `G2` stays in line 4, so the arc of line 7 would keep its direction.
    let program = [
        "G0 G90 G17",
        "G15 H1",
        "G15 H0",
        "G2 X10 Y10 I2 J3 F100",
        "G15 H1",
        "X0 Y0",
        "X10 Y10 I5 J5",
    ];
    let answer = mirror(&program, Some((3, 7)));
    assert_eq!(answer.text(), answer.before);
    assert!(
        answer.findings().contains(&"7 selection-mode".to_string()),
        "{:?}",
        answer.findings()
    );
    assert!(answer.said(7).contains("written in machine coordinates"));
}

#[test]
fn g16_with_another_number_refuses_its_block_alone() {
    let program = [
        "G0 G90 G17",
        "G15 H1",
        "G0 X0 Y0 Z100",
        "G0 G16 H5 X100 Y100",
        "G0 X10 Y10",
    ];
    let answer = translate((5, 0, 0), &program, None);
    answer.refused(&["4 frame"]);
    assert!(answer.said(4).contains("another work coordinate system"));
    rotate(&program, None).refused(&["4 frame"]);

    let answer = add(5, &["X"], &program, None);
    assert_eq!(answer.findings(), ["4 frame"]);
    assert!(
        !answer.said(4).contains("machine position"),
        "{}",
        answer.said(4)
    );
    let mut after = program;
    after[2] = "G0 X5 Y0 Z100";
    after[4] = "G0 X15 Y10";
    answer.wrote(&after);
}

// ---------------------------------------------------------------------------
// Where the tool stands after a pattern, an area and a call (11-148)
// ---------------------------------------------------------------------------

#[test]
fn the_position_is_not_known_after_a_pattern_an_area_or_a_call() {
    let patterns: [&[&str]; 4] = [
        &["G81 X10 Y10 Z-10 R2 F100", "LAA X10 Y10 I20 J0 K3", "G80"],
        &["G81 X10 Y10 Z-10 R2 F100", "BHC X0 Y0 I20 J0 K6", "G80"],
        &["FMILR X0 Y0 Z0 I50 J40 R5 D1 F500"],
        &["CALL O100"],
    ];
    for middle in patterns {
        let mut program = vec!["G15 H1 G17 G90", "G0 X0 Y0 Z100"];
        program.extend(middle);
        let first = program.len() + 1;
        program.extend(["G0 X50", "G1 Y70 F100"]);
        let selection = Some((first, first + 1));
        rotate(&program, selection).refused(&[&format!("{} position-unknown", first)]);
        translate((0, 0, 20), &program, selection)
            .refused(&[&format!("{} selection-start", first)]);
        translate((0, 5, 0), &program, selection).refused(&[&format!("{} selection-start", first)]);
    }
}

// ---------------------------------------------------------------------------
// G71 and M53: the level a drilling cycle returns to (11-123, 11-133)
// ---------------------------------------------------------------------------

const RETURN_LEVEL: [&str; 7] = [
    "G15 H1 G17 G90",
    "G0 X0 Y0 Z100",
    "G71 Z50",
    "G81 X10 Y10 Z-10 R2 F100 M53",
    "X20",
    "G80",
    "G0 Z100",
];

#[test]
fn the_return_level_moves_with_the_cycles_that_use_it() {
    let mut moved = RETURN_LEVEL;
    moved[1] = "G0 X0 Y0 Z120";
    moved[2] = "G71 Z70";
    moved[3] = "G81 X10 Y10 Z10 R22 F100 M53";
    moved[6] = "G0 Z120";
    for answer in [
        translate((0, 0, 20), &RETURN_LEVEL, None),
        add(20, &["Z"], &RETURN_LEVEL, None),
    ] {
        answer.wrote(&moved);
        assert_eq!(answer.findings(), Vec::<String>::new());
    }
    // The level is absolute under G91 too.
    let mut incremental = RETURN_LEVEL;
    incremental[2] = "G91 G71 Z50";
    incremental[3] = "G90 G81 X10 Y10 Z-10 R2 F100 M53";
    let mut after = moved;
    after[2] = "G91 G71 Z70";
    after[3] = "G90 G81 X10 Y10 Z10 R22 F100 M53";
    translate((0, 0, 20), &incremental, None).wrote(&after);
    add(20, &["Z"], &incremental, None).wrote(&after);
}

#[test]
fn a_shift_or_a_turn_in_the_plane_leaves_the_return_level() {
    let mut moved = RETURN_LEVEL;
    moved[1] = "G0 X5 Y0 Z100";
    moved[3] = "G81 X15 Y10 Z-10 R2 F100 M53";
    moved[4] = "X25";
    translate((5, 0, 0), &RETURN_LEVEL, None).wrote(&moved);
    add(5, &["X"], &RETURN_LEVEL, None).wrote(&moved);
    // G71 moves no axis: the tool still stands where line 2 put it.
    let turned = rotate(&RETURN_LEVEL, None);
    assert_eq!(turned.findings(), Vec::<String>::new());
    assert_eq!(turned.text().split('\n').nth(2), Some("G71 Z50"));
}

#[test]
fn a_cycle_is_not_split_from_its_return_level() {
    // The level above the selection.
    let above = [
        "G15 H1 G17 G90",
        "G71 Z50",
        "G0 X0 Y0 Z100",
        "G81 X10 Y10 Z-10 R2 F100 M53",
        "X20",
        "G80",
    ];
    translate((0, 0, 60), &above, Some((3, 6))).refused(&["4 return-level", "5 return-level"]);
    // An M53 written above it counts too.
    let modal = [
        "G15 H1 G17 G90",
        "G71 Z50",
        "M53",
        "G0 X0 Y0 Z100",
        "G81 X10 Y10 Z-10 R2 F100",
        "G80",
    ];
    let answer = translate((0, 0, 60), &modal, Some((4, 6)));
    assert_eq!(answer.findings(), ["5 return-level"]);
    let answer = add(60, &["Z"], &modal, Some((4, 6)));
    assert_eq!(answer.findings(), ["5 cycle-outside"]);
    assert!(answer.said(5).contains("the level they return to"));

    // The cycles below the selection.
    translate((0, 0, 60), &RETURN_LEVEL, Some((2, 3))).refused(&["3 return-level"]);
    let answer = add(60, &["Z"], &RETURN_LEVEL, Some((2, 3)));
    assert_eq!(answer.findings(), ["3 cycle-outside"]);
    answer.wrote(&["G0 X0 Y0 Z160", "G71 Z50"]);
    // Another level is written before they start: nothing is split.
    let mut again = RETURN_LEVEL.to_vec();
    again.insert(3, "G71 Z60");
    translate((0, 0, 5), &again, Some((2, 3))).wrote(&["G0 X0 Y0 Z105", "G71 Z55"]);
    add(5, &["Z"], &again, Some((2, 3))).wrote(&["G0 X0 Y0 Z105", "G71 Z55"]);

    // No level at all, and a level that is no number.
    let mut none = RETURN_LEVEL;
    none[2] = "M8";
    let answer = translate((0, 0, 5), &none, None);
    answer.refused(&["4 return-level", "5 return-level"]);
    assert_eq!(
        add(5, &["Z"], &none, None).findings(),
        ["4 cycle-unresolved", "5 cycle-unresolved"]
    );
    let mut variable = RETURN_LEVEL;
    variable[2] = "G71 Z=VC1";
    let answer = add(5, &["Z"], &variable, None);
    assert_eq!(
        answer.findings(),
        [
            "3 cycle-expression",
            "4 cycle-expression",
            "5 cycle-expression"
        ]
    );
}

#[test]
fn a_cycle_that_does_not_return_to_the_level_of_g71_needs_none() {
    // M54, and M52, which wins over M53 in its block.
    for returns in ["M54", "M52"] {
        let block = format!("G81 X1 Y1 Z-5 R2 F100 {}", returns);
        let program = ["G15 H1 G17 G90 M53", "G0 X0 Y0 Z100", block.as_str(), "G80"];
        let moved = format!("G81 X1 Y1 Z0 R7 F100 {}", returns);
        let after = [program[0], "G0 X0 Y0 Z105", moved.as_str(), "G80"];
        translate((0, 0, 5), &program, None).wrote(&after);
        add(5, &["Z"], &program, None).wrote(&after);
    }
}

#[test]
fn a_return_level_on_another_axis_is_refused() {
    let program = ["G15 H1 G17 G90", "G0 X0 Y0 Z100", "G71 X50", "X5 Y5"];
    translate((5, 0, 0), &program, None).refused(&["3 cycle-position"]);
    rotate(&program, None).refused(&["3 cycle-position"]);
    let answer = add(5, &["X"], &program, None);
    assert_eq!(answer.text().split('\n').nth(2), Some("G71 X50"));
    assert_eq!(answer.findings(), ["3 data"]);
}

// ---------------------------------------------------------------------------
// What ends a drilling cycle (11-124, 11-125, 11-131)
// ---------------------------------------------------------------------------

#[test]
fn g60_and_a_move_code_in_the_first_block_do_not_end_a_cycle() {
    for (start, moved) in [
        ("G81 X10 Y10 Z-10 R2 F100", "G81 X10 Y10 Z10 R22 F100"),
        ("G81 G0 X10 Y10 Z-10 R2 F100", "G81 G0 X10 Y10 Z10 R22 F100"),
        ("G1 G81 X10 Y10 Z-10 R2 F100", "G1 G81 X10 Y10 Z10 R22 F100"),
    ] {
        let program = [
            "G15 H1 G17 G90",
            "G0 X0 Y0 Z100",
            start,
            "G60 X20",
            "X40 Z-20 R5",
            "G80",
        ];
        let after = [
            program[0],
            "G0 X0 Y0 Z120",
            moved,
            "G60 X20",
            "X40 Z0 R25",
            "G80",
        ];
        translate((0, 0, 20), &program, None).wrote(&after);
        add(20, &["Z"], &program, None).wrote(&after);
    }
    // In a later block G0 to G3 end it: the R is no level any more.
    let program = [
        "G15 H1 G17 G90",
        "G0 X0 Y0 Z100",
        "G81 X10 Y10 Z-10 R2 F100",
        "G0 X20 Z50",
    ];
    let answer = translate((0, 0, 20), &program, None);
    assert_eq!(answer.text().split('\n').nth(3), Some("G0 X20 Z70"));
}

#[test]
fn g60_outside_a_cycle_is_a_move_like_g0() {
    let program = ["G15 H1 G17 G90", "G0 X0 Y0 Z100", "G60 X20 Y5", "Z20"];
    let moved = ["G15 H1 G17 G90", "G0 X5 Y0 Z100", "G60 X25 Y5", "Z20"];
    translate((5, 0, 0), &program, None).wrote(&moved);
    add(5, &["X"], &program, None).wrote(&moved);
}

// ---------------------------------------------------------------------------
// U, V and W in a drilling cycle (11-122)
// ---------------------------------------------------------------------------

#[test]
fn a_cycle_that_writes_w_is_not_moved_in_z_by_half() {
    for cycle in [
        ["G81 X10 Y10 W-10 R2 F100", "X20"],
        ["G81 X10 Y10 Z-10 R2 F100", "X20 W-20"],
    ] {
        let program = [
            "G15 H1 G17 G90",
            "G0 X0 Y0 Z100 W50",
            cycle[0],
            cycle[1],
            "G80",
        ];
        let line = if cycle[0].contains('W') { 3 } else { 4 };
        translate((0, 0, 20), &program, None).refused(&[&format!("{} cycle-plane", line)]);
        for axis in ["Z", "W"] {
            let answer = add(20, &[axis], &program, None);
            assert_eq!(answer.findings(), ["3 cycle-plane", "4 cycle-plane"]);
            assert_eq!(answer.text().split('\n').nth(2), Some(cycle[0]));
            assert_eq!(answer.text().split('\n').nth(3), Some(cycle[1]));
        }
    }
}

// ---------------------------------------------------------------------------
// Programs that run after every move (11-190, 11-195)
// ---------------------------------------------------------------------------

#[test]
fn a_nested_modin_ends_with_the_last_modout() {
    let program = [
        "G15 H1 G17 G90",
        "G0 X0 Y0 Z100",
        "MODIN O1",
        "MODIN O2",
        "X5",
        "MODOUT",
        "X9",
        "MODOUT",
        "G0 X3 Y3",
    ];
    translate((5, 0, 0), &program, None).refused(&["3 call", "4 call", "5 call", "7 call"]);
    translate((5, 0, 0), &program, Some((7, 7))).refused(&["7 call"]);
    let answer = add(5, &["X"], &program, None);
    let mut after = program;
    after[1] = "G0 X5 Y0 Z100";
    after[8] = "G0 X8 Y3";
    answer.wrote(&after);
    let rows: Vec<String> = [3, 4, 5, 7]
        .iter()
        .map(|line| format!("{} cycle-not-reviewed", line))
        .collect();
    assert_eq!(answer.findings(), rows);
}

#[test]
fn a_macro_after_every_move_refuses_until_its_own_end() {
    for (on, off) in [
        ("MODIN O100", "MODOUT"),
        ("G101 A5", "G100"),
        ("G110 A5", "G100"),
        ("G301 A5", "G300"),
        ("G349 A5", "G300"),
        ("CALIN O5", "CALOUT"),
    ] {
        let program = [
            "G15 H1 G17 G90",
            "G0 X0 Y0 Z100",
            on,
            "X10 Y10",
            off,
            "G0 X50 Y5",
        ];
        translate((5, 0, 0), &program, Some((4, 4))).refused(&["4 call"]);
        rotate(&program, Some((4, 4))).refused(&["4 call"]);
        translate((5, 0, 0), &program, Some((6, 6))).wrote(&["G0 X55 Y5"]);
        let mut after = program;
        after[1] = "G0 X5 Y0 Z100";
        after[5] = "G0 X55 Y5";
        add(5, &["X"], &program, None).wrote(&after);
    }
    // The end of a macro of the machine builder ends no MODIN.
    let program = ["G15 H1 G17 G90", "MODIN O1", "G300", "G0 X5 Y5 Z5"];
    translate((5, 0, 0), &program, Some((4, 4))).refused(&["4 call"]);
}

/// 5b-50: neither the end of a builder's macro nor that of a user macro ends a `MODIN`, on the way
/// of a jump back either. The block was moved and mirrored without a word, though `O2` runs behind
/// it in the second pass.
#[test]
fn the_end_of_another_kind_of_call_leaves_modin_on_behind_a_jump() {
    let program = |end: &'static str| {
        [
            "O1",
            "G15 H1 G17 G90",
            "G0 X0 Y0 Z50",
            "N10 G0 X20 Y5",
            "MODIN O2",
            end,
            "IF[V1 LT 3]N10",
            "MODOUT",
            "M30",
        ]
    };
    for end in ["G300", "G100", "V2=1"] {
        translate((5, 0, 0), &program(end), Some((4, 4))).refused(&["4 jump"]);
        rotate(&program(end), Some((4, 4))).refused(&["4 jump"]);
    }
    translate((5, 0, 0), &program("MODOUT"), Some((4, 4))).wrote(&["N10 G0 X25 Y5"]);
}

/// `G301` to `G349` run a program of the machine builder after every move until `G300`, `G350`
/// to `G399` run one once (11-195, 11-277; 05-176). They were unknown codes, so Address
/// Arithmetic wrote the `X10` behind `G301` as `X15` and said only that it does not know `G301`.
#[test]
fn a_macro_of_the_machine_builder_hides_the_positions_behind_it() {
    let program = [
        "G15 H1 G90",
        "G0 X0 Y0",
        "G301",
        "X10",
        "G300",
        "G0 X20 Y5",
        "G350 X7",
        "G0 X30 Y5",
    ];
    let answer = add(5, &["X"], &program, None);
    answer.wrote(&[
        "G15 H1 G90",
        "G0 X5 Y0",
        "G301",
        "X10",
        "G300",
        "G0 X25 Y5",
        "G350 X7",
        "G0 X35 Y5",
    ]);
    assert_eq!(
        answer.findings(),
        [
            "3 cycle-not-reviewed",
            "4 cycle-not-reviewed",
            "7 cycle-not-reviewed"
        ]
    );
    translate((5, 0, 0), &program, None).refused(&["3 call", "4 call", "7 call"]);
    rotate(&program, None).refused(&["3 call", "4 call", "7 call"]);
    mirror(&program, None).refused(&["3 call", "4 call", "7 call"]);
    translate((5, 0, 0), &program, Some((4, 4))).refused(&["4 call"]);
    translate((5, 0, 0), &program, Some((8, 8))).wrote(&["G0 X35 Y5"]);
}

/// `G501` to `G580` are macros too, of either kind: a setting of the machine changes them
/// between `MODIN` and `CALL` (11-277), and no page names what ends one. They were unknown
/// codes, so Address Arithmetic wrote the `X10` behind `G501` as `X15`. The end of another
/// macro frees no position behind them.
#[test]
fn a_macro_that_may_run_once_or_after_every_move_hides_what_follows() {
    for on in ["G501", "G501 A5", "G580 X7"] {
        let program = [
            "G15 H1 G17 G90",
            "G0 X0 Y0",
            on,
            "X10",
            "G300",
            "G100",
            "MODOUT",
            "G0 X20 Y5",
        ];
        let answer = add(5, &["X"], &program, None);
        let mut after = program;
        after[1] = "G0 X5 Y0";
        answer.wrote(&after);
        assert_eq!(
            answer.findings(),
            [
                "3 cycle-not-reviewed",
                "4 cycle-not-reviewed",
                "8 cycle-not-reviewed"
            ]
        );
        translate((5, 0, 0), &program, Some((4, 4))).refused(&["4 call"]);
        translate((5, 0, 0), &program, Some((8, 8))).refused(&["8 call"]);
        translate((5, 0, 0), &program, Some((2, 2))).wrote(&["G0 X5 Y0"]);
        rotate(&program, Some((8, 8))).refused(&["8 call"]);
        mirror(&program, Some((8, 8))).refused(&["8 call"]);
    }
}

/// Every command reads a macro of the machine builder as it reads one of the user: the same
/// text, the same rows, the same messages.
#[test]
fn every_command_reads_the_builder_macros_like_the_user_macros() {
    let program = |on: &str, off: &str, once: &str| -> Vec<String> {
        let lines = [
            "G15 H1 G17 G90 G94".to_string(),
            "T1 M6".to_string(),
            "G0 X0 Y0 Z100 S1000 M3".to_string(),
            format!("{} A5 F200 S90", on),
            "X10".to_string(),
            "G1 X12 F300".to_string(),
            off.to_string(),
            "G0 X50 Y5".to_string(),
            format!("{} X7 F250 S80 T9", once),
            "G1 X60 F400".to_string(),
            "M2".to_string(),
        ];
        lines.to_vec()
    };
    let builder = program("G301", "G300", "G350");
    let user = program("G101", "G100", "G111");
    let percent = [("percent", Json::Int(50))];
    let shift = [("dx", Json::Int(5))];
    let turn = [("angle", Json::Int(90))];
    let about = [("about", Json::from("y-axis"))];
    let sum = [
        ("operation", Json::from("add")),
        ("operand", Json::Int(5)),
        ("addresses", Json::Arr(vec![Json::from("X")])),
    ];
    let runs: [(&str, &[(&str, Json)]); 10] = [
        ("translate", &shift),
        ("rotate", &turn),
        ("mirror", &about),
        ("address_arithmetic", &sum),
        ("scale_feed", &percent),
        ("scale_speed", &percent),
        ("extents", &[]),
        ("time_estimate", &[]),
        ("program_checks", &[]),
        ("tool_list", &[]),
    ];
    for (command, params) in runs {
        let answer = |lines: &[String]| {
            let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
            run(command, params, &lines, None).payload.dump()
        };
        let read = answer(&builder)
            .replace("G301", "G101")
            .replace("G300", "G100")
            .replace("G350", "G111");
        assert_eq!(read, answer(&user), "{}", command);
        // A `G501` reads like a `G101` that nothing ends.
        let open = |on: &str| -> Vec<String> {
            let mut lines = program(on, "(NO END)", "G111");
            lines[8] = "(NO SECOND CALL)".to_string();
            lines
        };
        let read = answer(&open("G501")).replace("G501", "G101");
        assert_eq!(read, answer(&open("G101")), "{}", command);
    }
}

// ---------------------------------------------------------------------------
// What a row says about a frame that is no rotation, mirror or scaling
// ---------------------------------------------------------------------------

#[test]
fn a_row_names_the_code_whose_positions_cannot_be_read() {
    let program = [
        "G15 H1 G17 G90",
        "G0 X0 Y0 Z100",
        "G81 X10 Y10 Z-10 R2 F100",
        "BHC X0 Y0 I20 J0 K6",
        "X50 Y50",
        "G80",
    ];
    for answer in [
        translate((0, 0, 20), &program, None),
        add(20, &["Z"], &program, None),
    ] {
        assert!(
            answer.said(4).contains("BHC is written here"),
            "{}",
            answer.said(4)
        );
        for line in 4..=5 {
            assert!(
                !answer.said(line).contains("rotation"),
                "{}",
                answer.said(line)
            );
            assert!(!answer.said(line).contains("coordinate frame"));
        }
    }
    let answer = translate((0, 0, 20), &program, None);
    assert!(answer.said(5).contains("BHC (line 4) is in force here"));
    // A rotation is still called one.
    let turned = ["G15 H1 G17 G90", "G11 X5 Y5 P30", "G0 X1 Y1", "G10"];
    assert!(translate((5, 0, 0), &turned, None)
        .said(3)
        .contains("a coordinate rotation, mirror, scaling"));
}

// ---------------------------------------------------------------------------
// The test program
// ---------------------------------------------------------------------------

#[test]
fn the_bracket_gets_its_blocks_back() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/fixtures/nc/okuma-osp-mill/k01-bracket.MIN");
    let text = std::fs::read_to_string(&path).expect("k01-bracket.MIN");
    let program: Vec<&str> = text.lines().collect();
    let answer = add(5, &["X"], &program, None);
    let changed = answer
        .text()
        .split('\n')
        .zip(&program)
        .filter(|(after, before)| after != *before)
        .count();
    assert_eq!(changed, 24, "blocks with a changed X");
}

// ---------------------------------------------------------------------------
// The codes of the last rows of the G code table (11-277, roadmap 5h-06)
// ---------------------------------------------------------------------------

/// The manual only names them, so the positions behind each are refused to the end of the program.
/// Before, Address Arithmetic changed them with one line for the unknown code. A code no mark can
/// describe stays unknown, the end codes too, because with an entry nothing would name it.
#[test]
fn positions_under_a_code_the_table_only_names_are_refused() {
    for open in ["G445", "G453", "G467", "G469"] {
        let program = ["G0 G90 X60 Y0 Z5", open, "G1 X50 Z-5 F200", "G0 X70 Z8"];
        for answer in [
            translate((5, 0, 0), &program, None),
            rotate(&program, None),
            mirror(&program, None),
        ] {
            answer.refused(&["2 frame", "3 frame", "4 frame"]);
        }
        let mut after = program;
        after[0] = "G0 G90 X61 Y1 Z6";
        add(1, &["X", "Y", "Z"], &program, None).wrote(&after);
    }
    // G68 is the end of the tilted plane of G69, not of this one.
    let program = ["G0 G90 X60 Y0 Z5", "G469", "G68", "G1 X50 Z-5 F200"];
    translate((5, 0, 0), &program, None).refused(&["2 frame", "4 frame"]);
    for code in ["G442", "G443", "G444", "G450", "G452", "G468"] {
        let program = ["G0 G90 X60 Y0 Z5", code, "G1 X50 Z-5 F200"];
        translate((5, 0, 0), &program, None).refused(&["2 unknown-code"]);
    }
}
