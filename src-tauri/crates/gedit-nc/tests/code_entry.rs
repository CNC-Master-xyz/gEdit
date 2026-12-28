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
fn the_word_that_runs_an_arc_again_is_found() {
    let read = |count: &str| {
        let codes = json(&format!(
            r#"[{{"code": "G1", "params": [{{"address": "P", "arcCount": "repeat"}}]}},
                {{"code": "G2", "sets": {{"path": "arc"}},
                  "params": [{{"address": "L", "unit": "count"{count}}}]}}]"#
        ));
        let entries = CodeEntries::read(codes.items());
        entries.repeat_word().map(str::to_string)
    };
    assert_eq!(read(r#", "arcCount": "repeat""#).as_deref(), Some("L"));
    assert_eq!(read(r#", "arcCount": "turns""#), None);
    assert_eq!(read(""), None, "a count nobody explained repeats nothing");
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
    let flags: [(&str, Flag); 10] = [
        ("modal", |read| read.modal),
        ("wordsAreData", |read| read.words_are_data),
        ("mayStopShort", |read| read.may_stop_short),
        ("fNotFeed", |read| read.f_not_feed),
        ("pitchFeed", |read| read.pitch_feed),
        ("pitchFeedAmbiguous", |read| read.pitch_feed_ambiguous),
        ("tapping", |read| read.tapping),
        ("tappingElsewhere", |read| read.tapping_elsewhere),
        ("actsAtDefinition", |read| read.acts_at_definition),
        ("builderDatum", |read| read.builder_datum),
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

#[test]
fn the_own_spindle_of_a_cycle_is_one_of_two_words() {
    let own = |value: &str| {
        let entry = with("ownSpindle", value);
        CodeEntry::read(&entry).own_spindle.map(str::to_string)
    };
    assert_eq!(own("\"starts\"").as_deref(), Some("starts"));
    assert_eq!(own("\"orients\"").as_deref(), Some("orients"));
    assert_eq!(
        CodeEntry::read(&json(r#"{"code": "G1"}"#)).own_spindle,
        None
    );
    for odd in [
        "\"\"",
        "\"Starts\"",
        "\"stops\"",
        "true",
        "1",
        "null",
        "[\"starts\"]",
        "{}",
    ] {
        assert_eq!(own(odd), None, "{}", odd);
    }
}

#[test]
fn a_word_conflict_needs_its_words_and_its_states() {
    let rows = |value: &str| CodeEntry::read(&with("wordConflicts", value)).word_conflicts();
    let read = rows(
        r#"[{"words": [",c", ",R"], "conflicts": ["frame:scaling"]},
            {"words": ["L"], "values": ["2"], "conflicts": ["!code:G17", "tcp"],
             "offsetInUse": {"word": "p", "codes": ["G54", "G55"]}}]"#,
    );
    assert_eq!(read.len(), 2);
    assert_eq!(read[0].words, [",C", ",R"]);
    assert_eq!(read[0].conflicts, ["frame:scaling"]);
    assert!(read[0].values.is_empty() && read[0].offset_in_use.is_none());
    assert_eq!(read[1].values, ["2"]);
    assert_eq!(read[1].conflicts, ["!code:G17", "tcp"]);
    let in_use = read[1].offset_in_use.as_ref().expect("the offset in use");
    assert_eq!((in_use.word.as_str(), in_use.codes.len()), ("P", 2));
    for odd in [
        "null",
        "{}",
        "\"L\"",
        "[]",
        "[1]",
        r#"[{"words": ["L"]}]"#,
        r#"[{"conflicts": ["tcp"]}]"#,
        r#"[{"words": ["L"], "conflicts": ["tcp"], "offsetInUse": {}}]"#,
    ] {
        assert!(rows(odd).is_empty(), "{odd}");
    }
}

#[test]
fn the_refused_words_are_the_texts_of_a_list() {
    let words = |value: &str| CodeEntry::read(&with("refusedWords", value)).refused_words();
    assert_eq!(words(r#"["h", "T"]"#), ["H", "T"]);
    assert_eq!(words(r#"[1, null, "", "H"]"#), ["H"]);
    for odd in NOT_TRUE.into_iter().chain(["\"H\"", "true", "[]"]) {
        assert!(words(odd).is_empty(), "{odd}");
    }
    let bare = json(r#"{"code": "G37"}"#);
    assert!(CodeEntry::read(&bare).refused_words().is_empty());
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

/// `argumentsBehind` counts only on a modal code whose own words are data.
#[test]
fn arguments_behind_need_a_modal_data_code() {
    let behind = |text: &str| CodeEntry::read(&json(text)).arguments_behind;
    assert!(behind(
        r#"{"modal": true, "wordsAreData": true, "argumentsBehind": true}"#
    ));
    assert!(behind(
        r#"{"argumentsBehind": true, "modal": true, "wordsAreData": true}"#
    ));
    for not in [
        r#"{"modal": true, "wordsAreData": true}"#,
        r#"{"wordsAreData": true, "argumentsBehind": true}"#,
        r#"{"modal": true, "argumentsBehind": true}"#,
        r#"{"modal": true, "wordsAreData": true, "argumentsBehind": 1}"#,
        r#"{"modal": true, "wordsAreData": true, "argumentsBehind": "yes"}"#,
        r#"{"modal": true, "wordsAreData": true, "argumentsBehind": null}"#,
    ] {
        assert!(!behind(not), "{not}");
    }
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

#[test]
fn the_repeat_word_is_the_first_parameter_with_the_role_and_an_address() {
    let repeat = |text: &str| CodeEntry::read(&json(text)).repeat.map(str::to_string);
    let found = r#"{"params": ["K", {"address": "Q", "expandRole": "peck"}, {"expandRole": "repeat"},
        {"address": "K", "expandRole": "repeat"}, {"address": "L", "expandRole": "repeat"}]}"#;
    assert_eq!(repeat(found).as_deref(), Some("K"));
    for odd in ["null", "true", "1", r#""REPEAT""#, r#"["repeat"]"#] {
        let text = format!(
            r#"{{"params": [{{"address": "K", "expandRole": {}}}]}}"#,
            odd
        );
        assert_eq!(repeat(&text), None, "{}", odd);
    }
    assert_eq!(
        repeat(r#"{"params": [{"address": 1, "expandRole": "repeat"}]}"#),
        None
    );
    assert_eq!(repeat(r#"{"code": "G84"}"#), None);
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

// -- may this block call ------------------------------------------------------------

use gedit_nc::code_entry::{may_call, CallReading, CallSigns};

/// The entries of `texts`, read.
fn entries(texts: &[&str]) -> Vec<Json> {
    texts.iter().map(|text| json(text)).collect()
}

/// `may_call` over `written`; `in_force` and `text` answer the two late questions and count
/// how often they were asked.
fn ask(
    reading: CallReading,
    calls_found: bool,
    written: &[Json],
    macro_seen: &mut bool,
    in_force: bool,
    text: bool,
) -> (bool, u32) {
    let mut asked = 0u32;
    let signs = CallSigns {
        calls_found,
        written: written.iter().map(CodeEntry::read),
        macro_seen,
    };
    let answer = may_call(
        reading,
        signs,
        &mut asked,
        |asked| {
            assert_eq!(*asked, 0, "in force is asked first");
            in_force
        },
        |asked| {
            *asked += 1;
            text
        },
    );
    (answer, asked)
}

#[test]
fn an_entry_calls_by_its_mark_or_by_a_program_number() {
    let read = |text: &str| {
        let entry = json(text);
        let read = CodeEntry::read(&entry);
        (read.calls(), read.calls_addressed(), read.modal_data())
    };
    assert_eq!(read(r#"{"call": true}"#), (true, true, false));
    assert_eq!(
        read(r#"{"params": [{"address": "P", "programNumber": "plain"}]}"#),
        (true, true, false)
    );
    assert_eq!(
        read(r#"{"params": [{"programNumber": "plain"}]}"#),
        (true, false, false)
    );
    assert_eq!(
        read(r#"{"modal": true, "wordsAreData": true}"#),
        (false, false, true)
    );
    assert_eq!(
        read(r#"{"modal": true, "wordsAreData": 1}"#),
        (false, false, false)
    );
    assert_eq!(read(r#"{"code": "G1"}"#), (false, false, false));
}

#[test]
fn the_walk_asks_the_codes_then_the_codes_in_force_then_the_text() {
    let none = entries(&[r#"{"code": "G1"}"#]);
    let calls = entries(&[r#"{"code": "G1"}"#, r#"{"code": "M98", "call": true}"#]);
    let macro_modal = entries(&[r#"{"code": "G66", "modal": true, "wordsAreData": true}"#]);
    let walk = CallReading::Walk;
    let mut seen = false;
    assert_eq!(ask(walk, true, &none, &mut seen, false, false), (true, 0));
    assert_eq!(ask(walk, false, &calls, &mut seen, false, false), (true, 0));
    assert_eq!(
        ask(walk, false, &macro_modal, &mut seen, false, false),
        (true, 0)
    );
    assert_eq!(ask(walk, false, &none, &mut seen, true, false), (true, 0));
    assert_eq!(ask(walk, false, &none, &mut seen, false, true), (true, 1));
    assert_eq!(ask(walk, false, &none, &mut seen, false, false), (false, 1));
    assert!(!seen, "the walk keeps no memory");
}

#[test]
fn translate_latches_a_modal_macro_call_and_asks_nothing_in_force() {
    let none = entries(&[r#"{"code": "G1"}"#]);
    let macro_modal = entries(&[r#"{"code": "G66", "modal": true, "wordsAreData": true}"#]);
    let macro_call = entries(&[
        r#"{"code": "G1"}"#,
        r#"{"code": "G66", "modal": true, "wordsAreData": true, "call": true}"#,
    ]);
    let plain_call = entries(&[r#"{"code": "M98", "call": true}"#]);
    let translate = CallReading::Translate;
    let mut seen = false;
    // A modal code whose words are data counts only where it calls itself.
    assert_eq!(
        ask(translate, false, &macro_modal, &mut seen, true, false),
        (false, 1)
    );
    assert_eq!(
        ask(translate, false, &plain_call, &mut seen, false, false),
        (true, 0)
    );
    assert!(!seen);
    assert_eq!(
        ask(translate, false, &macro_call, &mut seen, false, false),
        (true, 0)
    );
    assert!(seen, "a modal macro call is latched");
    assert_eq!(
        ask(translate, false, &none, &mut seen, false, false),
        (true, 0)
    );
    let mut fresh = false;
    assert_eq!(
        ask(translate, true, &macro_call, &mut fresh, false, false),
        (true, 0)
    );
    assert!(!fresh, "a call the lexer found answers before the codes");
    assert_eq!(
        ask(translate, false, &none, &mut fresh, false, true),
        (true, 1)
    );
}

// -- the rule: commands read the code data here ---------------------------------------

/// The data marks of an entry. Read in `src/code_entry.rs` only.
const MARKS: [&str; 24] = [
    "sets",
    "call",
    "programNumber",
    "modal",
    "wordsAreData",
    "argumentsBehind",
    "axisWords",
    "mayStopShort",
    "keepsCycle",
    "returnLevel",
    "frameUnread",
    "machineValue",
    "fNotFeed",
    "pitchFeed",
    "pitchFeedAmbiguous",
    "tapping",
    "tappingElsewhere",
    "ownSpindle",
    "actsAtDefinition",
    "wordConflicts",
    "refusedWords",
    "builderDatum",
    "expand",
    "arcCount",
];

/// Reads of a mark name that are no read of a code entry: `(file, the text up to the name)`.
/// The profile has a `modal` section of its own.
const OTHER_READS: [(&str, &str); 5] = [
    ("block.rs", r#"cp.profile.get("modal""#),
    ("machine.rs", r#"= profile.get("modal""#),
    ("machine.rs", r#"choice.get("overlay").get("modal""#),
    ("modal.rs", r#"self.profile.get("modal""#),
    ("run.rs", r#"|profile: &Json| profile.get("modal""#),
];

/// The modules that read an entry a caller lends them (`CodeEntry::read`, `Sets::of`,
/// `CodeEntries::read`) instead of one of the run's code entries, and why.
const LENT_READERS: [(&str, &str); 6] = [
    ("run.rs", "the run frame reads the database"),
    (
        "modal.rs",
        "the interpreter of a database, and the entry readers of the dumps",
    ),
    ("path.rs", "the tracker of a database (`PathTracker::new`)"),
    ("cycles.rs", "`cycle_return_of` of an entry the dumps lend"),
    (
        "machine.rs",
        "`number_class_of` and `arc_centre_modes` get the entries of a block",
    ),
    ("block.rs", "`plain_owner_of` gets the entries of a block"),
];

fn sources() -> Vec<(String, String)> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut out: Vec<(String, String)> = std::fs::read_dir(&dir)
        .expect("src")
        .map(|item| item.expect("a file").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "rs"))
        .map(|path| {
            let name = path.file_name().unwrap().to_string_lossy().to_string();
            (name, std::fs::read_to_string(&path).expect("source"))
        })
        .collect();
    out.sort();
    assert!(out.len() > 20, "the crate's sources");
    out
}

/// `text` with every run of white space made one space, and none after `(` or `.` or before
/// `)`: a read that `rustfmt` breaks over lines reads as one.
fn squeezed(text: &str) -> String {
    let mut out = String::new();
    for word in text.split_whitespace() {
        let joins = out.ends_with(['(', '.', '[']) || word.starts_with([')', '.', ']', ',']);
        if !out.is_empty() && !joins {
            out.push(' ');
        }
        out.push_str(word);
    }
    out
}

#[test]
fn only_the_code_entry_reads_a_data_mark() {
    let mut found: Vec<String> = Vec::new();
    let mut used = vec![0usize; OTHER_READS.len()];
    for (name, text) in sources() {
        if name == "code_entry.rs" {
            continue;
        }
        let text = squeezed(&text);
        for mark in MARKS {
            for form in [
                format!(".get(\"{}\"", mark),
                format!(".contains_key(\"{}\"", mark),
                format!("[\"{}\"]", mark),
                format!("get(&\"{}\"", mark),
            ] {
                for (at, _) in text.match_indices(&form) {
                    let allowed = OTHER_READS.iter().enumerate().find(|(_, (file, read))| {
                        *file == name
                            && read.ends_with(&form)
                            && text[..at + form.len()].ends_with(read)
                    });
                    match allowed {
                        Some((place, _)) => used[place] += 1,
                        None => {
                            let start = text[..at].len().saturating_sub(60);
                            let start = (start..at)
                                .find(|i| text.is_char_boundary(*i))
                                .unwrap_or(at);
                            found.push(format!("{}: …{}", name, &text[start..at + form.len()]));
                        }
                    }
                }
            }
        }
    }
    assert!(
        found.is_empty(),
        "read these data marks through the code entry (src/code_entry.rs):\n{}",
        found.join("\n")
    );
    for (place, count) in used.iter().enumerate() {
        assert!(
            *count > 0,
            "OTHER_READS has a read that is gone: {:?}",
            OTHER_READS[place]
        );
    }
}

#[test]
fn only_the_listed_modules_read_a_lent_entry() {
    let mut found: Vec<String> = Vec::new();
    let mut used = vec![false; LENT_READERS.len()];
    for (name, text) in sources() {
        if name == "code_entry.rs" {
            continue;
        }
        let text = squeezed(&text);
        let reads = ["CodeEntry::read", "CodeEntries::read", "Sets::of"]
            .iter()
            .any(|form| text.contains(form));
        if !reads {
            continue;
        }
        match LENT_READERS.iter().position(|(file, _)| *file == name) {
            Some(place) => used[place] = true,
            None => found.push(name),
        }
    }
    assert!(
        found.is_empty(),
        "a command gets the run's code entries (`Setup.codes`, `tracker.entries`), it does not read one: {:?}",
        found
    );
    for (place, used) in used.iter().enumerate() {
        assert!(
            *used,
            "LENT_READERS lists a module that reads none: {:?}",
            LENT_READERS[place]
        );
    }
}
