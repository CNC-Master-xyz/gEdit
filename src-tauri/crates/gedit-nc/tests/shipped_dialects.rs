//! Short programs in the shipped dialects, each a case a built-in command once got wrong: it
//! followed positions the control does not have, or changed a block it cannot judge.
//!
//! The context is the resolved profile, code database and machine defaults of the dialect,
//! as the app hands them over.

use std::path::{Path, PathBuf};

use gedit_nc::commands;
use gedit_nc::json::{Json, Obj};

const FANUC: &str = "fanuc-gcode";
const FANUC_LATHE: &str = "fanuc-lathe";
const OKUMA: &str = "okuma-osp";
const HAAS: &str = "haas";
const SINUMERIK: &str = "sinumerik-mill";
const KLARTEXT: &str = "heidenhain-klartext";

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
    dialect: &str,
    params: &[(&str, Json)],
    program: &[&str],
    selection: Option<(usize, usize)>,
) -> Answer {
    // An Okuma number is not read without the unit system of its machine.
    let machine = if dialect.starts_with(OKUMA) {
        "preset-okuma-1mm"
    } else {
        "defaults"
    };
    run_on(command, dialect, machine, params, program, selection)
}

/// [`run`] on the machine whose recorded settings are called `machine`.
fn run_on(
    command: &str,
    dialect: &str,
    machine: &str,
    params: &[(&str, Json)],
    program: &[&str],
    selection: Option<(usize, usize)>,
) -> Answer {
    let resolved =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../tests/fixtures/resolved");
    let effective = load(&resolved.join(format!("effective/{}/{}.json", dialect, machine)));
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
                ("profile", Json::from(dialect)),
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

fn expand(dialect: &str, program: &[&str], selection: Option<(usize, usize)>) -> Answer {
    let params = [
        ("peckRetract", Json::Int(1)),
        ("peckClearance", Json::Int(1)),
        ("motionUnits", Json::from("mm")),
    ];
    run("expand_cycles", dialect, &params, program, selection)
}

fn rotate(dialect: &str, program: &[&str], selection: Option<(usize, usize)>) -> Answer {
    run(
        "rotate",
        dialect,
        &[("angle", Json::Int(90))],
        program,
        selection,
    )
}

fn mirror_at_45(dialect: &str, program: &[&str], selection: Option<(usize, usize)>) -> Answer {
    let params = [("about", Json::from("line")), ("angle", Json::Int(45))];
    run("mirror", dialect, &params, program, selection)
}

// ---------------------------------------------------------------------------
// Positions after a subprogram call
// ---------------------------------------------------------------------------

#[test]
fn a_cycle_after_a_subprogram_call_is_not_expanded_from_the_positions_before_it() {
    // The message of `G65` is the one every call gets.
    for call in [
        "G65 P100",
        "M98 P100",
        "M98 P20100",
        "M198 P100",
        "M198 <PART>",
    ] {
        let program = [
            "G90 G21 G17 G54",
            "G0 X0. Y0. Z50.",
            call,
            "G98 G81 X10. Y10. Z-10. R2. F100.",
            "G80",
        ];
        expand(FANUC, &program, None).refused(&["4 start-unknown"]);
        // The call above the selection counts too.
        expand(FANUC, &program, Some((4, 5))).refused(&["4 start-unknown"]);
    }
    for call in [
        "L100",
        "EXTCALL(\"PART\")",
        "CALL \"PART\"",
        "PART(3)",
        "PART_1",
    ] {
        let program = [
            "G90 G71 G17 G54 G94 F100",
            "G0 X0 Y0 Z50",
            call,
            "CYCLE81(50,0,2,-10)",
        ];
        expand(SINUMERIK, &program, None).refused(&["4 start-unknown"]);
    }
}

const DRILLING: [&str; 8] = [
    "3 CYCL DEF 200 BOHREN ~",
    "    Q200=2 ;SICHERHEITS-ABST. ~",
    "    Q201=-10 ;TIEFE ~",
    "    Q206=150 ;VORSCHUB TIEFENZ. ~",
    "    Q202=20 ;ZUSTELL-TIEFE ~",
    "    Q203=+0 ;KOOR. OBERFLAECHE ~",
    "    Q204=50 ;2. SICHERHEITS-ABST. ~",
    "    Q210=0 ;VERWEILZEIT OBEN Q211=0 ;VERWEILZEIT UNTEN",
];

/// A Klartext program that defines a drilling cycle (lines 4 to 11) and runs `rest` after it.
fn drilling<'a>(rest: &[&'a str]) -> Vec<&'a str> {
    let head = [
        "0 BEGIN PGM A MM",
        "1 TOOL CALL 1 Z S1000 F100",
        "2 L X+0 Y+0 Z+50 R0 FMAX",
    ];
    let mut out: Vec<&'a str> = head.to_vec();
    out.extend(DRILLING);
    out.extend(rest);
    out
}

#[test]
fn a_klartext_cycle_after_a_call_or_in_a_labelled_section_needs_its_positions() {
    for call in ["4 CALL LBL 1", "4 CALL PGM B.H"] {
        let program = drilling(&[call, "5 CYCL CALL", "6 END PGM A MM"]);
        expand(KLARTEXT, &program, None).refused(&["13 start-unknown"]);
        let written = drilling(&[
            call,
            "5 L X+5 Y+5 Z+50 R0 FMAX",
            "6 CYCL CALL",
            "7 END PGM A MM",
        ]);
        let answer = expand(KLARTEXT, &written, None);
        assert!(!answer.findings().iter().any(|f| f.ends_with("-unknown")));
        assert_ne!(answer.text(), answer.before);
    }
    // The section runs from where the caller stands, not from the line above it.
    let section = drilling(&[
        "4 L Z+100 R0 FMAX M2",
        "5 LBL 1",
        "6 L X+10 Y+10 R0 FMAX M99",
        "7 LBL 0",
        "8 END PGM A MM",
    ]);
    expand(KLARTEXT, &section, None).refused(&["14 start-unknown"]);
    // A jump names a label too. The line below it goes on from the line above it.
    let jump = drilling(&[
        "4 FN 9: IF +Q1 EQU +0 GOTO LBL 1",
        "5 L X+10 R0 FMAX M99",
        "6 LBL 1",
        "7 END PGM A MM",
    ]);
    assert_eq!(
        expand(KLARTEXT, &jump, None).findings(),
        ["4 definition-kept"]
    );
}

#[test]
fn a_rotary_axis_still_stands_turned_after_a_subprogram_call() {
    let program = [
        "G90 G17 G54 G94",
        "G0 X10. Y20. Z50. A30.",
        "M98 P100",
        "G1 X30. Y5. F100.",
    ];
    rotate(FANUC, &program, Some((4, 4))).refused(&["4 rotary-word"]);
}

#[test]
fn a_cycle_is_expanded_again_once_the_program_wrote_its_positions_after_the_call() {
    // The first moves carry their motion code and their feed: the called program can leave
    // others in force.
    expand(
        FANUC,
        &[
            "G90 G21 G17 G54 G94",
            "G0 X0. Y0. Z50.",
            "G98 G81 X10. Y10. Z-10. R2. F100.",
            "G80",
            "M98 P100",
            "G0 X5. Y5. Z50.",
            "M98 P200",
            "X20. Y5. Z50.",
            "G98 G81 X20. Y10. Z-10. R2. F100.",
            "G80",
        ],
        None,
    )
    .wrote(&[
        "G90 G21 G17 G54 G94",
        "G0 X0. Y0. Z50.",
        "G98 X10. Y10.",
        "Z2.",
        "G1 Z-10. F100.",
        "G0 Z50.",
        "G80",
        "M98 P100",
        "G0 X5. Y5. Z50.",
        "M98 P200",
        "X20. Y5. Z50.",
        "G98 G0 Y10.",
        "Z2.",
        "G1 Z-10. F100.",
        "G0 Z50.",
        "G80",
    ]);
    // A Sinumerik cycle that only sets something is no call of a program.
    let setting = expand(
        SINUMERIK,
        &[
            "G90 G71 G17 G54 G94 F100",
            "G0 X0 Y0 Z50",
            "CYCLE832(0.05,1,1)",
            "CYCLE81(50,0,2,-10)",
        ],
        None,
    );
    assert_eq!(setting.findings(), Vec::<String>::new());
    assert_ne!(setting.text(), setting.before);
}

#[test]
fn a_turned_block_after_a_subprogram_call_needs_both_axes() {
    for (dialect, program) in [
        (
            FANUC,
            [
                "G90 G17 G54 G94",
                "G0 X10. Y20. Z50.",
                "M98 P100",
                "G1 X30. F100.",
                "G1 X30. Y40.",
            ],
        ),
        (
            SINUMERIK,
            [
                "G90 G17 G54 G94",
                "G0 X10 Y20 Z50",
                "L100",
                "G1 X30 F100",
                "G1 X30 Y40",
            ],
        ),
        (
            KLARTEXT,
            [
                "1 TOOL CALL 1 Z S1000",
                "2 L X+10 Y+20 Z+50 R0 FMAX",
                "3 CALL LBL 1",
                "4 L X+30 F100",
                "5 L X+30 Y+40",
            ],
        ),
    ] {
        rotate(dialect, &program, Some((4, 5))).refused(&["4 position-unknown"]);
        mirror_at_45(dialect, &program, Some((4, 5))).refused(&["4 position-unknown"]);
        // Both axes written: the block does not need the position before it.
        let answer = rotate(dialect, &program, Some((5, 5)));
        assert_eq!(answer.findings(), Vec::<String>::new(), "{}", dialect);
        assert_ne!(answer.text(), answer.before, "{}", dialect);
    }
}

// ---------------------------------------------------------------------------
// Expand: the first hole after a tool change, and a return that is no move up
// ---------------------------------------------------------------------------

#[test]
fn the_first_hole_after_a_tool_change_keeps_its_position() {
    let program = [
        "G90 G21 G17 G54 G94",
        "G0 X10. Y10. Z50.",
        "G98 G81 X10. Y10. Z-10. R2. F100.",
        "G80",
        "T2 M6",
        "G43 H2 Z50.",
        "G98 G81 X10. Y10. Z-30. R2. F80.",
        "X20. Y10.",
        "G80",
    ];
    let second = [
        "G98 X10. Y10.",
        "Z2.",
        "G1 Z-30. F80.",
        "G0 Z50.",
        "X20.",
        "Z2.",
        "G1 Z-30.",
        "G0 Z50.",
        "G80",
    ];
    expand(FANUC, &program, None).wrote(
        &[
            &program[..2],
            &["G98 Z2.", "G1 Z-10. F100.", "G0 Z50."],
            &program[3..6],
            &second,
        ]
        .concat(),
    );
    // The tool change above the selection counts too.
    expand(FANUC, &program, Some((7, 9))).wrote(&second);
    // No level since the change: where the cycle starts is not known.
    let lost = [
        "G90 G21 G17 G54 G94",
        "G0 X10. Y10. Z50.",
        "T2 M6",
        "G98 G81 X10. Y10. Z-30. R2. F80.",
        "G80",
    ];
    expand(FANUC, &lost, None).refused(&["4 start-unknown"]);
    // Rotate reads the other axis from before the change, as the program does.
    let turned = rotate(
        FANUC,
        &["G90 G17 G54 G94", "G0 X10. Y20. Z50.", "T2 M6", "G0 X30."],
        None,
    );
    assert!(
        turned.text().ends_with("G0 X-20. Y30."),
        "{}",
        turned.text()
    );
}

#[test]
fn a_cycle_that_returns_to_a_level_at_or_below_the_hole_bottom_is_not_expanded() {
    let program = |level: &'static str, mode: &'static str| {
        [
            "G90 G21 G17 G54 G94".to_string(),
            format!("G0 X0. Y0. Z{}", level),
            format!("{} G81 X10. Y10. Z-10. R2. F100.", mode),
            "X20.".to_string(),
            "G80".to_string(),
        ]
    };
    let run = |level, mode| {
        let program = program(level, mode);
        let lines: Vec<&str> = program.iter().map(String::as_str).collect();
        expand(FANUC, &lines, None)
    };
    for level in ["-10.", "-11."] {
        run(level, "G98").refused(&["3 initial-level", "4 initial-level"]);
        // G99 returns to the R point, which is above the hole.
        assert_eq!(run(level, "G99").findings(), Vec::<String>::new());
    }
    assert_eq!(run("-9.", "G98").findings(), Vec::<String>::new());
}

// ---------------------------------------------------------------------------
// A mirror cancelled for one axis
// ---------------------------------------------------------------------------

fn translate(
    dialect: &str,
    shift: &[(&str, Json)],
    program: &[&str],
    selection: Option<(usize, usize)>,
) -> Answer {
    run("translate", dialect, shift, program, selection)
}

fn add(
    dialect: &str,
    axes: &[&str],
    program: &[&str],
    selection: Option<(usize, usize)>,
) -> Answer {
    let addresses = Json::Arr(axes.iter().map(|axis| Json::from(*axis)).collect());
    let params = [
        ("operation", Json::from("add")),
        ("operand", Json::Int(5)),
        ("addresses", addresses),
    ];
    run("address_arithmetic", dialect, &params, program, selection)
}

#[test]
fn a_mirror_cancelled_for_one_axis_stays_open_for_the_other() {
    // `G90` is a turning cycle in system A of the lathe.
    for (dialect, head) in [(FANUC, "G90 G54"), (FANUC_LATHE, "G21 G54")] {
        let program = |open: &[&'static str], close: &'static str| -> Vec<&'static str> {
            let mut lines = vec![head];
            lines.extend(open);
            lines.extend([close, "G0 X10. Z5."]);
            lines
        };
        let changed = |lines: &[&str]| {
            let last = lines.len();
            let answer = add(dialect, &["X"], lines, Some((last, last)));
            answer.text() != answer.before
        };
        for open in [&["G51.1 X0. Z0."][..], &["G51.1 X0.", "G51.1 Z0."][..]] {
            for close in ["G50.1 X0.", "G50.1 Z0."] {
                let lines = program(open, close);
                assert!(!changed(&lines), "{} {:?}", dialect, lines);
                let last = lines.len();
                translate(dialect, &[("dz", Json::Int(5))], &lines, Some((last, last)))
                    .refused(&[&format!("{} frame", last)]);
            }
            for close in ["G50.1 X0. Z0.", "G50.1"] {
                assert!(changed(&program(open, close)), "{} {:?}", dialect, close);
            }
        }
        assert!(changed(&[
            head,
            "G51.1 X0. Z0.",
            "G50.1 X0.",
            "G50.1 Z0.",
            "G0 X10."
        ]));
    }
    // A Siemens and a Klartext mirror name every axis again, so their close is one block.
    assert_ne!(
        add(
            SINUMERIK,
            &["X"],
            &["G90 G54", "MIRROR X0 Y0", "MIRROR", "G0 X10"],
            Some((4, 4))
        )
        .text(),
        "G0 X10"
    );
}

// ---------------------------------------------------------------------------
// The repeat count of a cycle, and a probe move
// ---------------------------------------------------------------------------

/// Rotates the incremental block below `cycle` and answers the refusal reasons, or the text.
fn after_cycle(dialect: &str, cycle: &str) -> Vec<String> {
    let program = [
        "G21 G17 G54 G94 G98 G90",
        "G0 X10. Y0. Z50.",
        "G91",
        cycle,
        "G80",
        "G90 G1 Y30. F100.",
    ];
    let answer = rotate(dialect, &program, Some((6, 6)));
    match answer.findings() {
        rows if rows.is_empty() => vec![answer.text().to_string()],
        rows => rows,
    }
}

#[test]
fn the_position_after_a_repeated_cycle_counts_every_repeat() {
    // X10 and three steps of 5: the turned block writes the companion axis, X25 as Y25.
    for code in ["G81", "G74", "G76", "G84", "G87", "G88", "G89"] {
        let cycle = format!("{} X5. Z-10. R-48. F100. K3", code);
        assert_eq!(
            after_cycle(FANUC, &cycle),
            ["G90 G1 X-30. Y25. F100."],
            "{}",
            code
        );
        // The manual does not say whether the tool goes to the position with a count of 0.
        let none = format!("{} X5. Z-10. R-48. F100. K0", code);
        assert_eq!(
            after_cycle(FANUC, &none),
            ["6 position-unknown"],
            "{}",
            code
        );
    }
    for code in ["G84.2", "G84.3"] {
        let cycle = format!("{} X5. Z-10. R-48. F100. L3", code);
        assert_eq!(
            after_cycle(FANUC, &cycle),
            ["G90 G1 X-30. Y25. F100."],
            "{}",
            code
        );
    }
}

#[test]
fn a_probe_move_leaves_the_axes_it_writes_unknown() {
    let program = [
        "G90 G21 G17 G54 G94",
        "G0 X0. Y0. Z50.",
        "G31 Z-10. F100.",
        "G98 G81 X10. Y10. Z-20. R2. F100.",
        "G80",
    ];
    expand(FANUC, &program, None).refused(&["4 start-unknown"]);
    let turned = [
        "G90 G21 G17 G54 G94",
        "G0 X0. Y0. Z50.",
        "G31 X20. F100.",
        "G1 Y30.",
    ];
    rotate(FANUC, &turned, Some((4, 4))).refused(&["4 position-unknown"]);
}

#[test]
fn a_probe_move_under_a_cycle_refuses_the_cycle() {
    let program = [
        "G90 G21 G17 G54 G94",
        "G0 X0. Y0. Z50.",
        "G99 G81 X10. Y10. Z-12. R2. F100.",
        "G31 X15. Y15.",
        "X20. Y20. Z-15. R3.",
        "G80",
    ];
    let shift = [("dz", Json::Int(5))];
    let moved = translate(FANUC, &shift, &program, None);
    assert_eq!(moved.text(), moved.before);
    assert!(moved.findings().contains(&"4 cycle-probe".to_string()));
    // The cycle goes in one piece: no block of it changes.
    let added = add(FANUC, &["Z"], &program, None);
    assert_eq!(
        added.text().split('\n').skip(1).collect::<Vec<_>>(),
        [&["G0 X0. Y0. Z55."], &program[2..]].concat()
    );
    assert_eq!(
        added.findings(),
        [
            "3 cycle-not-reviewed",
            "4 cycle-not-reviewed",
            "5 cycle-not-reviewed"
        ]
    );
    let written = expand(FANUC, &program, None);
    assert!(
        written.text().ends_with(&program[3..].join("\n")),
        "{}",
        written.text()
    );
    assert!(
        written.findings().iter().any(|row| row.starts_with("5 ")),
        "{:?}",
        written.findings()
    );
}

// ---------------------------------------------------------------------------
// A program the control runs after every move, and the calls Address Arithmetic meets
// ---------------------------------------------------------------------------

#[test]
fn positions_under_a_modal_program_call_are_left() {
    for (dialect, program) in [
        (
            FANUC,
            [
                "G90 G54",
                "G66 P9100 Z-10.",
                "G0 X10. Z20.",
                "G67",
                "G0 X10. Z20.",
            ],
        ),
        (
            OKUMA,
            [
                "G90 G0",
                "MODIN O100",
                "G0 X80. Z-10.",
                "MODOUT",
                "G0 X80. Z-10.",
            ],
        ),
        (
            OKUMA,
            [
                "G90 G0",
                "MODIN O100 Q2",
                "G0 X80. Z-10.",
                "G224",
                "G0 X80. Z-10.",
            ],
        ),
        // The macros of the machine: G161 to G170 are MODIN with a program of their own.
        (
            OKUMA,
            [
                "G90 G0",
                "G161 VA=5",
                "G0 X80. Z-10.",
                "G224",
                "G0 X80. Z-10.",
            ],
        ),
        (
            OKUMA,
            [
                "G90 G0",
                "G170 Q2",
                "G0 X80. Z-10.",
                "MODOUT",
                "G0 X80. Z-10.",
            ],
        ),
        (
            SINUMERIK,
            ["G90 G54", "MCALL L100", "G0 X10 Z20", "MCALL", "G0 X10 Z20"],
        ),
        (
            SINUMERIK,
            [
                "G90 G54",
                "MCALL PART(3)",
                "G0 X10 Z20",
                "MCALL",
                "G0 X10 Z20",
            ],
        ),
    ] {
        let shift = [("dz", Json::Int(5))];
        let moved = translate(dialect, &shift, &program, Some((3, 3)));
        moved.refused(&["3 call"]);
        let added = add(dialect, &["X", "Z"], &program, None);
        let lines: Vec<&str> = added.text().split('\n').collect();
        assert_eq!(lines[..4], program[..4], "{} {}", dialect, program[1]);
        assert_ne!(lines[4], program[4], "{} {}", dialect, program[1]);
        assert!(
            added
                .findings()
                .contains(&"3 cycle-not-reviewed".to_string()),
            "{:?}",
            added.findings()
        );
    }
}

#[test]
fn address_arithmetic_names_every_call_line() {
    let rows = |dialect, program: &[&str]| add(dialect, &["Z"], program, None).findings();
    assert_eq!(
        rows(
            FANUC,
            &[
                "G90 G54",
                "G0 Z50.",
                "M98 P100",
                "G1 Z-5. F100.",
                "M98 P200"
            ]
        ),
        ["3 call-note", "5 call-note"]
    );
    // A macro that is handed a position says so itself, once.
    assert_eq!(
        rows(FANUC, &["G90 G54", "G0 Z50.", "G65 P9000 Z1."]),
        ["3 cycle-not-reviewed"]
    );
    assert_eq!(
        rows(FANUC, &["G90 G54", "G0 Z50.", "G65 P9000 A1."]),
        ["3 call-note"]
    );
    assert_eq!(
        rows(
            SINUMERIK,
            &["G90 G54", "G0 Z50", "L100", "CYCLE832(0.05,1,1)"]
        ),
        ["3 call-note"]
    );
    assert_eq!(
        rows(
            KLARTEXT,
            &["1 L Z+50 R0 FMAX", "2 CALL LBL 1", "3 CALL PGM B.H"]
        ),
        ["2 call-note", "3 call-note"]
    );
    assert_eq!(
        rows(OKUMA, &["G90", "G0 Z50.", "CALL O100"]),
        ["3 call-note"]
    );
    // The heading of a program is written like a call, but calls nothing.
    assert_eq!(
        rows(SINUMERIK, &["PROC GROOVE(REAL XBOT)", "G90 G54", "G0 Z50"]),
        Vec::<String>::new()
    );
    // Nothing changed: nothing to check in the called program.
    assert_eq!(
        rows(FANUC, &["G90 G54", "G0 X50.", "M98 P100"]),
        Vec::<String>::new()
    );
}

#[test]
fn a_one_shot_cycle_inside_a_modal_one_does_not_end_it() {
    // The cycle is left as a whole, so its last block is too.
    let program = [
        "G90 G0 X100 Z5",
        "G181 X80. Z-20. C0 K3 F100",
        "G74 X0. Z-12. D3 F0.12",
        "Z-25. C90",
        "G180",
    ];
    let answer = add(OKUMA, &["Z"], &program, None);
    assert_eq!(answer.text().split('\n').nth(3), Some("Z-25. C90"));
    assert!(
        answer.findings().iter().any(|row| row.starts_with("4 ")),
        "{:?}",
        answer.findings()
    );
}

#[test]
fn a_fanuc_cycle_that_drills_along_w_is_not_moved_in_z_by_half() {
    // With G17 the drilling axis is Z or W, whichever the block writes (B-63534EN, page 214):
    // a shift in Z would change the R level and leave the W.
    for block in [
        "G98 G81 X10. Y10. W-10. R2. F100",
        "G98 G81 X10. Y10. Z-10. W5. R2. F100",
    ] {
        let program = [
            "G17 G21 G90 G54",
            "G0 X0. Y0. Z100. W50.",
            block,
            "X20.",
            "G80",
        ];
        translate(FANUC, &[("dz", Json::Int(5))], &program, None).refused(&["3 cycle-plane"]);
        for axis in ["Z", "W"] {
            let answer = add(FANUC, &[axis], &program, None);
            assert_eq!(answer.text().split('\n').nth(2), Some(block));
            assert_eq!(answer.findings(), ["3 cycle-plane", "4 cycle-plane"]);
        }
        // A turn in XY and a shift in X move no W: the cycle is changed as before.
        let turned = rotate(FANUC, &program, None);
        assert_eq!(turned.findings(), Vec::<String>::new());
        assert_eq!(
            turned.text().split('\n').nth(3),
            Some("X-10. Y20."),
            "{}",
            turned.text()
        );
    }
    // U and V are positions along X and Y.
    let program = [
        "G17 G21 G90 G54",
        "G0 X0. Y0. Z100.",
        "G98 G81 X10. Y10. Z-10. R2. F100",
        "U20.",
        "G80",
    ];
    rotate(FANUC, &program, None).refused(&["4 cycle-plane"]);
}

// ---------------------------------------------------------------------------
// Haas: words of the chip-break cycle the expansion cannot express
// ---------------------------------------------------------------------------

#[test]
fn a_haas_peck_cycle_with_words_of_its_own_is_refused() {
    let head = ["G90 G21 G17 G54", "G0 X0. Y0. Z50."];
    for words in ["I3. J1. K1.", "Q3. K6.", "Q3. P500"] {
        let cycle = format!("G98 G73 X10. Y10. Z-10. R2. {words} F100.");
        let program = [head[0], head[1], cycle.as_str(), "G80"];
        expand(HAAS, &program, None).refused(&["3 param-unknown"]);
    }
    // With Q alone the same block is expanded.
    let program = [
        head[0],
        head[1],
        "G98 G73 X10. Y10. Z-10. R2. Q3. F100.",
        "G80",
    ];
    let answer = expand(HAAS, &program, None);
    assert!(answer.findings().is_empty(), "{}", answer.payload.dump());
    assert_ne!(answer.text(), answer.before, "nothing was expanded");
}

// ---------------------------------------------------------------------------
// Drilling levels and the distance mode
// ---------------------------------------------------------------------------

/// `min max` of the axis `axis` in the rows Extents writes for the whole program.
fn range(dialect: &str, program: &[&str], axis: &str) -> String {
    let answer = run("extents", dialect, &[], program, None);
    let rows = answer.payload.get("rows").items();
    let row = rows
        .iter()
        .find(|row| {
            row.get("scope").as_str() == Some("program") && row.get("axisId").as_str() == Some(axis)
        })
        .unwrap_or_else(|| panic!("no row for {}: {}", axis, answer.payload.dump()));
    let text = |key: &str| row.get(key).as_str().unwrap_or("").to_string();
    format!("{} {}", text("min"), text("max"))
}

#[test]
fn a_stored_cycle_keeps_its_levels_when_the_distance_mode_changes() {
    // Fanuc 30i-B, B-64484EN-2, p. 85, N023 and N024: a boring cycle stored in absolute mode
    // goes on with `G91 Y… K2`, and the two holes are bored and left at the same R point.
    // The R and Z in force are not read again as distances.
    let program = |cycle: &'static str, next: &'static str| {
        ["G90 G21 G17 G54", "G0 X0. Y0. Z50.", cycle, next, "G90 G80"]
    };
    for (dialect, next) in [(FANUC, "G91 X10. K2"), (HAAS, "G91 X10. L2")] {
        let program = program("G99 G81 X10. Y5. Z-10. R2. F300.", next);
        expand(dialect, &program, None).wrote(&[
            "G90 G21 G17 G54",
            "G0 X0. Y0. Z50.",
            "G99 X10. Y5.",
            "Z2.",
            "G1 Z-10. F300.",
            "G0 Z2.",
            "G91 X10.",
            "G1 Z-12.000",
            "G0 Z12.000",
            "X10.",
            "G1 Z-12.000",
            "G0 Z12.000",
            "G90 G80",
        ]);
        assert_eq!(range(dialect, &program, "Z"), "-10 50");
    }
    // Each word keeps the mode it was written in: the new depth counts from the R point, a
    // new R point from the start level.
    let deeper = program("G98 G81 X10. Y5. Z-10. R2. F300.", "G91 X10. Z-15.");
    assert_eq!(range(FANUC, &deeper, "Z"), "-13 50");
    // The other way round: written as distances, the levels stay where they were.
    let back = program("G91 G98 G81 X10. Y5. Z-12. R-48. F300.", "G90 X20.");
    assert_eq!(range(FANUC, &back, "Z"), "-10 50");
    let answer = expand(FANUC, &back, None);
    assert!(
        answer
            .text()
            .contains("G90 X20.\nZ2.000\nG1 Z-10.000\nG0 Z50.\nG90 G80"),
        "{}",
        answer.text()
    );
    // A depth counted from an R point that a later block moves in the other mode.
    let moved = program("G91 G98 G81 X10. Y5. Z-12. R-48. F300.", "G90 X20. R3.");
    expand(FANUC, &moved, None).refused(&["4 param-unknown"]);
}

// ---------------------------------------------------------------------------
// The reading of a feed without a decimal point
// ---------------------------------------------------------------------------

#[test]
fn a_feed_counted_in_steps_gets_no_decimal_point() {
    // Haas (operating manual 96-0107, 2006, p. 184 and 191): setting 162 decides how `X50` is
    // read, setting 77 how `F1000` is. With 162 on and 77 off, `X50` is 50 mm and the feed is
    // counted in steps of 0.0001 mm/min: `F1000001` is 100.0001 mm/min, and `F955001.0` would
    // be 955001.
    let program = ["G90 G21 G94 G17 G54", "G1 X10 F1000001", "G1 X20 F1000001."];
    let scaled = |dialect: &str, machine: &str, program: &[&str]| {
        let params = [
            ("percent", Json::from("95.5")),
            ("decimals", Json::from("1")),
        ];
        run_on("scale_feed", dialect, machine, &params, program, None)
            .text()
            .to_string()
    };
    for machine in ["preset-setting-162-on", "preset-setting-162-off"] {
        assert_eq!(
            scaled(HAAS, machine, &program),
            "G90 G21 G94 G17 G54\nG1 X10 F955001\nG1 X20 F955001.0"
        );
    }
    // A Fanuc lathe without a chosen machine: its lengths are read as written by default,
    // and three of its four settings count a feed per revolution in steps of 0.0001 mm.
    let turning = ["G18 G21 G99 G54", "G1 Z-10. F2501", "G1 Z-20. F0.25"];
    assert_eq!(
        scaled(FANUC_LATHE, "defaults", &turning),
        "G18 G21 G99 G54\nG1 Z-10. F2388\nG1 Z-20. F0.2"
    );
    // Where every number is as written, the point changes nothing.
    assert_eq!(
        scaled(FANUC, "preset-calculator", &program[..2]),
        "G90 G21 G94 G17 G54\nG1 X10 F955001.0"
    );
}

// ---------------------------------------------------------------------------
// Expand: more than one way to a cycle block
// ---------------------------------------------------------------------------

#[test]
fn a_cycle_that_a_jump_can_reach_is_not_expanded_from_the_line_above() {
    // The line above the target is not where the jump comes from: the return level written
    // between the holes was that of the line above.
    let cycle = "N100 G98 G81 X10. Y5. Z-10. R2. F300.";
    for dialect in [FANUC, HAAS] {
        let program = |level: &'static str, rest: &[&'static str]| {
            let mut out = vec!["G90 G21 G17 G54", "G0 X0. Y0. Z100.", level];
            out.extend(rest);
            out.extend(["G80", "M30"]);
            out
        };
        let goto = program("GOTO 100", &["G0 Z5.", cycle, "X20."]);
        expand(dialect, &goto, None).refused(&["5 start-unknown", "6 start-unknown"]);
        let call = if dialect == HAAS {
            "M97 P100"
        } else {
            "M98 Q100"
        };
        let called = program(call, &["G0 Z5.", cycle]);
        expand(dialect, &called, None).refused(&["5 start-unknown"]);
        // A block that can be skipped is the same: with `/` on, the tool stands at Z100.
        let skipped = program("/G0 Z5.", &[cycle]);
        expand(dialect, &skipped, None).refused(&["4 start-unknown"]);
        // Skipped, it does not end the cycle, and `X20.` drills.
        let ending = program(cycle, &["/G0 X50.", "X20."]);
        expand(dialect, &ending, None).refused(&["4 block-skip"]);
        // From further down, by a jump and by a loop.
        let back = program(cycle, &["G80", "G0 Z5.", "IF [#1 LT 5] GOTO 100"]);
        expand(dialect, &back, None).refused(&["3 start-unknown"]);
        let looped = program("WHILE [#1 LT 5] DO1", &[cycle, "G80", "G0 Z5.", "END1"]);
        expand(dialect, &looped, None).refused(&["4 start-unknown"]);
        // Another distance mode on the way of the jump.
        let mode = program("IF [#1 EQ 1] GOTO 100", &["G91", cycle]);
        expand(dialect, &mode, None).refused(&["5 start-unknown"]);

        // The level written again, or the same on every way: expanded.
        for program in [
            program(
                "GOTO 100",
                &["G0 Z5.", "N100 G0 Z50.", "G98 G81 X10. Y5. Z-10. R2. F300."],
            ),
            program("IF [#1 EQ 1] GOTO 100", &["M8", cycle, "X20."]),
            program("/M8", &[cycle]),
            program(
                "WHILE [#1 LT 5] DO1",
                &[cycle, "X20.", "G80", "#1 = #1 + 1", "END1"],
            ),
        ] {
            let answer = expand(dialect, &program, None);
            assert!(answer.findings().is_empty(), "{}", answer.payload.dump());
            assert!(!answer.text().contains("G81"), "{}", answer.text());
        }
        // A position the tool may not stand at is written out.
        let same = program("IF [#1 EQ 1] GOTO 100", &["X10. Y5.", cycle]);
        let answer = expand(dialect, &same, None);
        assert!(
            answer.text().contains("\nN100 G98 X10. Y5.\nZ2.\n"),
            "{}",
            answer.text()
        );
    }
}

#[test]
fn a_cycle_after_a_jump_target_needs_its_level_in_the_other_dialects() {
    let sinumerik = [
        "G90 G17 G54 G71",
        "G0 X0 Y0 Z100 F100",
        "GOTOF HOLES",
        "G0 Z5",
        "HOLES:",
        "MCALL CYCLE81(5,0,2,-10,0)",
        "X10 Y5",
        "MCALL",
        "M30",
    ];
    expand(SINUMERIK, &sinumerik, None).refused(&["7 start-unknown"]);
    let klartext = drilling(&[
        "4 FN 9: IF +Q1 EQU +0 GOTO LBL 1",
        "5 L Z+5 R0 FMAX",
        "6 LBL 1",
        "7 L X+10 Y+10 R0 FMAX M99",
        "8 END PGM A MM",
    ]);
    expand(KLARTEXT, &klartext, None).refused(&["15 start-unknown"]);
}

#[test]
fn a_mode_a_cycle_leaves_to_write_back_is_not_lost_at_a_jump() {
    // `N100 X7.` cuts at G1: the cycle written out leaves G0, and the jump passes the block
    // that got the G1 back. The move was a rapid.
    let program = |rest: &[&'static str]| {
        let mut out = vec!["G90 G21 G17 G54", "G0 X0. Y0. Z50."];
        out.extend(rest);
        out.push("M30");
        out
    };
    let cycle = "G98 G81 X10. Y5. Z-10. R2. F300.";
    let jump = "IF [#1 EQ 1] GOTO 100";
    let out = program(&["G1 X1. F100.", cycle, "G80", jump, "X5.", "N100 X7."]);
    expand(FANUC, &out, None).refused(&["4 param-unknown"]);
    // The way of the jump is at G0, the other one at G1.
    let into = program(&[jump, "G1 X1. F100.", cycle, "G80", "N100 X7."]);
    expand(FANUC, &into, None).refused(&["5 param-unknown"]);
    let written = program(&[jump, "G1 X1. F100.", cycle, "G80", "N100 G0 X7."]);
    let answer = expand(FANUC, &written, None);
    assert!(answer.findings().is_empty(), "{}", answer.payload.dump());
}

#[test]
fn a_jump_back_from_below_the_selection_reaches_a_cycle_in_it() {
    let program = [
        "G90 G21 G17 G54",
        "G0 X0. Y0. Z100.",
        "N100 G98 G81 X10. Y5. Z-10. R2. F300.",
        "G80",
        "G0 Z5.",
        "IF [#1 LT 5] GOTO 100",
        "M30",
    ];
    expand(FANUC, &program, Some((3, 4))).refused(&["3 start-unknown"]);
}

// ---------------------------------------------------------------------------
// A machine position written as a distance
// ---------------------------------------------------------------------------

#[test]
fn a_machine_position_under_g91_is_not_left_as_a_position() {
    // Fanuc 16i/18i-MB (B-63534EN-02, p. 149) and 30i-B (B-64484EN, p. 201): G53 takes
    // absolute values and is ignored under an incremental command. Mazak Matrix 2
    // (H740PB6043G, p. 335): the axes move by the values. Neither is a position a turn may
    // leave as it stands.
    const MAZAK: &str = "mazak";
    let program = |block: &'static str| {
        [
            "G90 G21 G17 G54",
            "G0 X10. Y10. Z50.",
            block,
            "G90 G0 X20. Y20.",
        ]
    };
    for dialect in [FANUC, HAAS, MAZAK] {
        for block in ["G91 G53 X10.", "G91 G53 Y-10. Z0."] {
            rotate(dialect, &program(block), None).refused(&["3 machine-distance"]);
            mirror_at_45(dialect, &program(block), None).refused(&["3 machine-distance"]);
        }
        // An absolute one stays, and so does a distance the turn does not change: no way, or
        // one along the axis it turns about. A shift changes no distance.
        for block in [
            "G90 G53 X10.",
            "G91 G53 X0. Y0.",
            "G91 G53 Z0.",
            "G91 G53 Z-5.",
            "G91 G28 X0. Y0.",
        ] {
            let answer = rotate(dialect, &program(block), None);
            assert_eq!(answer.findings(), ["3 machine-position"], "{}", block);
            assert_ne!(answer.text(), answer.before);
        }
        let shifted = translate(
            dialect,
            &[("dx", Json::Int(5))],
            &program("G91 G53 X10."),
            None,
        );
        assert_eq!(shifted.findings(), ["3 machine-position"]);
    }
    // The counter-spindle mirror of a lathe turns W round.
    let lathe = ["G18 G21 G99 G54", "G0 X50. Z5.", "G53 W-10.", "G0 X40. Z4."];
    let answer = run(
        "mirror",
        FANUC_LATHE,
        &[("about", Json::from("z")), ("z0", Json::Int(0))],
        &lathe,
        None,
    );
    answer.refused(&["3 machine-distance"]);
}

// ---------------------------------------------------------------------------
// Reports that said less than the program does
// ---------------------------------------------------------------------------

#[test]
fn the_range_of_a_back_boring_cycle_reaches_its_r_point() {
    // The tool goes to point R below the part first and bores up to Z (Fanuc 30i-B,
    // B-64484EN-2, p. 79). On Haas and Mazak that is `G77` (and `G87` on Mazak).
    for (dialect, cycle) in [(FANUC, "G87"), (HAAS, "G77"), ("mazak", "G87")] {
        let first = format!("G98 {} X10. Y5. Z-10. R-30. Q0.3 F100.", cycle);
        let program = [
            "G90 G21 G17 G54",
            "G0 X0. Y0. Z50.",
            first.as_str(),
            "X20.",
            "G80",
        ];
        assert_eq!(range(dialect, &program, "Z"), "-30 50");
    }
    // A repeat count of 0 drills nothing, so the tool goes to no level.
    let program = [
        "G90 G21 G17 G54",
        "G0 X0. Y0. Z50.",
        "G98 G87 Z-10. R-30. Q0.3 F100. K0",
        "G80",
    ];
    assert_eq!(range(FANUC, &program, "Z"), "50 50");
    // The next hole goes to the levels it stored.
    let program = [&program[..3], &["X10.", "G80"]].concat();
    assert_eq!(range(FANUC, &program, "Z"), "-30 50");
    // The R point of an ordinary cycle lies between its start and its bottom.
    let program = [
        "G90 G21 G17 G54",
        "G0 X0. Y0. Z50.",
        "G98 G85 X10. Y5. Z-10. R2. F100.",
        "G80",
    ];
    assert_eq!(range(FANUC, &program, "Z"), "-10 50");
}

#[test]
fn a_position_lost_at_a_repeat_count_of_0_names_the_count() {
    let program = [
        "G90 G21 G17 G54",
        "G0 X0. Y0. Z50.",
        "G98 G81 X10. Y5. Z-10. R2. F300. K0",
        "X20.",
        "G80",
    ];
    let answer = expand(FANUC, &program, None);
    answer.refused(&["3 call-form", "4 start-unknown"]);
    let rows = answer.payload.get("findings").items();
    let message = rows[1].get("message").as_str().unwrap_or("");
    assert!(
        message.contains("(Y, not known after K0 on line 3)"),
        "{}",
        message
    );
}

#[test]
fn a_code_that_calls_nothing_is_no_macro_call() {
    // `G22` limits where the tool may go; only `G66` runs a program after every move.
    for (block, call) in [
        ("G22 X100. Y100. Z50. I-100. J-100. K-50.", false),
        ("G66 P100 X100.", true),
    ] {
        let answer = add(FANUC, &["X"], &["G90 G54", block, "G0 X10."], None);
        assert_eq!(
            answer.findings(),
            ["2 cycle-not-reviewed", "3 cycle-not-reviewed"]
        );
        for row in answer.payload.get("findings").items() {
            let message = row.get("message").as_str().unwrap_or("");
            assert_eq!(message.contains("macro call"), call, "{}", message);
        }
    }
}

#[test]
fn a_spindle_angle_is_not_calculated_with_an_axis() {
    // R of `M19` is the angle the spindle stops at (Haas 96-0107, 2006, p. 169). Multiplied
    // together with X it turned the spindle elsewhere; so did RS on an Okuma mill.
    let double = |dialect: &str, addresses: &[&str], program: &[&str]| {
        let addresses = Json::Arr(addresses.iter().map(|a| Json::from(*a)).collect());
        let params = [
            ("operation", Json::from("multiply")),
            ("operand", Json::Int(2)),
            ("addresses", addresses),
        ];
        run("address_arithmetic", dialect, &params, program, None)
    };
    for (dialect, letter, block, changed) in [
        (HAAS, "R", "M19 R90. X10.", "M19 R90. X20."),
        ("okuma-osp-mill", "RS", "M19 RS=90 X10.", "M19 RS=90 X20."),
    ] {
        let answer = double(dialect, &["X", letter], &["G90 G17", block]);
        assert_eq!(
            answer.text(),
            format!("G90 G17\n{}", changed),
            "{}",
            dialect
        );
        assert_eq!(answer.findings(), ["2 angle"], "{}", dialect);
    }
    // Chosen alone, the angle is what the run is asked for.
    let answer = double(HAAS, &["R"], &["G90 G17", "M19 R45."]);
    assert_eq!(answer.text(), "G90 G17\nM19 R90.");
}

/// The speeds of a Klartext program after Scale Spindle Speeds at 200 per cent.
fn klartext_speeds_doubled(program: &[&str]) -> Vec<String> {
    run(
        "scale_speed",
        KLARTEXT,
        &[("percent", Json::Int(200))],
        program,
        None,
    )
    .text()
    .split('\n')
    .filter_map(|line| line.split_once(" S").map(|(_, speed)| speed.to_string()))
    .collect()
}

/// 5d-31: `OPEN FILE` (TNC 640 technical manual 34059x-11 p. 56) takes the name of a file. In a
/// block that begins with a word gEdit does not know, `S500` and `F200` may be such a name: the
/// commands leave them, and say so.
#[test]
fn a_klartext_block_that_begins_with_an_unknown_word_is_left_as_written() {
    let program = [
        "0 BEGIN PGM P MM",
        "1 TOOL CALL 5 Z S1000",
        "2 L X+10 R0 F100 M3",
        "3 OPEN FILE S500 F200",
        "4 ABC S600 F300",
        "5 FL X+10 D5 F400",
        "6 END PGM P MM",
    ];
    let half = [("percent", Json::Int(50))];
    let said = |answer: &Answer| answer.payload.get("findings").dump();
    let speeds = run("scale_speed", KLARTEXT, &half, &program, None);
    let mut wanted = program;
    wanted[1] = "1 TOOL CALL 5 Z S500";
    assert_eq!(speeds.text(), wanted.join("\n"));
    for word in ["S500 is left as written", "S600 is left as written"] {
        assert!(said(&speeds).contains(word), "{}", said(&speeds));
    }
    let feeds = run("scale_feed", KLARTEXT, &half, &program, None);
    let mut wanted = program;
    wanted[2] = "2 L X+10 R0 F50 M3";
    wanted[5] = "5 FL X+10 D5 F200";
    assert_eq!(feeds.text(), wanted.join("\n"));
    for word in ["F200 is left as written", "F300 is left as written"] {
        assert!(said(&feeds).contains(word), "{}", said(&feeds));
    }
    let list = run("tool_list", KLARTEXT, &[], &program, None);
    let row = &list.payload.get("rows").items()[0];
    assert_eq!(row.get("speed").as_str(), Some("1000"));
    assert_eq!(row.get("feed").as_str(), Some("100-400"));
    assert!(said(&list).contains("S500 stands in a block"));
}

/// 5d-31: the position commands do not move past such a block either. `DEF1 X+10` may move the axis
/// or change how the positions behind it are read, so it is refused by its name; the extents leave
/// its position out and say so.
#[test]
fn a_position_behind_an_unknown_klartext_word_is_refused_and_named() {
    let program = [
        "0 BEGIN PGM P MM",
        "1 TOOL CALL 5 Z S1000",
        "2 L X+0 Y+0 R0 FMAX M3",
        "3 DEF1 X+90 F200",
        "4 L Y+5",
        "5 END PGM P MM",
    ];
    let number = |value: i64| Json::Int(value);
    for (command, params) in [
        ("translate", vec![("dx", number(1))]),
        ("rotate", vec![("angle", number(90))]),
        ("mirror", vec![("axis", Json::from("X"))]),
        (
            "address_arithmetic",
            vec![
                ("operation", Json::from("add")),
                ("operand", number(1)),
                ("addresses", Json::Arr(vec![Json::from("X")])),
            ],
        ),
    ] {
        let answer = run(command, KLARTEXT, &params, &program, None);
        // Address Arithmetic adds to the axis of each block by itself.
        let moved = command == "address_arithmetic";
        let mut wanted = program;
        wanted[2] = if moved {
            "2 L X+1 Y+0 R0 FMAX M3"
        } else {
            wanted[2]
        };
        assert_eq!(answer.text(), wanted.join("\n"), "{command}");
        let said = answer.payload.get("findings").dump();
        assert!(said.contains("DEF1"), "{command}: {said}");
    }
    let extents = run("extents", KLARTEXT, &[], &program, None);
    let said = extents.payload.dump();
    assert!(
        said.contains("DEF1: a code the code database does not know"),
        "{said}"
    );
    assert!(!said.contains("\"90\""), "{said}");
}

/// Every hole of a pattern moves, also the last word in front of the bracket and the one behind a
/// name with the bracket directly behind it. Translate, Mirror and Rotate go on refusing it.
#[test]
fn address_arithmetic_changes_every_point_of_a_klartext_pattern() {
    for (point, changed) in [
        (
            "PATTERN DEF POS1 (X+25 Y+33.5) POS2 (X+15 Y+3 Z+0)",
            "PATTERN DEF POS1 (X+25 Y+38.5) POS2 (X+15 Y+8 Z+0)",
        ),
        (
            "PATTERN DEF POS1(Y+33,5 X+25) POS2( X+15 IY+3 Z+Q5)",
            "PATTERN DEF POS1(Y+38,5 X+25) POS2( X+15 IY+3 Z+Q5)",
        ),
        (
            "PATTERN DEF ~\n  POS1(X+25 ~\n  Y+33) ~\n  POS2 (Y+3)",
            "PATTERN DEF ~\n  POS1(X+25 ~\n  Y+38) ~\n  POS2 (Y+8)",
        ),
    ] {
        let body = format!("1 {point}");
        let mut program = vec!["0 BEGIN PGM T MM"];
        program.extend(body.split('\n'));
        program.push("2 END PGM T MM");
        let answer = run(
            "address_arithmetic",
            KLARTEXT,
            &[
                ("operation", Json::from("add")),
                ("operand", Json::Int(5)),
                ("addresses", Json::Arr(vec![Json::from("Y")])),
            ],
            &program,
            None,
        );
        assert_eq!(
            answer.text(),
            format!("0 BEGIN PGM T MM\n1 {changed}\n2 END PGM T MM")
        );
        for (command, params) in [
            ("translate", vec![("dy", Json::Int(1))]),
            ("mirror", vec![]),
            ("rotate", vec![("angle", Json::Int(90))]),
        ] {
            let answer = run(command, KLARTEXT, &params, &program, None);
            assert_eq!(answer.text(), program.join("\n"), "{command}: {point}");
            assert!(!answer.payload.get("findings").items().is_empty());
        }
    }
}

/// The points of a pattern in the lines behind `PATTERN DEF ~` start no block of their own.
#[test]
fn a_point_of_a_klartext_pattern_is_no_unknown_block() {
    for point in ["  POS1 (X+25 Y+33 Z+0)", "  POS1 (Z+0)"] {
        let program = [
            "0 BEGIN PGM T MM",
            "1 PATTERN DEF ~",
            point,
            "2 END PGM T MM",
        ];
        let answer = run(
            "translate",
            KLARTEXT,
            &[("dx", Json::Int(1))],
            &program,
            None,
        );
        let said = answer.payload.get("findings").dump();
        assert!(said.contains("cycle-position"), "{point}: {said}");
        assert!(!said.contains("unknown-code"), "{point}: {said}");
    }
}

/// A called program part may run the defined cycle, also when another cycle is defined between
/// the call and the part in the text. `S300` is in force at the definition only, where nothing is
/// cut, so it is an ordinary speed.
#[test]
fn the_speed_of_a_tap_that_a_called_program_part_runs_is_not_scaled() {
    let speeds = |call: &str| {
        klartext_speeds_doubled(&[
            "0 BEGIN PGM P MM",
            "1 TOOL CALL 5 Z S300",
            "2 CYCL DEF 207 TAP.-RIGID NEW ~",
            "   Q200=2 ~",
            "   Q239=+1",
            "3 TOOL CALL S500",
            call,
            "5 CYCL DEF 200 DRILLING ~",
            "   Q200=2",
            "6 TOOL CALL 6 Z S700",
            "7 CALL LBL 1",
            "8 L Z+100 R0 FMAX M2",
            "9 LBL 1",
            "10 L X+0 Y+0 R0 FMAX M99",
            "11 LBL 0",
            "12 END PGM P MM",
        ])
    };
    assert_eq!(speeds("4 CALL LBL 1"), ["600", "500", "1400"]);
    assert_eq!(speeds("4 CALL PGM HOLES.H"), ["600", "500", "1400"]);
    assert_eq!(
        speeds("4 L X+10 R0 FMAX ; CALL LBL 1"),
        ["600", "1000", "1400"]
    );
}

/// `M89` runs the defined cycle again at every position that follows, until `M99` or the next
/// definition. A speed written between two of them is the speed of the next tap.
#[test]
fn the_speed_of_a_tap_that_m89_repeats_is_not_scaled() {
    let program = [
        "0 BEGIN PGM P MM",
        "1 TOOL CALL 5 Z S300",
        "2 CYCL DEF 207 TAP.-RIGID NEW ~",
        "   Q200=2 ~",
        "   Q201=-20 ~",
        "   Q239=+1 ~",
        "   Q203=+0 ~",
        "   Q204=+50",
        "3 L X+0 Y+0 R0 FMAX M89",
        "4 TOOL CALL S500",
        "5 L X+10 R0 FMAX",
        "6 TOOL CALL S600",
        "7 LP PR+10 PA+20 R0 FMAX",
        "8 L X+20 R0 FMAX M99",
        // Block 11 taps with this one.
        "9 TOOL CALL S900",
        "10 L X+1 R0 F500",
        "11 L X+0 R0 FMAX M89",
        // The tool axis is no position, so this speed is the next tool's.
        "12 TOOL CALL 6 Z S2000",
        "13 CYCL DEF 200 DRILLING ~",
        "   Q200=2",
        "14 TOOL CALL S1000",
        "15 L X+5 R0 FMAX",
        "16 END PGM P MM",
    ];
    assert_eq!(
        klartext_speeds_doubled(&program),
        ["300", "500", "600", "900", "4000", "2000"]
    );
}

/// The control writes the name of a cycle parameter behind its value. In the lines before or
/// after a tool call it is no description of the tool.
#[test]
fn the_name_of_a_cycle_parameter_is_no_tool_description() {
    let program = [
        "0 BEGIN PGM P MM",
        "1 TOOL CALL 5 Z S300",
        "2 CYCL DEF 200 DRILLING ~",
        "   Q200=2 ;SET-UP CLEARANCE ~",
        "   Q201=-20 ;DEPTH",
        "3 L X+0 Y+0 R0 FMAX M99",
        "4 TOOL CALL 6 Z S400",
        "5 ; D12 CUTTER",
        "6 TOOL CALL 7 Z S500 ; D8 DRILL",
        "7 END PGM P MM",
    ];
    let answer = run("tool_list", KLARTEXT, &[], &program, None);
    let tools: Vec<(&str, &str)> = answer
        .payload
        .get("rows")
        .items()
        .iter()
        .map(|row| {
            let text = |key: &str| row.get(key).as_str().unwrap_or("");
            (text("tool"), text("description"))
        })
        .collect();
    assert_eq!(
        tools,
        [("T5", ""), ("T6", "D12 CUTTER"), ("T7", "D8 DRILL")]
    );
}

/// A tool given by a Q parameter is a tool change. The advice about a missing one and about a
/// lathe profile is for a program with tool words and no change at all.
#[test]
fn a_klartext_tool_given_by_a_parameter_needs_no_other_profile() {
    let program = [
        "0 BEGIN PGM P MM",
        "1 TOOL CALL Q5 Z S1000",
        "2 L X+1 R0 F100",
        "3 END PGM P MM",
    ];
    let answer = run("tool_list", KLARTEXT, &[], &program, None);
    let messages: Vec<&str> = answer
        .payload
        .get("findings")
        .items()
        .iter()
        .map(|finding| finding.get("message").as_str().unwrap_or(""))
        .collect();
    assert_eq!(messages.len(), 1, "{messages:?}");
    assert!(messages[0].contains("TOOL CALL Q5"), "{messages:?}");
    // The tool words of a turning program under a milling profile still get it.
    let turning = ["T0101", "G1 X10. F0.2"];
    let answer = run("tool_list", FANUC, &[], &turning, None);
    let payload = answer.payload.dump();
    assert!(payload.contains("lathe profile"), "{payload}");
}

/// `line severity check` of every row of Check Program, on a Klartext program that writes `body`
/// between a tool call and a cycle call by `M99`.
fn klartext_checked(body: &[&str], below: &[&str]) -> Vec<String> {
    let mut program = vec!["0 BEGIN PGM P MM", "1 TOOL CALL 5 Z S300 M3"];
    program.extend(body);
    program.push("3 L X+10 Y+0 R0 FMAX M99");
    program.push("4 M30");
    program.extend(below);
    program.push("9 END PGM P MM");
    let answer = run("program_checks", KLARTEXT, &[], &program, None);
    answer
        .payload
        .get("rows")
        .items()
        .iter()
        .map(|row| {
            let text = |key: &str| row.get(key).as_str().unwrap_or("").to_string();
            let line = row.get("line").dump();
            format!("{line} {} {}", text("severity"), text("checkId"))
        })
        .collect()
}

/// A part or a program called above the cycle call may define the cycle: `M99` calls the one
/// defined last while the program runs, not the one above it in the text.
#[test]
fn a_cycle_call_behind_a_klartext_call_is_no_error() {
    let drill = [
        "5 LBL 1",
        "6 CYCL DEF 200 DRILLING ~",
        "   Q200=2",
        "7 LBL 0",
    ];
    assert_eq!(klartext_checked(&["2 CALL LBL 1"], &drill), [] as [&str; 0]);
    assert_eq!(
        klartext_checked(&["2 CALL PGM CYCDEF.H"], &[]),
        [] as [&str; 0]
    );
    // Nothing called: no line that runs before the call defines a cycle.
    for body in [
        &[][..],
        &["2 L X+0 Y+0 R0 FMAX"],
        &["2 L X+0 R0 FMAX ; CALL LBL 1"],
    ] {
        let line = 3 + body.len();
        assert_eq!(
            klartext_checked(body, &[]),
            [format!("{line} error cycleUndefined")],
            "{body:?}"
        );
    }
}

/// A program called above a cycle call may define a tap, and this run does not read it: a speed
/// changed here gets a warning when no line of this program defines a cycle. The call has one of its
/// own, for the taps the other program runs itself (5b-01).
#[test]
fn a_speed_changed_before_a_cycle_of_a_called_klartext_program_gets_a_warning() {
    let answer = |body: &[&str]| {
        let mut program = vec!["0 BEGIN PGM P MM", "1 TOOL CALL 5 Z S300"];
        program.extend(body);
        program.push("9 END PGM P MM");
        let percent = [("percent", Json::Int(50))];
        run("scale_speed", KLARTEXT, &percent, &program, None).findings()
    };
    let call = "2 CALL PGM TAPDEF.H";
    for run_it in ["3 L X+1 R0 FMAX M99", "3 L X+1 R0 FMAX M89", "3 CYCL CALL"] {
        let findings = answer(&[call, run_it]);
        assert_eq!(findings, ["3 ", "4 "], "{run_it}");
    }
    let none = [] as [&str; 0];
    assert_eq!(
        answer(&["2 L X+1 R0 FMAX M99", "3 CALL PGM TAPDEF.H"]),
        ["4 "]
    );
    assert_eq!(answer(&[call, "3 L X+1 R0 FMAX"]), ["3 "]);
    // The cycle stands in this program, and it is no tap.
    let drill = "5 CYCL DEF 200 DRILLING Q200=2";
    assert_eq!(
        answer(&[
            "2 CALL LBL 1",
            "3 L X+1 R0 FMAX M99",
            "4 LBL 1",
            drill,
            "6 LBL 0"
        ]),
        none
    );
}

/// An Okuma lathe with a tool changer: `call` after a drilling cycle and a cut with T1.
fn after_t1(call: &str) -> [String; 12] {
    [
        "T0101",
        "G94",
        "M110",
        "SB=1000 M13",
        "G00 X60 Z5 C0",
        "G01 X50 Z-10 F100",
        "G181 X50 Z-12 C0 K3 F120",
        call,
        "G180",
        "G00 X60 Z5",
        "G01 X50 Z-10 F50",
        "M02",
    ]
    .map(str::to_string)
}

/// The words of the tool changer were not read as tool calls: the tool list gave the feed of
/// the new tool to T1, Check Program saw no tool change and the time went to T1.
#[test]
fn an_okuma_tool_changer_word_calls_its_tool_in_every_report() {
    for (call, tool, offset) in [
        ("TD=010005 M423", "T5", ""),
        ("TD=010005M423", "T5", ""),
        ("TS=010005", "T5", ""),
        ("TL=050505", "T5", "05"),
        ("TL= 050505", "T5", "05"),
        ("TD= 010005 M423", "T5", ""),
        ("TD = 010005 M423", "T5", ""),
        ("TS =010005", "T5", ""),
    ] {
        let program = after_t1(call);
        let program: Vec<&str> = program.iter().map(String::as_str).collect();
        let list = run("tool_list", OKUMA, &[], &program, None).payload;
        let rows: Vec<[&str; 3]> = list
            .get("rows")
            .items()
            .iter()
            .map(|row| ["tool", "offsets", "feed"].map(|key| row.get(key).as_str().unwrap_or("")))
            .collect();
        assert_eq!(
            rows,
            [["T1", "01", "100-120 /min"], [tool, offset, "50 /min"]],
            "{}",
            call
        );

        let checks = run("program_checks", OKUMA, &[], &program, None).payload;
        let ids: Vec<&str> = checks
            .get("rows")
            .items()
            .iter()
            .filter_map(|row| row.get("checkId").as_str())
            .collect();
        assert!(
            ids.contains(&"toolChangeInCycle"),
            "{}: {}",
            call,
            checks.dump()
        );

        let time = run("time_estimate", OKUMA, &[], &program, None).payload;
        let message = time.get("message").as_str().unwrap_or("");
        assert!(message.contains("2 tools"), "{}: {}", call, message);
    }
}

/// A tool group: the control chooses the tool, so its feed and time belong to no numbered one.
#[test]
fn an_okuma_tool_group_is_a_change_without_a_tool_number() {
    for call in ["TDG=010012 M423", "TG=05 OG=1", "TSG=010012", "TL=V5"] {
        let program = after_t1(call);
        let program: Vec<&str> = program.iter().map(String::as_str).collect();
        let list = run("tool_list", OKUMA, &[], &program, None).payload;
        assert_eq!(list.get("rows").items().len(), 1, "{}", call);
        let text = list.dump();
        let word = call.split(' ').next().unwrap();
        assert!(text.contains("100-120 /min"), "{}: {}", call, text);
        assert!(
            text.contains(&format!("cannot read ({}): 1 feed (F50)", word)),
            "{}: {}",
            call,
            text
        );
        let time = run("time_estimate", OKUMA, &[], &program, None).payload;
        let message = time.get("message").as_str().unwrap_or("");
        assert!(message.contains("2 tools"), "{}: {}", call, message);
    }
}

/// `MT=` and the magazine words prepare or move a tool and call none.
#[test]
fn an_okuma_word_that_prepares_a_tool_calls_none() {
    for call in [
        "MT=0501",
        "MT=1 TDG=0012",
        "TG=05 MT=01",
        "MTM=0 TD=03",
        "MTS=5",
        "TC=1",
        "TDS=02",
        "TD=0 M323",
        "M321",
    ] {
        let program = after_t1(call);
        let program: Vec<&str> = program.iter().map(String::as_str).collect();
        let list = run("tool_list", OKUMA, &[], &program, None).payload;
        assert_eq!(list.get("rows").items().len(), 1, "{}", call);
        assert!(!list.dump().contains("cannot read"), "{}", call);
        let checks = run("program_checks", OKUMA, &[], &program, None).payload;
        assert!(!checks.dump().contains("toolChangeInCycle"), "{}", call);
    }
}

/// Two words without a readable number, or a plain `T` beside a word of the tool changer: the
/// tool list warned or took one of them, and the time estimate gave the time to T1.
#[test]
fn an_okuma_block_with_two_tool_words_is_an_unknown_tool_in_every_report() {
    for (call, written) in [
        ("TDG=010012 TSG=010013", "TDG=010012 TSG=010013"),
        ("TL=V1 TD=V2", "TL=V1 TD=V2"),
        ("TL=12012 TDG=05", "TL=12012 TDG=05"),
        ("TL=050607 T0202", "TL=050607 T0202"),
        ("T0202 M08 TL = 050607", "T0202 TL = 050607"),
        ("TD=010005 T0202", "TD=010005 T0202"),
        ("T0000 TL=050607", "T0000 TL=050607"),
        ("T0001 TL=050607", "T0001 TL=050607"),
    ] {
        let program = after_t1(call);
        let program: Vec<&str> = program.iter().map(String::as_str).collect();
        let list = run("tool_list", OKUMA, &[], &program, None).payload;
        assert_eq!(list.get("rows").items().len(), 1, "{}", call);
        let text = list.dump();
        assert!(text.contains("100-120 /min"), "{}: {}", call, text);
        assert!(
            text.contains(&format!("cannot read ({}): 1 feed (F50)", written)),
            "{}: {}",
            call,
            text
        );
        let time = run("time_estimate", OKUMA, &[], &program, None).payload;
        let message = time.get("message").as_str().unwrap_or("");
        assert!(message.contains("2 tools"), "{}: {}", call, message);
        assert!(time.dump().contains(written), "{}: {}", call, time.dump());
        let checks = run("program_checks", OKUMA, &[], &program, None).payload;
        assert!(
            checks.dump().contains("toolChangeInCycle"),
            "{}: {}",
            call,
            checks.dump()
        );
    }
}

/// The program loads an unknown tool and then T1 again: Check Program took the second `T0101`
/// for the tool that was still in the turret.
#[test]
fn a_tool_after_an_unknown_okuma_tool_is_a_change() {
    let program = [
        "T0101",
        "G94",
        "M110",
        "SB=1000 M13",
        "T0101 TL=050607",
        "G00 X60 Z5 C0",
        "G181 X50 Z-12 C0 K3 F120",
        "T0101",
        "G180",
        "M02",
    ];
    let checks = run("program_checks", OKUMA, &[], &program, None).payload;
    assert!(
        checks.dump().contains("toolChangeInCycle"),
        "{}",
        checks.dump()
    );
}

/// No tool number has a decimal point: `TD=12.5` is a variable of the program, and the feeds
/// behind it stay with the tool that is in the turret.
#[test]
fn an_okuma_tool_word_with_a_decimal_point_calls_no_tool() {
    for line in [
        "TD=12.5",
        "TS=100.",
        "TL=050607.",
        "TL=100.5",
        "TD = 12.5",
        "TDG=12.5",
    ] {
        let program = after_t1(line);
        let program: Vec<&str> = program.iter().map(String::as_str).collect();
        let list = run("tool_list", OKUMA, &[], &program, None).payload;
        let feeds: Vec<&str> = list
            .get("rows")
            .items()
            .iter()
            .filter_map(|row| row.get("feed").as_str())
            .collect();
        assert_eq!(feeds, ["50-120 /min"], "{}", line);
        assert!(!list.dump().contains("cannot read"), "{}", line);
        let time = run("time_estimate", OKUMA, &[], &program, None).payload;
        let message = time.get("message").as_str().unwrap_or("");
        assert!(message.contains("1 tool"), "{}: {}", line, message);
    }
}

// ---------------------------------------------------------------------------
// The end of a radius compensation, and the units of a feed
// ---------------------------------------------------------------------------

/// 5b-24: a `DEP` block ends the compensation (TNC 640 Klartext 892903-18, 2019, p. 148), and so
/// does the definition of a rotation (TNC 640 cycles 892905-18, 2019, p. 235-236).
#[test]
fn a_klartext_departure_ends_the_compensation_for_a_cycle() {
    let program = |leave: &'static str| {
        drilling(&[
            "4 L X+10 Y+10 RL F500",
            leave,
            "6 L X+5 Y+5 Z+50 FMAX",
            "7 CYCL CALL",
            "8 END PGM A MM",
        ])
    };
    for leave in [
        "5 DEP LCT X-20 Y-20 R8",
        "5 DEP LT LEN5",
        "5 L X-20 Y-20 R0",
    ] {
        let answer = expand(KLARTEXT, &program(leave), None);
        assert_ne!(
            answer.text(),
            answer.before,
            "{leave}: {:?}",
            answer.findings()
        );
        assert!(!answer.payload.dump().contains("radius-comp"), "{leave}");
    }
    let answer = expand(KLARTEXT, &program("5 L X-20 Y-20"), None);
    assert!(answer.payload.dump().contains("radius-comp"));
}

/// Brother `G100` ends `G41`, though it is a motion code: the cycle behind it can be expanded, and
/// a selection may start under the `G41` when it holds the `G100`.
#[test]
fn a_tool_change_ends_the_compensation_from_outside_its_group() {
    let brother = "brother";
    let program = |change: &'static str| {
        [
            "G90 G17 G54 G94",
            "G100 T1 X0. Y0. Z50. S3000 M3",
            "G41 D1 G1 X10. F500.",
            change,
            "G0 X0. Y0. Z50.",
            "G98 G81 X10. Y10. Z-10. R2. F100.",
            "G80",
        ]
    };
    let ended = expand(brother, &program("G100 T2 X0. Y0. Z50. S3000 M3"), None);
    assert_ne!(ended.text(), ended.before, "{}", ended.payload.dump());
    let held = expand(brother, &program("X20."), None);
    assert!(held.payload.dump().contains("radius-comp"));

    let mirror = |change| mirror_x(brother, &program(change), Some((4, 5)));
    let held = mirror("X20.");
    assert!(held.payload.dump().contains("selection-mode"));
    let ended = mirror("G100 T2");
    assert!(
        !ended.payload.dump().contains("selection-mode"),
        "{}",
        ended.payload.dump()
    );
}

fn mirror_x(dialect: &str, program: &[&str], selection: Option<(usize, usize)>) -> Answer {
    let params = [("about", Json::from("y-axis"))];
    run("mirror", dialect, &params, program, selection)
}

/// 5b-15: after `G70` the feed stays in mm/min on a control whose basic system is metric; only
/// `G700` switches it (840D sl/828D Grundlagen, 2013, p. 166-167).
#[test]
fn the_time_of_a_feed_after_g70_is_that_of_the_basic_system() {
    let time = |code: &str, x: &str| -> String {
        let (units, end) = (format!("{code} G90 G94 G17"), format!("G1 X{x} F500"));
        let program = [units.as_str(), "G0 X0 Y0 Z0", end.as_str()];
        let params = [
            ("motionUnits", Json::from("mm")),
            ("rapidX", Json::Int(30000)),
            ("rapidY", Json::Int(30000)),
            ("rapidZ", Json::Int(20000)),
            ("rapidKind", Json::from("straight")),
            ("toolChange", Json::Int(4)),
        ];
        let answer = run("time_estimate", SINUMERIK, &params, &program, None);
        let message = answer.payload.get("message").as_str().unwrap_or("");
        message.to_string()
    };
    // 1000 mm at 500 mm/min take two minutes, in either unit of the position.
    let metric = time("G71", "1000");
    assert!(metric.contains("2:00"), "{metric}");
    assert_eq!(time("G710", "1000"), metric);
    let inches = time("G70", "39.3700787401574803");
    assert!(inches.contains("2:00"), "{inches}");
    let both = time("G700", "39.3700787401574803");
    assert!(!both.contains("2:00"), "{both}");
}

/// 5b-16, 5b-41: the percentage behind `M103` and the angle beside `M19` are no rates. They were
/// scaled, and the time was that of a feed of 20 mm/min.
#[test]
fn the_percentage_of_m103_and_the_angle_of_m19_are_no_rates() {
    let half = [("percent", Json::Int(50))];
    let program = [
        "TOOL CALL 1 Z S3000 F400",
        "L X+50 F120 M103 F20",
        "L X+90 M103 F30",
    ];
    let answer = run("scale_feed", KLARTEXT, &half, &program, None);
    answer.wrote(&[
        "TOOL CALL 1 Z S3000 F200",
        "L X+50 F60 M103 F20",
        "L X+90 M103 F30",
    ]);
    let program = ["G21 G90 S800 M3", "M19 S90", "S45 M19"];
    let answer = run("scale_speed", FANUC, &half, &program, None);
    answer.wrote(&["G21 G90 S400 M3", "M19 S90", "S45 M19"]);

    let program = [
        "T1 M6",
        "S800 M3",
        "G1 X1. F100.",
        "M19 S90",
        "G1 X2.",
        "M30",
    ];
    let list = run("tool_list", FANUC, &[], &program, None).payload.dump();
    assert!(list.contains("\"800\"") && !list.contains("90"), "{list}");
}

/// 5b-72: Address Arithmetic halved the percentage behind `M103`, the feed of `M128` and the angle
/// beside `M19`. A word that belongs to a code of its block stays, and the run lists it.
#[test]
fn address_arithmetic_leaves_the_words_of_a_code() {
    let half = |address: &str| {
        [
            ("operation", Json::from("multiply")),
            ("operand", Json::Float(0.5)),
            ("addresses", Json::Arr(vec![Json::from(address)])),
        ]
    };
    let says = |answer: &Answer, line: i64, text: &str| {
        let said = answer
            .payload
            .get("findings")
            .items()
            .iter()
            .any(|finding| {
                finding.get("line").as_int() == Some(line)
                    && finding
                        .get("message")
                        .as_str()
                        .is_some_and(|said| said.contains(text))
            });
        assert!(said, "{text}: {}", answer.payload.dump());
    };
    let program = [
        "TOOL CALL 1 Z S3000 F400",
        "L X+5 F800 M103 F20",
        "M128 F1000",
        "L X+9 F600",
    ];
    let answer = run("address_arithmetic", KLARTEXT, &half("F"), &program, None);
    answer.wrote(&[
        "TOOL CALL 1 Z S3000 F200",
        "L X+5 F400 M103 F20",
        "M128 F1000",
        "L X+9 F300",
    ]);
    says(&answer, 2, "F20: a value of M103, so it is left as written");
    says(
        &answer,
        3,
        "F1000: a value of M128, so it is left as written",
    );
    let program = ["G21 G90 S800 M3", "M19 S90.", "S45. M19"];
    let answer = run("address_arithmetic", FANUC, &half("S"), &program, None);
    answer.wrote(&program);
    says(&answer, 2, "S90.: a value of M19, so it is left as written");
    says(&answer, 3, "S45.: a value of M19, so it is left as written");
}

/// 5b-06: `G66.1 P1`, `G66.1 P2` and one `G67`: the first call is still on, so the words behind it
/// are values for its macro. One `G67` ended both, and Address Arithmetic changed them.
#[test]
fn address_arithmetic_knows_that_macro_calls_nest() {
    let add = [
        ("operation", Json::from("add")),
        ("operand", Json::Float(5.0)),
        (
            "addresses",
            Json::Arr(vec![Json::from("X"), Json::from("F")]),
        ),
    ];
    const HEAD: &str = "G17 G21 G90 G0 X10. F100.";
    const HEAD_ADDED: &str = "G17 G21 G90 G0 X15. F105.";
    for profile in [FANUC, "haas", "mazak"] {
        for call in ["G66.1", "G66"] {
            let (outer, inner) = (format!("{call} P1"), format!("{call} P2"));
            let program = [
                HEAD,
                &outer,
                &inner,
                "G67",
                "X20. F30.",
                "G67",
                "X40.",
                "M30",
            ];
            let answer = run("address_arithmetic", profile, &add, &program, None);
            let mut want = program;
            (want[0], want[6]) = (HEAD_ADDED, "X45.");
            answer.wrote(&want);
            let left = answer.findings();
            assert!(
                left.contains(&"5 cycle-not-reviewed".to_string()),
                "{profile} {call}: {left:?}"
            );
            let answer = run("address_arithmetic", profile, &add, &program, Some((5, 5)));
            assert_eq!(answer.text(), "X20. F30.", "{profile} {call}");
        }
        // An end without a call ends nothing.
        let answer = run(
            "address_arithmetic",
            profile,
            &add,
            &[HEAD, "G67", "X20."],
            None,
        );
        answer.wrote(&[HEAD_ADDED, "G67", "X25."]);
    }
    // `G67` ends the `G130`, and the `G66.1` above it goes on.
    let program = [
        HEAD,
        "G66.1 P1",
        "G130 X5. Y1.",
        "G67",
        "G0 X10. Y3.",
        "G67",
        "X40.",
    ];
    let answer = run("address_arithmetic", "mazak", &add, &program, None);
    let text = answer.text();
    assert!(text.contains("\nG0 X10. Y3.\nG67\nX45."), "{text}");
}

/// 5d-09, 5d-58: words written without a blank behind an `=` word. A number holds no letter, so
/// the next word begins behind it, and every command sees it.
#[test]
fn an_okuma_word_behind_a_packed_equals_word_is_read() {
    let factor = [("percent", Json::Int(50))];
    let program = [
        "G97 S1000 M3",
        "G95 G1 X=50F0.30",
        "Z=20.5S800",
        "TD=010005M423",
        "TL=050607F0.2",
        "X=-3F8FA=300",
    ];
    let speeds = run("scale_speed", OKUMA, &factor, &program, None);
    let speeds = speeds.text();
    assert!(speeds.contains("G97 S500 M3"), "{speeds}");
    assert!(speeds.contains("Z=20.5S400"), "{speeds}");
    let feeds = run("scale_feed", OKUMA, &factor, &program, None);
    let feeds = feeds.text();
    assert!(feeds.contains("G1 X=50F0.15"), "{feeds}");
    assert!(feeds.contains("TL=050607F0.1"), "{feeds}");
    assert!(feeds.contains("X=-3F4FA=300"), "{feeds}");
    let moved = run(
        "address_arithmetic",
        OKUMA,
        &[
            ("operation", Json::from("add")),
            ("operand", Json::Int(1)),
            ("addresses", Json::Arr(vec![Json::from("Z")])),
        ],
        &["G90 G0 X=100Z50"],
        None,
    );
    assert!(
        moved.text().contains("X=100Z51"),
        "{}",
        moved.payload.dump()
    );
    let list = run("tool_list", OKUMA, &[], &program, None).payload.dump();
    assert!(list.contains("0.2-8 /rev"), "{list}");
}

/// A name that runs on into the next word (`DIA1F0.2`) cannot be cut: the control has no rule for
/// it, so the `F` keeps its value and the command says so.
#[test]
fn an_okuma_word_lost_behind_a_name_is_left_and_named() {
    let factor = [("percent", Json::Int(50))];
    for (command, word, line) in [
        ("scale_feed", "F0.2", "G1 X=DIA1F0.2"),
        ("scale_speed", "S500", "G97 X=DIA1S500"),
    ] {
        for dialect in [OKUMA, "okuma-osp-mill"] {
            let answer = run(command, dialect, &factor, &["DIA1=50", line], None);
            assert_eq!(answer.text(), format!("DIA1=50\n{line}"), "{dialect}");
            let said = answer.payload.get("findings").dump();
            assert!(said.contains(word), "{dialect}: {said}");
        }
        // A name of four characters is a name and holds no word, and so is a variable of the control.
        for name in ["AB", "VAB"] {
            let block = format!("X={name}{}1", &word[..1]);
            let answer = run(command, OKUMA, &factor, &[&block], None);
            assert_eq!(answer.payload.get("findings").dump(), "[]", "{block}");
        }
    }
}

/// The letters behind a number can be an operator: `X=10DIV3` is no `X=10`, and is not moved as one.
#[test]
fn an_operator_written_against_a_number_starts_no_word() {
    for (dialect, line) in [
        ("sinumerik", "G0 X=10DIV3"),
        ("sinumerik", "G0 X=(10)MOD3"),
        ("sinumerik", "G0 X=[1]AND3"),
        ("okuma-osp-mill", "G0 X=[1]AND3"),
        (OKUMA, "G0 X=10MOD3"),
    ] {
        let program = ["G90", line];
        let dx = [("dx", Json::Int(1))];
        let answer = run("translate", dialect, &dx, &program, None);
        assert_eq!(answer.text(), program.join("\n"), "{dialect}");
    }
}

/// A name on this control begins with two letters or underscores, so `X10Y20CR` in `G2X10Y20CR=15`
/// is none: it is the words `X10`, `Y20` and `CR=15`, which move and turn with their block.
#[test]
fn a_block_of_packed_words_that_ends_in_an_equals_word_is_read() {
    let program = |line| ["G17 G90 G54", "G0 X0 Y0 Z10", line, "G1 X50 Y60"];
    let up = [("dy", Json::Int(1))];
    for (line, moved) in [
        ("G2X10Y20CR=15", "G2X10Y21CR=15"),
        ("N10G2X10Y20CR=15", "N10G2X10Y21CR=15"),
        ("X10Y20CR=15", "X10Y21CR=15"),
        ("G1X10Y20RND=2", "G1X10Y21RND=2"),
        ("G1X10Y20CHF=2F300", "G1X10Y21CHF=2F300"),
        ("G0X10Y20SPOS=90", "G0X10Y21SPOS=90"),
        ("G1Y=10F300", "G1Y=11F300"),
    ] {
        for dialect in [SINUMERIK, "sinumerik"] {
            let answer = run("translate", dialect, &up, &program(line), None);
            answer.wrote(&["G17 G90 G54", "G0 X0 Y1 Z10", moved, "G1 X50 Y61"]);
        }
    }
    // A position by a variable is a formula, which Translate refuses.
    let formula = run("translate", SINUMERIK, &up, &program("G1X10Y=R1"), None);
    formula.refused(&["3 expression"]);

    let turned = run("mirror", SINUMERIK, &[], &program("G2X10Y20CR=15"), None);
    turned.wrote(&[
        "G17 G90 G54",
        "G0 X0 Y0 Z10",
        "G3X-10Y20CR=15",
        "G1 X-50 Y60",
    ]);
    let one_block = ["G17 G90 G54", "G2X80Y90CR=15"];
    assert_eq!(range(SINUMERIK, &one_block, "Y"), "90 90");
    let half = [("percent", Json::Int(50))];
    let feed = ["G94", "G1X=10F300"];
    run("scale_feed", SINUMERIK, &half, &feed, None).wrote(&["G94", "G1X=10F150"]);

    // An address with its number, and a name of the program, are one name as before.
    for line in ["AB12=5", "MA1=3", "R1=5", "X1=100"] {
        let answer = run("translate", SINUMERIK, &up, &["G90", line], None);
        assert_eq!(answer.text(), format!("G90\n{line}"));
    }
    // No packed words have an underscore: `X1_POS` is no X1.
    for line in ["X1_POS=5", "N10 X1_POS=5", "X10Y20_A=5"] {
        let answer = add(SINUMERIK, &["X", "Y"], &["G90", "G0 X10 Y10", line], None);
        answer.wrote(&["G90", "G0 X15 Y15", line]);
    }
}

/// A `/` behind the variable of a block is a block skip mark where no operand of a division stands
/// behind it (`#1=5 /Z5.`): the word is behind the formula, and no command passes it in silence.
#[test]
fn a_word_behind_a_skip_mark_and_a_variable_is_named() {
    let up = [("dz", Json::Int(1))];
    let program = |line| {
        [
            "G90 G17",
            "G0 X1. Y1. Z50.",
            "G1 Z40. F100.",
            line,
            "G1 Z9.",
            "M30",
        ]
    };
    for (dialect, line) in [
        ("fanuc-gcode", "#1=5 /Z5."),
        ("fanuc-gcode", "#1=5./Z5."),
        ("fanuc-gcode", "#1=#2/Z5."),
        ("fanuc-gcode", "#1=[#2+1] /Z5."),
        ("fanuc-gcode", "#1=5 /2 Z5."),
        ("fanuc-gcode", "X10. /#1=5 /Z5."),
        ("haas", "#1=5 /Z5."),
        (SINUMERIK, "R1=5 /Z5"),
        ("okuma-osp-mill", "VC1=5 /Z5."),
    ] {
        let program = program(line);
        run("translate", dialect, &up, &program, None).refused(&["4 word-unknown"]);
        let moved = add(dialect, &["Z"], &program, None);
        assert_eq!(moved.findings(), ["4 word-unread"], "{dialect} {line}");
        assert_eq!(moved.text().split('\n').nth(3), Some(line));
    }
    // A division stays one value.
    for (dialect, line) in [
        ("fanuc-gcode", "#1=#2/#3"),
        ("fanuc-gcode", "#1=5/2"),
        ("fanuc-gcode", "#1=5 / 2"),
        ("fanuc-gcode", "#1=#2/SIN[#3]"),
        (SINUMERIK, "R1=R2/2"),
        (SINUMERIK, "R1=R2/LAENGE"),
        ("okuma-osp-mill", "VC1=VC2/[VC3+1]"),
        ("okuma-osp-mill", "VC1=VC2/DIA1"),
    ] {
        let program = program(line);
        let moved = add(dialect, &["Z"], &program, None);
        assert_eq!(moved.findings(), [""; 0], "{dialect} {line}");
        let answer = run("translate", dialect, &up, &program, None);
        assert_ne!(answer.text(), answer.before, "{dialect} {line}");
        assert_eq!(answer.text().split('\n').nth(3), Some(line));
    }
}

/// A word behind a variable, a closed bracket or a function is a word of its own without a blank
/// too: a parameter of this control is `R` with a number, and no name begins with one letter.
#[test]
fn a_word_behind_a_variable_or_a_closed_bracket_is_read() {
    let half = [("percent", Json::Int(50))];
    let up = [("dy", Json::Int(1))];
    for value in ["R1", "R1+R2", "(R1+5)", "2*R1", "10*SIN(30)", "$AA_IM[X]"] {
        let feed = |feed: u32| format!("G1 X={value}F{feed}");
        let answer = run("scale_feed", SINUMERIK, &half, &["G94", &feed(300)], None);
        answer.wrote(&["G94", &feed(150)]);
        let answer = add(SINUMERIK, &["F"], &["G94", &feed(300)], None);
        answer.wrote(&["G94", &feed(305)]);
        let speed = |speed: u32| format!("G97 X={value}S{speed}");
        let answer = run("scale_speed", SINUMERIK, &half, &[&speed(500)], None);
        answer.wrote(&[&speed(250)]);

        let packed = |y: u32| format!("G1 X={value}Y{y}F300");
        let program = ["G90 G17", "G0 X0 Y0 Z10", &packed(5), "X50 Y60"];
        let answer = run("translate", SINUMERIK, &up, &program, None);
        answer.wrote(&["G90 G17", "G0 X0 Y1 Z10", &packed(6), "X50 Y61"]);
    }
    let mill = ["G90 G17", "G0 X0. Y0.", "G1 X=VC1Y5."];
    let answer = run("translate", "okuma-osp-mill", &up, &mill, None);
    answer.wrote(&["G90 G17", "G0 X0. Y1.", "G1 X=VC1Y6."]);
    // One name of the control and of the program, however it reads.
    let name = ["G94", "G1 X=LAENGEF300"];
    let answer = run("scale_feed", SINUMERIK, &half, &name, None);
    assert_eq!(answer.payload.get("findings").dump(), "[]");
}

/// Where the name in front of a word cannot be told from it (`X=DIA1Z5`), the word is not read:
/// every command that would change it says so or refuses the block.
#[test]
fn an_okuma_position_lost_behind_a_name_is_named_by_every_command() {
    let half = [("percent", Json::Int(50))];
    for line in ["G1 X=VC1Y=5F300", "G1 X=DIA1Z=5F300"] {
        let answer = run("scale_feed", OKUMA, &half, &["G94", line], None);
        let said = answer.payload.get("findings").dump();
        assert!(said.contains("F300 is left as written"), "{line}: {said}");
        let program = ["G50 S2000", "T010101", line, "G0 X200"];
        let list = run("tool_list", OKUMA, &[], &program, None).payload.dump();
        assert!(list.contains("F300"), "{line}: {list}");
    }
    let z = [("dz", Json::Int(1))];
    for line in ["G1 X=DIA1Z5", "G1 X=DIA1Z=5F300", "G1 X=DIA1Z-5"] {
        let program = ["G90", "G0 X100. Z50.", line, "G1 X20. Z10."];
        let answer = run("translate", OKUMA, &z, &program, None);
        answer.refused(&["3 word-unknown"]);
        let mirrored = run("mirror", OKUMA, &[], &program, None);
        assert_eq!(mirrored.text(), program.join("\n"));
        assert!(mirrored.findings().contains(&"3 word-unknown".to_string()));
        // Address Arithmetic changes the other blocks and says which word it left.
        let moved = add(OKUMA, &["Z"], &program, None);
        moved.wrote(&["G90", "G0 X100. Z55.", line, "G1 X20. Z15."]);
        assert_eq!(moved.findings(), ["3 word-unread"], "{line}");
        // Extents does not know where Z stands behind the block.
        let range = run("extents", OKUMA, &[], &program, None).payload.dump();
        assert!(range.contains("expression"), "{line}: {range}");
    }
    let program = ["G90 G17", "G0 X0. Y0.", "G1 X=DIA1Y5.", "G1 X20. Y10."];
    for (command, params) in [
        ("translate", vec![("dy", Json::Int(1))]),
        ("rotate", vec![("angle", Json::Int(90))]),
        ("mirror", vec![]),
    ] {
        let answer = run(command, "okuma-osp-mill", &params, &program, None);
        assert_eq!(answer.text(), program.join("\n"), "{command}");
        let said = answer.findings();
        // The Y of the block, or its X, which is a variable.
        let words = ["3 word-unknown", "3 expression"];
        assert!(
            words.iter().any(|word| said.contains(&word.to_string())),
            "{command}: {said:?}"
        );
    }
    for (axis, line) in [("F", "G1 X=DIA1F0.2"), ("S", "G97 X=DIA1S500")] {
        let answer = add(OKUMA, &[axis], &["DIA1=50", line], None);
        answer.refused(&["2 word-unread"]);
    }
}

/// The value of a variable ends where its formula ends. No manual says that the control reads a word
/// behind it in the same block, so a word the command would change is named or refused.
#[test]
fn a_word_behind_the_assignment_to_a_variable_is_named() {
    let z = [("dz", Json::Int(1))];
    for (dialect, line) in [
        (OKUMA, "M8 V1=5 Z5."),
        (OKUMA, "M8V1=5 Z5."),
        (OKUMA, "N10 V1=5 Z5. X20 F0.3"),
        (OKUMA, "V1=V2+5 Z5."),
        (OKUMA, "V1=[V2 + 5] * 2 Z5."),
        (SINUMERIK, "R1=5 G1 Z5 F300"),
        (SINUMERIK, "R1=5 R2=6 Z5"),
        (SINUMERIK, "R[1]=5 Z5"),
        ("okuma-osp-mill", "M8 VC1=5 Z5."),
        (FANUC, "#1=5 G1 Z5."),
        (FANUC, "#1=[#2 + 5.] * 2 G1 Z5."),
        (FANUC, "#1=ABS[#2] Z5."),
        (HAAS, "#1=5 G1 Z5."),
        ("mazak", "#1=5 G1 Z5."),
        ("brother", "#1=5 G1 Z5."),
    ] {
        let program = ["G90", "G0 X100. Z50.", line, "G1 X20. Z10."];
        let answer = run("translate", dialect, &z, &program, None);
        answer.refused(&["3 word-unknown"]);
        let moved = add(dialect, &["Z"], &program, None);
        moved.wrote(&["G90", "G0 X100. Z55.", line, "G1 X20. Z15."]);
        assert_eq!(moved.findings(), ["3 word-unread"], "{line}");
    }
    let program = [
        "G90 G17",
        "G0 X0 Y0 Z10",
        "R1=5 CYCLE81(10,0,2,-5)",
        "G0 Z20",
    ];
    let mill = "sinumerik-mill";
    run("translate", mill, &z, &program, None).refused(&["3 word-unknown"]);
    let moved = add(mill, &["Z"], &program, None);
    assert_eq!(moved.findings(), ["3 cycle-behind-variable"]);
    assert_eq!(moved.text().split('\n').nth(2), Some(program[2]));
    // A shift that does not touch the word needs no message.
    let dx = [("dx", Json::Int(1))];
    let program = ["G90", "G0 X1. Z1.", "#1=5 G1 Z5.", "X2."];
    let answer = run("translate", FANUC, &dx, &program, None);
    answer.wrote(&["G90", "G0 X2. Z1.", "#1=5 G1 Z5.", "X3."]);
    let program = ["G90 G18", "G0 X100. Z50.", "M8 V1=5 Z5.", "G1 X20. Z10."];
    let mirrored = run("mirror", OKUMA, &[], &program, None);
    assert!(mirrored.findings().contains(&"3 word-unknown".to_string()));
    assert_eq!(mirrored.text(), program.join("\n"));
    let program = [
        "G90 G17",
        "G0 X10 Y20",
        "R1=5 G2 X20 Y30 CR=15",
        "G1 X50 Y60",
    ];
    let mirrored = run("mirror", SINUMERIK, &[], &program, None);
    mirrored.refused(&["3 word-unknown"]);
}

/// A formula with blanks stays the value of its variable, and so does everything in it.
#[test]
fn a_formula_with_blanks_is_no_word_behind_the_variable() {
    for (dialect, line) in [
        (OKUMA, "V1=V2 + 5"),
        (OKUMA, "V1=DIA1 MOD 3"),
        (SINUMERIK, "R1=R2 * 3"),
        (SINUMERIK, "R1=(R2 + 5) DIV 3"),
        (SINUMERIK, "R1=5 R2=6"),
        (HAAS, "#1=#2 MOD 5"),
        (HAAS, "#1=ABS[#2]"),
        (KLARTEXT, "Q1 = Q2 * SIN Q3"),
    ] {
        let axis = if dialect == KLARTEXT {
            "L Z+10 F100"
        } else {
            "G1 Z10."
        };
        let moved = add(dialect, &["Z"], &["G90", axis, line, axis], None);
        assert_eq!(
            moved.findings(),
            Vec::<String>::new(),
            "{line}: {}",
            moved.payload.dump()
        );
        assert_eq!(moved.text().split('\n').nth(2), Some(line));
    }
}

/// Blanks may stand in a formula (5d-72): `X=10 * 3` is no X10, so no command changes the first
/// number of it, and every command says so.
#[test]
fn a_formula_with_blanks_behind_an_address_is_one_value() {
    let half = [("percent", Json::Int(50))];
    for (dialect, start) in [
        (SINUMERIK, "G94"),
        ("okuma-osp-mill", "G94"),
        (OKUMA, "G95"),
    ] {
        for (command, program) in [
            ("scale_feed", [start, "G1 F=300 + 50"]),
            ("scale_speed", ["G97", "S=1000 * 2"]),
        ] {
            let answer = run(command, dialect, &half, &program, None);
            assert_eq!(answer.text(), program.join("\n"), "{dialect}");
            let said = answer.payload.get("findings").dump();
            assert!(said.contains("is not a plain number"), "{dialect}: {said}");
        }
        let moved = add(dialect, &["F"], &[start, "G1 F=300 + 50"], None);
        moved.refused(&["2 expression"]);
    }
    let shift = |axis: &'static str| ("translate", vec![(axis, Json::Int(1))]);
    let turn = ("rotate", vec![("angle", Json::Int(90))]);
    for formula in [
        "10 * 3",
        "10 DIV 3",
        "10 + R1",
        "10 -5",
        "10* 3",
        "10 B_AND 3",
        "(10 + 5) * 2",
    ] {
        let line = format!("X={formula} Y={formula} Z={formula}");
        let program = ["G90 G17", "G0 X0 Y0 Z10", &line, "X5 Y5 Z5"];
        for (command, params) in [shift("dx"), shift("dz"), turn.clone(), ("mirror", vec![])] {
            let answer = run(command, SINUMERIK, &params, &program, None);
            answer.refused(&["3 expression"]);
        }
        let moved = add(SINUMERIK, &["Z"], &program, None);
        moved.wrote(&["G90 G17", "G0 X0 Y0 Z15", &line, "X5 Y5 Z10"]);
        assert_eq!(moved.findings(), ["3 expression"], "{line}");
        let range = run("extents", SINUMERIK, &[], &program, None)
            .payload
            .dump();
        assert!(range.contains("expression"), "{line}: {range}");
        // A shift that leaves the formulas leaves their block.
        let line = format!("X={formula} Y5");
        let program = ["G90 G17", "G0 X0 Y0 Z10", &line, "X5 Y5 Z5"];
        let answer = run(
            "translate",
            SINUMERIK,
            &[("dy", Json::Int(1))],
            &program,
            None,
        );
        let moved = format!("X={formula} Y6");
        answer.wrote(&["G90 G17", "G0 X0 Y1 Z10", &moved, "X5 Y6 Z5"]);
    }
    let line = "X = 12.3 + VC1 Z = 10 * 3";
    let program = ["G90", "G0 X100. Z50.", line, "G1 X20. Z10."];
    let z = [("dz", Json::Int(1))];
    run("translate", OKUMA, &z, &program, None).refused(&["3 expression"]);
    let moved = add(OKUMA, &["Z"], &program, None);
    moved.wrote(&["G90", "G0 X100. Z55.", line, "G1 X20. Z15."]);
    assert_eq!(moved.findings(), ["3 expression"]);
}

/// `POS[Z]=40` moves Z alone (5d-73). No command changes such a word, so the ones that would have to
/// change it say so, and nobody takes Z for standing where it stood before.
#[test]
fn a_positioning_axis_is_named() {
    let shift = |axis: &'static str| ("translate", vec![(axis, Json::Int(1))]);
    let turn = ("rotate", vec![("angle", Json::Int(90))]);
    for (axis, word) in [
        ("Z", "POS[Z]=40"),
        ("Z", "POSA[Z]=IC(5) FA[Z]=200"),
        ("Z", "POSP[Z]=(40,2,1)"),
        ("Z", "G0 X=R1POS[Z]=40"),
        ("Z", "G0 X=10POS[Z]=40"),
        ("Z", "G0 X=LAENGEPOS[Z]=40"),
        ("X", "POS[X]=100FA[X]=200"),
        ("X", "POS[X]=100"),
    ] {
        let program = ["G90 G17", "G0 X0 Y0 Z10", word, "G0 X5 Y5 Z5"];
        let commands = match axis {
            "Z" => vec![shift("dz")],
            _ => vec![shift("dx"), turn.clone(), ("mirror", vec![])],
        };
        for (command, params) in commands {
            let answer = run(command, SINUMERIK, &params, &program, None);
            answer.refused(&["3 word-unknown"]);
        }
        let moved = add(SINUMERIK, &[axis], &program, None);
        let (up, last) = match axis {
            "Z" => ("G0 X0 Y0 Z15", "G0 X5 Y5 Z10"),
            _ => ("G0 X5 Y0 Z10", "G0 X10 Y5 Z5"),
        };
        moved.wrote(&["G90 G17", up, word, last]);
        assert_eq!(moved.findings(), ["3 word-unread"], "{word}");
        let program = ["G90 G17", "G0 X0 Y0 Z10", word, "G91 X1 Y1 Z1"];
        let range = run("extents", SINUMERIK, &[], &program, None)
            .payload
            .dump();
        assert!(range.contains("incremental-start"), "{word}: {range}");
    }
    let program = ["G90 G17", "G0 X0 Y0 Z10", "POS[Z]=40", "G0 X5 Y5 Z5"];
    let range = run("extents", SINUMERIK, &[], &program, None)
        .payload
        .dump();
    assert!(range.contains("POS[Z]=40 (line 3)"), "{range}");
    // Nothing to say where the axis is not asked for, or where the word is a value of the machine.
    let program = ["G90 G17", "G0 X0 Y0 Z10", "POS[Z]=40", "G0 X5 Y5 Z5"];
    let answer = run(
        "translate",
        SINUMERIK,
        &[("dy", Json::Int(1))],
        &program,
        None,
    );
    answer.wrote(&["G90 G17", "G0 X0 Y1 Z10", "POS[Z]=40", "G0 X5 Y6 Z5"]);
    assert_eq!(answer.findings(), Vec::<String>::new());
    let answer = add(SINUMERIK, &["Y"], &program, None);
    assert_eq!(answer.findings(), Vec::<String>::new());
    // The feed of the axis is one of its own.
    let half = [("percent", Json::Int(50))];
    let feed = ["G94 F300", "POS[X]=100FA[X]=200"];
    let answer = run("scale_feed", SINUMERIK, &half, &feed, None);
    answer.wrote(&["G94 F150", feed[1]]);
    let said = answer.payload.get("findings").dump();
    assert!(
        said.contains("FA[X]=200 is a feed under an address"),
        "{said}"
    );
}

/// Behind a `/` in a value stands no address (5d-73): `X=10/Z5` holds a Z that is not read.
#[test]
fn a_word_behind_a_slash_in_a_value_is_named() {
    let z = [("dz", Json::Int(1))];
    for (dialect, line) in [
        (SINUMERIK, "G1X10Y=R1/Z5"),
        (SINUMERIK, "G1 X=10/Z5"),
        (OKUMA, "G1 X=V1/Z5"),
        (OKUMA, "G1 X=10/Z5 F0.3"),
        // The same behind a bracket in a formula gEdit cannot cut.
        (SINUMERIK, "G1 X=10MODSIN(R1 + 5)Z5"),
    ] {
        let program = ["G90", "G0 X100. Z50.", line, "G1 X20. Z10."];
        let answer = run("translate", dialect, &z, &program, None);
        answer.refused(&["3 word-unknown"]);
        let moved = add(dialect, &["Z"], &program, None);
        moved.wrote(&["G90", "G0 X100. Z55.", line, "G1 X20. Z15."]);
        assert_eq!(moved.findings(), ["3 word-unread"], "{line}");
        let range = run("extents", dialect, &[], &program, None).payload.dump();
        assert!(range.matches("\"unresolved\":1").count() >= 1, "{range}");
    }
    let half = [("percent", Json::Int(50))];
    let answer = run(
        "scale_feed",
        SINUMERIK,
        &half,
        &["G94", "G1 X=R1/F300"],
        None,
    );
    let said = answer.payload.get("findings").dump();
    assert!(said.contains("F300 is left as written"), "{said}");
    // A division stays one.
    let program = ["G90", "G0 X10 Z50", "G1 X=R1/R2", "G1 X20 Z10"];
    let answer = run("translate", SINUMERIK, &z, &program, None);
    answer.wrote(&["G90", "G0 X10 Z51", "G1 X=R1/R2", "G1 X20 Z11"]);
}

/// The height above a selection says something only while every word of the blocks between is read: a
/// word that runs on from a name (`F=DIA1T2`), and a word behind a variable the block sets, of which
/// no manual says that the control reads it, can bring another tool or another height.
#[test]
fn a_word_left_unread_leaves_no_height_to_rotate_and_mirror() {
    let quarter = vec![("angle", Json::Int(90))];
    let between = |machine: &str, block: &str| {
        let program = [
            "G90 G17",
            "G0 X30. Y10. Z50.",
            block,
            "G1 Z60. F100.",
            "G1 X50. Y5.",
        ];
        [("rotate", quarter.clone()), ("mirror", vec![])].map(|(command, params)| {
            let answer = run(command, machine, &params, &program, Some((4, 5)));
            (command, answer)
        })
    };
    // The move from Z50 to Z60 goes up: nothing is in the way.
    for (machine, block) in [
        (SINUMERIK, "R1=5"),
        (SINUMERIK, "G1 F=R1Z40"),
        ("okuma-osp-mill", "VC1=5"),
        ("fanuc-gcode", "#1=5"),
        ("fanuc-gcode", "#1=#2+5"),
        ("fanuc-gcode", "#1=#2/#3"),
        ("fanuc-gcode", "#1=5/2"),
        (SINUMERIK, "R1=R2/2"),
        ("okuma-osp-mill", "VC1=VC2/[VC3+1]"),
        ("fanuc-gcode", "#1=5 G1 F200."),
    ] {
        for (command, answer) in between(machine, block) {
            let said = answer.findings();
            let start = said
                .iter()
                .any(|finding| finding.ends_with("selection-start"));
            assert!(!start, "{machine} {block} {command}: {said:?}");
            assert_ne!(answer.text(), answer.before, "{machine} {block} {command}");
        }
    }
    for (machine, block) in [
        (SINUMERIK, "R1=5 G1Z70"),
        (SINUMERIK, "R1=5 Z40"),
        (SINUMERIK, "G1F100Z=70"),
        (SINUMERIK, "G1 F=R1Z70"),
        (SINUMERIK, "G1 F=R1T2"),
        ("okuma-osp-mill", "M8VC1=5 Z70."),
        ("okuma-osp-mill", "G1 F=VC1Z70."),
        ("okuma-osp-mill", "G1 F=DIA1Z70."),
        ("okuma-osp-mill", "G1 F=DIA1T2"),
        ("okuma-osp-mill", "G1 F=DIA1D2"),
        ("okuma-osp-mill", "G1 F=DIA1H2"),
        ("fanuc-gcode", "#1=5 G1 Z70."),
        ("fanuc-gcode", "#1=5 Z40."),
        ("fanuc-gcode", "#1=5 T2"),
        ("fanuc-gcode", "#1=5 /Z40."),
        ("fanuc-gcode", "#1=5 /2 Z40."),
        ("fanuc-gcode", "#1=#2/Z40."),
        (SINUMERIK, "R1=5 /Z40"),
        // 5d-73
        (SINUMERIK, "G1 F=R1/Z70"),
        ("okuma-osp-mill", "G1 F=VC1/Z70."),
        ("okuma-osp-mill", "VC1=5 /Z40."),
    ] {
        for (command, answer) in between(machine, block) {
            let said = answer.findings();
            assert_eq!(said, ["4 selection-start"], "{machine} {block} {command}");
        }
    }
}

/// A `G91` that runs on from a name changes what the blocks behind it mean. gEdit does not read it,
/// so it is a code gEdit does not know.
#[test]
fn a_code_lost_behind_a_name_is_an_unknown_code() {
    let program = ["G90 G17", "G0 X0. Y0.", "G1 F=DIA1G91", "G1 X20. Y10."];
    for (command, params) in [
        ("translate", vec![("dy", Json::Int(1))]),
        ("rotate", vec![("angle", Json::Int(90))]),
        ("mirror", vec![]),
    ] {
        let answer = run(command, "okuma-osp-mill", &params, &program, None);
        answer.refused(&["3 unknown-code"]);
    }
}

/// The words a run says behind the finding of `line`.
fn said_on(answer: &Answer, line: i64) -> Vec<String> {
    let findings = answer.payload.get("findings");
    let on_line = findings
        .items()
        .iter()
        .filter(|f| *f.get("line") == Json::Int(line));
    on_line
        .filter_map(|finding| finding.get("message").as_str().map(str::to_string))
        .collect()
}

/// 5d-75: gEdit does not know whether the control reads a word behind a variable, so it writes no
/// word into such a block either.
#[test]
fn translate_adds_no_word_to_a_block_behind_a_variable() {
    let by = [("dx", Json::Int(1)), ("dy", Json::Int(2))];
    let dy = [("dy", Json::Int(2))];
    for (dialect, line, shift) in [
        (FANUC, "#1=5 Z5.", &by[..]),
        (FANUC, "#1=5 /Z5.", &by),
        (FANUC, "#1=5 G1 X20.", &dy),
        ("okuma-osp-mill", "VC1=5 Z5.", &by),
        (SINUMERIK, "R1=5 G1 X20", &dy),
    ] {
        let program = [
            "G90 G17 G21",
            "G0 X30. Y10.",
            "Z50.",
            line,
            "G1 X12. Y40.",
            "M30",
        ];
        let answer = run("translate", dialect, shift, &program, Some((4, 5)));
        assert_eq!(answer.text(), [line, "G1 X12. Y40."].join("\n"), "{line}");
        assert_eq!(answer.findings(), ["4 word-unknown"], "{line}");
    }
    // A word that is added behind a name stands apart from it.
    let program = ["G90 G17", "G0 X30. Y10.", "G1X=DIA1", "X12. Y40."];
    let answer = run("translate", "okuma-osp-mill", &dy, &program, Some((3, 4)));
    answer.wrote(&["G1X=DIA1 Y12.", "X12. Y42."]);
}

/// The refusal says what is wrong with the block and what to do, as Address Arithmetic does, and it
/// is said before what the lines above leave open.
#[test]
fn a_refused_word_behind_a_variable_says_why() {
    let up = [("dx", Json::Int(1)), ("dy", Json::Int(1))];
    let turn = [("angle", Json::Int(90))];
    let why = "stands behind a variable that this block sets";
    let commands = [("translate", &up[..]), ("mirror", &[]), ("rotate", &turn)];
    for (command, params) in commands {
        for (dialect, above, line, word) in [
            (FANUC, "G0 X0. Y0.", "#1=5 X25.", "X25."),
            (FANUC, "G65 P100 A1.", "#1=5 X25.", "X25."),
            (SINUMERIK, "G0 X0 Y0", "R1=5 G1 X25", "X25"),
            (
                SINUMERIK,
                "G0 X0 Y0",
                "R1=5 POCKET3(50,0,2,-10,60,40,5,60,40,0,3)",
                "POCKET3",
            ),
        ] {
            let program = ["G90 G17 G94", "S3000 M3", above, line, "G0 X10. Y10."];
            let answer = run(command, dialect, params, &program, None);
            assert_eq!(answer.text(), answer.before, "{command} {line}");
            let said = said_on(&answer, 4);
            assert_eq!(said.len(), 1, "{command} {line}: {said:?}");
            let start = format!(": {word} {why}");
            assert!(said[0].contains(&start), "{command} {line}: {said:?}");
            let advice = "Put it into a block of its own.";
            assert!(said[0].ends_with(advice), "{command} {line}: {said:?}");
        }
    }
}

/// Behind such a block the axes in it stand where gEdit cannot tell, and the refusal of the next
/// move names the line.
#[test]
fn a_block_behind_a_variable_leaves_its_axes_open() {
    let word = |key: &'static str, value: &str| (key, Json::from(value));
    let turn = [word("cx", "0"), word("cy", "0"), word("angle", "90")];
    let slanted = [
        word("about", "line"),
        word("px", "0"),
        word("py", "0"),
        word("z0", "0"),
        word("angle", "45"),
    ];
    for (dialect, cut) in [
        (FANUC, "#1=5 X10. Y5."),
        (FANUC, "#1=5 /X10. Y5."),
        (SINUMERIK, "R1=5 G1 X10 Y5"),
        ("okuma-osp-mill", "VC1=5 X10. Y5."),
        ("okuma-osp-mill", "X=DIA1Y5."),
    ] {
        let program = [
            "G90 G17 G94",
            "S3000 M3",
            "G0 X30. Y10.",
            cut,
            "G1 X50. F100.",
        ];
        for (command, params) in [("rotate", &turn[..]), ("mirror", &slanted[..])] {
            let answer = run(command, dialect, params, &program, Some((5, 5)));
            assert_eq!(answer.findings(), ["5 position-unknown"], "{command} {cut}");
            assert_eq!(answer.text(), answer.before, "{command} {cut}");
            let said = said_on(&answer, 5);
            let mover = format!("line 4 ({cut}) moves the tool in Y, and gEdit");
            assert!(said[0].contains(&mover), "{command} {cut}: {said:?}");
        }
    }
    // The axis the block does not name stands where it was.
    let program = [
        "G90 G17",
        "S3000 M3",
        "G0 X30. Y10.",
        "#1=5 X10.",
        "G1 X50. F100.",
    ];
    let answer = run("rotate", FANUC, &turn, &program, Some((5, 5)));
    answer.wrote(&["G1 X-10. Y50. F100."]);
}

/// The `=` says that a word begins in the letters in front of it, and not where: the note names the
/// text as it stands in the line.
#[test]
fn a_word_in_the_letters_of_a_name_is_named_as_written() {
    let half = [("percent", Json::Int(50))];
    let program = ["G94", "G1 X10 F=LAENGEANG=45"];
    let answer = run("scale_feed", SINUMERIK, &half, &program, None);
    let said = said_on(&answer, 2).join(" ");
    assert!(!said.contains(" G=45"), "{said}");
    assert!(said.contains("LAENGEANG=45"), "{said}");
}

/// 5d-70: the words that touch a call are words of the block, as with blanks between them.
#[test]
fn packed_words_in_front_of_a_call_are_read() {
    let half = [("percent", Json::Int(50))];
    let call = "CYCLE81(10,0,2,-5)";
    let line = |feed: u32, speed: u32| format!("G1X10F{feed}S{speed}{call}");
    let program = ["G94 G97", "S1000 M3", &line(200, 500)];
    let answer = run("scale_feed", SINUMERIK, &half, &program, None);
    answer.wrote(&["G94 G97", "S1000 M3", &line(100, 500)]);
    let answer = run("scale_speed", SINUMERIK, &half, &program, None);
    answer.wrote(&["G94 G97", "S500 M3", &line(200, 250)]);
    let answer = add(SINUMERIK, &["F"], &program, None);
    answer.wrote(&["G94 G97", "S1000 M3", &line(205, 500)]);
}
