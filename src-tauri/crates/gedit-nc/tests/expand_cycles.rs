//! Expand Drilling Cycles: what it writes out, and the borders where it refuses, in the shipped
//! dialects. Each border is a case the manuals do not settle, or one where the written moves
//! would not do on the control what the cycle did.
//!
//! The context is the resolved profile, code database and machine defaults of the dialect,
//! as the app hands them over.

use std::path::{Path, PathBuf};

use gedit_nc::commands;
use gedit_nc::json::{Json, Obj};

const FANUC: &str = "fanuc-gcode";
const BROTHER: &str = "brother";
const HAAS: &str = "haas";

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
    let outcome = commands::run(command, &context, &input).expect("a command");
    assert_eq!((outcome.code, outcome.stderr.as_str()), (0, ""));
    Answer {
        before: input.join("\n"),
        payload: Json::parse(&outcome.stdout).expect("a JSON answer"),
    }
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
    let answer = expand(BROTHER, &one_hole("G83 X5. Y5. Z-10. R2. Q-5. F100."), None);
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
