//! Scale Spindle Speeds and Scale Feed Rates over a selection: the whole program is read, and the
//! selection only limits the lines that may change.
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
