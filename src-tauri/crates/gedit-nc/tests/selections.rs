//! Scale Spindle Speeds and Scale Feed Rates over a selection: the whole program is read, and the
//! selection only limits the lines that may change. The last part holds which speeds and feeds a tap
//! runs at, for these two commands and Address Arithmetic on `F`, over the whole program and over
//! each selection of it.
//!
//! The rule as a test: what a run over a selection writes and says is what the run over the whole
//! program writes and says for the same lines. It is held over every golden program of the two
//! commands and over the programs below, whose taps stand below the selection. Before, only the
//! lines above were read: `S500 M3` alone at 50 % became `S250`, and the tap below it cut a wrong
//! thread with the feed that was written for 500 rpm.

use std::path::{Path, PathBuf};

use gedit_nc::commands;
use gedit_nc::json::{Json, Obj};

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../tests/fixtures")
}

fn load(path: &Path) -> Json {
    let text =
        std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {}", path.display(), e));
    Json::parse(&text).unwrap_or_else(|e| panic!("{}: {}", path.display(), e))
}

fn object(members: Vec<(&str, Json)>) -> Json {
    let mut out = Obj::new();
    for (key, value) in members {
        out.insert(key, value);
    }
    Json::Obj(out)
}

/// A dialect as the app resolves it: an entry of `resolved/effective`, and its codes.
struct Dialect {
    profile: Json,
    codes: Json,
    machine: Json,
}

fn dialect(entry: &str) -> Dialect {
    let resolved = fixtures().join("resolved");
    let effective = load(&resolved.join(format!("effective/{entry}.json")));
    let codes = effective.get("codes").as_str().expect("codes");
    let codes = load(&resolved.join(format!("codes/{codes}.json")));
    Dialect {
        profile: effective.get("profile").clone(),
        codes: codes.get("codes").clone(),
        machine: effective.get("machine").clone(),
    }
}

/// What a run answered: the lines, the message and `(line, message)` of each finding, or the
/// refusal.
type Answer = Result<(Vec<String>, String, Vec<(i64, String)>), String>;

/// `command` over the lines `from` to `to` of `program`, or over all of it, as the app runs it.
fn run(
    command: &str,
    dialect: &Dialect,
    params: &Json,
    program: &[String],
    selection: Option<(usize, usize)>,
) -> Answer {
    let texts = |lines: &[String]| {
        let lines = lines.iter().map(|line| Json::from(line.as_str()));
        Json::Arr(lines.collect())
    };
    let (from, to) = selection.unwrap_or((1, program.len()));
    let mut input = vec![
        ("startLine", Json::Int(from as i64)),
        ("endLine", Json::Int(to as i64)),
    ];
    if selection.is_some() {
        input.push(("scope", Json::from("selection")));
        if from > 1 {
            input.push(("precedingLines", texts(&program[..from - 1])));
        }
        input.push(("followingLines", texts(&program[to..])));
    } else {
        input.push(("scope", Json::from("document")));
    }
    let context = object(vec![
        ("contract", Json::Int(2)),
        ("input", object(input)),
        ("params", params.clone()),
        ("profile", dialect.profile.clone()),
        ("codes", dialect.codes.clone()),
        ("machine", dialect.machine.clone()),
    ]);
    let outcome = commands::run(command, &context, &program[from - 1..to]).expect("a command");
    if outcome.code != 0 {
        return Err(outcome.stderr);
    }
    let result = Json::parse(&outcome.stdout).expect("a result");
    let text = result.get("text").as_str().expect("a text");
    let findings = result.get("findings").items();
    let finding = |finding: &Json| {
        let message = finding.get("message").as_str().unwrap_or("").to_string();
        (finding.get("line").as_int().expect("a line"), message)
    };
    Ok((
        text.split('\n').map(str::to_string).collect(),
        result.get("message").as_str().unwrap_or("").to_string(),
        findings.iter().map(finding).collect(),
    ))
}

/// The line N of `... which was scaled on line N ...`.
fn scaled_on(message: &str) -> Option<i64> {
    let (_, behind) = message.split_once("which was scaled on line ")?;
    let digits = behind.split(|c: char| !c.is_ascii_digit()).next()?;
    digits.parse().ok()
}

/// Whether a run over the lines `from` to `to` answers what the whole run does for them.
fn same_as_whole(
    what: &str,
    whole: &Answer,
    part: &Answer,
    program: &[String],
    (from, to): (usize, usize),
) {
    let Ok((all, _, listed)) = whole else {
        return; // An ISO part: the program as a whole is refused.
    };
    let (lines, _, found) = part
        .as_ref()
        .unwrap_or_else(|refused| panic!("{what}: {refused}"));
    assert_eq!(lines, &all[from - 1..to], "{what}: the text");
    let changed = lines != &program[from - 1..to];
    let inside = |line: i64| line >= from as i64 && line <= to as i64;
    // The three things only one of the two runs says: what is in force above the selection, a sum
    // over all the lines of the run, and a cycle of a program that is not here, named at one call.
    let of_the_run = |message: &str| {
        message.starts_with("This run saw only the selection")
            || message.contains("without a decimal point: rounded whole")
            || message.contains("calls a cycle that this program does not define")
    };
    // A thread at a speed of another line: said when that line was changed.
    let counts = |message: &str| scaled_on(message).is_none_or(inside);
    let want: Vec<&(i64, String)> = listed
        .iter()
        .filter(|(line, text)| inside(*line) && !of_the_run(text) && counts(text))
        .collect();
    let got: Vec<&(i64, String)> = found
        .iter()
        .filter(|(line, text)| inside(*line) && !of_the_run(text))
        .collect();
    assert_eq!(got, want, "{what}: the findings");
    // Below the selection only what the changed lines do to it.
    let below: Vec<&(i64, String)> = found
        .iter()
        .filter(|(line, text)| !inside(*line) && !of_the_run(text))
        .collect();
    let want: Vec<&(i64, String)> = listed
        .iter()
        .filter(|(line, text)| !inside(*line) && scaled_on(text).is_some_and(inside))
        .collect();
    assert_eq!(below, want, "{what}: the findings below");
    let unseen = |list: &[(i64, String)]| {
        let mut texts = list.iter().map(|(_, text)| text);
        texts.any(|text| text.contains("calls a cycle that this program does not define"))
    };
    assert_eq!(
        unseen(found),
        unseen(listed) && changed,
        "{what}: the cycle of another program"
    );
}

struct Case {
    name: &'static str,
    entry: &'static str,
    program: &'static [&'static str],
    selection: (usize, usize),
    /// The selected lines at 50 %.
    speeds: &'static [&'static str],
    /// A part of a finding of the run, with its line.
    finding: Option<(i64, &'static str)>,
}

const CASES: [Case; 20] = [
    Case {
        name: "a milling machine, G84",
        entry: "fanuc-gcode/defaults",
        program: &[
            "O1000",
            "T1 M6",
            "S500 M3",
            "G0 X0. Y0.",
            "G98 G84 Z-10. R2. F625.",
            "X20.",
            "G80",
            "M30",
        ],
        selection: (3, 4),
        speeds: &["S500 M3", "G0 X0. Y0."],
        finding: Some((3, "tapping block on line 5 (G84)")),
    },
    Case {
        name: "a selection from the first line on",
        entry: "fanuc-gcode/defaults",
        program: &["S500 M3", "G0 X0. Y0.", "G84 Z-10. R2. F625.", "G80", "M30"],
        selection: (1, 1),
        speeds: &["S500 M3"],
        finding: Some((1, "tapping block on line 3 (G84)")),
    },
    Case {
        name: "a turning machine, G-code system A",
        entry: "fanuc-lathe/defaults",
        program: &[
            "O1001",
            "T0101",
            "N10 G97 S500 M3",
            "G0 X0. Z5.",
            "N30 G84 Z-20. F1.25",
            "G80",
            "M30",
        ],
        selection: (3, 3),
        speeds: &["N10 G97 S500 M3"],
        finding: Some((3, "tapping block on line 5 (G84)")),
    },
    Case {
        name: "a turning machine, G-code system B, a cross tap",
        entry: "fanuc-lathe/variant-gcodeSystem-B",
        program: &[
            "O1002",
            "T0303",
            "G97 S600 M3",
            "G95 G0 X40. Z-10.",
            "G88 X20. F1.",
            "C90.",
            "G80",
            "S900",
            "G1 X10. F0.1",
            "M30",
        ],
        selection: (3, 8),
        speeds: &[
            "G97 S600 M3",
            "G95 G0 X40. Z-10.",
            "G88 X20. F1.",
            "C90.",
            "G80",
            "S450",
        ],
        finding: Some((3, "tapping block on line 5 (G88)")),
    },
    Case {
        name: "a speed that is replaced before the tap is scaled",
        entry: "haas/defaults",
        program: &[
            "O1003",
            "T1 M6",
            "S2000 M3",
            "G1 X10. F300.",
            "T2 M6",
            "S400 M3",
            "G0 X0.",
            "G84 Z-10. R2. F500.",
            "G80",
            "M30",
        ],
        selection: (3, 4),
        speeds: &["S1000 M3", "G1 X10. F300."],
        finding: None,
    },
    Case {
        name: "several programs, the one without a tap",
        entry: "mazak/defaults",
        program: &[
            "O1",
            "T1 M6",
            "S1200 M3",
            "G1 X10. F300.",
            "M30",
            "O2",
            "T2 M6",
            "S400 M3",
            "G0 X0.",
            "G84 Z-10. R2. F500.",
            "G80",
            "M30",
        ],
        selection: (3, 4),
        speeds: &["S600 M3", "G1 X10. F300."],
        finding: None,
    },
    Case {
        name: "several programs, the one with the tap",
        entry: "mazak/defaults",
        program: &[
            "O1",
            "T1 M6",
            "S1200 M3",
            "G1 X10. F300.",
            "M30",
            "O2",
            "T2 M6",
            "S400 M3",
            "G0 X0.",
            "G84 Z-10. R2. F500.",
            "G80",
            "M30",
        ],
        selection: (7, 8),
        speeds: &["T2 M6", "S400 M3"],
        finding: Some((8, "tapping block on line 10 (G84)")),
    },
    Case {
        name: "a selection that ends in the middle of a tool",
        entry: "brother/defaults",
        program: &[
            "O2",
            "G100 T1 S800",
            "G1 X5. F300.",
            "S500",
            "G0 X0. Y0.",
            "G77 Z-10. R2. I1.25",
            "X10.",
            "G80",
            "M30",
        ],
        selection: (2, 4),
        speeds: &["G100 T1 S400", "G1 X5. F300.", "S500"],
        finding: Some((4, "tapping block on line 6 (G77)")),
    },
    Case {
        name: "an Okuma lathe, G184",
        entry: "okuma-osp/defaults",
        program: &[
            "O3",
            "T010101",
            "G97 S500 M3",
            "G0 X0 Z5",
            "G184 X0 Z-20 F1.25",
            "G180",
            "S900",
            "M02",
        ],
        selection: (3, 4),
        speeds: &["G97 S500 M3", "G0 X0 Z5"],
        finding: Some((3, "tapping block on line 5 (G184)")),
    },
    Case {
        name: "a block that goes on below the selection with the tap",
        entry: "okuma-osp-mill/defaults",
        program: &[
            "O4",
            "T1 M6",
            "S500 M3",
            "G0 X0 Y0",
            "S400",
            "$ G84 Z-10 R2 F500",
            "G80",
            "M02",
        ],
        selection: (3, 5),
        speeds: &["S250 M3", "G0 X0 Y0", "S400"],
        finding: Some((5, "speed of a tapping block (G84)")),
    },
    Case {
        name: "a block that starts above the selection with a speed limit",
        entry: "okuma-osp/defaults",
        program: &["O5", "G50", "$ S3000", "S500 M3", "M02"],
        selection: (3, 4),
        speeds: &["$ S3000", "S250 M3"],
        finding: Some((3, "spindle speed limit (G50)")),
    },
    Case {
        name: "a modal tapping call",
        entry: "sinumerik/defaults",
        program: &[
            "G97 S500 M3",
            "G0 X0 Z5",
            "MCALL CYCLE84(5,0,2,-20,0,0,3,,1.25,0,500,500)",
            "Z-5",
            "S450",
            "Z-9",
            "MCALL",
            "S900",
            "M30",
        ],
        selection: (1, 2),
        speeds: &["G97 S500 M3", "G0 X0 Z5"],
        finding: Some((1, "tapping block on line 3 (CYCLE84)")),
    },
    Case {
        name: "G331 and CYCLE840",
        entry: "sinumerik-mill/defaults",
        program: &[
            "T1 M6",
            "S500 M3",
            "G0 X0 Y0",
            "CYCLE840(5,0,2,-20,0,0,4,3,0,1.25)",
            "S300",
            "G0 X5",
            "G331 Z-10 K1.25",
            "G332 Z2 K1.25",
            "M30",
        ],
        selection: (2, 6),
        speeds: &[
            "S500 M3",
            "G0 X0 Y0",
            "CYCLE840(5,0,2,-20,0,0,4,3,0,1.25)",
            "S300",
            "G0 X5",
        ],
        finding: Some((5, "tapping block on line 7 (G331)")),
    },
    Case {
        name: "a tap in a program part that is called below",
        entry: "heidenhain-klartext/defaults",
        program: &[
            "0 BEGIN PGM A MM",
            "1 TOOL CALL 5 Z S500",
            "2 L Z+100 R0 FMAX M3",
            "3 CALL LBL 1",
            "4 M30",
            "5 LBL 1",
            "6 CYCL DEF 207 RIGID TAPPING ~",
            "Q200=2 ~",
            "Q201=-20 ~",
            "Q239=1.25",
            "7 L X+10 Y+10 R0 FMAX M99",
            "8 LBL 0",
            "9 END PGM A MM",
        ],
        selection: (2, 3),
        speeds: &["1 TOOL CALL 5 Z S500", "2 L Z+100 R0 FMAX M3"],
        finding: Some((2, "(CYCL DEF 207)")),
    },
    Case {
        name: "a cycle of a program that is called below",
        entry: "heidenhain-klartext/defaults",
        program: &[
            "0 BEGIN PGM A MM",
            "1 TOOL CALL 5 Z S500",
            "2 L Z+100 R0 FMAX M3",
            "3 CALL PGM TNC:\\TAP.H",
            "4 CYCL CALL",
            "5 M30",
            "6 END PGM A MM",
        ],
        selection: (2, 2),
        speeds: &["1 TOOL CALL 5 Z S250"],
        finding: Some((5, "calls a cycle that this program does not define")),
    },
    Case {
        name: "DIN/ISO, G207",
        entry: "heidenhain-iso/defaults",
        program: &[
            "%A G71 *",
            "N10 T5 G17 S500 *",
            "N20 G00 G90 Z+100 M3 *",
            "N30 G207 Q200=2 Q201=-20 Q239=1.25 *",
            "N40 X+10 Y+10 M99 *",
            "N99999999 %A G71 *",
        ],
        selection: (2, 3),
        speeds: &["N10 T5 G17 S500 *", "N20 G00 G90 Z+100 M3 *"],
        finding: Some((2, "(G207)")),
    },
    Case {
        name: "a tap in a subprogram below",
        entry: "fanuc-gcode/defaults",
        program: &[
            "O1",
            "T1 M6",
            "S500 M3",
            "M98 P100",
            "M30",
            "O100",
            "G84 X0. Z-10. R2. F625.",
            "G80",
            "M99",
        ],
        selection: (3, 3),
        speeds: &["S500 M3"],
        finding: Some((3, "tapping block on line 7 (G84)")),
    },
    Case {
        name: "a tap behind a jump",
        entry: "fanuc-gcode/defaults",
        program: &[
            "O1",
            "T1 M6",
            "S500 M3",
            "GOTO100",
            "N50 G1 X5. F100.",
            "M30",
            "N100 G84 X0. Z-10. R2. F625.",
            "G80",
            "M30",
        ],
        selection: (3, 3),
        speeds: &["S500 M3"],
        finding: Some((3, "tapping block on line 7 (G84)")),
    },
    Case {
        // Threading is scaled with a warning, as on the whole program; the warning is on the
        // line of the thread. The second thread runs at a speed the run did not change.
        name: "a thread below",
        entry: "fanuc-lathe/defaults",
        program: &[
            "O1",
            "T0101",
            "G97 S500 M3",
            "G0 X20. Z5.",
            "G32 Z-20. F1.5",
            "G0 X30.",
            "S900",
            "G32 Z-20. F1.5",
            "M30",
        ],
        selection: (3, 3),
        speeds: &["G97 S250 M3"],
        finding: Some((
            5,
            "This thread block (G32) runs at S500, which was scaled on line 3",
        )),
    },
    Case {
        name: "a tap in the selection and one below it",
        entry: "fanuc-lathe/defaults",
        program: &[
            "O1",
            "T0101",
            "G97 S500 M3",
            "G84 Z-20. F1.25",
            "G80",
            "S700",
            "G0 X0.",
            "G84 Z-20. F1.",
            "G80",
            "M30",
        ],
        selection: (3, 6),
        speeds: &["G97 S500 M3", "G84 Z-20. F1.25", "G80", "S700"],
        finding: Some((6, "tapping block on line 8 (G84)")),
    },
];

fn lines_of(program: &[&str]) -> Vec<String> {
    program.iter().map(|line| line.to_string()).collect()
}

fn half() -> Json {
    object(vec![("percent", Json::Int(50))])
}

#[test]
fn a_speed_that_a_tap_below_the_selection_runs_at_is_left() {
    for case in &CASES {
        let dialect = dialect(case.entry);
        let program = lines_of(case.program);
        let part = run(
            "scale_speed",
            &dialect,
            &half(),
            &program,
            Some(case.selection),
        );
        let (lines, message, found) = part.as_ref().expect("a run");
        assert_eq!(lines, case.speeds, "{}: {message}", case.name);
        if let Some((line, text)) = case.finding {
            let listed = found
                .iter()
                .any(|(at, said)| *at == line && said.contains(text));
            assert!(listed, "{}: {:?}", case.name, found);
        }
        assert!(!found.iter().any(|(_, said)| said.contains("were not read")));
    }
}

/// The same rule for a feed: a tapping cycle written as a call takes its lead from the feed in
/// force, and a block may go on below the selection with its tapping code.
#[test]
fn a_feed_that_a_tap_below_the_selection_runs_at_is_left() {
    // The dialect, the program, the selection, the selected lines at 50 %, and a finding.
    type FeedCase<'a> = (
        &'a str,
        &'a [&'a str],
        (usize, usize),
        &'a [&'a str],
        &'a str,
    );
    let cases: [FeedCase; 3] = [
        (
            "sinumerik-mill/defaults",
            &[
                "S500 M3",
                "G1 X0 F100",
                "G0 X5",
                "CYCLE840(5,0,2,-30,0,0,4,3,0,1.25)",
                "M30",
            ],
            (2, 3),
            &["G1 X0 F100", "G0 X5"],
            "F100 is the feed in force when CYCLE840 runs on line 4",
        ),
        (
            "sinumerik-mill/defaults",
            &[
                "G1 X0 F100",
                "F80",
                "CYCLE840(5,0,2,-30,0,0,4,3,0,1.25)",
                "M30",
            ],
            (1, 1),
            &["G1 X0 F50"],
            "",
        ),
        (
            "okuma-osp/defaults",
            &["O4", "S500 F1.25", "$ G184 X0 Z-20", "G180", "M02"],
            (2, 2),
            &["S500 F1.25"],
            "F1.25 is a thread pitch (G184)",
        ),
    ];
    for (entry, program, selection, want, says) in cases {
        let program = lines_of(program);
        let part = run(
            "scale_feed",
            &dialect(entry),
            &half(),
            &program,
            Some(selection),
        );
        let (lines, message, found) = part.expect("a run");
        assert_eq!(lines, want, "{message}");
        assert!(
            says.is_empty() || found.iter().any(|(_, said)| said.contains(says)),
            "{found:?}"
        );
    }
}

/// A context without the lines below says that they were not read, from line 1 on too.
#[test]
fn a_selection_without_the_lines_below_says_so() {
    let dialect = dialect("fanuc-gcode/defaults");
    let said = |input: Json| {
        let context = object(vec![
            ("input", input),
            ("params", half()),
            ("profile", dialect.profile.clone()),
            ("codes", dialect.codes.clone()),
        ]);
        let lines = lines_of(&["S500 M3"]);
        let outcome = commands::run("scale_speed", &context, &lines).expect("a command");
        assert!(outcome.stdout.contains("S250 M3"), "{}", outcome.stdout);
        outcome.stdout
    };
    let selection = |from: i64, more: Vec<(&'static str, Json)>| {
        let mut input = vec![
            ("scope", Json::from("selection")),
            ("startLine", Json::Int(from)),
            ("endLine", Json::Int(from)),
        ];
        input.extend(more);
        object(input)
    };
    let not_read = "The lines below the selection were not read";
    assert!(said(selection(1, vec![])).contains(not_read));
    let above = Json::Arr(vec![Json::from("O1")]);
    assert!(said(selection(2, vec![("precedingLines", above)])).contains(not_read));
    let nothing_below = selection(1, vec![("followingLines", Json::Arr(Vec::new()))]);
    assert!(!said(nothing_below).contains("not read"));
}

/// Every selection of the programs above, both commands.
#[test]
fn every_selection_answers_what_the_whole_program_does() {
    for case in &CASES {
        let dialect = dialect(case.entry);
        let program = lines_of(case.program);
        for command in ["scale_speed", "scale_feed"] {
            let whole = run(command, &dialect, &half(), &program, None);
            for from in 1..=program.len() {
                for to in from..=program.len() {
                    let part = run(command, &dialect, &half(), &program, Some((from, to)));
                    if whole.is_err() {
                        continue; // Scale Feed Rates does not run on DIN/ISO.
                    }
                    let what = format!("{command}, {}, lines {from} to {to}", case.name);
                    same_as_whole(&what, &whole, &part, &program, (from, to));
                }
            }
        }
    }
}

/// Every tapping code of every dialect, as a word, a call or a definition, below the selection.
#[test]
fn every_tapping_code_below_the_selection_keeps_its_speed() {
    let entries = [
        "brother/defaults",
        "fanuc-gcode/defaults",
        "fanuc-lathe/defaults",
        "fanuc-lathe/variant-gcodeSystem-B",
        "haas/defaults",
        "heidenhain-iso/defaults",
        "heidenhain-klartext/defaults",
        "mazak/defaults",
        "mazak-t/defaults",
        "okuma-osp/defaults",
        "okuma-osp-mill/defaults",
        "sinumerik/defaults",
        "sinumerik-mill/defaults",
    ];
    let mut checked = 0;
    for entry in entries {
        let dialect = dialect(entry);
        for code in dialect.codes.items() {
            let taps = code.get("tapping").is_true() || code.get("tappingElsewhere").is_true();
            let Some(code) = code.get("code").as_str().filter(|_| taps) else {
                continue;
            };
            let program = match entry {
                "heidenhain-klartext/defaults" => vec![
                    "1 TOOL CALL 5 Z S500".to_string(),
                    format!("2 {code} TAPPING"),
                    "3 L X+10 Y+10 R0 FMAX M99".to_string(),
                ],
                "heidenhain-iso/defaults" => vec![
                    "N10 T5 G17 S500 *".to_string(),
                    format!("N20 {code} Q200=2 *"),
                    "N30 G00 X+10 Y+10 M99 *".to_string(),
                ],
                _ if code.starts_with("CYCLE") => vec![
                    "S500 M3".to_string(),
                    "G0 X0".to_string(),
                    format!("{code}(5,0,2,-20)"),
                ],
                _ => vec![
                    "S500 M3".to_string(),
                    "G0 X0".to_string(),
                    format!("{code} X10. Z-10. F1.25"),
                ],
            };
            let part = run("scale_speed", &dialect, &half(), &program, Some((1, 1)));
            let (lines, message, _) = part.expect("a run");
            assert_eq!(lines, &program[..1], "{entry} {code}: {message}");
            checked += 1;
        }
    }
    assert!(checked >= 60, "{checked}");
}

/// Every golden program of the two commands, with a selection at each line and over each half.
#[test]
fn a_selection_of_a_golden_program_answers_what_the_whole_program_does() {
    let index = load(&fixtures().join("resolved/effective/index.json"));
    let mut compared = 0;
    for command in ["scale_speed", "scale_feed"] {
        let folder = fixtures().join("scripts").join(command);
        let cases = std::fs::read_dir(&folder).expect("the goldens");
        let mut cases: Vec<PathBuf> = cases.map(|case| case.expect("a case").path()).collect();
        cases.sort();
        for case in cases.iter().filter(|case| case.is_dir()) {
            let name = case
                .file_name()
                .and_then(|name| name.to_str())
                .expect("a name");
            let optional = |file: &str| {
                let path = case.join(file);
                if path.is_file() {
                    load(&path)
                } else {
                    Json::Obj(Obj::new())
                }
            };
            let options = optional("case.json");
            let entry = if options.get("machine").as_obj().is_some() {
                let key = format!("scripts/{command}/{name}/case.json");
                let file = index.get(&key).as_str().expect("an effective profile");
                let file = file.strip_prefix("effective/").expect("its folder");
                file.strip_suffix(".json").expect("its name").to_string()
            } else {
                let profile = options.get("profile").as_str().unwrap_or("fanuc-gcode");
                format!("{profile}/defaults")
            };
            let mut dialect = dialect(&entry);
            if options.get("codes").as_obj().is_some() || !options.get("codes").items().is_empty() {
                dialect.codes = options.get("codes").clone();
            }
            let mut program: Vec<String> = Vec::new();
            for file in ["preceding.nc", "input.nc"] {
                if let Ok(text) = std::fs::read_to_string(case.join(file)) {
                    program.extend(text.lines().map(str::to_string));
                }
            }
            let params = optional("params.json");
            let whole = run(command, &dialect, &params, &program, None);
            if whole.is_err() {
                continue;
            }
            let count = program.len();
            let mut selections: Vec<(usize, usize)> = (1..=count).map(|at| (at, at)).collect();
            selections.extend([
                (1, count / 2),
                (count / 2, count),
                (count / 3, count * 2 / 3),
            ]);
            for (from, to) in selections {
                let (from, to) = (from.max(1), to.max(from.max(1)));
                let part = run(command, &dialect, &params, &program, Some((from, to)));
                let what = format!("{command}/{name}, lines {from} to {to}");
                same_as_whole(&what, &whole, &part, &program, (from, to));
                compared += 1;
            }
        }
    }
    assert!(compared >= 1500, "{compared}");
}

// -- the words a tap runs at, over the whole program ------------------------------------

/// A program at 50 %: what one command changes and says, and that every selection of the program
/// answers the same.
struct Tap {
    entry: &'static str,
    command: &'static str,
    program: &'static [&'static str],
    /// The lines that change, by their number.
    changed: &'static [(usize, &'static str)],
    /// A part of a finding, with its line.
    says: &'static [(i64, &'static str)],
}

const SPEED: &str = "scale_speed";
const FEED: &str = "scale_feed";
const ARITHMETIC: &str = "address_arithmetic";

/// The parameters that make each command halve: `F` for Address Arithmetic.
fn halving(command: &str) -> Json {
    if command != ARITHMETIC {
        return half();
    }
    object(vec![
        ("operation", Json::from("multiply")),
        ("operand", Json::Float(0.5)),
        ("addresses", Json::Arr(vec![Json::from("F")])),
    ])
}

fn hold(taps: &[Tap]) {
    for tap in taps {
        let dialect = dialect(tap.entry);
        let program = lines_of(tap.program);
        let params = halving(tap.command);
        let what = format!(
            "{} on {}, {}",
            tap.command,
            tap.entry,
            tap.program.join(" | ")
        );
        let whole = run(tap.command, &dialect, &params, &program, None);
        let (lines, message, found) = whole.as_ref().unwrap_or_else(|e| panic!("{what}: {e}"));
        let mut want = program.clone();
        for (line, text) in tap.changed {
            want[line - 1] = text.to_string();
        }
        assert_eq!(lines, &want, "{what}: {message}");
        for (line, text) in tap.says {
            let listed = |(at, said): &(i64, String)| at == line && said.contains(text);
            assert!(
                found.iter().any(listed),
                "{what}: no {text:?} on {line} in {found:?}"
            );
        }
        for from in 1..=program.len() {
            for to in from..=program.len() {
                let part = run(tap.command, &dialect, &params, &program, Some((from, to)));
                let what = format!("{what}, lines {from} to {to}");
                if tap.command != ARITHMETIC {
                    same_as_whole(&what, &whole, &part, &program, (from, to));
                    continue;
                }
                // Address Arithmetic lists what it leaves in findings of its own per block.
                let (part, _, _) = part.unwrap_or_else(|e| panic!("{what}: {e}"));
                assert_eq!(part, lines[from - 1..to], "{what}");
            }
        }
    }
}

/// A tap that writes no `F` runs at the feed in force, and the thread is cut with it.
#[test]
fn the_feed_in_force_at_a_tap_without_f_is_left() {
    // Fanuc 0i-F Plus, B-64694EN-2, p. 77 and 78: G84 on a milling machine cuts at the cutting feed.
    const MILL: &[&str] = &[
        "S500 M3",
        "G1 Z5. F625.",
        "G84 X0. Z-10. R2.",
        "X20.",
        "G80",
    ];
    // B-64694EN-1, p. 95: the F of a drilling cycle of the lathe is the one in force.
    const LATHE: &[&str] = &["G97 S500 M3", "G99 G0 X0. Z5. F1.25", "G84 Z-10.", "G80"];
    // 840D sl NC programming, SW 4.94 (2020), p. 244 and 245: G63 needs a programmed feed.
    const G63: &[&str] = &["S500 M3", "G1 Z5 F625", "G63 Z-10", "G63 Z5 M4"];
    const G840: &[&str] = &[
        "S500 M3",
        "G1 X0 F100",
        "CYCLE840(5,0,2,-30,0,0,4,3,0,1.25)",
    ];
    // TNC 620 Klartext, 817600-03 (2015), p. 158: AUTO is the feed of the tool call, so the
    // feed of the move that calls the cycle is an ordinary one.
    const AUTO: &[&str] = &[
        "1 TOOL CALL 5 Z S500 F625",
        "2 CYCL DEF 206 TAPPING ~",
        "Q200=2 ~",
        "Q206=AUTO",
        "3 L X+1 R0 F1000 M99",
    ];
    // The first feed is replaced before the tap and the last one comes behind it.
    const REPLACED: &[&str] = &[
        "S500 M3",
        "G1 Z5. F300.",
        "G1 Z4. F625.",
        "G84 X0. Z-10. R2.",
        "G80",
        "G1 X9. F200.",
    ];
    let leaves = |entry, command, program, says| Tap {
        entry,
        command,
        program,
        changed: &[],
        says,
    };
    hold(&[
        leaves(
            "fanuc-gcode/defaults",
            FEED,
            MILL,
            &[(2, "tapping block on line 3 (G84)")],
        ),
        leaves(
            "fanuc-gcode/defaults",
            ARITHMETIC,
            MILL,
            &[(2, "tapping block in line 3 (G84)")],
        ),
        leaves(
            "fanuc-lathe/defaults",
            FEED,
            LATHE,
            &[(2, "tapping block on line 3 (G84)")],
        ),
        leaves(
            "fanuc-lathe/defaults",
            ARITHMETIC,
            LATHE,
            &[(2, "writes no F of its own")],
        ),
        // Okuma OSP-P200M, MG33-018-R11, p. 126 and 127: the F may stand in a block before.
        leaves(
            "okuma-osp-mill/defaults",
            FEED,
            &["S500 M3", "G1 Z5 F625", "G84 X0 Z-10 R2", "G80"],
            &[(2, "tapping block on line 3 (G84)")],
        ),
        leaves(
            "sinumerik-mill/defaults",
            FEED,
            G63,
            &[(2, "tapping block on line 3 (G63)")],
        ),
        leaves(
            "sinumerik-mill/defaults",
            ARITHMETIC,
            G63,
            &[(2, "line 3 (G63)")],
        ),
        leaves(
            "sinumerik-mill/defaults",
            FEED,
            G840,
            &[(2, "when CYCLE840 runs on line 3")],
        ),
        leaves(
            "sinumerik-mill/defaults",
            ARITHMETIC,
            G840,
            &[(2, "line 3 (CYCLE840)")],
        ),
        Tap {
            entry: "heidenhain-klartext/defaults",
            command: FEED,
            program: AUTO,
            changed: &[(5, "3 L X+1 R0 F500 M99")],
            says: &[(1, "asks for it (AUTO)")],
        },
        Tap {
            entry: "heidenhain-klartext/defaults",
            command: ARITHMETIC,
            program: AUTO,
            changed: &[(5, "3 L X+1 R0 F500 M99")],
            says: &[(1, "asks for (AUTO)")],
        },
        Tap {
            entry: "fanuc-gcode/defaults",
            command: FEED,
            program: REPLACED,
            changed: &[(2, "G1 Z5. F150."), (6, "G1 X9. F100.")],
            says: &[(3, "The other moves that run at this feed keep it too")],
        },
        Tap {
            entry: "fanuc-gcode/defaults",
            command: ARITHMETIC,
            program: REPLACED,
            changed: &[(2, "G1 Z5. F150."), (6, "G1 X9. F100.")],
            says: &[(3, "tapping block in line 4 (G84)")],
        },
    ]);
}

/// Where the manuals do not say what a tap without an `F` takes, the feed stays as well.
#[test]
fn the_feed_in_force_at_a_tap_that_gedit_does_not_know_is_left() {
    let leaves = |entry, program, code: &'static [(i64, &'static str)]| Tap {
        entry,
        command: FEED,
        program,
        changed: &[],
        says: code,
    };
    const G84: &[&str] = &["S500 M3", "G1 Z5. F625.", "G84 X0. Z-10. R2.", "G80"];
    hold(&[
        leaves(
            "haas/defaults",
            G84,
            &[(2, "gEdit does not know which feed G84 takes")],
        ),
        leaves(
            "mazak/defaults",
            G84,
            &[(2, "gEdit does not know which feed G84 takes")],
        ),
        leaves(
            "mazak-t/defaults",
            G84,
            &[(2, "gEdit does not know which feed G84 takes")],
        ),
        leaves(
            "brother/defaults",
            G84,
            &[(2, "gEdit does not know which feed G84 takes")],
        ),
        leaves(
            "okuma-osp/defaults",
            &["S500 M3", "G1 Z5 F1.25", "G77 X0 Z-10 K2"],
            &[(2, "gEdit does not know which feed G77 takes")],
        ),
        leaves(
            "okuma-osp-mill/defaults",
            &["S500 M3", "G1 Z5 F625", "G284 X0 Z-10 R2", "G80"],
            &[(2, "gEdit does not know which feed G284 takes")],
        ),
    ]);
}

/// A tap that takes its pitch from a word or a parameter of its own does not run at the `F` in
/// force, which is scaled as before.
#[test]
fn the_feed_in_force_at_a_tap_with_a_pitch_is_scaled() {
    let scales = |entry, program, changed| Tap {
        entry,
        command: FEED,
        program,
        changed,
        says: &[],
    };
    hold(&[
        // 840D sl NC programming, SW 4.94 (2020), p. 1075 to 1078: MPIT or PIT is the pitch.
        scales(
            "sinumerik-mill/defaults",
            &["S500 M3", "G1 Z5 F625", "CYCLE84(5,0,2,-20,0,0,3,,1.25,0)"],
            &[(2, "G1 Z5 F313")],
        ),
        // The same manual, p. 240: the pitch of G331 is I, J or K.
        scales(
            "sinumerik-mill/defaults",
            &[
                "SPOS=0",
                "G1 Z5 F625",
                "G331 Z-10 K1.25 S500",
                "G332 Z5 K1.25",
            ],
            &[(2, "G1 Z5 F313")],
        ),
        // TNC 320 cycles, NC-SW 340551-04 (2009), p. 95 and 96: Q239 is the pitch.
        scales(
            "heidenhain-klartext/defaults",
            &[
                "1 TOOL CALL 5 Z S500 F625",
                "2 CYCL DEF 207 RIGID TAPPING ~",
                "Q200=2 ~",
                "Q239=+1.25",
                "3 L X+1 R0 F1000 M99",
            ],
            &[(1, "1 TOOL CALL 5 Z S500 F313"), (5, "3 L X+1 R0 F500 M99")],
        ),
        // The same manual, p. 94: 206 with a feed of its own.
        scales(
            "heidenhain-klartext/defaults",
            &[
                "1 TOOL CALL 5 Z S500 F800",
                "2 CYCL DEF 206 TAPPING ~",
                "Q206=625",
                "3 CYCL CALL",
            ],
            &[(1, "1 TOOL CALL 5 Z S500 F400")],
        ),
        // Brother canned cycles, p. 10 to 12: G77 takes the pitch I.
        scales(
            "brother/defaults",
            &["G1 Z5. F625.", "G77 X0. Z-10. R2. I1.25 S500", "G80"],
            &[(1, "G1 Z5. F313.")],
        ),
    ]);
}

/// A tap that is reached by a jump, with another `S` or `F` written in between.
#[test]
fn what_is_in_force_at_a_jump_to_a_tap_is_left() {
    const FANUC: &[&str] = &[
        "O1",
        "S500 M3",
        "G1 Z5. F625.",
        "GOTO100",
        "S900",
        "N50 G1 X5. F100.",
        "S300 F50.",
        "N100 G84 X0. Z-10. R2.",
        "G80",
        "M30",
    ];
    let speed = |entry, program, changed, says| Tap {
        entry,
        command: SPEED,
        program,
        changed,
        says,
    };
    hold(&[
        speed(
            "fanuc-gcode/defaults",
            FANUC,
            &[(5, "S450")],
            &[(2, "tapping block on line 8 (G84)"), (7, "S300 is")],
        ),
        Tap {
            entry: "fanuc-gcode/defaults",
            command: FEED,
            program: FANUC,
            changed: &[(6, "N50 G1 X5. F50.")],
            says: &[
                (3, "tapping block on line 8 (G84)"),
                (7, "tapping block on line 8 (G84)"),
            ],
        },
        Tap {
            entry: "fanuc-gcode/defaults",
            command: ARITHMETIC,
            program: FANUC,
            changed: &[(6, "N50 G1 X5. F50.")],
            says: &[(3, "tapping block in line 8 (G84)")],
        },
        speed(
            "okuma-osp/defaults",
            &[
                "O1",
                "S500 M3",
                "IF [V1 EQ 1] N100",
                "S900",
                "G1 X5 F0.1",
                "S300",
                "N100 G77 X0 Z-10 K2 F1.25",
                "M2",
            ],
            &[(4, "S450")],
            &[(2, "tapping block on line 7 (G77)")],
        ),
        speed(
            "sinumerik-mill/defaults",
            &[
                "GOTOF START",
                "TAPS: CYCLE84(5,0,2,-20,0,0,3,,1.25,0)",
                "M30",
                "START: S500 M3",
                "GOTOB TAPS",
            ],
            &[],
            &[(4, "tapping block on line 2 (CYCLE84)")],
        ),
        speed(
            "heidenhain-klartext/defaults",
            &[
                "1 TOOL CALL 5 Z S500",
                "2 FN 9: IF +Q1 EQU +0 GOTO LBL 5",
                "3 TOOL CALL 6 Z S900",
                "4 L X+1 R0 F100",
                "5 TOOL CALL 5 Z S300",
                "6 LBL 5",
                "7 CYCL DEF 207 RIGID TAPPING Q239=+1.25",
                "8 L X+1 R0 FMAX M99",
            ],
            &[(3, "3 TOOL CALL 6 Z S450")],
            &[(1, "(CYCL DEF 207)")],
        ),
        // TNC 640 DIN/ISO, 892909-18 (2019), p. 279: D09 to D12 jump to the label in P03.
        speed(
            "heidenhain-iso/defaults",
            &[
                "%A G71 *",
                "N10 T5 G17 S500*",
                "N20 D09 P01 +0 P02 +0 P03 5*",
                "N30 T6 G17 S900*",
                "N40 T5 G17 S300*",
                "N50 G98 L5*",
                "N60 G207 Q200=2 Q239=+1.25*",
                "N70 G00 X+1 M99*",
                "N99999999 %A G71 *",
            ],
            &[(4, "N30 T6 G17 S450*")],
            &[(2, "(G207)")],
        ),
        // The return of a subprogram to a block number.
        speed(
            "fanuc-gcode/defaults",
            &[
                "O100",
                "G0 X5.",
                "M99 P50",
                "O1",
                "S500 M3",
                "M98 P100",
                "S900",
                "G1 X5. F100.",
                "S300",
                "N50 G84 X0. Z-10. R2. F625.",
                "G80",
                "M30",
            ],
            &[(7, "S450")],
            &[(5, "tapping block on line 10 (G84)")],
        ),
    ]);
}

/// A jump whose target cannot be told may go to every tap of its program.
#[test]
fn what_is_in_force_at_a_jump_without_a_known_target_is_left() {
    const COMPUTED: &[&str] = &[
        "O1",
        "S500 M3",
        "G1 Z5. F625.",
        "GOTO#1",
        "S900",
        "N50 G1 X5. F100.",
        "S300 F50.",
        "N100 G84 X0. Z-10. R2.",
        "G80",
        "M30",
    ];
    let says: &[(i64, &str)] = &[(2, "in force at GOTO#1 on line 4. gEdit cannot tell")];
    let fanuc = "fanuc-gcode/defaults";
    hold(&[
        Tap {
            entry: fanuc,
            command: SPEED,
            program: COMPUTED,
            changed: &[(5, "S450")],
            says,
        },
        Tap {
            entry: fanuc,
            command: FEED,
            program: COMPUTED,
            changed: &[(6, "N50 G1 X5. F50.")],
            says: &[(3, "in force at GOTO#1 on line 4. gEdit cannot tell")],
        },
        Tap {
            entry: fanuc,
            command: ARITHMETIC,
            program: COMPUTED,
            changed: &[(6, "N50 G1 X5. F50.")],
            says: &[(3, "in force at GOTO#1 in line 4; gEdit cannot tell")],
        },
        // A block number that this file does not have.
        Tap {
            entry: fanuc,
            command: SPEED,
            program: &[
                "O1",
                "S500 M3",
                "GOTO900",
                "S900",
                "S300",
                "G84 X0. Z-10. R2. F625.",
            ],
            changed: &[(4, "S450")],
            says: &[(2, "in force at GOTO900 on line 3")],
        },
        // Without a tap in the program there is nothing to keep.
        Tap {
            entry: fanuc,
            command: SPEED,
            program: &["O1", "S500 M3", "GOTO#1", "S900", "G1 X5. F100.", "M30"],
            changed: &[(2, "S250 M3"), (4, "S450")],
            says: &[],
        },
    ]);
}

/// A subprogram that stands above the call: its tap runs at the speed and the feed of the caller.
#[test]
fn what_is_in_force_at_a_call_of_a_tap_above_is_left() {
    const FANUC: &[&str] = &[
        "O100",
        "G84 X0. Z-10. R2.",
        "G80",
        "M99",
        "O1",
        "S500 M3",
        "G1 Z5. F625.",
        "M98 P100",
        "S900",
        "G1 X5. F100.",
        "M30",
    ];
    let speed = |entry, program, changed, says| Tap {
        entry,
        command: SPEED,
        program,
        changed,
        says,
    };
    let fanuc = "fanuc-gcode/defaults";
    hold(&[
        speed(
            fanuc,
            FANUC,
            &[(9, "S450")],
            &[(6, "tapping block on line 2 (G84)")],
        ),
        Tap {
            entry: fanuc,
            command: FEED,
            program: FANUC,
            changed: &[(10, "G1 X5. F50.")],
            says: &[(7, "tapping block on line 2 (G84)")],
        },
        Tap {
            entry: fanuc,
            command: ARITHMETIC,
            program: FANUC,
            changed: &[(10, "G1 X5. F50.")],
            says: &[(7, "tapping block in line 2 (G84)")],
        },
        // Two calls deep.
        speed(
            fanuc,
            &[
                "O100",
                "M98 P200",
                "M99",
                "O200",
                "G84 X0. Z-10. R2. F625.",
                "G80",
                "M99",
                "O1",
                "S500 M3",
                "M98 P100",
                "S900",
                "M30",
            ],
            &[(11, "S450")],
            &[(9, "tapping block on line 5 (G84)")],
        ),
        // The subprogram writes a speed of its own: the caller's is an ordinary one.
        speed(
            fanuc,
            &[
                "O100",
                "S400 M3",
                "G84 Z-10. R2. F500.",
                "G80",
                "M99",
                "O1",
                "S900 M3",
                "M98 P100",
            ],
            &[(7, "S450 M3")],
            &[(2, "tapping block on line 3 (G84)")],
        ),
        speed(
            "okuma-osp/defaults",
            &[
                "OTAP",
                "G77 X0 Z-10 K2 F1.25",
                "RTS",
                "O1",
                "S500 M3",
                "CALL OTAP",
                "S900",
                "M2",
            ],
            &[(7, "S450")],
            &[(5, "tapping block on line 2 (G77)")],
        ),
        speed(
            "sinumerik-mill/defaults",
            &[
                "%_N_TAPSUB_SPF",
                "CYCLE84(5,0,2,-20,0,0,3,,1.25,0)",
                "M17",
                "%_N_MAIN_MPF",
                "S500 M3",
                "TAPSUB",
                "S900",
                "M30",
            ],
            &[(7, "S450")],
            &[(5, "tapping block on line 2 (CYCLE84)")],
        ),
    ]);
}

/// A speed at the end of a loop runs the tap at its start, a speed in one branch the tap behind it,
/// and a macro that calls itself taps at the speed it leaves behind.
#[test]
fn what_is_in_force_at_a_tap_in_a_loop_or_behind_a_branch_is_left() {
    let speed = |entry, program, says| Tap {
        entry,
        command: SPEED,
        program,
        changed: &[],
        says,
    };
    hold(&[
        speed(
            "fanuc-gcode/defaults",
            &[
                "S500 M3",
                "WHILE[#1LT5]DO1",
                "G84 X0. Z-10. R2. F625.",
                "G80",
                "S900",
                "END1",
            ],
            &[(5, "tapping block on line 3 (G84)")],
        ),
        speed(
            "sinumerik-mill/defaults",
            &[
                "IF R1==1",
                "S500 M3",
                "ELSE",
                "S900 M3",
                "ENDIF",
                "CYCLE84(5,0,2,-20,0,0,3,,1.25,0)",
            ],
            &[(2, "tapping block on line 6 (CYCLE84)")],
        ),
        speed(
            "fanuc-gcode/defaults",
            &[
                "O100",
                "M98 P100",
                "G84 X0. Z-10. R2. F625.",
                "G80",
                "S900",
                "M99",
                "O1",
                "M98 P100",
                "M30",
            ],
            &[(5, "tapping block on line 3 (G84)")],
        ),
    ]);
}

/// Which spindle taps: the master spindle, which the program names with `SETMS(n)` or the machine
/// data set (840D sl NC programming, SW 4.94 (2020), p. 372; Index 840D cycles, LY4401.10092, p. 109).
#[test]
fn the_speed_of_each_spindle_that_may_tap_is_left() {
    let speed = |entry, program, changed, says| Tap {
        entry,
        command: SPEED,
        program,
        changed,
        says,
    };
    let several: &[(i64, &str)] = &[(1, "does not settle which of them taps")];
    hold(&[
        speed(
            "sinumerik/defaults",
            &[
                "S500 M3",
                "S2=1000 M2=3",
                "CYCLE84(5,0,2,-20,0,0,3,,1.25,0)",
                "M30",
            ],
            &[],
            several,
        ),
        // The program names spindle 2, so the speed of spindle 1 is an ordinary one.
        speed(
            "sinumerik/defaults",
            &[
                "S500 M3",
                "SETMS(2)",
                "S2=1000 M2=3",
                "CYCLE84(5,0,2,-20,0,0,3,,1.25,0)",
                "M30",
            ],
            &[(1, "S250 M3")],
            &[],
        ),
        speed(
            "sinumerik/defaults",
            &[
                "SETMS(2)",
                "S2=1000 M2=3",
                "S1=900 M1=3",
                "CYCLE84(5,0,2,-20,0,0,3,,1.25,0)",
            ],
            &[(3, "S1=450 M1=3")],
            &[],
        ),
        // Okuma OSP-P300 lathe, LG32-164-R30, p. 402 to 404: G77 runs at the last S of the main
        // spindle. LG33-019-R22, p. 233 to 236: G178 runs at SB=.
        speed(
            "okuma-osp/defaults",
            &["S500 M3", "SB=1000 M13", "G77 X0 Z-10 K2 F1.25"],
            &[],
            &[(1, "tapping block on line 3 (G77)")],
        ),
        speed(
            "okuma-osp/defaults",
            &["S500 M3", "SB=1000 M13", "G178 X0 Z-10 K2 F1.25", "G180"],
            &[(1, "S250 M3")],
            &[],
        ),
        // Fanuc 0i-D, B-64303EN-1/02, p. 853 to 856 and 882 and 883: P selects the spindle, and
        // parameters say which one taps.
        speed(
            "fanuc-lathe/defaults",
            &["G97 S500 M3", "G97 S1000 P2 M3", "G84 Z-10. F1.25", "G80"],
            &[],
            several,
        ),
        // The M code of the machine builder starts the spindle that taps with the S beside it.
        speed(
            "fanuc-lathe/defaults",
            &["G97 S500 M3", "G97 S1000 M203", "G84 Z-10. F1.25", "G80"],
            &[(1, "G97 S250 M3")],
            &[(2, "tapping block on line 3 (G84)")],
        ),
        // The P of a dwell or of a call selects no spindle.
        speed(
            "fanuc-lathe/defaults",
            &["G97 S500 M3", "G4 P2 S1000", "G84 Z-10. F1.25", "G80"],
            &[(1, "G97 S250 M3")],
            &[],
        ),
    ]);
}
