//! Short programs of the Okuma OSP lathe, each a case where a built-in command must leave a
//! number alone. Facts: `docs/planning/syntax/syntax-okuma.md`; the manual page stands with
//! each case.
//!
//! The context is the resolved profile, code database and machine of the dialect, as the app
//! hands them over.

use std::path::{Path, PathBuf};

use gedit_nc::commands;
use gedit_nc::json::{Json, Obj};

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
    run_marked(command, params, program, selection, &|_, _| ())
}

/// [`run`] with what `mark` changes in the code data and in the profile.
fn run_marked(
    command: &str,
    params: &[(&str, Json)],
    program: &[&str],
    selection: Option<(usize, usize)>,
    mark: &dyn Fn(&mut Vec<Json>, &mut Obj),
) -> Answer {
    let resolved =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../tests/fixtures/resolved");
    // An Okuma number is not read without the unit system of its machine.
    let effective =
        load(&resolved.join(format!("effective/{}/preset-okuma-1mm.json", OKUMA_LATHE)));
    let codes = effective.get("codes").as_str().expect("codes");
    let codes = load(&resolved.join(format!("codes/{}.json", codes)));
    let mut codes = codes.get("codes").items().to_vec();
    let mut profile = effective
        .get("profile")
        .as_obj()
        .expect("a profile")
        .clone();
    mark(&mut codes, &mut profile);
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
        ("profile", Json::Obj(profile)),
        ("codes", Json::Arr(codes)),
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

/// The lines Check Program names for a cut with a spindle that stands, where the cycles of the
/// driven tool carry `ownSpindle: "starts"`.
fn standing(program: &[&str]) -> Vec<i64> {
    const TURNING: [&str; 13] = [
        "G178", "G179", "G181", "G182", "G183", "G184", "G185", "G186", "G187", "G188", "G189",
        "G190", "G298",
    ];
    let mark = |codes: &mut Vec<Json>, _: &mut Obj| {
        for entry in codes {
            let mut fields = entry.as_obj().expect("an entry").clone();
            if TURNING.contains(&entry.get("code").as_str().unwrap_or("")) {
                fields.insert("ownSpindle", Json::from("starts"));
                *entry = Json::Obj(fields);
            }
        }
    };
    let answer = run_marked("program_checks", &[], program, None, &mark);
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

/// The frames of the lathe, with the rule for `COPY` and `G127` where `ruled`: the code data gets them
/// later.
fn frames_twice(program: &[&str], ruled: bool) -> Vec<i64> {
    let mark = |codes: &mut Vec<Json>, profile: &mut Obj| {
        // `COPY` is read as a code only where the profile lists the word.
        let syntax = profile.get("syntax").and_then(Json::as_obj);
        let mut syntax = syntax.expect("syntax").clone();
        let mut words = syntax.get("keywords").expect("keywords").items().to_vec();
        words.extend(["COPY", "COPYE"].map(Json::from));
        syntax.insert("keywords", Json::Arr(words));
        profile.insert("syntax", Json::Obj(syntax));
        for (code, group, frame) in [
            ("COPY", "copy", "open"),
            ("COPYE", "copy", "close"),
            ("G127", "slope", "open"),
            ("G126", "slope", "close"),
            ("G11", "turned", "open"),
            ("G10", "turned", "close"),
        ] {
            codes.retain(|entry| entry.get("code").as_str() != Some(code));
            let mut fields = vec![
                ("code", Json::from(code)),
                ("group", Json::from(group)),
                ("frame", Json::from(frame)),
                ("axisWords", Json::from("data")),
            ];
            if ruled && ["COPY", "G127"].contains(&code) {
                let rule = Json::from(format!("frame:{group}"));
                fields.push(("conflicts", Json::Arr(vec![rule])));
            }
            codes.push(object(&fields));
        }
    };
    let answer = run_marked("program_checks", &[], program, None, &mark);
    let rows = answer.payload.get("rows").items();
    rows.iter()
        .filter(|row| row.get("checkId").as_str() == Some("stateConflicts"))
        .filter_map(|row| row.get("line").as_int())
        .collect()
}

/// `COPY` in `COPY` (LG32-164-R30, p. 313 to 314) and `G127` in `G127` (LG32-163-R10, p. 210 to
/// 211) are an alarm; `G11` in `G11` is right (LG32-164-R30, p. 311) and has no rule.
#[test]
fn a_frame_in_its_own_frame_p313_and_p210() {
    for (open, close) in [
        ("COPY X40 Z-10 Q3", "COPYE X-5"),
        ("G127 X40 Z0 B30", "G126"),
    ] {
        let twice = [
            "G50 S2000",
            open,
            "G1 X30 F0.2",
            open,
            "G1 X20",
            close,
            "M02",
        ];
        assert_eq!(frames_twice(&twice, true), [4], "{open}");
        assert_eq!(frames_twice(&twice, false), Vec::<i64>::new(), "{open}");
        let apart = [
            "G50 S2000",
            open,
            "G1 X30 F0.2",
            close,
            open,
            "G1 X20",
            close,
            "M02",
        ];
        assert_eq!(frames_twice(&apart, true), Vec::<i64>::new(), "{open}");
    }
    let turned = "G11 X40 Z0 C30";
    let program = [
        "G50 S2000",
        turned,
        "G1 X30 F0.2",
        turned,
        "G1 X20",
        "G10",
        "M02",
    ];
    assert_eq!(frames_twice(&program, true), Vec::<i64>::new());
}
