//! Expand Drilling Cycles: what it writes out, and the borders where it refuses, in the shipped
//! dialects. Each border is a case the manuals do not settle, or one where the written moves
//! would not do on the control what the cycle did.
//!
//! The context is the resolved profile, code database and machine defaults of the dialect,
//! as the app hands them over.

use std::path::{Path, PathBuf};

use gedit_nc::backplot;
use gedit_nc::commands;
use gedit_nc::json::{Json, Obj};

const FANUC: &str = "fanuc-gcode";
const BROTHER: &str = "brother";
const HAAS: &str = "haas";
const SINUMERIK: &str = "sinumerik-mill";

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

    /// The message of the first finding.
    fn why(&self) -> &str {
        let first = self.payload.get("findings").items().first();
        first.map_or("", |finding| finding.get("message").as_str().unwrap_or(""))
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
    let resolved =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../tests/fixtures/resolved");
    let effective = load(&resolved.join(format!("effective/{}/defaults.json", dialect)));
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
    if command == "backplot" {
        let drawn = backplot::compute(&context, &input).expect("a backplot");
        return Answer {
            before: input.join("\n"),
            payload: Json::parse(&drawn).expect("a JSON answer"),
        };
    }
    let outcome = commands::run(command, &context, &input).expect("a command");
    assert_eq!((outcome.code, outcome.stderr.as_str()), (0, ""));
    Answer {
        before: input.join("\n"),
        payload: Json::parse(&outcome.stdout).expect("a JSON answer"),
    }
}

/// Statistics and Time with a rapid of 30 m/min and `clearance` in the form.
fn time(dialect: &str, program: &[&str], clearance: Json) -> Answer {
    let params = [
        ("motionUnits", Json::from("mm")),
        ("rapidX", Json::Int(30000)),
        ("rapidY", Json::Int(30000)),
        ("rapidZ", Json::Int(30000)),
        ("rapidKind", Json::from("straight")),
        ("toolChange", Json::Int(4)),
        ("peckClearance", clearance),
    ];
    run("time_estimate", dialect, &params, program, None)
}

/// The Extents and the Backplot read `program` as they read the moves it is written out as.
#[track_caller]
fn read_as_written_out(dialect: &str, program: &[&str]) {
    let written = expand(dialect, program, None);
    assert_eq!(written.findings(), [""; 0]);
    let written: Vec<&str> = written.text().split('\n').collect();
    let ranges = |program: &[&str]| -> Vec<String> {
        let answer = run("extents", dialect, &[], program, None);
        let rows = answer.payload.get("rows").items();
        rows.iter()
            .filter(|row| row.get("scope").as_str() == Some("program"))
            .map(|row| {
                let of = |key: &str| row.get(key).dump();
                format!("{} {} {}", of("axisId"), of("min"), of("max"))
            })
            .collect()
    };
    assert_eq!(ranges(program), ranges(&written));
    let ends = |program: &[&str]| {
        let answer = run("backplot", dialect, &[], program, None);
        answer.payload.get("seg").get("to").dump()
    };
    assert_eq!(ends(program), ends(&written));
}

/// Expand Drilling Cycles with both peck values of the form at 1 mm.
fn expand(dialect: &str, program: &[&str], selection: Option<(usize, usize)>) -> Answer {
    let params = [
        ("peckRetract", Json::Int(1)),
        ("peckClearance", Json::Int(1)),
        ("motionUnits", Json::from("mm")),
    ];
    run("expand_cycles", dialect, &params, program, selection)
}

// ---------------------------------------------------------------------------
// A stored cycle (`K0`) that is in force at the end of a selection (5c-14)
// ---------------------------------------------------------------------------

const HEAD: &str = "G17 G21 G90 G94 G98 G40 G80";

/// The lines 1 to `end` of `program` as the selection.
fn expand_to(program: &[&str], end: usize) -> Answer {
    expand(FANUC, program, Some((1, end)))
}

#[test]
fn a_kept_k0_block_at_the_end_of_a_selection_is_no_cycle_cut_by_it() {
    let program = [
        HEAD,
        "G0 X0. Y0. Z10. S1000 M3",
        "G81 Z-5. R2. F100. K0",
        "M8",
        "X10. Y10.",
        "G80",
    ];
    let answer = expand_to(&program, 4);
    answer.wrote(&program[..4]);
    assert_eq!(answer.findings(), ["3 data-kept"]);
}

#[test]
fn a_cycle_written_out_before_the_kept_k0_block_does_not_touch_its_data() {
    let program = [
        HEAD,
        "G0 X0. Y0. Z10. S1000 M3",
        "G81 X5. Y5. Z-5. R2. F100.",
        "G80",
        "G81 Z-8. R3. F200. K0",
        "X10. Y10.",
        "G80",
    ];
    let answer = expand_to(&program, 5);
    answer.wrote(&[
        HEAD,
        "G0 X0. Y0. Z10. S1000 M3",
        "X5. Y5.",
        "Z2.",
        "G1 Z-5. F100.",
        "G0 Z10.",
        "G80",
        "G81 Z-8. R3. F200. K0",
    ]);
    assert_eq!(answer.findings(), ["5 data-kept"]);
}

#[test]
fn a_hole_written_out_after_the_kept_k0_block_still_ends_its_cycle() {
    // `G0` of the written hole ends the stored cycle, and `X20.` below would drill nothing.
    let program = [
        HEAD,
        "G0 X0. Y0. Z10. S1000 M3",
        "G81 Z-5. R2. F100. K0",
        "X10. Y10.",
        "X20.",
        "G80",
    ];
    expand_to(&program, 4).refused(&["3 selection-inside"]);
}

#[test]
fn a_kept_k0_block_with_a_value_from_a_line_written_out_is_refused() {
    // `R2.` (first program) and the feed (second program) stand on line 3 only.
    let program = [
        HEAD,
        "G0 X0. Y0. Z10. S1000 M3",
        "G81 X5. Y5. Z-5. R2. F100.",
        "G81 Z-8. F100. K0",
        "X10. Y10.",
        "G80",
    ];
    expand_to(&program, 4).refused(&["4 selection-inside"]);
    let program = [
        HEAD,
        "G0 X0. Y0. Z10. S1000 M3",
        "G81 X5. Y5. Z-5. R2. F100.",
        "G80",
        "G81 Z-8. R3. K0",
        "X10. Y10.",
        "G80",
    ];
    expand_to(&program, 5).refused(&["5 selection-inside"]);
}

// ---------------------------------------------------------------------------
// A negative peck depth (5d-21)
// ---------------------------------------------------------------------------

/// A Brother or Haas program with one hole, drilled by `cycle`.
fn one_hole(cycle: &str) -> [&str; 5] {
    [
        "G17 G90 G94 G98 G40 G80",
        "S1000 M3",
        "G0 X0. Y0. Z10.",
        cycle,
        "G80",
    ]
}

#[test]
fn brother_reads_a_peck_depth_without_its_sign() {
    for (minus, plus) in [
        (
            "G83 X5. Y5. Z-10. R2. Q-5. F100.",
            "G83 X5. Y5. Z-10. R2. Q5. F100.",
        ),
        (
            "G73 X5. Y5. Z-10. R2. Q-5. F100.",
            "G73 X5. Y5. Z-10. R2. Q5. F100.",
        ),
    ] {
        let answer = expand(BROTHER, &one_hole(minus), None);
        assert_eq!(answer.findings(), [""; 0]);
        assert_ne!(answer.text(), answer.before);
        assert_eq!(answer.text(), expand(BROTHER, &one_hole(plus), None).text());
    }
    let program = one_hole("G83 X5. Y5. Z-10. R2. Q-5. F100.");
    let drawn = |program: &[&str]| run("backplot", BROTHER, &[], program, None).payload.dump();
    assert_eq!(
        drawn(&program),
        drawn(&one_hole("G83 X5. Y5. Z-10. R2. Q5. F100."))
    );
    let answer = expand(BROTHER, &program, None);
    answer.wrote(&[
        "G17 G90 G94 G98 G40 G80",
        "S1000 M3",
        "G0 X0. Y0. Z10.",
        "X5. Y5.",
        "Z2.",
        "G1 Z-3.000 F100.",
        "G0 Z2.",
        "Z-2.000",
        "G1 Z-8.000",
        "G0 Z2.",
        "Z-7.000",
        "G1 Z-10.",
        "G0 Z10.",
        "G80",
    ]);
}

#[test]
fn a_peck_depth_of_zero_or_a_negative_one_on_another_control_is_refused() {
    for q in ["Q0", "Q-0."] {
        let cycle = format!("G83 X5. Y5. Z-10. R2. {} F100.", q);
        expand(BROTHER, &one_hole(&cycle), None).refused(&["4 value-missing"]);
    }
    // Fanuc: "negative values are ignored" may mean the word; the other cycle and Haas say
    // nothing.
    for (dialect, code) in [(FANUC, "G83"), (FANUC, "G73"), (HAAS, "G73")] {
        let cycle = format!("{} X5. Y5. Z-10. R2. Q-5. F100.", code);
        expand(dialect, &one_hole(&cycle), None).refused(&["4 value-missing"]);
    }
}

// ---------------------------------------------------------------------------
// The peck value written in the block, `,D` (5c-17)
// ---------------------------------------------------------------------------

/// Expand Drilling Cycles with both peck values of the form left empty.
fn expand_without_form(dialect: &str, program: &[&str]) -> Answer {
    run("expand_cycles", dialect, &[], program, None)
}

#[test]
fn a_written_peck_value_is_used_in_place_of_the_form() {
    let program = [
        HEAD,
        "G0 X0. Y0. Z10. S1000 M3",
        "G83 X5. Y5. Z-7. R2. Q5. ,D1.5 F100.",
        "X15.",
        "G80",
    ];
    let hole = |first: &str, feed: &str| -> Vec<String> {
        let feed = format!("G1 Z-3.000{}", feed);
        [
            first, "Z2.", &feed, "G0 Z2.", "Z-1.500", "G1 Z-7.", "G0 Z10.",
        ]
        .iter()
        .map(|line| line.to_string())
        .collect()
    };
    let mut wanted = vec![HEAD.to_string(), "G0 X0. Y0. Z10. S1000 M3".to_string()];
    wanted.extend(hole("X5. Y5.", " F100."));
    wanted.extend(hole("X15.", ""));
    wanted.push("G80".to_string());
    let wanted: Vec<&str> = wanted.iter().map(String::as_str).collect();
    expand_without_form(FANUC, &program).wrote(&wanted);
    // The form's 1 mm counts for no hole with a `,D`.
    expand(FANUC, &program, None).wrote(&wanted);
}

#[test]
fn time_extents_and_the_backplot_read_the_written_peck_value() {
    let program = |value: &str| {
        [
            HEAD.to_string(),
            "G0 X0. Y0. Z10. S1000 M3".to_string(),
            format!("G83 X5. Y5. Z-7. R2. Q5. {}F100.", value),
            "X15.".to_string(),
            "G80".to_string(),
        ]
    };
    let (written, plain) = (program(",D1.5 "), program(""));
    let written: Vec<&str> = written.iter().map(String::as_str).collect();
    let plain: Vec<&str> = plain.iter().map(String::as_str).collect();
    read_as_written_out(FANUC, &written);
    let own = time(FANUC, &written, Json::Null);
    let form = time(FANUC, &plain, Json::from("1.5"));
    // Only the first move, whose start no line says.
    assert_eq!(own.findings(), ["2 position-unknown"]);
    assert_eq!(
        own.payload.get("rows").dump(),
        form.payload.get("rows").dump()
    );
}

#[test]
fn a_written_peck_value_is_the_retract_of_g73() {
    expand_without_form(
        FANUC,
        &[
            HEAD,
            "G0 X0. Y0. Z10. S1000 M3",
            "G73 X5. Y5. Z-7. R2. Q5. ,D0.5 F100.",
            "X15. ,D2.",
            "G80",
        ],
    )
    .wrote(&[
        HEAD,
        "G0 X0. Y0. Z10. S1000 M3",
        "X5. Y5.",
        "Z2.",
        "G1 Z-3.000 F100.",
        "G0 Z-2.500",
        "G1 Z-7.",
        "G0 Z10.",
        "X15.",
        "Z2.",
        "G1 Z-3.000",
        "G0 Z-1.000",
        "G1 Z-7.",
        "G0 Z10.",
        "G80",
    ]);
}

#[test]
fn a_written_peck_value_ends_with_the_cycle() {
    let program = [
        HEAD,
        "G0 X0. Y0. Z10. S1000 M3",
        "G83 X5. Y5. Z-7. R2. Q5. ,D1.5 F100.",
        "G80",
        "G83 X15. Y5. Z-7. R2. Q5. F100.",
        "G80",
    ];
    expand_without_form(FANUC, &program).refused(&["5 peck-clearance-missing"]);
}

#[test]
fn a_peck_value_the_manual_does_not_describe_is_refused() {
    let with = |lines: &[&str]| -> Vec<String> {
        let mut program = vec![HEAD.to_string(), "G0 X0. Y0. Z10. S1000 M3".to_string()];
        program.extend(lines.iter().map(|line| line.to_string()));
        program.push("G80".to_string());
        program
    };
    let hole = "G83 X5. Y5. Z-7. R2. Q5. ,D1.5 F100.";
    for (lines, wanted) in [
        // 0 and below.
        (
            vec!["G83 X5. Y5. Z-7. R2. Q5. ,D0. F100."],
            "3 param-unknown",
        ),
        (
            vec!["G73 X5. Y5. Z-7. R2. Q5. ,D-1. F100."],
            "3 param-unknown",
        ),
        // A block that drills no hole.
        (vec!["G83 Z-7. R2. Q5. ,D1.5 F100. K0"], "3 param-unknown"),
        (vec![hole, ",D1."], "4 param-unknown"),
        (vec![hole, "Q4. ,D1."], "4 param-unknown"),
        // Another cycle code, and back to the first one.
        (
            vec![hole, "G73 X15. Y5. Z-7. R2. Q5. F100."],
            "4 param-unknown",
        ),
        (
            vec![
                hole,
                "G81 X15. Y5. Z-7. R2. F100.",
                "G83 X25. Y5. Z-7. R2. Q5. F100.",
            ],
            "5 param-unknown",
        ),
        // The unit of a word without a decimal point.
        (
            vec!["G83 X5. Y5. Z-7. R2. Q5. ,D1 F100."],
            "3 machine-dependent",
        ),
        // Out of the hole between two pecks.
        (
            vec!["G73 X5. Y5. Z-7. R2. Q5. ,D6. F100."],
            "3 value-missing",
        ),
        (
            vec!["G83 X5. Y5. Z-7. R2. Q5. ,D5. F100."],
            "3 value-missing",
        ),
        // A cycle without pecks has no such value.
        (vec!["G81 X5. Y5. Z-7. R2. ,D1. F100."], "3 param-unknown"),
    ] {
        let program = with(&lines);
        let program: Vec<&str> = program.iter().map(String::as_str).collect();
        expand(FANUC, &program, None).refused(&[wanted]);
    }
}

#[test]
fn a_control_without_the_word_refuses_it() {
    expand(
        BROTHER,
        &one_hole("G83 X5. Y5. Z-10. R2. Q5. ,D1.5 F100."),
        None,
    )
    .refused(&["4 param-unknown"]);
    expand(
        HAAS,
        &one_hole("G73 X5. Y5. Z-10. R2. Q5. ,D1.5 F100."),
        None,
    )
    .refused(&["4 param-unknown"]);
}

// ---------------------------------------------------------------------------
// `CYCLE83` with `_DIS1` = 0: the control works the distance out (5c-18)
// ---------------------------------------------------------------------------

/// A Sinumerik program with one `CYCLE83` with full retracts, from Z0 to `depth` with a safety
/// distance of 2 and a first peck of 15.
fn cycle83(units: &str, depth: &str, dis1: &str, amode: &str) -> Vec<String> {
    vec![
        format!("G17 G90 G94 {} G40", units),
        "S1000 M3 F100".to_string(),
        "G0 X5 Y5 Z50".to_string(),
        format!(
            "CYCLE83(10,0,2,{},,-15,,0,,,1,1,,,,,{},,,{})",
            depth, dis1, amode
        ),
        "M30".to_string(),
    ]
}

fn expand_cycle83(units: &str, depth: &str, dis1: &str, amode: &str) -> Answer {
    let program = cycle83(units, depth, dis1, amode);
    let program: Vec<&str> = program.iter().map(String::as_str).collect();
    expand(SINUMERIK, &program, None)
}

#[test]
fn cycle83_with_an_advance_of_zero_starts_06_mm_above_the_last_bottom() {
    // From the safety distance at Z2 to the bottom at Z-28 the hole is 30 mm deep.
    let answer = expand_cycle83("G71", "-28", "0", "");
    answer.wrote(&[
        "G17 G90 G94 G71 G40",
        "S1000 M3 F100",
        "G0 X5 Y5 Z50",
        "Z2",
        "G1 Z-15",
        "G0 Z2",
        "Z-14.4",
        "G1 Z-28",
        "G0 Z10",
        "M30",
    ]);
    assert_eq!(
        answer.text(),
        expand_cycle83("G71", "-28", "0.6", "").text()
    );
}

#[test]
fn cycle83_with_an_advance_of_zero_the_manuals_do_not_settle_is_refused() {
    let deep = expand_cycle83("G71", "-28.1", "0", "");
    deep.refused(&["4 value-missing"]);
    assert!(deep.why().contains("deeper than 30 mm"), "{}", deep.why());
    let inch = expand_cycle83("G70", "-28", "0", "");
    inch.refused(&["4 value-missing"]);
    assert!(inch.why().contains("in mm only"), "{}", inch.why());
    // The millions digit of `_AMODE`: 1 the control's own value, 2 the 0 as written.
    for amode in ["1000000", "2000000"] {
        expand_cycle83("G71", "-28", "0", amode).refused(&["4 param-not-default"]);
    }
    // Below 0, and chip breaking, are not written out either.
    expand_cycle83("G71", "-28", "-1", "").refused(&["4 value-missing"]);
}

#[test]
fn cycle83_in_one_peck_asks_for_no_advance() {
    // One peck to the bottom: the distance is never used, at any depth.
    let program = [
        "G17 G90 G94 G71 G40",
        "S1000 M3 F100",
        "G0 X5 Y5 Z50",
        "CYCLE83(10,0,2,-40,,-40,,0,,,1,1,,,,,0)",
    ];
    assert_eq!(expand(SINUMERIK, &program, None).findings(), [""; 0]);
}

// ---------------------------------------------------------------------------
// `G86` with the spindle counter-clockwise (5c-16)
// ---------------------------------------------------------------------------

#[test]
fn g86_under_m4_is_refused_because_the_control_starts_the_spindle_clockwise() {
    let program = |spindle: &str| {
        [
            HEAD.to_string(),
            format!("G0 X0. Y0. Z10. S1000 {}", spindle),
            "G86 X5. Y5. Z-5. R2. F100.".to_string(),
            "G80".to_string(),
        ]
    };
    let answer = |spindle: &str| {
        let program = program(spindle);
        let program: Vec<&str> = program.iter().map(String::as_str).collect();
        expand(FANUC, &program, None)
    };
    let refused = answer("M4");
    refused.refused(&["3 variant-unknown"]);
    assert!(
        refused.why().contains(
            "(G86 starts the spindle clockwise again; the program runs it counter-clockwise with M4)"
        ),
        "{}",
        refused.why()
    );
    assert_eq!(answer("M3").findings(), [""; 0]);
}
