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

// -- the flags ----------------------------------------------------------------------

/// Reads `{"<member>": <value>}`.
fn with(member: &str, value: &str) -> Json {
    json(&format!(r#"{{"code": "G1", "{}": {}}}"#, member, value))
}

/// A flag of a code entry.
type Flag = fn(&CodeEntry) -> bool;

#[test]
fn every_flag_counts_only_when_true() {
    let flags: [(&str, Flag); 7] = [
        ("modal", |read| read.modal),
        ("wordsAreData", |read| read.words_are_data),
        ("fNotFeed", |read| read.f_not_feed),
        ("pitchFeed", |read| read.pitch_feed),
        ("pitchFeedAmbiguous", |read| read.pitch_feed_ambiguous),
        ("tapping", |read| read.tapping),
        ("tappingElsewhere", |read| read.tapping_elsewhere),
    ];
    for (member, flag) in flags {
        assert!(flag(&CodeEntry::read(&with(member, "true"))), "{}", member);
        assert!(
            !flag(&CodeEntry::read(&json(r#"{"code": "G1"}"#))),
            "{}",
            member
        );
        for odd in NOT_TRUE {
            assert!(
                !flag(&CodeEntry::read(&with(member, odd))),
                "{} {}",
                member,
                odd
            );
        }
    }
}

/// Python's falsy values, then truthy ones of every type.
const FALSY: [&str; 7] = ["null", "false", "0", "0.0", "\"\"", "[]", "{}"];
const TRUTHY: [&str; 7] = ["true", "1", "-1", "0.5", "\"no\"", "[0]", "{\"a\": null}"];

#[test]
fn json_truth_is_pythons() {
    for value in FALSY {
        assert!(!json(value).truthy(), "{}", value);
    }
    for value in TRUTHY {
        assert!(json(value).truthy(), "{}", value);
    }
    assert!(!Json::Float(-0.0).truthy());
}

#[test]
fn the_truthy_variants_follow_pythons_truth() {
    for value in FALSY {
        let entry = with("tapping", value);
        let read = CodeEntry::read(&entry);
        assert!(!read.tapping_truthy && !read.threads_truthy, "{}", value);
        assert!(
            !CodeEntry::read(&with("axisWords", value)).axis_words_truthy,
            "{}",
            value
        );
    }
    for value in TRUTHY {
        assert!(
            CodeEntry::read(&with("tapping", value)).tapping_truthy,
            "{}",
            value
        );
        for member in ["pitchFeed", "tapping", "pitchFeedAmbiguous"] {
            assert!(
                CodeEntry::read(&with(member, value)).threads_truthy,
                "{} {}",
                member,
                value
            );
        }
        assert!(
            CodeEntry::read(&with("axisWords", value)).axis_words_truthy,
            "{}",
            value
        );
    }
    // The two readings part where the database writes a flag as no boolean.
    let entry = with("pitchFeed", "1");
    let read = CodeEntry::read(&entry);
    assert!(read.threads_truthy && !read.pitch_feed);
}

#[test]
fn axis_words_are_data_machine_or_none() {
    let words = |text: &str| CodeEntry::read(&json(text)).axis_words.map(str::to_string);
    assert_eq!(words(r#"{"axisWords": "data"}"#).as_deref(), Some("data"));
    assert_eq!(
        words(r#"{"axisWords": "machine"}"#).as_deref(),
        Some("machine")
    );
    assert_eq!(
        words(r#"{"wordsAreData": true, "axisWords": "machine"}"#).as_deref(),
        Some("data")
    );
    assert_eq!(words(r#"{"wordsAreData": true}"#).as_deref(), Some("data"));
    for odd in [
        r#""DATA""#,
        r#""other""#,
        "true",
        "1",
        "null",
        r#"["data"]"#,
    ] {
        assert_eq!(
            words(&format!(r#"{{"axisWords": {}}}"#, odd)),
            None,
            "{}",
            odd
        );
    }
    assert_eq!(
        words(r#"{"wordsAreData": 1, "axisWords": "machine"}"#).as_deref(),
        Some("machine")
    );
    let lent = json(r#"{"axisWords": "machine"}"#);
    assert_eq!(gedit_nc::code_entry::axis_words_of(&lent), Some("machine"));
}

// -- the program number and the parameters ------------------------------------------

#[test]
fn program_number_is_the_first_object_parameter_that_holds_one() {
    let entry = json(
        r#"{"code": "M98", "params": ["P", {"address": "L"}, {"address": "P", "programNumber": "plain"},
            {"address": "Q", "programNumber": "packed"}]}"#,
    );
    let read = CodeEntry::read(&entry);
    assert_eq!(
        read.program_number.map(|p| p.get("address")),
        Some(&Json::from("P"))
    );
    assert!(read.program_number_addressed);
    for odd in FALSY {
        let text = format!(
            r#"{{"params": [{{"address": "P", "programNumber": {}}}]}}"#,
            odd
        );
        let entry = json(&text);
        let read = CodeEntry::read(&entry);
        assert!(
            read.program_number.is_none() && !read.program_number_addressed,
            "{}",
            odd
        );
    }
    for value in TRUTHY {
        let text = format!(
            r#"{{"params": [{{"address": "P", "programNumber": {}}}]}}"#,
            value
        );
        assert!(
            CodeEntry::read(&json(&text)).program_number.is_some(),
            "{}",
            value
        );
    }
    assert!(CodeEntry::read(&json(r#"{"params": "P"}"#))
        .program_number
        .is_none());
    assert!(CodeEntry::read(&json(r#"{"code": "M98"}"#))
        .program_number
        .is_none());
}

#[test]
fn the_addressed_program_number_needs_a_text_address() {
    let entry = json(
        r#"{"params": [{"programNumber": "plain"}, {"address": 1, "programNumber": "plain"}]}"#,
    );
    let read = CodeEntry::read(&entry);
    assert!(read.program_number.is_some());
    assert!(!read.program_number_addressed);
}

#[test]
fn the_parameters_are_objects_and_the_addressed_ones_have_a_text_address() {
    let entry =
        json(r#"{"params": [{"address": "P"}, "Q", null, {"label": "x"}, {"address": 2}]}"#);
    let read = CodeEntry::read(&entry);
    assert_eq!(read.params().count(), 3);
    assert_eq!(read.addressed_params().count(), 1);
    assert_eq!(
        gedit_nc::code_entry::params_of(&json(r#"{"params": {"a": 1}}"#)).count(),
        0
    );
}

// -- the expansion schema -----------------------------------------------------------

#[test]
fn expand_is_a_schema_object_with_a_member() {
    let read = |text: &str| CodeEntry::read(&json(text)).expand.is_some();
    assert!(read(r#"{"expand": {"by": "P", "cases": {}}}"#));
    assert!(read(r#"{"expand": {"moves": []}}"#));
    for odd in [
        "{}",
        "null",
        "true",
        "1",
        r#""schema""#,
        r#"[{"moves": []}]"#,
    ] {
        assert!(!read(&format!(r#"{{"expand": {}}}"#, odd)), "{}", odd);
    }
    assert!(!read(r#"{"code": "G81"}"#));
}

#[test]
fn what_is_no_object_has_no_marks() {
    for text in ["null", "true", "1", r#""G1""#, r#"[{"call": true}]"#] {
        let entry = json(text);
        let read = CodeEntry::read(&entry);
        assert!(
            !read.call && !read.modal && !read.words_are_data && !read.f_not_feed,
            "{}",
            text
        );
        assert!(
            !read.pitch_feed && !read.tapping && !read.threads_truthy,
            "{}",
            text
        );
        assert!(
            read.axis_words.is_none() && read.program_number.is_none() && read.expand.is_none()
        );
    }
}
