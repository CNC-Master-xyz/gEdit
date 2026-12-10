//! The run frame (`gedit_nc::run`) at its interface: the start every built-in command and the
//! Backplot share (the profile, the form, the scope, the channel groups) and the end (the
//! findings cap, the machine sentence).

use gedit_nc::backplot;
use gedit_nc::commands;
use gedit_nc::json::Json;
use gedit_nc::run::{self, Findings, MachineWords, OUTSIDE_NAME, REFUSE_WORDS};

fn json(text: &str) -> Json {
    let text = text.replace("PROFILE", &fanuc_profile());
    Json::parse(&text).unwrap_or_else(|e| panic!("{}: {}", e, text))
}

/// The Fanuc mill profile as the app resolves it, as JSON text.
fn fanuc_profile() -> String {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/fixtures/resolved/effective/fanuc-gcode/defaults.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{:?}: {}", path, e));
    Json::parse(&text).expect("JSON").get("profile").dump()
}

fn lines(texts: &[&str]) -> Vec<String> {
    texts.iter().map(|text| text.to_string()).collect()
}

/// The display name of each command, as its refusals start.
const NAMES: [(&str, &str); 11] = [
    ("address_arithmetic", "Address arithmetic"),
    ("expand_cycles", "Expand Drilling Cycles"),
    ("extents", "Extents"),
    ("mirror", "Mirror"),
    ("program_checks", "Program checks"),
    ("rotate", "Rotate"),
    ("scale_feed", "Scale feed rates"),
    ("scale_speed", "Scale spindle speeds"),
    ("time_estimate", "Statistics and Time"),
    ("tool_list", "Tool list"),
    ("translate", "Translate"),
];

// ---------------------------------------------------------------------------
// The start
// ---------------------------------------------------------------------------

#[test]
fn every_command_refuses_a_run_without_a_profile_the_same_way() {
    assert_eq!(NAMES.len(), commands::NAMES.len());
    let input = lines(&["G1 X1"]);
    for context in [r#"{}"#, r#"{"profile": {}}"#, r#"{"profile": "fanuc"}"#] {
        for (name, shown) in NAMES {
            let outcome = commands::run(name, &json(context), &input).expect("a command");
            assert_eq!(outcome.code, 1, "{} {}", name, context);
            assert_eq!(outcome.stdout, "");
            assert_eq!(
                outcome.stderr,
                format!(
                    "{} needs a dialect profile. Run it from gEdit, which puts the profile into the script context.\n",
                    shown
                )
            );
        }
    }
}

#[test]
fn every_command_refuses_a_profile_that_does_not_compile() {
    let context = json(r#"{"profile": {"detect": {"vetoes": ["("]}}}"#);
    for (name, shown) in NAMES {
        let outcome = commands::run(name, &context, &lines(&["G1 X1"])).expect("a command");
        assert_eq!(outcome.code, 1, "{}", name);
        assert!(
            outcome
                .stderr
                .starts_with(&format!("{} cannot use this profile: ", shown)),
            "{}: {}",
            name,
            outcome.stderr
        );
    }
}

#[test]
fn a_bad_form_value_is_refused_with_the_command_name() {
    let context = json(r#"{"profile": PROFILE, "params": {"percent": "abc"}}"#);
    let outcome = commands::run("scale_feed", &context, &lines(&["F100"])).unwrap();
    assert_eq!(outcome.code, 1);
    assert_eq!(
        outcome.stderr,
        "Scale feed rates: Percentage: 'abc' is not a number.\n"
    );

    let refused = run::prepare("Demo", &context, &[], |values, _, _| {
        run::decimal_param(values, "percent", "Percentage", None).map(|_| ())
    });
    let outcome = refused.err().expect("a refusal");
    assert_eq!(outcome.stderr, "Demo: Percentage: 'abc' is not a number.\n");

    // A form that is not an object is read as an empty one.
    let context = json(r#"{"profile": PROFILE, "params": [1, 2]}"#);
    let setup = run::prepare("Demo", &context, &[], |values, _, _| {
        Ok(values.as_obj().is_none() && values.get("percent").is_null())
    })
    .expect("a setup");
    assert!(setup.params);
}

#[test]
fn the_setup_carries_the_input_codes_and_scope() {
    let context = json(
        r#"{"profile": PROFILE, "codes": [{"code": "G1"}],
            "input": {"scope": "selection", "startLine": 3, "precedingLines": ["%", "O1"]}}"#,
    );
    let input = lines(&["G1 X1", "G1 X2", ""]);
    let setup = run::prepare("Demo", &context, &input, |_, _, _| Ok(())).expect("a setup");
    assert_eq!(setup.text(), "G1 X1\nG1 X2\n");
    assert_eq!(setup.codes.len(), 1);
    assert_eq!(setup.scope.first, 3);
    assert!(setup.scope.selection && setup.scope.fragment && !setup.scope.unprimed());
    assert_eq!(setup.scope.preceding, ["%", "O1"]);
}

#[test]
fn a_selection_without_all_its_lines_above_is_unprimed() {
    let scope = |input: &str| run::scope_of(&json(&format!(r#"{{"input": {}}}"#, input)));

    // The lines above were not sent, or not all of them: nothing above is known.
    let missing = scope(r#"{"scope": "selection", "startLine": 4}"#);
    assert!(missing.fragment && missing.unprimed());
    let short = scope(r#"{"scope": "selection", "startLine": 4, "precedingLines": ["a"]}"#);
    assert!(short.unprimed() && short.preceding.is_empty());
    let odd = scope(r#"{"scope": "selection", "startLine": 3, "precedingLines": ["a", 2]}"#);
    assert!(odd.unprimed());

    // All of them: primed.
    let primed = scope(r#"{"scope": "selection", "startLine": 3, "precedingLines": ["a", "b"]}"#);
    assert!(primed.fragment && !primed.unprimed());

    // A selection from line 1, and a whole document, are no fragment.
    let top = scope(r#"{"scope": "selection", "startLine": 1}"#);
    assert!(top.selection && !top.fragment && !top.unprimed());
    let document = scope(r#"{"scope": "document", "startLine": 7, "precedingLines": ["a"]}"#);
    assert!(!document.selection && !document.fragment && document.preceding.is_empty());
    assert_eq!(document.first, 7);
    let bad = scope(r#"{"scope": "selection", "startLine": 0}"#);
    assert_eq!(bad.first, 1);
    assert!(!bad.fragment);

    let following = json(r#"{"input": {"scope": "selection", "followingLines": ["x", "y"]}}"#);
    assert_eq!(
        run::following_lines(&following),
        Some(vec!["x".to_string(), "y".to_string()])
    );
    let not_text = json(r#"{"input": {"scope": "selection", "followingLines": ["x", 1]}}"#);
    assert_eq!(run::following_lines(&not_text), None);
}

// ---------------------------------------------------------------------------
// The channels
// ---------------------------------------------------------------------------

const CHANNELS: &str = r#"{"layout": "single-file",
    "list": [
        {"id": "1", "name": "Channel 1", "ranges": [{"startLine": 2, "endLine": 4}]},
        {"name": "no id", "ranges": [{"startLine": 1, "endLine": 9}]},
        {"id": "2", "name": "", "ranges": [{"startLine": 5, "endLine": 7}]},
        {"id": "3", "ranges": [{"startLine": 20, "endLine": 21}]}
    ],
    "outside": [{"startLine": 1, "endLine": 1}, {"startLine": 8, "endLine": 8}]}"#;

fn document() -> Vec<String> {
    (1..=8).map(|n| format!("L{}", n)).collect()
}

#[test]
fn a_selection_is_cut_into_its_channels_with_their_lines_above() {
    let all = document();
    let context = json(&format!(
        r#"{{"profile": PROFILE, "channels": {},
            "input": {{"scope": "selection", "startLine": 3, "endLine": 8,
                       "precedingLines": ["L1", "L2"]}}}}"#,
        CHANNELS
    ));
    let input = all[2..].to_vec();
    let setup = run::prepare("Demo", &context, &input, |_, _, _| Ok(())).expect("a setup");
    let groups = setup.channel_groups(&input).expect("channel groups");
    assert_eq!(groups.len(), 3);

    assert_eq!(groups[0].index, Some(0));
    assert_eq!(groups[0].channel.as_deref(), Some("1"));
    assert_eq!(groups[0].name, "Channel 1");
    assert_eq!(groups[0].numbers, [3, 4]);
    assert_eq!(groups[0].lines, ["L3", "L4"]);
    assert_eq!(groups[0].preceding, ["L2"]);

    // A channel without a name is named by its id; one with no line above has none.
    assert_eq!(groups[1].index, Some(1));
    assert_eq!(groups[1].name, "2");
    assert_eq!(groups[1].numbers, [5, 6, 7]);
    assert!(groups[1].preceding.is_empty());

    // Channel 3 has no line in the selection; the outside lines come last.
    assert_eq!(groups[2].index, None);
    assert_eq!(groups[2].channel, None);
    assert_eq!(groups[2].name, OUTSIDE_NAME);
    assert_eq!(groups[2].numbers, [8]);
    assert_eq!(groups[2].lines, ["L8"]);

    assert_eq!(run::channel_names(&context), ["Channel 1", "2", "3"]);
    assert_eq!(run::own_channel(&context), None);
}

#[test]
fn the_whole_document_view_ignores_the_selection() {
    let all = document();
    let context = json(&format!(
        r#"{{"channels": {}, "input": {{"scope": "selection", "startLine": 5}}}}"#,
        CHANNELS
    ));
    let view = run::document_view(&context);
    let groups = run::channel_groups(&view, &all, 1, &[]).expect("channel groups");
    let numbers: Vec<&[i64]> = groups.iter().map(|g| g.numbers.as_slice()).collect();
    assert_eq!(numbers, [&[2, 3, 4][..], &[5, 6, 7][..], &[1, 8][..]]);

    let whole = run::Group::whole(&all, 1);
    assert_eq!(whole.numbers, (1..=8).collect::<Vec<i64>>());
    assert_eq!(whole.lines.len(), 8);
}

#[test]
fn a_document_without_sections_has_no_channel_groups() {
    let all = document();
    for channels in [
        r#"null"#,
        r#"{"layout": "none"}"#,
        r#"{"layout": "multi-file", "self": "2", "list": [{"id": "2", "name": "Lower"}]}"#,
        r#"{"layout": "single-file", "list": [{"id": "1", "ranges": [{"startLine": 30, "endLine": 31}]}]}"#,
    ] {
        let context = json(&format!(r#"{{"channels": {}}}"#, channels));
        assert!(
            run::channel_groups(&context, &all, 1, &[]).is_none(),
            "{}",
            channels
        );
    }
    let multi = json(
        r#"{"channels": {"layout": "multi-file", "self": "2", "list": [{"id": "2", "name": "Lower"}]}}"#,
    );
    assert_eq!(run::own_channel(&multi).as_deref(), Some("Lower"));
    assert!(run::channel_names(&multi).is_empty());
    let unnamed = json(r#"{"channels": {"layout": "multi-file", "self": "B", "list": []}}"#);
    assert_eq!(run::own_channel(&unnamed).as_deref(), Some("B"));
}

#[test]
fn the_backplot_starts_through_the_frame() {
    let input = lines(&["G1 X1"]);
    assert_eq!(
        backplot::compute(&json("{}"), &input),
        Err("The backplot needs a dialect profile. gEdit puts the profile of the document into the context.".to_string())
    );
    // No code database is refused before the profile is compiled.
    let context = json(r#"{"profile": {"detect": {"vetoes": ["("]}}}"#);
    assert!(backplot::compute(&context, &input)
        .unwrap_err()
        .starts_with("The backplot needs the code database"));
}

// ---------------------------------------------------------------------------
// The end
// ---------------------------------------------------------------------------

#[test]
fn findings_past_the_cap_are_counted_not_listed() {
    let mut findings: Findings = Findings::new(2);
    for line in [5, 3, 9, 1, 7] {
        findings.add(line, "warning", format!("at {}", line));
    }
    assert_eq!(findings.items.len(), 2);
    assert_eq!(findings.dropped, 3);
    let lines: Vec<i64> = findings.in_line_order().iter().map(|f| f.line).collect();
    assert_eq!(lines, [3, 5]);
    assert_eq!(
        findings.left_out("notes").as_deref(),
        Some("3 further notes are not listed.")
    );

    let cut = Findings::cut((0..2234).collect::<Vec<i64>>(), 1000);
    assert_eq!(cut.items.len(), 1000);
    assert_eq!(cut.items.last(), Some(&999));
    assert_eq!(
        cut.left_out("findings").as_deref(),
        Some("1,234 further findings are not listed.")
    );

    let all = Findings::cut(vec![1, 2], 500);
    assert_eq!(all.dropped, 0);
    assert_eq!(all.left_out("findings"), None);
}

#[test]
fn the_machine_sentence_is_in_the_command_words() {
    let words = MachineWords {
        none: "No machine.",
        unset: "it does not say",
        fallback: Some("as written"),
    };
    assert_eq!(run::machine_note(&json("{}"), &words, None), "No machine.");
    assert_eq!(
        run::machine_note(&json(r#"{"id": "m1"}"#), &words, Some("X is a radius")),
        "Machine 'm1': it does not say; X is a radius."
    );
    let increments = json(
        r#"{"id": "m1", "name": "Mill", "source": {"numberInput": "machine"},
            "params": {"numberInput": {"mode": "increment", "incrementMm": "0.001"}}}"#,
    );
    assert_eq!(
        run::machine_note(&increments, &REFUSE_WORDS, Some("X is a diameter")),
        "Machine 'Mill': numbers without a point are increments of 0.001 mm; X is a diameter."
    );
    let unknown =
        json(r#"{"id": "m1", "name": "Mill", "source": {"numberInput": "machine"}, "params": {}}"#);
    assert_eq!(
        run::machine_note(&unknown, &words, None),
        "Machine 'Mill': as written."
    );
    assert_eq!(
        run::machine_note(&unknown, &REFUSE_WORDS, None),
        "Machine 'Mill': ."
    );
}

#[test]
fn counts_and_form_values_read_like_python() {
    assert_eq!(run::count_text(1, "feed rate", None), "1 feed rate");
    assert_eq!(
        run::count_text(12345, "feed rate", None),
        "12,345 feed rates"
    );
    assert_eq!(
        run::count_text(2, "move is", Some("moves are")),
        "2 moves are"
    );
    assert_eq!(run::count_text(2, "block", Some("")), "2 blocks");
    assert_eq!(run::thousands(-1234567), "-1,234,567");
    assert_eq!(run::or_list::<&str>(&[]), "");
    assert_eq!(run::or_list(&["K"]), "K");
    assert_eq!(run::or_list(&["I", "J", "K"]), "I, J or K");
    assert_eq!(run::lower_first("Feed on the way in"), "feed on the way in");
    assert_eq!(run::lower_first("F word"), "F word");

    // The exact text of a number, as written, and its value (a comma read as the point).
    assert_eq!(
        run::decimal_string(&json(r#"" 1.50 ""#)).as_deref(),
        Some("1.50")
    );
    assert_eq!(run::decimal_string(&json(r#""1,5""#)), None);
    assert_eq!(run::decimal_string(&json("0.1")).as_deref(), Some("0.1"));
    assert_eq!(
        run::decimal_value(&json(r#""1,5""#)).map(|d| d.to_plain()),
        Some("1.5".to_string())
    );
    assert_eq!(run::decimal_value(&json(r#""  ""#)), None);
    assert_eq!(run::decimal_value(&json("true")), None);

    let values = json(r#"{"a": "12.5", "b": 3, "c": "x", "d": 0.1, "e": ""}"#);
    assert_eq!(
        run::decimal_param(&values, "a", "A", None),
        Ok(Some("12.5".into()))
    );
    assert_eq!(
        run::decimal_param(&values, "b", "B", None),
        Ok(Some("3".into()))
    );
    assert_eq!(
        run::decimal_param(&values, "c", "C", None),
        Err("C: 'x' is not a number.".into())
    );
    assert_eq!(
        run::decimal_param(&values, "d", "D", None),
        Ok(Some("0.1".into()))
    );
    assert_eq!(
        run::decimal_param(&values, "e", "E", Some("100")),
        Ok(Some("100".into()))
    );
    assert_eq!(
        run::decimals_param(&Json::from("12"), run::Decimals::Keep),
        Err("Decimal places: 12 is outside 0 to 10.".into())
    );
    assert_eq!(
        run::decimals_param(&Json::from(" 3 "), run::Decimals::Keep),
        Ok(run::Decimals::Count(3))
    );
}
