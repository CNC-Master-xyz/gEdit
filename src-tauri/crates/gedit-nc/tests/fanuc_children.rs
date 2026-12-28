//! Haas milling and Mazak EIA/ISO, the two dialects that are children of the Fanuc mill, and
//! the faults they showed in the shipped Fanuc mill: short programs a built-in command got
//! silently wrong, reported falsely or refused without a reason.
//!
//! The two dialects are put together here from their own files and the resolved Fanuc files, by
//! the rules the app resolves them with. Where a test is about a mark of the data, it also takes
//! the mark out of a copy of the context, to show that the result rests on it.
//!
//! Page numbers: `Haas` is the training book of the VF series, V1.3 (German); `Fanuc 30i-B` is
//! the operator's manual B-64484EN, `Fanuc 16i/18i-M` is B-63534EN; `Mazak` is the EIA/ISO
//! programming manual of the Matrix 2, H740PB6043G.

use std::path::{Path, PathBuf};

use gedit_nc::backplot;
use gedit_nc::commands;
use gedit_nc::json::{Json, Obj};

const FANUC: &str = "fanuc-gcode";
const HAAS: &str = "haas";
const MAZAK: &str = "mazak";
const SINUMERIK: &str = "sinumerik-mill";
const OKUMA_MILL: &str = "okuma-osp-mill";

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

/// The child's objects key by key over the parent's, its lists and values whole.
fn merged(parent: &Json, child: &Json) -> Json {
    let (Some(old), Some(new)) = (parent.as_obj(), child.as_obj()) else {
        return child.clone();
    };
    let mut out = old.clone();
    for (key, value) in new.iter() {
        if key == "extends" {
            continue;
        }
        let value = old
            .get(key)
            .map_or_else(|| value.clone(), |old| merged(old, value));
        out.insert(key, value);
    }
    Json::Obj(out)
}

/// The profile, the codes and the machine of `dialect`.
struct Dialect {
    id: &'static str,
    profile: Json,
    codes: Vec<Json>,
    machine: Json,
}

impl Dialect {
    fn new(dialect: &'static str) -> Dialect {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let resolved = root.join("tests/fixtures/resolved");
        let child = dialect == HAAS || dialect == MAZAK;
        let base = if child { FANUC } else { dialect };
        let effective = load(&resolved.join(format!("effective/{}/defaults.json", base)));
        let mut profile = effective.get("profile").clone();
        let codes = effective.get("codes").as_str().expect("codes");
        let codes = load(&resolved.join(format!("codes/{}.json", codes)));
        let mut codes = codes.get("codes").items().to_vec();
        if child {
            let data = root.join("src/lib/data");
            let own = load(&data.join(format!("profiles/{}.json", dialect)));
            profile = merged(&profile, &own);
            let own = load(&data.join(format!("codes/{}.json", dialect)));
            let gone = own.get("remove").items();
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
        }
        Dialect {
            id: dialect,
            profile,
            codes,
            machine: effective.get("machine").clone(),
        }
    }

    /// The entry `code` with `value` at `key`; [`Json::Null`] takes the key away.
    fn entry(mut self, code: &str, key: &str, value: Json) -> Dialect {
        let entry = self
            .codes
            .iter_mut()
            .find(|entry| entry.get("code").as_str() == Some(code))
            .unwrap_or_else(|| panic!("no entry {}", code));
        *entry = with(entry, key, value);
        self
    }

    /// The entry `code` with `value` at `key` of its parameter `address`.
    fn param(self, code: &str, address: &str, key: &str, value: Json) -> Dialect {
        let of = |json: &Json, key: &str, text: &str| json.get(key).as_str() == Some(text);
        let entry = self.codes.iter().find(|entry| of(entry, "code", code));
        let params = entry.expect("an entry").get("params").items();
        assert!(params.iter().any(|param| of(param, "address", address)));
        let params = params
            .iter()
            .map(|param| {
                if of(param, "address", address) {
                    with(param, key, value.clone())
                } else {
                    param.clone()
                }
            })
            .collect();
        self.entry(code, "params", Json::Arr(params))
    }

    /// Runs `command` on the lines `from` to `to` of `program` (`None`: the whole document).
    fn context(
        &self,
        params: &[(&str, Json)],
        program: &[&str],
        selection: Option<(usize, usize)>,
    ) -> Json {
        let (from, to) = selection.unwrap_or((1, program.len()));
        let mut scope = vec![
            ("scope", Json::from("document")),
            ("startLine", Json::Int(from as i64)),
            ("endLine", Json::Int(to as i64)),
        ];
        if selection.is_some() {
            scope[0].1 = Json::from("selection");
            scope.push(("precedingLines", texts(&program[..from - 1])));
            scope.push(("followingLines", texts(&program[to..])));
        }
        object(&[
            ("contract", Json::Int(2)),
            (
                "document",
                object(&[
                    ("path", Json::Null),
                    ("name", Json::from("input.nc")),
                    ("profile", Json::from(self.id)),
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
            ("params", object(params)),
            ("profile", self.profile.clone()),
            ("codes", Json::Arr(self.codes.clone())),
            ("machine", self.machine.clone()),
        ])
    }

    fn run(
        &self,
        command: &str,
        params: &[(&str, Json)],
        program: &[&str],
        selection: Option<(usize, usize)>,
    ) -> Answer {
        let (from, to) = selection.unwrap_or((1, program.len()));
        let context = self.context(params, program, selection);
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

    /// Rotates the lines `from` to the last of `program` by 90 degrees.
    fn rotate(&self, program: &[&str], from: usize) -> Answer {
        let angle = [("angle", Json::Int(90))];
        self.run("rotate", &angle, program, Some((from, program.len())))
    }

    /// Check Program on the whole of `program`: `line check` of the rows.
    fn checked(&self, program: &[&str]) -> Vec<String> {
        let answer = self.run("program_checks", &[], program, None);
        let rows = answer.payload.get("rows").items();
        rows.iter()
            .map(|row| {
                let check = row.get("checkId").as_str().unwrap_or("");
                format!("{} {}", row.get("line").dump(), check)
            })
            .collect()
    }

    fn expand(&self, program: &[&str]) -> Answer {
        let params = [
            ("peckRetract", Json::from("0.25")),
            ("peckClearance", Json::from("0.25")),
            ("motionUnits", Json::from("mm")),
        ];
        self.run("expand_cycles", &params, program, None)
    }
}

/// Statistics and Time: what it answers for the whole of `program`.
fn time(dialect: &Dialect, program: &[&str]) -> Answer {
    let params = [
        ("motionUnits", Json::from("mm")),
        ("rapidX", Json::Int(30000)),
        ("rapidY", Json::Int(30000)),
        ("rapidZ", Json::Int(20000)),
        ("rapidKind", Json::from("straight")),
        ("toolChange", Json::Int(4)),
    ];
    dialect.run("time_estimate", &params, program, None)
}

/// What a command answered: the text, the message, the findings and the rows.
struct Answer {
    before: String,
    payload: Json,
}

impl Answer {
    fn text(&self) -> &str {
        self.payload.get("text").as_str().unwrap_or("")
    }

    /// The feed length of the whole program (Statistics and Time).
    fn feed_length(&self) -> &str {
        let total = self
            .text()
            .lines()
            .find_map(|line| line.trim_start().strip_prefix("Total"))
            .expect("a total");
        total.split_whitespace().next().expect("a feed length")
    }

    /// `where axis min max unresolved` of the rows of the whole program (Extents).
    fn ranges(&self) -> Vec<String> {
        self.payload
            .get("rows")
            .items()
            .iter()
            .filter(|row| row.get("scope").as_str() == Some("program"))
            .map(|row| {
                format!(
                    "{} {} {} {}",
                    row.get("axisId").as_str().unwrap_or(""),
                    row.get("min").as_str().unwrap_or(""),
                    row.get("max").as_str().unwrap_or(""),
                    row.get("unresolved").dump()
                )
            })
            .collect()
    }

    /// `line reason` of every finding, in their order.
    fn findings(&self) -> Vec<String> {
        self.payload
            .get("findings")
            .items()
            .iter()
            .map(|finding| {
                format!(
                    "{} {}",
                    finding.get("line").dump(),
                    finding.get("reason").as_str().unwrap_or("")
                )
            })
            .collect()
    }

    /// The messages of the findings on `line`, joined.
    fn said(&self, line: i64) -> String {
        let findings = self.payload.get("findings");
        let texts: Vec<&str> = findings
            .items()
            .iter()
            .filter(|finding| finding.get("line").as_int() == Some(line))
            .filter_map(|finding| finding.get("message").as_str())
            .collect();
        texts.join(" ")
    }

    /// The command changed nothing, for the reasons `findings` (`line reason` each).
    #[track_caller]
    fn refused(&self, findings: &[&str]) {
        assert_eq!(self.text(), self.before, "the text was changed");
        assert_eq!(self.findings(), findings, "{}", self.payload.dump());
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
}

// ---------------------------------------------------------------------------
// A move for one block is no motion code in force
// ---------------------------------------------------------------------------

/// `G31` moves for its own block only. The cut of a cycle after it is written with `G1`, also
/// where the entry of `G31` names no words of its own.
#[test]
fn a_cycle_is_never_written_out_with_a_move_for_one_block() {
    for dialect in [FANUC, HAAS] {
        let dialect = Dialect::new(dialect).entry("G31", "params", Json::Null);
        let answer = dialect.expand(&[
            "G90 G21 G17 G54",
            "G0 X0. Y0. Z50.",
            "G31 X5. F50.",
            "G0 X0. Y0. Z50.",
            "G98 G81 X5. Y5. Z-10. R2. F100.",
            "G80",
        ]);
        answer.wrote(&[
            "G90 G21 G17 G54",
            "G0 X0. Y0. Z50.",
            "G31 X5. F50.",
            "G0 X0. Y0. Z50.",
            "G98 X5. Y5.",
            "Z2.",
            "G1 Z-10. F100.",
            "G0 Z50.",
            "G80",
        ]);
    }
}

// ---------------------------------------------------------------------------
// An arc that runs more than once, or makes more than one turn
// ---------------------------------------------------------------------------

/// Thread milling from the bottom up. On a Haas `L6` runs the block six times (p. 56: `L` is
/// the number of whole threads, the rise of the block is one pitch).
const THREAD_BY_L: [&str; 9] = [
    "G90 G21 G17 G54",
    "G0 X0. Y0. Z3.",
    "G1 Z-20. F300.",
    "X10.",
    "G91 G3 I-10. Z2. L6",
    "G90 G0 X0.",
    "G98 G81 X5. Y5. Z-22. R-6. F100.",
    "G80",
    "M30",
];

/// `dialect` without the mark that says what the count word `address` of its arcs counts.
fn without_arc_count(dialect: &'static str, address: &str) -> Dialect {
    ["G2", "G3"]
        .iter()
        .fold(Dialect::new(dialect), |dialect, code| {
            dialect.param(code, address, "arcCount", Json::Null)
        })
}

#[test]
fn a_repeated_helix_ends_as_many_pitches_further() {
    let haas = Dialect::new(HAAS);
    let expanded = haas.expand(&THREAD_BY_L);
    assert_eq!(expanded.findings(), [""; 0]);
    // The tool stands at Z-8 after the thread, not at Z-18.
    let lines: Vec<&str> = expanded.text().split('\n').collect();
    assert_eq!(
        lines[6..10],
        ["G98 X5. Y5.", "Z-6.", "G1 Z-22. F100.", "G0 Z-8.000"]
    );

    let mut to_z = THREAD_BY_L[..5].to_vec();
    to_z.push("G1 X-1. Z20.");
    // Z2 after the thread and 20 further, still in increments.
    let extents = haas.run("extents", &[], &to_z, None);
    assert_eq!(extents.ranges(), ["X -10 10 0", "Y -10 10 0", "Z -20 12 0"]);

    // 23 + 10 to the start, then six turns of 62.864 mm.
    let time = time(&haas, &THREAD_BY_L[..5]);
    assert_eq!(time.feed_length(), "410.18");
}

/// Without a mark that says what a count on an arc means, nothing is known of the arc, nor of
/// an axis written as an increment.
#[test]
fn a_count_the_data_does_not_explain_leaves_the_position_open() {
    let haas = without_arc_count(HAAS, "L");
    haas.expand(&THREAD_BY_L).refused(&["7 start-unknown"]);
    let extents = haas.run("extents", &[], &THREAD_BY_L[..5], None);
    assert_eq!(extents.findings(), ["5 arc"]);
    assert_eq!(extents.ranges(), ["X 0 10 1", "Y 0 0 1", "Z -20 3 1"]);
    let time = time(&haas, &THREAD_BY_L[..5]);
    assert_eq!(
        time.findings(),
        ["2 position-unknown", "5 position-unknown"]
    );

    let program = ["G90 G21 G17 G54", "G0 X10. Y0. Z0.", "G1 Z-30. F300."];
    let helix = [&program[..], &["G3 X10. Y0. I-10. Z-18. P6 F300."]].concat();
    let extents = without_arc_count(MAZAK, "P").run("extents", &[], &helix, None);
    assert_eq!(extents.findings(), ["4 arc"]);
}

/// A count of 1 is one arc, and a count that is no whole number is not read.
#[test]
fn only_a_whole_count_is_read() {
    let haas = Dialect::new(HAAS);
    let thread = |count: &str| {
        let arc = format!("G91 G3 I-10. Z2. {}", count);
        let mut program = THREAD_BY_L[..4].to_vec();
        program.push(&arc);
        let answer = haas.run("extents", &[], &program, None);
        answer.ranges()[2].clone()
    };
    assert_eq!(thread("L1"), "Z -20 3 0");
    assert_eq!(thread("L15"), "Z -20 10 0");
    for count in ["L#1", "L1.5", "L0"] {
        assert_eq!(thread(count), "Z -20 3 1", "{}", count);
    }
}

/// `P` is the number of pitches of a helix whose end point is written, 1 when it is left out
/// (Mazak p. 101-102; the threading example of the SmoothG manual H749PB0026E, p. 73, writes
/// the whole depth in `Z` and the turns in `P`).
#[test]
fn the_turns_of_a_helix_are_counted_in_its_length() {
    let length = |arc: &str| {
        let program = ["G90 G21 G17 G54", "G0 X10. Y0. Z0.", "G1 Z-30. F300.", arc];
        let answer = time(&Dialect::new(MAZAK), &program);
        (answer.feed_length().to_string(), answer.findings().len())
    };
    assert_eq!(length("G3 X10. Y0. I-10. Z-18. F300.").0, "93.97");
    assert_eq!(length("G3 X10. Y0. I-10. Z-18. P1 F300.").0, "93.97");
    assert_eq!(length("G3 X10. Y0. I-10. Z-18. P6 F300.").0, "407.18");
    // How the turns of an arc that is no full circle are counted, the manual text does not say.
    assert_eq!(
        length("G3 X0. Y10. I-10. Z-18. P2 F300."),
        ("30.00".to_string(), 2)
    );
}

/// `L` on a Fanuc arc is the number of turns of a spiral or a cone, `Q` the change of its
/// radius per turn (30i-B p. 84-87, 16i/18i-M p. 80). The end point is written, the path
/// between is no plain arc.
#[test]
fn a_fanuc_spiral_is_no_plain_arc() {
    let fanuc = Dialect::new(FANUC);
    for spiral in [
        "G3 X0. Y20. I-10. J0. L3 F100.",
        "G3 X0. Y20. I-10. J0. Q5. F100.",
    ] {
        let program = ["G90 G21 G17 G54", "G0 X10. Y0. Z0.", spiral];
        let extents = fanuc.run("extents", &[], &program, None);
        assert_eq!(extents.findings(), ["3 arc"]);
        assert_eq!(extents.ranges()[..2], ["X 0 10 1", "Y 0 20 1"]);
        let time = time(&fanuc, &program);
        assert_eq!(
            time.findings(),
            ["2 position-unknown", "3 position-unknown"]
        );
    }
    // The words of another code of the block count nothing on the arc.
    let program = [
        "G90 G21 G17 G54",
        "G0 X10. Y0. Z0.",
        "G3 X0. Y10. I-10. J0. F100. M98 P1000 L3",
    ];
    let extents = fanuc.run("extents", &[], &program, None);
    assert!(!extents.findings().contains(&"3 arc".to_string()));
}

/// `TURN=` on a Sinumerik counts whole circles before the arc to the end point (840D sl, NC
/// programming, 2020, p. 204-205): two turns and a quarter are 141.46 mm, not 125.76 mm.
#[test]
fn the_arc_after_the_whole_turns_is_part_of_the_length() {
    let program = [
        "G90 G17 G54 G94",
        "G0 X10 Y0 Z0",
        "G3 X0 Y10 Z-5 I-10 J0 F100 TURN=2",
    ];
    let time = time(&Dialect::new(SINUMERIK), &program);
    assert_eq!(time.feed_length(), "141.46");
}

/// An arc that ends at its start is a full circle (840D sl, NC programming, 2020, p. 106 and
/// 189), and `TURN=` counts circles beside it (p. 205): `TURN=2` makes three, as the Backplot
/// draws them (`a_helix_with_extra_turns` in `tests/backplot.rs`).
#[test]
fn a_full_circle_and_its_extra_turns_are_all_part_of_the_length() {
    let length = |arc: &str| {
        let program = ["G90 G17 G54 G94", "G0 X10 Y0 Z0", arc];
        time(&Dialect::new(SINUMERIK), &program)
            .feed_length()
            .to_string()
    };
    assert_eq!(length("G3 X10 Y0 I-10 J0 F100"), "62.83");
    assert_eq!(length("G3 X10 Y0 I-10 J0 F100 TURN=0"), "62.83");
    assert_eq!(length("G3 X10 Y0 I-10 J0 F100 TURN=1"), "125.66");
    assert_eq!(length("G3 X10 Y0 I-10 J0 F100 TURN=2"), "188.50");
    assert_eq!(length("G2 I-10 J0 F100 TURN=2"), "188.50");
}

// ---------------------------------------------------------------------------
// A block the program jumps to by its number alone
// ---------------------------------------------------------------------------

/// The control comes to `N500` from `reached`, where the tool stands at X30 Y5; the block above
/// in the text left it at X0 Y0.
fn jump_to_500(reached: &str) -> [&str; 10] {
    [
        "O1000",
        "G90 G21 G17 G54 G94",
        "G0 X30. Y5. Z10.",
        "G1 Z0. F100.",
        reached,
        "G0 X0. Y0.",
        "M30",
        "N500 G1 Y40.",
        "X10.",
        "M99",
    ]
}

/// Haas: `M97 P500` runs the blocks from `N500` to `M99` of the same program (manual p. 173),
/// `M96 P500 Q8` goes on at `N500` while input 8 is not on. Fanuc: `M98 Q500` and
/// `M98 P1000 Q500` start at a block, `P` names the program (30i-B p. 332-333), `M99 P500` in a
/// main program goes on at `N500` (p. 331). Mazak: `M98 H500` (p. 269-273).
#[test]
fn the_position_at_a_block_reached_by_its_number_is_not_known() {
    for (dialect, reached) in [
        (HAAS, "M96 P500 Q8"),
        (HAAS, "M97 P500"),
        (HAAS, "M97 P500 L3"),
        (FANUC, "M98 Q500"),
        (FANUC, "M98 P1000 Q500"),
        (FANUC, "/M99 P500"),
        (MAZAK, "M98 H500"),
        (MAZAK, "M98 P1000 H500 L2"),
    ] {
        let program = jump_to_500(reached);
        let answer = Dialect::new(dialect).rotate(&program[..9], 8);
        assert_eq!(answer.text(), answer.before, "{} {}", dialect, reached);
        assert_eq!(answer.findings(), ["8 position-unknown"], "{}", reached);
    }
}

/// The blocks after one that writes both axes of the plane can be turned.
#[test]
fn the_position_is_known_again_once_it_is_written() {
    let program = jump_to_500("M98 Q500");
    Dialect::new(FANUC)
        .rotate(
            &[&program[..7], &["N500 G0 X1. Y2.", "G1 Y40."]].concat(),
            9,
        )
        .wrote(&["G1 X-40. Y1."]);
}

/// A block of another program with the same number is no block of this one.
#[test]
fn a_block_of_a_called_program_is_none_of_this_one() {
    let program = jump_to_500("M98 P2000 Q500");
    Dialect::new(FANUC)
        .rotate(&program[..9], 8)
        .wrote(&["N500 G1 X-40. Y0.", "X-40. Y10."]);
}

// ---------------------------------------------------------------------------
// Address Arithmetic on words that are no sizes
// ---------------------------------------------------------------------------

/// Every address a calculation is asked for along with the axes.
const SIZES: [&str; 14] = [
    "X", "Y", "Z", "I", "J", "K", "L", "P", "H", "D", "Q", "R", "E", "F",
];

/// Doubles the words of `addresses` in `block`: the block after it, and `reason word` of the
/// findings.
fn doubled(dialect: &'static str, block: &str, addresses: &[&str]) -> (String, Vec<String>) {
    let params = [
        ("operation", Json::from("multiply")),
        ("operand", Json::Int(2)),
        ("addresses", texts(addresses)),
    ];
    let program = ["G90 G17 G21", block];
    let answer = Dialect::new(dialect).run("address_arithmetic", &params, &program, None);
    let kept = answer
        .payload
        .get("findings")
        .items()
        .iter()
        .map(|finding| {
            let message = finding.get("message").as_str().unwrap_or("");
            format!(
                "{} {}",
                finding.get("reason").as_str().unwrap_or(""),
                message.split(':').next().unwrap_or("")
            )
        })
        .collect();
    (
        answer.text().split('\n').nth(1).unwrap_or("").to_string(),
        kept,
    )
}

/// `K` of a Fanuc drilling cycle is the number of repeats (30i-B, drilling cycles), `P` and `L`
/// of `M98` a program and how often it runs. `K6` holes instead of `K3` is another part.
#[test]
fn a_repeat_count_and_a_program_number_are_not_calculated() {
    let (block, kept) = doubled(FANUC, "G81 X10. Y10. Z-5. R2. F100. K3", &SIZES);
    assert_eq!(block, "G81 X20. Y20. Z-10. R4. F100. K3");
    assert_eq!(kept, ["data F100.", "count K3"]);
    let (block, kept) = doubled(FANUC, "M98 P1000 L3", &SIZES);
    assert_eq!(block, "M98 P1000 L3");
    assert_eq!(kept, ["count P1000", "count L3"]);
    // Asked for by itself, a count is calculated, as the guide says.
    let count = doubled(FANUC, "G81 X10. Y10. Z-5. R2. F100. K3", &["K"]);
    assert_eq!(count.0, "G81 X10. Y10. Z-5. R2. F100. K6");
    let count = doubled(FANUC, "G81 X10. Y10. Z-5. R2. F100. K3", &["X", "K"]);
    assert_eq!(count.0, "G81 X20. Y10. Z-5. R2. F100. K3");
}

/// The words the code databases of the two dialects mark as counts, numbers and modes.
#[test]
fn counts_and_numbers_of_the_new_dialects_are_not_calculated() {
    for (dialect, block, kept) in [
        (MAZAK, "M98 P100 L3", &["count P100", "count L3"][..]),
        (MAZAK, "G61.1 P3", &["count P3"]),
        (HAAS, "G187 P2", &["count P2"]),
        (HAAS, "G103 P5", &["count P5"]),
        (HAAS, "M19 P90", &["count P90"]),
        (HAAS, "M59 P1100", &["count P1100"]),
        (HAAS, "M96 P5 Q8", &["machine-dependent P5", "count Q8"]),
    ] {
        assert_eq!(
            doubled(dialect, block, &SIZES),
            (
                block.to_string(),
                kept.iter().map(|k| k.to_string()).collect()
            )
        );
    }
    for (dialect, block, after) in [
        (
            MAZAK,
            "G81 X10. Y10. Z-5. R2. F100. L3",
            "G81 X20. Y20. Z-10. R4. F100. L3",
        ),
        (
            MAZAK,
            "G84 X10. Y10. Z-5. R2. F1. H100",
            "G84 X20. Y20. Z-10. R4. F1. H100",
        ),
        (
            MAZAK,
            "G2 X10. Y10. Z5. I5. J0. P2",
            "G2 X20. Y20. Z10. I10. J0. P2",
        ),
        (HAAS, "G187 P2 E0.05", "G187 P2 E0.10"),
    ] {
        assert_eq!(doubled(dialect, block, &SIZES).0, after);
    }
}

/// The Mazak hole patterns (p. 224-228: circle, line, arc, grid) write their centre, radius,
/// angle and number of holes with `X`, `Y`, `I`, `J`, `K` and `P`: no words of the path.
#[test]
fn a_hole_pattern_is_not_calculated_in_parts() {
    for block in [
        "G34.1 X50. Y50. I20. J30. K6",
        "G35 X1. Y1. I10. J30. K5",
        "G36 X1. Y1. I10. J30. P5. K5",
        "G37.1 X1. Y1. I10. P5 J10. K4",
    ] {
        let (after, kept) = doubled(MAZAK, block, &SIZES);
        assert_eq!(after, block);
        assert_eq!(kept.len(), 1);
        assert!(kept[0].starts_with("cycle-position"), "{:?}", kept);
    }
}

// ---------------------------------------------------------------------------
// A subprogram behind the end of the program it belongs to
// ---------------------------------------------------------------------------

/// A main program with its subprogram behind the end, both under one program number. `call`
/// runs the blocks from `N1000` to `M99`; the spindle runs when it does.
fn with_local_subprogram<'a>(call: &'a str, end: &'a str) -> [&'a str; 10] {
    [
        "O1000",
        "G90 G21 G17 G54 G94",
        "S1000 M3",
        "G0 X0. Y0.",
        "G1 Z-1. F100.",
        call,
        "M5",
        end,
        "N1000 G1 X5. F100.",
        "M99",
    ]
}

/// Haas `M97` (manual p. 173), Fanuc `M98 Q` and `M98 P Q` with the number of the program
/// itself (30i-B p. 332-333), Mazak `M98 H` (p. 269-273).
#[test]
fn a_local_subprogram_runs_with_the_spindle_of_its_call() {
    for (dialect, call) in [
        (HAAS, "M97 P1000 L2"),
        (FANUC, "M98 Q1000"),
        (FANUC, "M98 P1000 Q1000"),
        (MAZAK, "M98 H1000 L2"),
    ] {
        let program = with_local_subprogram(call, "M30");
        let rows = Dialect::new(dialect).checked(&program);
        assert_eq!(rows, [""; 0], "{} {}", dialect, call);
    }
}

/// Nothing calls the blocks, or the block of another program: they never run.
#[test]
fn blocks_behind_the_end_that_nothing_calls_are_still_reported() {
    for call in ["G4 X1.", "M98 P2000 Q1000"] {
        let rows = Dialect::new(FANUC).checked(&with_local_subprogram(call, "M30"));
        assert_eq!(rows, ["9 programFrame"], "{}", call);
    }
    // `/M30` does not end the program while the switch for skipped blocks is off.
    let rows = Dialect::new(FANUC).checked(&with_local_subprogram("M98 Q1000", "/M30"));
    assert_eq!(rows, ["9 spindleOff"]);
}

// ---------------------------------------------------------------------------
// Tool centre point control: the setting is the dialect's own
// ---------------------------------------------------------------------------

/// Which machine setting chooses the coordinate system of `G43.4` differs: parameter 19696 on a
/// Fanuc, bit 2 of `F85` on a Mazak (p. 445: 1 is the workpiece's). No Haas manual names one.
#[test]
fn the_note_under_tool_centre_point_control_names_the_setting_of_the_dialect() {
    let program = [
        "G90 G21 G17 G54",
        "G0 X0. Y0. Z50. A0. B0. C0.",
        "G43.4 H1 Z50.",
        "G1 X10. B10. F100.",
    ];
    let shift = [
        ("dx", Json::Int(5)),
        ("dy", Json::Int(0)),
        ("dz", Json::Int(0)),
    ];
    let note = |dialect: &Dialect| {
        let answer = dialect.run("translate", &shift, &program, None);
        let message = answer.payload.get("message").as_str().unwrap_or("");
        let row = answer.said(4);
        let table = |text: &str| {
            let (_, rest) = text.split_once("the table coordinate system").expect(text);
            rest.split([',', '.']).next().unwrap_or("").to_string()
        };
        assert_eq!(table(message), table(&row));
        table(&row)
    };
    assert_eq!(note(&Dialect::new(FANUC)), " (parameter 19696 bit 5 = 0)");
    assert_eq!(note(&Dialect::new(HAAS)), "");
    assert_eq!(note(&Dialect::new(MAZAK)), " (F85 bit 2 = 0)");
    // Without its own key a child says what its parent says.
    for child in [HAAS, MAZAK] {
        let mut dialect = Dialect::new(child);
        let syntax = with(dialect.profile.get("syntax"), "tcpTableSetting", Json::Null);
        dialect.profile = with(&dialect.profile, "syntax", syntax);
        assert_eq!(note(&dialect), " (parameter 19696 bit 5 = 0)", "{}", child);
    }
}

// ---------------------------------------------------------------------------
// Pockets and hole patterns in Extents
// ---------------------------------------------------------------------------

/// Extents of `cycle` after a move to X10 Y10 Z5 and to Z-1: its ranges and findings.
fn extents_of(dialect: &'static str, cycle: &[&str]) -> (Vec<String>, Vec<String>) {
    let mut program = vec!["G90 G21 G17 G54 G94", "G0 X10. Y10. Z5.", "G1 Z-1. F100."];
    program.extend(cycle);
    let answer = Dialect::new(dialect).run("extents", &[], &program, None);
    (answer.ranges(), answer.findings())
}

/// Haas VF training manual V1.3, pages 36 to 38: a circular pocket (`G12`, `G13`) goes out to
/// its radius, a hole pattern (`G70` to `G72`) places its holes around the position of the
/// block, at the depth of the cycle before it. Extents took the position of the block for all
/// of it and said that nothing was left out.
#[test]
fn a_pocket_and_a_hole_pattern_reach_further_than_their_block() {
    for pocket in ["G12 Z-2. I20. D1 F100.", "G13 Z-2. I5. K20. Q2. D1 F100."] {
        let (ranges, findings) = extents_of(HAAS, &[pocket]);
        assert_eq!(ranges, ["X 10 10 1", "Y 10 10 1", "Z -2 5 0"], "{}", pocket);
        assert_eq!(findings, ["4 cycle"], "{}", pocket);
    }
    for pattern in ["G70 I20. J0. L4", "G71 I20. J0. K30. L4", "G72 I20. J0. L4"] {
        let drilled = ["G81 G98 Z-15. R1. F100. L0", pattern, "G80"];
        let (ranges, findings) = extents_of(HAAS, &drilled);
        assert_eq!(
            ranges,
            ["X 10 10 1", "Y 10 10 1", "Z -1 5 1"],
            "{}",
            pattern
        );
        assert_eq!(findings, ["5 cycle"], "{}", pattern);
    }
}

/// Mazak SmoothG EIA/ISO, hole patterns: `G34.1` to `G37.1` drill with the cycle in force. The
/// positions were reported as not resolved, the depth of the holes was not.
#[test]
fn the_depth_of_a_pattern_with_its_own_positions_is_open_too() {
    let pattern = "G34.1 X50. Y50. I20. J0. K6";
    let drilled = ["G81 G98 Z-15. R1. F100. L0", pattern, "G80"];
    let (ranges, findings) = extents_of(MAZAK, &drilled);
    assert_eq!(ranges, ["X 10 10 1", "Y 10 10 1", "Z -1 5 1"]);
    assert_eq!(findings, ["5 cycle", "5 cycle-position"]);
}

/// After such a block the tool is not where the block began: the next move has no known start.
#[test]
fn the_position_after_a_hole_pattern_is_not_known() {
    let program = [
        "G90 G21 G17 G54 G94",
        "G0 X10. Y10. Z5.",
        "G81 G98 Z-15. R1. F100. L0",
        "G70 I20. J0. L4",
        "G80",
        "G1 X40. F200.",
    ];
    Dialect::new(HAAS)
        .rotate(&program, 6)
        .refused(&["6 position-unknown"]);
}

/// Fanuc `K0` stores the cycle and drills nothing, or drills once where parameter K0D is 1 (0i-D
/// parameter manual B-64310EN-01, page 219); the next block drills to its depth. As long as the
/// position is not known, that hole is not placed, and its depth was left out of the range
/// without a word. The range shows the stored depth from the next hole on, and the hole still
/// counts as not resolved. A `K0` without a position keeps the depth.
#[test]
fn the_depth_of_a_stored_cycle_is_open_as_long_as_its_holes_are() {
    let stored = ["G81 G98 X0. Y0. Z-15. R1. F100. K0", "X20.", "G80"];
    let (ranges, findings) = extents_of(FANUC, &stored);
    assert_eq!(ranges, ["X 10 20 1", "Y 10 10 1", "Z -15 5 1"]);
    assert_eq!(findings, ["4 cycle"]);

    let stored = ["G81 G98 Z-15. R1. F100. K0", "X20.", "G80"];
    let (ranges, findings) = extents_of(FANUC, &stored);
    assert_eq!(ranges, ["X 10 20 0", "Y 10 10 0", "Z -15 5 0"]);
    assert_eq!(findings, Vec::<String>::new());
}

/// The Backplot leaves such a block out and says so.
#[test]
fn a_hole_pattern_is_not_drawn_and_said_so() {
    let program = [
        "G90 G21 G17 G54 G94",
        "G0 X10. Y10. Z5.",
        "G81 G98 Z-15. R1. F100. L0",
        "G70 I20. J0. L4",
        "G80",
    ];
    let lines: Vec<String> = program.iter().map(|line| line.to_string()).collect();
    let context = Dialect::new(HAAS).context(&[], &program, None);
    let plot = Json::parse(&backplot::compute(&context, &lines).expect("a backplot")).unwrap();
    let mut left_out = plot.get("notDrawn").items().iter();
    let left_out = left_out.find(|row| row.get("line").as_int() == Some(4));
    let left_out = left_out.expect("a row for the pattern");
    assert_eq!(left_out.get("reason").as_str(), Some("cycle"));
    assert_eq!(left_out.get("detail").as_str(), Some("G70 (line 4)"));
}

/// Haas `L` beside a straight move. The Haas pages at hand describe it on arcs, cycles and
/// calls only (training book V1.3, p. 11, 20 to 38 and 56), so where `G91 G1 X10. L3` ends is
/// open: it was read as one move of 10 mm. Every command takes the end as not known now.
#[test]
fn a_straight_move_with_a_repeat_count_ends_nowhere_known() {
    let haas = Dialect::new(HAAS);
    let program = |block: &'static str| {
        let head = ["G90 G21 G17 G54 G94", "G0 X0. Y0. Z5."];
        [head[0], head[1], block, "G90 Y5.", "X50.", "M30"]
    };
    let road = program("G91 G1 X10. L3 F100.");
    let extents = |program: &[&str]| haas.run("extents", &[], program, None);
    assert_eq!(extents(&road).ranges(), ["X 0 50 1", "Y 0 5 0", "Z 5 5 0"]);
    assert_eq!(extents(&road).findings(), ["3 repeat"]);
    assert_eq!(time(&haas, &road).feed_length(), "5.00");
    let turned = haas.rotate(&road, 4);
    assert_eq!(turned.findings(), ["4 position-unknown"]);
    // Mirror needs the X as well: `Y5.` alone would cut at the X that was not mirrored (5a-34).
    for block in [
        "G91 G1 X10. L3 F100.",
        "G91 G1 X10. L0 F100.",
        "G1 X10. L#1 F100.",
        "G1 X10. L0 F100.",
    ] {
        let text = |value: &str| Json::Str(value.to_string());
        let about = [
            ("about", text("y-axis")),
            ("px", text("0")),
            ("py", text("0")),
        ];
        let mirrored = haas.run("mirror", &about, &program(block), Some((4, 5)));
        mirrored.refused(&["4 position-unknown"]);
    }

    let lines: Vec<String> = road.iter().map(|line| line.to_string()).collect();
    let plot = backplot::compute(&haas.context(&[], &road, None), &lines).expect("a backplot");
    let plot = Json::parse(&plot).unwrap();
    let left_out = plot.get("notDrawn").items().iter();
    let left_out: Vec<(Option<i64>, Option<&str>)> = left_out
        .map(|row| (row.get("line").as_int(), row.get("reason").as_str()))
        .filter(|(line, _)| line.is_some_and(|line| line > 2))
        .collect();
    assert_eq!(left_out[0], (Some(3), Some("repeat")));

    // A number of runs nobody can read leaves a position open as well: it may be none.
    for block in [
        "G91 G1 X10. L0 F100.",
        "G91 G1 X10. L#1 F100.",
        "G1 X10. L0 F100.",
    ] {
        assert_eq!(extents(&program(block)).findings(), ["3 repeat"], "{block}");
    }
    // One run is the plain move, and a position is reached however often the block runs.
    for block in ["G91 G1 X10. L1 F100.", "G1 X10. L3 F100."] {
        assert!(extents(&program(block)).findings().is_empty(), "{block}");
    }
    // `L` belongs to the cycle or the call of the block.
    let answer = extents(&program("G91 G81 X10. Z-6. R-4. F100. L3"));
    assert_eq!(answer.ranges()[0], "X 0 50 0");
    let answer = extents(&program("G91 G1 X10. F100. G65 P9000 L3"));
    assert!(!answer.findings().contains(&"3 repeat".to_string()));
    // Fanuc has no arc that `L` repeats: nothing changes there.
    let answer = Dialect::new(FANUC).run("extents", &[], &road, None);
    assert!(answer.findings().is_empty());
}

// ---------------------------------------------------------------------------
// Words that belong to their code
// ---------------------------------------------------------------------------

/// Haas VF operator's manual 96-0107, page 174: the I of `M101` and the I and J of `M102` are
/// times in seconds. Rotate and Mirror took them for a tool direction and refused the program.
/// The data says so with `position: "none"`; without it they are still refused.
#[test]
fn a_time_written_with_i_is_no_direction() {
    for (code, block, addresses) in [
        ("M101", "M101 I1.", &["I"][..]),
        ("M102", "M102 I1. J2.", &["I", "J"]),
    ] {
        let program = [
            "G90 G21 G17 G54 G94",
            "G0 X10. Y10. Z5.",
            block,
            "G1 X20. Y10. F100.",
        ];
        Dialect::new(HAAS).rotate(&program, 1).wrote(&[
            "G90 G21 G17 G54 G94",
            "G0 X-10. Y10. Z5.",
            block,
            "G1 X-10. Y20. F100.",
        ]);
        for address in addresses {
            Dialect::new(HAAS)
                .param(code, address, "position", Json::Null)
                .rotate(&program, 1)
                .refused(&["3 word-unknown"]);
        }
    }
}

/// Okuma OSP-P200M programming manual MG33-018-R1, page 53: `G62` stands in a block of its own
/// and names the axes it mirrors there. Check Program called these words foreign. A word that
/// is none of the code's is still reported.
#[test]
fn a_code_that_stands_alone_keeps_its_own_words() {
    let alone = |dialect: &Dialect, block: &str| {
        let program = ["G90 G21 G17", "G0 X10. Y10. Z5.", block, "M2"];
        dialect
            .checked(&program)
            .contains(&"3 aloneInBlock".to_string())
    };
    let okuma = Dialect::new(OKUMA_MILL);
    assert!(!alone(&okuma, "G62 X1 Y0 Z0"));
    assert!(alone(&okuma, "G62 X1 M8"));

    // Mazak G68.2, also without the mark that calls every word of the block data.
    let plane = "G68.2 X10. Y0. Z0. I0. J30. K0.";
    let mazak = Dialect::new(MAZAK).entry("G68.2", "wordsAreData", Json::Bool(false));
    assert!(!alone(&mazak, plane));
    assert!(alone(&mazak, &format!("{} M8", plane)));
}

/// `G8` and `G54.4` stand in a block of their own (B-64694EN p.598 and p.1626, B-64484EN p.380;
/// Mazak H740PB6043G p.512). Check Program said nothing about a move beside them, because the
/// data did not carry the mark. Their own `P` and `R` are no strangers.
#[test]
fn look_ahead_and_set_up_error_stand_in_a_block_of_their_own() {
    let alone = |dialect: &Dialect, block: &str| {
        let program = ["G90 G21 G17", "G0 X10. Y10. Z5.", block, "M2"];
        dialect
            .checked(&program)
            .contains(&"3 aloneInBlock".to_string())
    };
    for dialect in [FANUC, HAAS, "fanuc-lathe"] {
        let dialect = Dialect::new(dialect);
        for block in [
            "G8 P1",
            "N30 G08 P1 R5 (FINISH)",
            "G8 P0",
            "G54.4 P1",
            "G54.4 P0",
        ] {
            assert!(!alone(&dialect, block), "{}: {}", dialect.id, block);
        }
        for block in [
            "G8 P1 G1 X20. F100.",
            "G8 P1 X20.",
            "G54.4 P1 G0 X20.",
            "G54.4 P1 M8",
        ] {
            assert!(alone(&dialect, block), "{}: {}", dialect.id, block);
        }
    }
    let mazak = Dialect::new(MAZAK);
    assert!(!alone(&mazak, "G54.4 P1"));
    assert!(alone(&mazak, "G54.4 P1 G0 X20."));
}

/// Check Program on three codes of 5h-06: the stroke of `G81.1` has a feed of its own
/// (B-64694EN p.672), `G37` needs the number of the offset in an `H` before it, with `G43` or
/// without (B-64694EN-2 p.120-121), and `G27` checks another place while an offset is on
/// (B-64694EN p.145).
#[test]
fn chopping_measuring_and_the_reference_check_are_judged_by_their_manual() {
    let fanuc = Dialect::new(FANUC);
    let rows = |block: [&str; 2]| {
        let program = ["G90 G21 G17", "G0 X10. Y10. Z5.", block[0], block[1], "M2"];
        let checked = fanuc.checked(&program);
        let of_block = |row: &String| row.starts_with("3 ") || row.starts_with("4 ");
        checked.into_iter().filter(of_block).collect::<Vec<_>>()
    };
    assert_eq!(rows(["G81.1 Z10. Q-25. R5. F3000.", "G80"]), [""; 0]);
    assert_eq!(
        rows(["G81.1 Z10. Q-25. R5. F3000. M8", "G80"]),
        ["3 aloneInBlock"]
    );
    assert_eq!(rows(["H1", "G37 Z-50."]), [""; 0]);
    assert_eq!(rows(["G43 H1", "G37 Z-50."]), [""; 0]);
    assert_eq!(rows(["G49", "G27 X100. Y100."]), [""; 0]);
    // The length offset moves the tool axis only, the radius offset the plane only.
    assert_eq!(rows(["G43 H1", "G27 X100. Y100."]), [""; 0]);
    assert_eq!(rows(["G43 H1", "G27 Z100."]), ["4 stateConflicts"]);
    assert_eq!(rows(["G41 D1", "G27 Z100."]), [""; 0]);
    assert_eq!(rows(["G41 D1", "G27 X100."]), ["4 stateConflicts"]);
}

/// B-64694EN p.145: the control does not refuse `G27` under an offset, it checks another place.
#[test]
fn the_reference_check_under_an_offset_is_not_called_refused() {
    let fanuc = Dialect::new(FANUC);
    for (on, check) in [("G43 H1", "G27 Z100."), ("G41 D1", "G27 X100.")] {
        let program = ["G90 G21 G17", "G0 X10. Y10. Z5.", on, check, "M2"];
        let rows = fanuc.run("program_checks", &[], &program, None);
        let told: Vec<String> = rows
            .payload
            .get("rows")
            .items()
            .iter()
            .filter(|row| row.get("line").dump() == "4")
            .map(|row| row.get("message").as_str().unwrap_or("").to_string())
            .collect();
        let told = told.join("\n");
        assert!(
            told.contains("goes to another place"),
            "{}: {}",
            check,
            told
        );
        assert!(!told.contains("refuses"), "{}: {}", check, told);
    }
}

/// With `H` set as the step of `C` (machine setting "U, W, V and H move incrementally") it is a word
/// of the cylinder and no foreign one. Without the setting gEdit does not know what `H` is there.
#[test]
fn the_step_of_an_axis_is_no_stranger_beside_a_code_that_takes_the_axis() {
    let mut lathe = Dialect::new("fanuc-lathe");
    let steps = object(&[("U", "X"), ("W", "Z"), ("H", "C")].map(|(w, a)| (w, Json::from(a))));
    let addresses = object(&[("incremental", steps)]);
    lathe.profile = merged(&lathe.profile, &object(&[("addresses", addresses)]));
    let alone = |block: &str| {
        let program = ["G0 X54. Z5.", block, "M2"];
        lathe
            .checked(&program)
            .contains(&"2 aloneInBlock".to_string())
    };
    assert!(!alone("G7.1 C20."));
    assert!(!alone("G7.1 H20."));
    assert!(alone("G7.1 H20. M8"));
}

/// `G5` and `G5.1` stand in a block of their own too (B-64694EN p.597-598; B-64484EN p.121).
/// Every form the manuals print passes: the level `R`, the speed `F` for the acceleration
/// (B-63534EN-02 p.536-537), the axes of the smoothing modes with their rotary axes
/// (B-64604EN-2 p.33), a stored high-speed cycle (B-64484EN p.652), the remote buffer
/// (B-64484EN p.653, B-63534EN-02 p.497) and the 15i form (B-63324GE-03 p.710).
#[test]
fn contour_control_stands_in_a_block_of_its_own_in_every_form_it_has() {
    for id in [FANUC, HAAS, "fanuc-lathe"] {
        let dialect = Dialect::new(id);
        let rows = |block: &str| {
            let mut rows = dialect.checked(&[
                "G90 G21 G17 G94",
                "G0 X10. Z5.",
                "G1 X9. F100.",
                block,
                "M2",
            ]);
            rows.retain(|row| row.starts_with("4 "));
            rows
        };
        for block in [
            "G5 P10000",
            "G05 P10000 R5",
            "N30 G05 P10000 F5000 (FINISH)",
            "G5 P0",
            "G05 P10001 L2",
            "G05 P10999",
            "G05",
            "G05 P01",
            "G05 P00",
            "/G5.1 Q1",
            "G05.1 Q1 R1",
            "G5.1 Q1 F5000.",
            "G05.1 Q2 X0 Y0 Z0",
            "G5.1 Q3 X0 Y0 Z0 R5",
            "G5.1 Q3 X0 Y0 Z0 A0 C0",
            "G5.1 Q3 X0 Y0 Z0 B0 C0",
            "G5.1 Q0",
            "G5.1 P1 Q0",
        ] {
            assert_eq!(rows(block), [""; 0], "{}: {}", id, block);
        }
        for block in [
            "G5 P10000 X20.",
            "G5 P0 G0 Z50.",
            "G5 P10000 M8",
            "G5.1 Q1 G1 X20.",
            "G5.1 Q0 M9",
            "G43 H1 G5.1 Q1",
        ] {
            assert_eq!(rows(block), ["4 aloneInBlock"], "{}: {}", id, block);
        }
    }
}

/// 5h-20: an end of block written as `;` is no word. Check Program called `G8 P1;` a code with
/// something beside it. Words behind a `;` still count.
#[test]
fn a_written_end_of_block_is_no_word_beside_the_code() {
    for (id, blocks) in [
        (FANUC, &["G8 P1", "G5.1 Q1", "G54.4 P1"][..]),
        (HAAS, &["G8 P1", "G5.1 Q1"]),
        ("fanuc-lathe", &["G8 P1", "G5.1 Q1"]),
        (MAZAK, &["G54.4 P1"]),
        (OKUMA_MILL, &["G62 X1 Y0 Z0"]),
    ] {
        let dialect = Dialect::new(id);
        let alone = |block: &str| {
            dialect
                .checked(&["G90 G21 G17", "G0 X10. Z5.", block, "M2"])
                .contains(&"3 aloneInBlock".to_string())
        };
        for block in blocks {
            for end in [";", " ;", "; (FINISH)", " (FINISH);", ";;"] {
                let block = format!("{}{}", block, end);
                assert!(!alone(&block), "{}: {}", id, block);
            }
            for more in [" M8;", "; M8", "; G1 X20. F100.;"] {
                let block = format!("{}{}", block, more);
                assert!(alone(&block), "{}: {}", id, block);
            }
        }
    }
    // The end of a data entry (`G10 L50` ... `G11;`).
    for id in [FANUC, HAAS] {
        let program = ["G10 L50;", "N5140 R500;", "G11;", "M2;"];
        let rows = Dialect::new(id).checked(&program);
        assert!(
            !rows.iter().any(|row| row.ends_with(" aloneInBlock")),
            "{}: {:?}",
            id,
            rows
        );
    }
}

/// The feed beside `G5.1 Q1` and `G5 P10000` is the feed from there on as well (B-63534EN-02
/// p.536-537), so the commands go on reading it as one.
#[test]
fn the_speed_in_a_contour_control_block_stays_the_feed() {
    for block in ["G5.1 Q1 F5000.", "G5 P10000 F5000."] {
        let program = ["G90 G21 G17 G94", "G0 X10. Z5.", block, "G1 X20.", "M2"];
        let answer =
            Dialect::new(FANUC).run("scale_feed", &[("percent", Json::Int(50))], &program, None);
        let mut after = program.map(str::to_string);
        after[2] = block.replace("F5000.", "F2500.");
        answer.wrote(&after.iter().map(String::as_str).collect::<Vec<_>>());
    }
}

// ---------------------------------------------------------------------------
// A spline is no straight move
// ---------------------------------------------------------------------------

/// Mazak `G06.1` cuts a fine spline through the programmed points (H740PB6043G p. 73-83). Its
/// entry counted as a second straight feed code, so Expand wrote the cut of a drilling cycle as
/// `G6.1` where the program wrote no `G1`, and refused where it wrote neither. No Mazak cycle
/// says how it moves yet: the `G81` of the Fanuc parent stands in for one that does.
#[test]
fn a_cycle_is_never_written_out_with_a_spline() {
    let fanuc = Dialect::new(FANUC);
    let drill = fanuc
        .codes
        .iter()
        .find(|entry| entry.get("code").as_str() == Some("G81"))
        .expect("G81");
    let mut mazak = Dialect::new(MAZAK);
    for entry in mazak.codes.iter_mut() {
        if entry.get("code").as_str() == Some("G81") {
            *entry = drill.clone();
        }
    }
    let cycle = ["G98 G81 X5. Y5. Z-10. R2. F100.", "G80"];
    for before in [
        &["G90 G21 G17 G54", "G0 X0. Y0. Z50."][..],
        &[
            "G90 G21 G17 G54",
            "G0 X0. Y0. Z50.",
            "G6.1 X1. Y1. F200.",
            "X2. Y3.",
            "G0 X0. Y0. Z50.",
        ],
    ] {
        let program = [before, &cycle].concat();
        let expanded = mazak.expand(&program);
        let lines = ["G98 X5. Y5.", "Z2.", "G1 Z-10. F100.", "G0 Z50.", "G80"];
        expanded.wrote(&[before, &lines].concat());
    }
}

// ---------------------------------------------------------------------------
// 5c-02: a cycle block with `K0` and no position
// ---------------------------------------------------------------------------

/// Milling: `K0` stores the values and drills nothing (0i-D machining center B-64304EN-2, p. 42;
/// 0i-F Plus B-64694EN-2, p. 40), and the parameter K0D stands for turning only (0i-D parameters
/// B-64310EN-01, p. 218). No report counts a hole at the present position.
#[test]
fn a_stored_cycle_on_a_mill_drills_no_hole_where_the_tool_stands() {
    let program = [
        "G90 G17 G21 G54 G98",
        "G0 X10. Y5. Z50.",
        "G81 Z-15. R1. F100. K0",
        "G80",
    ];
    let mill = Dialect::new(FANUC);
    let extents = mill.run("extents", &[], &program, None);
    assert_eq!(extents.ranges(), ["X 10 10 0", "Y 5 5 0", "Z 50 50 0"]);
    assert!(extents.findings().is_empty());
    let estimate = time(&mill, &program);
    assert!(estimate
        .payload
        .get("message")
        .as_str()
        .unwrap_or("")
        .contains("feed 0:00.0"));
    assert_eq!(estimate.findings(), ["2 position-unknown"]);
    assert!(not_drawn(&mill, &program).is_empty());
    // The next position drills with the values stored.
    let next = [&program[..3], &["X20."], &program[3..]].concat();
    let extents = mill.run("extents", &[], &next, None);
    assert_eq!(extents.ranges(), ["X 10 20 0", "Y 5 5 0", "Z -15 50 0"]);
}

/// The lines the Backplot lists as a cycle it does not draw.
fn not_drawn(dialect: &Dialect, program: &[&str]) -> Vec<i64> {
    listed(dialect, program, "cycle")
}

/// The lines the Backplot lists as not drawn for `reason`.
fn listed(dialect: &Dialect, program: &[&str], reason: &str) -> Vec<i64> {
    let lines: Vec<String> = program.iter().map(|line| line.to_string()).collect();
    let context = dialect.context(&[], program, None);
    let plot = backplot::compute(&context, &lines).expect("a backplot");
    let plot = Json::parse(&plot).expect("a JSON answer");
    let rows = plot.get("notDrawn").items().iter();
    rows.filter(|row| row.get("reason").as_str() == Some(reason))
        .filter_map(|row| row.get("line").as_int())
        .collect()
}

/// Turning: a parameter decides whether such a block drills one hole, and its sense is the
/// opposite on older controls (0i-D parameters B-64310EN-01, p. 218, 219; 16/18-B B-63530EN-03,
/// p. 350, 351). The reports list the block as not worked out, and Statistics and Time says why.
#[test]
fn a_stored_cycle_on_a_fanuc_lathe_is_never_said_to_drill_nothing() {
    let lathe = Dialect::new("fanuc-lathe");
    let program = ["G0 X0. Z5.", "G83 Z-15. R-3. F0.1 K0", "G80"];
    let extents = lathe.run("extents", &[], &program, None);
    assert_eq!(extents.findings(), ["2 cycle"]);
    assert_eq!(extents.ranges(), ["X 0 0 0", "Z 5 5 1"]);
    assert_eq!(not_drawn(&lathe, &program), [2]);
    let estimate = time(&lathe, &program);
    let said = estimate.said(2);
    assert!(
        said.contains("with K0 a parameter of the control (K0D"),
        "{said}"
    );
    // Without the count the block drills: no parameter to look up.
    for count in ["", " K1", " K3"] {
        let block = format!("G83 Z-15. R-3. F0.1{count}");
        let said = time(&lathe, &["G0 X0. Z5.", &block, "G80"]).said(2);
        assert!(said.contains("G83"), "{said}");
        assert!(!said.contains("parameter of the control"), "{said}");
    }
}

// ---------------------------------------------------------------------------
// The codes the mill data got with roadmap item 5h-06
// ---------------------------------------------------------------------------

/// The reasons a command gives on `line`, in their order.
fn reasons(answer: &Answer, line: i64) -> Vec<String> {
    let prefix = format!("{} ", line);
    answer
        .findings()
        .iter()
        .filter_map(|finding| finding.strip_prefix(prefix.as_str()).map(str::to_string))
        .collect()
}

/// A block of each code that was unknown before, the reason the transforms refuse it for, and
/// whether it closes something and is harmless by itself.
const NEW_CODES: [(&str, &str); 26] = [
    // Moves whose words are not the place the tool ends at, or a move that may stop short:
    // B-64694EN p. 71-73, 141-145; B-64694EN-2 p. 120-127.
    ("G27 X30. Y0.", "cycle-position"),
    ("G37 Z-50.", "cycle-position"),
    ("G45 X30. D1", "cycle-position"),
    // The last D counts when the block has none.
    ("G45 X30.", "cycle-position"),
    ("G46 X30. D1", "cycle-position"),
    ("G47 X30. D1", "cycle-position"),
    ("G48 X30. D1", "cycle-position"),
    ("G60 X30. Y0.", "cycle-position"),
    ("G81.1 Z10. Q-5. R2. F500.", "cycle-position"),
    // Curves and grinding cycles: B-64484EN p. 115-118, 157-162; B-64484EN-2 p. 32-36;
    // B-64694EN-2 p. 100-111.
    ("G2.1 X30. Y10. Z-3. I10. J0. F100.", "frame"),
    ("G3.1 X30. Y10. Z-3. I10. J0. F100.", "frame"),
    ("G2.2 X30. Y30. I5. J5. R3. F100.", "frame"),
    ("G3.2 X30. Y30. I5. J5. R3. F100.", "frame"),
    ("G2.3 X30. Z-5. I10. J20. R5. F100. Q50.", "frame"),
    ("G3.3 X30. Z-5. I10. J20. R5. F100. Q50.", "frame"),
    ("G2.4 X30. Y5. Z1. F100.", "frame"),
    ("G3.4 X30. Y5. Z1. F100.", "frame"),
    ("G75 I0.1 K1. X20. R50. F100.", "frame"),
    ("G77 I0.1 K1. X20. R50. F100.", "frame"),
    ("G78 I0.1 K1. X20. F100.", "frame"),
    ("G79 I0.1 K1. X20. R50. F100.", "frame"),
    // Calls: B-64694EN p. 281-285.
    ("G72.1 P1000 L3 X0. Y0. R30.", "call"),
    ("G72.2 P1000 L3 I30. J0.", "call"),
    // Switches without a move of their own: B-64694EN p. 381-385, 637-641; B-64694EN-2
    // p. 97-100. The finding of Extents and arithmetic stands on the move under them.
    ("G41.1", "frame"),
    ("G81.4 T20 L1", "frame"),
    ("G161 R5.", "frame"),
];

/// 5h-06: a code the data explains now is refused or reported at least where it was as an
/// unknown code, by every command that reads positions.
#[test]
fn a_new_code_of_the_mill_is_never_quieter_than_an_unknown_one() {
    let arithmetic = |operation: &'static str, operand: i64| {
        vec![
            ("operation", Json::from(operation)),
            ("operand", Json::Int(operand)),
            ("addresses", texts(&["X", "Y", "Z", "I", "J", "K", "R"])),
        ]
    };
    let known = Dialect::new(FANUC);
    for (block, reason) in NEW_CODES {
        let program = ["G90 G21 G17", "G0 X10. Y10. Z5.", block, "G4 P100", "M30"];
        let code = block.split(' ').next().expect("a code");
        let mut unknown = Dialect::new(FANUC);
        let before = unknown.codes.len();
        unknown
            .codes
            .retain(|entry| entry.get("code").as_str() != Some(code));
        assert_eq!(unknown.codes.len(), before - 1, "{}", code);

        for (command, params) in [
            (
                "translate",
                vec![("dx", Json::Int(5)), ("dy", Json::Int(3))],
            ),
            ("rotate", vec![("angle", Json::Int(90))]),
            ("mirror", vec![("about", Json::from("y-axis"))]),
        ] {
            let answer = known.run(command, &params, &program, None);
            assert_eq!(answer.text(), answer.before, "{} {}", command, block);
            assert_eq!(reasons(&answer, 3), [reason], "{} {}", command, block);
            let old = unknown.run(command, &params, &program, None);
            assert_eq!(reasons(&old, 3), ["unknown-code"], "{} {}", command, block);
        }
        for (command, params) in [
            ("address_arithmetic", arithmetic("add", 5)),
            ("address_arithmetic", arithmetic("multiply", 2)),
            ("extents", vec![]),
        ] {
            let answer = known.run(command, &params, &program, None);
            if command != "extents" {
                assert_eq!(
                    answer.text().lines().nth(2),
                    Some(block),
                    "{} is left as written",
                    block
                );
            }
            let old = unknown.run(command, &params, &program, None);
            if !reasons(&old, 3).is_empty() {
                assert!(
                    !reasons(&answer, 3).is_empty(),
                    "{} {} was reported and is not any more",
                    command,
                    block
                );
            }
        }
    }
}

/// A block that moves to a place its words do not give is no block without a move: Time and
/// Statistics list it, Extents counts its positions as not resolved and says that the end is not
/// known, and the next move starts from nowhere.
#[test]
fn a_block_that_ends_elsewhere_is_listed_by_time_and_extents() {
    let mill = NEW_CODES
        .iter()
        .filter(|(_, reason)| *reason == "cycle-position")
        .map(|(block, _)| (FANUC, *block));
    let lathe = ["G36 X30.", "G37 Z-50.", "G37.1 X30.", "G37.2 Z-50."];
    for (dialect, block) in mill.chain(lathe.map(|block| ("fanuc-lathe", block))) {
        let program = [
            // Under system A `G90` is a turning cycle, and X, Z are always absolute.
            if dialect == FANUC {
                "G90 G0 X10. Z5."
            } else {
                "G0 X10. Z5."
            },
            "G1 X20. Z8. F100.",
            block,
            "G1 X40. Z9.",
            "M30",
        ];
        let machine = Dialect::new(dialect);
        let time = machine.run("time_estimate", &[], &program, None);
        assert_eq!(
            reasons(&time, 3),
            ["position-unknown"],
            "{} {}",
            dialect,
            block
        );
        assert!(
            time.said(3).contains("may end somewhere else"),
            "{}",
            time.said(3)
        );
        assert_eq!(
            reasons(&time, 4),
            ["position-unknown"],
            "{} {}",
            dialect,
            block
        );

        let extents = machine.run("extents", &[], &program, None);
        assert_eq!(
            reasons(&extents, 3),
            ["cycle-position"],
            "{} {}",
            dialect,
            block
        );
        assert!(
            extents.said(3).contains("not known and not resolved"),
            "{}",
            extents.said(3)
        );
        let axis = if block.contains('Z') { "Z " } else { "X " };
        let counted = extents
            .ranges()
            .into_iter()
            .find(|range| range.starts_with(axis))
            .is_some_and(|range| range.ends_with(" 1"));
        assert!(counted, "{} {}: {:?}", dialect, block, extents.ranges());
    }
}

/// Under `G41.1`, the gear box and the infeed the moves that follow are not those of the
/// program; the code that ends the state ends the refusal.
#[test]
fn a_state_of_the_new_codes_holds_until_its_end() {
    let fanuc = Dialect::new(FANUC);
    for (on, off) in [
        ("G41.1", "G40.1"),
        ("G42.1", "G40.1"),
        ("G81.4 T20 L1", "G80.4"),
        ("G81.5 T1 C0 L1", "G80.5 C0"),
        ("G161 R5.", "G160"),
        ("G2.2 X1. Y2. I3. J4. R1. F100.", "G0"),
        ("G75 I0.1 K1. X20. F100.", "G1"),
    ] {
        let program = [
            "G90 G21 G17",
            "G0 X10. Y10. Z5.",
            on,
            "X30.",
            off,
            "G1 X40. F100.",
        ];
        let extents = fanuc.run("extents", &[], &program, None);
        assert!(
            extents.findings().iter().any(|f| f.ends_with(" frame")),
            "{}",
            on
        );
        assert!(reasons(&extents, 6).is_empty(), "{}", off);
        let shift = [("dx", Json::Int(5))];
        let moved = fanuc.run("translate", &shift, &program, None);
        assert_eq!(moved.text(), moved.before, "{}", on);
        assert!(reasons(&moved, 4).contains(&"frame".to_string()), "{}", on);
        assert!(reasons(&moved, 6).is_empty(), "{}", off);
    }
}

/// A move of one block between the holes of a drilling cycle: the holes behind it are not
/// written out from a place nobody knows.
#[test]
fn a_new_code_inside_a_drilling_cycle_stops_the_expansion() {
    let fanuc = Dialect::new(FANUC);
    for block in ["G27 X30. Y0.", "G45 X30. Y0. D1", "G60 X30. Y0."] {
        let program = [
            "G90 G21 G17",
            "G0 X10. Y10. Z5.",
            "G98 G81 X0. Y0. Z-5. R2. F100.",
            block,
            "X50. Y20.",
            "G80",
        ];
        let answer = fanuc.expand(&program);
        assert_eq!(answer.text(), answer.before, "{}", block);
        assert_eq!(reasons(&answer, 4), ["call-form"], "{}", block);
    }
}

/// The peck `Q` and the way back `,D` of a tap (B-64694EN-2 p.81-88) are lengths along the tool
/// axis: the hole is turned and they stay. Before, `G74` with `Q` was refused.
#[test]
fn the_peck_of_a_tap_is_kept_when_its_hole_is_turned() {
    let fanuc = Dialect::new(FANUC);
    let quarter = [("angle", Json::Int(90))];
    for cycle in ["G74", "G84"] {
        let tap = format!("G98 {} X10. Y0. Z-9. R2. Q3. ,D0.5 F100.", cycle);
        let turned = format!("G98 {} X0. Y10. Z-9. R2. Q3. ,D0.5 F100.", cycle);
        let program = ["G90 G21 G17", "G0 X10. Y0. Z5.", tap.as_str(), "G80"];
        fanuc.run("rotate", &quarter, &program, None).wrote(&[
            "G90 G21 G17",
            "G0 X0. Y10. Z5.",
            turned.as_str(),
            "G80",
        ]);
    }
}

/// `block` between two moves of the lathe `dialect`: what Translate, Mirror for the counter
/// spindle, Address Arithmetic and Extents say to it, as `line reason`.
fn lathe_reasons(dialect: &'static str, block: &str) -> [Vec<String>; 4] {
    let lathe = Dialect::new(dialect);
    let program = ["G0 X40. Z5.", block, "G0 X60. Z8."];
    let shift = [
        ("dx", Json::Int(0)),
        ("dy", Json::Int(0)),
        ("dz", Json::Int(1)),
    ];
    let add = [
        ("operation", Json::from("add")),
        ("operand", Json::Int(1)),
        ("addresses", texts(&["X", "Z", "C", "R", "Q", "F"])),
    ];
    let of = |command: &str, params: &[(&str, Json)]| {
        lathe.run(command, params, &program, None).findings()
    };
    [
        of("translate", &shift),
        of("mirror", &[("about", Json::from("z"))]),
        of("address_arithmetic", &add),
        of("extents", &[]),
    ]
}

/// The codes the lathe learned with roadmap 5h-06 (0i-F Plus lathe B-64694EN-1 p.233-237,
/// p.31-36, p.93-104): before, each of these blocks was refused or reported as an unknown code
/// or word, and an entry may not make a command quieter.
#[test]
fn a_new_code_of_the_lathe_never_passes_without_a_word() {
    for block in ["G36 X30.", "G37 Z-5.", "G37.1 X30.", "G37.2 Z-5."] {
        let shift = vec!["2 coordinate-shift".to_string()];
        let data = vec!["2 data".to_string()];
        let elsewhere = vec!["2 cycle-position".to_string()];
        assert_eq!(
            lathe_reasons("fanuc-lathe", block),
            [shift.clone(), shift, data, elsewhere],
            "{block}"
        );
    }
    // Left out, or codes of the mill the lathe does not have: still unknown to every command.
    for block in [
        "G35 X30. Z-5. R5. F1.",
        "G2.1 X30. Z-5. R5.",
        "G27 X200.",
        "G45 X30.",
        "G60 X30.",
        "G81.1 X30. Q2. R1. F100.",
    ] {
        let unknown = vec!["2 unknown-code".to_string()];
        assert_eq!(
            lathe_reasons("fanuc-lathe", block),
            [unknown.clone(), unknown.clone(), unknown.clone(), unknown],
            "{block}"
        );
    }
    for block in ["G96.1 P1 R90.", "G96.2 P1 R90."] {
        let [translate, mirror, ..] = lathe_reasons("fanuc-lathe", block);
        assert_eq!(
            [translate, mirror],
            [["2 unknown-code"], ["2 unknown-code"]]
        );
    }
    // Series T of Mazak has none of them.
    for block in [
        "G36 X30.",
        "G37 Z-5.",
        "G37.1 X30.",
        "G45 X30.",
        "G2.2 X30.",
    ] {
        let [translate, mirror, ..] = lathe_reasons("mazak-t", block);
        assert_eq!(
            [translate, mirror],
            [["2 unknown-code"], ["2 unknown-code"]],
            "{block}"
        );
    }
}

/// The hole angle `C`, the clamp code `M`, the way back `,D`, the peck `Q` and the start angle of
/// a thread have a reading now: positions are calculated, the other words stay and are listed.
#[test]
fn the_other_words_of_a_lathe_cycle_are_no_sizes() {
    let lathe = Dialect::new("fanuc-lathe");
    let add = [
        ("operation", Json::from("add")),
        ("operand", Json::Int(1)),
        ("addresses", texts(&["X", "Z", "C", "R", "Q", "F"])),
    ];
    let of = |block: &str| {
        let program = ["G0 X40. Z5.", block];
        let answer = lathe.run("address_arithmetic", &add, &program, None);
        let block = answer.text().split('\n').nth(1).unwrap_or("").to_string();
        (block, answer.findings())
    };
    let (block, kept) = of("G88 X30. R-5. F1.5 C90. M31");
    assert_eq!(block, "G88 X31. R-5. F1.5 C91. M31");
    assert_eq!(kept, ["2 data", "2 data"]);
    let (block, kept) = of("G83 Z-20. R-4. Q5000 F0.1 C90. M31 ,D1.");
    assert_eq!(block, "G83 Z-19. R-4. Q5000 F0.1 C91. M31 ,D1.");
    assert_eq!(kept, ["2 data", "2 data", "2 data"]);
    let (block, kept) = of("G32 Z-20. F1.5 Q180000");
    // The lead of the thread stays as well (5b-03).
    assert_eq!(block, "G32 Z-19. F1.5 Q180000");
    assert_eq!(kept, ["2 thread-lead", "2 count"]);
}

/// `G7.1 C0` ends the cylinder (B-64694EN p.89-93): behind it the commands work again, as they
/// do on series T of Mazak. Before, everything behind the first `G7.1` was refused.
#[test]
fn the_cylinder_of_a_fanuc_lathe_ends_with_c0() {
    let lathe = Dialect::new("fanuc-lathe");
    let program = [
        "G0 X54. Z-20.",
        "G7.1 C25.",
        "G1 Z-30. C40. F200.",
        "G7.1 C0",
        "G0 X60.",
    ];
    let shift = [
        ("dx", Json::Int(0)),
        ("dy", Json::Int(0)),
        ("dz", Json::Int(1)),
    ];
    let all = lathe.run("translate", &shift, &program, None);
    all.refused(&["2 frame", "3 frame"]);
    // Without the mark the frame stays to the end.
    let open = Dialect::new("fanuc-lathe").entry("G7.1", "frameZeroWords", Json::Null);
    let all = open.run("translate", &shift, &program, None);
    all.refused(&["2 frame", "3 frame", "4 frame", "5 frame"]);
}

/// `G7.1` stands in a block of its own (B-64694EN p.94; Mazak H740PB6043G p.92-93, H740PB0031E
/// p.96), so a block that leaves the word of the rotary axis out opens the cylinder too. Until its
/// end no command reads a position of it as one of the program.
#[test]
fn a_cylinder_opens_without_the_word_of_its_axis() {
    let shift = [
        ("dx", Json::Int(0)),
        ("dy", Json::Int(0)),
        ("dz", Json::Int(1)),
    ];
    let add = [
        ("operation", Json::from("add")),
        ("operand", Json::Int(1)),
        ("addresses", texts(&["X", "Z", "C", "A"])),
    ];
    for (dialect, end) in [
        (FANUC, "G7.1 A0"),
        (MAZAK, "G7.1 C0"),
        ("fanuc-lathe", "G7.1 C0"),
        ("mazak-t", "G7.1 C0"),
    ] {
        let machine = Dialect::new(dialect);
        for start in ["G7.1", "G7.1 H20."] {
            // Under system A `G90` is a turning cycle, and X, Z are always absolute.
            let first = match dialect {
                FANUC | MAZAK => "G90 G0 X54. Z-20.",
                _ => "G0 X54. Z-20.",
            };
            let program = [first, start, "G1 Z-30. F200.", end, "G0 Z60."];
            // Translate changes nothing at all as long as one block is refused. The last block is
            // not among them, so the cylinder has ended there.
            let moved = machine.run("translate", &shift, &program, None);
            moved.refused(&["2 frame", "3 frame"]);
            let added = machine.run("address_arithmetic", &add, &program, None);
            let lines: Vec<&str> = added.text().split('\n').collect();
            let named = format!("{dialect} {start}: {}", added.payload.dump());
            assert_eq!(lines[1..4], program[1..4], "{named}");
            assert_eq!(lines[4], "G0 Z61.", "{named}");
            assert!(added.findings().contains(&"3 frame".to_string()), "{named}");
            let extents = machine.run("extents", &[], &program, None);
            assert!(
                extents.ranges().contains(&"Z -20 60 1".to_string()),
                "{dialect} {start}: {:?}",
                extents.ranges()
            );
            let time = machine.run("time_estimate", &[], &program, None);
            assert!(
                time.findings().contains(&"3 position-unknown".to_string()),
                "{dialect} {start}: {:?}",
                time.findings()
            );
        }
    }
}

// ---------------------------------------------------------------------------
// The Mazak codes of roadmap item 5h-06
// ---------------------------------------------------------------------------

/// `commands` with their form, for the codes that hold a path back.
fn path_commands() -> [(&'static str, Vec<(&'static str, Json)>); 3] {
    [
        (
            "translate",
            vec![("dx", Json::Int(5)), ("dy", Json::Int(3))],
        ),
        ("rotate", vec![("angle", Json::Int(90))]),
        ("mirror", vec![("about", Json::from("y-axis"))]),
    ]
}

/// 5h-06: the involutes `G2.2` and `G3.2` (SmoothG, H749PB0026E p.121-125) are modal. They and
/// the blocks behind them are refused, on the whole program and on a selection behind the code;
/// `G1` ends it.
#[test]
fn an_involute_of_a_mazak_is_never_moved() {
    let mazak = Dialect::new(MAZAK);
    for code in ["G2.2", "G3.2"] {
        let block = format!("{} X40. Y10. I-20. J0. R10. F150", code);
        let program = [
            "G21 G90 G17",
            "G0 X20. Y0. Z5.",
            &block,
            "X50. Y30.",
            "G1 X60. Y20.",
        ];
        for (command, params) in path_commands() {
            let answer = mazak.run(command, &params, &program, None);
            answer.refused(&["3 frame", "4 frame"]);
            let behind = mazak.run(command, &params, &program, Some((4, 5)));
            assert_eq!(behind.text(), behind.before, "{} {}", command, code);
            assert_eq!(reasons(&behind, 4), ["frame"], "{} {}", command, code);
        }
        let extents = mazak.run("extents", &[], &program, None);
        assert_eq!(reasons(&extents, 3), ["frame"], "{}", code);
        assert!(reasons(&extents, 5).is_empty(), "{}", code);
    }
}

/// `G10.1` (command address off) is a line in a list, `G10.9` changes between diameter and radius
/// input (SmoothG, H749PB0026E p.41, 52-53). Neither has an entry: no mark says that a code changes
/// what the words behind it are worth, and an entry without one would be moved past in silence.
#[test]
fn a_mazak_code_that_changes_the_reading_stays_unknown() {
    let mazak = Dialect::new(MAZAK);
    for block in ["G10.1", "G10.9 X1"] {
        let program = ["G21 G90 G17", "G0 X20. Y0. Z5.", block, "G1 X60. Y20. F100"];
        for (command, params) in path_commands() {
            let answer = mazak.run(command, &params, &program, None);
            assert_eq!(answer.text(), answer.before, "{} {}", command, block);
            assert_eq!(reasons(&answer, 3).len(), 1, "{} {}", command, block);
        }
    }
}

// ---------------------------------------------------------------------------
// The Sinumerik cycles that got their words with roadmap item 5h-06
// ---------------------------------------------------------------------------

/// The commands of the probes: a name and its parameters.
fn probes() -> Vec<(&'static str, Vec<(&'static str, Json)>)> {
    let arithmetic = |operation: &'static str| {
        vec![
            ("operation", Json::from(operation)),
            ("operand", Json::Int(2)),
            ("addresses", texts(&["X", "Y", "Z"])),
        ]
    };
    vec![
        (
            "translate",
            vec![("dx", Json::Int(5)), ("dz", Json::Int(7))],
        ),
        ("rotate", vec![("angle", Json::Int(90))]),
        ("mirror", vec![("about", Json::from("y-axis"))]),
        ("mirror", vec![("about", Json::from("z"))]),
        ("address_arithmetic", arithmetic("add")),
        ("address_arithmetic", arithmetic("multiply")),
        ("scale_feed", vec![("percent", Json::Int(50))]),
        ("scale_speed", vec![("percent", Json::Int(50))]),
        ("extents", vec![]),
        ("time_estimate", vec![]),
        ("program_checks", vec![]),
    ]
}

/// The lines `answer` says something to.
fn spoken(answer: &Answer) -> std::collections::BTreeSet<String> {
    let line = |finding: &String| finding.split(' ').next().unwrap_or("").to_string();
    answer.findings().iter().map(line).collect()
}

/// Every line `old` has a finding on has one in `new` too, with every command.
fn never_quieter(new: &Dialect, old: &Dialect, program: &[&str], from: Option<usize>) {
    for (command, params) in probes() {
        let part = from.map(|from| (from, program.len()));
        let was = old.run(command, &params, program, part);
        let is = new.run(command, &params, program, part);
        let gone: Vec<String> = spoken(&was).difference(&spoken(&is)).cloned().collect();
        assert!(
            gone.is_empty(),
            "{} {} {:?}: quiet on {:?}",
            command,
            program[0],
            from,
            gone
        );
    }
}

/// `CYCLE62`, `CYCLE940` and `CYCLE98` had no words before (840D sl, NC programming SW 4.94,
/// p. 1050, 1084-1088, 1123-1126).
#[test]
fn a_sinumerik_cycle_with_words_is_never_quieter_than_without() {
    for (code, call) in [
        ("CYCLE62", "CYCLE62(\"K1\",0)"),
        ("CYCLE62", "CYCLE62(,2,\"A\",\"B\")"),
        (
            "CYCLE940",
            "CYCLE940(40,-20,\"E\",0,1,0.1,,0.2,0.1,,,,1,,,,,1,\"\",\"\",0,111)",
        ),
        (
            "CYCLE98",
            "CYCLE98(0,40,-20,40,-40,50,-60,50,3,3,1.2,0.1,29,0,6,1,2,2,2,300101,1,0,0.5,0,0,1,\"\",\"\",\"\",0,0)",
        ),
    ] {
        let program = [
            "G18 G90 G95 DIAMON",
            "T1 D1",
            "G96 S200 LIMS=2000 M3",
            "G0 X50 Z5",
            call,
            "G91 X10",
            "G90 G1 X20 F0.2",
            "Z-5",
            "G0 Z100",
            "M30",
        ];
        let new = Dialect::new("sinumerik");
        let old = Dialect::new("sinumerik").entry(code, "params", Json::Null);
        never_quieter(&new, &old, &program, None);
        never_quieter(&new, &old, &program, Some(6));
        for (command, params) in probes() {
            if ["translate", "mirror", "address_arithmetic"].contains(&command) {
                let answer = new.run(command, &params, &program, None);
                assert!(spoken(&answer).contains("5"), "{} {}", command, code);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 5c-30: spirals and cones on `G2` and `G3`
// ---------------------------------------------------------------------------

/// `L` (turns) and `Q` (change of the radius with every turn) make a spiral of an arc, and the
/// third centre letter is the height of one turn of a cone (Fanuc 30i-B B-64484EN, p. 85, 86 and
/// 89, common to turning and milling; 16i/18i-M B-63534EN, p. 80, 81). No command follows them,
/// so the arc is not the one between its end points any more.
#[test]
fn a_spiral_or_a_cone_is_no_plain_arc() {
    let fanuc = Dialect::new(FANUC);
    let program = |arc: &'static str| ["G90 G21 G17 G54", "G0 X0. Y0. Z0.", arc, "G1 X50."];
    for arc in [
        "G2 X20. Y0. Z-6. I5. J0. K2. F100.",
        "G3 X20. Y0. Z-6. I10. K#1 F100.",
        "G2 X20. Y0. I5. J0. L3 F100.",
        "G3 X20. Y0. I5. J0. Q2. F100.",
        "G18 G2 X20. Z0. Y6. I5. K0. J2. F100.",
        "G19 G2 Y20. Z0. X6. J5. K0. I2. F100.",
    ] {
        let extents = fanuc.run("extents", &[], &program(arc), None);
        assert_eq!(extents.findings(), ["3 arc"], "{arc}");
        let estimate = time(&fanuc, &program(arc));
        let open = "3 position-unknown".to_string();
        assert!(estimate.findings().contains(&open), "{arc}");
        assert_eq!(listed(&fanuc, &program(arc), "arc"), [3], "{arc}");
    }
    // No height, or a centre letter of the plane itself: the arc between the end points.
    for arc in [
        "G2 X20. Y0. Z-6. I10. J0. F100.",
        "G2 X20. Y0. Z-6. I10. J0. K0. F100.",
        "G18 G2 X20. Z0. I10. K1. F100.",
    ] {
        let extents = fanuc.run("extents", &[], &program(arc), None);
        assert!(extents.findings().is_empty(), "{arc}");
        assert!(listed(&fanuc, &program(arc), "arc").is_empty(), "{arc}");
    }
    // The children say what `L` and `P` are on their controls: a run of the arc on a Haas, the
    // turns of a helix on a Mazak. Their arcs are counted as before.
    let arc = "G2 X20. Y0. Z-6. I10. J0. F100.";
    for (child, arc) in [
        (HAAS, "G2 X0. Y0. I10. J0. L3 F100."),
        (MAZAK, "G2 X0. Y0. Z-6. I10. J0. P3 F100."),
        (HAAS, arc),
        (MAZAK, arc),
    ] {
        let child = Dialect::new(child);
        let extents = child.run("extents", &[], &program(arc), None);
        assert!(extents.findings().is_empty(), "{arc}");
    }
}

/// What the commands that change the path make of the words (B-64484EN, p. 85 and 86; B-63534EN,
/// p. 80 and 81). A turn and a mirror in the plane keep the number of turns, the change of the
/// radius and the height of one turn. `L5` is four turns and a part of the fifth, and where `L` and
/// `Q` contradict each other `Q` counts, so neither is worked out again. A multiply would have to
/// scale `Q` too: it left the old one in a block it had scaled, without a word.
#[test]
fn a_spiral_keeps_its_words_when_the_plane_is_turned() {
    let fanuc = Dialect::new(FANUC);
    let zero = |angle: i64| {
        [
            ("cx", Json::Int(0)),
            ("cy", Json::Int(0)),
            ("px", Json::Int(0)),
            ("py", Json::Int(0)),
            ("about", Json::from("y-axis")),
            ("angle", Json::Int(angle)),
            ("decimals", Json::from("keep")),
        ]
    };
    for words in ["K-3. Q5.", "K-3. L5", "K-3. L2 Q5.", "K-3."] {
        let cone = format!("G2 X40. Y10. Z-9. I10. J0. {words} F100.");
        let program = ["G90 G21 G17 G54", "G0 X20. Y10. Z0.", cone.as_str()];
        let turned = fanuc.run("rotate", &zero(90), &program, None);
        let expected = format!("G2 X-10. Y40. Z-9. I0. J10. {words} F100.");
        assert_eq!(turned.text().lines().nth(2), Some(expected.as_str()));
        let mirrored = fanuc.run("mirror", &zero(0), &program, None);
        let expected = format!("G3 X-40. Y10. Z-9. I-10. J0. {words} F100.");
        assert_eq!(mirrored.text().lines().nth(2), Some(expected.as_str()));

        let double = [
            ("operation", Json::from("multiply")),
            ("operand", Json::Int(2)),
            ("addresses", Json::parse(r#"["X", "Y", "I", "J"]"#).unwrap()),
        ];
        let scaled = fanuc.run("address_arithmetic", &double, &program, None);
        let left = scaled.findings().contains(&"3 not-scaled".to_string());
        assert_eq!(
            left,
            words.contains('Q'),
            "{words}: {:?}",
            scaled.findings()
        );
        let expected = format!("G2 X80. Y20. Z-9. I20. J0. {words} F100.");
        let expected = if left { &cone } else { &expected };
        assert_eq!(scaled.text().lines().nth(2), Some(expected.as_str()));
    }
}

// ---------------------------------------------------------------------------
// 5d-28: Mazak, G code series M
// ---------------------------------------------------------------------------

/// Under feed per turn `G4` counts turns of the spindle, unless parameter F92 bit 2 is 1 (Matrix
/// EIA/ISO programming, H740PB0031E, p. 129-131). Without the mark the time was two seconds.
#[test]
fn a_mazak_dwell_under_g95_counts_turns() {
    let mazak = Dialect::new(MAZAK);
    for (dwell, mode) in [("G4 X2.", "G95"), ("G4 P2000", "G95")] {
        let program = ["G90 G21 G17 G54", "G97 S1000 M3", mode, dwell];
        let answer = time(&mazak, &program);
        assert!(answer.findings().contains(&"4 dwell-unknown".to_string()));
        assert!(
            answer.said(4).contains("spindle turns under G95"),
            "{}",
            answer.said(4)
        );
        let minute = ["G90 G21 G17 G54", "G97 S1000 M3", "G94", dwell];
        let answer = time(&mazak, &minute);
        assert!(!answer.findings().contains(&"4 dwell-unknown".to_string()));
        // The unmarked entry read both as seconds.
        let without = Dialect::new(MAZAK).entry("G4", "dwell", Json::Null);
        let answer = time(&without, &program);
        assert!(!answer.findings().contains(&"4 dwell-unknown".to_string()));
    }
}

/// The turning cycles of series M have the number of series T plus 200 (H740PB0031E, p. 34-37).
/// The code file names them and takes no position out of them: the commands that move the path
/// refuse, and the reports list the block.
#[test]
fn the_turning_cycles_of_mazak_series_m_are_listed_and_never_changed() {
    let mazak = Dialect::new(MAZAK);
    let shift = [
        ("dx", Json::Int(0)),
        ("dy", Json::Int(0)),
        ("dz", Json::Int(10)),
        ("decimals", Json::from("keep")),
    ];
    for (cycle, seen) in [
        ("G271 P10 Q20 U0.5 W0.1 F0.25", "multi-pass"),
        ("G276 X30. Z-20. P1000 Q200 F1.5", "multi-pass"),
        (
            "G283 X50. C30. Z-20. R5. Q5000 P.2 F200 K3 M210",
            "cycle-position",
        ),
        ("G284.2 X50. C30. Z-20. R5. F2. K3 M210", "cycle-position"),
        ("G287 Z-50. C30. X70. R5. F200 M210", "cycle-position"),
        ("G290 X45. Z-30. F0.2", "cycle-position"),
        ("G292 X45. Z-30. F1.5", "cycle-position"),
        ("G294 X10. Z-3. F0.2", "cycle-position"),
    ] {
        let program = [
            "G90 G21 G18 G54",
            "G0 X60. Z5.",
            cycle,
            "G80",
            "G0 X100. Z100.",
        ];
        for command in ["translate", "mirror", "rotate"] {
            let params: &[(&str, Json)] = if command == "translate" {
                &shift
            } else {
                &[("angle", Json::Int(90))]
            };
            let answer = mazak.run(command, params, &program, None);
            // Rotate and Mirror stop at another fault of the block first: its C word, or no known Y.
            assert_eq!(answer.text(), answer.before, "{command}: {cycle}");
            let found = answer.findings();
            let why = if seen == "multi-pass" {
                "3 cycle-not-reviewed"
            } else {
                "3 cycle-position"
            };
            assert!(
                found.contains(&why.to_string())
                    || command != "translate" && found.iter().any(|f| f.starts_with("3 ")),
                "{command}: {cycle}: {found:?}"
            );
        }
        let extents = mazak.run("extents", &[], &program, None);
        assert!(
            extents.findings().contains(&format!("3 {seen}")),
            "{cycle}: {:?}",
            extents.findings()
        );
        let estimate = time(&mazak, &program);
        assert!(
            estimate.findings().iter().any(|f| f.starts_with("3 ")),
            "{cycle}: {:?}",
            estimate.findings()
        );
        if cycle.starts_with("G271") {
            let said = estimate.said(3);
            assert!(said.contains("its contour, blocks 10 to 20"), "{said}");
        }
        // Scale Feed halves a feed and leaves a lead.
        let half = [("percent", Json::Int(50))];
        let scaled = mazak.run("scale_feed", &half, &program, None);
        let leads = ["G276", "G284.2", "G292"]
            .iter()
            .any(|code| cycle.starts_with(code));
        assert_eq!(
            scaled.text().lines().nth(2) == Some(cycle),
            leads,
            "{cycle}"
        );
    }
}
