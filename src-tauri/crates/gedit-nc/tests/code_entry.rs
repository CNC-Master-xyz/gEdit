//! The code entry (`gedit_nc::code_entry`): every data mark the commands read, present, absent
//! and written with an odd JSON type, and the code database read once.

use gedit_nc::code_entry::{CodeEntries, CodeEntry, Sets};
use gedit_nc::json::Json;

fn json(text: &str) -> Json {
    Json::parse(text).expect("test JSON")
}

/// Values of every JSON type that are not `true`, the false ones of Python first.
const NOT_TRUE: [&str; 11] = [
    "null",
    "false",
    "0",
    "0.0",
    "\"\"",
    "[]",
    "{}",
    "1",
    "\"yes\"",
    "[1]",
    "{\"a\": 1}",
];

// -- sets ---------------------------------------------------------------------------

#[test]
fn sets_is_the_object_or_nothing() {
    let entry = json(r#"{"code": "G1", "sets": {"motion": "feed", "plane": null}}"#);
    let sets = CodeEntry::read(&entry).sets;
    assert!(sets.is_some());
    assert!(sets.truthy());
    assert_eq!(sets.text("motion"), Some("feed"));
    assert_eq!(sets.get("motion"), &Json::from("feed"));
    assert!(sets.get("cycle").is_null());
    assert!(sets.has("plane"), "a member written as null is there");
    assert!(sets.get("plane").is_null());
    assert!(!sets.has("cycle"));
}

#[test]
fn sets_absent_or_not_an_object_reads_as_nothing() {
    for written in [
        r#"{"code": "G1"}"#,
        r#"{"code": "G1", "sets": null}"#,
        r#"{"code": "G1", "sets": "motion"}"#,
        r#"{"code": "G1", "sets": ["motion"]}"#,
        r#"{"code": "G1", "sets": 1}"#,
        r#"{"code": "G1", "sets": true}"#,
        r#""G1""#,
        "null",
    ] {
        let entry = json(written);
        let sets = CodeEntry::read(&entry).sets;
        assert!(!sets.is_some(), "{}", written);
        assert!(!sets.truthy(), "{}", written);
        assert!(sets.get("motion").is_null(), "{}", written);
        assert!(!sets.has("motion"), "{}", written);
        assert_eq!(sets.text("motion"), None, "{}", written);
    }
    assert!(!Sets::default().is_some());
}

#[test]
fn an_empty_sets_is_there_and_false() {
    let entry = json(r#"{"code": "G1", "sets": {}}"#);
    let sets = CodeEntry::read(&entry).sets;
    assert!(sets.is_some());
    assert!(!sets.truthy());
}

#[test]
fn a_member_of_sets_that_is_no_text_is_no_text() {
    let entry = json(r#"{"sets": {"cycle": 1, "motion": ["feed"], "path": {"arc": true}}}"#);
    let sets = CodeEntry::read(&entry).sets;
    for member in ["cycle", "motion", "path"] {
        assert_eq!(sets.text(member), None, "{}", member);
        assert!(!sets.get(member).is_null(), "{}", member);
    }
}

#[test]
fn speed_limit_bound_needs_a_speed_limit_of_true() {
    let bound = |text: &str| Sets::of(&json(text)).speed_limit_bound();
    assert_eq!(bound(r#"{"sets": {"speedLimit": true}}"#), Some("upper"));
    assert_eq!(
        bound(r#"{"sets": {"speedLimit": true, "speedLimitBound": "lower"}}"#),
        Some("lower")
    );
    assert_eq!(
        bound(r#"{"sets": {"speedLimit": true, "speedLimitBound": "LOWER"}}"#),
        Some("upper")
    );
    for odd in NOT_TRUE {
        let text = format!(
            r#"{{"sets": {{"speedLimit": {}, "speedLimitBound": "lower"}}}}"#,
            odd
        );
        assert_eq!(bound(&text), None, "{}", odd);
    }
    assert_eq!(bound(r#"{"sets": {}}"#), None);
}

#[test]
fn tcp_is_on_or_off() {
    let tcp = |text: &str| Sets::of(&json(text)).tcp().map(str::to_string);
    assert_eq!(tcp(r#"{"sets": {"tcp": "on"}}"#).as_deref(), Some("on"));
    assert_eq!(tcp(r#"{"sets": {"tcp": "off"}}"#).as_deref(), Some("off"));
    for odd in [r#""ON""#, "true", "1", "null", r#"["on"]"#] {
        assert_eq!(
            tcp(&format!(r#"{{"sets": {{"tcp": {}}}}}"#, odd)),
            None,
            "{}",
            odd
        );
    }
    assert_eq!(tcp("{}"), None);
}

#[test]
fn arc_direction_needs_an_arc() {
    let direction = |text: &str| Sets::of(&json(text)).arc_direction().map(str::to_string);
    assert_eq!(
        direction(r#"{"sets": {"path": "arc", "arcDirection": "cw"}}"#).as_deref(),
        Some("cw")
    );
    assert_eq!(
        direction(r#"{"sets": {"path": "arc", "arcDirection": "ccw"}}"#).as_deref(),
        Some("ccw")
    );
    assert_eq!(direction(r#"{"sets": {"arcDirection": "cw"}}"#), None);
    assert_eq!(
        direction(r#"{"sets": {"path": "cycle", "arcDirection": "cw"}}"#),
        None
    );
    assert_eq!(
        direction(r#"{"sets": {"path": "arc", "arcDirection": "CW"}}"#),
        None
    );
    assert_eq!(
        direction(r#"{"sets": {"path": "arc", "arcDirection": 1}}"#),
        None
    );
    assert_eq!(direction(r#"{"sets": {"path": "arc"}}"#), None);
}

#[test]
fn comp_side_needs_a_compensation_that_is_on() {
    let side = |text: &str| Sets::of(&json(text)).comp_side().map(str::to_string);
    assert_eq!(
        side(r#"{"sets": {"radiusComp": "on", "compSide": "left"}}"#).as_deref(),
        Some("left")
    );
    assert_eq!(
        side(r#"{"sets": {"radiusComp": "on", "compSide": "right"}}"#).as_deref(),
        Some("right")
    );
    assert_eq!(
        side(r#"{"sets": {"radiusComp": "off", "compSide": "left"}}"#),
        None
    );
    assert_eq!(side(r#"{"sets": {"compSide": "left"}}"#), None);
    assert_eq!(
        side(r#"{"sets": {"radiusComp": "on", "compSide": "middle"}}"#),
        None
    );
    assert_eq!(
        side(r#"{"sets": {"radiusComp": "on", "compSide": true}}"#),
        None
    );
}

// -- call ---------------------------------------------------------------------------

#[test]
fn call_counts_only_when_true() {
    assert!(CodeEntry::read(&json(r#"{"code": "M98", "call": true}"#)).call);
    assert!(!CodeEntry::read(&json(r#"{"code": "M98"}"#)).call);
    for odd in NOT_TRUE {
        let entry = json(&format!(r#"{{"code": "M98", "call": {}}}"#, odd));
        assert!(!CodeEntry::read(&entry).call, "{}", odd);
    }
}

// -- the database -------------------------------------------------------------------

#[test]
fn the_database_is_read_once_in_its_order() {
    let codes = json(
        r#"[{"code": "G0", "sets": {"motion": "rapid"}}, "odd", {"code": "M98", "call": true}]"#,
    );
    let entries = CodeEntries::read(codes.items());
    assert_eq!(entries.len(), 3);
    assert_eq!(entries.json().len(), 3);
    assert_eq!(entries[0].sets.text("motion"), Some("rapid"));
    assert!(!entries[1].sets.is_some());
    assert!(entries[2].call);
    assert!(std::ptr::eq(entries[2].json, &codes.items()[2]));
}

#[test]
fn an_entry_of_the_database_is_found_by_its_place() {
    let codes = json(r#"[{"code": "G0"}, {"code": "M98", "call": true}]"#);
    let entries = CodeEntries::read(codes.items());
    let own = &codes.items()[1];
    assert_eq!(entries.place_of(own), Some(1));
    assert!(entries.of(own).call);
    assert!(std::ptr::eq(entries.of(own).json, own));
}

#[test]
fn an_equal_entry_from_elsewhere_is_read_on_the_spot() {
    let codes = json(r#"[{"code": "M98", "call": true}]"#);
    let entries = CodeEntries::read(codes.items());
    let lent = json(r#"{"code": "M98", "call": true}"#);
    assert_eq!(entries.place_of(&lent), None);
    assert!(entries.of(&lent).call);
    let other = json(r#"{"code": "M98"}"#);
    assert!(!entries.of(&other).call);
    let inside = codes.items()[0].get("code");
    assert_eq!(
        entries.place_of(inside),
        None,
        "a member of an entry is no entry"
    );
}

#[test]
fn no_database_reads_as_none() {
    let entries = CodeEntries::read(&[]);
    assert!(entries.is_empty());
    assert!(!entries.of(&json(r#"{"call": false}"#)).call);
}
