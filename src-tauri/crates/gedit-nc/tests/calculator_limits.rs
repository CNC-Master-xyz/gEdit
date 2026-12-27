//! The spindle power, torque and efficiency of a machine's limits block are read by the app's
//! calculator only. A block that holds nothing else counts as no block: no command may report
//! a top speed or a travel as not set because of it. Beside a top speed or a travel they change
//! nothing.

use std::path::PathBuf;

use gedit_nc::json::Json;
use gedit_nc::{commands, cycles, script};

/// Blocks with the calculator's members and nothing about speeds or travel.
const CALCULATOR_ONLY: [&str; 6] = [
    r#"{"spindlePower": 11}"#,
    r#"{"spindleTorque": 95}"#,
    r#"{"efficiency": 80}"#,
    r#"{"spindlePower": 11, "spindleTorque": 95, "efficiency": 80}"#,
    r#"{"units": "mm", "spindlePower": 11}"#,
    r#"{"units": "inch", "spindlePower": 0, "efficiency": "much"}"#,
];

fn parse(text: &str) -> Json {
    Json::parse(text).unwrap_or_else(|e| panic!("{text}: {e}"))
}

fn load(path: &str) -> Json {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/fixtures")
        .join(path);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    parse(&text)
}

/// The answer of a command for a program on the Fanuc defaults, with the limits block
/// `limits` (JSON text) in the machine, or none.
fn answer(command: &str, limits: Option<&str>) -> String {
    let effective = load("resolved/effective/fanuc-gcode/defaults.json");
    let codes = load("resolved/codes/fanuc.json");
    let machine = effective.get("machine").dump();
    assert!(machine.starts_with('{') && machine.len() > 2, "{machine}");
    let limits = limits.map_or(String::new(), |block| format!(r#""limits": {block}, "#));
    let context = format!(
        r#"{{"contract": 2, "input": {{"scope": "document", "startLine": 1}}, "params": {{}}, "profile": {}, "codes": {}, "machine": {{{limits}{}}}"#,
        effective.get("profile").dump(),
        codes.get("codes").dump(),
        &machine[1..]
    );
    let context = script::parse_context(&context).expect("a context");
    let lines = script::split_input("%\nO1000\nG21 G90\nG97 S800 M3\nG53 X-500.\nM30\n%\n");
    let outcome = commands::run(command, &context, &lines).expect("the command");
    assert_eq!(outcome.code, 0, "{}", outcome.stderr);
    outcome.stdout
}

/// The check ids of the rows of Program checks that are about the machine's limits.
fn limit_checks(limits: &str) -> Vec<String> {
    let report = parse(&answer("program_checks", Some(limits)));
    let rows = report.get("rows").items();
    rows.iter()
        .filter_map(|row| row.get("checkId").as_str())
        .filter(|id| matches!(*id, "speedLimit" | "travelLimit"))
        .map(str::to_string)
        .collect()
}

#[test]
fn a_block_for_the_calculator_alone_counts_as_no_block() {
    for block in CALCULATOR_ONLY {
        let context = parse(&format!(r#"{{"machine": {{"limits": {block}}}}}"#));
        assert!(cycles::machine_limits(&context).is_none(), "{block}");
    }
    // Every other block is one, as before: also an odd one.
    for block in [
        r#"{"units": "mm"}"#,
        r#"{"spindle": {}}"#,
        r#"{"spindle": {"main": 6000}, "spindlePower": 11}"#,
        r#"{"units": "mm", "travel": {}, "efficiency": 80}"#,
        r#"{"spindlePower": 11, "other": 1}"#,
    ] {
        let context = parse(&format!(r#"{{"machine": {{"limits": {block}}}}}"#));
        assert!(cycles::machine_limits(&context).is_some(), "{block}");
    }
}

#[test]
fn a_block_for_the_calculator_alone_changes_nothing_in_program_checks_and_the_time() {
    for command in ["program_checks", "time_estimate"] {
        let without = answer(command, None);
        for block in CALCULATOR_ONLY {
            assert_eq!(answer(command, Some(block)), without, "{command}, {block}");
        }
    }
}

#[test]
fn beside_a_top_speed_or_a_travel_the_three_change_nothing() {
    let pairs = [
        (
            r#"{"spindle": {"main": 500}}"#,
            r#"{"spindle": {"main": 500}, "spindlePower": 11, "spindleTorque": 95, "efficiency": 80}"#,
        ),
        (
            r#"{"units": "mm", "travel": {"X": {"min": -100, "max": 0}}}"#,
            r#"{"units": "mm", "travel": {"X": {"min": -100, "max": 0}}, "spindlePower": 11}"#,
        ),
    ];
    for (plain, with) in pairs {
        // Both blocks give findings or notes, so the comparison holds something.
        assert!(!limit_checks(plain).is_empty(), "{plain}");
        for command in ["program_checks", "time_estimate"] {
            assert_eq!(
                answer(command, Some(with)),
                answer(command, Some(plain)),
                "{command}, {with}"
            );
        }
    }
}
