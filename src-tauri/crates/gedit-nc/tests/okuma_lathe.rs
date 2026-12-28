//! Short programs of the Okuma OSP lathe, each a case where a built-in command must leave a
//! number alone. Facts: `docs/planning/syntax/syntax-okuma.md`; the manual page stands with
//! each case.
//!
//! The context is the resolved profile, code database and machine of the dialect, as the app
//! hands them over.

use std::path::{Path, PathBuf};

use gedit_nc::commands;
use gedit_nc::json::{Json, Obj};
use gedit_nc::lex;
use gedit_nc::modal::ModalInterpreter;

const OKUMA_LATHE: &str = "okuma-osp";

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
    let effective =
        load(&resolved.join(format!("effective/{}/preset-okuma-1mm.json", OKUMA_LATHE)));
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
                ("profile", Json::from(OKUMA_LATHE)),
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
// G178, G179: LD and LK are lengths of the cycle, written without `=` (5h-02)
// ---------------------------------------------------------------------------

/// LG33-019-R22 p. 237-238.
const DEEP_TAPPING: [&str; 7] = [
    "G0 X60 Z5",
    "G94 SB=500 M13",
    "G178 X50 Z-20 K3 F500 L10 LD5 LK1",
    "G179X50Z-20K3F500L10LD5LK1",
    "G180",
    "L10",
    "M2",
];

#[test]
fn the_deep_hole_words_of_the_tapping_cycles_are_words_of_their_own() {
    // L is not the L of LD, and D and K are not in them.
    for axis in ["D", "K"] {
        let answer = add(1, &[axis], &DEEP_TAPPING, None);
        assert!(!answer.text().contains("LD6"), "{}", answer.text());
        assert!(!answer.text().contains("LK2"), "{}", answer.text());
    }
    // They are lengths, not positions: no command that moves positions changes them.
    let answer = translate((0, 0, 1), &DEEP_TAPPING, None);
    assert!(answer.text().contains("L10 LD5 LK1"), "{}", answer.text());
    assert!(answer.text().contains("L10LD5LK1"), "{}", answer.text());
    let answer = run(
        "scale_feed",
        &[("percent", Json::Int(50))],
        &DEEP_TAPPING,
        None,
    );
    assert_eq!(answer.text(), answer.before);
    // Asked for by name, both words are found, packed or not. The cycles are not reviewed, so
    // the command says so and writes nothing; before, it did not see the words at all.
    for axis in ["LD", "LK"] {
        let answer = add(1, &[axis], &DEEP_TAPPING, None);
        answer.wrote(&DEEP_TAPPING);
        assert_eq!(
            answer.findings(),
            ["3 cycle-not-reviewed", "4 cycle-not-reviewed"],
            "{axis}"
        );
    }
}

// ---------------------------------------------------------------------------
// DEF WORK to END: the blank for the graphic (5h-07)
// ---------------------------------------------------------------------------

/// The form of the lines: LG32-110-R5 p. 92-106. `D10` and `S5` in the brackets are variables of
/// the drawing (LG37-005-R4 p. 258), not a depth and a speed.
const BLANK: [&str; 8] = [
    "DEF WORK [M]",
    "PS LC,[0,0],[84,62],4",
    "PS LC,[0,0],[84,62]",
    "PAINTS LC,[-15,0],[D10,24],0",
    "PT LF,LC,[0,0],[90,S5],[35,0]",
    "PP LC,[0,0],[V1*2,62],1,4",
    "END",
    "DRAW",
];

/// The commands that read or change positions, feeds and speeds.
fn all_answers(program: &[&str]) -> Vec<(&'static str, Answer)> {
    let half = [("percent", Json::Int(50))];
    vec![
        ("translate", translate((10, 0, 10), program, None)),
        (
            "mirror",
            run("mirror", &[("about", Json::from("z"))], program, None),
        ),
        (
            "address_arithmetic",
            add(5, &["X", "Z", "D", "L", "C", "S", "F"], program, None),
        ),
        ("scale_feed", run("scale_feed", &half, program, None)),
        ("scale_speed", run("scale_speed", &half, program, None)),
        ("extents", run("extents", &[], program, None)),
        ("time_estimate", run("time_estimate", &[], program, None)),
        ("program_checks", run("program_checks", &[], program, None)),
        ("tool_list", run("tool_list", &[], program, None)),
    ]
}

/// The blank moves nothing: every command answers as if the lines were empty, and leaves them as
/// written. A mark that makes the words of a drawing line data (`wordsAreData`) breaks this:
/// the position is forgotten there, so the move under G91 is refused and not measured.
#[test]
fn a_blank_changes_no_answer() {
    let start = ["G90 G95", "T0101", "G97 S800 M3", "G0 X60 Z5"];
    let cuts = [
        "G91 G1 X-5 Z-10 F0.2",
        "G90 G2 X61 Z-8 L3",
        "G0 X70 Z5",
        "M2",
    ];
    // Not comments: the tool list would take one for the description of the tool.
    let empty = [""; BLANK.len()];
    for (place, parts) in [
        ("top", [&BLANK[..], &start[..], &cuts[..]]),
        ("middle", [&start[..], &BLANK[..], &cuts[..]]),
    ] {
        let program = parts.concat();
        let from = program.iter().position(|line| *line == BLANK[0]).unwrap();
        let mut plain = program.clone();
        plain[from..from + BLANK.len()].copy_from_slice(&empty);
        for ((name, with), (_, without)) in all_answers(&program).iter().zip(all_answers(&plain)) {
            for key in ["message", "findings", "rows"] {
                assert_eq!(
                    with.payload.get(key).dump(),
                    without.payload.get(key).dump(),
                    "{name}, blank at the {place}: {key}"
                );
            }
            // The text of a command that lists is its report, not the program.
            if ["extents", "time_estimate", "program_checks", "tool_list"].contains(name) {
                assert_eq!(
                    with.payload.get("text").dump(),
                    without.payload.get("text").dump(),
                    "{name}, blank at the {place}: text"
                );
                continue;
            }
            let mut expected: Vec<&str> = without.text().split('\n').collect();
            expected[from..from + BLANK.len()].copy_from_slice(&BLANK);
            with.wrote(&expected);
        }
    }
}

/// A move beside a drawing word is no form of the manual. Its words move with the rest of the
/// program, and the numbers in the brackets and the fill pattern stay.
#[test]
fn a_move_beside_a_drawing_word_keeps_the_numbers_of_the_drawing() {
    let program = [
        "G90 G95",
        "G0 X60 Z5",
        "G1 X50 Z-3 F0.2 PS LC,[0,0],[84,62],4",
        "G0 X70",
        "M2",
    ];
    translate((10, 0, 10), &program, None).wrote(&[
        "G90 G95",
        "G0 X70 Z15",
        "G1 X60 Z7 F0.2 PS LC,[0,0],[84,62],4",
        "G0 X80",
        "M2",
    ]);
}

// ---------------------------------------------------------------------------
// The cycles that start the driven tool themselves (`ownSpindle`, roadmap 5c-72)
// ---------------------------------------------------------------------------

/// The lines Check Program names for a cut with a spindle that stands.
fn standing(program: &[&str]) -> Vec<i64> {
    let answer = run("program_checks", &[], program, None);
    let rows = answer.payload.get("rows").items();
    rows.iter()
        .filter(|row| row.get("checkId").as_str() == Some("spindleOff"))
        .filter_map(|row| row.get("line").as_int())
        .collect()
}

/// The lines behind which the driven tool has to turn.
const TOOL_START: [&str; 4] = ["G97 S500 M3", "G1 X60 Z5 F0.2", "M5", "G94 SB=400"];

/// The control turns the driven tool itself in its drilling, tapping, thread and slot cycles, so
/// `M5` without `M13` in front of one is right (OSP-P300 lathe, LG33-019-R22).
#[test]
fn a_cycle_of_the_driven_tool_needs_no_m13_p219_to_237_and_p247() {
    for cycle in [
        "G178", "G179", "G181", "G182", "G183", "G184", "G185", "G186", "G187", "G188", "G189",
        "G190", "G298",
    ] {
        let hole = format!("{cycle} X40 Z-20 C0 K3 F500");
        // Also at a second position, and once more behind `M12`.
        let body = [&hole, "C90", "G180", "M12", &hole, "G180"];
        let rows = standing(&[&TOOL_START[..], &body].concat());
        assert_eq!(rows, Vec::<i64>::new(), "{cycle}");
    }
    // A cut in front of the cycle, and a cycle of the turning spindle, need a spindle as before.
    let tap = "G184 X40 Z-20 C0 K3 F500";
    let before = [&TOOL_START[..], &["G1 X30 F100", tap, "G180"]].concat();
    assert_eq!(standing(&before), [5]);
    let turning = [&TOOL_START[..], &["G77 X0 Z-20 K3 F1.5"]].concat();
    assert_eq!(standing(&turning), [5]);
}

/// Behind `G180` the control is in the state of `M13`: a milling cut needs no new `M13`.
#[test]
fn behind_a_drilling_or_slot_cycle_the_driven_tool_turns_until_m12_p233() {
    for cycle in ["G181", "G182", "G183", "G185", "G188", "G189", "G190"] {
        let hole = format!("{cycle} X40 Z-20 C0 K3 F500");
        let cut = |stop: &[&str]| {
            let body = [&[hole.as_str(), "G180"], stop, &["G1 X30 F100"]].concat();
            standing(&[&TOOL_START[..], &body].concat())
        };
        assert_eq!(cut(&[]), Vec::<i64>::new(), "{cycle}");
        // `M5` stops the turning spindle, not the tool.
        assert_eq!(cut(&["M5"]), Vec::<i64>::new(), "{cycle}");
        assert_eq!(cut(&["M12"]), [8], "{cycle}");
    }
}

/// The synchronized taps stop the tool at their end (p. 236), and p. 233 names the state of `M13`
/// behind `G180` for them too. A parameter makes `G184` and `G298` synchronized (p. 247). So
/// nothing is said of a cut there, until `M12` stops the tool for certain.
#[test]
fn behind_a_driven_tap_it_is_not_known_whether_the_tool_turns_p233_p236_p247() {
    for cycle in ["G178", "G179", "G184", "G298"] {
        let hole = format!("{cycle} X40 Z-20 C0 K3 F500");
        let cut = |stop: &[&str]| {
            let body = [&[hole.as_str(), "G180"], stop, &["G1 X30 F100"]].concat();
            standing(&[&TOOL_START[..], &body].concat())
        };
        assert_eq!(cut(&[]), Vec::<i64>::new(), "{cycle}");
        assert_eq!(cut(&["M5"]), Vec::<i64>::new(), "{cycle}");
        assert_eq!(cut(&["M12"]), [8], "{cycle}");
    }
}

// ---------------------------------------------------------------------------
// The codes the lathe learned with roadmap 5h-06
// ---------------------------------------------------------------------------

/// `code` between two moves, and `end` behind the second one.
fn between<'a>(code: &'a str, end: &'a str) -> Vec<&'a str> {
    vec![
        "G90 G95 G97 S500 M3",
        "G0 X60 Z5",
        code,
        "G1 X50 Z-5 F0.2",
        end,
        "G0 X70 Z8",
        "M2",
    ]
}

/// A code that moves or turns the coordinate system: the positions up to its end are refused, and
/// the end opens nothing (LG32-164-R30 p. 311-316, 418-424; LG32-163-R10 p. 123-124, 208-213;
/// LG33-019-R22 p. 521-524). Before, Address Arithmetic changed the move between the two with one
/// line for the unknown code, changed the words of `COPY` without a word, and took the X behind
/// `G171` for a diameter.
#[test]
fn positions_under_a_moved_coordinate_system_are_refused() {
    for (open, close) in [
        ("G11 X10 Z20 A30", "G10"),
        ("COPY Z-10 Q3", "COPYE Z-10"),
        ("G127 B30", "G126"),
        ("G171 ATP=1", "G136"),
        ("G171 AHP=1", "G136"),
        // 5h-29: only a written 4 as the one word of the macro ends the Y mode.
        ("G171 AHP=V1", "G136"),
        ("G171 AHP=4+1", "G136"),
        ("G171 ATP=1 AHP=4", "G136"),
        ("G171", "G136"),
        ("G151", "G150"),
    ] {
        let program = between(open, close);
        let answer = translate((0, 0, 1), &program, None);
        answer.wrote(&program);
        assert_eq!(answer.findings(), ["3 frame", "4 frame"], "{open}");
        let answer = add(1, &["X", "Z", "C"], &program, None);
        let mut after = program.clone();
        after[1] = "G0 X61 Z6";
        after[5] = "G0 X71 Z9";
        answer.wrote(&after);
        let extents = run("extents", &[], &program, None);
        assert!(
            extents.findings().contains(&"4 frame".to_string()),
            "{open}"
        );
    }
}

/// 5h-29: after `G171 AHP=4` the Y mode is off, also when it was on before (LG32-163-R10 p. 123).
/// Before, the positions behind it were refused up to the next `G136`.
#[test]
fn the_return_position_of_the_turret_ends_the_y_mode() {
    for before in ["M1", "G138", "G171 ATP=1"] {
        let program = [
            "G90 G95 G97 S500 M3",
            "G0 X60 Z5",
            before,
            "G171 AHP=4",
            "G0 X50 Z8",
            "G1 Z-5 F0.2",
            "M2",
        ];
        translate((10, 0, 1), &program, Some((5, 7))).wrote(&["G0 X60 Z9", "G1 Z-4 F0.2", "M2"]);
        let extents = run("extents", &[], &program, None);
        assert!(
            !extents.findings().contains(&"5 frame".to_string()),
            "{before}: {:?}",
            extents.findings()
        );
        // Every reader of the block's codes sees the `G136` that the word stands for.
        let answer = extents.payload.dump();
        assert!(answer.contains("G136 (line 4)"), "{before}: {answer}");
    }
}

/// 5h-30: `G151` stands for `M110`, `G138`, `G149` and `M625` (LG32-163-R10 p. 376). Only `G150`, or
/// the ends of both its modes, make the positions plain again.
#[test]
fn the_macro_to_milling_opens_both_modes_and_its_partner_ends_them() {
    let program = |ends: [&'static str; 2]| {
        [
            "G90 G95 G97 S500 M3",
            "G151",
            "G1 X50 Z-5 F0.2",
            ends[0],
            ends[1],
            "G0 X70 Z8",
            "G1 Z-3 F0.2",
        ]
    };
    for ends in [["G150", "M1"], ["G136", "G148"], ["G148", "G136"]] {
        translate((10, 0, 1), &program(ends), Some((6, 7))).wrote(&["G0 X80 Z9", "G1 Z-2 F0.2"]);
    }
    for ends in [
        ["G148", "M1"],
        ["G136", "M1"],
        ["M109", "M1"],
        ["G171 AHP=4", "M1"],
    ] {
        let program = program(ends);
        let answer = translate((10, 0, 1), &program, Some((6, 7)));
        answer.wrote(&program[5..]);
        assert_eq!(answer.findings(), ["6 frame", "7 frame"], "{ends:?}");
    }
}

/// The open frames behind each line, as `src/lib/core/nc/modal.test.ts` reads them from the same
/// list: a code stands there once, with the line that opened it last.
#[test]
fn a_code_stands_once_among_the_open_frames() {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../tests/fixtures");
    let shared = load(&fixtures.join("open-frames/cases.json"));
    assert!(shared.get("cases").items().len() >= 6);
    for case in shared.get("cases").items() {
        let profile = case.get("profile").as_str().expect("a profile");
        let effective = load(&fixtures.join(format!("resolved/effective/{profile}/defaults.json")));
        let codes = effective.get("codes").as_str().expect("codes");
        let codes = load(&fixtures.join(format!("resolved/codes/{codes}.json")));
        let cp = lex::compile_profile(effective.get("profile")).expect("the profile compiles");
        let mut interp = ModalInterpreter::new(Some(&cp), codes.get("codes").items());
        for (at, row) in case.get("lines").items().iter().enumerate() {
            let line = row.items()[0].as_str().expect("a line");
            let (tokens, _) = lex::tokenize_line(line, &cp, None);
            interp.update(
                &tokens,
                at as i64 + 1,
                &lex::mask_comments_in(line, &cp, false),
                None,
            );
            let frames = interp.open_frames();
            let open = frames.iter().map(|frame| {
                Json::Arr(vec![Json::from(frame.code.as_str()), Json::Int(frame.line)])
            });
            assert_eq!(
                Json::Arr(open.collect()).dump(),
                row.items()[1].dump(),
                "{}: {line}",
                case.get("name").dump()
            );
        }
    }
}

/// The mirrored X the manual only names (LG33-019-R22 p. 521): nothing says what else the block of
/// its end code may hold, so the end stays unknown and the positions are refused to the end.
#[test]
fn a_mode_the_manual_only_names_has_no_end() {
    let program = between("G105", "G104");
    let answer = translate((0, 0, 1), &program, None);
    answer.wrote(&program);
    for line in ["3 ", "4 ", "5 ", "6 "] {
        assert!(
            answer.findings().iter().any(|row| row.starts_with(line)),
            "line {line}: {:?}",
            answer.findings()
        );
    }
    // The end code alone is still named as unknown.
    assert_eq!(
        translate((0, 0, 1), &["G90 G0 X60 Z5", "G104"], None).findings(),
        ["2 unknown-code"]
    );
}

/// The B-axis mode and the tool offset turned with the B axis end with their own codes
/// (LG32-163-R10 p. 376-381), so the positions behind the ends are plain again. Before, the ends
/// were unknown codes, and everything from there to the end of the program was refused.
#[test]
fn the_modes_of_the_b_axis_end_with_their_own_codes() {
    let program = [
        "G90 G95 G97 S500 M3",
        "G0 X60 Z8",
        "G149",
        "G158 TD=020002",
        "G0 X50 Z5",
        "G160",
        "G148",
        "G0 X60 Z5",
        "G1 X50 Z-5 F0.2",
        "G0 X70 Z8",
    ];
    let answer = translate((0, 0, 1), &program, None);
    answer.wrote(&program);
    assert_eq!(answer.findings(), ["3 frame", "4 frame", "5 frame"]);
    // Address Arithmetic changes the positions behind the two ends, and none between them.
    let mut after = program;
    after[1] = "G0 X61 Z9";
    after[7] = "G0 X61 Z6";
    after[8] = "G1 X51 Z-4 F0.2";
    after[9] = "G0 X71 Z9";
    add(1, &["X", "Z"], &program, None).wrote(&after);
    // Behind them a selection moves; only one of the two ends is not enough.
    translate((0, 0, 1), &program, Some((8, 10))).wrote(&[
        "G0 X60 Z6",
        "G1 X50 Z-4 F0.2",
        "G0 X70 Z9",
    ]);
    let mut open = program;
    open[6] = "M1";
    translate((0, 0, 1), &open, Some((8, 10))).wrote(&open[7..]);
}

/// The manual shows `G148` and `G160` without another word, so with one the mode is not taken as
/// ended. `G10` and `G126` end their system in any case, and `G254` names all axes, on the workpiece
/// that turns with the C axis (LG32-164-R8 p. 491-494): a block of these with a position is refused,
/// and what follows is plain.
#[test]
fn a_position_beside_the_end_of_a_mode_is_refused() {
    for (open, close) in [("G158", "G160 X50 Z-20"), ("G149", "G148 X50 Z-20")] {
        let program = between(open, close);
        let answer = translate((0, 0, 1), &program, Some((5, 7)));
        answer.wrote(&program[4..]);
        assert_eq!(answer.findings(), ["5 frame", "6 frame"], "{close}");
    }
    for (open, close) in [
        ("G11 X10 Z20 A30", "G10 X50 Z-20"),
        ("G127 B30", "G126 X50 Z-20"),
        ("G255 X100 Z100 Y0 C0 B0 T1", "G254 X100 Z100 Y0 C0 B0"),
    ] {
        let program = between(open, close);
        let answer = translate((0, 0, 1), &program, Some((5, 7)));
        answer.wrote(&program[4..]);
        assert_eq!(answer.findings(), ["5 coordinate-shift"], "{close}");
        translate((0, 0, 1), &program, Some((6, 7))).wrote(&["G0 X70 Z9", "M2"]);
    }
}

/// `COPY` is not possible under slant machining, and with a `G11` before it it is (LG32-164-R30
/// p. 313-314, 316). Behind the end of a system the next one is right, whatever stands beside the end
/// code (LG32-163-R10 p. 210-211 names only a system that is on).
#[test]
fn a_system_is_reported_only_while_another_is_on() {
    let conflicts = |program: &[&str]| {
        let answer = run("program_checks", &[], program, None);
        let rows = answer.payload.get("rows").items().iter();
        rows.filter(|row| row.get("checkId").as_str() == Some("stateConflicts"))
            .map(|row| row.get("line").dump())
            .collect::<Vec<_>>()
    };
    for (program, lines) in [
        (["G127 B30", "COPY Q2 X10", "COPYE", "G126"], vec!["3"]),
        (["G11 X10 A20", "COPY Q2 X10", "COPYE A90", "G10"], vec![]),
        (["G11 X10", "G10 G0 X50 Z5", "G127 B30", "G126"], vec![]),
        (["G127 B30", "G126 G0 X50 Z5", "G127 B45", "G126"], vec![]),
        (["G127 B30", "G126 G0 X50 Z5", "G11 X10", "G10"], vec![]),
    ] {
        let program = [&["G0 G90 X60 Z5"], &program[..], &["M2"]].concat();
        let lines: Vec<String> = lines.iter().map(|line: &&str| line.to_string()).collect();
        assert_eq!(conflicts(&program), lines, "{program:?}");
    }
}

/// No word in the block of such a code is a feed or the target of a move, and most of them the
/// manual only names. So an `F` there is left and named, and a position behind a code that ends the
/// frame is left and named, as with the unknown code before.
#[test]
fn the_words_beside_a_frame_code_are_values() {
    for block in [
        "G11 X10 F0.2",
        "G158 X50 F0.2",
        "G126 X50 F0.2",
        "G160 X50 F0.2",
        "G254 X50 F0.2",
    ] {
        let program = ["G90 G95 G97 S500 M3", "G0 X60 Z5", block, "M1"];
        let half = run("scale_feed", &[("percent", Json::Int(50))], &program, None);
        half.wrote(&program);
        assert!(
            half.findings().iter().any(|row| row.starts_with("3 ")),
            "{block}"
        );
        let sum = add(1, &["X", "Z"], &program, None);
        sum.wrote(&["G90 G95 G97 S500 M3", "G0 X61 Z6", block, "M1"]);
        assert!(
            sum.findings().iter().any(|row| row.starts_with("3 ")),
            "{block}"
        );
    }
}

/// `G302` takes off the last step of up to three, so nothing says that the positions are plain
/// again (LG32-164-R30 p. 421-422).
#[test]
fn g302_does_not_end_the_coordinate_conversion() {
    let program = between("G303 Z5 CP=30", "G302");
    let answer = translate((0, 0, 1), &program, None);
    answer.wrote(&program);
    assert_eq!(
        answer.findings(),
        ["3 frame", "4 frame", "5 frame", "6 frame"]
    );
    // Above a selection, or alone in it: the same.
    let answer = add(1, &["X", "Z"], &program, Some((5, 7)));
    answer.wrote(&program[4..]);
}

/// The driven-tool cycles that got their words: a shift still leaves the block, and the feed of
/// `G190` and `G296` is scaled while the lead of `G185` and of `G107` stays.
#[test]
fn a_cycle_with_new_words_is_still_left_by_a_shift() {
    for (cycle, scaled) in [
        ("G107 X0 Z-20 K5 F1.5 D90", None),
        ("G185 X40 Z-20 C0 K3 F2 SA=10", None),
        (
            "G190 X50 Z-20 C0 I3 D1 E40 F120",
            Some("G190 X50 Z-20 C0 I3 D1 E40 F60"),
        ),
        (
            "G296 X50 Z-20 C0 K3 F60 HS=0.2",
            Some("G296 X50 Z-20 C0 K3 F30 HS=0.2"),
        ),
    ] {
        let program = between(cycle, "G180");
        for answer in [
            translate((0, 0, 1), &program, None),
            add(1, &["X", "Z", "C"], &program, None),
        ] {
            assert!(
                answer
                    .findings()
                    .contains(&"3 cycle-not-reviewed".to_string()),
                "{cycle}: {:?}",
                answer.findings()
            );
            assert_eq!(answer.text().split('\n').nth(2), Some(cycle));
        }
        let half = run("scale_feed", &[("percent", Json::Int(50))], &program, None);
        assert_eq!(
            half.text().split('\n').nth(2),
            Some(scaled.unwrap_or(cycle)),
            "{cycle}"
        );
        // An F that stays, or a second feed that stays, is named.
        assert_eq!(
            half.findings().iter().any(|row| row.starts_with("3 ")),
            !cycle.starts_with("G296"),
            "{cycle}: {:?}",
            half.findings()
        );
    }
}

/// The manual does not say whether `G107` and `G108` stay on (LG32-164-R30 p. 401-408). So they
/// count as staying on: a position alone in the next block is refused, and `G0` ends the cycle.
#[test]
fn a_position_behind_synchronized_tapping_is_refused() {
    for tap in ["G107 X0 Z-20 K5 F1.5", "G108 X0 Z-20 K5 F1.5"] {
        let program = ["G90 G95 G97 S500", "G0 X60 Z5", tap, "X20", "G0 X70 Z8"];
        let answer = add(1, &["X", "Z"], &program, None);
        answer.wrote(&["G90 G95 G97 S500", "G0 X61 Z6", tap, "X20", "G0 X71 Z9"]);
        assert_eq!(
            answer.findings(),
            ["3 cycle-not-reviewed", "4 cycle-not-reviewed"],
            "{tap}"
        );
    }
}

/// `G297` goes through the bore and cuts from a point the block does not name
/// (LG33-019-R22 p. 243-245): Extents says so.
#[test]
fn back_boring_from_an_unknown_point_is_named() {
    let program = between("G297 X50 Z-10 C0 K30 F60 HS=0.2", "G180");
    assert_eq!(run("extents", &[], &program, None).findings(), ["3 frame"]);
    assert_eq!(
        translate((0, 0, 1), &program, None).findings(),
        ["3 frame", "4 frame"]
    );
}

/// Left out of the data on purpose: each of these is named as unknown today, and no mark says what
/// it does to the positions (LG32-163-R10 p. 268; LG33-019-R22 p. 64-67, 288-293, 520-524).
#[test]
fn a_code_no_mark_describes_stays_unknown() {
    for code in [
        "G62 Z1",
        "G69 X50 Z-20 R5 D2 F0.2",
        "G70 X50 Z-20 R5 D2 F0.2",
        "G79 Y10 Z-20 F1",
        "G22 Z10",
        "G28",
        "G304",
        "G475",
    ] {
        let findings = translate((0, 0, 1), &between(code, "M1"), None).findings();
        assert_eq!(findings, ["3 unknown-code"], "{code}");
    }
}

/// The machine macros the manual only names (LG33-019-R22 p. 523) have no entry either: they are
/// calls, and behind one Address Arithmetic still names the unknown code, also from a selection.
#[test]
fn a_named_macro_is_a_call_and_stays_unknown() {
    for code in ["G172", "G205 X1", "G214"] {
        let program = between(code, "M1");
        assert_eq!(
            translate((0, 0, 1), &program, None).findings(),
            ["3 call"],
            "{code}"
        );
        assert_eq!(
            add(1, &["X", "Z"], &program, Some((4, 4))).findings(),
            ["4 unknown-code-note"],
            "{code}"
        );
    }
}
