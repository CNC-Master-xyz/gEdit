//! Mazak EIA/ISO in G-code series T (Integrex IV, Matrix), a child of the Fanuc lathe: what its
//! programs need from the built-in commands, on the shipped profile and code file as the app
//! resolves them.
//!
//! The first tests hold the seven faults a program of this control meets when it is read as Fanuc
//! lathe or as Mazak milling (`docs/planning/syntax/mazak-integrex.md` §5), each with the reading
//! that shows the fault. Where a result rests on one mark or field of the data, the test also runs
//! on a copy of the context without it.
//!
//! Page numbers: `MX` is the EIA/ISO programming manual of the Mazatrol Matrix (H740PB0031E).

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

struct Series {
    id: &'static str,
    profile: Json,
    codes: Vec<Json>,
    machine: Json,
}

impl Series {
    fn new() -> Series {
        Series::of("mazak-t", "mazak-t", "defaults")
    }

    /// The same program read by another profile.
    fn of(id: &'static str, codes: &str, view: &str) -> Series {
        let effective = load(&format!(
            "tests/fixtures/resolved/effective/{id}/{view}.json"
        ));
        let codes = load(&format!("tests/fixtures/resolved/codes/{codes}.json"));
        Series {
            id,
            profile: effective.get("profile").clone(),
            codes: codes.get("codes").items().to_vec(),
            machine: effective.get("machine").clone(),
        }
    }

    fn lathe() -> Series {
        Series::of("fanuc-lathe", "fanuc-lathe", "defaults")
    }

    fn milling() -> Series {
        Series::of("mazak", "mazak", "defaults")
    }

    /// The profile with `value` at `member` of its `part`; [`Json::Null`] takes the member away.
    fn field(mut self, part: &str, member: &str, value: Json) -> Series {
        let part_with = with(self.profile.get(part), member, value);
        self.profile = with(&self.profile, part, part_with);
        self
    }

    /// The entry `code` with `value` at `key`; [`Json::Null`] takes the key away.
    fn entry(mut self, code: &str, key: &str, value: Json) -> Series {
        let entry = self
            .codes
            .iter_mut()
            .find(|entry| entry.get("code").as_str() == Some(code))
            .unwrap_or_else(|| panic!("no entry {code}"));
        *entry = with(entry, key, value);
        self
    }

    fn run(&self, command: &str, params: &str, program: &[&str]) -> Answer {
        self.part(command, params, program, None)
    }

    /// The run on the lines `selected` (from, to) with the rest of the program around them.
    fn part(
        &self,
        command: &str,
        params: &str,
        program: &[&str],
        selected: Option<(usize, usize)>,
    ) -> Answer {
        let texts =
            |lines: &[&str]| Json::Arr(lines.iter().map(|line| Json::from(*line)).collect());
        let (from, to) = selected.unwrap_or((1, program.len()));
        let mut input = Obj::new();
        let scope = if selected.is_some() {
            "selection"
        } else {
            "document"
        };
        input.insert("scope", Json::from(scope));
        input.insert("startLine", Json::Int(from as i64));
        input.insert("endLine", Json::Int(to as i64));
        if selected.is_some() {
            input.insert("precedingLines", texts(&program[..from - 1]));
            input.insert("followingLines", texts(&program[to..]));
        }
        let mut context = json(
            r#"{"contract": 2,
                "document": {"path": null, "name": "input.nc", "encoding": "utf-8",
                             "hasBom": false, "lineEnding": "lf", "modified": false},
                "cursor": {"line": 1, "column": 1}}"#,
        );
        let document = with(context.get("document"), "profile", Json::from(self.id));
        context = with(&context, "document", document);
        context = with(&context, "input", Json::Obj(input));
        context = with(&context, "params", json(params));
        context = with(&context, "profile", self.profile.clone());
        context = with(&context, "codes", Json::Arr(self.codes.clone()));
        context = with(&context, "machine", self.machine.clone());
        let input: Vec<String> = program[from - 1..to]
            .iter()
            .map(|line| line.to_string())
            .collect();
        if command == "backplot" {
            let drawn = gedit_nc::backplot::compute(&context, &input).expect("a backplot");
            return Answer {
                before: input,
                payload: Json::parse(&drawn).expect("a JSON answer"),
            };
        }
        let outcome = commands::run(command, &context, &input).expect("a command");
        assert_eq!((outcome.code, outcome.stderr.as_str()), (0, ""));
        Answer {
            before: input,
            payload: Json::parse(&outcome.stdout).expect("a JSON answer"),
        }
    }
}

const HALF: &str = r#"{"percent": 50}"#;
const Z1: &str = r#"{"dz": "1"}"#;
const ADD_Z: &str = r#"{"operation": "add", "operand": 1, "addresses": ["Z"]}"#;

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

/// `program` with the lines `changed` (from 1) in place of its own.
fn changed(program: &[&str], changed: &[(usize, &str)]) -> Vec<String> {
    let mut lines: Vec<String> = program.iter().map(|line| line.to_string()).collect();
    for (line, text) in changed {
        lines[line - 1] = text.to_string();
    }
    lines
}

// ---------------------------------------------------------------------------
// Read as Fanuc lathe: four faults
// ---------------------------------------------------------------------------

#[test]
fn a_side_tap_keeps_its_speed() {
    // MX 301-304: G88.2 is a synchronous tap on the side. The Fanuc lathe has no such code, so
    // its S was scaled and, with a feed per minute, the pitch with it.
    let program = ["G97 S400 M203", "G88.2 X60. Z-12. R2. F1.25", "G80"];
    let answer = Series::new().run("scale_speed", HALF, &program);
    assert_eq!(answer.text(), program);
    assert!(answer
        .messages()
        .contains("tapping block on line 2 (G88.2)"));

    let lathe = Series::lathe().run("scale_speed", HALF, &program);
    assert_eq!(lathe.text()[0], "G97 S200 M203");
}

#[test]
fn the_change_block_of_the_upper_turret_is_a_tool() {
    // MX 139: the first T is the tool the change loads, the second the one it makes ready.
    let program = ["T001T002M6 D001", "S800 M3", "T002T003M6 D002", "M30"];
    let answer = Series::new().run("tool_list", "{}", &program);
    assert_eq!(answer.rows(&["tool", "line"]), ["T1 1", "T2 3"]);
    let checks = Series::new().run("program_checks", "{}", &program);
    assert_eq!(checks.rows(&["line", "message"]), Vec::<String>::new());

    let lathe = Series::lathe().run("tool_list", "{}", &program);
    assert_eq!(lathe.rows(&["tool"]), Vec::<String>::new());
}

#[test]
fn the_radius_values_below_g122_1_are_left() {
    // MX 49-50: from G122.1 to G123.1 X is a radius.
    let program = ["G122.1", "G1 X20. Z-5. F0.2", "G123.1", "G1 X20. Z-5."];
    let add = r#"{"operation": "add", "operand": 1, "addresses": ["X"]}"#;
    let answer = Series::new().run("address_arithmetic", add, &program);
    assert_eq!(answer.text(), changed(&program, &[(4, "G1 X21. Z-5.")]));
    let answer = Series::new().run("translate", r#"{"dx": "1"}"#, &program);
    answer.refused(&["1 frame", "2 frame"]);
    let answer = Series::new().run("extents", "{}", &program);
    assert!(answer.messages().contains("frame of G122.1 (line 1)"));

    // The Fanuc lathe does not know the code: with the code above the selection it moves the line.
    let lathe = Series::lathe().part("address_arithmetic", add, &program, Some((2, 2)));
    assert_eq!(lathe.text(), ["G1 X21. Z-5. F0.2"]);
    let own = Series::new().part("address_arithmetic", add, &program, Some((2, 2)));
    assert_eq!(own.text(), own.before);
}

#[test]
fn the_part_of_the_second_turret_runs_behind_the_first_m30() {
    // MX 467-469, 478-482: each part of the file ends with its own M30.
    let program = [
        "O100",
        "G109 L1",
        "G0 X50. Z2.",
        "M30",
        "G109 L2",
        "G0 X40. Z2.",
        "M30",
    ];
    let answer = Series::new().run("program_checks", "{}", &program);
    assert_eq!(answer.rows(&["line", "message"]), Vec::<String>::new());

    let never = "it never runs";
    let without = Series::new().field("program", "partStart", Json::Null);
    let answer = without.run("program_checks", "{}", &program);
    assert!(answer
        .rows(&["message"])
        .iter()
        .any(|row| row.contains(never)));
    let lathe = Series::lathe().run("program_checks", "{}", &program);
    assert!(lathe
        .rows(&["message"])
        .iter()
        .any(|row| row.contains(never)));
}

#[test]
fn a_line_behind_the_last_m30_still_never_runs() {
    // Between the M30 and the next G109 as well: the code of the part comes first.
    for program in [
        vec!["O100", "G0 X50. Z2.", "M30", "G0 X40. Z2."],
        vec!["O100", "G109 L1", "M30", "G0 X40. Z2.", "G109 L2", "M30"],
        vec!["O100", "G109 L1", "M30", "G109 L2", "M30", "G0 X40. Z2."],
    ] {
        let answer = Series::new().run("program_checks", "{}", &program);
        let rows = answer.rows(&["message"]);
        assert_eq!(rows.len(), 1, "{program:?}: {rows:?}");
        assert!(rows[0].starts_with("G0 X40. Z2.: after the program end M30"));
    }
}

// ---------------------------------------------------------------------------
// Read as Mazak milling: three faults
// ---------------------------------------------------------------------------

#[test]
fn the_lead_of_a_multi_pass_thread_is_not_scaled() {
    // MX 284-292: G76 cuts a thread here. In series M it is a fine-boring cycle.
    let program = ["G97 S600 M3", "G76 X27.546 Z-30. P1.227 Q0.3 F1.5"];
    let answer = Series::new().run("scale_feed", HALF, &program);
    assert_eq!(answer.text(), program);
    let milling = Series::milling().run("scale_feed", HALF, &program);
    assert_eq!(milling.text()[1], "G76 X27.546 Z-30. P1.227 Q0.3 F0.8");
}

#[test]
fn the_feed_and_the_speed_of_g88_stay() {
    // MX 295-299: G88 taps on the side here. In series M it bores.
    let program = ["G98 G97 S400 M203", "G88 X60. Z-12. R2. F500", "G80"];
    for command in ["scale_feed", "scale_speed"] {
        let answer = Series::new().run(command, HALF, &program);
        assert_eq!(answer.text(), program, "{command}");
    }
    let milling = Series::milling().run("scale_feed", HALF, &program);
    assert_eq!(milling.text()[1], "G88 X60. Z-12. R2. F250");
    let milling = Series::milling().run("scale_speed", HALF, &program);
    assert_eq!(milling.text()[0], "G98 G97 S200 M203");
}

// ---------------------------------------------------------------------------
// Taps and threads
// ---------------------------------------------------------------------------

#[test]
fn a_profile_based_on_this_one_keeps_its_threads_too() {
    // A shop writes a profile and a code file of its own on top of the shipped ones.
    let mut shop = Series::new();
    for (key, value) in [("id", "\"my-integrex\""), ("codes", "\"my-integrex\"")] {
        shop.profile = with(&shop.profile, key, json(value));
    }
    let program = ["G97 S600 M3", "G0 X30. Z5.", "G32 Z-20. F1.5"];
    for command in ["scale_feed", "scale_speed"] {
        assert_eq!(
            shop.run(command, HALF, &program).text(),
            program,
            "{command}"
        );
    }
}

/// Every form that cuts a thread or taps, and the words of it that stay.
const FORMS: [(&str, &[&str], &str); 13] = [
    (
        "G76",
        &["G76 P010060 R0.03", "G76 X27.546 Z-30. P1.227 Q0.3 F1.5"],
        "F1.5",
    ),
    ("G92", &["G92 X29. Z-10. F1.5", "X28.6"], "F1.5"),
    ("G32", &["G32 Z-10. F1.5"], "F1.5"),
    ("G32", &["G32 Z-10. E1.5"], "E1.5"),
    ("G34", &["G34 Z-10. F1.5 K0.1"], "F1.5"),
    ("G1.1", &["G1.1 X29. Z-10. F1.5 S30."], "F1.5"),
    ("G84", &["G84 X0. Z-10. R2. F1.5", "G80"], "F1.5"),
    (
        "G84.2",
        &["G84.2 X40. C0. Z-10. R2. F1.5", "C90.", "G80"],
        "F1.5",
    ),
    ("G88", &["G88 X30. Z-10. R2. F1.5", "G80"], "F1.5"),
    (
        "G88.2",
        &["G88.2 X30. C0. Z-10. R2. F1.5", "C90.", "G80"],
        "F1.5",
    ),
    ("G63", &["G63", "G1 Z-10. F1.5", "G64"], "F1.5"),
    ("G32", &["G1 F1.5", "G32 Z-10."], "F1.5"),
    ("G84", &["G1 F1.5", "G84 X0. Z-10. R2."], "F1.5"),
];

#[test]
fn every_thread_and_tap_keeps_what_it_runs_at() {
    // MX 100-101: the axes follow the spindle and the speed has to stay the same from the first
    // pass to the last. Both words are left and listed; the words of the turning moves are scaled.
    for (code, body, feed) in FORMS {
        let mut program = vec!["G99 G97 S400 M3"];
        program.extend(body);
        program.extend(["G0 X60. Z5.", "S900 M3", "G1 Z-20. F0.2"]);
        let last = program.len();
        for (command, name, one) in [
            ("scale_speed", "S400", (last - 1, "S450 M3")),
            ("scale_feed", feed, (last, "G1 Z-20. F0.1")),
        ] {
            let answer = Series::new().run(command, HALF, &program);
            assert_eq!(
                answer.text(),
                changed(&program, &[one]),
                "{body:?} {command}"
            );
            let messages = answer.messages();
            assert!(
                messages.contains(name) && messages.contains(code),
                "{messages}"
            );
        }
    }
}

#[test]
fn a_thread_below_the_selection_keeps_the_speed_above_it() {
    for (code, body, _) in FORMS {
        let mut program = vec!["G99 G97 S400 M3", "G0 X60. Z5."];
        program.extend(body);
        let answer = Series::new().part("scale_speed", HALF, &program, Some((1, 1)));
        assert_eq!(answer.text(), &program[..1], "{code}");
        assert!(answer.messages().contains(code), "{}", answer.messages());
    }
}

#[test]
fn address_arithmetic_leaves_the_feed_in_force_at_a_thread() {
    let half = r#"{"operation": "multiply", "operand": 0.5, "addresses": ["F"]}"#;
    let program = ["G99 G97 S400 M3", "G1 X30. F1.5", "G32 Z-10."];
    let answer = Series::new().run("address_arithmetic", half, &program);
    assert_eq!(answer.text(), program);
    assert!(answer.messages().contains("G32"), "{}", answer.messages());
}

#[test]
fn the_threads_of_the_fanuc_lathe_are_read_as_before() {
    // The speed of a thread block is scaled there, with a warning.
    let program = ["G97 S400 M3", "G76 X27.546 Z-30. P1227 Q300 F1.5"];
    let answer = Series::lathe().run("scale_speed", HALF, &program);
    assert_eq!(answer.text()[0], "G97 S200 M3");
}

// ---------------------------------------------------------------------------
// Positions: what moves and what is refused
// ---------------------------------------------------------------------------

/// The lines that put the positions below them out of reach: the code, the page and the code that
/// ends it, if there is one.
const FRAMES: [(&str, Option<&str>); 12] = [
    ("G53.5", Some("G52.5")),                            // MX 423-427
    ("G109 L1", None),                                   // MX 459, 467
    ("G110 X2", Some("G111")),                           // MX 460-463
    ("M562", Some("M563")),                              // MX 470
    ("M902", Some("M901")),                              // MX 461-462
    ("G122.1", Some("G123.1")),                          // MX 49-50
    ("G68.5 X0. Y0. Z50. I0 J1 K0 R30.", Some("G69.5")), // MX 436-438
    ("G12.1", Some("G13.1")),                            // MX 96
    ("G7.1 C25.", Some("G7.1 C0")),                      // MX 96-98
    ("G51.2 P2 Q1", Some("G50.2")),
    ("G114.3 D1 E2", Some("G113")),
    ("G5 P2", Some("G5 P0")),
];

#[test]
fn a_position_in_another_frame_is_never_moved() {
    for (open, _) in FRAMES {
        let program = ["G18 G97 G99", open, "G1 X40. Z-10. F0.2"];
        for (command, params) in [
            ("translate", Z1),
            ("mirror", "{}"),
            ("address_arithmetic", ADD_Z),
        ] {
            let answer = Series::new().run(command, params, &program);
            assert_eq!(answer.text(), program, "{open}: {command}");
            assert!(
                answer.findings().contains(&"2 frame".to_string()),
                "{open}: {command}"
            );
            // The code stands above the selection.
            let part = Series::new().part(command, params, &program, Some((3, 3)));
            assert_eq!(part.text(), part.before, "{open}: {command}, selected");
            assert_eq!(
                part.findings().last().map(String::as_str),
                Some("3 frame"),
                "{open}"
            );
        }
    }
}

#[test]
fn the_code_that_ends_a_frame_ends_that_one_only() {
    let line = "G0 X40. Z-10.";
    for (open, close) in FRAMES {
        let Some(close) = close else { continue };
        let program = [open, close, line];
        let answer = Series::new().part("translate", Z1, &program, Some((3, 3)));
        assert_eq!(answer.text(), ["G0 X40. Z-9."], "{open} {close}");
        for (other, end) in FRAMES {
            if other == open || end == Some(close) {
                continue;
            }
            let program = [other, open, close, line];
            let answer = Series::new().part("translate", Z1, &program, Some((4, 4)));
            assert_eq!(answer.text(), answer.before, "{close} ended {other}");
        }
    }
}

#[test]
fn a_block_whose_words_are_no_positions_of_this_program_is_refused() {
    for (line, reason) in [
        ("G71 A100 P10 Q20 U0.4 W0.1 F0.25", "call"), // MX 267-272
        ("G70 A100", "call"),
        ("G234.1 I20. J0. K4", "cycle-position"), // MX 305-309
        ("G2.1 X50. Z-10. I0 K0 P2", "frame"),    // MX 64-71
        ("G1.1 X50. Z-10. F2.", "frame"),         // MX 105-106
        ("G50 X100. Z100.", "coordinate-shift"),
        ("G10 L2 P1 X0. Z5.", "coordinate-shift"),
        ("G52 Z5.", "coordinate-shift"),
        ("G53.5 Z5.", "frame"),
        ("M98 P2000", "call"),
    ] {
        let answer = Series::new().run("translate", Z1, &["G0 X60. Z5.", line]);
        answer.refused(&[&format!("2 {reason}")]);
    }
}

/// The lines each command that only computes positions leaves out for a frame.
fn left_out(series: &Series, program: &[&str]) -> [Vec<i64>; 3] {
    let extents = series.run("extents", "{}", program);
    let frames = extents.payload.get("findings").items().iter();
    let frames = frames.filter(|row| row.get("reason").as_str() == Some("frame"));
    let extents = frames.filter_map(|row| row.get("line").as_int()).collect();
    let time = series.run("time_estimate", "{}", program);
    let unknown = time.payload.get("findings").items().iter();
    let unknown = unknown.filter(|row| {
        let text = row.get("message").as_str().unwrap_or("");
        text.contains("a move in a frame")
    });
    let time = unknown.filter_map(|row| row.get("line").as_int()).collect();
    let drawn = series.run("backplot", "{}", program);
    let missing = drawn.payload.get("notDrawn").items().iter();
    let missing = missing.filter(|row| row.get("reason").as_str() == Some("frame"));
    let backplot = missing.filter_map(|row| row.get("line").as_int()).collect();
    [extents, time, backplot]
}

#[test]
fn positions_in_the_mazatrol_system_are_not_worked_out() {
    // MX 425-427: G53.5 alone in a block puts the zero point where the set-up data say, and every
    // tool change moves it again. G52.5 goes back to the work offset.
    let program = [
        "G21 G18 G98",
        "G0 X40. Z5.",
        "G53.5",
        "G1 X42. Z-10. F200",
        "G52.5",
        "G0 X60. Z8.",
        "G1 Z-20. F200",
    ];
    assert_eq!(
        left_out(&Series::new(), &program),
        [vec![4], vec![4], vec![4]]
    );
    let answer = Series::new().run("extents", "{}", &program);
    assert_eq!(
        answer.rows(&["where", "min", "max"])[1],
        "Program -20 8",
        "the positions before and behind it count"
    );
}

#[test]
fn a_first_g52_5_below_a_position_leaves_the_rest() {
    // MX 424: parameter F114 bit 6 says whether a program starts in the work offset or in the
    // MAZATROL system, so what stands above the first G52.5 may count from another zero point.
    let program = ["G21 G18 G98", "G0 X40. Z5.", "G52.5", "G1 X42. Z-10. F200"];
    for command in ["translate", "mirror"] {
        let params = if command == "translate" { Z1 } else { "{}" };
        let answer = Series::new().run(command, params, &program);
        answer.refused(&["4 frame"]);
        let part = Series::new().part(command, params, &program, Some((4, 4)));
        part.refused(&["4 frame"]);
        assert!(answer.messages().contains("a parameter of the machine"));
    }
    let answer = Series::new().run("address_arithmetic", ADD_Z, &program);
    assert_eq!(answer.text()[3], program[3]);
    assert_eq!(answer.findings(), ["3 frame", "4 frame"]);
    assert_eq!(
        left_out(&Series::new(), &program),
        [vec![4], vec![4], vec![4]]
    );

    // The mark on the entry is what finds it.
    let without = Series::new().entry("G52.5", "frameFromStart", Json::Null);
    let answer = without.run("translate", Z1, &program);
    assert_eq!(answer.text()[3], "G1 X42. Z-9. F200");
}

#[test]
fn a_g52_5_before_the_first_position_stops_nothing() {
    // MX 461 writes it on top of the program. A distance, a machine position, a zero point and
    // a dwell above it are no positions; from the second code on, the program says it all.
    for above in [
        vec!["G52.5"],
        vec!["G28 U0 W0", "G52.5"],
        vec!["G53 X0. Z0.", "G52.5"],
        vec!["G4 X2.", "G52.5"],
        vec!["G52.5", "G0 X40. Z5.", "G52.5"],
        vec!["G53.5", "G52.5", "G0 X40. Z5.", "G52.5"],
    ] {
        let mut program = above.clone();
        program.push("G0 X50. Z-10.");
        let last = program.len();
        let answer = Series::new().part("translate", Z1, &program, Some((last, last)));
        assert_eq!(answer.text(), ["G0 X50. Z-9."], "{above:?}");
    }
    // MX 423: a move in the block of G52.5 runs before the change.
    let answer = Series::new().run("translate", Z1, &["G53.5", "G52.5 G0 X50. Z5."]);
    answer.refused(&["1 frame", "2 coordinate-shift"]);
    // Written again, it does not make the positions above the first one known.
    let program = ["G0 X40. Z5.", "G52.5", "G53.5", "G52.5", "G0 X50. Z-10."];
    let answer = Series::new().part("translate", Z1, &program, Some((5, 5)));
    answer.refused(&["5 frame"]);
}

#[test]
fn a_roughing_cycle_with_its_contour_in_the_program_is_moved() {
    let program = [
        "G0 X60. Z5.",
        "G71 U2. R0.5",
        "G71 P10 Q20 U0.4 W0.1 F0.25",
        "N10 G0 X20.",
        "N20 G1 Z-20. F0.1",
        "G70 P10 Q20",
    ];
    let answer = Series::new().run("translate", Z1, &program);
    let moved = [(1, "G0 X60. Z6."), (5, "N20 G1 Z-19. F0.1")];
    assert_eq!(answer.text(), changed(&program, &moved));
    // The contour in another program is not in sight: P and Q are its block numbers.
    let away = ["G71 U2. R0.5", "G71 A100 P10 Q20 U0.4 W0.1 F0.25", "M30"];
    let checks = Series::new().run("program_checks", "{}", &away);
    assert_eq!(checks.rows(&["message"]), Vec::<String>::new());
}

#[test]
fn the_mirror_asks_how_y_runs_on_the_counter_spindle() {
    // MX says nothing about it; `Counter spindle` of the machine settings answers.
    let program = ["G98 G18", "G0 X40. Y0. Z0.", "G1 X40. Y10. Z-5. F300"];
    Series::new()
        .run("mirror", "{}", &program)
        .refused(&["3 counter-spindle-y"]);
    for (view, line) in [
        ("turns", "G1 X40. Y-10. Z5. F300"),
        ("stays", "G1 X40. Y10. Z5. F300"),
    ] {
        let view = format!("variant-counterSpindleY-{view}");
        let answer = Series::of("mazak-t", "mazak-t", &view).run("mirror", "{}", &program);
        assert_eq!(answer.text()[2], line);
    }
    // A program without Y needs no answer, and Y0 is on the centre line either way.
    let answer = Series::new().run("mirror", "{}", &["G0 X40. Y0. Z-5."]);
    assert_eq!(answer.text(), ["G0 X40. Y0. Z5."]);
}

#[test]
fn no_cycle_is_written_out() {
    let answer = Series::new().run("expand_cycles", "{}", &["G83 X40. Z-20. R2. F0.1", "G80"]);
    answer.refused(&["1 lathe"]);
}

// ---------------------------------------------------------------------------
// Time estimate
// ---------------------------------------------------------------------------

#[test]
fn a_dwell_under_g99_counts_turns() {
    // MX 129-130: `G4 X2.` is two seconds under G98 and two turns under G99.
    let program = ["G99", "G4 X2.", "G98", "G4 X2.", "G4 P2000"];
    let answer = Series::new().run("time_estimate", "{}", &program);
    let dwell: Vec<String> = answer
        .findings()
        .into_iter()
        .filter(|row| row.contains("dwell"))
        .collect();
    assert_eq!(dwell, ["2 dwell-unknown"]);
    assert!(answer
        .payload
        .get("message")
        .as_str()
        .unwrap_or("")
        .contains("dwell 0:04.0"));

    let form = json(r#"{"seconds": ["X", "U"], "increments": "P"}"#);
    let seconds = Series::new().entry("G4", "dwell", form);
    let answer = seconds.run("time_estimate", "{}", &program);
    assert!(!answer.findings().iter().any(|row| row.contains("dwell")));
}

#[test]
fn a_feed_per_revolution_needs_the_speed_of_its_own_spindle() {
    // MX 462, 478: one S for the turning and the milling spindles.
    let run = |middle: &[&str]| {
        let mut program = vec!["G21 G97 G99", "S400 M3", "G1 X40. Z5. F0.2"];
        program.extend(middle);
        program.push("G1 Z0. F0.2");
        let answer = Series::new().run("time_estimate", "{}", &program);
        let last = format!("{} feed-unknown", program.len());
        !answer.findings().contains(&last)
    };
    assert!(run(&[]));
    assert!(run(&["S800"]));
    assert!(!run(&["S3000 M203"]), "two spindles turn");
    assert!(
        !run(&["S3000 M203", "M205"]),
        "the S is the one of the stopped spindle"
    );
    assert!(!run(&["S3000 M303"]));
    assert!(run(&["G112 M3 S500"]), "for the other turret (MX 465)");
    assert!(run(&["M5", "S3000 M203"]));
    assert!(run(&["S3000 M203", "M205", "S400 M3"]));
}

/// The speed of another turret, a start angle and a program number are no speeds of this one.
#[test]
fn an_s_that_is_no_speed_is_left() {
    let program = ["G112 M3 S500", "G0 X40.", "M998 S2000"];
    let answer = Series::new().run("scale_speed", HALF, &program);
    assert_eq!(answer.text(), program);
}

// ---------------------------------------------------------------------------
// Words for the other turret, a macro and the next program
// ---------------------------------------------------------------------------

#[test]
fn the_tool_list_leaves_out_what_is_not_for_its_tool() {
    // MX 465: G112 hands M, S, T and B to the other turret. MX 366-368: the words of G65 go to
    // the macro. MX 358-359: the S of M998 is a program number.
    let program = [
        "T0101",
        "G97 S400 M3",
        "G0 X40. Z5.",
        "G112 M203 S1000",
        "G112 L2 T0202",
        "G0 X30.",
        "G65 P9010 S600 F3.",
        "G1 X20. F0.2",
        "M998 S2000",
    ];
    let answer = Series::new().run("tool_list", "{}", &program);
    let keys = ["tool", "line", "calls", "feed", "speed"];
    assert_eq!(answer.rows(&keys), ["T1 1 1 0.2 /rev 400"]);
    let messages = answer.messages();
    for line in [
        "4 S1000 goes with G112 to the other turret or headstock, so it is in no tool's row.",
        "5 T0202 goes with G112 to the other turret or headstock, so it is in no tool's row.",
        "7 S600 and F3. go to the macro that G65 calls, so they are in no tool's row.",
        "9 S2000 of M998 is the number of the next program, so it is in no tool's row.",
    ] {
        assert!(messages.contains(line), "{line}\n{messages}");
    }
    assert_eq!(messages.lines().count(), 4, "{messages}");

    // A turning speed behind it is this turret's again.
    let program = ["T0101", "G97 S400 M3", "G112 S900 M3", "S500", "G0 X40."];
    let answer = Series::new().run("tool_list", "{}", &program);
    assert_eq!(answer.rows(&keys), ["T1 1 1  400-500"]);
}

#[test]
fn the_time_does_not_run_at_the_speed_of_the_other_turret() {
    let seconds = |middle: &[&str]| {
        let mut program = vec!["G21 G18 G97 G99", "S400 M3"];
        program.extend(middle);
        program.push("G0 X40. Z5.");
        program.push("G1 Z-15. F0.2");
        let answer = Series::new().run("time_estimate", "{}", &program);
        let text = answer.payload.get("message").as_str().unwrap_or("");
        let from = text.find("feed ").expect("a feed time");
        text[from..].split(',').next().unwrap_or("").to_string()
    };
    assert_eq!(seconds(&[]), "feed 0:15.0");
    assert_eq!(seconds(&["G112 M203 S1000"]), "feed 0:15.0");
    assert_eq!(seconds(&["G65 P9010 S1000"]), "feed 0:15.0");
}

#[test]
fn a_tap_behind_words_for_another_side_keeps_its_own_speed_and_feed() {
    // The tap runs at S400, not at the S of the other turret or of the macro.
    for between in ["G112 M203 S1000", "G65 P9010 S1000 F3."] {
        let program = [
            "G99 G97 S400 M3",
            "G1 X0. F1.5",
            between,
            "G84 Z-10. R2.",
            "G80",
        ];
        for command in ["scale_speed", "scale_feed"] {
            let answer = Series::new().run(command, HALF, &program);
            assert_eq!(answer.text(), program, "{between}: {command}");
        }
    }
}

// ---------------------------------------------------------------------------
// Loop numbers
// ---------------------------------------------------------------------------

#[test]
fn a_mazak_takes_loop_numbers_up_to_127() {
    // MX 404-405; for the milling control SG 411 and M2 316-317 of syntax-mazak.md.
    let check = |series: &Series, number: &str| {
        let open = format!("WHILE [#1 LT 5] DO{number}");
        let close = format!("END{number}");
        let program = ["O100", open.as_str(), "#1=#1+1", close.as_str(), "M30"];
        series
            .run("program_checks", "{}", &program)
            .rows(&["line", "message"])
    };
    for series in [Series::new(), Series::milling()] {
        for number in ["1", "3", "4", "15", "127"] {
            assert_eq!(check(&series, number), Vec::<String>::new(), "DO{number}");
        }
        for number in ["0", "128", "99999999999999999999"] {
            let text = format!("2 DO{number}: a loop number has to be from 1 to 127");
            assert_eq!(check(&series, number)[0], text);
        }
    }
    // The others stay with the three numbers of a Fanuc.
    for (id, codes) in [
        ("fanuc-gcode", "fanuc"),
        ("fanuc-lathe", "fanuc-lathe"),
        ("haas", "haas"),
        ("brother", "brother"),
    ] {
        let series = Series::of(id, codes, "defaults");
        assert_eq!(check(&series, "3"), Vec::<String>::new(), "{id}");
        let found = check(&series, "15");
        assert_eq!(
            found[0], "2 DO15: a loop number has to be 1, 2 or 3",
            "{id}"
        );
    }
}

#[test]
fn loops_inside_each_other_are_still_checked() {
    let program = ["O100", "DO15", "DO15", "END15", "DO20", "M30"];
    let answer = Series::new().run("program_checks", "{}", &program);
    let rows = answer.rows(&["line", "message"]);
    assert!(
        rows.contains(&"3 DO15: a DO15 is already open (line 2)".to_string()),
        "{rows:?}"
    );
    assert!(
        rows.contains(&"5 DO20: no END20 follows in the program".to_string()),
        "{rows:?}"
    );
}
