//! The places where the order of the keys of a data object decides a result.
//!
//! The crate reads JSON in file order (`json`, like Python's `dict`). The app gives a built-in
//! command and the Backplot the context text as the webview wrote it, and the tests give the
//! fixtures' text, so both read the same order. No shipped data hits these places; the tests
//! state which entry wins, so a change of the rule is a decision and not an accident.
//!
//! - `addresses.arcDirectionWords`: the **first** entry wins, for two words with one direction
//!   and for two keys that differ only in case.
//! - `addresses.feedUnitWords` (`machine::number_class_of`): of two keys that differ only in
//!   case, the **last** wins.
//! - `machine.limits.spindle` and `machine.limits.travel` (`program_checks`): of two keys that
//!   differ only in case, the **last** wins.
//! - A key that is in the text two times is one key: the last value, at the place of the first.

use std::path::PathBuf;

use gedit_nc::json::Json;
use gedit_nc::{commands, machine, modal, script};

fn parse(text: &str) -> Json {
    Json::parse(text).unwrap_or_else(|e| panic!("{text}: {e}"))
}

fn pairs(words: &[(String, String)]) -> Vec<(&str, &str)> {
    words
        .iter()
        .map(|(word, direction)| (word.as_str(), direction.as_str()))
        .collect()
}

// -- addresses.arcDirectionWords ------------------------------------------------

fn arc_words(words: &str) -> Vec<(String, String)> {
    let profile = parse(&format!(
        r#"{{"addresses": {{"arcDirectionWords": {words}}}}}"#
    ));
    modal::arc_direction_words_of(&profile)
}

#[test]
fn of_two_arc_direction_words_for_one_direction_the_first_wins() {
    assert_eq!(
        pairs(&arc_words(r#"{"DR+": "ccw", "DX+": "ccw", "DR-": "cw"}"#)),
        [("DR+", "ccw"), ("DR-", "cw")]
    );
    assert_eq!(
        pairs(&arc_words(r#"{"DX+": "ccw", "DR+": "ccw", "DR-": "cw"}"#)),
        [("DX+", "ccw"), ("DR-", "cw")]
    );
}

#[test]
fn of_two_arc_direction_words_that_differ_only_in_case_the_first_wins() {
    assert_eq!(
        pairs(&arc_words(r#"{"dr+": "ccw", "DR+": "cw"}"#)),
        [("DR+", "ccw")]
    );
    assert_eq!(
        pairs(&arc_words(r#"{"DR+": "cw", "dr+": "ccw"}"#)),
        [("DR+", "cw")]
    );
}

#[test]
fn an_arc_direction_word_given_two_times_is_one_key_with_the_last_value() {
    assert_eq!(
        pairs(&arc_words(r#"{"DR+": "ccw", "DR-": "cw", "DR+": "cw"}"#)),
        [("DR+", "cw")]
    );
    assert_eq!(
        pairs(&arc_words(r#"{"DR+": "cw", "DR-": "ccw", "DR+": "ccw"}"#)),
        [("DR+", "ccw")]
    );
}

// -- addresses.feedUnitWords ------------------------------------------------------

/// The class of the word `FU` with no code in the block, where the profile's
/// `feedUnitWords` are `words` and the unit in force is per minute.
fn class_of_fu(words: &str) -> Option<String> {
    let profile = parse(&format!(r#"{{"addresses": {{"feedUnitWords": {words}}}}}"#));
    machine::number_class_of("FU", &profile, "per-minute", &[], false, &[], None)
}

#[test]
fn of_two_feed_unit_words_that_differ_only_in_case_the_last_wins() {
    assert_eq!(
        class_of_fu(r#"{"fu": "per-minute", "FU": "per-rev"}"#).as_deref(),
        Some("feedPerRev")
    );
    assert_eq!(
        class_of_fu(r#"{"FU": "per-rev", "fu": "per-minute"}"#).as_deref(),
        Some("feedPerMin")
    );
}

// -- machine.limits (program checks) ----------------------------------------------

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../tests/fixtures")
}

fn load(path: &str) -> Json {
    let path = fixtures().join(path);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    parse(&text)
}

/// The rows of the program checks for `program` on the Fanuc defaults, with the limits block
/// `limits` (JSON text) in the machine.
fn program_check_rows(limits: &str, program: &str) -> Vec<Json> {
    let effective = load("resolved/effective/fanuc-gcode/defaults.json");
    let codes = load("resolved/codes/fanuc.json");
    let machine = effective.get("machine").dump();
    assert!(machine.starts_with('{') && machine.len() > 2, "{machine}");
    let context = format!(
        r#"{{"contract": 2, "input": {{"scope": "document", "startLine": 1}}, "params": {{}}, "profile": {}, "codes": {}, "machine": {{"limits": {limits}, {}}}"#,
        effective.get("profile").dump(),
        codes.get("codes").dump(),
        &machine[1..]
    );
    let context = script::parse_context(&context).expect("a context");
    let lines = script::split_input(program);
    let outcome = commands::run("program_checks", &context, &lines).expect("the command");
    assert_eq!(outcome.code, 0, "{}", outcome.stderr);
    let report = parse(&outcome.stdout);
    report.get("rows").items().to_vec()
}

fn messages_of(rows: &[Json], check: &str) -> Vec<String> {
    rows.iter()
        .filter(|row| row.get("checkId").as_str() == Some(check))
        .map(|row| row.get("message").as_str().unwrap_or_default().to_string())
        .collect()
}

const SPEED_PROGRAM: &str = "%\nO1000\nG21 G90\nS800 M3\nM30\n%\n";

#[test]
fn of_two_spindle_limits_that_differ_only_in_case_the_last_wins() {
    // `s` then `S`: the limit is 500, and S800 is above it.
    let rows = program_check_rows(r#"{"spindle": {"s": 1000, "S": 500}}"#, SPEED_PROGRAM);
    let found = messages_of(&rows, "speedLimit");
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("500 rpm"), "{found:?}");
    // `S` then `s`: the limit is 1000, and S800 is below it.
    let rows = program_check_rows(r#"{"spindle": {"S": 500, "s": 1000}}"#, SPEED_PROGRAM);
    assert_eq!(messages_of(&rows, "speedLimit"), Vec::<String>::new());
}

const TRAVEL_PROGRAM: &str = "%\nO1000\nG21 G90\nG53 X-500.\nM30\n%\n";

#[test]
fn of_two_travel_limits_that_differ_only_in_case_the_last_wins() {
    // `X` then `x`: X travels -100 to 0, and G53 X-500. is outside.
    let narrow_last = r#"{"units": "mm", "travel": {"X": {"min": -800, "max": 0}, "x": {"min": -100, "max": 0}}}"#;
    let found = messages_of(
        &program_check_rows(narrow_last, TRAVEL_PROGRAM),
        "travelLimit",
    );
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("X -100 to 0 mm"), "{found:?}");
    // `x` then `X`: X travels -800 to 0, and G53 X-500. is inside.
    let wide_last = r#"{"units": "mm", "travel": {"x": {"min": -100, "max": 0}, "X": {"min": -800, "max": 0}}}"#;
    assert_eq!(
        messages_of(
            &program_check_rows(wide_last, TRAVEL_PROGRAM),
            "travelLimit"
        ),
        Vec::<String>::new()
    );
}
