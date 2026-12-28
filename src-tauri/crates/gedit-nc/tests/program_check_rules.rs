//! Rules of Check Program over several dialects: each a case it once missed or reported wrongly.
//!
//! The context is the resolved profile, code database and machine of the dialect, as the app
//! hands them over. The manual pages stand in the comments of the rule in `program_checks.rs`.

use std::path::PathBuf;

use gedit_nc::commands;
use gedit_nc::json::{Json, Obj};

const KLARTEXT: &str = "heidenhain-klartext";
const DIN_ISO: &str = "heidenhain-iso";
const OKUMA_MILL: &str = "okuma-osp-mill";
const BROTHER: &str = "brother";

fn load(path: &str) -> Json {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let text = std::fs::read_to_string(root.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
    Json::parse(&text).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn json(text: &str) -> Json {
    Json::parse(text).unwrap_or_else(|e| panic!("{text}: {e}"))
}

/// `json` with `value` at `key`.
fn with(json: &Json, key: &str, value: Json) -> Json {
    let mut out: Obj = json.as_obj().cloned().expect("an object");
    out.insert(key, value);
    Json::Obj(out)
}

/// The control a program is checked for: the shipped profile and code data, and the machine.
struct Control {
    dialect: &'static str,
    profile: Json,
    codes: Json,
    machine: Json,
}

/// One finding: `line checkId severity`, and its message.
type Finding = (String, String);

impl Control {
    fn new(dialect: &'static str, preset: &str) -> Control {
        let effective = load(&format!(
            "tests/fixtures/resolved/effective/{dialect}/{preset}.json"
        ));
        let codes = effective.get("codes").as_str().expect("a code database");
        let codes = load(&format!("tests/fixtures/resolved/codes/{codes}.json"));
        Control {
            dialect,
            profile: effective.get("profile").clone(),
            codes: codes.get("codes").clone(),
            machine: effective.get("machine").clone(),
        }
    }

    /// The machine of the preset, set by the user, with the steps of a point-less feed.
    fn own_machine(mut self, feeds: &str) -> Control {
        let params = self.machine.get("params").clone();
        let input = with(params.get("numberInput"), "classes", json(feeds));
        self.machine = with(&self.machine, "params", with(&params, "numberInput", input));
        let source = with(
            self.machine.get("source"),
            "numberInput",
            Json::from("machine"),
        );
        self.machine = with(&self.machine, "source", source);
        self.machine = with(&self.machine, "name", Json::from("Mill 1"));
        self
    }

    fn answer(&self, program: &[&str], selection: Option<(usize, usize)>) -> Json {
        let mut context = json(
            r#"{"contract": 2, "params": {}, "cursor": {"line": 1, "column": 1},
                "document": {"path": null, "name": "input", "encoding": "utf-8",
                             "hasBom": false, "lineEnding": "lf", "modified": false}}"#,
        );
        let document = with(context.get("document"), "profile", Json::from(self.dialect));
        context = with(&context, "document", document);
        let (from, to) = selection.unwrap_or((1, program.len()));
        let mut input = json(r#"{"scope": "document"}"#);
        if selection.is_some() {
            input = with(&input, "scope", Json::from("selection"));
            let above = program[..from - 1].iter().map(|l| Json::from(*l)).collect();
            input = with(&input, "precedingLines", Json::Arr(above));
        }
        input = with(&input, "startLine", Json::Int(from as i64));
        input = with(&input, "endLine", Json::Int(to as i64));
        context = with(&context, "input", input);
        context = with(&context, "profile", self.profile.clone());
        context = with(&context, "codes", self.codes.clone());
        context = with(&context, "machine", self.machine.clone());
        let lines: Vec<String> = program[from - 1..to]
            .iter()
            .map(|l| l.to_string())
            .collect();
        let outcome = commands::run("program_checks", &context, &lines).expect("a command");
        assert_eq!((outcome.code, outcome.stderr.as_str()), (0, ""));
        json(&outcome.stdout)
    }

    /// The findings of `check` in `program`.
    fn found(&self, check: &str, program: &[&str]) -> Vec<Finding> {
        findings(&self.answer(program, None), check)
    }

    /// `line severity` of the findings of `check` in the lines `body` of a whole program that
    /// calls a tool, starts the spindle and ends; the first line of `body` is 1.
    fn in_body(&self, check: &str, body: &[&str]) -> Vec<String> {
        let numbered: Vec<String> = if self.dialect == KLARTEXT {
            let head = [
                "0 BEGIN PGM T MM",
                "1 TOOL CALL 5 Z S1000",
                "2 L Z+100 FMAX M3",
            ];
            let head = head.iter().map(|l| l.to_string());
            let lines = body.iter().map(|l| match l.strip_prefix('Q') {
                Some(_) => format!("  {l}"),
                None => format!("9 {l}"),
            });
            let end = ["99 END PGM T MM".to_string()];
            head.chain(lines).chain(end).collect()
        } else {
            let head = ["%T G71 *", "N10 T5 G17 S1000 *", "N20 G00 G90 Z+100 M3 *"];
            let head = head.iter().map(|l| l.to_string());
            let lines = body.iter().map(|l| format!("N90 {l} *"));
            let end = ["N99999999 %T G71 *".to_string()];
            head.chain(lines).chain(end).collect()
        };
        let program: Vec<&str> = numbered.iter().map(String::as_str).collect();
        let answer = self.answer(&program, None);
        let rows = answer.get("rows").items().iter();
        rows.filter(|row| row.get("checkId").as_str() == Some(check))
            .map(|row| {
                format!(
                    "{} {}",
                    row.get("line").as_int().expect("a line") - 3,
                    row.get("severity").as_str().unwrap_or("")
                )
            })
            .collect()
    }
}

fn findings(answer: &Json, check: &str) -> Vec<Finding> {
    let rows = answer.get("rows").items().iter();
    let text = |row: &Json, key: &str| row.get(key).as_str().unwrap_or("").to_string();
    rows.filter(|row| row.get("checkId").as_str() == Some(check))
        .map(|row| {
            (
                format!("{} {}", row.get("line").dump(), text(row, "severity")),
                text(row, "message"),
            )
        })
        .collect()
}

const NONE: [&str; 0] = [];

// -- the last block of a Klartext program (5d-32) ---------------------------------

const CUT_SHORT: [&str; 6] = [
    "0 BEGIN PGM PART MM",
    "1 TOOL CALL 5 Z S1000",
    "2 L X+1 FMAX M30",
    "3 LBL 1",
    "4 L X+2 FMAX",
    "5 LBL 0",
];

#[test]
fn a_klartext_program_with_m30_and_no_end_pgm_gets_a_warning() {
    let klartext = Control::new(KLARTEXT, "defaults");
    let found = klartext.found("programFrame", &CUT_SHORT);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, "6 warning");
    assert!(
        found[0].1.contains(
            "the last block of the program 0 BEGIN PGM PART MM (line 1) is missing: END PGM with its name"
        ),
        "{found:?}"
    );
    // The subprograms behind M30 are no code after the end.
    let whole = [&CUT_SHORT[..], &["6 END PGM PART MM"]].concat();
    assert_eq!(klartext.found("programFrame", &whole), []);
    // DIN/ISO says it with its own last block, as before.
    let found = Control::new(DIN_ISO, "defaults").found("programFrame", &["%P G71 *", "N10 M30 *"]);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].1.contains("the block that repeats its name"),
        "{found:?}"
    );
}

#[test]
fn a_part_of_a_klartext_program_gets_no_warning_for_its_end() {
    let klartext = Control::new(KLARTEXT, "defaults");
    // No BEGIN PGM: a part of a program.
    assert_eq!(klartext.found("programFrame", &CUT_SHORT[1..]), []);
    // A selection, also from the first line.
    for selection in [(1, 3), (2, 6)] {
        let answer = klartext.answer(&CUT_SHORT, Some(selection));
        assert_eq!(findings(&answer, "programFrame"), [], "{selection:?}");
    }
}

// -- a feed without a point on the machine (5c-20) --------------------------------

/// The steps of the choice "Point-less feeds": 0.001 mm/min and 0.001 mm per revolution.
const FINE_FEEDS: &str = r#"{"feedPerMin": {"mode": "increment", "increment": "0.001"},
                             "feedPerRev": {"mode": "increment", "increment": "0.001"}}"#;

#[test]
fn the_reading_of_a_feed_without_a_point_is_the_choice_of_the_machine() {
    let program = [
        "G90 G21 G17 G94",
        "G01 X1. F200",
        "G01 X2. F200.",
        "G95",
        "G01 X3. F250",
        "G04 X2.",
        "M30",
    ];
    let own = Control::new("fanuc-gcode", "preset-is-b").own_machine(FINE_FEEDS);
    let row = |at: &str, text: &str| (at.to_string(), text.to_string());
    assert_eq!(
        own.found("machineReading", &program),
        [
            row(
                "2 info",
                "F200: 0.2 mm/min on machine 'Mill 1'; F200. would be 200 mm/min"
            ),
            row(
                "5 info",
                "F250: 0.25 mm/rev on machine 'Mill 1'; F250. would be 250 mm/rev"
            ),
        ]
    );
    // Steps of 1 mm/min read F200 as F200., so there is nothing to say.
    let whole = Control::new("fanuc-gcode", "preset-is-b").own_machine(
        r#"{"feedPerMin": {"mode": "increment", "increment": "1"},
            "feedPerRev": {"mode": "increment", "increment": "0.001"}}"#,
    );
    let lines: Vec<String> = whole
        .found("machineReading", &program)
        .into_iter()
        .map(|(at, _)| at)
        .collect();
    assert_eq!(lines, ["5 info"]);
    // Without a machine gEdit assumes no steps for a feed and lists no reading of one.
    let none = Control::new("fanuc-gcode", "defaults").found("machineReading", &program);
    assert_eq!(none, []);
}

#[test]
fn a_thread_lead_is_no_feed_per_minute() {
    // `F` of a thread is a lead, whatever feed mode is in force.
    let own = Control::new("fanuc-lathe", "preset-is-b").own_machine(FINE_FEEDS);
    let program = [
        "G98 G97 S500 M03",
        "G00 X50. Z5.",
        "G92 X40. Z-20. F200",
        "M30",
    ];
    let lead = "F200: 0.2 mm/rev on machine 'Mill 1'; F200. would be 200 mm/rev";
    assert_eq!(
        own.found("machineReading", &program),
        [("3 info".to_string(), lead.to_string())]
    );
    // What the feed of a tap is under feed per minute is not said.
    let mill = Control::new("fanuc-gcode", "preset-is-b").own_machine(FINE_FEEDS);
    let program = [
        "G94 S500 M03",
        "G98 G84 X1. Y1. Z-10. R2. F200",
        "G80",
        "M30",
    ];
    assert_eq!(mill.found("machineReading", &program), []);
}

#[test]
fn as_written_does_not_hold_for_a_feed_that_is_counted_in_steps() {
    let message = |feeds: &str| {
        let own = Control::new("haas", "preset-setting-162-on").own_machine(feeds);
        let answer = own.answer(&["G01 X1. F200", "M30"], None);
        answer.get("message").as_str().unwrap_or("").to_string()
    };
    assert!(
        message(FINE_FEEDS).contains(
            "every number is read as written, but a feed without a point is counted in steps."
        ),
        "{}",
        message(FINE_FEEDS)
    );
    let whole = r#"{"feedPerMin": {"mode": "increment", "increment": "1"}}"#;
    assert!(message(whole).ends_with("every number is read as written."));
}

// -- two tool numbers in one block, Okuma machining centre (5d-06) -----------------

#[test]
fn an_okuma_mill_takes_the_last_of_two_tool_words() {
    let mill = Control::new(OKUMA_MILL, "preset-okuma-1mm");
    let found = |block: &str| mill.found("blockWords", &["G15 H1", block, "M30"]);
    let takes = "2 tool numbers in one block; the control takes the last one (T2) and ignores T1";
    let change = "; the tool change brings T2 into the spindle";
    for block in ["T1 M6 T2", "T1 T2 M6", "M6 T1 T2", "T01 M06 T02"] {
        assert_eq!(
            found(block),
            [("2 warning".to_string(), format!("{block}: {takes}{change}"))]
        );
    }
    assert_eq!(
        found("T1 T2"),
        [("2 warning".to_string(), format!("T1 T2: {takes}"))]
    );
    assert_eq!(
        found("T1 T2 T3 M6")[0].1,
        "T1 T2 T3 M6: 3 tool numbers in one block; the control takes the last one (T3) and ignores T1 and T2; the tool change brings T3 into the spindle"
    );
    // One number, the same number twice, a number gEdit cannot read.
    for block in [
        "T1 M6",
        "T1 T01 M6",
        "T1 T1",
        "T=V1 M6 T2",
        "T1 M6 T=V1",
        "CALL O100 T1 T2",
    ] {
        assert_eq!(found(block), [], "{block}");
    }
    // The control has no such rule elsewhere: `T1 T2 M6` changes to T1 and prepares T2.
    let fanuc = Control::new("fanuc-gcode", "defaults");
    assert_eq!(fanuc.found("blockWords", &["T1 T2 M6", "M30"]), []);
    assert_eq!(fanuc.found("blockWords", &["T1 T2", "M30"])[0].0, "1 error");
}

// -- a tool call while M128 is on (5d-36) ------------------------------------------

const REFUSED: &str = "stateConflicts";

#[test]
fn a_tool_call_under_m128_gets_a_warning() {
    let klartext = Control::new(KLARTEXT, "defaults");
    for call in [
        "TOOL CALL 6 Z S2000",
        "TOOL CALL Q5 Z S2000",
        "TOOL CALL QS5 Z",
        "TOOL CALL \"MILL_10\" Z",
    ] {
        assert_eq!(
            klartext.in_body(REFUSED, &["L X+1 F100 M128", call]),
            ["2 warning"],
            "{call}"
        );
    }
    let iso = Control::new(DIN_ISO, "defaults");
    for call in ["T6 G17 S2000", "TQ5 G17", "T\"MILL_10\" G17"] {
        assert_eq!(
            iso.in_body(REFUSED, &["G01 X+1 F100 M128", call]),
            ["2 warning"],
            "{call}"
        );
    }
    let tcpm = "FUNCTION TCPM F TCP AXIS POS PATHCTRL AXIS";
    let off = "FUNCTION RESET TCPM";
    for control in [&klartext, &iso] {
        let call = if control.dialect == KLARTEXT {
            "TOOL CALL 6 Z"
        } else {
            "T6 G17"
        };
        assert_eq!(control.in_body(REFUSED, &[tcpm, call]), ["2 warning"]);
        assert_eq!(control.in_body(REFUSED, &[tcpm, off, call]), NONE);
        assert_eq!(control.in_body(REFUSED, &["M128", "M129", call]), NONE);
    }
    let found = klartext.found(
        REFUSED,
        &[
            "0 BEGIN PGM T MM",
            "1 M128",
            "2 TOOL CALL 6 Z",
            "3 END PGM T MM",
        ],
    );
    assert_eq!(
        found,
        [(
            "3 warning".to_string(),
            "2 TOOL CALL 6 Z: the control refuses a tool call while tool centre point control is on (M128, line 2); switch it off with M129 before the tool call".to_string()
        )]
    );
}

#[test]
fn a_speed_or_an_allowance_under_m128_is_no_tool_call() {
    let klartext = Control::new(KLARTEXT, "defaults");
    for call in [
        "TOOL CALL S3000",
        "TOOL CALL DL+0.1 DR-0.05",
        "TOOL CALL Z S3000",
        "TOOL DEF 7",
    ] {
        assert_eq!(klartext.in_body(REFUSED, &["M128", call]), NONE, "{call}");
    }
    let iso = Control::new(DIN_ISO, "defaults");
    for call in ["S3000", "G99 T7 L+0 R+5", "G51 T7"] {
        assert_eq!(iso.in_body(REFUSED, &["M128", call]), NONE, "{call}");
    }
}

/// Behind each of these the state of `M128` is not certain: a called part or an unknown code may
/// switch it off, and a label may be reached by a jump from where it is off.
#[test]
fn where_the_state_of_m128_is_not_certain_nothing_is_said() {
    let klartext = Control::new(KLARTEXT, "defaults");
    let call = "TOOL CALL 6 Z";
    for between in [
        &["CALL LBL 3"][..],
        &["CALL PGM CHANGE"],
        &["CYCL DEF 392 POSITION"],
        &["L X+1 M777"],
        &["CYCL DEF 12.0 PGM CALL"],
        &["FN 9: IF +Q1 EQU +1 GOTO LBL 5"],
        &["L Z+100 FMAX M30", "LBL 7"],
    ] {
        let body = [&["M128"][..], between, &[call]].concat();
        assert_eq!(klartext.in_body(REFUSED, &body), NONE, "{between:?}");
    }
    // Switched on in a branch only.
    let branch = ["FN 9: IF +Q1 EQU +1 GOTO LBL 5", "M128", "LBL 5", call];
    assert_eq!(klartext.in_body(REFUSED, &branch), NONE);
    // The way through the program without a jump is certain.
    let label = [
        "M128",
        "LBL 5",
        "CYCL DEF 200 DRILLING ~",
        "Q200=2",
        "CYCL CALL",
        call,
    ];
    assert_eq!(klartext.in_body(REFUSED, &label), ["6 warning"]);

    let iso = Control::new(DIN_ISO, "defaults");
    // No page gives the order of T and M in one block.
    for block in ["T6 G17 S2000 M129", "T6 G17 S2000 M128"] {
        assert_eq!(iso.in_body(REFUSED, &["M128", block]), NONE, "{block}");
    }
    for between in [
        "L3,0",
        "%CHANGE",
        "G392 Q1=2",
        "D09 P01 +Q1 P02 +0 P03 4",
        "G01 X+1 M777",
    ] {
        let body = ["M128", between, "T6 G17"];
        assert_eq!(iso.in_body(REFUSED, &body), NONE, "{between}");
    }
}

// -- the M codes in one block of a TNC (5d-44) --------------------------------------

#[test]
fn a_tnc_takes_four_m_codes_in_one_block_and_an_older_one_two() {
    let four = [
        (KLARTEXT, "L X+1 F100 M3 M8 M126 M140 MB 50"),
        (
            KLARTEXT,
            "L X+1 F100 M8 M128 F1000 M103 F0.5 M94 C ; M1 M2 M3 M4 M5",
        ),
        (DIN_ISO, "G01 X+1 F100 M3 M8 M126 M90"),
    ];
    for (dialect, block) in four {
        let newer = Control::new(dialect, "defaults");
        assert_eq!(newer.in_body("blockWords", &[block]), NONE, "{block}");
        let older = Control::new(dialect, "variant-mCodes-2");
        assert_eq!(
            older.in_body("blockWords", &[block]),
            ["1 error"],
            "{block}"
        );
    }
    let klartext = Control::new(KLARTEXT, "defaults");
    let program = [
        "0 BEGIN PGM T MM",
        "1 L X+1 M3 M8 M126 M90 M120",
        "2 END PGM T MM",
    ];
    assert_eq!(
        klartext.found("blockWords", &program),
        [(
            "2 error".to_string(),
            "1 L X+1 M3 M8 M126 M90 M120: 5 M codes in one block; the control takes at most 4"
                .to_string()
        )]
    );
    // Names and texts hold no M code.
    for block in ["CALL PGM M1_M2_M3_M4_M5", "TOOL CALL \"M1 M2 M3 M4 M5\" Z"] {
        assert_eq!(klartext.in_body("blockWords", &[block]), NONE, "{block}");
    }
}

// -- the cycles that start the spindle themselves (5c-03) ---------------------------

/// The spindle checks together: a cut with a spindle that stands.
fn standing(control: &Control, body: &[&str]) -> Vec<String> {
    let checks = ["toolChangeSpindle", "spindleOff", "spindleNever"];
    let found = checks.map(|check| control.in_body(check, body));
    found.concat().iter().map(|row| row.to_string()).collect()
}

#[test]
fn a_cycle_that_starts_the_spindle_itself_needs_no_m3_before_its_call() {
    let klartext = Control::new(KLARTEXT, "defaults");
    let iso = Control::new(DIN_ISO, "defaults");
    let quiet = |control: &Control, body: &[&str]| {
        assert_eq!(standing(control, body), [] as [String; 0], "{body:?}");
    };
    let one = |control: &Control, body: &[&str]| {
        assert_eq!(standing(control, body).len(), 1, "{body:?}");
    };
    for cycle in ["17.0", "18.0", "207", "209", "241"] {
        let define = format!("CYCL DEF {cycle} CUT");
        quiet(
            &klartext,
            &["TOOL CALL 1 Z S500", &define, "L X+1 R0 FMAX", "CYCL CALL"],
        );
        quiet(
            &klartext,
            &["TOOL CALL 1 Z S500", &define, "L X+1 R0 FMAX M99"],
        );
        // An M3 before it is no fault.
        quiet(
            &klartext,
            &["TOOL CALL 1 Z S500", "L Z+5 FMAX M3", &define, "CYCL CALL"],
        );
        // The call starts no spindle for what follows.
        one(
            &klartext,
            &["TOOL CALL 1 Z S500", &define, "CYCL CALL", "L X+10 R0 F100"],
        );
        // A feed move in the block of the call is a cut of its own.
        one(
            &klartext,
            &["TOOL CALL 1 Z S500", &define, "L X+1 R0 F100 M99"],
        );
    }
    for cycle in ["2.0", "200", "206", "262", "263", "264", "265", "267"] {
        let define = format!("CYCL DEF {cycle} CUT");
        one(&klartext, &["TOOL CALL 1 Z S500", &define, "CYCL CALL"]);
        // The cycle defined last is the one that runs.
        one(
            &klartext,
            &[
                "TOOL CALL 1 Z S500",
                "CYCL DEF 18.0 CUT",
                &define,
                "CYCL CALL",
            ],
        );
        quiet(
            &klartext,
            &[
                "TOOL CALL 1 Z S500",
                &define,
                "CYCL DEF 18.0 CUT",
                "CYCL CALL",
            ],
        );
    }
    for cycle in ["G85", "G86", "G207", "G209", "G241"] {
        quiet(&iso, &["T1 G17 S500", cycle, "G00 X+1", "G79"]);
        one(&iso, &["T1 G17 S500", cycle, "G79", "G01 X+10 F100"]);
    }
    for cycle in ["G84", "G200", "G206", "G262", "G267"] {
        one(&iso, &["T1 G17 S500", cycle, "G00 X+1", "G79"]);
    }
}

#[test]
fn after_a_spindle_orientation_nothing_is_said_of_a_standing_spindle() {
    let klartext = Control::new(KLARTEXT, "defaults");
    let iso = Control::new(DIN_ISO, "defaults");
    let none: [String; 0] = [];
    let turned = [
        "TOOL CALL 1 Z S500",
        "CYCL DEF 13.0 ORIENTATION",
        "CYCL DEF 13.1 ANGLE 0",
    ];
    let cut = "L X+10 R0 F100";
    assert_eq!(
        standing(&klartext, &[&turned[..], &["M19", cut]].concat()),
        none
    );
    // The cycle only stores the angle; M19 or M20 turns the spindle (TNC 640 cycles p. 369).
    assert_eq!(
        standing(&klartext, &[&turned[..], &[cut]].concat()).len(),
        1
    );
    assert_eq!(
        standing(&iso, &["T1 G17 S500", "G36 S0", "G01 X+10 F100"]).len(),
        1
    );
    assert_eq!(
        standing(&iso, &["T1 G17 S500", "G36 S0", "M20", "G01 X+10 F100"]),
        none
    );
    // The examples of cycle 18: TNC 426 p. 283-284, iTNC 530 DIN/ISO p. 359-360.
    let thread = [
        "M19",
        "L Z-20 R0 F1000",
        "CYCL DEF 18.0 CUT",
        "CYCL DEF 18.1 DEPTH +30",
    ];
    assert_eq!(
        standing(
            &klartext,
            &[&turned[..], &thread, &["CYCL CALL", "L X+1 F1000"]].concat()
        ),
        none
    );
    let thread = [
        "T1 G17 S500",
        "G36 S0",
        "M19",
        "G01 Z-20 F1000",
        "G86 P01 +30 P02 -1.75",
        "G79",
        "G01 X+1 F1000",
    ];
    assert_eq!(standing(&iso, &thread), none);
    assert_eq!(
        standing(&iso, &["T1 G17 S500", "G36 S0", "M19", "G01 X+10 F100"]),
        none
    );
    // Until the next M5 or tool call.
    assert_eq!(
        standing(&klartext, &[&turned[..], &["M19", "M5", cut]].concat()).len(),
        1
    );
    assert_eq!(
        standing(
            &klartext,
            &[&turned[..], &["M19", "TOOL CALL 2 Z S500", cut]].concat()
        )
        .len(),
        1
    );
    assert_eq!(
        standing(
            &iso,
            &["T1 G17 S500", "G36 S0", "M19", "M05", "G01 X+10 F100"]
        )
        .len(),
        1
    );
}

#[test]
fn a_call_runs_the_cycle_defined_last_also_one_the_data_does_not_know() {
    let klartext = Control::new(KLARTEXT, "defaults");
    let iso = Control::new(DIN_ISO, "defaults");
    let none: [String; 0] = [];
    // A tap with its M3, and the next tool with none.
    let after_a_tap = |cycle: &[&str], call: &str| {
        let head = [
            "CYCL DEF 207 TAP",
            "L X+1 R0 FMAX M99",
            "TOOL CALL 6 Z S5000",
        ];
        standing(&klartext, &[&head, cycle, &[call]].concat())
    };
    let call = "L X+50 R0 FMAX M99";
    for cycle in [
        "272 OCM",
        "1.0 PECK",
        "27.0 CYLINDER",
        "215 CIRCLE",
        "230 LINES",
        "292 TURN",
        "880 HOBBING",
    ] {
        assert_eq!(
            after_a_tap(&[&format!("CYCL DEF {cycle}")], call),
            ["5 warning"],
            "{cycle}"
        );
    }
    // A cycle that works from its definition leaves the tap, which needs no M3.
    for cycle in ["270 CONTOUR", "400 PROBE", "1410 EDGE"] {
        let body = [
            "TOOL CALL 6 Z S5000",
            "CYCL DEF 207 TAP",
            &format!("CYCL DEF {cycle}"),
            call,
        ];
        assert_eq!(standing(&klartext, &body), none, "{cycle}");
    }
    let iso_after_a_tap = |cycle: &str| {
        standing(
            &iso,
            &[
                "G207 Q201=-20",
                "X+0 Y+0 M99",
                "T6 G17 S5000",
                cycle,
                "G00 X+50 M99",
            ],
        )
    };
    for cycle in ["G880 Q1=2", "G810 Q1=2", "G272 Q1=2"] {
        assert_eq!(iso_after_a_tap(cycle), ["5 warning"], "{cycle}");
    }
    // A program as the cycle, or a cycle of the machine builder: the spindle may start there.
    let program = ["CYCL DEF 200 DRILL", "TOOL CALL 6 Z S5000"];
    for cycle in [
        "CYCL DEF 12.0 PGM CALL",
        "SEL CYCLE \"X.H\"",
        "CYCL DEF 380 OWN",
    ] {
        for call in [call, "CYCL CALL"] {
            let body = [&program[..], &[cycle, call, "L X+60 F500"]].concat();
            assert_eq!(standing(&klartext, &body), none, "{cycle}");
        }
    }
    for cycle in ["G39 P01 \"X.H\"", "G300 Q1=2"] {
        let body = [
            "G200 Q201=-20",
            "T6 G17 S5000",
            cycle,
            "G00 X+50 M99",
            "G01 X+60 F500",
        ];
        assert_eq!(standing(&iso, &body), none, "{cycle}");
    }
}

#[test]
fn a_cycle_that_works_where_it_is_defined_leaves_the_one_to_call() {
    let klartext = Control::new(KLARTEXT, "defaults");
    let iso = Control::new(DIN_ISO, "defaults");
    let call = "L X+50 R0 FMAX M99";
    let none: [String; 0] = [];
    // TNC 640 cycles p. 425, 586, 602, 817, 822, 898.
    for number in [239, 270, 600, 601, 800, 801, 1000, 1033] {
        let cycle = format!("CYCL DEF {number}");
        let run = |before: &str| {
            let body = ["TOOL CALL 6 Z S5000", before, &cycle, call];
            standing(&klartext, &body)
        };
        assert_eq!(run("CYCL DEF 200 DRILL"), ["4 warning"], "{number}");
        assert_eq!(run("CYCL DEF 207 TAP"), none, "{number}");
        let body = [
            "T6 G17 S5000",
            "G200 Q201=-20",
            &format!("G{number}"),
            "X+5 M99",
        ];
        assert_eq!(standing(&iso, &body), ["4 warning"], "{number}");
    }
}

#[test]
fn a_cycle_not_known_as_a_machining_cycle_needs_no_m3() {
    let klartext = Control::new(KLARTEXT, "defaults");
    let iso = Control::new(DIN_ISO, "defaults");
    let call = "L X+50 R0 FMAX M99";
    let none: [String; 0] = [];
    // 238 measures the machine (p. 422), of 892 the pages do not agree (p. 64, 464, 898), and the
    // others are in no manual gEdit was written from.
    for number in [234, 235, 238, 299, 819, 890, 892] {
        let body = [
            "CYCL DEF 200 DRILL",
            "TOOL CALL 6 Z S5000",
            &format!("CYCL DEF {number}"),
            call,
        ];
        assert_eq!(standing(&klartext, &body), none, "{number}");
        let body = [
            "G200 Q201=-20",
            "T6 G17 S5000",
            &format!("G{number}"),
            "X+5 M99",
        ];
        assert_eq!(standing(&iso, &body), none, "{number}");
    }
}

#[test]
fn turning_by_interpolation_needs_no_m3() {
    // TNC 640 cycles p. 374-376, and the example on p. 429-431.
    let klartext = Control::new(KLARTEXT, "defaults");
    let iso = Control::new(DIN_ISO, "defaults");
    let head = ["TOOL CALL 10 Z S100", "CYCL DEF 291 COUPLING", "CYCL CALL"];
    let cut = "L Z+0.2 F2000";
    let none: [String; 0] = [];
    assert_eq!(standing(&klartext, &[&head[..], &[cut]].concat()), none);
    let body = ["T10 G17 S100", "G291 Q560=+1", "G79", "G01 Z+0.2 F2000"];
    assert_eq!(standing(&iso, &body), none);
    // The definition alone turns nothing, and the next tool needs its spindle start.
    assert_eq!(
        standing(&klartext, &[&head[..2], &[cut]].concat()),
        ["3 warning"]
    );
    let next = ["TOOL CALL 11 Z S100", cut];
    assert_eq!(
        standing(&klartext, &[&head[..], &next].concat()),
        ["5 warning"]
    );
}

#[test]
fn positions_from_the_point_of_the_machine_builder_have_no_travel() {
    let limits = r#"{"units": "mm", "travel": {"X": {"min": -500, "max": 500}}}"#;
    // In DIN/ISO the travel is not compared at all yet; `flags.test.ts` holds its mark.
    let mut klartext = Control::new(KLARTEXT, "defaults");
    klartext.machine = with(&klartext.machine, "limits", json(limits));
    let travel = |block: &str| klartext.in_body("travelLimit", &[block]);
    assert_eq!(travel("L X+800 R0 FMAX M91"), ["1 error"]);
    assert_eq!(travel("L X+800 R0 FMAX M92"), NONE);
}

#[test]
fn the_last_block_of_a_din_iso_program_may_have_any_number() {
    let iso = Control::new(DIN_ISO, "defaults");
    let found = |program: &[&str]| iso.found("programFrame", program);
    let none: [Finding; 0] = [];
    for last in [
        "N1240 %PART1 G71 *",
        "%PART1 G71 *",
        "N99999999 %PART1 G71 *",
    ] {
        assert_eq!(
            found(&["%PART1 G71 *", "N10 G00 X+0 *", "N1230 M30 *", last]),
            none,
            "{last}"
        );
        assert_eq!(
            found(&["%PART1 G71 *", "N10 G00 X+0 *", last]),
            none,
            "{last}"
        );
        // Another program behind it.
        let two = [
            "%PART1 G71 *",
            "N10 G00 X+0 *",
            last,
            "%B G71 *",
            "N10 G00 X+0 *",
            "N20 %B G71 *",
        ];
        assert_eq!(found(&two), none, "{last}");
    }
    let other = found(&["%PART1 G71 *", "N10 G00 X+0 *", "N1240 %PART2 G71 *"]);
    assert_eq!(other.len(), 1, "{other:?}");
    assert!(other[0].1.contains("names the program PART2"), "{other:?}");
    // A call of a program names no unit.
    let call = found(&["%PART1 G71 *", "N10 %PART1 *", "N20 M30 *"]);
    assert_eq!(call.len(), 1, "{call:?}");
}

#[test]
fn a_first_din_iso_block_with_a_number_ends_nothing() {
    let iso = Control::new(DIN_ISO, "defaults");
    let found = |program: &[&str]| iso.found("programFrame", program);
    let none: [Finding; 0] = [];
    for last in ["N1240 %T G71 *", "N99999999 %T G71 *"] {
        let numbered = [
            "N5 %T G71 *",
            "N10 T5 G17 S1000 M3 *",
            "N20 G01 X+10 F100 *",
            last,
        ];
        assert_eq!(found(&numbered), none, "{last}");
    }
}

#[test]
fn a_din_iso_program_pasted_twice_starts_twice() {
    let iso = Control::new(DIN_ISO, "defaults");
    let found = |program: &[&str]| iso.found("programFrame", program);
    // Without its last block between: the line starts it again.
    let twice = [
        "%T G71 *",
        "N10 G00 X+0 *",
        "%T G71 *",
        "",
        "; again",
        "N10 G00 X+0 *",
        "%T G71 *",
    ];
    let twice = found(&twice);
    assert_eq!(twice.len(), 1, "{twice:?}");
    assert_eq!(twice[0].0, "3 error");
    assert!(twice[0].1.contains("a new program starts"), "{twice:?}");
}

// -- a cycle call and the cycle it calls (5d-45) ------------------------------------

#[test]
fn a_cycle_that_works_where_it_is_defined_is_none_to_call() {
    let klartext = Control::new(KLARTEXT, "defaults");
    let iso = Control::new(DIN_ISO, "defaults");
    let check = "cycleUndefined";
    // 271 and 285 hold the data of other cycles (TNC 640 cycles p. 315, 406).
    for cycle in [
        "7.0", "9.0", "10.0", "13.0", "14.0", "20", "32.0", "247", "271", "285",
    ] {
        let define = format!("CYCL DEF {cycle} NAME");
        assert_eq!(
            klartext.in_body(check, &[&define, "CYCL CALL"]),
            ["2 error"],
            "{cycle}"
        );
        // Between the definition and the call it does no harm.
        assert_eq!(
            klartext.in_body(check, &["CYCL DEF 200 DRILLING", &define, "CYCL CALL"]),
            NONE,
            "{cycle}"
        );
    }
    // 5c-63: 270 has no entry (its word Q391 names the side of the contour, and no mark can say so),
    // but its number says that no call runs it (p. 289), as the ones of 239, 800 and the rest do.
    for number in [
        "270", "271", "285", "239", "600", "800", "801", "1000", "1032",
    ] {
        let define = format!("CYCL DEF {number} NAME");
        for call in [
            "CYCL CALL",
            "L X+50 R0 FMAX M99",
            "CYCL CALL POS X+5 Y+5 Z+0",
        ] {
            let calls = |before: &[&str]| klartext.in_body(check, &[before, &[call]].concat());
            assert_eq!(calls(&[&define]), ["2 error"], "{number} {call}");
            for cycle in ["CYCL DEF 25 TRAIN", "CYCL DEF 300 OWN"] {
                assert_eq!(calls(&[&define, cycle]), NONE, "{number} {cycle}");
                assert_eq!(calls(&[cycle, &define]), NONE, "{number} {cycle}");
            }
        }
    }
    for cycle in [
        "G54", "G37", "G62", "G120", "G270", "G271", "G285", "G400", "G431", "G480", "G1410",
        "G239", "G1010",
    ] {
        assert_eq!(iso.in_body(check, &[cycle, "G79"]), ["2 error"], "{cycle}");
        assert_eq!(iso.in_body(check, &["G200", cycle, "G79"]), NONE, "{cycle}");
    }
}

#[test]
fn a_cycle_that_may_be_one_to_call_gives_no_fault() {
    let klartext = Control::new(KLARTEXT, "defaults");
    let iso = Control::new(DIN_ISO, "defaults");
    let check = "cycleUndefined";
    // Called ones without data of their own, cycles of the machine builder, numbers nobody knows.
    for cycle in [
        "1.0", "4.0", "15.0", "210", "230", "274", "291", "880", "821", "300", "350", "1010",
        "999", "12.0",
    ] {
        let define = format!("CYCL DEF {cycle} NAME");
        assert_eq!(
            klartext.in_body(check, &[&define, "CYCL CALL"]),
            NONE,
            "{cycle}"
        );
    }
    assert_eq!(
        klartext.in_body(check, &["SEL CYCLE \"TNC:\\CUT.H\"", "CYCL CALL"]),
        NONE
    );
    for cycle in [
        "G83", "G274", "G291", "G821", "G880", "G300", "G350", "G999", "G892",
    ] {
        assert_eq!(iso.in_body(check, &[cycle, "G79"]), NONE, "{cycle}");
    }
    assert_eq!(klartext.in_body(check, &["CYCL CALL"]), ["1 error"]);
    assert_eq!(iso.in_body(check, &["G79"]), ["1 error"]);
}

// -- the labels of a TNC, and the jumps to them (5d-29, 5d-30) ----------------------

/// `(line, message)` of the jump targets of a program with these numbered lines behind its start.
fn targets(control: &Control, body: &[&str]) -> Vec<(i64, String)> {
    let (head, end) = if control.dialect == KLARTEXT {
        ("0 BEGIN PGM T MM", "99 END PGM T MM")
    } else {
        ("%T G71 *", "N99999999 %T G71 *")
    };
    let program = [&[head], body, &[end]].concat();
    control
        .found("jumpTargets", &program)
        .into_iter()
        .map(|(at, message)| {
            let line = at.strip_suffix(" error").expect("an error");
            (line.parse().expect("a line"), message)
        })
        .collect()
}

fn row(line: i64, message: &str) -> (i64, String) {
    (line, message.to_string())
}

#[test]
fn a_call_of_a_label_that_stands_nowhere_is_an_error() {
    let klartext = Control::new(KLARTEXT, "defaults");
    let iso = Control::new(DIN_ISO, "defaults");
    let none = [];
    for (block, label) in [
        ("5 CALL LBL 4", "4"),
        ("5 CALL LBL1 REP 10/10", "1"),
        ("CALL LBL 04 REP 3 ; LBL 4", "4"),
        ("5 CALL LBL \"UP1\"", "\"UP1\""),
        ("5 FN 9: IF +Q1 EQU +Q3 GOTO LBL 5", "5"),
        ("FN12: IF+10 LT+10 GOTO LBL5", "5"),
        ("5 FN 10: IF +Q1 NE +0 GOTO LBL \"END\"", "\"END\""),
    ] {
        let message = format!("{block}: no label {label} in this program");
        assert_eq!(targets(&klartext, &[block]), [row(2, &message)]);
        let set = format!("9 LBL {label}");
        assert_eq!(targets(&klartext, &[block, "8 M30", &set, "9 LBL 0"]), none);
        assert_eq!(targets(&klartext, &[&set, block]), none);
    }
    for (block, label) in [
        ("N20 L4,0 *", "4"),
        ("L4,3*", "4"),
        ("N20 L \"UP1\",0 *", "\"UP1\""),
        ("N20 D09 P01 +Q1 P02 +0 P03 9 *", "9"),
        ("D9 P01 +Q1 P02 +0 P03 9 *", "9"),
        ("N20 D12 P01 +Q1 P02 +Q3 P03 \"END\" *", "\"END\""),
    ] {
        let message = format!("{block}: no label {label} in this program");
        assert_eq!(targets(&iso, &[block]), [row(2, &message)]);
        let set = format!("N90 G98 L{label} *");
        assert_eq!(
            targets(&iso, &[block, "N80 M30 *", &set, "N95 G98 L0 *"]),
            none
        );
    }
    // Numbers compare as numbers.
    assert_eq!(targets(&klartext, &["1 LBL 04", "2 CALL LBL 4"]), none);
    // The label of another program of the file is none of this one.
    let two = [
        "0 BEGIN PGM A MM",
        "1 CALL LBL 1",
        "2 M30",
        "3 END PGM A MM",
        "0 BEGIN PGM B MM",
        "1 LBL 1",
        "2 LBL 0",
        "3 END PGM B MM",
    ];
    assert_eq!(klartext.found("jumpTargets", &two).len(), 1);
}

#[test]
fn a_label_is_set_once_and_label_0_is_not_called() {
    let klartext = Control::new(KLARTEXT, "defaults");
    let iso = Control::new(DIN_ISO, "defaults");
    let twice =
        "label 4 is set 2 times in this program (lines 2, 4); the control takes each label once";
    assert_eq!(
        targets(&klartext, &["1 LBL 4", "2 LBL 0", "3 LBL 04", "4 LBL 0"]),
        [row(4, twice)]
    );
    assert_eq!(
        targets(
            &iso,
            &["N1 G98 L4 *", "N2 G98 L0 *", "N3 G98 L4 *", "N4 G98 L0 *"]
        ),
        [row(4, twice)]
    );
    assert_eq!(
        targets(&klartext, &["1 LBL \"UP\"", "2 LBL \"UP\""]).len(),
        1
    );
    assert_eq!(
        targets(&klartext, &["1 CALL LBL 0", "2 FN 9: IF +0 EQU +0 GOTO LBL 0", "3 LBL 0"]),
        [
            row(2, "1 CALL LBL 0: label 0 only ends a subprogram; it cannot be called"),
            row(3, "2 FN 9: IF +0 EQU +0 GOTO LBL 0: label 0 only ends a subprogram; a jump cannot go to it"),
        ]
    );
    assert_eq!(
        targets(&iso, &["N1 L0,0 *", "N2 D11 P01 +0 P02 +0 P03 0 *"]).len(),
        2
    );
}

#[test]
fn where_the_label_is_not_certain_nothing_is_said() {
    let klartext = Control::new(KLARTEXT, "defaults");
    let iso = Control::new(DIN_ISO, "defaults");
    let none = [];
    for body in [
        &["1 CALL LBL QS5"][..],
        &["1 CALL LBL Q5", "2 FN 9: IF +Q1 EQU +Q3 GOTO LBL QS5"],
        // Upper and lower case, a number as a name: not in the manuals.
        &["1 CALL LBL \"up1\"", "2 LBL \"UP1\"", "3 LBL \"Up1\""],
        &["1 CALL LBL 4", "2 LBL \"4\""],
        &["1 CALL LBL 4", "2 LBL QS1"],
        // A label nobody calls, and the label of another function.
        &["1 LBL 7", "2 LBL 0"],
        &[
            "1 BLK FORM ROTATION Z DIM_D LBL 5",
            "2 CYCL DEF 14.0 CONTOUR",
            "3 CYCL DEF 14.1 CONTOUR LABEL1 /2",
        ],
        &["1 FUNCTION COUNT REPEAT LBL \"X\""],
        &["/1 LBL 3", "/2 LBL 3"],
        &["1 ; CALL LBL 9"],
    ] {
        assert_eq!(targets(&klartext, body), none, "{body:?}");
    }
    for body in [
        &[
            "N1 L Q5 *",
            "N2 D09 P01 +Q1 P02 +Q3 P03 QS5 *",
            "N3 D09 P01 +Q1 P02 +Q3 P03 Q5 *",
        ][..],
        &["N1 G99 T1 L+0 R+5 *", "N2 G99 T1 L5 R+5 *"],
        &[
            "N1 D01 P01 +Q1 P02 +Q3 P03 5 *",
            "N2 D19 P01 +1 P02 +2 P03 5 *",
        ],
        &["N1 G98 L99 *"],
        &["N1 G200 Q200=2 Q201=-20 *", "N2 G01 X+1 F100 *"],
    ] {
        assert_eq!(targets(&iso, body), none, "{body:?}");
    }
    // A part of a program: its label may stand in the rest.
    assert_eq!(
        klartext.found("jumpTargets", &["1 CALL LBL 4", "2 LBL 5", "3 LBL 5"]),
        []
    );
    let program = [
        "0 BEGIN PGM T MM",
        "1 CALL LBL 4",
        "2 L X+1",
        "3 END PGM T MM",
    ];
    let part = klartext.answer(&program, Some((2, 3)));
    assert_eq!(findings(&part, "jumpTargets"), []);
}

#[test]
fn the_first_of_two_programs_without_its_last_block_gets_a_warning() {
    let klartext = Control::new(KLARTEXT, "defaults");
    let second = ["0 BEGIN PGM B MM", "1 M30", "2 END PGM B MM"];
    let found = |first: &[&str]| klartext.found("programFrame", &[first, &second].concat());
    let cut = found(&["0 BEGIN PGM A MM", "1 M30"]);
    assert_eq!(cut.len(), 1, "{cut:?}");
    assert_eq!(cut[0].0, "3 warning");
    assert_eq!(
        cut[0].1,
        "0 BEGIN PGM B MM: a new program starts, and the last block of the program 0 BEGIN PGM A MM (line 1) is missing: END PGM with its name"
    );
    assert_eq!(found(&["0 BEGIN PGM A MM", "1 M30", "2 END PGM A MM"]), []);
    // The last block of a DIN/ISO program may stand without its number.
    let iso = Control::new(DIN_ISO, "defaults");
    let found = iso.found("programFrame", &["%A G71 *", "N10 M30 *", "%A G71 *"]);
    assert!(
        !found
            .iter()
            .any(|(_, message)| message.contains("a new program starts")),
        "{found:?}"
    );
    // The same program pasted twice, the second time with its last block and without it.
    let short = ["0 BEGIN PGM A MM", "1 L X+1 FMAX", "2 M30"];
    let iso_short = ["%A G71 *", "N10 G00 X+0 *", "N20 M30 *"];
    for (control, first, last, start) in [
        (&klartext, &short, "3 END PGM A MM", "0 BEGIN PGM A MM"),
        (&iso, &iso_short, "N99999999 %A G71 *", "%A G71 *"),
        (&iso, &iso_short, "%A G71 *", "%A G71 *"),
    ] {
        let warned = |program: &[&str]| -> Vec<Finding> {
            let found = control.found("programFrame", program).into_iter();
            found
                .filter(|(_, message)| message.contains("a new program starts"))
                .collect()
        };
        let whole = [&first[..], &first[..], &[last]].concat();
        for program in [&whole[..], &whole[..6]] {
            let found = warned(program);
            assert_eq!(found.len(), 1, "{program:?}: {found:?}");
            assert_eq!(found[0].0, "4 warning");
            let missing = format!("the last block of the program {start} (line 1) is missing");
            assert!(found[0].1.contains(&missing), "{found:?}");
        }
        assert_eq!(warned(&[&first[..], &[last]].concat()), []);
        // No code behind the last block: a comment, a structure line, the end mark of a file.
        for behind in ["N80 ; end", "* - end", "N80 * - end", "\u{1a}", "\u{3}"] {
            let program = [&first[..], &[last, behind]].concat();
            assert_eq!(warned(&program), [], "{behind:?}");
        }
    }
}

// -- Brother (5d-20) ----------------------------------------------------------------

#[test]
fn a_tool_change_leaves_the_turning_spindle_running() {
    // M140X1 operation manual p. 250-252.
    let brother = Control::new(BROTHER, "defaults");
    let rows = |program: &[&str]| -> Vec<String> {
        let whole = [&["O0001", "G90 G54"], program, &["M30"]].concat();
        let answer = brother.answer(&whole, None);
        let checks = ["spindleOff", "toolChangeSpindle"].iter();
        checks
            .flat_map(|check| findings(&answer, check))
            .map(|(at, _)| at)
            .collect()
    };
    let none: [&str; 0] = [];
    let change = "G100 T2 X0. Y0. Z50.";
    assert_eq!(rows(&["M142", "M303 S500", change, "G1 X40. F0.2"]), none);
    assert_eq!(
        rows(&["M142 M303 S500", "G100 T2 X0. Z50.", "G1 X40. F0.2"]),
        none
    );
    // The change still stops the milling spindle, and each spindle code stops the other.
    assert_eq!(
        rows(&["M3 S500", "G1 X1. F100.", change, "G1 X40. F100."]),
        ["6 warning"]
    );
    let head = ["M142", "M303 S500", change];
    assert_eq!(
        rows(&[&head[..], &["M141", "G1 X40. F100."]].concat()),
        ["7 warning"]
    );
    assert_eq!(
        rows(&[&head[..], &["M305", "G1 X40. F100."]].concat()),
        ["7 warning"]
    );
    assert_eq!(
        rows(&["M3 S500", "G1 X1. F100.", "M142", "G1 X40. F0.2"]),
        ["6 warning"]
    );
    // A subprogram: which spindle is selected is not known, until a code says it.
    let called = |body: &[&str]| {
        let whole = [&["O0001", "M98 P2", "M30", "O0002"], body, &["M99"]].concat();
        let answer = brother.answer(&whole, Some((4, whole.len())));
        let mut found = findings(&answer, "toolChangeSpindle");
        found.extend(findings(&answer, "spindleOff"));
        found.into_iter().map(|(at, _)| at).collect::<Vec<_>>()
    };
    assert_eq!(called(&[change, "G1 X40. F0.2"]), none);
    assert_eq!(called(&["M141", change, "G1 X40. F100."]), ["7 warning"]);
}

#[test]
fn a_brother_refuses_some_words_under_scaling_and_a_mirror() {
    // CNC-C00 programming manual p. 63-69 and 79.
    let brother = Control::new(BROTHER, "defaults");
    let rows = |body: &[&str]| {
        let whole = [&["O0001", "G90 G54", "S1000 M3"], body, &["M30"]].concat();
        brother.found("stateConflicts", &whole)
    };
    let none: [Finding; 0] = [];
    let at = |body: &[&str]| -> Vec<String> { rows(body).into_iter().map(|(at, _)| at).collect() };
    let scaling = "G51 X0. Y0. P2000";
    let mirror = "G51.1 X0.";
    let rotation = "G68 X0. Y0. R30.";

    // A plane code while a rotation is on from an earlier block, also the same plane.
    for plane in ["G17", "G18", "G19"] {
        assert_eq!(at(&[rotation, plane]), ["5 warning"], "{plane}");
    }
    assert_eq!(at(&["G168 X0. Y0. Q1", "G17"]), ["5 warning"]);
    assert_eq!(rows(&["G17 G68 X0. Y0. R30.", "G69", "G17"]), none);
    assert_eq!(rows(&[scaling, "G17"]), none);

    // Corners under scaling only, also on the motion in force.
    assert_eq!(
        rows(&[scaling, "G1 X10. ,C5. F100.", "Y20. ,R2."]),
        [
            (
                "5 warning".to_string(),
                "G1 ,C5.: the control refuses it while the frame of G51 (line 4) is open"
                    .to_string()
            ),
            (
                "6 warning".to_string(),
                "G1 ,R2.: the control refuses it while the frame of G51 (line 4) is open"
                    .to_string()
            ),
        ]
    );
    for open in [mirror, rotation] {
        assert_eq!(rows(&[open, "G1 X10. ,C5. F100.", "Y20."]), none, "{open}");
    }
    assert_eq!(rows(&[scaling, "G1 X10. F100.", "G50", "Y20. ,C2."]), none);

    // A spiral or a cone under scaling or a mirror; a plain arc is allowed.
    for word in ["L3", "Q1."] {
        let spiral = format!("G2 X10. Y0. I5. J0. {word} F100.");
        assert_eq!(at(&[scaling, &spiral]), ["5 warning"], "{word}");
        assert_eq!(at(&[mirror, &spiral]), ["5 warning"], "{word}");
        assert_eq!(rows(&[rotation, &spiral]), none, "{word}");
    }
    assert_eq!(rows(&[mirror, "G2 X10. Y0. I5. J0. F100."]), none);

    // G10 only when it writes the work offset in use.
    let message = "G10 L2: the control refuses it while the frame of G51 (line 4) is open; P1 is the work offset in use";
    assert_eq!(
        rows(&[scaling, "G10 L2 P1 X1."]),
        [("5 warning".to_string(), message.to_string())]
    );
    assert_eq!(at(&[mirror, "G10 L99 P1 X1. Q1"]), ["5 warning"]);
    assert_eq!(at(&["G54.1 P3", mirror, "G10 L20 P3 X1."]), ["6 warning"]);
    assert_eq!(at(&["G54.1 P3", mirror, "G10 L98 P3 X1."]), ["6 warning"]);
    for body in [
        &[scaling, "G10 L2 P2 X1."][..],
        &[scaling, "G10 L2 P0 X1."],
        &[scaling, "G10 L2 X1."],
        &[scaling, "G10 L2 P#1 X1."],
        &[scaling, "G10 L#1 P1 X1."],
        &[scaling, "G10 L10 P1 R1."],
        &["G54.1 P3", scaling, "G10 L20 P1 X1."],
        &["G54.1 P3", scaling, "G10 L2 P1 X1."],
        &["G54.1 P#1", scaling, "G10 L20 P1 X1."],
        &["M98 P2", scaling, "G10 L2 P1 X1."],
        &[rotation, "G10 L2 P1 X1."],
    ] {
        assert_eq!(rows(body), none, "{body:?}");
    }
}

/// Fanuc 21i-TB, B-63604EN-01, p. 172: no subprogram can be called between the first and the last
/// block of a profile. `M198` calls one of an external device (30i-B, B-64484EN, p. 1146-1148).
#[test]
fn the_external_call_is_a_call_in_a_profile_too() {
    let lathe = Control::new("fanuc-lathe", "defaults");
    for call in ["M98 P1234", "M198 P1234", "M198 <PART>"] {
        let program = [
            "O1",
            "G71 U2. R1.",
            "G71 P10 Q20 U0.5 W0.1 F0.2",
            "N10 G0 X20.",
            call,
            "N20 G1 Z-20.",
            "M30",
        ];
        let message =
            "a subprogram call inside the profile N10 to N20 that G71 on line 3 runs".to_string();
        assert_eq!(
            lathe.found("callInProfile", &program),
            [("5 error".to_string(), message)],
            "{call}"
        );
    }
}

// -- radius compensation of a code file of the user (5c-69) -----------------------

/// In a user's own code file `G41` and `G40` can stand without a `group`. `G40` ends such a
/// compensation, and the next `G41` or `G42` takes the place of the one before.
#[test]
fn a_compensation_without_a_group_is_ended_as_well() {
    let plane = "G68.2 X0 Y0 Z0 I0 J30. K0";
    let without = |codes: &[&str]| {
        let mut mill = Control::new("fanuc-gcode", "defaults");
        let entries = mill.codes.items().iter().map(|entry| {
            let code = entry.get("code").as_str().unwrap_or("");
            let sets = entry.get("sets").get("radiusComp").as_str().is_some();
            match sets && (codes.is_empty() || codes.contains(&code)) {
                true => with(entry, "group", Json::Null),
                false => entry.clone(),
            }
        });
        mill.codes = Json::Arr(entries.collect());
        mill
    };
    // No code has a group; only the one that switches on has none; only the one that ends it.
    for codes in [&[][..], &["G41", "G42"], &["G40"]] {
        let mill = without(codes);
        let found = |body: [&'static str; 3]| {
            let program = [&["O1", "G17 G90 G0 X0 Y0"][..], &body, &[plane, "M30"]].concat();
            mill.found("stateConflicts", &program)
        };
        let silent: [Finding; 0] = [];
        for body in [
            ["G41 D1 X1.", "X2.", "G40 X0"],
            ["G41 D1 X1.", "G42 D1 X2.", "G40 X0"],
            ["G41 D1 X1.", "G41 D2 X2.", "G40 X0"],
        ] {
            assert_eq!(found(body), silent, "{codes:?} {body:?}");
        }
        for (body, by) in [
            (["G41 D1 X1.", "X2.", "X3."], "G41, line 3"),
            (["G41 D1 X1.", "G42 D1 X2.", "X3."], "G42, line 4"),
            (["G41 D1 X1.", "G40 X0", "G42 D1 X2."], "G42, line 5"),
        ] {
            let rows = found(body);
            assert_eq!(rows.len(), 1, "{codes:?} {body:?}");
            assert!(rows[0].1.contains(by), "{codes:?} {body:?} {rows:?}");
        }
    }
}
