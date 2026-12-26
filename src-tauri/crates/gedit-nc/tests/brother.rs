//! Brother CNC-C00, a child of the Fanuc mill whose code file is written and not registered
//! yet: what its programs need from the built-in commands.
//!
//! The dialect is put together here from the resolved Fanuc files and its own code file, with
//! the few profile fields its programs need. Marks and fields the data does not have yet are
//! put into a copy of the context; where a result rests on one, the test also runs without it.
//!
//! Page numbers: `C` is the NC programming manual of the CNC-C00 (S500X1, S700X1, 2012).

use std::path::PathBuf;

use gedit_nc::commands;
use gedit_nc::json::{Json, Obj};

fn load(path: &str) -> Json {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let text = std::fs::read_to_string(root.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
    Json::parse(&text).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn json(text: &str) -> Json {
    Json::parse(text).unwrap_or_else(|e| panic!("{text}: {e}"))
}

fn texts(lines: &[&str]) -> Json {
    Json::Arr(lines.iter().map(|line| Json::from(*line)).collect())
}

/// `json` with `value` at `key`; [`Json::Null`] takes the key away.
fn with(json: &Json, key: &str, value: Json) -> Json {
    let mut out = Obj::new();
    for (name, old) in json.as_obj().expect("an object").iter() {
        if name != key {
            out.insert(name, old.clone());
        }
    }
    if !value.is_null() {
        out.insert(key, value);
    }
    Json::Obj(out)
}

struct Brother {
    profile: Json,
    codes: Vec<Json>,
    machine: Json,
}

impl Brother {
    fn new() -> Brother {
        let effective =
            load("tests/fixtures/resolved/effective/fanuc-gcode/preset-calculator.json");
        let codes = load("tests/fixtures/resolved/codes/fanuc.json");
        let own = load("src/lib/data/codes/brother.json");
        let gone = own.get("remove").items();
        let mut codes = codes.get("codes").items().to_vec();
        codes.retain(|entry| !gone.contains(entry.get("code")));
        for entry in own.get("codes").items() {
            match codes
                .iter_mut()
                .find(|old| old.get("code") == entry.get("code"))
            {
                Some(old) => *old = entry.clone(),
                None => codes.push(entry.clone()),
            }
        }
        let trigger = json(r#""(?<![A-Z])(?:M0*6|G0*100)(?![\\d.])""#);
        Brother {
            profile: effective.get("profile").clone(),
            codes,
            machine: effective.get("machine").clone(),
        }
        .field("toolCall", "trigger", trigger)
        .field("addresses", "axes", texts(&["X", "Y", "Z", "A", "B", "C"]))
    }

    /// The profile with `value` at `member` of its `part`.
    fn field(mut self, part: &str, member: &str, value: Json) -> Brother {
        let part_with = with(self.profile.get(part), member, value);
        self.profile = with(&self.profile, part, part_with);
        self
    }

    /// The entry `code` with `value` at `key`; [`Json::Null`] takes the key away.
    fn entry(mut self, code: &str, key: &str, value: Json) -> Brother {
        let entry = self
            .codes
            .iter_mut()
            .find(|entry| entry.get("code").as_str() == Some(code))
            .unwrap_or_else(|| panic!("no entry {code}"));
        *entry = with(entry, key, value);
        self
    }

    /// The entry `code` with `param` for the parameter of its address.
    fn param(self, code: &str, param: &str) -> Brother {
        let param = json(param);
        let entry = self
            .codes
            .iter()
            .find(|entry| entry.get("code").as_str() == Some(code))
            .expect("an entry");
        let mut params: Vec<Json> = entry.get("params").items().to_vec();
        params.retain(|old| old.get("address") != param.get("address"));
        params.push(param);
        self.entry(code, "params", Json::Arr(params))
    }

    fn run(&self, command: &str, params: &str, program: &[&str]) -> Answer {
        let mut context = json(
            r#"{"contract": 2,
                "document": {"path": null, "name": "input.nc", "profile": "brother",
                             "encoding": "utf-8", "hasBom": false, "lineEnding": "lf",
                             "modified": false},
                "input": {"scope": "document", "startLine": 1},
                "cursor": {"line": 1, "column": 1}}"#,
        );
        let end = Json::Int(program.len() as i64);
        context = with(
            &context,
            "input",
            with(context.get("input"), "endLine", end),
        );
        context = with(&context, "params", json(params));
        context = with(&context, "profile", self.profile.clone());
        context = with(&context, "codes", Json::Arr(self.codes.clone()));
        context = with(&context, "machine", self.machine.clone());
        let input: Vec<String> = program.iter().map(|line| line.to_string()).collect();
        let outcome = commands::run(command, &context, &input).expect("a command");
        assert_eq!((outcome.code, outcome.stderr.as_str()), (0, ""));
        Answer {
            before: input,
            payload: Json::parse(&outcome.stdout).expect("a JSON answer"),
        }
    }

    fn expand(&self, program: &[&str]) -> Answer {
        let params = r#"{"peckRetract": "0.5", "peckClearance": "0.5", "motionUnits": "mm"}"#;
        self.run("expand_cycles", params, program)
    }

    /// Multiplies `addresses` (`["X", "Y"]`) by 2.
    fn double(&self, addresses: &str, program: &[&str]) -> Answer {
        let params =
            format!(r#"{{"operation": "multiply", "operand": 2, "addresses": {addresses}}}"#);
        self.run("address_arithmetic", &params, program)
    }
}

struct Answer {
    before: Vec<String>,
    payload: Json,
}

impl Answer {
    fn text(&self) -> Vec<&str> {
        self.payload
            .get("text")
            .as_str()
            .unwrap_or("")
            .lines()
            .collect()
    }

    /// `line reason` of every finding, in their order.
    fn findings(&self) -> Vec<String> {
        let findings = self.payload.get("findings").items();
        findings
            .iter()
            .map(|finding| {
                let reason = finding.get("reason").as_str().unwrap_or("");
                format!("{} {}", finding.get("line").dump(), reason)
            })
            .collect()
    }

    /// Every message, with its line.
    fn messages(&self) -> String {
        let findings = self.payload.get("findings").items();
        findings
            .iter()
            .map(|finding| {
                let message = finding.get("message").as_str().unwrap_or("");
                format!("{} {}\n", finding.get("line").dump(), message)
            })
            .collect()
    }

    /// The members `keys` of every row.
    fn rows(&self, keys: &[&str]) -> Vec<String> {
        let rows = self.payload.get("rows").items();
        rows.iter()
            .map(|row| {
                let texts: Vec<String> = keys
                    .iter()
                    .map(|key| match row.get(key).as_str() {
                        Some(text) => text.to_string(),
                        None => row.get(key).dump(),
                    })
                    .collect();
                texts.join(" ")
            })
            .collect()
    }

    #[track_caller]
    fn refused(&self, findings: &[&str]) {
        assert_eq!(self.text(), self.before, "the text was changed");
        assert_eq!(self.findings(), findings, "{}", self.payload.dump());
    }
}

// ---------------------------------------------------------------------------
// Scale Feed Rates
// ---------------------------------------------------------------------------

#[test]
fn a_feed_under_another_letter_is_named() {
    // L is the feed for the part V (C p. 156, 160, 163). It is left, and the list says so.
    let brother = Brother::new();
    for code in ["G81", "G82", "G86", "G181", "G182", "G186"] {
        let first = format!("G99 {code} X10. Y5. Z-10. R2. F300. W3. V1. L100.");
        let program = ["G90 G54", first.as_str(), "X20. L80.", "G80"];
        let answer = brother.run("scale_feed", r#"{"percent": 50}"#, &program);
        assert!(answer.text()[1].contains("F150. W3. V1. L100."), "{code}");
        assert_eq!(answer.text()[2], "X20. L80.");
        let messages = answer.messages();
        assert!(messages.contains(&format!("2 L100. is a feed of its own in {code}: ")));
        assert!(messages.contains(&format!("3 L80. is a feed of its own in {code}: ")));
    }
    // The L of a call is a count.
    let call = ["G90 G54", "M98 P1 L3", "G1 X4. F200."];
    let answer = brother.run("scale_feed", r#"{"percent": 50}"#, &call);
    assert_eq!(answer.messages(), "");
}

#[test]
fn the_drilling_feed_of_a_drill_and_tap_cycle_is_named_beside_its_pitch() {
    // E is the feed for the part Q in front of the thread, whose pitch is I (C p. 162, 163).
    let feed = r#"{"address": "E", "label": "Feed for the drilled part", "min": 0,
                   "unit": "feed", "position": "none"}"#;
    for code in ["G177", "G178"] {
        let brother = Brother::new()
            .entry(code, "pitchFeed", Json::Bool(true))
            .param(code, feed);
        let first = format!("G98 {code} X10. Y5. Z-10. R2. Q3. I1. S1000 E300.");
        let program = ["G90 G54", first.as_str(), "X20. E200.", "G80"];
        let answer = brother.run("scale_feed", r#"{"percent": 50}"#, &program);
        assert_eq!(answer.text(), program);
        let messages = answer.messages();
        assert!(messages.contains(&format!("2 E300. is a feed of its own in {code}: ")));
        assert!(messages.contains(&format!("3 E200. is a feed of its own in {code}: ")));
    }
}

// ---------------------------------------------------------------------------
// The tool change that moves on
// ---------------------------------------------------------------------------

#[test]
fn the_positions_a_tool_change_writes_are_known_after_it() {
    // X and Y are reached during the change and Z after it (C p. 181).
    let program = [
        "G90 G17 G54",
        "G0 X90. Y90. Z90.",
        "G100 T1 X10. Y5. G43 Z50. H1 S1000 M3",
        "M8",
        "G98 G81 Z-10. R2. F300.",
        "X20.",
        "G80",
    ];
    let answer = Brother::new().expand(&program);
    let expected = [
        &program[..4],
        &["G98 Z2.", "G1 Z-10. F300.", "G0 Z50."],
        &["X20.", "Z2.", "G1 Z-10.", "G0 Z50.", "G80"],
    ];
    assert_eq!(answer.text(), expected.concat());

    // An axis the change does not write, or writes as a distance, is where the machine put it.
    for (change, lost) in [
        ("G100 T1 X10. G43 Z50. H1", "(Y)"),
        ("G100 T1 X10. Y5. H1", "(Z)"),
        ("G91 G100 T1 X10. Y5. Z50.", "(X)"),
    ] {
        let program = [
            "G90 G17 G54",
            "G0 X90. Y90. Z90.",
            change,
            "G90 G98 G81 Z-10. R2. F300.",
            "G80",
        ];
        let answer = Brother::new().expand(&program);
        answer.refused(&["4 start-unknown"]);
        assert!(answer.messages().contains(lost), "{}", answer.messages());
    }
    // `M6` on a Fanuc names no position of its own: what stands beside it stays unknown.
    let motion = r#"{"cycle": "cancel", "lengthComp": "off", "radiusComp": "off"}"#;
    let plain = Brother::new().entry("M6", "sets", json(motion));
    let program = [
        "G90 G17 G54",
        "T1 M6 G0 X10. Y5. Z50.",
        "G98 G81 Z-10. R2. F300.",
        "G80",
    ];
    plain.expand(&program).refused(&["3 start-unknown"]);
}

#[test]
fn the_tool_a_change_selects_is_loaded_by_the_next_change() {
    // L is the T in force after the change (C p. 181); `M6` is the same as `G100` (C p. 269).
    let program = [
        "T1",
        "G100 L2 S1000 M3",
        "G1 X1. F100.",
        "M6 X0. Y0.",
        "G1 X2. F200.",
        "G100 T3 L#5",
        "G100",
        "G100 T1 L0",
        "G100",
    ];
    let next = json(r##""(?<![A-Z])L(?<tool>\\d+|[#\\[]\\S*)""##);
    let brother = Brother::new().field("toolCall", "next", next);
    let answer = brother.run("tool_list", "{}", &program);
    let rows = answer.rows(&["tool", "line", "calls", "feed"]);
    // `L0` unloads the spindle: the last `G100` is no tool.
    assert_eq!(rows, ["T1 2 2 100.", "T2 4 1 200.", "T3 6 1 "]);
    // The number in `L#5` is not known.
    let messages = answer.messages();
    assert!(messages.contains("7 Tool change with a tool number gEdit cannot read (L#5)"));

    let time = r#"{"motionUnits": "mm", "rapidX": 30000, "rapidY": 30000, "rapidZ": 20000,
                   "rapidKind": "straight", "toolChange": 4}"#;
    let answer = brother.run("time_estimate", time, &program[..5]);
    let tools: Vec<&str> = answer
        .text()
        .iter()
        .filter_map(|line| line.trim_start().split(' ').next())
        .filter(|word| word.starts_with('T') && word.len() == 2)
        .collect();
    assert_eq!(tools, ["T1", "T2"]);

    // Without the field the second change loads the first tool again.
    let answer = Brother::new().run("tool_list", "{}", &program[..5]);
    assert_eq!(answer.rows(&["tool", "calls"]), ["T1 2"]);
}

// ---------------------------------------------------------------------------
// Dwell, zero return, calls behind the end
// ---------------------------------------------------------------------------

#[test]
fn a_dwell_is_timed_under_both_of_its_letters() {
    // P and X are both the time in seconds (C p. 48).
    let params = r#"{"motionUnits": "mm", "rapidX": 30000, "rapidY": 30000, "rapidZ": 20000,
                     "rapidKind": "straight", "toolChange": 4}"#;
    let both = json(r#"{"seconds": ["P", "X"]}"#);
    let brother = Brother::new().entry("G4", "dwell", both);
    let message = |dialect: &Brother, program: &[&str]| -> String {
        let answer = dialect.run("time_estimate", params, program);
        answer
            .payload
            .get("message")
            .as_str()
            .unwrap_or("")
            .to_string()
    };
    let program = ["G90 G54", "G4 X0.5", "G4 P1."];
    let answer = message(&brother, &program);
    assert!(answer.contains("dwell 0:01.5"), "{answer}");
    assert!(!answer.contains("not estimated"), "{answer}");
    // Two times in one block: no manual says which one counts.
    assert!(message(&brother, &["G90 G54", "G4 X0.5 P1."]).contains("1 dwell"));
    // One address, as the file has it now.
    let one = Brother::new().entry("G4", "dwell", json(r#"{"seconds": "P"}"#));
    assert!(message(&one, &program).contains("dwell 0:01.0"));

    // The expansion writes the letter of the cycle.
    let program = [
        "G90 G17 G54",
        "G0 X0. Y0. Z20.",
        "G98 G82 X10. Y5. Z-10. R2. P0.5 F300.",
        "G80",
    ];
    assert!(brother.expand(&program).text().contains(&"G4 P0.5"));
}

/// `M410` as the data can write it with the mark: no cycle and no parameter.
fn pallet(home: &str) -> Brother {
    let mut brother = Brother::new();
    for code in ["M410", "M411"] {
        brother = brother
            .entry(code, "sets", json(home))
            .entry(code, "params", Json::Null);
    }
    brother
}

#[test]
fn a_pallet_change_takes_z_to_its_zero_point() {
    // `M410` and `M411` return Z to its origin first (C p. 280).
    let mut program = vec![
        "G90 G17 G54",
        "G0 X0. Y0. Z20.",
        "M410",
        "M3 S1000",
        "G98 G81 X10. Y5. Z-10. R2. F300.",
        "G80",
    ];
    let marked = pallet(r#"{"home": ["Z"]}"#);
    marked.expand(&program).refused(&["5 start-unknown"]);
    // Without the mark the expansion returns to a level the tool left long ago.
    assert!(pallet("null").expand(&program).text().contains(&"G0 Z20."));
    // Z written again: the hole is expanded, and X and Y were never lost.
    program.insert(4, "G43 Z30. H1");
    assert!(marked.expand(&program).text().contains(&"G0 Z30."));

    // A distance behind it starts from no position of the program.
    let shift = r#"{"dx": 0, "dy": 0, "dz": 10, "decimals": "keep"}"#;
    let program = ["G90 G17 G54", "G0 X0. Y0. Z20.", "M411", "G91 Z5.", "G90"];
    let answer = marked.run("translate", shift, &program);
    assert_eq!(answer.text(), program);
    assert_eq!(answer.findings().len(), 1, "{}", answer.messages());
}

#[test]
fn calls_behind_the_program_end_list_programs() {
    // Every program a variable can call stands behind `M30` as a call (C p. 253, note 2).
    let list = [
        "G90 G54",
        "#100=5",
        "M98 P#100",
        "M30",
        "M98 P1",
        "N20 M98 P5",
    ];
    let brother = || Brother::new().field("program", "callsAfterEnd", Json::Bool(true));
    let rows = |dialect: Brother, program: &[&str]| {
        let answer = dialect.run("program_checks", "{}", program);
        answer.rows(&["line", "checkId"])
    };
    assert!(rows(brother(), &list).is_empty());
    assert_eq!(rows(Brother::new(), &list), ["5 programFrame"]);
    // Anything else behind the end still never runs.
    for last in ["G0 X5.", "M98 P#1"] {
        let program = [&list[..], &[last]].concat();
        assert_eq!(rows(brother(), &program), ["7 programFrame"], "{last}");
    }
}

// ---------------------------------------------------------------------------
// Address Arithmetic
// ---------------------------------------------------------------------------

#[test]
fn a_level_under_i_or_j_is_no_arc_centre() {
    // I and J of the cycle for two walls are positions in Z (C p. 163, 164).
    let mut brother = Brother::new();
    for code in ["G181", "G182"] {
        // The depth without the mark that makes the command leave the whole cycle.
        brother = brother.param(code, r#"{"address": "Z", "label": "Hole bottom"}"#);
    }
    for code in ["G181", "G182"] {
        let first = format!("G99 {code} X10. Y20. Z-30. R2. I-5. J-20. F300.");
        let program = [
            "G90 G17 G54",
            first.as_str(),
            "X30. I-6.",
            "G80",
            "G2 X5. Y5. I3. J4. F100.",
        ];
        let arc = "G2 X10. Y10. I6. J8. F100.";

        let answer = brother.double(r#"["X", "Y"]"#, &program);
        let moved = format!("G99 {code} X20. Y40. Z-30. R2. I-5. J-20. F300.");
        let expected = [program[0], moved.as_str(), "X60. I-6.", "G80", arc];
        assert_eq!(answer.text(), expected);
        assert_eq!(answer.findings(), ["2 data", "2 data", "3 data"]);

        // With Z every level of the cycle follows.
        let answer = brother.double(r#"["X", "Y", "Z"]"#, &program);
        let moved = format!("G99 {code} X20. Y40. Z-60. R4. I-10. J-40. F300.");
        let expected = [program[0], moved.as_str(), "X60. I-12.", "G80", arc];
        assert_eq!(answer.text(), expected);
    }
}

#[test]
fn a_spindle_angle_is_not_scaled_with_the_axes() {
    // R of `M19` is the angle the spindle stops at (C p. 266).
    let angle = r#"{"address": "R", "label": "Spindle angle", "min": -360, "max": 360,
                    "unit": "angle", "position": "none"}"#;
    let brother = Brother::new().param("M19", angle);
    let program = ["G90 G17 G54", "M19 R90. X10."];
    let answer = brother.double(r#"["X", "R"]"#, &program);
    assert_eq!(answer.text(), ["G90 G17 G54", "M19 R90. X20."]);
    assert_eq!(answer.findings(), ["2 angle"]);
}
