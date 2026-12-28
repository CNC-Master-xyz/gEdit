//! Brother CNC-C00, a child of the Fanuc mill: what its programs need from the built-in
//! commands, on the shipped profile and code file as the app resolves them.
//!
//! Where a result rests on one mark or field of the data, the test also runs on a copy of the
//! context without it.
//!
//! Page numbers: `C` is the NC programming manual of the CNC-C00 (S500X1, S700X1, 2012).

use std::path::PathBuf;

use gedit_nc::backplot;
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
    /// The machine reads a value without a decimal point as whole units.
    fn new() -> Brother {
        let effective = load("tests/fixtures/resolved/effective/brother/preset-whole-units.json");
        let codes = load("tests/fixtures/resolved/codes/brother.json");
        Brother {
            profile: effective.get("profile").clone(),
            codes: codes.get("codes").items().to_vec(),
            machine: effective.get("machine").clone(),
        }
    }

    /// The profile with `value` at `member` of its `part`; [`Json::Null`] takes the member away.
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

    fn context(&self, params: &str, program: &[&str]) -> Json {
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
        with(&context, "machine", self.machine.clone())
    }

    /// `line reason` of the blocks behind the second line the Backplot does not draw.
    fn not_drawn(&self, program: &[&str]) -> Vec<String> {
        let lines: Vec<String> = program.iter().map(|line| line.to_string()).collect();
        let plot = backplot::compute(&self.context("{}", program), &lines).expect("a backplot");
        let plot = Json::parse(&plot).expect("a JSON answer");
        let rows = plot.get("notDrawn").items().iter();
        rows.filter(|row| row.get("line").as_int() > Some(2))
            .map(|row| {
                let reason = row.get("reason").as_str().unwrap_or("");
                format!("{} {}", row.get("line").dump(), reason)
            })
            .collect()
    }

    fn run(&self, command: &str, params: &str, program: &[&str]) -> Answer {
        let context = self.context(params, program);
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
    // E is the feed for the part W and L the one for the part V (C p. 156, 160, 163). Both are
    // left, and the list says so.
    let brother = Brother::new();
    for code in ["G81", "G82", "G86", "G181", "G182", "G186"] {
        let first = format!("G99 {code} X10. Y5. Z-10. R2. F300. W3. E200. V1. L100.");
        let program = ["G90 G54", first.as_str(), "X20. E150. L80.", "G80"];
        let answer = brother.run("scale_feed", r#"{"percent": 50}"#, &program);
        assert!(
            answer.text()[1].contains("F150. W3. E200. V1. L100."),
            "{code}"
        );
        assert_eq!(answer.text()[2], "X20. E150. L80.");
        let messages = answer.messages();
        for word in ["2 E200.", "2 L100.", "3 E150.", "3 L80."] {
            assert!(
                messages.contains(&format!("{word} is a feed of its own in {code}: ")),
                "{word}: {messages}"
            );
        }
    }
    // E is the feed on the way back of the boring cycles (C p. 159, 165).
    for code in ["G85", "G89", "G185", "G189"] {
        let first = format!("G99 {code} X10. Y5. Z-10. R2. F300. E200.");
        let program = ["G90 G54", first.as_str(), "G80"];
        let answer = brother.run("scale_feed", r#"{"percent": 50}"#, &program);
        assert!(answer.text()[1].ends_with("F150. E200."), "{code}");
        assert!(answer
            .messages()
            .contains(&format!("2 E200. is a feed of its own in {code}: ")));
    }
    // The L of a call is a count.
    let call = ["G90 G54", "M98 P1 L3", "G1 X4. F200."];
    let answer = brother.run("scale_feed", r#"{"percent": 50}"#, &call);
    assert_eq!(answer.messages(), "");
}

#[test]
fn the_drilling_feed_of_a_drill_and_tap_cycle_is_named_beside_its_pitch() {
    // E is the feed for the part Q in front of the thread, whose pitch is I (C p. 162, 163).
    let brother = Brother::new();
    for code in ["G177", "G178"] {
        let first = format!("G98 {code} X10. Y5. Z-10. R2. Q3. I1. S1000 E300.");
        let program = ["G90 G54", first.as_str(), "X20. E200.", "G80"];
        let answer = brother.run("scale_feed", r#"{"percent": 50}"#, &program);
        assert_eq!(answer.text(), program);
        let messages = answer.messages();
        assert!(messages.contains(&format!("2 E300. is a feed of its own in {code}: ")));
        assert!(messages.contains(&format!("3 E200. is a feed of its own in {code}: ")));
    }
}

#[test]
fn a_cycle_with_a_second_feed_is_turned_mirrored_and_moved() {
    // E is no position: the block is taken like one without it.
    let brother = Brother::new();
    let turn = r#"{"cx": 0, "cy": 0, "angle": 90, "decimals": "keep"}"#;
    let flip = r#"{"about": "y-axis", "px": 0, "py": 0, "angle": 0, "decimals": "keep"}"#;
    let shift = r#"{"dx": 0, "dy": 0, "dz": 10, "decimals": "keep"}"#;
    for (code, rest) in [
        ("G81", "F300. W3. E200. V1. L100."),
        ("G85", "F300. E200."),
        ("G177", "Q3. I1. S1000 E300."),
    ] {
        let first = format!("G98 {code} X10. Y5. Z-10. R2. {rest}");
        let program = ["G90 G17 G54", first.as_str(), "X20. Y7. E150.", "G80"];
        for (command, params, place, next) in [
            ("rotate", turn, "X-5. Y10. Z-10. R2.", "X-7. Y20. E150."),
            ("mirror", flip, "X-10. Y5. Z-10. R2.", "X-20. Y7. E150."),
            ("translate", shift, "X10. Y5. Z0. R12.", "X20. Y7. E150."),
        ] {
            let answer = brother.run(command, params, &program);
            let moved = format!("G98 {code} {place} {rest}");
            assert_eq!(
                answer.text(),
                [program[0], &moved, next, program[3]],
                "{command}"
            );
        }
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
    let brother = Brother::new();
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
    let plain = Brother::new().field("toolCall", "next", Json::Null);
    let answer = plain.run("tool_list", "{}", &program[..5]);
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
    let brother = Brother::new();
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
    // With P alone the time in X is not counted.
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
    let brother = Brother::new();
    brother.expand(&program).refused(&["5 start-unknown"]);
    // Without the mark the expansion returns to a level the tool left long ago.
    let plain = Brother::new().entry("M410", "sets", Json::Null);
    assert!(plain.expand(&program).text().contains(&"G0 Z20."));
    // Z written again: the hole is expanded, and X and Y were never lost.
    program.insert(4, "G43 Z30. H1");
    assert!(brother.expand(&program).text().contains(&"G0 Z30."));

    // A distance behind it starts from no position of the program.
    let shift = r#"{"dx": 0, "dy": 0, "dz": 10, "decimals": "keep"}"#;
    let program = ["G90 G17 G54", "G0 X0. Y0. Z20.", "M411", "G91 Z5.", "G90"];
    let answer = brother.run("translate", shift, &program);
    assert_eq!(answer.text(), program);
    assert_eq!(answer.findings().len(), 1, "{}", answer.messages());
}

/// `M200` checks the tool with a move of its own and a move back. No page of the CNC-C00 says
/// where Z stands behind it (NC programming, 2013, p. 284-286: the name only); on the older
/// control it goes to a height a parameter holds (TC-31A installation, 2006, p. 697-702). So the
/// height above it is no level to go back to. `M203 P…` runs a subprogram like `M98`
/// (S500X1/S700X1 operation, 2005, p. 628), and that leaves no axis known.
#[test]
fn a_tool_breakage_check_leaves_the_height_open() {
    let program = |check: &'static str| {
        vec![
            "G90 G17 G54",
            "G0 X0. Y0. Z20.",
            check,
            "M3 S1000",
            "G98 G81 X10. Y5. Z-10. R2. F300.",
            "G80",
        ]
    };
    let brother = Brother::new();
    for check in ["M200", "M203 P9000"] {
        let refused = brother.expand(&program(check));
        refused.refused(&["5 start-unknown"]);
        for word in ["zero", "home", "reference", "machine"] {
            assert!(!refused.messages().contains(word), "{check}: {word}");
        }
        let mut written = program(check);
        written.insert(4, "G43 Z30. H1");
        let answer = brother.expand(&written);
        assert!(answer.text().contains(&"G0 Z30."), "{check}");
    }
    // Without the marks the expansion goes back to the height above the check.
    let plain = Brother::new()
        .entry("M200", "sets", Json::Null)
        .entry("M203", "call", Json::Null)
        .entry("M203", "params", Json::Null);
    for check in ["M200", "M203 P9000"] {
        let answer = plain.expand(&program(check));
        assert!(answer.text().contains(&"G0 Z20."), "{check}");
    }
    // `M201` checks where the tool stands: nothing is lost.
    let answer = brother.expand(&program("M201"));
    assert!(answer.text().contains(&"G0 Z20."));

    // A distance from an unknown height is not in the ranges, and Translate leaves it.
    let program = ["G90 G17 G54", "G0 X0. Y0. Z20.", "M200", "G91 Z5.", "G90"];
    let extents = brother.run("extents", "{}", &program);
    assert_eq!(extents.findings(), ["4 incremental-start"]);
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
    let brother = Brother::new();
    let rows = |dialect: &Brother, program: &[&str]| {
        let answer = dialect.run("program_checks", "{}", program);
        answer.rows(&["line", "checkId"])
    };
    assert!(rows(&brother, &list).is_empty());
    let plain = Brother::new().field("program", "callsAfterEnd", Json::Null);
    assert_eq!(rows(&plain, &list), ["5 programFrame"]);
    // Anything else behind the end still never runs.
    for last in ["G0 X5.", "M98 P#1"] {
        let program = [&list[..], &[last]].concat();
        assert_eq!(rows(&brother, &program), ["7 programFrame"], "{last}");
    }
}

// ---------------------------------------------------------------------------
// Address Arithmetic
// ---------------------------------------------------------------------------

#[test]
fn a_level_under_i_or_j_is_no_arc_centre() {
    // I and J of the cycle for two walls are positions in Z (C p. 163, 164).
    let brother = Brother::new();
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
    let brother = Brother::new();
    let program = ["G90 G17 G54", "M19 R90. X10."];
    let answer = brother.double(r#"["X", "R"]"#, &program);
    assert_eq!(answer.text(), ["G90 G17 G54", "M19 R90. X20."]);
    assert_eq!(answer.findings(), ["2 angle"]);
}

/// `G120` goes to a point given as distances from the position a measurement has stored, whatever
/// `G90` or `G91` says (CNC-C00 NC programming, 2012, p. 246). Every command treats it as it did, as
/// a place outside the program's coordinates, and none calls it a machine position, a return to
/// the reference point or a position of the program any more.
#[test]
fn a_measured_point_is_named_as_what_it_is() {
    let mut brother = Brother::new();
    let program = [
        "G90 G17 G54",
        "G0 X0. Y0. Z50.",
        "G121 X0. Y0. I5. J5. Z-5. R20. Q1",
        "G120 X10. Y0. Z5. Q1",
        "G0 X20. Y0. Z50.",
    ];
    let without: Vec<&str> = [&program[..2], &program[3..]].concat();
    let says_nothing_wrong = |command: &str, answer: &Answer| {
        let message = answer.payload.get("message").as_str().unwrap_or("");
        let text = format!("{}{message}", answer.messages()).to_lowercase();
        for wrong in ["machine coord", "machine position", "reference point"] {
            assert!(!text.contains(wrong), "{command}: {text}");
        }
        assert!(text.contains("measured"), "{command}: {text}");
    };
    let shift = |axis: &str| format!(r#"{{"{axis}": 10, "decimals": "keep"}}"#);
    let turn = r#"{"cx": 0, "cy": 0, "angle": 90, "decimals": "keep"}"#;
    let flip = r#"{"about": "y-axis", "px": 0, "py": 0, "angle": 0, "decimals": "keep"}"#;

    // Refused as before, with the reason of its own.
    for (command, params) in [
        ("translate", shift("dx")),
        ("rotate", turn.to_string()),
        ("mirror", flip.to_string()),
    ] {
        let answer = brother.run(command, &params, &without);
        answer.refused(&["3 measured-point"]);
        says_nothing_wrong(command, &answer);
    }
    // Left as before where the command does not change its words.
    let still = ["G90 G17 G54", "G0 X0. Y0. Z50.", "G120 Z5. Q1"];
    for (command, params) in [("rotate", turn), ("mirror", flip)] {
        let answer = brother.run(command, params, &still);
        assert_eq!(answer.text()[2], still[2], "{command}");
        assert_eq!(answer.findings(), ["3 measured-position"], "{command}");
        says_nothing_wrong(command, &answer);
    }
    let answer = brother.run(
        "translate",
        &shift("dy"),
        &["G90 G54 G0 Y0.", "G120 X10. Q1"],
    );
    assert_eq!(answer.text(), ["G90 G54 G0 Y10.", "G120 X10. Q1"]);
    assert_eq!(answer.findings(), ["2 measured-position"]);
    says_nothing_wrong("translate", &answer);
    let answer = brother.double(r#"["X"]"#, &without);
    assert_eq!(answer.text()[2], without[2]);
    assert!(answer
        .findings()
        .contains(&"3 measured-position".to_string()));
    says_nothing_wrong("address_arithmetic", &answer);

    // The reports: not resolved, no row of a machine position, and no travel.
    let answer = brother.run("extents", "{}", &without);
    assert_eq!(answer.findings(), ["3 measured-position"]);
    says_nothing_wrong("extents", &answer);
    assert!(!answer.rows(&["scope"]).contains(&"machine".to_string()));
    let time = r#"{"motionUnits": "mm", "rapidX": 30000, "rapidY": 30000, "rapidZ": 30000,
                   "rapidKind": "straight", "toolChange": 4}"#;
    let answer = brother.run("time_estimate", time, &without);
    // The findings of lines 2 and 4 list every cause a start can be unknown for; line 3 has its own.
    let own: Vec<&str> = answer
        .payload
        .get("findings")
        .items()
        .iter()
        .filter(|finding| finding.get("line").as_int() == Some(3))
        .filter_map(|finding| finding.get("message").as_str())
        .collect();
    assert_eq!(own.len(), 1, "{own:?}");
    assert!(own[0].contains("counted from a measured position (G120)"));
    assert!(brother
        .not_drawn(&without)
        .contains(&"3 measured-position".to_string()));
    brother.machine = with(
        &brother.machine,
        "limits",
        json(r#"{"units": "mm", "travel": {"X": {"min": -500, "max": 500}}}"#),
    );
    let far = ["G90 G54 G0 X0.", "G120 X1200. Q1", "G53 X900."];
    let answer = brother.run("program_checks", "{}", &far);
    let travel: Vec<String> = answer.rows(&["checkId", "line"]);
    assert!(travel.contains(&"travelLimit 3".to_string()), "{travel:?}");
    assert!(!travel.contains(&"travelLimit 2".to_string()), "{travel:?}");
}

/// The third centre letter is the height of one turn (C p. 41 to 45), so `K2.` over a rise of
/// 6 mm is a cone of three turns, not the half turn between its end points. Extents and
/// Statistics and Time took it for that half turn; no command follows it now, as with `L`.
#[test]
fn a_cone_by_the_third_centre_letter_is_no_plain_arc() {
    let brother = Brother::new();
    let program = |arc: &'static str| ["G90 G17 G54", "G0 X0. Y0. Z0.", arc, "G1 X50."];
    let time = r#"{"motionUnits": "mm", "rapidX": 30000, "rapidY": 30000, "rapidZ": 30000,
                   "rapidKind": "straight", "toolChange": 4}"#;
    for arc in [
        "G2 X20. Y0. Z-6. I5. J0. K2. F100.",
        "G2 X20. Y0. Z-6. I10. K#1 F100.",
        "G2 X20. Y0. Z-6. I5. J0. L3 F100.",
        "G18 G2 X20. Z0. Y6. I5. K0. J2. F100.",
        "G19 G2 Y20. Z0. X6. J5. K0. I2. F100.",
    ] {
        let extents = brother.run("extents", "{}", &program(arc));
        assert_eq!(extents.findings(), ["3 arc"], "{arc}");
        let open: Vec<i64> = extents
            .payload
            .get("rows")
            .items()
            .iter()
            .filter(|row| row.get("scope").as_str() == Some("program"))
            .filter_map(|row| row.get("unresolved").as_int())
            .collect();
        assert_eq!(open.iter().sum::<i64>(), 2, "{arc}");
        let estimate = brother.run("time_estimate", time, &program(arc));
        assert!(
            estimate
                .findings()
                .contains(&"3 position-unknown".to_string()),
            "{arc}"
        );
        assert_eq!(brother.not_drawn(&program(arc)), ["3 arc"], "{arc}");
    }
    // No height, or a centre letter of the plane itself: the arc between the end points.
    for arc in [
        "G2 X20. Y0. Z-6. I10. J0. F100.",
        "G2 X20. Y0. Z-6. I10. J0. K0. F100.",
        "G18 G2 X20. Z0. I10. K1. F100.",
    ] {
        let extents = brother.run("extents", "{}", &program(arc));
        assert!(extents.findings().is_empty(), "{arc}");
        assert!(brother.not_drawn(&program(arc)).is_empty(), "{arc}");
    }
}

// ---------------------------------------------------------------------------
// 5d-19: hole patterns under a stored cycle, and the axis words of `M98`
// ---------------------------------------------------------------------------

/// `axis min max unresolved` of the program's own rows of Extents.
fn ranges(answer: &Answer) -> Vec<String> {
    answer
        .rows(&["scope", "axis", "min", "max", "unresolved"])
        .iter()
        .filter_map(|row| row.strip_prefix("program ").map(str::to_string))
        .collect()
}

/// The lines of the segments and arcs the Backplot draws.
fn drawn(brother: &Brother, program: &[&str]) -> Vec<i64> {
    let lines: Vec<String> = program.iter().map(|line| line.to_string()).collect();
    let plot = backplot::compute(&brother.context("{}", program), &lines).expect("a backplot");
    let plot = Json::parse(&plot).expect("a JSON answer");
    let lines = plot.get("seg").get("line").items().iter();
    lines.filter_map(|line| line.as_int()).collect()
}

const TIME: &str = r#"{"motionUnits": "mm", "rapidX": 30000, "rapidY": 30000, "rapidZ": 30000,
                      "rapidKind": "straight", "toolChange": 4}"#;

/// The control works out the points of the block and drills the stored cycle at each (C p. 188 to
/// 192). gEdit gave no position of the holes.
#[test]
fn a_hole_pattern_drills_the_stored_cycle_at_every_point() {
    let brother = Brother::new();
    let store = "G81 R2. Z-10. F1000 K0";
    for (block, x, y) in [
        // Six holes of the manual's example (C p. 192); the centre is no hole.
        (
            "G36 X100. Y0. I50. J0. K6 P6.",
            "50 150",
            "-43.3013 43.3013",
        ),
        // Three of twelve parts, counter-clockwise from 30 degrees.
        ("G36 X100. Y0. I50. J30. K3 P12", "100 143.3013", "0 50"),
        ("G37 X20. Y20. I20. J90. K3", "0 20", "0 60"),
        ("G38 X20. Y20. I10. J-15. K3", "0 40", "-10 20"),
        // One hole where the count is left out.
        ("G38 X20. Y20. I10. J-15.", "0 20", "0 20"),
        ("G39 X10. Y10. I20. J25. K4 P3 Q0.", "0 70", "0 60"),
        // Turned by 90 degrees: X runs along Y, Y against X.
        ("G39 X10. Y10. I20. J25. K4 P3 Q90.", "-40 10", "0 70"),
    ] {
        let program = ["G90 G17 G54 G98", "G0 X0. Y0. Z50.", store, block, "G80"];
        let answer = brother.run("extents", "{}", &program);
        let x = if block.contains("X100.") {
            // The program itself starts at X0.
            format!("0 {}", x.split(' ').nth(1).unwrap())
        } else {
            x.to_string()
        };
        assert_eq!(
            ranges(&answer),
            [
                format!("X {x} 0"),
                format!("Y {y} 0"),
                "Z -10 50 0".to_string()
            ],
            "{block}: {}",
            answer.payload.dump()
        );
        assert!(
            answer.findings().is_empty(),
            "{block}: {}",
            answer.messages()
        );
    }
}

/// `X` and `Y` left out are the place the tool stands at (C p. 188).
#[test]
fn a_hole_pattern_without_a_datum_starts_where_the_tool_stands() {
    let brother = Brother::new();
    let program = [
        "G90 G17 G54 G99",
        "G0 X30. Y40. Z50.",
        "G81 R2. Z-10. F1000 K0",
        "N20 G37 I10. J0. K3 (ROW)",
        "X100.",
        "G80",
    ];
    let answer = brother.run("extents", "{}", &program);
    assert_eq!(ranges(&answer), ["X 30 100 0", "Y 40 40 0", "Z -10 50 0"]);
    // A row of holes leaves the tool at its last one: the next block is a plain move there.
    assert!(brother.not_drawn(&program).is_empty());
    let lines = drawn(&brother, &program);
    // Three moves for each hole: to it (the first: down to R), the feed, the way out.
    assert_eq!(lines.iter().filter(|line| **line == 4).count(), 9);
    assert_eq!(lines.iter().filter(|line| **line == 5).count(), 3);
}

/// What the block does not say in numbers stays "not resolved", with its line.
#[test]
fn a_hole_pattern_that_cannot_be_worked_out_is_listed() {
    let brother = Brother::new();
    let store = "G81 R2. Z-10. F1000 K0";
    for (head, block) in [
        ("G90 G17 G54 G98", "G36 X100. Y0. I#1 J0. K6 P6."),
        ("G90 G17 G54 G98", "G36 X100. Y0. I50. J0. K#2 P6."),
        ("G90 G17 G54 G98", "G36 X100. Y0. I50. J0. P6."),
        ("G90 G17 G54 G98", "G36 X100. Y0. I50. J0. K6"),
        ("G90 G17 G54 G98", "G39 X0. Y0. I20. J25. K4 P3"),
        ("G90 G17 G54 G98", "G39 X0. Y0. I1. J1. K999 P999 Q0."),
        ("G90 G17 G54 G98", "G91 G37 X0. Y0. I20. J0. K4"),
        ("G90 G17 G54 G98", "G37 X0. Y0. I20. J0. K4 M8"),
    ] {
        let program = [head, "G0 X0. Y0. Z50.", store, block, "G80"];
        let answer = brother.run("extents", "{}", &program);
        assert_eq!(answer.findings(), ["4 cycle"], "{block}");
        assert_eq!(brother.not_drawn(&program), ["4 cycle"], "{block}");
    }
    // A pattern without a cycle: no manual page says what the block does then.
    let program = [
        "G90 G17 G54 G98",
        "G0 X0. Y0. Z50.",
        "G36 X100. Y0. I50. J0. K6 P6.",
    ];
    let answer = brother.run("extents", "{}", &program);
    assert_eq!(answer.findings(), ["3 cycle"]);
    assert_eq!(ranges(&answer)[2], "Z 50 50 1");
}

/// The order of the holes of a grid stands in a figure of the manual only (C p. 191): Extents
/// counts the holes, the Backplot does not draw a path between them, and the tool stands nowhere
/// known afterwards.
#[test]
fn the_position_after_a_grid_is_not_known() {
    let brother = Brother::new();
    let program = [
        "G90 G17 G54 G98",
        "G0 X0. Y0. Z50.",
        "G81 R2. Z-10. F1000 K0",
        "G39 X10. Y10. I20. J25. K4 P3 Q0.",
        "G80",
        "G91 X5.",
    ];
    let answer = brother.run("extents", "{}", &program);
    assert_eq!(
        answer.findings(),
        ["6 incremental-start"],
        "{}",
        answer.messages()
    );
    assert_eq!(ranges(&answer)[0], "X 0 70 1");
    assert_eq!(
        brother.not_drawn(&program),
        ["4 cycle", "6 incremental-start"]
    );
    assert!(!drawn(&brother, &program).contains(&4));
    // After a row of holes the last one is the start.
    let row = [&program[..3], &["G37 X10. Y10. I20. J0. K4"], &program[4..]].concat();
    let answer = brother.run("extents", "{}", &row);
    assert!(answer.findings().is_empty(), "{}", answer.messages());
    assert_eq!(ranges(&answer)[0], "X 0 75 0");
}

/// Statistics and Time does not time a pattern: it lists the block.
#[test]
fn a_hole_pattern_is_listed_as_not_timed() {
    let brother = Brother::new();
    let program = [
        "G90 G17 G54 G98",
        "G0 X0. Y0. Z50.",
        "G81 R2. Z-10. F1000 K0",
        "G36 X0. Y0. I50. J0. K6 P6.",
        "G80",
    ];
    let answer = brother.run("time_estimate", TIME, &program);
    assert_eq!(answer.findings(), ["2 position-unknown", "4 cycle"]);
}

/// Expand Drilling Cycles still leaves the pattern as it is: the holes are for the reports.
#[test]
fn a_hole_pattern_is_not_written_out() {
    let program = [
        "G90 G17 G54 G98",
        "G0 X0. Y0. Z50.",
        "G81 R2. Z-10. F1000 K0",
        "G37 X0. Y0. I20. J0. K4",
        "G80",
    ];
    let answer = Brother::new().expand(&program);
    assert_eq!(answer.text(), program);
}

/// `X`, `Y` and `Z` of an `M98` block carry out no motion (C p. 253, note 8). Extents counted
/// them, and Statistics and Time took the next move from there.
#[test]
fn the_axis_words_of_a_call_move_nothing() {
    let brother = Brother::new();
    let program = [
        "G90 G17 G54",
        "G0 X0. Y0. Z50.",
        "M98 P100 X99. Y88. Z-77.",
        "G1 X10. F100.",
        "M30",
    ];
    let answer = brother.run("extents", "{}", &program);
    assert_eq!(ranges(&answer), ["X 0 10 0", "Y 0 0 0", "Z 50 50 0"]);
    assert_eq!(answer.findings(), ["3 call"]);
    // The row quotes the block as it is written.
    let row = answer.messages();
    assert!(row.contains("M98 P100 X99. Y88. Z-77."), "{row}");
    // 10 mm from X0, not 89 mm from X99.
    let answer = brother.run("time_estimate", TIME, &program);
    let message = answer.payload.get("message").as_str().unwrap_or("");
    assert!(message.contains("feed 0:06.0"), "{message}");
    assert_eq!(
        brother.not_drawn(&program),
        ["3 called-program", "4 start-unknown"]
    );
    assert!(!drawn(&brother, &program).contains(&3));

    // A program of the file is followed from where the caller stands, with or without the words.
    let followed = |call: &str| {
        let program = [
            "G90 G17 G54",
            "G0 X0. Y0. Z50.",
            call,
            "M30",
            "O100",
            "G91 X5.",
            "M99",
        ];
        ranges(&brother.run("extents", "{}", &program))
    };
    assert_eq!(followed("M98 P100 X99."), followed("M98 P100"));

    // Any other block moves as before, also one that names the call in a comment.
    let program = ["G90 G17 G54", "G0 X0. Y0. Z50.", "X98. (M98)"];
    let answer = brother.run("extents", "{}", &program);
    assert_eq!(ranges(&answer)[0], "X 0 98 0");
}

/// Without a `G17` in the program the plane is not known, and so is nothing a pattern leaves.
#[test]
fn a_hole_pattern_without_a_plane_code_is_listed() {
    let brother = Brother::new();
    for pattern in [
        "G36 X10. Y10. I50. J0. K6 P6.",
        "G39 X10. Y10. I5. J5. K3 P2 Q0.",
    ] {
        for store in ["G81 Z-10. R2. F100. K0", "G81 X5. Y5. Z-10. R2. F100."] {
            let program = ["G90 G98 G0 X0. Y0. Z10.", store, pattern, "G80", "G91 X5."];
            let answer = brother.run("extents", "{}", &program);
            let found = answer.findings();
            assert!(found.contains(&"3 cycle".to_string()), "{found:?}");
            // Nor is the place the next increment starts from.
            assert!(
                found.contains(&"5 incremental-start".to_string()),
                "{found:?}"
            );
        }
    }
}
