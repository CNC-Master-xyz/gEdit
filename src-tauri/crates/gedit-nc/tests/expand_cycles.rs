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

#[test]
fn a_value_only_a_line_written_out_stored_is_refused_even_when_the_stored_cycle_has_no_use_for_it()
{
    // `G85` does not read the `P200` of line 3, but the control still holds it for the `G82`
    // below the selection. The same with the `Q` of a peck cycle.
    for (first, below) in [
        ("G82 X10. Y26. Z-28. R1. P200 F100.", "G82 X32. Y26. Z-16."),
        ("G83 X10. Y26. Z-28. R1. Q5. F100.", "G73 X32. Y26. Z-16."),
    ] {
        let mut program = vec![
            HEAD,
            "G0 X0. Y0. Z10. S1000 M3",
            first,
            "G85 Z-22. R3. F100. K0",
            below,
            "G80",
        ];
        expand_to(&program, 4).refused(&["4 selection-inside"]);
        // `G80` clears the values, and the block below has none to take either.
        program.insert(3, "G80");
        assert_eq!(expand_to(&program, 5).findings(), ["5 data-kept"]);
    }
}

#[test]
fn a_value_from_above_the_selection_that_a_written_hole_clears_is_refused() {
    // The control holds `Q5.` until the `G0` written for line 4 ends the cycle.
    let program = [
        HEAD,
        "G0 X0. Y0. Z10. S1000 M3",
        "G83 X1. Y1. Z-5. R2. Q5. F100.",
        "G81 X10. Y26. Z-28. R1. F100.",
        "G85 Z-22. R3. F100. K0",
        "G83 X32. Y26. Z-16.",
        "G80",
    ];
    expand(FANUC, &program, Some((4, 5))).refused(&["5 selection-inside"]);
}

#[test]
fn a_k0_line_without_a_cycle_code_below_a_hole_written_out_is_refused() {
    // The `G0` of the hole ends the cycle: `Z-20. K0` left as it is would go to Z-20 at rapid.
    for (dialect, count) in [(FANUC, "K0"), (BROTHER, "K0"), (HAAS, "L0")] {
        for data in ["Z-20.", "Z-20. R4. F80."] {
            let data = format!("{} {}", data, count);
            let program = [
                "G17 G90 G94 G98 G40 G80",
                "G0 X0. Y0. Z10. S1000 M3",
                "G81 X5. Y5. Z-5. R2. F100.",
                &data,
                "G80",
            ];
            expand(dialect, &program, None).refused(&["4 call-form"]);
        }
    }
}

#[test]
fn a_k0_line_without_a_cycle_code_stays_while_its_cycle_is_still_on() {
    let program = [
        HEAD,
        "G0 X0. Y0. Z10. S1000 M3",
        "G81 Z-5. R2. F100. K0",
        "Z-8. K0",
        "X5. Y5.",
        "G80",
    ];
    let answer = expand(FANUC, &program, None);
    answer.wrote(&[
        HEAD,
        "G0 X0. Y0. Z10. S1000 M3",
        "G81 Z-5. R2. F100. K0",
        "Z-8. K0",
        "G0 X5. Y5.",
        "Z2.",
        "G1 Z-8. F100.",
        "G0 Z10.",
        "G80",
    ]);
    // The cycle was started above the selection, and nothing in it ends the cycle.
    let answer = expand(FANUC, &program, Some((4, 4)));
    answer.wrote(&["Z-8. K0"]);
    assert_eq!(answer.findings(), ["4 data-kept"]);
}

// ---------------------------------------------------------------------------
// A cycle in force above the selection (5c-35)
// ---------------------------------------------------------------------------

#[test]
fn the_first_written_move_ends_a_cycle_from_above_the_selection() {
    // Without the `G0` the control would drill the cycle of line 3 at X18 Y8. The feed is written
    // again as well: it is the one of the cycle.
    for (dialect, cancel) in [(FANUC, "G80"), (HAAS, "G80"), (BROTHER, "G80")] {
        let program = [
            "G17 G90 G94 G98 G40 G80",
            "G0 X0. Y0. Z10. S1000 M3",
            "G81 X24. Y1. Z-17. R3. F80.",
            "G81 X18. Y8. Z-6. R4. F80.",
            cancel,
        ];
        expand(dialect, &program, Some((4, 5))).wrote(&[
            "G0 X18. Y8.",
            "Z4.",
            "G1 Z-6. F80.",
            "G0 Z10.",
            "G80",
        ]);
    }
}

#[test]
fn a_cycle_that_ended_above_the_selection_asks_for_no_g0() {
    let program = [
        HEAD,
        "G0 X0. Y0. Z10. S1000 M3",
        "G81 X24. Y1. Z-17. R3. F80.",
        "G80",
        "G81 X18. Y8. Z-6. R4. F80.",
        "G80",
    ];
    expand(FANUC, &program, Some((5, 6))).wrote(&[
        "X18. Y8.",
        "Z4.",
        "G1 Z-6.",
        "G0 Z10.000",
        "G80",
    ]);
}

#[test]
fn a_position_under_mcall_that_runs_a_cycle_from_above_the_selection_too_is_refused() {
    // The `MCALL` of line 5 leaves the program with its hole, and the one of line 4 stays on.
    let program = [
        "G17 G90 G94 G71 G40",
        "S1000 M3 F100",
        "G0 X0 Y0 Z20",
        "MCALL CYCLE81(20,0,2,-5)",
        "MCALL CYCLE81(20,0,2,-9)",
        "X10 Y10",
        "MCALL",
    ];
    expand(SINUMERIK, &program, Some((5, 7))).refused(&["6 call-form"]);
    // In the whole program the `MCALL` of line 4 ran at no position, so it stays as written, and
    // the control would drill it at X10 Y10.
    let answer = expand(SINUMERIK, &program, None);
    answer.refused(&["6 call-form"]);
    assert!(
        answer
            .why()
            .contains("CYCLE81 from line 4 is still on here"),
        "{}",
        answer.why()
    );
}

#[test]
fn an_mcall_that_replaces_one_with_holes_or_a_cancelled_one_is_written_out() {
    for between in ["X5 Y5", "MCALL"] {
        let program = [
            "G17 G90 G94 G71 G40",
            "S1000 M3 F100",
            "G0 X0 Y0 Z20",
            "MCALL CYCLE81(20,0,2,-5)",
            between,
            "MCALL CYCLE81(20,0,2,-9)",
            "X10 Y10",
            "MCALL",
        ];
        let answer = expand(SINUMERIK, &program, None);
        assert_eq!(answer.findings(), [""; 0], "{}", answer.payload.dump());
        assert!(!answer.text().contains("-9)"), "{}", answer.text());
    }
}

// ---------------------------------------------------------------------------
// An R point above the initial level (5c-36)
// ---------------------------------------------------------------------------

#[test]
fn a_cycle_that_feeds_out_to_an_r_point_above_the_initial_level_is_refused() {
    // Written out, the hole ended at Z15, and the next one started there.
    for (dialect, cycle) in [
        (FANUC, "G91 G98 G85 X5. Y5. Z-20. R5. F100."),
        (FANUC, "G91 G98 G89 X5. Y5. Z-20. R5. P500 F100."),
        (FANUC, "G90 G98 G85 X5. Y5. Z-5. R15. F100."),
        (HAAS, "G91 G98 G85 X5. Y5. Z-20. R5. F100."),
    ] {
        let program = [
            "G17 G90 G94 G98 G40 G80",
            "G0 X0. Y0. Z10. S1000 M3",
            cycle,
            "G80",
        ];
        expand(dialect, &program, None).refused(&["3 variant-unknown"]);
    }
}

#[test]
fn a_hole_above_the_selection_that_ends_at_an_unknown_level_leaves_the_height_unknown() {
    // Line 3 ends at the initial level Z10 or at its R point Z12: gEdit took Z12 for the start
    // of the cycle on line 5, and wrote `G0 Z12.` where the control returns to Z10.
    let program = [
        HEAD,
        "G0 X0. Y0. Z10. S1000 M3",
        "G98 G85 X22. Y34. Z-9. R12. F80.",
        "G80",
        "G81 X25. Y23. Z-12. R3. F80.",
        "G80",
    ];
    expand(FANUC, &program, Some((5, 6))).refused(&["5 start-unknown"]);
    // Statistics and Time does not time the cycle either.
    let timed = time(FANUC, &program[..4], Json::Null);
    assert_eq!(timed.findings(), ["2 position-unknown", "3 cycle"]);
}

#[test]
fn an_r_point_above_the_initial_level_is_written_out_where_the_hole_ends_at_the_right_level() {
    let program = |cycle: &str| {
        let program = [HEAD, "G0 X0. Y0. Z10. S1000 M3", cycle, "G80"];
        let answer = expand(FANUC, &program, None);
        assert_eq!(answer.findings(), [""; 0], "{}", answer.payload.dump());
        let written = answer.text().to_string();
        written.split('\n').rev().nth(1).map(str::to_string)
    };
    // From the bottom straight to the initial level, and `G99` to the R point.
    let end = program("G90 G98 G81 X5. Y5. Z-5. R15. F100.");
    assert_eq!(end.as_deref(), Some("G0 Z10."));
    let end = program("G90 G99 G85 X5. Y5. Z-5. R15. F100.");
    assert_eq!(end.as_deref(), Some("Z15."));
    let end = program("G90 G98 G85 X5. Y5. Z-5. R10. F100.");
    assert_eq!(end.as_deref(), Some("Z10."));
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

// ---------------------------------------------------------------------------
// A hole on a block-skip line (5c-15)
// ---------------------------------------------------------------------------

/// Runs `program` as a control does that skips every marked line `on` answers true for (asked
/// with the number of the marked line): every move as (rapid, from, to), and how it ends.
fn walk_skipping(program: &[&str], on: impl Fn(usize) -> bool) -> (Vec<Move>, Stand) {
    let mut stand = Stand::default();
    let mut moves = Vec::new();
    let mut marked = 0;
    for line in program {
        let text = line.trim_start_matches('/');
        if text != *line {
            marked += 1;
            if on(marked - 1) {
                continue;
            }
        }
        let before = stand.at;
        if text.split(' ').any(|word| word == "G4") {
            continue;
        }
        for word in text.split(' ') {
            let number = || word[1..].parse::<f64>().expect("a number");
            match &word[..1] {
                "G" if number() < 2.0 => stand.rapid = number() == 0.0,
                "X" => stand.at[0] = number(),
                "Y" => stand.at[1] = number(),
                "Z" => stand.at[2] = number(),
                "F" => stand.feed = number(),
                _ => {}
            }
        }
        if stand.at != before {
            moves.push((stand.rapid, before, stand.at));
        }
    }
    (moves, stand)
}

type Move = (bool, [f64; 3], [f64; 3]);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Stand {
    at: [f64; 3],
    rapid: bool,
    feed: f64,
}

/// Every state of the skip switch at every marked line of `program`: no rapid goes below
/// `r_plane` but on the way out, nothing moves sideways below `back`, every hole starts and the
/// program ends at the level `back` with the rapid code and the same feed.
#[track_caller]
fn safe_in_every_switch_state(program: &[&str], r_plane: f64, back: f64) {
    let marked = program.iter().filter(|line| line.starts_with('/')).count();
    assert!((2..12).contains(&marked), "{} marked lines", marked);
    let (_, off) = walk_skipping(program, |_| false);
    for states in 0..1usize << marked {
        let (moves, end) = walk_skipping(program, |line| states >> line & 1 == 1);
        for (rapid, from, to) in moves {
            let sideways = from[..2] != to[..2];
            assert!(!sideways || from[2].min(to[2]) >= back, "{:b}", states);
            assert!(
                !rapid || to[2] >= r_plane,
                "{:b}: {:?} to {:?}",
                states,
                from,
                to
            );
        }
        assert_eq!((end.at[2], end.rapid), (back, true), "{:b}", states);
        assert_eq!(end.feed, off.feed, "{:b}", states);
    }
}

#[test]
fn a_hole_on_a_skipped_line_keeps_the_mark_but_for_the_way_out() {
    let answer = expand(
        FANUC,
        &[
            HEAD,
            "G0 X0. Y0. Z20. S1000 M3",
            "G98 G81 X10. Y10. Z-5. R2. F150.",
            "/N50 X20. (HOLE 2)",
            "/2 X30. Y20.",
            "X40.  Y20.",
            "G80",
        ],
        None,
    );
    let wanted = [
        HEAD,
        "G0 X0. Y0. Z20. S1000 M3",
        "G98 X10. Y10.",
        "Z2.",
        "G1 Z-5. F150.",
        "G0 Z20.",
        "/N50 X20. (HOLE 2)",
        "/Z2.",
        "/G1 Z-5.",
        "G0 Z20.",
        "/2 X30. Y20.",
        "/2 Z2.",
        "/2 G1 Z-5.",
        "G0 Z20.",
        "X40. Y20.",
        "Z2.",
        "G1 Z-5.",
        "G0 Z20.",
        "G80",
    ];
    answer.wrote(&wanted);
}

#[test]
fn the_hole_below_a_skipped_one_writes_its_whole_position() {
    // With the switch on the tool still stands at X10, so the X20 must not be left out.
    let answer = expand(
        FANUC,
        &[
            HEAD,
            "G0 X0. Y0. Z20. S1000 M3",
            "G99 G81 X10. Y10. Z-5. R2. F150.",
            "/X20.",
            "M8",
            "X20. Y30.",
            "G80",
        ],
        None,
    );
    let wanted = [
        HEAD,
        "G0 X0. Y0. Z20. S1000 M3",
        "G99 X10. Y10.",
        "Z2.",
        "G1 Z-5. F150.",
        "G0 Z2.",
        "/X20.",
        "/G1 Z-5.",
        "G0 Z2.",
        "M8",
        "X20. Y30.",
        "G1 Z-5.",
        "G0 Z2.",
        "G80",
    ];
    answer.wrote(&wanted);
}

#[test]
fn a_skipped_hole_is_safe_in_every_state_of_the_switch() {
    // G98: down from the initial level; G99: the holes after the first start at the R point.
    for (mode, back, dwell) in [("G98", 20.0, ""), ("G99", 2.0, ""), ("G99", 2.0, " P500")] {
        let code = if dwell.is_empty() { "G81" } else { "G82" };
        let first = format!("{} {} X10. Y10. Z-5. R2.{} F150.", mode, code, dwell);
        let answer = expand(
            FANUC,
            &[
                HEAD,
                "G0 X0. Y0. Z20. S1000 M3",
                &first,
                "/X20. Y10.",
                "/X30. Y10.",
                "G80",
            ],
            None,
        );
        assert_eq!(answer.findings(), [""; 0], "{}", answer.payload.dump());
        let written: Vec<&str> = answer.text().split('\n').collect();
        safe_in_every_switch_state(&written, 2.0, back);
        let unmarked = written[3..].iter().filter(|line| !line.starts_with('/'));
        assert!(unmarked.count() >= 3);
    }
}

#[test]
fn a_skipped_position_under_mcall_is_written_out_the_same_way() {
    let program = [
        "G17 G90 G94 G71 G40",
        "S1000 M3 F100",
        "G0 X0 Y0 Z20",
        "MCALL CYCLE81(20,0,2,-5)",
        "X10 Y10",
        "/3 X20 Y10",
        "MCALL",
        "M30",
    ];
    let answer = expand(SINUMERIK, &program, None);
    answer.wrote(&[
        "G17 G90 G94 G71 G40",
        "S1000 M3 F100",
        "G0 X0 Y0 Z20",
        "X10 Y10",
        "Z2",
        "G1 Z-5",
        "G0 Z20",
        "/3 X20 Y10",
        "/3 Z2",
        "/3 G1 Z-5",
        "G0 Z20",
        "MCALL",
        "M30",
    ]);
}

#[test]
fn brother_skips_a_hole_as_fanuc_does() {
    let program = [
        "G17 G90 G94 G99 G40 G80",
        "S1000 M3",
        "G0 X0. Y0. Z10.",
        "G81 X5. Y5. Z-10. R2. F100.",
        "/X15.",
        "G80",
    ];
    expand(BROTHER, &program, None).wrote(&[
        "G17 G90 G94 G99 G40 G80",
        "S1000 M3",
        "G0 X0. Y0. Z10.",
        "X5. Y5.",
        "Z2.",
        "G1 Z-10. F100.",
        "G0 Z2.",
        "/X15.",
        "/G1 Z-10.",
        "G0 Z2.",
        "G80",
    ]);
}

#[test]
fn a_skipped_line_that_could_leave_the_tool_elsewhere_is_refused() {
    let first = "G98 G81 X10. Y10. Z-5. R2. F150.";
    let refused = |dialect: &str, lines: &[&str], wanted: &str| {
        let mut program = vec![HEAD, "G0 X0. Y0. Z20. S1000 M3"];
        if dialect != FANUC {
            program[0] = "G17 G90 G94 G98 G40 G80";
        }
        program.extend(lines);
        program.push("G80");
        expand(dialect, &program, None).refused(&[wanted]);
    };
    for (lines, wanted) in [
        // The line starts the cycle.
        (vec!["/G98 G81 X10. Y10. Z-5. R2. F150."], "3 block-skip"),
        // It sets more than a position: data, a mode, a repeat count, a machine function.
        (vec![first, "/X20. Z-8."], "4 block-skip"),
        (vec![first, "/X20. R3."], "4 block-skip"),
        (vec![first, "/X20. F200."], "4 block-skip"),
        (vec![first, "/X20. M8"], "4 block-skip"),
        (vec![first, "/X20. S500"], "4 block-skip"),
        (vec![first, "/X20. K2"], "4 block-skip"),
        (vec![first, "/G99 X20."], "4 block-skip"),
        (vec![first, "/G81 X20."], "4 block-skip"),
        // It ends the cycle.
        (vec![first, "/G80"], "4 block-skip"),
        // The mark is not at the head.
        (vec![first, "N50 /X20."], "4 block-skip"),
        // The first hole after the stored data, and the first that returns to another level.
        (
            vec!["G98 G81 Z-5. R2. F150. K0", "/X20. Y10."],
            "4 block-skip",
        ),
        (vec![first, "G99", "/X20."], "5 block-skip"),
        (
            vec!["G99 G81 X10. Y10. Z-5. R2. F150.", "G98", "/X20."],
            "5 block-skip",
        ),
        // Under `G91` the way out is a distance and would be made once more.
        (vec![first, "G91", "/X20."], "5 block-skip"),
        (vec![first, "/G91 X20."], "4 block-skip"),
        (
            vec!["G91 G98 G81 X10. Y10. Z-7. R-18. F150.", "/X10."],
            "4 block-skip",
        ),
        // A rapid down between two pecks, a feed out, a spindle that has to start again.
        (
            vec!["G98 G83 X10. Y10. Z-15. R2. Q5. F150.", "/X20."],
            "4 block-skip",
        ),
        (
            vec!["G98 G73 X10. Y10. Z-15. R2. Q5. F150.", "/X20."],
            "4 block-skip",
        ),
        (
            vec!["G98 G85 X10. Y10. Z-5. R2. F150.", "/X20."],
            "4 block-skip",
        ),
        (
            vec!["G99 G85 X10. Y10. Z-5. R2. F150.", "/X20.", "X30."],
            "4 block-skip",
        ),
        (
            vec!["G98 G86 X10. Y10. Z-5. R2. F150.", "/X20."],
            "4 block-skip",
        ),
        // The next hole takes its X from the skipped line.
        (vec![first, "/X20.", "Y30."], "5 start-unknown"),
    ] {
        refused(FANUC, &lines, wanted);
    }
    // No page of Haas says what a skipped line leaves.
    refused(HAAS, &[first, "/X20."], "4 block-skip");
}

#[test]
fn a_skipped_position_under_mcall_that_moves_at_the_feed_is_refused() {
    // The position runs at `G1`, which would have to be written back on the skipped line.
    let program = [
        "G17 G90 G94 G71 G40",
        "S1000 M3 F100",
        "G0 X0 Y0 Z20",
        "MCALL CYCLE81(20,0,2,-5)",
        "G1 X10 Y10",
        "/X20 Y10",
        "MCALL",
        "M30",
    ];
    expand(SINUMERIK, &program, None).refused(&["6 block-skip"]);
}

/// `body` below a Sinumerik head with the tool at X0 Y0 Z10; the body starts on line 4.
fn below_a_sinumerik_head<'a>(body: &[&'a str]) -> Vec<&'a str> {
    let head = ["G17 G90 G71 G94", "G0 X0 Y0 Z10", "S1000 M3 F200"];
    [&head[..], body].concat()
}

#[test]
fn a_lift_off_from_a_place_a_skipped_line_moves_is_refused() {
    // `RPA` and `RPO` are distances from the hole. Written as `G0 X11`, the lift-off would run
    // the tool sideways through the part when the switch leaves `/X10` out.
    let both = "CYCLE86(10,0,2,-15,,0.5,3,1,1,0,0)";
    let x = "CYCLE86(10,0,2,-15,,0.5,3,1,0,0,0)";
    let y = "CYCLE86(10,0,2,-15,,0.5,3,0,1,0,0)";
    let under_mcall = format!("MCALL {}", x);
    let drill = "MCALL CYCLE81(10,0,2,-5)";
    for (body, line) in [
        (vec![drill, "Y3", "/X10", "MCALL", x, "X20"], 8),
        (vec![drill, "X3", "/Y10", "MCALL", y, "X20"], 8),
        (vec![drill, "Y3", "/X10", "MCALL", "G0 Y5", x, "X20"], 9),
        // The skipped line is no hole.
        (vec!["/X10", x, "X20"], 5),
        (vec!["/G0 X10", both, "X20"], 5),
        // The block below the skipped one writes the other axis only.
        (vec!["/G0 X10", &under_mcall, "Y5", "MCALL"], 6),
        // A jump past the line does the same as the switch.
        (
            vec!["IF R1>0 GOTOF NEXT", "G0 X10", "NEXT:", x, "G0 X20"],
            7,
        ),
    ] {
        let program = below_a_sinumerik_head(&body);
        let wanted = format!("{} start-unknown", line);
        expand(SINUMERIK, &program, None).refused(&[&wanted]);
        // The same with the skipped line above the selection (and the `MCALL` in it).
        let from = if body[line - 4].contains("CYCLE86") {
            line
        } else {
            line - 1
        };
        expand(SINUMERIK, &program, Some((from, line + 1))).refused(&[&wanted]);
    }
}

#[test]
fn a_lift_off_from_a_place_every_way_agrees_on_is_written_out() {
    let x = "CYCLE86(10,0,2,-15,,0.5,3,1,0,0,0)";
    let under_mcall = format!("MCALL {}", x);
    let none = "CYCLE86(10,0,2,-15,,0.5,3,0,0,0,0)";
    for (body, lift) in [
        // No lift-off.
        (vec!["/G0 X10", none, "G0 X20"], vec![]),
        // The position is written again, on a line that always runs.
        (vec!["/G0 X10", "G0 X7", x], vec!["G0 X8", "X7"]),
        (
            vec!["/G0 X10", &under_mcall, "X5 Y5", "MCALL"],
            vec!["G0 X6", "X5"],
        ),
        // Only the axis the lift-off does not move is open.
        (vec!["/G0 Y10", "G0 X7", x], vec!["G0 X8", "X7"]),
        // Under `G91` the lift-off is written as the distance it is.
        (vec!["/G0 X10", "G91", x], vec!["G0 X1", "X-1"]),
    ] {
        let program = below_a_sinumerik_head(&body);
        let answer = expand(SINUMERIK, &program, None);
        assert_eq!(answer.findings(), [""; 0], "{}", answer.payload.dump());
        assert!(!answer.text().contains("CYCLE86"), "{}", answer.text());
        let written: Vec<&str> = answer.text().split('\n').collect();
        let bottom = written.iter().position(|line| line.starts_with("SPOS"));
        let bottom = bottom.expect("an oriented stop");
        let moves: Vec<&str> = written[bottom + 1..]
            .iter()
            .filter(|line| line.contains('X'))
            .take(lift.len())
            .copied()
            .collect();
        assert_eq!(moves, lift, "{}", answer.text());
    }
}

// ---------------------------------------------------------------------------
// A cycle that stays on in the written program (5c-45, 5c-46)
// ---------------------------------------------------------------------------

#[test]
fn a_direct_cycle_under_an_mcall_is_refused() {
    let on = "MCALL CYCLE81(10,0,2,-5)";
    let direct = "CYCLE82(10,0,2,-15,,1)";
    for (body, line, from) in [
        // The `MCALL` is above the selection.
        (vec![on, "X10", direct, "MCALL", "X20"], 6, Some(6)),
        // It runs at no position, so it stays in the program.
        (vec![on, direct, "MCALL", "X20"], 5, None),
        (vec![on, "X10", on, direct, "MCALL"], 7, None),
        // It leaves with the holes under it, but what the control does inside the direct cycle
        // is not described.
        (vec![on, "X10", direct, "X20", "MCALL"], 6, None),
    ] {
        let program = below_a_sinumerik_head(&body);
        let scope = from.map(|from| (from, program.len()));
        let answer = expand(SINUMERIK, &program, scope);
        answer.refused(&[&format!("{} call-form", line)]);
        assert!(
            answer.why().contains("CYCLE81 from line"),
            "{}",
            answer.why()
        );
    }
    // Behind the `MCALL` that ends it the direct cycle is written out.
    let program = below_a_sinumerik_head(&[on, "X10", "MCALL", direct, "X20"]);
    let answer = expand(SINUMERIK, &program, Some((7, 8)));
    assert_eq!(answer.findings(), [""; 0], "{}", answer.payload.dump());
}

#[test]
fn a_cycle_from_above_that_is_ended_on_one_way_only_is_refused() {
    let first = "G81 X3. Y8. Z-12. R2. F80.";
    let second = "G85 X26. Y26. Z-20. R2. F150.";
    for dialect in [FANUC, HAAS] {
        for (between, refused) in [
            (vec!["/G80"], true),
            (vec!["/G0 X5."], true),
            (vec!["/G80", "M8"], true),
            // Only one of the two lines always runs.
            (vec!["/G80", "G80"], false),
            (vec!["/G80", "G0 Z20."], false),
            (vec!["G80", "/G0 X5."], false),
            (vec!["G80"], false),
        ] {
            let mut program = vec![HEAD, "G0 X0. Y0. Z10. S1000 M3", first];
            program.extend(&between);
            program.extend([second, "G80"]);
            let at = program.len() - 1;
            let answer = expand(dialect, &program, Some((at, at + 1)));
            if refused {
                answer.refused(&[&format!("{} start-unknown", at)]);
                let why = "the drilling cycle is not the same on every way";
                assert!(answer.why().contains(why), "{}", answer.why());
            } else {
                assert_eq!(answer.findings(), [""; 0], "{:?}", between);
            }
        }
    }
    // A jump over the `G80` does the same as the switch.
    let program = [
        HEAD,
        "G0 X0. Y0. Z10. S1000 M3",
        first,
        "IF[#1EQ1]GOTO100",
        "G80",
        "N100",
        second,
        "G80",
    ];
    expand(FANUC, &program, Some((7, 8))).refused(&["7 start-unknown"]);
}

#[test]
fn an_mcall_from_above_that_is_ended_on_one_way_only_is_refused() {
    let on = "MCALL CYCLE81(10,0,2,-5)";
    let direct = "CYCLE82(10,0,2,-15,,1)";
    let called = "MCALL CYCLE82(10,0,2,-15,,1)";
    for (body, from, refused) in [
        (vec![on, "X10", "/MCALL", direct, "X20"], 7, Some(7)),
        // The new `MCALL` line leaves with its holes, and does not end the old one.
        (
            vec![on, "X10", "/MCALL", called, "X20", "MCALL"],
            7,
            Some(7),
        ),
        // A motion code does not end an `MCALL`.
        (vec![on, "/MCALL", "G0 X10", direct, "X20"], 7, Some(7)),
        (
            vec![on, "IF R1>0 GOTOF NEXT", "MCALL", "NEXT:", direct, "X20"],
            8,
            Some(8),
        ),
        (vec![on, "X10", "/MCALL", "MCALL", direct, "X20"], 8, None),
    ] {
        let program = below_a_sinumerik_head(&body);
        let answer = expand(SINUMERIK, &program, Some((from, program.len())));
        match refused {
            Some(line) => answer.refused(&[&format!("{} start-unknown", line)]),
            None => assert_eq!(answer.findings(), [""; 0], "{}", answer.payload.dump()),
        }
    }
}

#[test]
fn a_level_that_a_skipped_line_above_the_selection_leaves_is_not_known() {
    // Behind the `G0` no cycle is on, but the tool stands at Z20 or at Z10.
    let program = [
        HEAD,
        "G0 X0. Y0. Z10. S1000 M3",
        "G81 X3. Y8. Z-12. R2. F80.",
        "/G80 G0 Z20.",
        "G0 X4.",
        "G85 X17. Y26. Z-8. R3. F150.",
        "G80",
    ];
    expand(FANUC, &program, Some((6, 7))).refused(&["6 start-unknown"]);
    let mut written = program;
    written[4] = "G0 X4. Z15.";
    let answer = expand(FANUC, &written, Some((6, 7)));
    assert_eq!(answer.findings(), [""; 0], "{}", answer.payload.dump());
    // The same in a whole program, where no cycle is on at that line.
    let program = [
        HEAD,
        "G0 X0. Y0. Z10. S1000 M3",
        "/G80 G0 Z20.",
        "G0 X4.",
        "G85 X17. Y26. Z-8. R3. F150.",
        "G80",
    ];
    expand(FANUC, &program, None).refused(&["5 start-unknown"]);
    // `/G80` alone changes nothing there.
    let mut written = program;
    written[2] = "/G80";
    let answer = expand(FANUC, &written, None);
    assert_eq!(answer.findings(), [""; 0], "{}", answer.payload.dump());
}

#[test]
fn a_feed_that_is_not_the_same_on_every_way_is_refused() {
    let drill = "G81 X26. Y26. Z-20. R2.";
    let own = "G81 X26. Y26. Z-20. R2. F80.";
    for (body, refused) in [
        (vec!["F100.", "/F150.", drill, "G80"], Some(5)),
        (vec!["F100.", "/G95 F0.1", "X3.", drill, "G80"], Some(6)),
        (
            vec!["F100.", "/G1 X1. F150.", "G0 X2.", drill, "G80"],
            Some(6),
        ),
        // Written again on a line that always runs.
        (vec!["/F150.", "F100.", drill, "G80"], None),
        (vec!["F100.", "/F150.", own, "X30.", "G80"], None),
        // The same feed.
        (vec!["F100.", "/F100.", drill, "G80"], None),
        (vec!["F100.", "/X5.", drill, "G80"], None),
    ] {
        let mut program = vec![HEAD, "G0 X0. Y0. Z10. S1000 M3"];
        program.extend(&body);
        for selection in [false, true] {
            // The selection starts at the cycle, with the skipped line above it.
            let at = program.iter().position(|line| line.starts_with("G81"));
            let at = at.expect("a cycle") + 1;
            let answer = expand(FANUC, &program, selection.then_some((at, program.len())));
            match refused {
                Some(line) => {
                    answer.refused(&[&format!("{} start-unknown", line)]);
                    let why = "the feed is not the same on every way";
                    assert!(answer.why().contains(why), "{}", answer.why());
                }
                None => assert_eq!(answer.findings(), [""; 0], "{:?}", body),
            }
        }
    }
}

#[test]
fn a_jump_back_to_a_block_number_brings_the_feed_it_has() {
    let drill = "G81 X5. Y5. Z-5. R2.";
    let head = [HEAD, "G0 X0. Y0. Z10. S1000 M3", "F100."];
    let back = "IF[#1LT3]GOTO100";
    for dialect in [FANUC, HAAS] {
        // `F100.` above the loop is the only feed.
        let mut program = head.to_vec();
        program.extend(["N100 G0 X3. Y3. Z10.", drill, "X10.", "G80", back, "M30"]);
        let answer = expand(dialect, &program, None);
        assert_eq!(answer.findings(), [""; 0], "{}", answer.payload.dump());
        // Another one is written in the loop, or can be.
        for feed in ["F150.", "/F150."] {
            let mut program = head.to_vec();
            program.extend(["N100 G0 X3. Y3. Z10.", drill, "G80", feed, back, "M30"]);
            expand(dialect, &program, None).refused(&["5 start-unknown"]);
        }
        // Another one between the jump and its block does not come back with it.
        let mut program = head.to_vec();
        program.extend(["F150.", "N100 G0 X3. Y3. Z10.", drill, "G80", "F100."]);
        program.extend([back, "M30"]);
        expand(dialect, &program, None).refused(&["6 start-unknown"]);
    }
}

/// An operation with the skip mark on every line leaves no cycle on, whether it runs or not.
#[test]
fn an_optional_operation_ends_its_cycle_in_both_positions_of_the_switch() {
    let on = "MCALL CYCLE81(10,0,2,-5)";
    let next = [on, "X20", "MCALL"];
    let select = |above: &[&str]| {
        let mut body = above.to_vec();
        body.extend(next);
        let program = below_a_sinumerik_head(&body);
        let first = program.len() - 2;
        (
            expand(SINUMERIK, &program, Some((first, program.len()))),
            format!("{} start-unknown", first),
        )
    };
    let start = "/MCALL CYCLE81(10,0,2,-5)";
    let (answer, _) = select(&["F100", start, "/X10", "/MCALL", "G0 X1 Y1 Z10"]);
    assert_eq!(answer.findings(), [""; 0], "{}", answer.payload.dump());
    for above in [
        // The level of the mark is another switch.
        vec!["F100", start, "/X10", "/1 MCALL", "G0 X1 Y1 Z10"],
        // The cycle is on without the switch.
        vec!["F100", on, "X10", "/MCALL", "G0 X1 Y1 Z10"],
        vec!["F100", on, start, "/X10", "/MCALL", "G0 X1 Y1 Z10"],
        // A jump over the start or the end of the operation.
        vec![
            "F100",
            "MCALL CYCLE81(10,0,2,-5)",
            "IF R1>0 GOTOF LAB1",
            "MCALL",
            start,
            "LAB1:",
            "/MCALL",
            "G0 X1 Y1 Z10",
        ],
    ] {
        let (answer, wanted) = select(&above);
        answer.refused(&[&wanted]);
    }
}

#[test]
fn a_mode_written_back_behind_a_cycle_has_to_be_the_same_on_every_way() {
    // `CYCLE85` names its feeds itself, and the control goes on with the feed before it.
    let ream = "CYCLE85(10,0,2,-15,,0.5,100,200)";
    for (body, wanted) in [
        (
            vec!["F100", "/F150", ream, "G1 X20"],
            vec!["6 start-unknown"],
        ),
        (vec!["F100", "/F150", ream, "G1 X20 F90"], vec![]),
        (vec!["F100", ream, "G1 X20"], vec![]),
        // The motion code.
        (vec!["/G1 X5 F200", ream, "X20"], vec!["5 start-unknown"]),
        (vec!["/G1 X5 F200", ream, "G0 X20"], vec![]),
    ] {
        let program = below_a_sinumerik_head(&body);
        let answer = expand(SINUMERIK, &program, None);
        if wanted.is_empty() {
            assert_eq!(answer.findings(), [""; 0], "{:?}", body);
        } else {
            answer.refused(&wanted);
        }
    }
}

#[test]
fn a_feed_that_two_ways_in_a_row_leave_open_is_written_and_not_taken_as_known() {
    // With both lines passed the feed is still F100: the hole has to write its own F150.
    let own = "G81 X26. Y26. Z-20. R2. F150.";
    for between in [
        vec!["/F150.", "/F150."],
        vec![
            "IF[#1EQ1]GOTO10",
            "F150.",
            "N10",
            "IF[#1EQ1]GOTO20",
            "F150.",
            "N20",
        ],
    ] {
        let mut program = vec![HEAD, "G0 X0. Y0. Z10. S1000 M3", "F100."];
        program.extend(&between);
        program.extend([own, "G80"]);
        let answer = expand(FANUC, &program, None);
        assert_eq!(answer.findings(), [""; 0], "{}", answer.payload.dump());
        assert!(
            answer.text().contains("G1 Z-20. F150."),
            "{}",
            answer.text()
        );
        // Without its own `F` it is refused.
        let last = program.len() - 2;
        program[last] = "G81 X26. Y26. Z-20. R2.";
        let wanted = format!("{} start-unknown", last + 1);
        expand(FANUC, &program, None).refused(&[&wanted]);
    }
}

// ---------------------------------------------------------------------------
// A `/` in the middle of a block (5c-48)
// ---------------------------------------------------------------------------

#[test]
fn a_slash_in_the_middle_of_a_block_is_refused() {
    let drill = "G81 X5. Y5. Z-5. R2. F100.";
    for (body, wanted) in [
        (vec![drill, "X10. /Y20.", "G80"], "4 block-skip"),
        (vec![drill, "X10. /2 Y20.", "G80"], "4 block-skip"),
        (vec!["G81 X5. Y5. /Z-5. R2. F100.", "G80"], "3 block-skip"),
        (vec![drill, "X10. /M8", "X30.", "G80"], "4 block-skip"),
        (vec![drill, "(A) /X10.", "G80"], "4 block-skip"),
        // With nothing behind it the slash skips nothing, and must not move to the start.
        (vec![drill, "X10. /", "X30.", "G80"], "4 block-skip"),
        (vec![drill, "X10. /2", "X30.", "G80"], "4 block-skip"),
        (
            vec!["G81 X5. Y5. Z-5. R2. F100. /(TEXT)", "G80"],
            "3 block-skip",
        ),
    ] {
        let mut program = vec![HEAD, "G0 X0. Y0. Z10. S1000 M3"];
        program.extend(&body);
        for dialect in [FANUC, HAAS] {
            let answer = expand(dialect, &program, None);
            answer.refused(&[wanted]);
            assert!(
                answer.why().contains("is not at the start of the block"),
                "{}",
                answer.why()
            );
        }
    }
    let on = "MCALL CYCLE81(10,0,2,-5)";
    for body in [
        vec![on, "X10 Y10", "X10 /Y20", "MCALL"],
        vec![on, "X10 Y10", "N10 /Y20", "MCALL"],
    ] {
        let program = below_a_sinumerik_head(&body);
        expand(SINUMERIK, &program, None).refused(&["6 block-skip"]);
    }
}

/// What stands behind the slash holds with the switch off only, like a line of its own: a cycle
/// that needs it is refused, also behind an `=`, until it is written again.
#[test]
fn what_stands_behind_a_slash_above_a_cycle_is_open_until_it_is_written_again() {
    let here = "G81 Z-5. R2. F100.";
    let no_feed = "G81 X5. Y5. Z-5. R2.";
    let drill = "G81 X5. Y5. Z-5. R2. F100.";
    for (line, cycle, again) in [
        ("G0 X3. /Y3.", here, "Y1."),
        ("X3. /F50.", no_feed, "F100."),
        ("#1=5 /F150.", no_feed, "F100."),
        ("X=5. /Z20.", drill, "Z10."),
        ("#101=1 /G91", drill, "G90"),
        ("IF[#1/2GT3]THEN #2=1 /Z20.", drill, "Z10."),
    ] {
        let program = [HEAD, "G0 X0. Y0. Z10. S1000 M3 F100.", line, cycle, "G80"];
        for dialect in [FANUC, HAAS] {
            expand(dialect, &program, None).refused(&["4 start-unknown"]);
            let mut written = program.to_vec();
            written.insert(3, again);
            let answer = expand(dialect, &written, None);
            assert_eq!(answer.findings(), [""; 0], "{} {}", dialect, line);
        }
    }
    for line in ["S1=500 /F300", "R1=5 /F300", "R1=R2/2 /F300"] {
        let cycle = "CYCLE82(10,0,2,-15,,0)";
        let program = below_a_sinumerik_head(&["F200", line, cycle, "X45"]);
        let at = format!("{} start-unknown", program.len() - 1);
        expand(SINUMERIK, &program, None).refused(&[&at]);
        let program = below_a_sinumerik_head(&[line, "F200", cycle, "X45"]);
        let answer = expand(SINUMERIK, &program, None);
        assert_eq!(answer.findings(), [""; 0], "{}", line);
    }
    // What stands before the slash always runs.
    let program = [HEAD, "G0 X3. Z20. F90. /Y3.", "Y1.", "G81 Z-5. R2.", "G80"];
    let answer = expand(FANUC, &program, None);
    assert_eq!(answer.findings(), [""; 0], "{}", answer.payload.dump());
    // The cycle above ends on both ways, or on one only.
    let above = |line| [HEAD, "G0 X0. Y0. Z10. S1000 M3", drill, line, drill, "G80"];
    let answer = expand(FANUC, &above("G80 /M88"), None);
    assert_eq!(answer.findings(), [""; 0]);
    expand(FANUC, &above("M88 /G80"), None).refused(&["4 block-skip", "5 start-unknown"]);
}

#[test]
fn a_slash_that_changes_no_written_move_is_no_reason_to_refuse() {
    let drill = "G81 X5. Y5. Z-5. R2. F100.";
    for line in [
        "G0 X3. /M8",
        "G0 X3. /",
        "G0 X3. /Y3.",
        "T1 /M6",
        "M8 /M88",
        "G0 Z20. F90. /M88",
        "G0 X[#1/2.] Y1.",
        "G0 X3. (A / B)",
        // Divisions.
        "#1=#2/3.",
        "#1=#2/#3",
        "GOTO#1/2",
        "IF[[#1/2]EQ1]GOTO5",
        "IF[#1EQ#2]THEN #3=#4/2",
        // Names.
        "O<A/B>",
        "%A/B",
        "M98 <A/B>",
        "M98 <//CNC_MEM/USER/A>",
        "M98 P<//CNC_MEM/USER/A>",
        "G65 <A/B> A1.",
    ] {
        let program = [
            HEAD,
            "G0 X0. Y0. Z10. S1000 M3",
            line,
            "N5 G90 G0 X1. Y1. Z10.",
            drill,
            "G80",
        ];
        for dialect in [FANUC, HAAS, BROTHER] {
            let answer = expand(dialect, &program, None);
            assert_eq!(answer.findings(), [""; 0], "{} {}", dialect, line);
        }
    }
    // Nothing is written on the line that ends the cycle, and what is written back behind a
    // cycle needs no place in a block that has it.
    for line in ["G80 /M9", "G80 G0 X9. F100. /M9", "G1 X9. F100. /"] {
        let program = [HEAD, "G0 X0. Y0. Z10. S1000 M3", drill, line, drill, "G80"];
        let answer = expand(FANUC, &program, None);
        assert_eq!(answer.findings(), [""; 0], "{}", line);
    }
}

#[test]
fn a_division_in_a_sinumerik_condition_is_no_block_skip() {
    for line in [
        "IF R1/2>3 GOTOF ENDE",
        "IF (R1/2)==3 GOTOF ENDE",
        "IF NOT (R1/2) GOTOF ENDE",
        "IF NOT R1 / 2 GOTOF ENDE",
        "IF R1/R2==R3 GOTOF ENDE",
        "CASE R1/2 OF 1 GOTOF ENDE",
        "GOTOF \"L\"<<R1/2",
        "WHEN $AA_IM[X]>5/2 DO M8",
        "R1=R2/SIN(30)",
        "%_N_A/B_MPF",
        "STOPRE /M8",
    ] {
        let program = below_a_sinumerik_head(&[
            line,
            "ENDE:",
            "G90 G0 X1 Y1 Z10 F200",
            "CYCLE81(10,0,2,-5)",
            "G0 X7",
        ]);
        let answer = expand(SINUMERIK, &program, None);
        assert_eq!(answer.findings(), [""; 0], "{}", line);
    }
    for (head, end) in [
        ("WHILE R1/2>3", "ENDWHILE"),
        ("WHILE R1<R2/2", "ENDWHILE"),
        ("REPEAT", "UNTIL R1/2>3"),
    ] {
        let program =
            below_a_sinumerik_head(&[head, "G0 X1 Y1 Z10 F200", "CYCLE81(10,0,2,-5)", end]);
        let answer = expand(SINUMERIK, &program, None);
        assert_eq!(answer.findings(), [""; 0], "{}", head);
    }
}

/// On the Heidenhain controls the mark belongs to the whole block: a `/` behind other words is
/// a division or text.
#[test]
fn a_heidenhain_block_has_no_skip_in_its_middle() {
    for line in [
        "* - OP 10 / 20",
        "* - D12 / FINISH",
        "FN 9: IF +Q1 EQU +Q2/2 GOTO LBL 9",
    ] {
        let program = [
            "BEGIN PGM T MM",
            "TOOL CALL 5 Z S2000 F300",
            "L Z+100 R0 FMAX M3",
            line,
            "L X+0 Y+0 Z+50 R0 FMAX",
            "CYCL DEF 200 DRILLING ~",
            "  Q200=2 ~",
            "  Q201=-20 ~",
            "  Q206=150 ~",
            "  Q202=50 ~",
            "  Q210=0 ~",
            "  Q203=+0 ~",
            "  Q204=50 ~",
            "  Q211=0",
            "L X+10 Y+10 R0 FMAX M99",
            "M30",
            "LBL 9",
            "END PGM T MM",
        ];
        let answer = expand("heidenhain-klartext", &program, None);
        // (The definition stays: a warning.)
        assert_eq!(answer.findings(), ["6 definition-kept"], "{}", line);
        assert!(answer.text().contains("L Z-20"), "{}", answer.text());
    }
}

#[test]
fn a_retraction_plane_below_the_safety_distance_is_refused_where_the_way_out_is_not_described() {
    // Reference plane 0, safety distance 2, retraction plane 1.
    for cycle in [
        "CYCLE85(1,0,2,-15,,0.5,100,100)",
        "CYCLE86(1,0,2,-15,,0.5,3,0,0,0,0)",
        "CYCLE86(1,0,2,-15,,0.5,3,1,0,0,0)",
        "CYCLE89(1,0,2,-15,,0.5)",
    ] {
        let program = below_a_sinumerik_head(&[cycle, "G0 X20"]);
        let answer = expand(SINUMERIK, &program, None);
        answer.refused(&["4 variant-unknown"]);
        assert!(
            answer
                .why()
                .contains("the retraction plane is below the safety distance"),
            "{}",
            answer.why()
        );
        // At the safety distance and above it nothing is open.
        for level in ["2", "10"] {
            let cycle = cycle.replacen("(1,", &format!("({},", level), 1);
            let program = below_a_sinumerik_head(&[&cycle, "G0 X20"]);
            let answer = expand(SINUMERIK, &program, None);
            assert_eq!(answer.findings(), [""; 0], "{}", cycle);
        }
    }
    // The other cycles leave the hole in one move to the retraction plane.
    for cycle in ["CYCLE81(1,0,2,-15)", "CYCLE82(1,0,2,-15,,0.5)"] {
        let program = below_a_sinumerik_head(&[cycle, "G0 X20"]);
        let answer = expand(SINUMERIK, &program, None);
        assert!(answer.text().contains("G0 Z1\n"), "{}", answer.text());
    }
}

// ---------------------------------------------------------------------------
// Extents, a pattern or a pocket without a plane code (5c-49)
// ---------------------------------------------------------------------------

#[test]
fn extents_lists_a_pattern_and_a_pocket_without_a_plane_code() {
    let start = "G90 G0 X0. Y0. Z10.";
    for body in [
        vec![start, "G70 I50. J0. L6"],
        vec![start, "G98 G81 Z-10. R2. F100. L0", "G70 I50. J0. L6"],
        vec![start, "G12 I20. F100."],
    ] {
        let wanted = format!("{} cycle", body.len());
        let listed = |program: &[&str]| run("extents", HAAS, &[], program, None).findings();
        assert!(listed(&body).contains(&wanted), "{:?}", body);
        // As with `G17`.
        let mut plane = body.clone();
        plane[0] = "G17 G90 G0 X0. Y0. Z10.";
        assert!(listed(&plane).contains(&wanted), "{:?}", plane);
    }
}

// ---------------------------------------------------------------------------
// A code gEdit does not know under a cycle (5c-51)
// ---------------------------------------------------------------------------

#[test]
fn a_hole_behind_an_unknown_g_code_is_refused_until_the_cycle_is_written_again() {
    let drill = "G81 X5. Y5. Z-5. R2. F100.";
    for dialect in [FANUC, HAAS] {
        for (body, refused) in [
            (vec!["G181", "X30.", "G80"], Some(5)),
            (vec!["G181", "M8", "X30.", "X40.", "G80"], Some(6)),
            (vec!["/G181", "X30.", "G80"], Some(5)),
            // A cycle, a cancel code or a motion code that gEdit knows follows.
            (vec!["G181", "G85 X30. Z-5. R2.", "X40.", "G80"], None),
            (vec!["G181", "G80", "X30."], None),
            (vec!["G181", "G0 X30.", "G80"], None),
            (vec!["G181", "G80", drill, "G80"], None),
            // No cycle is on, or the code is known, or it is an `M` code.
            (vec!["G80", "G181", drill, "G80"], None),
            (vec!["G4 P100", "X30.", "G80"], None),
            (vec!["G61", "X30.", "G80"], None),
            (vec!["M181", "X30.", "G80"], None),
        ] {
            let mut program = vec![HEAD, "G0 X0. Y0. Z10. S1000 M3", drill];
            program.extend(&body);
            let answer = expand(dialect, &program, None);
            match refused {
                Some(line) => {
                    answer.refused(&[&format!("{} call-form", line)]);
                    let why = "G181 on line 4 is not in the code database";
                    assert!(answer.why().contains(why), "{}", answer.why());
                }
                None => assert_eq!(answer.findings(), [""; 0], "{:?}", body),
            }
        }
    }
}

#[test]
fn a_level_or_a_mode_that_two_skipped_lines_in_a_row_write_is_not_known() {
    // The second line writes the same as the first: with both skipped neither holds.
    for (line, holds) in [
        ("/G0 Z20.", "G0 X4. Z15."),
        ("/G80 G0 Z20.", "G0 X4. Z15."),
        ("/G91", "G90 X4."),
        ("/G99", "G98 X4."),
    ] {
        let mut program = vec![
            HEAD,
            "G0 X0. Y0. Z10. S1000 M3",
            line,
            line,
            "X4.",
            "G85 X17. Y26. Z-8. R3. F150.",
            "G80",
        ];
        let refused = expand(FANUC, &program, None);
        assert!(
            refused.findings().contains(&"6 start-unknown".to_string()),
            "{line}: {}",
            refused.payload.dump()
        );
        // Until a line that always runs writes it.
        program[4] = holds;
        let answer = expand(FANUC, &program, None);
        assert_eq!(answer.findings(), [""; 0], "{}", answer.payload.dump());
    }
}

/// 5d-75: a hole whose position stands behind a variable is not written out, and neither is a cycle
/// below such a block that starts at the level it leaves.
#[test]
fn a_hole_behind_a_variable_is_refused() {
    let program = |line| {
        [
            HEAD,
            "G0 X0. Y0. Z10. S1000 M3",
            "G81 X3. Y8. Z-12. R2. F80.",
            line,
            "X20. Y5.",
            "G80",
        ]
    };
    for (line, word) in [
        ("#1=5 X10.", "X10."),
        ("#1=5 G81 X10. Z-5. R2. F80.", "G81"),
    ] {
        let program = program(line);
        let answer = expand(FANUC, &program, None);
        assert!(
            answer.findings().contains(&"4 call-form".to_string()),
            "{}",
            answer.payload.dump()
        );
        assert_eq!(
            answer
                .text()
                .split('\n')
                .filter(|text| *text == line)
                .count(),
            1
        );
        let why = format!("{word} stands behind a variable that this block sets");
        assert!(
            answer.payload.dump().contains(&why),
            "{}",
            answer.payload.dump()
        );
    }
    // The level the tool stands at in front of the cycle.
    let program = [
        HEAD,
        "G0 X0. Y0. Z10. S1000 M3",
        "#1=5 Z50.",
        "G81 X3. Y8. Z-12. R2. F80.",
        "G80",
    ];
    expand(FANUC, &program, None).refused(&["4 start-unknown"]);
}

// ---------------------------------------------------------------------------
// The points of a Klartext pattern are no moves (5c-59)
// ---------------------------------------------------------------------------

/// `axis min max` of the whole program in the Extents.
fn ranges(answer: &Answer) -> Vec<String> {
    let rows = answer.payload.get("rows").items();
    let rows = rows
        .iter()
        .filter(|row| row.get("scope").as_str() == Some("program"));
    let of = |row: &Json, key: &str| row.get(key).as_str().unwrap_or("").to_string();
    rows.map(|row| {
        let (min, max) = (of(row, "min"), of(row, "max"));
        format!("{} {} {}", of(row, "axisId"), min, max)
    })
    .collect()
}

/// The lines of a `CYCL DEF 200` that drills to `depth`.
fn cycle200(depth: &str) -> Vec<String> {
    let lines = [
        "CYCL DEF 200 DRILLING ~",
        "  Q200=2 ~",
        "  Q201=DEPTH ~",
        "  Q206=150 ~",
        "  Q202=20 ~",
        "  Q210=0 ~",
        "  Q203=+0 ~",
        "  Q204=50 ~",
        "  Q211=0",
    ];
    lines.map(|line| line.replace("DEPTH", depth)).to_vec()
}

const HOLE: &str = "L X+10 Y+10 R0 FMAX M99";
const UP: &str = "L Z+100 R0 FMAX";

const PATTERN: [&str; 1] = ["PATTERN DEF CIRC1 (X+200 Y+200 D80 START+45 NUM8 Z+0 )"];
const PATTERN_LINES: [&str; 3] = [
    "PATTERN DEF ~",
    "POS1 (X+170 Y+180 Z+0 ) ~",
    "POS2 (X+190 Y+180 Z-30 )",
];
/// The same as the control writes it, without a blank in front of the bracket.
const PATTERN_TIGHT: [&str; 1] = ["PATTERN DEF CIRC1 (X+200 Y+200 D80 START+45 NUM8 Z+0)"];
const PATTERN_TIGHT_LINES: [&str; 3] = [
    "PATTERN DEF ~",
    "POS1 (X+170 Y+180 Z+0) ~",
    "POS2 (X+190 Y+180 Z-30)",
];
const PATTERNS: [&[&str]; 4] = [
    &PATTERN,
    &PATTERN_LINES,
    &PATTERN_TIGHT,
    &PATTERN_TIGHT_LINES,
];

fn pattern_program(pattern: &[&str], between: &[&str]) -> Vec<String> {
    let mut program = vec![
        "BEGIN PGM T MM".to_string(),
        "TOOL CALL 5 Z S3000 F200".to_string(),
        "L Z+100 R0 FMAX M3".to_string(),
        "L X+5 Y+5 R0 FMAX".to_string(),
    ];
    program.extend(cycle200("-20"));
    let end = [UP, "L X+6 Y+5 R0 FMAX", "M30", "END PGM T MM"];
    let below = pattern.iter().chain(between).chain(&end);
    program.extend(below.map(|line| line.to_string()));
    program
}

#[test]
fn a_pattern_definition_is_no_move() {
    let drawn_from = |program: &[&str]| {
        let drawn = run("backplot", KLARTEXT, &[], program, None);
        drawn.payload.get("seg").dump()
    };
    for pattern in PATTERNS {
        let program = pattern_program(pattern, &[]);
        let program: Vec<&str> = program.iter().map(String::as_str).collect();
        let extents = run("extents", KLARTEXT, &[], &program, None);
        assert_eq!(ranges(&extents), ["X 5 6", "Y 5 5", "Z 100 100"]);
        assert_eq!(extents.findings(), [""; 0]);

        // The next move starts from where the tool stands: 1 mm away, not from the points.
        assert!(drawn_from(&program).contains("\"from\": [5, 5, 100]"));
        let far = time(KLARTEXT, &program, Json::Null).payload.dump();
        assert!(!far.contains("PATTERN DEF"), "{}", far);

        // A call at a written position behind it drills there.
        let program = pattern_program(pattern, &[UP, HOLE]);
        let program: Vec<&str> = program.iter().map(String::as_str).collect();
        let answer = expand(KLARTEXT, &program, None);
        assert_eq!(answer.findings().len(), 1, "{}", answer.why());
        assert!(answer.text().contains("L Z-20 F150"));
        assert!(answer.text().contains(pattern[0]));
    }
}

#[test]
fn a_cycle_called_on_a_pattern_leaves_the_tool_where_nobody_knows() {
    for pattern in PATTERNS {
        let program = pattern_program(pattern, &["CYCL CALL PAT FMAX"]);
        let program: Vec<&str> = program.iter().map(String::as_str).collect();
        let call = program.iter().position(|line| line.contains("PAT F"));
        let call = call.expect("the call") + 1;
        let extents = run("extents", KLARTEXT, &[], &program, None);
        assert_eq!(ranges(&extents), ["X 5 6", "Y 5 5", "Z 100 100"]);
        let row = format!("{} cycle", call);
        // The points, and the depth of the cycle.
        assert_eq!(extents.findings(), [row.clone(), row]);

        let timed = time(KLARTEXT, &program, Json::Null);
        for row in [
            format!("{} pattern", call),
            format!("{} position-unknown", call + 1),
        ] {
            assert!(timed.findings().contains(&row), "{:?}", timed.findings());
        }
        expand(KLARTEXT, &program, None).refused(&[&format!("{} call-form", call)]);

        // No move is drawn from the points or from where the tool stood before the call.
        let drawn = run("backplot", KLARTEXT, &[], &program, None);
        let lines = drawn.payload.get("seg").get("line").dump();
        assert!(!lines.contains(&(call + 1).to_string()), "{}", lines);
    }
}

#[test]
fn a_program_with_a_pattern_is_not_moved_turned_or_mirrored() {
    for pattern in PATTERNS {
        let program = pattern_program(pattern, &["CYCL CALL PAT FMAX"]);
        let program: Vec<&str> = program.iter().map(String::as_str).collect();
        let at = |text: &str| {
            let line = program.iter().position(|line| line.contains(text));
            line.expect("a line of the program") + 1
        };
        for (command, params) in [
            ("translate", vec![("dx", Json::from("10"))]),
            ("rotate", vec![("angle", Json::Int(90))]),
            ("mirror", vec![("about", Json::from("y-axis"))]),
        ] {
            let answer = run(command, KLARTEXT, &params, &program, None);
            assert_eq!(answer.text(), program.join("\n"), "{}", command);
            let (first, call) = (at("PATTERN DEF"), at("CALL PAT"));
            let named = |row: &String| {
                let line = row.split(' ').next().and_then(|line| line.parse().ok());
                line.is_some_and(|line: usize| (first..=call).contains(&line))
            };
            assert!(
                answer.findings().iter().any(named),
                "{:?}",
                answer.findings()
            );
        }
    }
}

/// A definition with a gap, or one that breaks off behind `~`: a line of the pattern stays one, and
/// a move behind it still counts.
#[test]
fn a_cut_pattern_definition_hides_no_move() {
    let gaps = [&["; the second point"][..], &[""][..], &[][..]];
    for (gap, end) in gaps.iter().flat_map(|gap| [(gap, ""), (gap, " ~")]) {
        let first = format!("POS1 (X+170 Y+180 Z+0 ){}", end);
        let mut lines = vec!["PATTERN DEF ~", &first];
        lines.extend(*gap);
        for (behind, reach) in [
            ("L X+30 Y+5 R0 FMAX", "X 5 30"),
            ("POS2 (X+190 Y+180 Z-30 )", "X 5 6"),
        ] {
            let mut lines = lines.clone();
            lines.push(behind);
            let program = pattern_program(&lines, &[]);
            let program: Vec<&str> = program.iter().map(String::as_str).collect();
            let extents = run("extents", KLARTEXT, &[], &program, None);
            let want = [reach, "Y 5 5", "Z 100 100"];
            assert_eq!(ranges(&extents), want, "{:?}", lines);
        }
    }
}

/// Two holes with a pattern between them: the `Z-1 )` of a point is no height of the tool.
#[test]
fn a_pattern_between_two_holes_leaves_the_height_known() {
    for point in ["Z-1 )", "Z-1)"] {
        let one = format!("PATTERN DEF POS1 (X+20 Y+30 {}", point);
        let first = format!("POS1 (X+20 Y+30 {} ~", point);
        let second = format!("POS2 (X+40 Y+30 {}", point);
        for pattern in [vec![one.as_str()], vec!["PATTERN DEF ~", &first, &second]] {
            let next = "L X+30 Y+30 R0 FMAX M99";
            let lines = [&[HOLE][..], &pattern, &[next]].concat();
            let program = pattern_program(&lines, &[]);
            let program: Vec<&str> = program.iter().map(String::as_str).collect();
            let answer = expand(KLARTEXT, &program, None);
            let text = answer.text();
            assert_eq!(text.matches("\nL Z-20").count(), 2, "{}", text);
            let extents = run("extents", KLARTEXT, &[], &program, None);
            assert_eq!(ranges(&extents), ["X 5 30", "Y 5 30", "Z -20 100"]);
            assert_eq!(extents.findings(), [""; 0]);
        }
    }
}

/// Behind the call on a pattern nobody knows where the tool stands: a selection that starts there
/// is not turned or mirrored.
#[test]
fn a_selection_behind_a_call_on_a_pattern_is_refused() {
    for pattern in PATTERNS {
        let below = ["CYCL CALL PAT FMAX M3", "L Z-5 F100", "L X+30 Y+30"];
        let program = pattern_program(pattern, &below);
        let program: Vec<&str> = program.iter().map(String::as_str).collect();
        let call = program.iter().position(|line| line.contains("CALL PAT"));
        let call = call.expect("the call") + 1;
        for (command, param) in [
            ("rotate", ("angle", Json::Int(90))),
            ("mirror", ("about", Json::from("y-axis"))),
        ] {
            let selection = Some((call + 1, call + 2));
            let answer = run(command, KLARTEXT, &[param], &program, selection);
            answer.refused(&[&format!("{} selection-start", call + 1)]);
        }
    }
}

fn broken_point_program(pattern: [&'static str; 2]) -> Vec<&'static str> {
    let mut lines = vec!["BEGIN PGM T MM", "TOOL CALL 5 Z S3000 F200"];
    lines.extend(["L Z+100 R0 FMAX M3", "L X+5 Y+2 R0 FMAX"]);
    lines.extend(pattern);
    lines.extend(["L X+50 F100", "L X+50 Y+40", "L Z+100 R0 FMAX"]);
    lines.extend(["M30", "END PGM T MM"]);
    lines
}

/// A point that goes on in the next line (`POS2 (X+15 ~`, `Y+3)`) is no place of the tool either:
/// what starts behind the pattern starts where the tool stood in front of it.
#[test]
fn a_point_broken_over_two_lines_is_no_start_of_a_selection() {
    let plain = broken_point_program(["; one", "; two"]);
    for pattern in [
        ["PATTERN DEF POS1 (X+25 Y+33.5 ) POS2 (X+15 ~", "Y+3 )"],
        ["PATTERN DEF POS1 (X+25 Y+33.5) POS2 (X+15 ~", "Y+3)"],
        ["PATTERN DEF POS1 (X+25 Y+33.5 ) POS2 (X+15 ~", "Y+3 Z+0 )"],
    ] {
        let program = broken_point_program(pattern);
        let extents = run("extents", KLARTEXT, &[], &program, None);
        assert_eq!(ranges(&extents), ["X 5 50", "Y 2 40", "Z 100 100"]);
        for (command, param) in [
            ("rotate", ("angle", Json::Int(90))),
            ("mirror", ("about", Json::from("y-axis"))),
            ("translate", ("dx", Json::from("1"))),
        ] {
            let param = [param];
            let answer = run(command, KLARTEXT, &param, &program, Some((7, 8)));
            let want = run(command, KLARTEXT, &param, &plain, Some((7, 8)));
            assert_eq!(answer.text(), want.text(), "{} {:?}", command, pattern);
            assert_ne!(answer.text(), answer.before, "{} {:?}", command, pattern);
            assert_eq!(
                answer.findings(),
                want.findings(),
                "{} {:?}",
                command,
                pattern
            );
            if command == "rotate" {
                answer.wrote(&["L X-2 Y+50 F100", "L X-40 Y+50"]);
            }
        }
    }
}
