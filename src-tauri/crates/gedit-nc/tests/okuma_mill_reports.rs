//! Short programs for the Okuma machining centre (`okuma-osp-mill`), each a case a built-in
//! command once got wrong: it read a one-digit feed as a feed rate, scaled a spindle position
//! as a speed, or misread a block of this control.
//!
//! The context is the resolved profile, code database and machine defaults of the dialect,
//! as the app hands them over.

use std::path::{Path, PathBuf};

use gedit_nc::commands;
use gedit_nc::json::{Json, Obj};

const MILL: &str = "okuma-osp-mill";

/// The unit system `1 mm` of the mill, which is what its programs are read with.
const PRESET: &str = "preset-okuma-1mm";

fn load(path: &Path) -> Json {
    let text =
        std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {}", path.display(), e));
    Json::parse(&text).unwrap_or_else(|e| panic!("{}: {}", path.display(), e))
}

fn object(pairs: &[(&str, Json)]) -> Json {
    let mut out = Obj::new();
    for (key, value) in pairs {
        out.insert(*key, value.clone());
    }
    Json::Obj(out)
}

/// `json` with the member `key` replaced.
fn with(json: &Json, key: &str, value: Json) -> Json {
    let mut out = json.as_obj().cloned().expect("an object");
    out.insert(key, value);
    Json::Obj(out)
}

fn texts(lines: &[&str]) -> Json {
    Json::Arr(lines.iter().map(|line| Json::from(*line)).collect())
}

/// What a command answered: the text it was given and what it wrote.
struct Answer {
    before: String,
    payload: Json,
}

impl Answer {
    fn text(&self) -> &str {
        self.payload.get("text").as_str().unwrap_or("")
    }

    fn message(&self) -> &str {
        self.payload.get("message").as_str().unwrap_or("")
    }

    /// `line: message` of every finding, in their order.
    fn findings(&self) -> Vec<String> {
        self.payload
            .get("findings")
            .items()
            .iter()
            .map(|finding| {
                format!(
                    "{}: {}",
                    finding.get("line").dump(),
                    finding.get("message").as_str().unwrap_or("")
                )
            })
            .collect()
    }

    /// The command wrote `lines`.
    #[track_caller]
    fn wrote(&self, lines: &[&str]) {
        assert_eq!(
            self.text().split('\n').collect::<Vec<_>>(),
            lines,
            "{}",
            self.payload.dump()
        );
    }

    /// The command changed nothing.
    #[track_caller]
    fn unchanged(&self) {
        assert_eq!(self.text(), self.before, "{}", self.payload.dump());
    }

    /// A finding of `line` holds `part`.
    #[track_caller]
    fn says(&self, line: usize, part: &str) {
        let start = format!("{}: ", line);
        assert!(
            self.findings()
                .iter()
                .any(|finding| finding.starts_with(&start) && finding.contains(part)),
            "no finding on line {} with {:?}: {}",
            line,
            part,
            self.payload.dump()
        );
    }

    /// The rows of a listing command.
    fn rows(&self) -> &[Json] {
        self.payload.get("rows").items()
    }

    /// The member `key` of every row, as text.
    fn column(&self, key: &str) -> Vec<String> {
        self.rows()
            .iter()
            .map(|row| match row.get(key) {
                Json::Str(text) => text.clone(),
                other => other.dump(),
            })
            .collect()
    }
}

/// One run: the program, the run's parameters and what differs from the shipped data.
struct Run<'a> {
    dialect: &'a str,
    program: &'a [&'a str],
    params: Vec<(&'a str, Json)>,
    selection: Option<(usize, usize)>,
    preset: &'a str,
    /// The unit system the machine is set to; `None`: the preset's (mm).
    units: Option<&'a str>,
    /// The machine's limits block (`travel`, `spindle`).
    limits: Option<Json>,
    /// `(code, key)`: a member of `sets` taken out of a copy of the code database, to show
    /// that a behaviour rests on the shipped mark.
    unmarked: Vec<(&'a str, &'a str)>,
}

impl<'a> Run<'a> {
    fn new(program: &'a [&'a str]) -> Run<'a> {
        Run {
            dialect: MILL,
            program,
            params: Vec::new(),
            selection: None,
            preset: PRESET,
            units: None,
            limits: None,
            unmarked: Vec::new(),
        }
    }

    fn param(mut self, key: &'a str, value: Json) -> Run<'a> {
        self.params.push((key, value));
        self
    }

    fn percent(self, percent: i64) -> Run<'a> {
        self.param("percent", Json::Int(percent))
    }

    fn selected(mut self, from: usize, to: usize) -> Run<'a> {
        self.selection = Some((from, to));
        self
    }

    #[track_caller]
    fn command(&self, command: &str) -> Answer {
        let resolved =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../tests/fixtures/resolved");
        let effective =
            load(&resolved.join(format!("effective/{}/{}.json", self.dialect, self.preset)));
        let codes = effective.get("codes").as_str().expect("codes");
        let codes = load(&resolved.join(format!("codes/{}.json", codes)));
        let mut entries = codes.get("codes").items().to_vec();
        for (code, key) in &self.unmarked {
            let entry = entries
                .iter_mut()
                .find(|entry| entry.get("code").as_str() == Some(*code))
                .unwrap_or_else(|| panic!("no code {}", code));
            let sets = entry.get("sets").as_obj().expect("a sets object");
            assert!(sets.get(key).is_some(), "{} has no {}", code, key);
            let mut kept = Obj::new();
            for (name, value) in sets.iter().filter(|(name, _)| name != key) {
                kept.insert(name, value.clone());
            }
            *entry = with(entry, "sets", Json::Obj(kept));
        }
        let mut machine = effective.get("machine").clone();
        if let Some(units) = self.units {
            let params = with(machine.get("params"), "units", Json::from(units));
            machine = with(&machine, "params", params);
        }
        if let Some(limits) = &self.limits {
            machine = with(&machine, "limits", limits.clone());
        }
        let program = self.program;
        let (from, to) = self.selection.unwrap_or((1, program.len()));
        let mut scope = vec![
            ("scope", Json::from("document")),
            ("startLine", Json::Int(from as i64)),
            ("endLine", Json::Int(to as i64)),
        ];
        if self.selection.is_some() {
            scope[0].1 = Json::from("selection");
            scope.push(("precedingLines", texts(&program[..from - 1])));
            scope.push(("followingLines", texts(&program[to..])));
        }
        let context = object(&[
            ("contract", Json::Int(2)),
            (
                "document",
                object(&[
                    ("path", Json::Null),
                    ("name", Json::from("input.min")),
                    ("profile", Json::from(self.dialect)),
                    ("encoding", Json::from("utf-8")),
                    ("hasBom", Json::Bool(false)),
                    ("lineEnding", Json::from("lf")),
                    ("modified", Json::Bool(false)),
                ]),
            ),
            ("input", object(&scope)),
            (
                "cursor",
                object(&[("line", Json::Int(1)), ("column", Json::Int(1))]),
            ),
            ("params", object(&self.params)),
            ("profile", effective.get("profile").clone()),
            ("codes", Json::Arr(entries)),
            ("machine", machine),
        ]);
        let input: Vec<String> = program[from - 1..to]
            .iter()
            .map(|line| line.to_string())
            .collect();
        let outcome = commands::run(command, &context, &input).expect("a command");
        assert_eq!((outcome.code, outcome.stderr.as_str()), (0, ""));
        Answer {
            before: input.join("\n"),
            payload: Json::parse(&outcome.stdout).expect("a JSON answer"),
        }
    }
}

// ---------------------------------------------------------------------------
// One-digit feeds: `F1` to `F9` without a point pick a feed stored on the machine
// (OSP-P200M programming manual MG33-018-R11, page 37, section 2-3)
// ---------------------------------------------------------------------------

#[test]
fn a_one_digit_feed_is_left_as_written() {
    let program = [
        "G90 G17 G94 G40",
        "G15 H1",
        "G1 X10 F5",
        "X20 F9",
        "X30 F500",
        "X40 F5.",
        "G95",
        "X50 F2",
    ];
    let answer = Run::new(&program).percent(120).command("scale_feed");
    answer.wrote(&[
        "G90 G17 G94 G40",
        "G15 H1",
        "G1 X10 F5",
        "X20 F9",
        "X30 F600",
        "X40 F6.",
        "G95",
        "X50 F2",
    ]);
    for line in [3, 4, 8] {
        answer.says(line, "picks a feed that is stored on the machine");
    }
    assert!(
        answer.message().contains("3 left as a stored feed number"),
        "{}",
        answer.message()
    );
}

#[test]
fn a_scaled_feed_is_never_written_as_one_digit_without_a_point() {
    let program = ["G15 H1", "G1 X10 F12", "X20 F10", "X30 F18.", "X40 F500"];
    let answer = Run::new(&program).percent(50).command("scale_feed");
    answer.wrote(&["G15 H1", "G1 X10 F6.", "X20 F5.", "X30 F9.", "X40 F250"]);
    answer.says(2, "F12 becomes F6. with a decimal point");
    // The largest feed is a whole number of one digit too.
    let answer = Run::new(&program)
        .percent(100)
        .param("maxFeed", Json::Int(8))
        .command("scale_feed");
    answer.wrote(&["G15 H1", "G1 X10 F8.", "X20 F8.", "X30 F8.", "X40 F8."]);
}

#[test]
fn a_point_that_would_change_the_value_is_not_written() {
    // "The point decides", on an inch machine: a feed without a point counts tenths of an
    // inch a minute, so `F120` is 12, 5 % of it is `F6` and `F6.` would be ten times that.
    let program = ["G20", "G94", "G1 X1. F120"];
    let mut run = Run::new(&program).percent(5);
    run.preset = "preset-okuma-real";
    run.units = Some("inch");
    let answer = run.command("scale_feed");
    answer.unchanged();
    answer.says(3, "would pick a stored feed");
}

// ---------------------------------------------------------------------------
// From `G297` to `G296` an `S` is a position of the spindle (programming manual, G code
// table, page 277)
// ---------------------------------------------------------------------------

/// What the three commands that care do with an `S` under `G297` when the shipped data does
/// not mark the code (`sets.spindleWord`): they read it as a speed, which the tests above
/// forbid.
#[test]
fn the_spindle_position_rests_on_the_mark_of_the_shipped_data() {
    let program = ["G15 H1", "G0 X0 S1000 M3", "G297", "S90", "G296"];
    let unmarked = |command: &str, run: Run| {
        let mut run = run;
        run.unmarked = vec![("G297", "spindleWord")];
        run.command(command)
    };
    let answer = unmarked("scale_speed", Run::new(&program).percent(120));
    answer.wrote(&["G15 H1", "G0 X0 S1200 M3", "G297", "S108", "G296"]);
    let listed = ["G15 H1", "T1 M6", "G0 X0 S1000 M3", "G297", "S90"];
    let answer = unmarked("tool_list", Run::new(&listed));
    assert_eq!(answer.column("speed"), ["90-1000"]);
    let mut run = Run::new(&program);
    run.limits = Some(Json::parse(r#"{"units":"mm","spindle":{"main":80}}"#).expect("limits"));
    let answer = unmarked("program_checks", run);
    assert_eq!(check_lines(&answer, "speedLimit"), ["2", "4"]);
}

#[test]
fn a_spindle_position_is_not_scaled_as_a_speed() {
    let program = [
        "G15 H1",
        "G0 X0 Y0 S1000 M3",
        "G297",
        "S90",
        "G1 X10 F100",
        "S180",
        "G296",
        "S1200",
    ];
    let answer = Run::new(&program).percent(120).command("scale_speed");
    answer.wrote(&[
        "G15 H1",
        "G0 X0 Y0 S1200 M3",
        "G297",
        "S90",
        "G1 X10 F100",
        "S180",
        "G296",
        "S1440",
    ]);
    for line in [4, 6] {
        answer.says(
            line,
            "a spindle position and not a speed, because G297 (line 3)",
        );
    }
    assert!(
        answer.message().contains("2 left as a spindle position"),
        "{}",
        answer.message()
    );
    // The `G297` above a selection counts.
    let answer = Run::new(&program)
        .percent(120)
        .selected(4, 6)
        .command("scale_speed");
    answer.unchanged();
    answer.says(4, "a spindle position");
    answer.says(6, "a spindle position");
}

#[test]
fn a_spindle_position_is_not_the_speed_of_a_tap() {
    let program = [
        "G15 H1",
        "S1000 M3",
        "G297",
        "S90",
        "G296",
        "G56 Z30 H1",
        "G84 X1 Y1 Z-5 R3 F500",
        "G80",
    ];
    let answer = Run::new(&program).percent(50).command("scale_speed");
    // The tap runs at the speed of line 2: it stays with its feed.
    answer.unchanged();
    answer.says(2, "tapping block");
    answer.says(4, "a spindle position");
}

// ---------------------------------------------------------------------------
// The travel check: `G16 H0` and `G15 H0` are machine coordinates, `G16 Hn` with another
// number is another work coordinate system (programming manual, page 60)
// ---------------------------------------------------------------------------

fn travel() -> Json {
    Json::parse(
        r#"{"units":"mm","spindle":{"main":10000},"travel":{"X":{"min":-500,"max":500},
            "Y":{"min":-500,"max":500},"Z":{"min":-600,"max":0}}}"#,
    )
    .expect("limits")
}

/// `line message` of the travel rows.
fn travel_rows(answer: &Answer) -> Vec<String> {
    answer
        .rows()
        .iter()
        .filter(|row| row.get("checkId").as_str() == Some("travelLimit"))
        .map(|row| {
            format!(
                "{} {}",
                row.get("line").dump(),
                row.get("message").as_str().unwrap_or("")
            )
        })
        .collect()
}

#[test]
fn the_travel_check_compares_machine_coordinates_only() {
    let program = [
        "G90 G17 G94 G40",
        "G15 H1",
        "G0 G16 H5 X900",
        "G0 X10 Y10",
        "G0 G16 H0 X901",
        "G15 H0",
        "G0 X902",
        "G0 X10",
        "G16 H2 X903",
        "G0 X904",
        "G15 H1",
        "G0 X905",
    ];
    let mut run = Run::new(&program);
    run.limits = Some(travel());
    let rows = travel_rows(&run.command("program_checks"));
    let outside = |line: i64, word: &str, code: &str| {
        format!(
            "{} {} is outside the travel of this machine, X -500 to 500 mm (in machine \
             coordinates, {})",
            line, word, code
        )
    };
    assert_eq!(
        rows,
        [
            outside(5, "X901", "G16"),
            outside(7, "X902", "G15 H0"),
            outside(10, "X904", "G15 H0"),
        ]
    );
    // The `G15 H0` above a selection counts.
    let program = ["G90 G17 G94 G40", "G15 H0", "G0 X901"];
    let mut run = Run::new(&program).selected(3, 3);
    run.limits = Some(travel());
    assert_eq!(
        travel_rows(&run.command("program_checks")),
        [outside(3, "X901", "G15 H0")]
    );
}

// ---------------------------------------------------------------------------
// Machine positions of `G15 H0` and `G16 H0` in the listings and summaries, and a system a
// variable selects (programming manual, page 60)
// ---------------------------------------------------------------------------

/// `where axis min max` of the rows of the machine scope.
fn machine_rows(answer: &Answer) -> Vec<String> {
    answer
        .rows()
        .iter()
        .filter(|row| row.get("scope").as_str() == Some("machine"))
        .map(|row| {
            ["where", "axis", "min", "max"]
                .iter()
                .map(|key| row.get(key).as_str().unwrap_or("").to_string())
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect()
}

#[test]
fn extents_lists_the_positions_of_h0_as_machine_positions() {
    let program = [
        "G90 G17 G94 G40",
        "G15 H1",
        "G0 X10 Y10 Z100",
        "G16 H0 Z400",
        "G15 H0",
        "G0 X30 Z50",
        "G15 H1",
        "G0 X40 Y40",
    ];
    let answer = Run::new(&program).command("extents");
    assert_eq!(
        machine_rows(&answer),
        [
            "G16 H0 (line 4) Z 400 400",
            "G15 H0 (line 6) X 30 30",
            "G15 H0 (line 6) Z 50 50",
        ],
        "{}",
        answer.payload.dump()
    );
    assert!(answer.findings().is_empty(), "{}", answer.payload.dump());
    assert!(
        !answer.message().contains("not resolved"),
        "{}",
        answer.message()
    );
    // The `G15 H0` above a selection counts.
    let answer = Run::new(&program).selected(6, 6).command("extents");
    assert_eq!(
        machine_rows(&answer),
        ["G15 H0 (line 6) X 30 30", "G15 H0 (line 6) Z 50 50"],
        "{}",
        answer.payload.dump()
    );
}

#[test]
fn a_block_in_machine_coordinates_is_counted_as_one() {
    let program = [
        "G90 G17 G94 G40",
        "G15 H0",
        "G0 X30 Y30 Z50",
        "G15 H1",
        "G0 X40 Y40",
    ];
    for command in ["translate", "rotate", "mirror"] {
        let answer = Run::new(&program)
            .param("x", Json::from("5"))
            .param("angle", Json::from("90"))
            .param("axis", Json::from("x"))
            .command(command);
        assert!(
            answer
                .message()
                .contains("Left 1 block as written: 1 position in machine coordinates."),
            "{}: {}",
            command,
            answer.message()
        );
    }
}

#[test]
fn a_work_system_a_variable_selects_is_not_known() {
    let program = [
        "G90 G17 G94 G40",
        "G15 H1",
        "G0 X10 Y10",
        "G15 H=VC1",
        "G0 X20 Y20",
        "G0 G16 H0 X901",
        "G0 X25",
        "G15 H2",
        "G0 X30 Y30",
    ];
    let unknown = "gEdit cannot tell which work coordinate system G15 (line 4) selects";
    let answer = Run::new(&program)
        .param("x", Json::from("5"))
        .command("translate");
    for line in [5, 7] {
        answer.says(line, unknown);
    }
    assert!(
        !answer.findings().iter().any(|row| row.starts_with("9: ")),
        "{}",
        answer.payload.dump()
    );
    // Address Arithmetic leaves them too, and changes what is behind the next plain number.
    let answer = Run::new(&program)
        .param("addresses", Json::Arr(vec![Json::from("X")]))
        .param("operation", Json::from("add"))
        .param("operand", Json::Int(5))
        .command("address_arithmetic");
    answer.wrote(&[
        "G90 G17 G94 G40",
        "G15 H1",
        "G0 X15 Y10",
        "G15 H=VC1",
        "G0 X20 Y20",
        "G0 G16 H0 X901",
        "G0 X25",
        "G15 H2",
        "G0 X35 Y30",
    ]);
    answer.says(5, unknown);
    // A block's own system from a variable is not known either.
    let program = ["G15 H1", "G0 G16 H=VC2 X10"];
    let answer = Run::new(&program)
        .param("x", Json::from("5"))
        .command("translate");
    answer.says(
        2,
        "gEdit cannot tell which work coordinate system G16 (line 2) selects",
    );
    // A compensation side written there is left, so a mirror cannot take it over below.
    let program = [
        "G15 H1",
        "G17 G90 G94",
        "G15 H=VC1",
        "G1 G41 D1 X0 Y0 F100",
        "G15 H1",
        "G0 X1 Y1",
        "G1 X10 Y10",
    ];
    let answer = Run::new(&program)
        .param("axis", Json::from("x"))
        .command("mirror");
    answer.says(
        7,
        "written where gEdit cannot tell the work coordinate system",
    );
    // A selection below the variable knows it from the lines above.
    let program = ["G15 H=VC1", "G0 X10"];
    let answer = Run::new(&program)
        .selected(2, 2)
        .param("x", Json::from("5"))
        .command("translate");
    answer.unchanged();
    answer.says(2, "cannot tell which work coordinate system G15 (line 1)");
}

// ---------------------------------------------------------------------------
// Work coordinate systems of `G15`
// ---------------------------------------------------------------------------

const TWO_SYSTEMS: [&str; 8] = [
    "G90 G17 G94 G40",
    "G15 H1",
    "G0 X0 Y0 Z100",
    "G1 X10 F100",
    "G15 H2",
    "G0 X0 Y0 Z100",
    "G1 X50 F100",
    "G0 Z200",
];

#[test]
fn extents_and_backplot_keep_the_systems_of_g15_apart() {
    let answer = Run::new(&TWO_SYSTEMS).command("extents");
    let mut places = answer.column("where");
    places.dedup();
    assert_eq!(places, ["Program", "G15 H1 (line 2)", "G15 H2 (line 5)"]);

    let resolved =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../tests/fixtures/resolved");
    let effective = load(&resolved.join(format!("effective/{}/{}.json", MILL, PRESET)));
    let codes = load(&resolved.join("codes/okuma-mill.json"));
    let lines: Vec<String> = TWO_SYSTEMS.iter().map(|line| line.to_string()).collect();
    let context = object(&[
        ("contract", Json::Int(2)),
        (
            "input",
            object(&[
                ("scope", Json::from("document")),
                ("startLine", Json::Int(1)),
                ("endLine", Json::Int(lines.len() as i64)),
            ]),
        ),
        ("profile", effective.get("profile").clone()),
        ("codes", Json::Arr(codes.get("codes").items().to_vec())),
        ("machine", effective.get("machine").clone()),
    ]);
    let out = gedit_nc::backplot::compute(&context, &lines).expect("a backplot");
    let out = Json::parse(&out).expect("JSON");
    assert!(
        out.get("notes")
            .items()
            .iter()
            .any(|note| note.as_str() == Some("offsets-overlaid")),
        "{}",
        out.dump()
    );
}

// ---------------------------------------------------------------------------
// A tool number that is a variable, and a tool change that names no tool
// ---------------------------------------------------------------------------

#[test]
fn a_tool_number_that_is_a_variable_names_no_tool() {
    for change in [
        &["T=VC1 M6"][..],
        &["T VC1 M6"],
        &["T=VC1", "M6"],
        &["M6 T=VC1"],
    ] {
        let mut program = vec!["G15 H1", "T1 M6", "T2"];
        program.extend(change);
        program.extend(["S1000 M3", "G0 X0 Y0", "G56 Z10 H1", "G1 X10 F100", "M30"]);
        let list = Run::new(&program).command("tool_list");
        assert_eq!(list.column("tool"), ["T1"], "{}", list.payload.dump());
        assert!(
            list.findings()
                .iter()
                .any(|finding| finding.contains("tool number gEdit cannot read")),
            "{}",
            list.payload.dump()
        );
        let time = Run::new(&program).command("time_estimate");
        assert!(!time.text().contains("\nT2 "), "{}", time.text());
        let extents = Run::new(&program).command("extents");
        assert!(
            extents
                .column("where")
                .iter()
                .all(|place| !place.ends_with("T2 (line 2)")),
            "{}",
            extents.payload.dump()
        );
    }
}

/// `line` of the rows of one check.
fn check_lines(answer: &Answer, check: &str) -> Vec<String> {
    answer
        .rows()
        .iter()
        .filter(|row| row.get("checkId").as_str() == Some(check))
        .map(|row| row.get("line").dump())
        .collect()
}

#[test]
fn check_program_forgets_the_tool_after_a_change_that_names_none() {
    // The last `T1 M6` changes the tool, so the cut after it wants a spindle start.
    for change in [&["T2", "M6"][..], &["T=VC1 M6"]] {
        let mut program = vec!["G15 H1", "T1 M6", "S1000 M3", "G1 X1 F100"];
        program.extend(change);
        program.extend(["S900 M3", "G1 X2", "T1 M6", "G1 X3", "M30"]);
        let answer = Run::new(&program).command("program_checks");
        let last = (program.len() - 1).to_string();
        assert_eq!(
            check_lines(&answer, "toolChangeSpindle"),
            [last],
            "{}",
            answer.payload.dump()
        );
    }
}

#[test]
fn check_program_forgets_the_tool_after_such_a_change_on_fanuc_too() {
    // A general fault: Fanuc and Sinumerik also keep the `T` for a later `M6`.
    for change in [&["T2", "M6"][..], &["T#5 M6"]] {
        let mut program = vec!["G90 G21 G17", "T1 M6", "S1000 M3", "G1 X1. F100."];
        program.extend(change);
        program.extend(["S900 M3", "G1 X2.", "T1 M6", "G1 X3.", "M30"]);
        let mut run = Run::new(&program);
        run.dialect = "fanuc-gcode";
        run.preset = "defaults";
        let answer = run.command("program_checks");
        let last = (program.len() - 1).to_string();
        assert_eq!(
            check_lines(&answer, "toolChangeSpindle"),
            [last],
            "{}",
            answer.payload.dump()
        );
    }
}

// ---------------------------------------------------------------------------
// Two `T` words in a block: the rightmost one counts (programming manual, page 68)
// ---------------------------------------------------------------------------

#[test]
fn two_tool_words_change_to_the_last_one() {
    // The Tool List and Check Program say the same: T2 is the tool, and T1 is never fetched.
    for block in ["T1 T2 M6", "M6 T1 T2", "T1 M6 T2", "T1 T2 M177"] {
        let program = ["G15 H1", block, "M30"];
        let answer = Run::new(&program).command("program_checks");
        assert_eq!(
            check_lines(&answer, "blockWords"),
            ["2"],
            "{}",
            answer.payload.dump()
        );
        let message = answer.column("message").join("\n");
        assert!(message.contains("brings T2 into the spindle"), "{message}");
        let list = Run::new(&program).command("tool_list");
        assert_eq!(list.column("tool"), ["T2"], "{}", block);
    }
    // Without a change the last one counts too: it is the tool made ready.
    let program = ["G15 H1", "T1 T2", "M30"];
    let answer = Run::new(&program).command("program_checks");
    assert_eq!(check_lines(&answer, "blockWords"), ["2"]);
}

#[test]
fn every_tool_change_code_of_the_profile_is_a_change() {
    for code in ["M6", "M67", "M70", "M71", "M77", "M172", "M177"] {
        let change = format!("T2 {}", code);
        let program = [
            "G15 H1",
            "T1 M6",
            "S1000 M3",
            "G1 X1 F100",
            change.as_str(),
            "G1 X2",
            "M30",
        ];
        let list = Run::new(&program).command("tool_list");
        assert_eq!(list.column("tool"), ["T1", "T2"], "{}", code);
        let answer = Run::new(&program).command("program_checks");
        assert_eq!(check_lines(&answer, "toolChangeSpindle"), ["6"], "{}", code);
    }
}

// ---------------------------------------------------------------------------
// The reports: a spindle position is no speed of a tool, a stored feed is no feed rate
// ---------------------------------------------------------------------------

#[test]
fn a_spindle_position_is_not_in_the_speed_range_of_a_tool() {
    let program = [
        "G15 H1",
        "T1 M6",
        "G0 X0 S1000 M3",
        "G297",
        "S90",
        "G296",
        "S1200",
        "G1 X1 F100",
    ];
    let answer = Run::new(&program).command("tool_list");
    assert_eq!(
        answer.column("speed"),
        ["1000-1200"],
        "{}",
        answer.payload.dump()
    );
    answer.says(
        5,
        "T1: the S of 1 block is a spindle position (G297 is in force), not a spindle speed",
    );
    // The `G297` above a selection counts.
    let program = ["G15 H1", "G297", "T1 M6", "S90", "G1 X1 F100"];
    let answer = Run::new(&program).selected(3, 5).command("tool_list");
    assert_eq!(answer.column("speed"), [""], "{}", answer.payload.dump());
    answer.says(4, "a spindle position");
}

#[test]
fn a_stored_feed_is_listed_apart_from_the_feed_range_of_a_tool() {
    let program = [
        "G15 H1",
        "T1 M6",
        "S1000 M3",
        "G1 X0 F100",
        "X10 F5",
        "X20 F9",
        "X30 F5.",
        "T2 M6",
        "S1000 M3",
        "G1 X40 F5",
    ];
    let answer = Run::new(&program).command("tool_list");
    assert_eq!(
        answer.column("feed"),
        ["5.-100; stored F5, F9", "stored F5"],
        "{}",
        answer.payload.dump()
    );
    answer.says(
        5,
        "T1: the F of 2 blocks is the number of a feed stored on the machine (F5, F9), not a \
         feed rate, so it is not in the range.",
    );
    answer.says(10, "T2: the F of 1 block is the number of a feed stored");
    // A change with a tool number that cannot be read keeps it too.
    let program = ["G15 H1", "T=VC1 M6", "S1000 M3", "G1 X0 F5"];
    let answer = Run::new(&program).command("tool_list");
    answer.says(2, "1 feed (F5)");
}

#[test]
fn a_move_at_a_stored_feed_is_not_timed() {
    let program = [
        "G15 H1",
        "T1 M6",
        "S1000 M3",
        "G0 X0 Y0 Z0",
        "G1 X0 F100",
        "X10 F5",
        "X100",
        "X110 F5.",
    ];
    let answer = Run::new(&program).command("time_estimate");
    // Only `X110 F5.` is timed: 10 mm at 5 mm/min.
    assert!(
        answer.message().contains("feed 2:00.0"),
        "{}",
        answer.message()
    );
    assert!(
        answer
            .message()
            .contains("2 moves whose feed cannot be read"),
        "{}",
        answer.message()
    );
    for line in [6, 7] {
        answer.says(line, "(F5, a feed that is stored on the machine)");
    }
}

// ---------------------------------------------------------------------------
// Feed per revolution: `S` is in 1/min and `G95` multiplies the feed by it; `G96` and `G97` are
// coordinate-system codes (OSP-P200M MG33-018-R11, p. 16, 35, 36, 274; 5d-05)
// ---------------------------------------------------------------------------

/// The feed time of the last block: 10 mm behind `before`, at `F0.1` under `G95`.
fn time_of_a_revolution_feed(before: &[&str], last: &str) -> Answer {
    let mut program = vec!["G15 H1", "T1 M6", "G0 X0 Y0 Z0"];
    program.extend(before);
    program.push(last);
    Run::new(&program).command("time_estimate")
}

#[test]
fn a_feed_per_revolution_is_timed_with_the_speed() {
    // 10 mm at 0.1 mm for one turn are 100 turns, 6 s at 1000/min.
    for before in [
        &["S1000 M3", "G95"][..],
        &["G97", "S1000 M3", "G95"],
        &["G196 S120", "G197 S1000", "G95"],
        &["S1000 M3", "G297", "S90", "G296 S1000", "G95"],
    ] {
        let answer = time_of_a_revolution_feed(before, "G1 X10 F0.1");
        assert!(
            answer.message().contains("feed 0:06.0"),
            "{:?}: {}",
            before,
            answer.payload.dump()
        );
        assert!(
            !answer.message().contains("feed cannot be read"),
            "{:?}: {}",
            before,
            answer.message()
        );
    }
}

#[test]
fn a_feed_per_revolution_without_a_known_speed_is_not_timed() {
    let feed = "G1 X10 F0.1";
    for (before, last, why) in [
        (
            &["S1000 M3", "G196", "G95"][..],
            feed,
            "is a cutting speed (G196)",
        ),
        // The number behind `G196` stays a cutting speed until a new S.
        (
            &["G196 S120", "G197", "G95"],
            feed,
            "is a cutting speed (G196)",
        ),
        (
            &["S1000 M3", "G297", "G95"],
            feed,
            "is a position of the spindle (G297)",
        ),
        (
            &["S1000 M3", "G297", "S90", "G296", "G95"],
            feed,
            "is a position of the spindle (G297)",
        ),
        (&["S=VC1 M3", "G95"], feed, "no spindle speed in force"),
        (&["M3", "G95"], feed, "no spindle speed in force"),
        (&["S1000 M3", "G95"], "G1 X10 F5", "stored on the machine"),
        (&["S1000 M3", "G95"], "G1 X10 F0", "a feed of 0"),
        (&["S1000 M3", "G431", "G95"], feed, "not estimated"),
    ] {
        let answer = time_of_a_revolution_feed(before, last);
        assert!(
            answer.message().contains("feed 0:00.0"),
            "{:?}: {}",
            before,
            answer.payload.dump()
        );
        answer.says(3 + before.len() + 1, why);
    }
}

#[test]
fn check_program_does_not_compare_a_spindle_position_with_the_top_speed() {
    let program = ["G15 H1", "S1000 M3", "G297", "S90", "G296", "S95", "M30"];
    let mut run = Run::new(&program);
    run.limits = Some(Json::parse(r#"{"units":"mm","spindle":{"main":80}}"#).expect("limits"));
    let answer = run.command("program_checks");
    assert_eq!(
        check_lines(&answer, "speedLimit"),
        ["2", "6"],
        "{}",
        answer.payload.dump()
    );
    // The `G297` above a selection counts.
    let mut run = Run::new(&program).selected(4, 4);
    run.limits = Some(Json::parse(r#"{"units":"mm","spindle":{"main":80}}"#).expect("limits"));
    let answer = run.command("program_checks");
    assert!(
        check_lines(&answer, "speedLimit").is_empty(),
        "{}",
        answer.payload.dump()
    );
}

#[test]
fn address_arithmetic_leaves_a_stored_feed_and_writes_none() {
    let program = ["G90 G17 G94", "G15 H1", "G1 X10 F100", "X20 F5", "X30 F40."];
    let answer = Run::new(&program)
        .param("addresses", Json::Arr(vec![Json::from("F")]))
        .param("operation", Json::from("multiply"))
        .param("operand", Json::from("0.05"))
        .command("address_arithmetic");
    // 100 x 0.05 is 5, which without a point would pick stored feed 5.
    answer.wrote(&["G90 G17 G94", "G15 H1", "G1 X10 F5.", "X20 F5", "X30 F2."]);
    answer.says(4, "picks a feed that is stored on the machine");
}

// ---------------------------------------------------------------------------
// The words of a macro call: every address but `G`, `M`, `N` and `O` hands over a value
// (programming manual, page 195), so an `F`, an `S` and a `T` there are none of the program
// ---------------------------------------------------------------------------

#[test]
fn the_words_of_a_macro_are_no_feed_speed_or_tool() {
    for call in ["G111", "G350", "G101", "G301", "G501", "G580"] {
        let line = format!("{} F200 S90 T5", call);
        let program = [
            "G15 H1",
            "T1 M6",
            "G0 X0 S1000 M3",
            "G1 X5 F500",
            line.as_str(),
        ];
        let answer = Run::new(&program).percent(50).command("scale_feed");
        assert_eq!(
            answer.text().split('\n').collect::<Vec<_>>()[3..],
            ["G1 X5 F250", line.as_str()],
            "{}",
            call
        );
        let answer = Run::new(&program).percent(50).command("scale_speed");
        assert_eq!(
            answer.text().split('\n').collect::<Vec<_>>()[2..],
            ["G0 X0 S500 M3", "G1 X5 F500", line.as_str()],
            "{}",
            call
        );
        let answer = Run::new(&program).command("tool_list");
        assert_eq!(answer.rows().len(), 1, "{}", answer.payload.dump());
        let row = answer.rows()[0].dump();
        for word in ["200", "90"] {
            assert!(!row.contains(word), "{}: {}", call, row);
        }
    }
}
