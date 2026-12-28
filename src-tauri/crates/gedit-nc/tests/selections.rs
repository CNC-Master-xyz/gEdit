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
    // What only one of the two runs says: what is in force above the selection, a sum over all the
    // lines of the run, and a cycle or a value of a program that is not here, named at one call.
    let of_the_run = |message: &str| {
        message.starts_with("This run saw only the selection")
            || message.contains("without a decimal point: rounded whole")
            || handed_over(message)
            || message.starts_with("The speeds this run scaled ")
            || message.contains("calls a cycle that this program does not define")
            || message.contains(", which is not selected, writes an F with ")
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

/// The finding on a value that a program of another file can run at.
fn handed_over(message: &str) -> bool {
    message.contains("check it by hand.") && message.contains("of its own runs at the new")
        || message.contains("a tap at the next position there runs at the new")
        || message.contains("gEdit does not know what the cycle ")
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

/// A line a finding calls a tapping block taps: it is no end of a program, no return and no call.
fn names_a_tap(said: &str, program: &[String], what: &str) {
    let Some((_, after)) = said.split_once("tapping block on line ") else {
        return;
    };
    let digits: String = after.chars().take_while(char::is_ascii_digit).collect();
    let line = &program[digits.parse::<usize>().unwrap() - 1];
    let ends = [
        "END PGM", "RET", "RTS", "M17", "M99", "M30", "M02", "% G71", "M98 ",
    ];
    let ends = ends.iter().any(|end| line.trim().starts_with(end));
    let last = line.starts_with("N99999999");
    let taps = line.contains("G84") || line.contains("M99 ");
    assert!(taps || !(ends || last), "{what}: {said:?} names {line:?}");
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
        for (_, said) in found {
            names_a_tap(said, &program, &what);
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
        // The M code of the machine builder starts another spindle, the driven tool on one lathe and
        // the second spindle on another (5b-04): the text does not say which one taps.
        speed(
            "fanuc-lathe/defaults",
            &["G97 S500 M3", "G97 S1000 M203", "G84 Z-10. F1.25", "G80"],
            &[],
            &[
                (1, "gEdit does not know M203. It may start another spindle"),
                (2, "gEdit does not know M203. It may start another spindle"),
            ],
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

/// A hole pattern in a subprogram, drilled first and tapped after: the values of the drill are not
/// the tap's, although the same block taps later.
#[test]
fn a_drill_that_shares_its_hole_pattern_with_a_tap_is_scaled() {
    hold(&[
Tap { entry: "heidenhain-klartext/defaults", command: SPEED, program: &["TOOL CALL 1 Z S3000 F400", "L Z+100 R0 FMAX M3", "CYCL DEF 200 BOHREN Q200=2 Q201=-20 Q206=400 Q202=5 Q210=0 Q203=+0 Q204=50 Q211=0", "CALL LBL 1", "TOOL CALL 2 Z S500 F625", "L Z+100 R0 FMAX M3", "CYCL DEF 206 GEW. Q200=2 Q201=-20 Q206=AUTO Q211=0 Q203=+0 Q204=50", "CALL LBL 1", "L Z+100 R0 FMAX M30", "LBL 1", "L X+10 Y+10 R0 FMAX M99", "L X+90 Y+10 R0 FMAX M99", "LBL 0"], changed: &[(1, "TOOL CALL 1 Z S1500 F400")], says: &[(5, "tapping block on line 7 (CYCL DEF 206)")] },
Tap { entry: "heidenhain-klartext/defaults", command: FEED, program: &["TOOL CALL 1 Z S3000 F400", "L Z+100 R0 FMAX M3", "CYCL DEF 200 BOHREN Q200=2 Q201=-20 Q206=400 Q202=5 Q210=0 Q203=+0 Q204=50 Q211=0", "CALL LBL 1", "TOOL CALL 2 Z S500 F625", "L Z+100 R0 FMAX M3", "CYCL DEF 206 GEW. Q200=2 Q201=-20 Q206=AUTO Q211=0 Q203=+0 Q204=50", "CALL LBL 1", "L Z+100 R0 FMAX M30", "LBL 1", "L X+10 Y+10 R0 FMAX M99", "L X+90 Y+10 R0 FMAX M99", "LBL 0"], changed: &[(1, "TOOL CALL 1 Z S3000 F200")], says: &[(5, "CYCL DEF 206 on line 7 can ask for it (AUTO)")] },
Tap { entry: "heidenhain-klartext/defaults", command: SPEED, program: &["TOOL CALL 1 Z S4000", "L Z+100 R0 FMAX M3", "CYCL DEF 240 ZENTRIEREN Q200=2 Q343=0 Q201=-2 Q344=0 Q206=150 Q211=0 Q203=+0 Q204=50", "CALL LBL 1", "TOOL CALL 2 Z S3000", "CYCL DEF 200 BOHREN Q200=2 Q201=-20 Q206=400 Q202=5 Q210=0 Q203=+0 Q204=50 Q211=0", "CALL LBL 1", "TOOL CALL 3 Z S500", "CYCL DEF 207 GEW. Q200=2 Q201=-20 Q239=+1.25 Q203=+0 Q204=50", "CALL LBL 1", "M30", "LBL 1", "L X+10 Y+10 R0 FMAX M99", "LBL 0"], changed: &[(1, "TOOL CALL 1 Z S2000"), (5, "TOOL CALL 2 Z S1500")], says: &[(8, "(CYCL DEF 207)")] },
Tap { entry: "heidenhain-iso/defaults", command: SPEED, program: &["%A G71 *", "N10 T1 G17 S3000 *", "N20 G00 G90 Z+100 M3 *", "N30 G200 Q200=2 Q201=-20 Q206=400 Q202=5 Q210=0 Q203=+0 Q204=50 Q211=0 *", "N40 L1,0 *", "N50 T2 G17 S500 *", "N60 G207 Q200=2 Q201=-20 Q239=1.25 Q203=+0 Q204=50 *", "N70 L1,0 *", "N80 M30 *", "N90 G98 L1 *", "N100 X+10 Y+10 M99 *", "N110 G98 L0 *", "N99999999 %A G71 *"], changed: &[(2, "N10 T1 G17 S1500 *")], says: &[(6, "(G207)")] },
Tap { entry: "fanuc-gcode/defaults", command: SPEED, program: &["O1000", "S3000 M3", "G99 G81 X10. Y10. Z-20. R2. F400.", "M98 P2000", "S500 M3", "G1 Z50. F625.", "G99 G84 X10. Y10. Z-20. R5.", "M98 P2000", "M30", "O2000", "X90.", "Y90.", "G80", "M99"], changed: &[(2, "S1500 M3")], says: &[(5, "tapping block on line 7 (G84)")] },
Tap { entry: "fanuc-gcode/defaults", command: FEED, program: &["O1000", "S3000 M3", "G99 G81 X10. Y10. Z-20. R2. F400.", "M98 P2000", "S500 M3", "G1 Z50. F625.", "G99 G84 X10. Y10. Z-20. R5.", "M98 P2000", "M30", "O2000", "X90.", "Y90.", "G80", "M99"], changed: &[(3, "G99 G81 X10. Y10. Z-20. R2. F200.")], says: &[(6, "tapping block on line 7 (G84)")] },
Tap { entry: "okuma-osp-mill/defaults", command: SPEED, program: &["O1000", "S3000 M3", "G81 X10 Y10 Z-20 R2 F400", "CALL O2000", "S500 M3", "G84 X10 Y10 Z-20 R5 F625", "CALL O2000", "M02", "O2000", "X90", "Y90", "G80", "RTS"], changed: &[(2, "S1500 M3")], says: &[(5, "tapping block on line 6 (G84)")] },
    ]);
}

/// The tapping cycle and the hole stand in different programs or parts: what is active follows the
/// ways, not the order of the lines.
#[test]
fn a_cycle_that_begins_in_a_subprogram_is_followed() {
    hold(&[
        Tap {
            entry: "heidenhain-klartext/defaults",
            command: FEED,
            program: &[
                "TOOL CALL 1 Z S500 F625",
                "CALL LBL 10",
                "L X+0 Y+0 R0 FMAX M99",
                "TOOL CALL 2 Z S3000 F400",
                "L X+0 Y+0 F AUTO",
                "M30",
                "LBL 10",
                "CYCL DEF 206 GEW. Q200=2 Q201=-20 Q206=AUTO Q211=0 Q203=+0 Q204=50",
                "LBL 0",
            ],
            changed: &[(4, "TOOL CALL 2 Z S3000 F200")],
            says: &[(1, "(AUTO)")],
        },
        Tap {
            entry: "heidenhain-klartext/defaults",
            command: SPEED,
            program: &[
                "CALL LBL 10",
                "TOOL CALL 1 Z S500",
                "L X+0 Y+0 R0 FMAX M99",
                "TOOL CALL 2 Z S3000",
                "M30",
                "LBL 10",
                "CYCL DEF 207 GEW. Q200=2 Q201=-20 Q239=+1.25 Q203=+0 Q204=50",
                "LBL 0",
            ],
            changed: &[(4, "TOOL CALL 2 Z S1500")],
            says: &[(2, "(CYCL DEF 207)")],
        },
        Tap {
            entry: "fanuc-gcode/defaults",
            command: SPEED,
            program: &[
                "O1",
                "S500 M3",
                "G84 X0. Y0. Z-10. R2. F625.",
                "M98 P100",
                "G80",
                "M30",
                "O100",
                "X10.",
                "S400",
                "X20.",
                "M99",
            ],
            changed: &[],
            says: &[(2, "(G84)"), (9, "(G84)")],
        },
        Tap {
            entry: "fanuc-gcode/defaults",
            command: SPEED,
            program: &[
                "O1",
                "S2000",
                "IF[#1EQ1]GOTO10",
                "G84 X0. Y0. Z-10. R2. F625.",
                "GOTO20",
                "N10 G81 X0. Y0. Z-10. R2. F100.",
                "N20 S400",
                "X10.",
                "X20.",
                "G80",
                "M30",
            ],
            changed: &[],
            says: &[(
                7,
                "S400 can be the speed in force when the tapping block on line 8 (G84) runs",
            )],
        },
        Tap {
            entry: "fanuc-gcode/defaults",
            command: SPEED,
            program: &[
                "O1",
                "S500 M3",
                "G84 X0. Y0. Z-10. R2. F625.",
                "/G80",
                "S900",
                "X10.",
                "G80",
                "M30",
            ],
            changed: &[],
            says: &[(5, "S900 can be")],
        },
    ]);
}

/// 840D sl NC programming, EN 2020, p. 527 and 528: the subprogram runs that many times.
#[test]
fn a_call_with_a_count_behind_a_bare_name_is_followed() {
    hold(&[
        Tap {
            entry: "sinumerik-mill/defaults",
            command: SPEED,
            program: &[
                "%_N_MAIN_MPF",
                "S500 M3",
                "TAPSUB P3",
                "S2000 M3",
                "G1 X0 F100",
                "M30",
                "%_N_TAPSUB_SPF",
                "G91 G0 X20",
                "CYCLE84(10,0,2,-20,,0,3,,1.25,0)",
                "M17",
            ],
            changed: &[(4, "S1000 M3")],
            says: &[(2, "tapping block on line 9 (CYCLE84)")],
        },
        Tap {
            entry: "sinumerik-mill/defaults",
            command: SPEED,
            program: &[
                "%_N_MAIN_MPF",
                "S500 M3",
                "N40 TAPSUB P=3",
                "S2000 M3",
                "G1 X0 F100",
                "M30",
                "%_N_TAPSUB_SPF",
                "CYCLE84(10,0,2,-20,,0,3,,1.25,0)",
                "M17",
            ],
            changed: &[(4, "S1000 M3")],
            says: &[(2, "(CYCLE84)")],
        },
    ]);
}

/// TNC 426/430, 340 135-17, p. 253 (cycle 2: the feed is the speed times the pitch), p. 256
/// (cycle 17) and p. 259 (cycle 18: it runs at the speed in force).
#[test]
fn the_old_klartext_taps_are_known() {
    hold(&[
        Tap {
            entry: "heidenhain-klartext/defaults",
            command: SPEED,
            program: &[
                "TOOL CALL 1 Z S500 F300",
                "CYCL DEF 2.0 GEWINDEBOHREN",
                "CYCL DEF 2.1 ABST 3",
                "CYCL DEF 2.2 TIEFE -20",
                "CYCL DEF 2.3 V.ZEIT 0.4",
                "CYCL DEF 2.4 F625",
                "L X+50 Y+20 FMAX M3",
                "L Z+3 FMAX M99",
                "TOOL CALL 2 Z S3000",
                "M30",
            ],
            changed: &[(9, "TOOL CALL 2 Z S1500")],
            says: &[(1, "tapping block on line 2 (CYCL DEF 2)")],
        },
        Tap {
            entry: "heidenhain-klartext/defaults",
            command: FEED,
            program: &[
                "TOOL CALL 1 Z S500 F300",
                "CYCL DEF 2.0 GEWINDEBOHREN",
                "CYCL DEF 2.1 ABST 3",
                "CYCL DEF 2.2 TIEFE -20",
                "CYCL DEF 2.3 V.ZEIT 0.4",
                "CYCL DEF 2.4 F625",
                "L X+50 Y+20 FMAX M3",
                "L Z+3 FMAX M99",
                "TOOL CALL 2 Z S3000",
                "M30",
            ],
            changed: &[(1, "TOOL CALL 1 Z S500 F150")],
            says: &[(6, "")],
        },
        Tap {
            entry: "heidenhain-klartext/defaults",
            command: SPEED,
            program: &[
                "TOOL CALL 1 Z S500",
                "CYCL DEF 17.0 GEW.-BOHREN GS",
                "CYCL DEF 17.1 ABST 2",
                "CYCL DEF 17.2 TIEFE -20",
                "CYCL DEF 17.3 STEIG +1",
                "L X+50 Y+20 FMAX M3",
                "L Z+3 FMAX M99",
                "TOOL CALL 2 Z S3000",
                "M30",
            ],
            changed: &[(8, "TOOL CALL 2 Z S1500")],
            says: &[(1, "(CYCL DEF 17)")],
        },
        Tap {
            entry: "heidenhain-klartext/defaults",
            command: SPEED,
            program: &[
                "TOOL CALL 1 Z S500",
                "CYCL DEF 18.0 GEWINDESCHNEIDEN",
                "CYCL DEF 18.1 TIEFE -20",
                "CYCL DEF 18.2 STEIG +1",
                "L X+50 Y+20 FMAX",
                "L Z+3 FMAX M99",
                "TOOL CALL 2 Z S3000",
                "M30",
            ],
            changed: &[(7, "TOOL CALL 2 Z S1500")],
            says: &[(1, "(CYCL DEF 18)")],
        },
    ]);
}

/// Fanuc 0i-F Plus, B-64694EN, p. 483 to 485: the macro of G66 runs behind every block that moves,
/// not in its own block. 840D sl NC programming, EN 2020, p. 528 to 530, and OSP-P200M,
/// MG33-018-R11, p. 190: MCALL and MODIN do the same.
#[test]
fn a_modal_call_of_an_own_subprogram_runs_at_the_positions() {
    hold(&[
        Tap {
            entry: "fanuc-gcode/defaults",
            command: SPEED,
            program: &[
                "O1",
                "G66 P9010",
                "S500 M3",
                "G0 X10. Y10.",
                "X20.",
                "G67",
                "S2000",
                "G1 X0. F100.",
                "M30",
                "O9010",
                "G84 Z-10. R2. F625.",
                "G80",
                "M99",
            ],
            changed: &[(7, "S1000")],
            says: &[(3, "tapping block on line 11 (G84)")],
        },
        Tap {
            entry: "fanuc-gcode/defaults",
            command: SPEED,
            program: &[
                "O1",
                "S500 M3",
                "G66 P9010",
                "X10.",
                "S300",
                "X20.",
                "G67",
                "M30",
                "O9010",
                "G84 Z-10. R2. F625.",
                "G80",
                "M99",
            ],
            changed: &[],
            says: &[(2, "(G84)"), (5, "(G84)")],
        },
        Tap {
            entry: "fanuc-gcode/defaults",
            command: FEED,
            program: &[
                "O1",
                "S500 M3",
                "G66 P9010",
                "G0 X10. Y10. F625.",
                "X20.",
                "G67",
                "G1 X0. F100.",
                "M30",
                "O9010",
                "G84 Z-10. R2.",
                "G80",
                "M99",
            ],
            changed: &[(7, "G1 X0. F50.")],
            says: &[(4, "(G84)")],
        },
        Tap {
            entry: "sinumerik-mill/defaults",
            command: SPEED,
            program: &[
                "%_N_MAIN_MPF",
                "MCALL TAPSUB",
                "S500 M3",
                "G0 X10 Y10",
                "X20",
                "MCALL",
                "S2000 M3",
                "G1 X0 F100",
                "M30",
                "%_N_TAPSUB_SPF",
                "CYCLE84(10,0,2,-20,,0,3,,1.25,0)",
                "M17",
            ],
            changed: &[(7, "S1000 M3")],
            says: &[(3, "(CYCLE84)")],
        },
        Tap {
            entry: "okuma-osp-mill/defaults",
            command: SPEED,
            program: &[
                "O1",
                "MODIN OTAP",
                "S500 M3",
                "G0 X10 Y10",
                "X20",
                "MODOUT",
                "S2000",
                "G1 X0 F100",
                "M02",
                "OTAP",
                "G84 Z-10 R2 F625",
                "G80",
                "RTS",
            ],
            changed: &[(7, "S1000")],
            says: &[(3, "(G84)")],
        },
    ]);
}

/// The master spindle at the tap depends on the way there: where two ways disagree, both speeds
/// are left.
#[test]
fn the_master_spindle_is_followed_along_the_ways() {
    hold(&[
        Tap {
            entry: "sinumerik/defaults",
            command: SPEED,
            program: &[
                "S500 M3",
                "SETMS(1)",
                "IF R1==1",
                "S600 M3",
                "ENDIF",
                "CYCLE84(10,0,2,-20,,0,3,,1.25,0)",
                "M30",
            ],
            changed: &[],
            says: &[(1, "(CYCLE84)"), (4, "(CYCLE84)")],
        },
        Tap {
            entry: "sinumerik/defaults",
            command: SPEED,
            program: &[
                "S500 M3",
                "IF R1==1",
                "SETMS(2)",
                "S1000 M3",
                "ENDIF",
                "CYCLE84(10,0,2,-20,,0,3,,1.25,0)",
                "M30",
            ],
            changed: &[],
            says: &[(1, "(CYCLE84)"), (4, "drives spindle 2")],
        },
        Tap {
            entry: "sinumerik/defaults",
            command: SPEED,
            program: &[
                "%_N_MAIN_MPF",
                "S500 M3",
                "TAPSUB",
                "SETMS(2)",
                "S1000 M3",
                "G1 X0 F0.2",
                "M30",
                "%_N_TAPSUB_SPF",
                "CYCLE84(10,0,2,-20,,0,3,,1.25,0)",
                "M17",
            ],
            changed: &[],
            says: &[(2, "(CYCLE84)")],
        },
        // One subprogram taps on both spindles: the turning speeds in front are ordinary ones.
        Tap {
            entry: "sinumerik/defaults",
            command: SPEED,
            program: &[
                "%_N_MAIN_MPF",
                "S3000 M3",
                "G1 X0 F0.2",
                "S500 M3",
                "TAPSUB",
                "S2000 M3",
                "G1 X0",
                "SETMS(2)",
                "S800 M3",
                "TAPSUB",
                "M30",
                "%_N_TAPSUB_SPF",
                "CYCLE84(10,0,2,-20,,0,3,,1.25,0)",
                "M17",
            ],
            changed: &[(2, "S1500 M3"), (6, "S1000 M3")],
            says: &[(4, "(CYCLE84)"), (9, "drives spindle 2")],
        },
        Tap {
            entry: "sinumerik/defaults",
            command: SPEED,
            program: &[
                "SETMS(1)",
                "S600 M3",
                "IF R1==1",
                "SETMS",
                "ENDIF",
                "S900 M3",
                "S500 M3",
                "CYCLE84(10,0,2,-20,,0,3,,1.25,0)",
                "M30",
            ],
            changed: &[(2, "S300 M3"), (6, "S450 M3")],
            says: &[(7, "(CYCLE84)")],
        },
        // The program names spindle 1 and gives it no speed: `S2=` is not the tap's.
        Tap {
            entry: "sinumerik/defaults",
            command: SPEED,
            program: &[
                "S500 M3",
                "SETMS(1)",
                "S2=1000 M2=3",
                "CYCLE84(10,0,2,-20,,0,3,,1.25,0)",
                "M30",
            ],
            changed: &[],
            says: &[(1, "(CYCLE84)"), (3, "the speed of spindle 2")],
        },
    ]);
}

/// Nobody knows where a computed jump or call goes, and a tap can stand behind a call there.
#[test]
fn a_computed_jump_or_call_reaches_a_tap_behind_a_call() {
    hold(&[
        Tap {
            entry: "fanuc-gcode/defaults",
            command: SPEED,
            program: &[
                "O1",
                "S500 M3",
                "GOTO#1",
                "N10 S2000 M3",
                "G1 X10. F300.",
                "N20 M98 P100",
                "M30",
                "O100",
                "G84 X0. Y0. Z-10. R2. F625.",
                "G80",
                "M99",
            ],
            changed: &[],
            says: &[(2, "GOTO"), (4, "(G84)")],
        },
        Tap {
            entry: "fanuc-gcode/defaults",
            command: SPEED,
            program: &[
                "O1",
                "S2000 M3",
                "M98 P#1",
                "G84 X0. Y0. Z-10. R2. F625.",
                "G80",
                "M30",
                "O100",
                "S500 M3",
                "M99",
            ],
            changed: &[],
            says: &[(2, "line"), (8, "line")],
        },
        // 840D sl NC programming, EN 2020, p. 530 and 531: the name is in a variable or put together.
        Tap {
            entry: "sinumerik-mill/defaults",
            command: SPEED,
            program: &[
                "%_N_MAIN_MPF",
                "DEF STRING[20] NAME1",
                "S500 M3",
                "CALL NAME1",
                "S2000 M3",
                "G1 X0 F100",
                "M30",
                "%_N_TAPSUB_SPF",
                "CYCLE84(10,0,2,-20,,0,3,,1.25,0)",
                "M17",
            ],
            changed: &[(5, "S1000 M3")],
            says: &[(3, "on line 4")],
        },
        Tap {
            entry: "sinumerik-mill/defaults",
            command: SPEED,
            program: &[
                "%_N_MAIN_MPF",
                "S500 M3",
                "CALL (\"TAP\"<<\"SUB\")",
                "S2000 M3",
                "G1 X0 F100",
                "M30",
                "%_N_TAPSUB_SPF",
                "CYCLE84(10,0,2,-20,,0,3,,1.25,0)",
                "M17",
            ],
            changed: &[(4, "S1000 M3")],
            says: &[(2, "on line 3")],
        },
    ]);
}

/// A part with two returns comes back with the speed of either.
#[test]
fn every_return_of_a_local_subprogram_counts() {
    hold(&[
        Tap {
            entry: "haas/defaults",
            command: SPEED,
            program: &[
                "O1",
                "M97 P100",
                "G84 X0. Y0. Z-10. R2. F625.",
                "G80",
                "M30",
                "N100 IF[#1EQ1]GOTO110",
                "S500 M3",
                "M99",
                "N110 S600 M3",
                "M99",
            ],
            changed: &[],
            says: &[(7, "(G84)"), (9, "(G84)")],
        },
        // With a space, `M 99` is the same word.
        Tap {
            entry: "fanuc-gcode/defaults",
            command: SPEED,
            program: &[
                "O1",
                "M98 P100",
                "G84 X0. Y0. Z-10. R2. F625.",
                "G80",
                "M30",
                "O100",
                "S500 M3",
                "M 99",
                "S2000",
                "M99",
            ],
            changed: &[(9, "S1000")],
            says: &[(7, "(G84)")],
        },
    ]);
}

/// 840D sl NC programming, EN 2020, p. 470 to 472 (REPEATB), 531 and 532 (CALL BLOCK) and 513 to
/// 515 (RET with a target).
#[test]
fn a_block_that_the_program_runs_again_is_followed() {
    hold(&[
        Tap {
            entry: "sinumerik-mill/defaults",
            command: SPEED,
            program: &[
                "TSPEED: S500 M3",
                "G1 X0 F100",
                "S2000 M3",
                "G1 X10 F300",
                "REPEATB TSPEED",
                "CYCLE84(10,0,2,-20,,0,3,,1.25,0)",
                "M30",
            ],
            changed: &[(3, "S1000 M3")],
            says: &[(1, "(CYCLE84)")],
        },
        Tap {
            entry: "sinumerik-mill/defaults",
            command: SPEED,
            program: &[
                "S500 M3",
                "CALL BLOCK LAB1 TO LAB2",
                "S2000 M3",
                "G1 X0 F100",
                "GOTOF ENDE",
                "LAB1:",
                "G0 X0",
                "CYCLE84(10,0,2,-20,,0,3,,1.25,0)",
                "LAB2:",
                "ENDE: M30",
            ],
            changed: &[(3, "S1000 M3")],
            says: &[(1, "(CYCLE84)")],
        },
        Tap {
            entry: "sinumerik-mill/defaults",
            command: SPEED,
            program: &[
                "%_N_MAIN_MPF",
                "S500 M3",
                "SUBA",
                "S2000 M3",
                "G1 X0 F100",
                "LAB9:",
                "CYCLE84(10,0,2,-20,,0,3,,1.25,0)",
                "M30",
                "%_N_SUBA_SPF",
                "G0 X100",
                "RET(\"LAB9\")",
            ],
            changed: &[],
            says: &[(2, "(CYCLE84)"), (4, "(CYCLE84)")],
        },
        // Fanuc 0i-F Plus, B-64694EN, p. 277: M99 in a main program starts it again.
        Tap {
            entry: "fanuc-gcode/defaults",
            command: SPEED,
            program: &[
                "O1",
                "N10 G0 X0. Y0.",
                "G84 X0. Y0. Z-10. R2. F625.",
                "G80",
                "S500 M3",
                "M99",
            ],
            changed: &[],
            says: &[(5, "(G84)")],
        },
    ]);
}

/// A header kept in a comment, a call by the full name, and a slash inside a block, behind which
/// the control can leave out the rest (Fanuc 16i/18i-MB, B-63534EN-02, p. 202).
#[test]
fn other_ways_to_write_a_program_name_or_a_skip() {
    hold(&[
        Tap {
            entry: "sinumerik-mill/defaults",
            command: SPEED,
            program: &[
                "%_N_MAIN_MPF",
                "S500 M3",
                "TAPSUB",
                "S2000 M3",
                "G1 X0 F100",
                "M30",
                ";%_N_TAPSUB_SPF",
                "CYCLE84(10,0,2,-20,,0,3,,1.25,0)",
                "M17",
            ],
            changed: &[(4, "S1000 M3")],
            says: &[(2, "(CYCLE84)")],
        },
        Tap {
            entry: "sinumerik-mill/defaults",
            command: SPEED,
            program: &[
                "%_N_MAIN_MPF",
                "S500 M3",
                "CALL \"/_N_SPF_DIR/_N_TAPSUB_SPF\"",
                "S2000 M3",
                "G1 X0 F100",
                "M30",
                "%_N_TAPSUB_SPF",
                "CYCLE84(10,0,2,-20,,0,3,,1.25,0)",
                "M17",
            ],
            changed: &[(4, "S1000 M3")],
            says: &[(2, "(CYCLE84)")],
        },
        Tap {
            entry: "fanuc-gcode/defaults",
            command: SPEED,
            program: &[
                "O1",
                "S500 M3 /S900",
                "G84 X0. Z-10. R2. F625.",
                "G80",
                "M30",
            ],
            changed: &[],
            says: &[(2, "S500"), (2, "S900")],
        },
    ]);
}

/// Far deeper than any control nests: the search for the taps must not use the stack for it.
#[test]
fn thousands_of_nested_subprograms_are_read() {
    let deep = 20_000;
    let dialect = dialect("fanuc-gcode/defaults");
    let nested = |first: &str, last: &str, main: &[&str]| {
        let mut lines = lines_of(main);
        for program in 2..deep + 2 {
            lines.push(format!("O{program}"));
            lines.push(first.replace('?', &(program + 1).to_string()));
            lines.push("M99".to_string());
        }
        lines.push(format!("O{}", deep + 2));
        lines.push(last.to_string());
        lines.push("M99".to_string());
        lines
    };
    let tap = "G84 X0. Z-10. R2. F625.";
    let down = nested("M98 P?", tap, &["O1", "S500 M3", "M98 P2", "M30"]);
    let up = nested("M98 P?", "S500 M3", &["O1", "M98 P2", tap, "G80", "M30"]);
    for program in [down, up] {
        let (lines, message, found) =
            run(SPEED, &dialect, &half(), &program, None).expect("the program is read");
        assert_eq!(lines, program, "{message}");
        assert_eq!(found.len(), 1, "{found:?}");
    }
}

/// The part in the ISO dialect is not read, and so is what stands below it: a call or a jump that
/// is not found above can lead there.
#[test]
fn a_call_or_a_jump_into_the_part_that_is_not_read_is_left() {
    let dialect = dialect("sinumerik-mill/defaults");
    let tap = "CYCLE84(10,0,2,-20,,0,3,,1.25,0)";
    let call = [
        "%_N_MAIN_MPF",
        "S500 M3",
        "TAPSUB",
        "S600 M3",
        "G1 X0 F100",
        "G291",
        "G0 X10",
        "G290",
        "M30",
        "%_N_TAPSUB_SPF",
        tap,
        "M17",
    ];
    let jump = [
        "%_N_MAIN_MPF",
        "S500 M3",
        "IF R1==1 GOTOF L9",
        "S600 M3",
        "G1 X0 F100",
        "G291",
        "G0 X10",
        "G290",
        "L9:",
        tap,
        "M30",
    ];
    for program in [&call[..], &jump[..]] {
        let program = lines_of(program);
        let (lines, message, found) =
            run(SPEED, &dialect, &half(), &program, Some((1, 5))).expect("the lines above run");
        assert_eq!(lines, program[..5], "{message}");
        let named =
            |line: i64, text: &str| found.iter().any(|(at, m)| *at == line && m.contains(text));
        assert!(named(2, "line 3") && named(4, "G291"), "{found:?}");
    }
}

/// Fanuc 0i-F Plus, B-64694EN, p. 277 (`M98 P51002` calls O1002 five times) and p. 484 (`L` of `G66`);
/// 840D sl NC programming, EN 2020, p. 527 and 528; OSP-P200M, MG33-018-R11, p. 188 and 190: a count runs
/// the whole program again, so the speed or the feed at its end is the tap's in the next pass.
#[test]
fn the_end_of_a_pass_of_a_counted_call_leads_to_the_next_pass() {
    hold(&[
        Tap {
            entry: "fanuc-gcode/defaults",
            command: SPEED,
            program: &[
                "O1",
                "S500 M3",
                "M98 P100 L3",
                "M30",
                "O100",
                "G84 X0. Y0. Z-10. R2. F625.",
                "G80",
                "S3000 M3",
                "G81 X0. Y0. Z-10. R2. F300.",
                "G80",
                "S400 M3",
                "M99",
            ],
            changed: &[(8, "S1500 M3")],
            says: &[
                (2, "(G84)"),
                (
                    11,
                    "can be the speed in force when the tapping block on line 6 (G84)",
                ),
            ],
        },
        Tap {
            entry: "fanuc-gcode/defaults",
            command: SPEED,
            program: &[
                "O1",
                "S500 M3",
                "M98 P30100",
                "M30",
                "O100",
                "G84 X0. Y0. Z-10. R2. F625.",
                "G80",
                "S3000 M3",
                "G81 X0. Y0. Z-10. R2. F300.",
                "G80",
                "S400 M3",
                "M99",
            ],
            changed: &[(8, "S1500 M3")],
            says: &[
                (2, "(G84)"),
                (
                    11,
                    "can be the speed in force when the tapping block on line 6 (G84)",
                ),
            ],
        },
        Tap {
            entry: "fanuc-gcode/defaults",
            command: SPEED,
            program: &[
                "O1",
                "S500 M3",
                "M98 P100 K3",
                "M30",
                "O100",
                "G84 X0. Y0. Z-10. R2. F625.",
                "G80",
                "S3000 M3",
                "G81 X0. Y0. Z-10. R2. F300.",
                "G80",
                "S400 M3",
                "M99",
            ],
            changed: &[(8, "S1500 M3")],
            says: &[
                (2, "(G84)"),
                (
                    11,
                    "can be the speed in force when the tapping block on line 6 (G84)",
                ),
            ],
        },
        Tap {
            entry: "fanuc-gcode/defaults",
            command: SPEED,
            program: &[
                "O1",
                "S500 M3",
                "G65 P100 L3",
                "M30",
                "O100",
                "G84 X0. Y0. Z-10. R2. F625.",
                "G80",
                "S3000 M3",
                "G81 X0. Y0. Z-10. R2. F300.",
                "G80",
                "S400 M3",
                "M99",
            ],
            changed: &[(8, "S1500 M3")],
            says: &[
                (2, "(G84)"),
                (
                    11,
                    "can be the speed in force when the tapping block on line 6 (G84)",
                ),
            ],
        },
        Tap {
            entry: "fanuc-gcode/defaults",
            command: SPEED,
            program: &[
                "O1",
                "S500 M3",
                "M98 P100 L#1",
                "M30",
                "O100",
                "G84 X0. Y0. Z-10. R2. F625.",
                "G80",
                "S3000 M3",
                "G81 X0. Y0. Z-10. R2. F300.",
                "G80",
                "S400 M3",
                "M99",
            ],
            changed: &[(8, "S1500 M3")],
            says: &[
                (2, "(G84)"),
                (
                    11,
                    "can be the speed in force when the tapping block on line 6 (G84)",
                ),
            ],
        },
        Tap {
            entry: "fanuc-gcode/defaults",
            command: SPEED,
            program: &[
                "O1",
                "S500 M3",
                "M98 P100 L1",
                "M30",
                "O100",
                "G84 X0. Y0. Z-10. R2. F625.",
                "G80",
                "S3000 M3",
                "G81 X0. Y0. Z-10. R2. F300.",
                "G80",
                "S400 M3",
                "M99",
            ],
            changed: &[(8, "S1500 M3"), (11, "S200 M3")],
            says: &[(2, "(G84)")],
        },
        Tap {
            entry: "fanuc-gcode/defaults",
            command: SPEED,
            program: &[
                "O1",
                "S500 M3",
                "G65 P100 K3.",
                "M30",
                "O100",
                "G84 X0. Y0. Z-10. R2. F625.",
                "G80",
                "S3000 M3",
                "G81 X0. Y0. Z-10. R2. F300.",
                "G80",
                "S400 M3",
                "M99",
            ],
            changed: &[(8, "S1500 M3"), (11, "S200 M3")],
            says: &[(2, "(G84)")],
        },
        Tap {
            entry: "haas/defaults",
            command: SPEED,
            program: &[
                "O1",
                "S500 M3",
                "M97 P100 L3",
                "M30",
                "N100 G0 X0.",
                "G84 X0. Y0. Z-10. R2. F625.",
                "G80",
                "S3000 M3",
                "G81 X0. Y0. Z-10. R2. F300.",
                "G80",
                "S400 M3",
                "M99",
            ],
            changed: &[(8, "S1500 M3")],
            says: &[
                (2, "(G84)"),
                (
                    11,
                    "can be the speed in force when the tapping block on line 6 (G84)",
                ),
            ],
        },
        Tap {
            entry: "fanuc-lathe/defaults",
            command: SPEED,
            program: &[
                "O1",
                "G97 S500 M3",
                "M98 P30100",
                "M30",
                "O100",
                "G84 Z-10. R2. F1.25",
                "G80",
                "S400 M3",
                "M99",
            ],
            changed: &[],
            says: &[(2, "(G84)"), (8, "(G84)")],
        },
        Tap {
            entry: "fanuc-gcode/defaults",
            command: FEED,
            program: &[
                "O1",
                "S500 M3",
                "G1 Z5. F625.",
                "M98 P100 L3",
                "M30",
                "O100",
                "G84 X0. Y0. Z-10. R2.",
                "G80",
                "G1 X9. F300.",
                "G1 Z5. F2000.",
                "M99",
            ],
            changed: &[(9, "G1 X9. F150.")],
            says: &[(3, "(G84)"), (10, "(G84)")],
        },
        Tap {
            entry: "fanuc-gcode/defaults",
            command: SPEED,
            program: &[
                "O1",
                "S500 M3",
                "G66 P100 L2",
                "X10.",
                "G67",
                "M30",
                "O100",
                "G84 Z-10. R2. F625.",
                "G80",
                "S400 M3",
                "M99",
            ],
            changed: &[],
            says: &[(2, "(G84)"), (10, "(G84)")],
        },
        Tap {
            entry: "sinumerik-mill/defaults",
            command: SPEED,
            program: &[
                "GOTOF MAINPART",
                "LABA:",
                "CYCLE84(10,0,2,-20,,0,3,,1.25,0)",
                "S500 M3",
                "LABB:",
                "G0 X1",
                "MAINPART:",
                "S900 M3",
                "REPEAT LABA LABB P3",
                "M30",
            ],
            changed: &[],
            says: &[(4, "(CYCLE84)"), (8, "(CYCLE84)")],
        },
        Tap {
            entry: "sinumerik-mill/defaults",
            command: SPEED,
            program: &[
                "GOTOF MAINPART",
                "LABA:",
                "CYCLE84(10,0,2,-20,,0,3,,1.25,0)",
                "S500 M3",
                "LABB:",
                "G0 X1",
                "MAINPART:",
                "S900 M3",
                "CALL BLOCK LABA TO LABB P3",
                "M30",
            ],
            changed: &[],
            says: &[(4, "(CYCLE84)"), (8, "(CYCLE84)")],
        },
        Tap {
            entry: "sinumerik-mill/defaults",
            command: SPEED,
            program: &[
                "%_N_MAIN_MPF",
                "S500 M3",
                "TAPSUB P3",
                "M30",
                "%_N_TAPSUB_SPF",
                "CYCLE84(10,0,2,-20,,0,3,,1.25,0)",
                "S3000 M3",
                "G1 X0 F100",
                "S400 M3",
                "M17",
            ],
            changed: &[(7, "S1500 M3")],
            says: &[(2, "(CYCLE84)"), (9, "(CYCLE84)")],
        },
        Tap {
            entry: "sinumerik-mill/defaults",
            command: SPEED,
            program: &[
                "%_N_MAIN_MPF",
                "S500 M3",
                "CALL \"TAPSUB\" P3",
                "M30",
                "%_N_TAPSUB_SPF",
                "CYCLE84(10,0,2,-20,,0,3,,1.25,0)",
                "S3000 M3",
                "G1 X0 F100",
                "S400 M3",
                "M17",
            ],
            changed: &[(7, "S1500 M3")],
            says: &[(2, "(CYCLE84)"), (9, "(CYCLE84)")],
        },
        Tap {
            entry: "sinumerik-mill/defaults",
            command: SPEED,
            program: &[
                "%_N_MAIN_MPF",
                "S500 M3",
                "L100 P3",
                "M30",
                "%_N_L100_SPF",
                "CYCLE84(10,0,2,-20,,0,3,,1.25,0)",
                "S3000 M3",
                "G1 X0 F100",
                "S400 M3",
                "M17",
            ],
            changed: &[(7, "S1500 M3")],
            says: &[(2, "(CYCLE84)"), (9, "(CYCLE84)")],
        },
        Tap {
            entry: "sinumerik/defaults",
            command: SPEED,
            program: &[
                "%_N_MAIN_MPF",
                "S500 M3",
                "TAPSUB P3",
                "M30",
                "%_N_TAPSUB_SPF",
                "CYCLE84(10,0,2,-20,,0,3,,1.25,0)",
                "S3000 M3",
                "G1 X0 F100",
                "S400 M3",
                "M17",
            ],
            changed: &[(7, "S1500 M3")],
            says: &[(2, "(CYCLE84)"), (9, "(CYCLE84)")],
        },
        Tap {
            entry: "sinumerik-mill/defaults",
            command: SPEED,
            program: &[
                "%_N_MAIN_MPF",
                "S500 M3",
                "TAPSUB P=R1",
                "M30",
                "%_N_TAPSUB_SPF",
                "CYCLE84(10,0,2,-20,,0,3,,1.25,0)",
                "S3000 M3",
                "G1 X0 F100",
                "S400 M3",
                "M17",
            ],
            changed: &[(7, "S1500 M3")],
            says: &[(2, "(CYCLE84)"), (9, "(CYCLE84)")],
        },
        Tap {
            entry: "okuma-osp-mill/defaults",
            command: SPEED,
            program: &[
                "O1",
                "S500 M3",
                "CALL O100 Q3",
                "M02",
                "O100",
                "G84 X0 Y0 Z-10 R2 F625",
                "G80",
                "S400 M3",
                "RTS",
            ],
            changed: &[],
            says: &[(2, "(G84)"), (8, "(G84)")],
        },
        Tap {
            entry: "okuma-osp/defaults",
            command: SPEED,
            program: &[
                "O1",
                "G97 S500 M3",
                "CALL O100 Q3",
                "M02",
                "O100",
                "G77 X0 Z-10 K5 F1.25",
                "S400 M3",
                "RTS",
            ],
            changed: &[],
            says: &[(2, "(G77)"), (7, "(G77)")],
        },
        Tap {
            entry: "heidenhain-klartext/defaults",
            command: SPEED,
            program: &[
                "TOOL CALL 1 Z S500",
                "CYCL DEF 207 GEW. Q200=2 Q201=-20 Q239=+1.25 Q203=+0 Q204=50",
                "CALL LBL 1 REP 2",
                "M30",
                "LBL 1",
                "L X+0 Y+0 R0 FMAX M99",
                "TOOL CALL 1 Z S400",
                "LBL 0",
            ],
            changed: &[],
            says: &[(1, "(CYCL DEF 207)"), (7, "(CYCL DEF 207)")],
        },
    ]);
}

/// 840D sl NC programming, EN 2020, p. 497: `PROC NAME(REAL X)` is the first line of a subprogram with
/// parameters, no call of it.
#[test]
fn a_proc_line_with_parameters_heads_its_program() {
    hold(&[
        Tap {
            entry: "sinumerik-mill/defaults",
            command: SPEED,
            program: &[
                "%_N_MAIN_MPF",
                "S500 M3",
                "TAPSUB(20)",
                "S2000 M3",
                "G1 X0 F100",
                "M30",
                "%_N_TAPSUB_SPF",
                "PROC TAPSUB(REAL _TIEFE)",
                "CYCLE84(10,0,2,-20,,0,3,,1.25,0)",
                "M17",
            ],
            changed: &[(4, "S1000 M3")],
            says: &[(2, "(CYCLE84)")],
        },
        Tap {
            entry: "sinumerik-mill/defaults",
            command: SPEED,
            program: &[
                "%_N_MAIN_MPF",
                "S500 M3",
                "TAPSUB(20)",
                "S2000 M3",
                "G1 X0 F100",
                "M30",
                "PROC TAPSUB(REAL _TIEFE) SAVE DISPLOF",
                "CYCLE84(10,0,2,-20,,0,3,,1.25,0)",
                "M17",
            ],
            changed: &[(4, "S1000 M3")],
            says: &[(2, "(CYCLE84)")],
        },
        Tap {
            entry: "sinumerik-mill/defaults",
            command: SPEED,
            program: &[
                "%_N_MAIN_MPF",
                "S500 M3",
                "L100",
                "S2000 M3",
                "G1 X0 F100",
                "M30",
                "PROC L100",
                "CYCLE84(10,0,2,-20,,0,3,,1.25,0)",
                "M17",
            ],
            changed: &[(4, "S1000 M3")],
            says: &[(2, "(CYCLE84)")],
        },
        Tap {
            entry: "sinumerik/defaults",
            command: SPEED,
            program: &[
                "%_N_MAIN_MPF",
                "S500 M3",
                "TAPSUB(20)",
                "S2000 M3",
                "G1 X0 F100",
                "M30",
                "%_N_TAPSUB_SPF",
                "PROC TAPSUB(REAL _TIEFE)",
                "CYCLE84(10,0,2,-20,,0,3,,1.25,0)",
                "M17",
            ],
            changed: &[(4, "S1000 M3")],
            says: &[(2, "(CYCLE84)")],
        },
        Tap {
            entry: "sinumerik-mill/defaults",
            command: SPEED,
            program: &[
                "%_N_MAIN_MPF",
                "S500 M3",
                "WZW(3)",
                "CYCLE84(10,0,2,-20,,0,3,,1.25,0)",
                "M30",
                "%_N_WZW_SPF",
                "PROC WZW(INT _T)",
                "G1 X0 F100",
                "M17",
            ],
            changed: &[],
            says: &[(2, "(CYCLE84)")],
        },
        Tap {
            entry: "sinumerik-mill/defaults",
            command: SPEED,
            program: &[
                "S500 M3",
                "EXTERN WZW(INT)",
                "CYCLE84(10,0,2,-20,,0,3,,1.25,0)",
                "M30",
            ],
            changed: &[],
            says: &[(1, "(CYCLE84)")],
        },
        Tap {
            entry: "sinumerik-mill/defaults",
            command: FEED,
            program: &[
                "%_N_MAIN_MPF",
                "S500 M3",
                "G1 X0 F625",
                "WZW(3)",
                "CYCLE840(10,0,2,-20,,0,4,3,0,,,)",
                "M30",
                "%_N_WZW_SPF",
                "PROC WZW(INT _T)",
                "G0 X9",
                "M17",
            ],
            changed: &[],
            says: &[(3, "when CYCLE840 runs on line 5")],
        },
    ]);
}

/// TNC 320 cycles, NC-SW 340551-04, p. 159 (cycle 220), TNC 426/430, 340 135-17, p. 309 (cycle 221) and
/// TNC 640 cycles, NC-SW 34059x-10, p. 260 (cycle 224) and p. 262 (two patterns after one definition): the
/// pattern runs the machining cycle defined last by itself, without `CYCL CALL` or `M99`.
#[test]
fn a_pattern_cycle_runs_the_tap_defined_before_it() {
    hold(&[
        Tap {
            entry: "heidenhain-klartext/defaults",
            command: SPEED,
            program: &["TOOL CALL 1 Z S500", "CYCL DEF 207 GEW. Q200=2 Q201=-20 Q239=+1.25 Q203=+0 Q204=50", "CYCL DEF 220 KREIS Q216=+50 Q217=+50 Q244=80 Q245=+0 Q246=+360 Q247=+0 Q241=8 Q200=2 Q203=+0 Q204=50 Q301=1 Q365=0", "TOOL CALL 2 Z S900", "L X+0 Y+0 R0 FMAX M3", "M30"],
            changed: &[(4, "TOOL CALL 2 Z S450")],
            says: &[(1, "(CYCL DEF 207)")],
        },
        Tap {
            entry: "heidenhain-klartext/defaults",
            command: SPEED,
            program: &["TOOL CALL 1 Z S500", "CYCL DEF 207 GEW. Q200=2 Q201=-20 Q239=+1.25 Q203=+0 Q204=50", "CYCL DEF 221 LINIEN Q225=+15 Q226=+15 Q237=+10 Q238=+8 Q242=6 Q243=4 Q224=+15 Q200=2 Q203=+30 Q204=50 Q301=1", "TOOL CALL 2 Z S900", "L X+0 Y+0 R0 FMAX M3", "M30"],
            changed: &[(4, "TOOL CALL 2 Z S450")],
            says: &[(1, "(CYCL DEF 207)")],
        },
        Tap {
            entry: "heidenhain-klartext/defaults",
            command: SPEED,
            program: &["TOOL CALL 1 Z S500", "CYCL DEF 207 GEW. Q200=2 Q201=-20 Q239=+1.25 Q203=+0 Q204=50", "CYCL DEF 224 MUSTER DATAMATRIX CODE Q225=+0 Q226=+0 QS501=\"ABC\" Q458=+1 Q459=+1 Q224=+0 Q200=+2 Q203=+0 Q204=50", "TOOL CALL 2 Z S900", "L X+0 Y+0 R0 FMAX M3", "M30"],
            changed: &[(4, "TOOL CALL 2 Z S450")],
            says: &[(1, "(CYCL DEF 207)")],
        },
        Tap {
            entry: "heidenhain-klartext/defaults",
            command: SPEED,
            program: &["TOOL CALL 1 Z S500", "CYCL DEF 209 GEW. Q200=2 Q201=-20 Q239=+1.25 Q203=+0 Q204=50 Q257=5 Q256=0.2 Q336=0", "CYCL DEF 220 KREIS Q216=+50 Q217=+50 Q244=80 Q245=+0 Q246=+360 Q247=+0 Q241=8 Q200=2 Q203=+0 Q204=50 Q301=1 Q365=0", "TOOL CALL 2 Z S900", "L X+0 Y+0 R0 FMAX M3", "M30"],
            changed: &[(4, "TOOL CALL 2 Z S450")],
            says: &[(1, "(CYCL DEF 209)")],
        },
        Tap {
            entry: "heidenhain-klartext/defaults",
            command: SPEED,
            program: &["TOOL CALL 1 Z S500", "CYCL DEF 207 GEW. Q200=2 Q201=-20 Q239=+1.25 Q203=+0 Q204=50", "CYCL DEF 220 KREIS Q216=+50 Q217=+50 Q244=80 Q245=+0 Q246=+360 Q247=+0 Q241=8 Q200=2 Q203=+0 Q204=50 Q301=1 Q365=0", "TOOL CALL 1 Z S400", "CYCL DEF 221 LINIEN Q225=+15 Q226=+15 Q237=+10 Q238=+8 Q242=6 Q243=4 Q224=+15 Q200=2 Q203=+30 Q204=50 Q301=1", "TOOL CALL 2 Z S900", "CYCL DEF 200 BOHREN Q200=2 Q201=-20 Q206=150 Q202=5 Q210=0 Q203=+0 Q204=50 Q211=0", "CYCL DEF 220 KREIS Q216=+50 Q217=+50 Q244=80 Q245=+0 Q246=+360 Q247=+0 Q241=8 Q200=2 Q203=+0 Q204=50 Q301=1 Q365=0", "M30"],
            changed: &[(6, "TOOL CALL 2 Z S450")],
            says: &[(1, "(CYCL DEF 207)"), (4, "(CYCL DEF 207)")],
        },
        Tap {
            entry: "heidenhain-klartext/defaults",
            command: FEED,
            program: &["TOOL CALL 1 Z S500 F625", "CYCL DEF 206 GEW. Q200=2 Q201=-20 Q206=AUTO Q211=0 Q203=+0 Q204=50", "CYCL DEF 220 KREIS Q216=+50 Q217=+50 Q244=80 Q245=+0 Q246=+360 Q247=+0 Q241=8 Q200=2 Q203=+0 Q204=50 Q301=1 Q365=0", "TOOL CALL 2 Z S900 F300", "L X+0 Y+0 R0 F AUTO", "M30"],
            changed: &[(4, "TOOL CALL 2 Z S900 F150")],
            says: &[(1, "tapping cycle CYCL DEF 206 on line 2")],
        },
        Tap {
            entry: "heidenhain-klartext/defaults",
            command: ARITHMETIC,
            program: &["TOOL CALL 1 Z S500 F625", "CYCL DEF 206 GEW. Q200=2 Q201=-20 Q206=AUTO Q211=0 Q203=+0 Q204=50", "CYCL DEF 221 LINIEN Q225=+15 Q226=+15 Q237=+10 Q238=+8 Q242=6 Q243=4 Q224=+15 Q200=2 Q203=+30 Q204=50 Q301=1", "TOOL CALL 2 Z S900 F300", "L X+0 Y+0 R0 F AUTO", "M30"],
            changed: &[(4, "TOOL CALL 2 Z S900 F150")],
            says: &[],
        },
        Tap {
            entry: "heidenhain-klartext/defaults",
            command: SPEED,
            program: &["TOOL CALL 1 Z S500", "CYCL DEF 207 GEW. Q200=2 Q201=-20 Q239=+1.25 Q203=+0 Q204=50", "CYCL DEF 7.0 NULLPUNKT", "CYCL DEF 7.1 X+10", "TOOL CALL 2 Z S900", "CYCL DEF 220 KREIS Q216=+50 Q217=+50 Q244=80 Q245=+0 Q246=+360 Q247=+0 Q241=8 Q200=2 Q203=+0 Q204=50 Q301=1 Q365=0", "M30"],
            changed: &[(1, "TOOL CALL 1 Z S250")],
            says: &[(5, "(CYCL DEF 207)")],
        },
        Tap {
            entry: "heidenhain-iso/defaults",
            command: SPEED,
            program: &["%P G71 *", "N10 T1 G17 S500 *", "N20 G207 Q200=2 Q201=-20 Q239=+1.25 Q203=+0 Q204=50 *", "N30 G224 Q225=+0 Q226=+0 QS501=\"ABC\" Q458=+1 Q459=+1 Q224=+0 Q200=+2 Q203=+0 Q204=50 *", "N40 T2 G17 S900 *", "N50 G00 X+0 Y+0 *", "N60 M30 *", "N99999999 %P G71 *"],
            changed: &[(5, "N40 T2 G17 S450 *")],
            says: &[(2, "(G207)")],
        },
    ]);
}

/// 840D sl NC programming, EN 2020, p. 528: MCALL works across the program levels. For G66 and MODIN the
/// manuals want the end of the call in the program that begins it (0i-F Plus, B-64694EN, p. 484; OSP-P200M,
/// MG33-018-R11, p. 190) and do not say what holds without one: the speed is left and listed.
#[test]
fn a_modal_call_begun_in_a_subprogram_goes_on_behind_its_return() {
    hold(&[
        Tap {
            entry: "sinumerik-mill/defaults",
            command: SPEED,
            program: &[
                "%_N_MAIN_MPF",
                "S900 M3",
                "TAPEIN",
                "S500 M3",
                "X30",
                "MCALL",
                "S800",
                "G1 X0 F100",
                "M30",
                "%_N_TAPEIN_SPF",
                "MCALL TAPSUB",
                "M17",
                "%_N_TAPSUB_SPF",
                "CYCLE84(10,0,2,-20,,0,3,,1.25,0)",
                "M17",
            ],
            changed: &[(2, "S450 M3"), (7, "S400")],
            says: &[(
                4,
                "can be the speed in force when the tapping block on line 14 (CYCLE84)",
            )],
        },
        Tap {
            entry: "fanuc-gcode/defaults",
            command: SPEED,
            program: &[
                "O1",
                "S900 M3",
                "M98 P2",
                "S500 M3",
                "X30.",
                "G67",
                "S800",
                "G1 X0. F100.",
                "M30",
                "O2",
                "G66 P100",
                "M99",
                "O100",
                "G84 Z-10. R2. F625.",
                "G80",
                "M99",
            ],
            changed: &[(2, "S450 M3"), (7, "S400")],
            says: &[(
                4,
                "can be the speed in force when the tapping block on line 14 (G84)",
            )],
        },
        Tap {
            entry: "okuma-osp-mill/defaults",
            command: SPEED,
            program: &[
                "O1",
                "S900 M3",
                "CALL O2",
                "S500 M3",
                "X30",
                "MODOUT",
                "S800",
                "G1 X0 F100",
                "M02",
                "O2",
                "MODIN OTAP",
                "RTS",
                "OTAP",
                "G84 Z-10 R2 F625",
                "G80",
                "RTS",
            ],
            changed: &[(2, "S450 M3"), (7, "S400")],
            says: &[(
                4,
                "can be the speed in force when the tapping block on line 14 (G84)",
            )],
        },
        Tap {
            entry: "fanuc-gcode/defaults",
            command: FEED,
            program: &[
                "O1",
                "S900 M3",
                "M98 P2",
                "G0 X30. F625.",
                "G67",
                "G1 X0. F100.",
                "M30",
                "O2",
                "M98 P3",
                "M99",
                "O3",
                "G66 P100",
                "M99",
                "O100",
                "G84 Z-10. R2.",
                "G80",
                "M99",
            ],
            changed: &[(6, "G1 X0. F50.")],
            says: &[(4, "(G84)")],
        },
        Tap {
            entry: "fanuc-gcode/defaults",
            command: SPEED,
            program: &[
                "O1",
                "S500 M3",
                "G66 P9010",
                "M98 P200",
                "G67",
                "S900",
                "G1 X0. F100.",
                "M30",
                "O9010",
                "G84 Z-10. R2. F625.",
                "G80",
                "M99",
            ],
            changed: &[(6, "S450")],
            says: &[(2, "in force at M98 P200 on line 4")],
        },
        Tap {
            entry: "sinumerik-mill/defaults",
            command: SPEED,
            program: &[
                "%_N_TAPEIN_SPF",
                "S900 M3",
                "G1 X0 F100",
                "S500 M3",
                "MCALL TAPSUB",
                "M17",
                "%_N_TAPSUB_SPF",
                "CYCLE84(10,0,2,-20,,0,3,,1.25,0)",
                "M17",
            ],
            changed: &[(2, "S450 M3")],
            says: &[(4, "(CYCLE84)")],
        },
        Tap {
            entry: "fanuc-gcode/defaults",
            command: SPEED,
            program: &[
                "O1",
                "S900 M3",
                "G66 P9100",
                "G66 P9200",
                "X10.",
                "G67",
                "G67",
                "M30",
                "O9200",
                "S500",
                "Z50.",
                "S800",
                "M99",
                "O9100",
                "G84 Z-10. R2. F625.",
                "G80",
                "M99",
            ],
            changed: &[(12, "S400")],
            says: &[(10, "(G84)")],
        },
        Tap {
            entry: "fanuc-gcode/defaults",
            command: SPEED,
            program: &[
                "O1",
                "S900 M3",
                "M98 P2",
                "S700",
                "N20 S500 M3",
                "X30.",
                "G67",
                "M30",
                "O2",
                "G66 P100",
                "M99 P20",
                "O100",
                "G84 Z-10. R2. F625.",
                "G80",
                "M99",
            ],
            changed: &[(2, "S450 M3"), (4, "S350")],
            says: &[(5, "(G84)")],
        },
        Tap {
            entry: "heidenhain-iso/defaults",
            command: SPEED,
            program: &[
                "%P G71 *",
                "N10 T1 G17 S500 *",
                "N20 G207 Q200=2 Q201=-20 Q239=+1.25 Q203=+0 Q204=50 *",
                "N99999999 %P G71 *",
            ],
            changed: &[],
            says: &[(2, "with G207 of line 3 still active")],
        },
    ]);
}

/// A computed call may run any program of the text. Thousands of them share one place for it: the
/// ways are counted in `ways::tests::computed_calls_share_the_ways_to_the_programs`.
#[test]
fn thousands_of_computed_calls_are_read() {
    let many = 3_000;
    let dialect = dialect("fanuc-gcode/defaults");
    let mut program = lines_of(&["O1", "S500 M3"]);
    program.extend((0..many).map(|_| "M98 P#1".to_string()));
    program.extend(lines_of(&["G84 X0. Y0. Z-10. R2. F625.", "G80", "M30"]));
    for at in 0..many {
        let speed = 600 + at;
        program.extend([
            format!("O{}", at + 2),
            format!("S{speed}"),
            "X10.".to_string(),
        ]);
        program.push("M99".to_string());
    }
    let (lines, message, found) =
        run(SPEED, &dialect, &half(), &program, None).expect("the program is read");
    assert_eq!(lines, program, "{message}");
    assert!(!found.is_empty());
}

/// Mazak series T: a thread keeps its words along the same ways as a tap, and a subprogram belongs to
/// the turret whose part calls it. `changed` are the lines that are scaled.
#[test]
fn a_thread_of_mazak_series_t_is_followed_along_the_ways() {
    let dialect = dialect("mazak-t/defaults");
    let thread = "G32 Z-10. F1.5";
    let tap = "G84 X0. Z-10. R2. F1.5";
    type Case = (
        &'static str,
        Vec<&'static str>,
        &'static [(usize, &'static str)],
    );
    let cases: [Case; 8] = [
        // The end of a pass of a counted call leads to the next one.
        (
            SPEED,
            vec![
                "O1",
                "G99 G97 S500 M3",
                "M98 P100 L3",
                "M30",
                "O100",
                thread,
                "G0 X50.",
                "S900 M3",
                "G1 X40. F0.2",
                "S400 M3",
                "M99",
            ],
            &[(8, "S450 M3")],
        ),
        (
            FEED,
            vec![
                "O1",
                "G99 G97 S500 M3",
                "M98 P100 L3",
                "M30",
                "O100",
                "G32 Z-10.",
                "G0 X50.",
                "G1 X40. F0.4",
                "G1 X30. F0.2",
                "M99",
            ],
            &[(8, "G1 X40. F0.2")],
        ),
        // A modal call begun in a subprogram.
        (
            SPEED,
            vec![
                "O1",
                "G99 G97 S900 M3",
                "M98 P2",
                "S500 M3",
                "X30.",
                "G67",
                "M30",
                "O2",
                "G66 P100",
                "M99",
                "O100",
                thread,
                "G0 X50.",
                "M99",
            ],
            &[(2, "G99 G97 S450 M3")],
        ),
        // The thread goes on at the positions of a subprogram, with its speed and its lead.
        (
            SPEED,
            vec![
                "O1",
                "G99 G97 S500 M3",
                "G92 X29. Z-10. F1.5",
                "S400",
                "M98 P100",
                "G0 X50.",
                "S900 M3",
                "M30",
                "O100",
                "X28.6",
                "M99",
            ],
            &[(7, "S450 M3")],
        ),
        (
            FEED,
            vec![
                "O1",
                "G99 G97 S500 M3",
                "G92 X29. Z-10. F1.5",
                "M98 P100",
                "G0 X50.",
                "G1 Z-3. F0.2",
                "M30",
                "O100",
                "X28. F1.4",
                "M99",
            ],
            &[(6, "G1 Z-3. F0.1")],
        ),
        // The tap stands in a subprogram that the part of turret 1 calls, below both parts.
        (
            SPEED,
            vec![
                "G109 L1",
                "G99 G97 S500 M3",
                "M98 P100",
                "M30",
                "G109 L2",
                "S400",
                "G1 X30. F0.2",
                "M30",
                "O100",
                tap,
                "G80",
                "M99",
            ],
            &[],
        ),
        // The speed of the other turret stands in a subprogram as well.
        (
            SPEED,
            vec![
                "G109 L1",
                "G99 G97 S500 M3",
                "M98 P100",
                "M30",
                "G109 L2",
                "M98 P200",
                "M30",
                "O100",
                thread,
                "G0 X50.",
                "M99",
                "O200",
                "S400",
                "G1 X30. F0.2",
                "M99",
            ],
            &[],
        ),
        // A block that only stands under the thread is not reported as one that runs at `S900`.
        (
            SPEED,
            vec![
                "O1",
                "G99 G97 S500 M3",
                "M98 P#1",
                "S900 M3",
                "G1 Z-3. F0.2",
                "M30",
                "O100",
                thread,
                "M99",
            ],
            &[(4, "S450 M3")],
        ),
    ];
    for (command, program, changed) in cases {
        let program = lines_of(&program);
        let mut wanted = program.clone();
        for (line, text) in changed {
            wanted[line - 1] = text.to_string();
        }
        let (lines, message, found) =
            run(command, &dialect, &half(), &program, None).expect("the program is read");
        assert_eq!(lines, wanted, "{command} {message}");
        let said: Vec<String> = found.iter().map(|row| format!("{row:?}")).collect();
        assert!(!said.concat().contains("by hand.\""), "{said:?}");
        if changed.is_empty() {
            let part = |text: &&String| text.contains("a part for each turret");
            assert_eq!(said.iter().filter(part).count(), 2, "{said:?}");
        }
    }
}

/// `LBL 0` goes back to the call (TNC 320 Klartext, NC-SW 340551-04, p. 209): behind `M30` nothing runs
/// on to the end of the file, so the last tool of the last label can mill at any speed.
#[test]
fn a_label_behind_the_program_end_goes_back_to_its_call() {
    hold(&[
        Tap {
            entry: "heidenhain-klartext/defaults",
            command: SPEED,
            program: &[
                "0 BEGIN PGM T MM",
                "CALL LBL 1",
                "L Z+100 M30",
                "LBL 1",
                "TOOL CALL 1 Z S500",
                "CYCL DEF 207 GEW. Q200=2 Q201=-20 Q239=+1.25 Q203=+0 Q204=50",
                "L X+0 Y+0 R0 FMAX M99",
                "TOOL CALL 2 Z S3000",
                "L X+50 F500",
                "LBL 0",
                "99 END PGM T MM",
            ],
            changed: &[(8, "TOOL CALL 2 Z S1500")],
            says: &[(5, "(CYCL DEF 207)")],
        },
        Tap {
            entry: "heidenhain-klartext/defaults",
            command: SPEED,
            program: &[
                "CALL LBL 1",
                "L Z+100 M30",
                "LBL 1",
                "TOOL CALL 1 Z S500",
                "CYCL DEF 207 GEW. Q200=2 Q201=-20 Q239=+1.25 Q203=+0 Q204=50",
                "L X+0 Y+0 R0 FMAX M99",
                "TOOL CALL 2 Z S3000",
                "L X+50 F500",
                "LBL 0",
            ],
            changed: &[(7, "TOOL CALL 2 Z S1500")],
            says: &[(4, "(CYCL DEF 207)")],
        },
        Tap {
            entry: "heidenhain-klartext/defaults",
            command: SPEED,
            program: &[
                "0 BEGIN PGM T MM",
                "TOOL CALL 1 Z S500",
                "CYCL DEF 207 GEW. Q200=2 Q201=-20 Q239=+1.25 Q203=+0 Q204=50",
                "L X+0 Y+0 R0 FMAX M99",
                "CALL LBL 1",
                "L Z+100 M30",
                "LBL 1",
                "TOOL CALL 2 Z S3000",
                "L X+50 F500",
                "LBL 0",
                "99 END PGM T MM",
            ],
            changed: &[(8, "TOOL CALL 2 Z S1500")],
            says: &[(2, "tapping block on line 3")],
        },
        Tap {
            entry: "heidenhain-klartext/defaults",
            command: SPEED,
            program: &[
                "0 BEGIN PGM T MM",
                "CALL LBL 1",
                "CALL LBL 2",
                "L Z+100 M30",
                "LBL 1",
                "TOOL CALL 1 Z S500",
                "CYCL DEF 207 GEW. Q200=2 Q201=-20 Q239=+1.25 Q203=+0 Q204=50",
                "L X+0 Y+0 R0 FMAX M99",
                "TOOL CALL 2 Z S3000",
                "LBL 0",
                "LBL 2",
                "TOOL CALL 3 Z S700",
                "CYCL DEF 207 GEW. Q200=2 Q201=-20 Q239=+1.25 Q203=+0 Q204=50",
                "L X+0 Y+0 R0 FMAX M99",
                "TOOL CALL 4 Z S900",
                "LBL 0",
                "99 END PGM T MM",
            ],
            changed: &[(9, "TOOL CALL 2 Z S1500"), (15, "TOOL CALL 4 Z S450")],
            says: &[(6, "(CYCL DEF 207)"), (12, "(CYCL DEF 207)")],
        },
        Tap {
            entry: "heidenhain-iso/defaults",
            command: SPEED,
            program: &[
                "%T G71 *",
                "N10 L1,0 *",
                "N20 Z+100 M30 *",
                "N30 G98 L1 *",
                "N40 T1 G17 S500 *",
                "N50 G207 Q200=2 Q201=-20 Q239=+1.25 Q203=+0 Q204=50 *",
                "N60 X+0 Y+0 M99 *",
                "N70 T2 G17 S3000 *",
                "N80 X+50 F500 *",
                "N90 G98 L0 *",
                "N99999999 %T G71 *",
            ],
            changed: &[(8, "N70 T2 G17 S1500 *")],
            says: &[(5, "(G207)")],
        },
        Tap {
            entry: "heidenhain-klartext/defaults",
            command: FEED,
            program: &[
                "0 BEGIN PGM T MM",
                "CALL LBL 1",
                "L Z+100 M30",
                "LBL 1",
                "TOOL CALL 1 Z S500 F625",
                "CYCL DEF 206 GEW. Q200=2 Q201=-20 Q206=AUTO Q211=0 Q203=+0 Q204=50",
                "L X+0 Y+0 R0 FMAX M99",
                "TOOL CALL 2 Z S3000 F500",
                "L X+50",
                "LBL 0",
                "99 END PGM T MM",
            ],
            changed: &[(8, "TOOL CALL 2 Z S3000 F250")],
            says: &[(5, "CYCL DEF 206")],
        },
        Tap {
            entry: "heidenhain-klartext/defaults",
            command: ARITHMETIC,
            program: &[
                "0 BEGIN PGM T MM",
                "CALL LBL 1",
                "L Z+100 M30",
                "LBL 1",
                "TOOL CALL 1 Z S500 F625",
                "CYCL DEF 206 GEW. Q200=2 Q201=-20 Q206=AUTO Q211=0 Q203=+0 Q204=50",
                "L X+0 Y+0 R0 FMAX M99",
                "TOOL CALL 2 Z S3000 F500",
                "L X+50",
                "LBL 0",
                "99 END PGM T MM",
            ],
            changed: &[(8, "TOOL CALL 2 Z S3000 F250")],
            says: &[(5, "CYCL DEF 206")],
        },
        Tap {
            entry: "heidenhain-klartext/defaults",
            command: SPEED,
            program: &[
                "0 BEGIN PGM T MM",
                "CALL LBL 1",
                "L X+0 Y+0 R0 FMAX M99",
                "L Z+100 M30",
                "LBL 1",
                "CYCL DEF 207 GEW. Q200=2 Q201=-20 Q239=+1.25 Q203=+0 Q204=50",
                "TOOL CALL 2 Z S500",
                "LBL 0",
                "99 END PGM T MM",
            ],
            changed: &[],
            says: &[(7, "tapping block on line 3 (CYCL DEF 207)")],
        },
        Tap {
            entry: "heidenhain-klartext/defaults",
            command: SPEED,
            program: &[
                "0 BEGIN PGM T MM",
                "CALL LBL 1",
                "/L Z+100 M30",
                "LBL 1",
                "CYCL DEF 207 GEW. Q200=2 Q201=-20 Q239=+1.25 Q203=+0 Q204=50",
                "TOOL CALL 2 Z S500",
                "LBL 0",
                "L X+0 Y+0 R0 FMAX M99",
                "M30",
                "99 END PGM T MM",
            ],
            changed: &[],
            says: &[(6, "tapping block on line 8 (CYCL DEF 207)")],
        },
    ]);
}

/// The same on the other controls: the return of a part that is called behind the program end.
#[test]
fn a_called_part_behind_the_program_end_comes_back_to_its_call() {
    hold(&[
        Tap {
            entry: "sinumerik-mill/defaults",
            command: SPEED,
            program: &[
                "%_N_M_MPF",
                "SUB1",
                "MCALL",
                "M30",
                "%_N_SUB1_SPF",
                "S500 M3",
                "MCALL CYCLE84(10,0,2,-20,,0,3,,1.25,0)",
                "X10",
                "S3000 M3",
                "RET",
            ],
            changed: &[(9, "S1500 M3")],
            says: &[(6, "tapping block on line 7 (CYCLE84)")],
        },
        Tap {
            entry: "sinumerik-mill/defaults",
            command: SPEED,
            program: &[
                "%_N_M_MPF",
                "SUB1",
                "X20",
                "MCALL",
                "M30",
                "%_N_SUB1_SPF",
                "S500 M3",
                "MCALL CYCLE84(10,0,2,-20,,0,3,,1.25,0)",
                "X10",
                "S800 M3",
                "RET",
            ],
            changed: &[],
            says: &[
                (7, "tapping block on line 8 (CYCLE84)"),
                (10, "tapping block on line 3 (CYCLE84)"),
            ],
        },
        Tap {
            entry: "sinumerik-mill/defaults",
            command: SPEED,
            program: &[
                "%_N_M_MPF",
                "REPEAT LABA LABB",
                "MCALL",
                "M30",
                "LABA:",
                "S500 M3",
                "MCALL CYCLE84(10,0,2,-20,,0,3,,1.25,0)",
                "X10",
                "S3000 M3",
                "LABB: M5",
            ],
            changed: &[(9, "S1500 M3")],
            says: &[(6, "tapping block on line 7 (CYCLE84)")],
        },
        Tap {
            entry: "sinumerik-mill/defaults",
            command: SPEED,
            program: &[
                "%_N_M_MPF",
                "CALL BLOCK LABA TO LABB",
                "MCALL",
                "M30",
                "LABA:",
                "S500 M3",
                "MCALL CYCLE84(10,0,2,-20,,0,3,,1.25,0)",
                "X10",
                "S3000 M3",
                "LABB: M5",
            ],
            changed: &[(9, "S1500 M3")],
            says: &[(6, "tapping block on line 7 (CYCLE84)")],
        },
        Tap {
            entry: "fanuc-gcode/defaults",
            command: SPEED,
            program: &[
                "O1",
                "M98 Q100",
                "M30",
                "N100 S500 M3",
                "G84 X0. Y0. Z-10. R2.",
                "G80",
                "S3000 M3",
                "G1 X50. F500.",
                "M99",
            ],
            changed: &[(7, "S1500 M3")],
            says: &[(4, "tapping block on line 5 (G84)")],
        },
        Tap {
            entry: "haas/defaults",
            command: SPEED,
            program: &[
                "O1",
                "M97 P100",
                "M30",
                "N100 S500 M3",
                "G84 X0. Y0. Z-10. R2.",
                "G80",
                "S3000 M3",
                "G1 X50. F500.",
                "M99",
            ],
            changed: &[(7, "S1500 M3")],
            says: &[(4, "tapping block on line 5 (G84)")],
        },
        Tap {
            entry: "okuma-osp-mill/defaults",
            command: SPEED,
            program: &[
                "O1",
                "CALL O100",
                "M02",
                "O100",
                "S500 M03",
                "G84 X0 Y0 Z-10 R2",
                "G80",
                "S3000 M03",
                "G01 X50 F500",
                "RTS",
            ],
            changed: &[(8, "S1500 M03")],
            says: &[(5, "tapping block on line 6 (G84)")],
        },
    ]);
}

/// The line of the finding is one that taps. Where only another program can run the cycle, or where
/// gEdit cannot tell what a line does, the finding says that.
#[test]
fn a_finding_calls_no_other_line_a_tapping_block() {
    hold(&[
        Tap {
            entry: "heidenhain-klartext/defaults",
            command: SPEED,
            program: &["0 BEGIN PGM T MM", "TOOL CALL 1 Z S500", "CYCL DEF 207 GEW. Q200=2 Q201=-20 Q239=+1.25 Q203=+0 Q204=50", "99 END PGM T MM"],
            changed: &[],
            says: &[(2, "S500 is in force where the program ends or comes back (line 4), with CYCL DEF 207 of line 3 still active. If another program calls this one, it can tap at this speed")],
        },
        Tap {
            entry: "heidenhain-klartext/defaults",
            command: FEED,
            program: &["0 BEGIN PGM T MM", "TOOL CALL 1 Z S500 F625", "CYCL DEF 206 GEW. Q200=2 Q201=-20 Q206=AUTO Q211=0 Q203=+0 Q204=50", "99 END PGM T MM"],
            changed: &[],
            says: &[(2, "F625 is in force where the program ends or comes back (line 4), with CYCL DEF 206 of line 3 still active. If another program calls this one, it can tap at this feed")],
        },
        Tap {
            entry: "heidenhain-klartext/defaults",
            command: ARITHMETIC,
            program: &["0 BEGIN PGM T MM", "TOOL CALL 1 Z S500 F625", "CYCL DEF 206 GEW. Q200=2 Q201=-20 Q206=AUTO Q211=0 Q203=+0 Q204=50", "99 END PGM T MM"],
            changed: &[],
            says: &[(2, "the feed in force where the program ends or comes back (line 4), with CYCL DEF 206 of line 3 still active")],
        },
        Tap {
            entry: "sinumerik-mill/defaults",
            command: SPEED,
            program: &["PROC SUB1", "S500 M3", "MCALL CYCLE84(10,0,2,-20,,0,3,,1.25,0)", "X10", "S800 M3", "RET"],
            changed: &[],
            says: &[(2, "tapping block on line 3 (CYCLE84)"), (5, "S800 is in force where the program ends or comes back (line 6), with CYCLE84 of line 3 still active")],
        },
        Tap {
            entry: "sinumerik-mill/defaults",
            command: SPEED,
            program: &["S500 M3", "MCALL CYCLE84(10,0,2,-20,,0,3,,1.25,0)", "X10", "S800 M3", "G54", "MCALL", "M30"],
            changed: &[],
            says: &[(1, "tapping block on line 2 (CYCLE84)"), (4, "S800 is in force on line 5, with CYCLE84 of line 2 still active. gEdit cannot tell whether that line taps")],
        },
        // The external call `M198` (5c-19), also of a program that has the number of one in this file.
        Tap {
            entry: "fanuc-gcode/defaults",
            command: SPEED,
            program: &["O1", "S500 M3", "G84 X0. Y0. Z-10. R2. F625.", "S800", "M198 P2000", "G80", "M30", "O2000", "M99"],
            changed: &[],
            says: &[(2, "(G84)"), (4, "S800 is in force on line 5, with G84 of line 3 still active. gEdit cannot tell whether that line taps")],
        },
        Tap {
            entry: "fanuc-lathe/defaults",
            command: SPEED,
            program: &["O1", "G97 S500 M3", "G84 Z-10. R2. F1.25", "S800", "M198 <PART>", "G80", "M30"],
            changed: &[],
            says: &[(2, "(G84)"), (4, "S800 is in force on line 5, with G84 of line 3 still active. gEdit cannot tell whether that line taps")],
        },
        Tap {
            entry: "fanuc-gcode/defaults",
            command: SPEED,
            program: &["O1", "S500 M3", "G84 X0. Y0. Z-10. R2. F625.", "S800", "M98 P2000", "G80", "M30"],
            changed: &[],
            says: &[(2, "(G84)"), (4, "S800 is in force on line 5, with G84 of line 3 still active. gEdit cannot tell whether that line taps")],
        },
        Tap {
            entry: "fanuc-gcode/defaults",
            command: FEED,
            program: &["O1", "S500 M3 F625.", "G84 X0. Y0. Z-10. R2.", "G94 F500.", "M98 P2000", "G80", "M30"],
            changed: &[],
            says: &[],
        },
    ]);
}

/// A program with too many ways: the search stops, and the finding says so and names no code.
#[test]
fn a_search_that_gives_up_says_so() {
    let dialect = dialect("fanuc-gcode/defaults");
    let mut program = vec![
        "O1",
        "S800 M3",
        "G74 X0. Y0. Z-10. R2.",
        "G80",
        "G84 X0. Y0. Z-10. R2.",
    ];
    program.extend(std::iter::repeat_n("X1.", 45_000));
    let speeds: Vec<String> = (0..150).map(|at| format!("/S{}", 1000 + at)).collect();
    for speed in &speeds {
        program.extend([speed.as_str(), "X2."]);
    }
    program.extend(["G80", "M30"]);
    let program = lines_of(&program);
    let (lines, message, found) = run(SPEED, &dialect, &half(), &program, None).unwrap();
    assert!(lines == program, "{message}");
    let lost = |said: &&(i64, String)| said.1.starts_with("gEdit could not follow this program");
    let gave_up: Vec<_> = found.iter().filter(lost).collect();
    assert!(!gave_up.is_empty(), "{message}");
    assert!(gave_up
        .iter()
        .all(|(_, said)| !said.contains("G74") && !said.contains("G84")));
    // `G74` is over before the first of them.
    let wrong = found.iter().filter(|(line, _)| *line > 5);
    assert!(
        wrong.into_iter().all(|(_, said)| !said.contains("G74")),
        "{found:?}"
    );
}

/// Mazak series T: a thread that is still on where a jump or the part of a turret begins cuts there,
/// whatever cycle stands above the block. A cycle runs in place of the thread, and behind `G80` the
/// thread may go on.
#[test]
fn a_thread_that_goes_on_is_asked_along_the_ways() {
    hold(&[
        Tap {
            entry: "mazak-t/defaults",
            command: ARITHMETIC,
            program: &[
                "O1",
                "G97 G99 S500 M3",
                "G92 X29. Z-20.",
                "F1.5",
                "IF[#1EQ1]GOTO20",
                "F2.5",
                "G84 Z-20. R2.",
                "N20 X12.",
                "G80",
                "M30",
            ],
            changed: &[],
            says: &[(4, "threading block in line 8 (G92) can run")],
        },
        Tap {
            entry: "mazak-t/defaults",
            command: SPEED,
            program: &[
                "O1",
                "G97 G98",
                "G92 X29. Z-20. F1.5",
                "S605 M3",
                "IF[#1EQ1]GOTO20",
                "S640 M3",
                "G84 Z-20. R2. F600.",
                "N20 X12.",
                "G80",
                "M30",
            ],
            changed: &[],
            says: &[(
                4,
                "S605 can be the speed in force when the threading block on line 8 (G92) runs",
            )],
        },
        Tap {
            entry: "mazak-t/defaults",
            command: ARITHMETIC,
            program: &[
                "O1",
                "G97 G99 S500 M3",
                "G92 X29. Z-20.",
                "F1.5",
                "G109 L1",
                "F2.5",
                "G84 Z-20. R2.",
                "M30",
                "G109 L2",
                "X12.",
                "G80",
                "M30",
            ],
            changed: &[],
            says: &[(4, "threading block in line 10 (G92) can run")],
        },
        Tap {
            entry: "mazak-t/defaults",
            command: SPEED,
            program: &[
                "O1",
                "G97 G98",
                "G92 X29. Z-20. F1.5",
                "S605 M3",
                "G109 L1",
                "S640",
                "G84 Z-20. R2. F600.",
                "M30",
                "G109 L2",
                "X12.",
                "G80",
                "M30",
            ],
            changed: &[],
            says: &[(
                4,
                "S605 may be the speed of the threading block on line 10 (G92)",
            )],
        },
        Tap {
            entry: "mazak-t/defaults",
            command: ARITHMETIC,
            program: &[
                "O1",
                "G97 G99 S500 M3",
                "G92 X29. Z-20.",
                "F1.5",
                "IF[#1EQ1]GOTO20",
                "F2.5",
                "G83 Z-20. R2.",
                "N20 X12.",
                "G80",
                "M30",
            ],
            changed: &[(6, "F1.25")],
            says: &[(4, "threading block in line 8 (G92) can run")],
        },
        Tap {
            entry: "mazak-t/defaults",
            command: SPEED,
            program: &[
                "O1",
                "G97 G98",
                "G92 X29. Z-20. F1.5",
                "S605 M3",
                "IF[#1EQ1]GOTO20",
                "S640 M3",
                "G83 Z-20. R2. F600.",
                "N20 X12.",
                "G80",
                "M30",
            ],
            changed: &[(6, "S320 M3")],
            says: &[(
                4,
                "S605 can be the speed in force when the threading block on line 8 (G92) runs",
            )],
        },
        Tap {
            entry: "mazak-t/defaults",
            command: ARITHMETIC,
            program: &[
                "O1",
                "G97 G99 S500 M3",
                "G92 X29. Z-20.",
                "F1.5",
                "G109 L1",
                "F2.5",
                "G83 Z-20. R2.",
                "M30",
                "G109 L2",
                "X12.",
                "G80",
                "M30",
            ],
            changed: &[],
            says: &[(4, "threading block in line 10 (G92) can run")],
        },
        Tap {
            entry: "mazak-t/defaults",
            command: SPEED,
            program: &[
                "O1",
                "G97 G98",
                "G92 X29. Z-20. F1.5",
                "S605 M3",
                "G109 L1",
                "S640",
                "G83 Z-20. R2. F600.",
                "M30",
                "G109 L2",
                "X12.",
                "G80",
                "M30",
            ],
            changed: &[],
            says: &[(
                4,
                "S605 may be the speed of the threading block on line 10 (G92)",
            )],
        },
        Tap {
            entry: "mazak-t/defaults",
            command: SPEED,
            program: &[
                "O1",
                "G97 G98",
                "G92 X29. Z-20. F1.5",
                "S605 M3",
                "/G83 Z-20. R2. F.2",
                "X12.",
                "G0 X50.",
                "M30",
            ],
            changed: &[],
            says: &[(
                4,
                "S605 can be the speed in force when the threading block on line 6 (G92) runs",
            )],
        },
        Tap {
            entry: "mazak-t/defaults",
            command: FEED,
            program: &[
                "O1",
                "G97 G99 S500 M3",
                "G92 X29. Z-20. F1.5",
                "IF[#1EQ1]GOTO20",
                "G83 Z-20. R2. F.2",
                "N20 X12. F1.25",
                "G80",
                "M30",
            ],
            changed: &[(5, "G83 Z-20. R2. F.1")],
            says: &[(6, "lead of the thread")],
        },
        Tap {
            entry: "mazak-t/defaults",
            command: SPEED,
            program: &[
                "O1",
                "G97 G98",
                "G92 X29. Z-20. F1.5",
                "S605 M3",
                "G83 Z-20. R2. F.2",
                "S640",
                "G80",
                "X12.",
                "G0 X50.",
                "M30",
            ],
            changed: &[(4, "S303 M3")],
            says: &[(
                6,
                "S640 is the speed in force when the threading block on line 8 (G92) runs",
            )],
        },
        Tap {
            entry: "mazak-t/defaults",
            command: SPEED,
            program: &[
                "O1",
                "G97 G98",
                "G92 X29. Z-20. F1.5",
                "S605 M3",
                "G83 Z-20. R2. F.2",
                "X12.",
                "G0 X50.",
                "M30",
            ],
            changed: &[(4, "S303 M3")],
            says: &[],
        },
    ]);
}

/// A thread whose block writes no `F` (5b-03): the feed in force can be its lead, so it stays, on
/// every control whose threads take their lead from `F`.
#[test]
fn the_feed_in_force_at_a_thread_without_f_is_left() {
    let leaves = |entry, command, program, says| Tap {
        entry,
        command,
        program,
        changed: &[],
        says,
    };
    // 0i-F Plus turning, B-64694EN-1, p. 34: only the first G32 of the example writes the lead.
    const G32: &[&str] = &["G99 G1 X0. Z5. F1.5", "G32 Z-10.", "G0 X10."];
    const MAY_BE: &str = "It may be the lead of the thread, so it is left as written";
    const LISTED: &[(i64, &str)] = &[(1, MAY_BE), (1, "threading block on line 2")];
    hold(&[
        leaves("fanuc-lathe/defaults", FEED, G32, LISTED),
        leaves(
            "fanuc-lathe/defaults",
            ARITHMETIC,
            G32,
            &[(1, "the threading block in line 2 (G32) runs")],
        ),
        leaves(
            "fanuc-lathe/defaults",
            FEED,
            &["G99 G1 X30. Z5. F1.5", "G92 X29. Z-20.", "X28.5", "G0 X40."],
            LISTED,
        ),
        // The first block of the cycle cuts nothing, the second one does.
        leaves(
            "fanuc-lathe/defaults",
            FEED,
            &[
                "G99 G1 X30. Z5. F1.5",
                "G76 P020060 Q100 R0.1",
                "G76 X28. Z-20. P900 Q300",
            ],
            &[(1, "threading block on line 3 (G76)")],
        ),
        // M140X1 thread cutting function, p. 1 and 3.
        leaves(
            "brother/defaults",
            FEED,
            &["G1 Z5. F150", "G33 Z-10.", "G0 Z5."],
            LISTED,
        ),
        leaves(
            "mazak/defaults",
            FEED,
            &["G1 Z5. F150", "G33 Z-10.", "G0 Z5."],
            LISTED,
        ),
        // OSP-P300 programming, LG33-019-R22, p. 162-164: `E` is the change of the lead.
        leaves(
            "okuma-osp/defaults",
            FEED,
            &["G95 G1 X0 Z5 F1.5", "G32 X30 Z-10 E.1", "G0 X50"],
            LISTED,
        ),
        // 840D sl NC programming, SW 4.94, p. 227-229: the `F` of G34 is the change of the lead.
        leaves(
            "sinumerik/defaults",
            FEED,
            &["G95 G1 X0 Z5 F1.5", "G34 Z-10 K2", "G1 X3"],
            &[(1, "The F of G34 is the change of the thread's lead")],
        ),
        // A thread that is still on at a program of another file.
        leaves(
            "fanuc-lathe/defaults",
            FEED,
            &["G92 X29. Z-20. F1.5", "X28.", "M98 P7", "G0 X40."],
            &[],
        ),
    ]);
}

/// The feeds a thread cannot take are scaled as before: one that another feed replaces, one behind the
/// thread, and one at a thread that names its lead in another word.
#[test]
fn the_feed_at_a_thread_with_a_lead_of_its_own_is_scaled() {
    let scales = |entry, program, changed| Tap {
        entry,
        command: FEED,
        program,
        changed,
        says: &[],
    };
    hold(&[
        scales(
            "fanuc-lathe/defaults",
            &[
                "G99 G1 X30. Z5. F.4",
                "G92 X29. Z-20. F1.5",
                "X28.5",
                "G0 X40.",
                "G1 Z3. F.2",
                "G76 P020060 Q100 R0.1",
                "G76 X28. Z-20. P900 Q300 F2.",
            ],
            &[(1, "G99 G1 X30. Z5. F.2"), (5, "G1 Z3. F.1")],
        ),
        // `G92 S2000` limits the speed and cuts nothing.
        scales(
            "fanuc-lathe/defaults",
            &["G1 X0. F.4", "G92 S2000", "G96 S200 M3", "G1 X3."],
            &[(1, "G1 X0. F.2")],
        ),
        scales(
            "sinumerik/defaults",
            &["G95 G1 X0 Z5 F0.4", "G33 Z-10 K2", "G1 X3"],
            &[(1, "G95 G1 X0 Z5 F0.2")],
        ),
        // The lead of a Mazak under `E`.
        scales(
            "mazak/defaults",
            &["G1 Z5. F150", "G33 Z-10. E1.5", "G0 Z5."],
            &[(1, "G1 Z5. F75")],
        ),
        // A threading cycle ends with the cycles.
        scales(
            "brother/defaults",
            &["G392 X1. Z-10. R1. F1.5", "G80", "F200", "X4.", "G1 X5."],
            &[(3, "F100")],
        ),
        scales(
            "okuma-osp/defaults",
            &["G185 X30 Z-10 C0 F1.5", "G180", "F0.4", "X4", "G1 X5"],
            &[(3, "F0.2")],
        ),
    ]);
}

/// The findings on a program of another file, for the lines the run changes.
fn handed(tap: &Tap) -> Vec<(i64, String)> {
    let dialect = dialect(tap.entry);
    let program = lines_of(tap.program);
    let answer = run(tap.command, &dialect, &halving(tap.command), &program, None);
    let (_, _, found) = answer.unwrap_or_else(|e| panic!("{}: {e}", tap.program.join(" | ")));
    let found = found.into_iter();
    found.filter(|(_, said)| handed_over(said)).collect()
}

/// A program that is not in the file can tap at the value in force at its call: one finding names
/// the first call, the value and how many more calls there are (5b-01).
#[test]
fn a_changed_value_at_a_call_of_another_program_is_said_once() {
    let taps = [
        Tap {
            entry: "fanuc-gcode/defaults",
            command: SPEED,
            program: &["O1", "S500 M3", "M98 P100", "G1 X1.", "M98 P100", "S800", "M98 P200", "M30"],
            changed: &[(2, "S250 M3"), (6, "S400")],
            says: &[
                (3, "M98 P100 calls a program or a part that is not in this file. S500 (line 2) was scaled"),
                (3, "The same holds for 2 more calls."),
            ],
        },
        // The call stands in a subprogram of the file, the speed in the program that calls that.
        Tap {
            entry: "fanuc-gcode/defaults",
            command: SPEED,
            program: &["O1", "S500 M3", "M98 P2", "M30", "O2", "M98 P99", "M99"],
            changed: &[(2, "S250 M3")],
            says: &[(6, "S500 (line 2) was scaled and is in force there")],
        },
        Tap {
            entry: "fanuc-gcode/defaults",
            command: SPEED,
            program: &["O1", "S500 M3", "M198 P100", "M30"],
            changed: &[(2, "S250 M3")],
            says: &[(3, "S500 (line 2) was scaled")],
        },
        // A Klartext call in a DIN/ISO program.
        Tap {
            entry: "heidenhain-iso/defaults",
            command: SPEED,
            program: &["%P G71 *", "N10 T4 G17 S1000 M3 *", "N20 CALL PGM TNC:\\WORK\\A.H *", "N99999999 %P G71 *"],
            changed: &[(2, "N10 T4 G17 S500 M3 *")],
            says: &[(3, "S1000 (line 2) was scaled")],
        },
        Tap {
            entry: "heidenhain-iso/defaults",
            command: SPEED,
            program: &["%P G71 *", "N10 SEL PGM \"A.H\" *", "N20 T4 G17 S1000 M3 *", "N30 CALL SELECTED PGM *", "N99999999 %P G71 *"],
            changed: &[(3, "N20 T4 G17 S500 M3 *")],
            says: &[(4, "S1000 (line 3) was scaled")],
        },
        Tap {
            entry: "heidenhain-klartext/defaults",
            command: SPEED,
            program: &["0 BEGIN PGM P MM", "1 SEL PGM \"A.H\"", "2 TOOL CALL 5 Z S1000", "3 CALL SELECTED PGM", "4 END PGM P MM"],
            changed: &[(3, "2 TOOL CALL 5 Z S500")],
            says: &[(4, "S1000 (line 3) was scaled")],
        },
        // The call runs at every move behind it, so the speed below it counts.
        Tap {
            entry: "fanuc-gcode/defaults",
            command: SPEED,
            program: &["O1", "G66 P9010", "S700 M3", "X1.", "G67", "M30"],
            changed: &[(3, "S350 M3")],
            says: &[(2, "G66 P9010 calls a program or a part that is not in this file")],
        },
        Tap {
            entry: "sinumerik-mill/defaults",
            command: SPEED,
            program: &["S500 M3", "MCALL TAPSUB", "X1", "MCALL", "M30"],
            changed: &[(1, "S250 M3")],
            says: &[(2, "S500 (line 1) was scaled")],
        },
        // The signal can come after the speed that stands below.
        Tap {
            entry: "fanuc-gcode/defaults",
            command: SPEED,
            program: &["O1", "M96 P9010", "S500 M3", "M97", "M30"],
            changed: &[(3, "S250 M3")],
            says: &[(2, "names a program that a signal can start at any time")],
        },
        Tap {
            entry: "fanuc-gcode/defaults",
            command: FEED,
            program: &["O1", "G94 G1 X0. F500.", "M98 P100", "M30"],
            changed: &[(2, "G94 G1 X0. F250.")],
            says: &[(3, "F500. (line 2) was scaled")],
        },
        Tap {
            entry: "fanuc-gcode/defaults",
            command: ARITHMETIC,
            program: &["O1", "G94 G1 X0. F500.", "M98 P100", "M30"],
            changed: &[(2, "G94 G1 X0. F250.")],
            says: &[(3, "F500. (line 2) was changed")],
        },
        Tap {
            entry: "sinumerik-mill/defaults",
            command: SPEED,
            program: &["S500 M3", "TAPSUB(3)", "M30"],
            changed: &[(1, "S250 M3")],
            says: &[(2, "S500 (line 1) was scaled")],
        },
        Tap {
            entry: "heidenhain-klartext/defaults",
            command: SPEED,
            program: &[
                "0 BEGIN PGM A MM",
                "1 TOOL CALL 5 Z S1000 F200",
                "2 CALL PGM TNC:\\B.H",
                "3 M30",
                "4 END PGM A MM",
            ],
            changed: &[(2, "1 TOOL CALL 5 Z S500 F200")],
            says: &[(3, "S1000 (line 2) was scaled")],
        },
    ];
    hold(&taps);
    for tap in &taps {
        let found = handed(tap);
        assert_eq!(found.len(), 1, "{}: {found:?}", tap.program.join(" | "));
    }
}

#[test]
fn a_call_with_no_changed_value_in_force_says_nothing() {
    let quiet = |entry, command, program, changed| Tap {
        entry,
        command,
        program,
        changed,
        says: &[],
    };
    let mill = "fanuc-gcode/defaults";
    let taps = [
        // The program is in the file, and so are its taps.
        quiet(
            mill,
            SPEED,
            &["O1", "S500 M3", "M98 P2", "M30", "O2", "G1 X1.", "M99"],
            &[(2, "S250 M3")],
        ),
        quiet(
            mill,
            SPEED,
            &[
                "O1", "S500 M3", "G66 P2", "X1.", "G67", "M30", "O2", "G1 X1.", "M99",
            ],
            &[(2, "S250 M3")],
        ),
        quiet(
            mill,
            SPEED,
            &["O1", "M98 P5", "S500 M3", "M30"],
            &[(3, "S250 M3")],
        ),
        // The speed before is replaced by one that stays.
        quiet(
            mill,
            SPEED,
            &["O1", "S500 M3", "G1 X1.", "S#1", "M98 P5", "M30"],
            &[(2, "S250 M3")],
        ),
        // A contour is chosen, no program is called.
        quiet(
            "heidenhain-iso/defaults",
            SPEED,
            &[
                "%P G71 *",
                "N10 T4 G17 S1000 M3 *",
                "N20 %:CNT PART.H *",
                "N99999999 %P G71 *",
            ],
            &[(2, "N10 T4 G17 S500 M3 *")],
        ),
        // A jump stays in its program, also to a block that is not there.
        quiet(
            mill,
            SPEED,
            &["O1", "S500 M3", "N10 G1 X1.", "GOTO#1", "M30"],
            &[(2, "S250 M3")],
        ),
        quiet(
            mill,
            SPEED,
            &["O1", "S500 M3", "IF[#1EQ1]GOTO900", "M30"],
            &[(2, "S250 M3")],
        ),
        quiet(
            "sinumerik-mill/defaults",
            SPEED,
            &["S500 M3", "GOTOF LAST", "M30"],
            &[(1, "S250 M3")],
        ),
        // A cycle of the control is no program.
        quiet(
            "sinumerik-mill/defaults",
            SPEED,
            &["S500 M3", "CYCLE83(10,0,2,-20)", "M30"],
            &[(1, "S250 M3")],
        ),
    ];
    hold(&taps);
    for tap in &taps {
        let found = handed(tap);
        assert!(found.is_empty(), "{}: {found:?}", tap.program.join(" | "));
    }
}

/// `G84`, `S900`, `M99` without `G80`: the positions of the program that called this one tap at
/// `S900` (5b-02).
#[test]
fn a_tap_still_on_at_the_return_keeps_its_speed_or_is_said() {
    let mill = "fanuc-gcode/defaults";
    let taps = [
        Tap {
            entry: mill,
            command: SPEED,
            program: &["O2", "S500 M3", "G84 X0. Y0. Z-5. R2. F500.", "S900", "M99"],
            changed: &[],
            says: &[
                (2, "tapping block on line 3 (G84)"),
                (4, "S900 is in force where the program ends or comes back (line 5), with G84 of line 3 still active"),
            ],
        },
        // The tap may be off there: the speed is scaled, and the return is named.
        Tap {
            entry: mill,
            command: SPEED,
            program: &["O2", "S500 M3", "G84 X0. Y0. Z-5. R2. F500.", "/G80", "S900", "M99"],
            changed: &[(5, "S450")],
            says: &[(6, "with the tapping code of line 3 still on. S900 (line 5) was scaled")],
        },
        Tap {
            entry: "fanuc-lathe/defaults",
            command: FEED,
            program: &["O2", "G99", "G32 Z-5. F2.", "F3.", "M99"],
            changed: &[],
            says: &[(4, "F3. is a thread pitch (G32)")],
        },
    ];
    hold(&taps);
    // Ended before the return, and a main program that comes back to nobody.
    for end in ["G80", "G0 X1."] {
        let dialect = dialect(mill);
        let program = [
            "O2",
            "S500 M3",
            "G84 X0. Y0. Z-5. R2. F500.",
            end,
            "S900",
            "M99",
        ];
        let program: Vec<String> = program.map(str::to_string).to_vec();
        let answer = run(SPEED, &dialect, &half(), &program, None);
        let (lines, _, found) = answer.expect("a run");
        assert_eq!(lines[4], "S450", "{end}: {found:?}");
        assert!(
            !found.iter().any(|(_, said)| handed_over(said)),
            "{end}: {found:?}"
        );
    }
}

/// The `F` a thread writes itself is its lead: Address Arithmetic on `F` leaves it on every dialect,
/// as it leaves the feed of a tap (5b-25).
#[test]
fn address_arithmetic_leaves_the_lead_a_thread_writes() {
    hold(&[
        Tap {
            entry: "fanuc-lathe/defaults",
            command: ARITHMETIC,
            program: &["G32 Z-10. F1.5", "G0 X50.", "G1 X48. F2.", "M30"],
            changed: &[(3, "G1 X48. F1.")],
            says: &[(1, "the lead of the thread (G32)")],
        },
        // The lead stands under `K`: the `F` is a feed.
        Tap {
            entry: "sinumerik-mill/defaults",
            command: ARITHMETIC,
            program: &["G33 Z-10 K2 F100", "M30"],
            changed: &[(1, "G33 Z-10 K2 F50")],
            says: &[],
        },
    ]);
}

/// On a lathe with a Fanuc control the machine builder starts the other spindles with `M` codes of
/// his own, and all of them share the word `S`: every speed that can be the tap's stays (5b-04,
/// 5b-05).
#[test]
fn a_speed_beside_an_unknown_m_code_can_be_another_spindles() {
    let lathe = "fanuc-lathe/defaults";
    const WHY: &str = "gEdit does not know M13. It may start another spindle";
    let taps = [
        Tap {
            entry: lathe,
            command: SPEED,
            program: &[
                "G99 G97 S300 M3",
                "S500 M3",
                "S1000 M13",
                "G84 Z-10. F1.25",
                "G80",
                "M30",
            ],
            changed: &[(1, "G99 G97 S150 M3")],
            says: &[(2, WHY), (3, WHY)],
        },
        // The speed stands in the block before the code.
        Tap {
            entry: lathe,
            command: SPEED,
            program: &[
                "G99 G97 S500 M3",
                "S1000",
                "M13",
                "G84 Z-10. F1.25",
                "G80",
                "M30",
            ],
            changed: &[],
            says: &[(1, WHY), (2, WHY)],
        },
        // An `S` with the same code takes the place of the one above it, whatever the code starts.
        Tap {
            entry: lathe,
            command: SPEED,
            program: &[
                "G99 G97 S500 M3",
                "S800 M13",
                "S5000 M13",
                "S1000 M13",
                "G84 Z-10. F1.25",
                "G80",
                "M30",
            ],
            changed: &[(2, "S400 M13"), (3, "S2500 M13")],
            says: &[(1, WHY), (4, WHY)],
        },
        // Each spindle keeps its last speed.
        Tap {
            entry: lathe,
            command: SPEED,
            program: &[
                "G99 G97 S500 M3",
                "S800 M203",
                "S1000 M13",
                "G84 Z-10. F1.25",
                "G80",
                "M30",
            ],
            changed: &[],
            says: &[
                (1, "gEdit does not know"),
                (2, "gEdit does not know"),
                (3, "gEdit does not know"),
            ],
        },
        Tap {
            entry: "mazak/defaults",
            command: SPEED,
            program: &[
                "S500 M3",
                "S1000 M203",
                "G84 Z-10. R2. F1250.",
                "G80",
                "M30",
            ],
            changed: &[],
            says: &[
                (1, "gEdit does not know M203"),
                (2, "gEdit does not know M203"),
            ],
        },
        // `M41` stands with the start of the main spindle, and so does its speed.
        Tap {
            entry: lathe,
            command: SPEED,
            program: &[
                "G99 G97 S500 M3 M41",
                "S1000 M3",
                "G84 Z-10. F1.25",
                "G80",
                "M30",
            ],
            changed: &[(1, "G99 G97 S250 M3 M41")],
            says: &[(2, "tapping block on line 3 (G84)")],
        },
        // The one spindle a program starts is the one that taps.
        Tap {
            entry: lathe,
            command: SPEED,
            program: &[
                "G99 G97 S500 M13",
                "S1000 M13",
                "G84 Z-10. F1.25",
                "G80",
                "M30",
            ],
            changed: &[(1, "G99 G97 S250 M13")],
            says: &[(2, "tapping block on line 3 (G84)")],
        },
    ];
    hold(&taps);
}

/// In a DIN/ISO program the `S` of `SEL TABLE "A.D"` was read as a speed that replaces the one above,
/// and the speed of the tap was scaled (5b-70).
#[test]
fn a_letter_of_a_text_is_no_speed_that_ends_the_one_of_a_tap() {
    const LEFT: &str = "the speed in force when the tapping block on line 4 (G206) runs";
    let texts = [
        r#"SEL TABLE "A.D""#,
        r#"SEL PGM "A.H""#,
        "SEL TABLE PART S500",
        "SEL TABLE S.D",
        "Q1 = S500",
    ];
    let dialect = dialect("heidenhain-iso/defaults");
    for text in texts {
        let block = format!("N20 {text} *");
        let program = lines_of(&[
            "%P G71 *",
            "N10 T4 G17 S1000 M3 *",
            &block,
            "N30 G206 Q200=2 Q201=-20 *",
            "N40 G79 *",
            "N99999999 %P G71 *",
        ]);
        let params = object(vec![("percent", Json::Int(50))]);
        let (after, _, found) = run(SPEED, &dialect, &params, &program, None).expect("a run");
        assert_eq!(after, program, "{text}: {found:?}");
        let said = found
            .iter()
            .any(|(line, message)| *line == 2 && message.contains(LEFT));
        assert!(said, "{text}: {found:?}");
    }
    // A speed gEdit reads as one still replaces the speed above it.
    let program = lines_of(&[
        "%P G71 *",
        "N10 T4 G17 S1000 M3 *",
        "N20 S500 *",
        "N30 G206 Q200=2 Q201=-20 *",
        "N40 G79 *",
        "N99999999 %P G71 *",
    ]);
    let params = object(vec![("percent", Json::Int(50))]);
    let (after, _, _) = run(SPEED, &dialect, &params, &program, None).expect("a run");
    assert_eq!(after[1], "N10 T4 G17 S500 M3 *");
    assert_eq!(after[2], "N20 S500 *");
}

/// Which spindle an `S` goes to does not depend on the block of the `M` code: the speed in force when
/// a spindle starts counts, and one written while it turns (5b-04, 5b-05).
#[test]
fn the_start_of_a_spindle_in_a_block_of_its_own_counts() {
    const M203: &str = "gEdit does not know M203. It may start another spindle";
    const LATHE: &str = "fanuc-lathe/defaults";
    const TAP: &str = "G84 Z-10. F1.25";
    let left = |entry, program, first, second| Tap {
        entry,
        command: SPEED,
        program,
        changed: &[],
        says: match (first, second) {
            (1, 3) => &[(1, M203), (3, M203)],
            (1, 4) => &[(1, M203), (4, M203)],
            (2, 3) => &[(2, M203), (3, M203)],
            _ => unreachable!(),
        },
    };
    hold(&[
        left(
            LATHE,
            &["G97 S500", "M3", "S1000 M203", TAP, "G80", "M30"],
            1,
            3,
        ),
        left(
            "mazak/defaults",
            &["S500", "M3", "S1000 M203", TAP, "G80", "M30"],
            1,
            3,
        ),
        left(
            LATHE,
            &["M3", "G97 S500", "S1000 M203", TAP, "G80", "M30"],
            2,
            3,
        ),
        left(
            LATHE,
            &["G97 S500 M3", "M203", "S1000", TAP, "G80", "M30"],
            1,
            3,
        ),
        left(
            LATHE,
            &["G97 S500", "M3", "S1000", "G0 X100.", "M203", TAP, "G80"],
            1,
            3,
        ),
        left(
            LATHE,
            &["G97 S500", "M3", "G0 X100.", "S1000", "M203", TAP, "G80"],
            1,
            4,
        ),
        // The start stands in a subprogram.
        left(
            LATHE,
            &[
                "G97 S500 M3",
                "G0 X100.",
                "S1000",
                "M98 P7",
                TAP,
                "G80",
                "M30",
                "O7",
                "M203",
                "M99",
            ],
            1,
            3,
        ),
    ]);
}

/// The speed of a spindle that surely stands still at the tap is not the speed of the tap.
#[test]
fn the_speed_of_a_spindle_that_has_stopped_is_scaled() {
    const LATHE: &str = "fanuc-lathe/defaults";
    const M13: &str = "gEdit does not know M13. It may start another spindle";
    let turn = |program, changed, says| Tap {
        entry: LATHE,
        command: SPEED,
        program,
        changed,
        says,
    };
    hold(&[
        turn(
            &[
                "G97 S900 M3",
                "G1 X1. F.2",
                "M5",
                "G97 S1000 M13",
                "G84 Z-10. F1.25",
                "G80",
            ],
            &[(1, "G97 S450 M3")],
            &[(4, M13)],
        ),
        turn(
            &[
                "G96 S200 M3",
                "G1 X1. F.2",
                "M5",
                "G97 S1000 M13",
                "G84 Z-10. F1.25",
                "G80",
            ],
            &[(1, "G96 S100 M3")],
            &[(4, M13)],
        ),
        // Started again, stopped on one way only, or not stopped at all: it may turn there.
        turn(
            &[
                "G97 S900 M3",
                "M5",
                "G97 S1000 M13",
                "M3",
                "G84 Z-10. F1.25",
                "G80",
            ],
            &[],
            &[(1, M13), (3, M13)],
        ),
        turn(
            &[
                "G97 S900 M3",
                "/M5",
                "G97 S1000 M13",
                "G84 Z-10. F1.25",
                "G80",
            ],
            &[],
            &[(1, M13), (3, M13)],
        ),
        turn(
            &[
                "G97 S900 M3",
                "IF[#1EQ1]GOTO5",
                "M5",
                "N5 G97 S1000 M13",
                "G84 Z-10. F1.25",
                "G80",
            ],
            &[],
            &[(1, M13), (4, M13)],
        ),
        turn(
            &["G97 S900 M3", "G97 S1000 M13", "G84 Z-10. F1.25", "G80"],
            &[],
            &[(1, M13), (2, M13)],
        ),
        // The code beside the S is named, not the first one of the program.
        turn(
            &[
                "G97 S900 M41",
                "G1 X1. F.2",
                "G97 S1000 M13",
                "G84 Z-10. F1.25",
                "G80",
            ],
            &[],
            &[(1, "gEdit does not know M41."), (3, M13)],
        ),
    ]);
}

/// The command halves the values and says nothing of a program in another file.
fn hands_nothing_over(entry: &'static str, taps: &[(&'static [&'static str], Changed)]) {
    for (program, changed) in taps {
        let tap = Tap {
            entry,
            command: SPEED,
            program,
            changed,
            says: &[],
        };
        let found = handed(&tap);
        assert!(found.is_empty(), "{}: {found:?}", program.join(" | "));
        hold(&[tap]);
    }
}

type Changed = &'static [(usize, &'static str)];

/// A run that leaves many values lists the first ones only. What it says about a value it has changed
/// is in the list all the same (5b-01, 5b-02, 5b-05).
#[test]
fn a_full_list_keeps_what_is_said_of_a_changed_value() {
    let listed = |entry: &str, command: &str, left: &[&str], below: &[&str], texts: &[&str]| {
        let mut program: Vec<&str> = Vec::new();
        for _ in 0..600 / left.len() {
            program.extend(left);
        }
        program.extend(below);
        let program = lines_of(&program);
        let (_, message, found) =
            run(command, &dialect(entry), &halving(command), &program, None).expect("a run");
        assert!(message.contains("not listed"), "{message}");
        for text in texts {
            let said = found.iter().filter(|(_, said)| said.contains(text)).count();
            assert_eq!(said, 1, "{command}, {text}: {message}");
        }
        let lines: Vec<i64> = found.iter().map(|(line, _)| *line).collect();
        assert!(lines.is_sorted(), "{command}: {lines:?}");
    };
    const MILL: &str = "fanuc-gcode/defaults";
    listed(
        MILL,
        SPEED,
        &["S500 M3", "G84 X1. Z-9. F625.", "G80"],
        &["S999 M3", "G1 X1. F100.", "M98 P77"],
        &["M98 P77 calls a program or a part that is not in this file. S999 (line 601) was scaled"],
    );
    listed(
        MILL,
        FEED,
        &["G84 X1. Z-9. F625."],
        &["G80", "G1 X1. F100.", "M98 P77"],
        &["M98 P77 calls a program or a part that is not in this file. F100. (line 602) was scaled"],
    );
    listed(
        MILL,
        ARITHMETIC,
        &["G84 X1. Z-9. F625."],
        &["G80", "G1 X1. F100.", "M98 P77"],
        &["M98 P77 calls a program or a part that is not in this file. F100. (line 602) was changed"],
    );
    // The tap may still be on at `M99`.
    listed(
        MILL,
        SPEED,
        &["S500 M3", "G84 X1. Z-9. F625.", "G80"],
        &["G84 X1. Z-9. F625. S400", "/G80", "S999", "M99"],
        &["The program can come back here to one of another file"],
    );
    listed(
        "fanuc-lathe/defaults",
        SPEED,
        &["G50 S3000"],
        &[
            "M1",
            "S900 M3",
            "G1 X1. F.2",
            "M5",
            "S800 M13",
            "G1 X2. F.2",
            "S700 M13",
            "M30",
        ],
        &["belong to more than one spindle"],
    );
    // The speed of a thread is scaled, and its block says so.
    listed(
        "fanuc-lathe/defaults",
        SPEED,
        &["S500 M3", "G84 Z-9. F1.25", "G80 M5"],
        &["S700 M3", "G32 Z-9. F1.5", "M30"],
        &["which was scaled on line 601"],
    );
}

/// `G67` ends the call at every move and `M97` the interrupt program: a value written below them is
/// not in force in that program (5b-01).
#[test]
fn a_value_below_the_end_of_a_later_call_is_not_handed_over() {
    const MILL: &str = "fanuc-gcode/defaults";
    let half: &[(usize, &str)] = &[(5, "S250 M3")];
    hands_nothing_over(
        MILL,
        &[
            (
                &["O1", "G66 P9010", "X1.", "G67", "S500 M3", "G1 X2.", "M30"],
                half,
            ),
            (
                &["O1", "M96 P9010", "X1.", "M97", "S500 M3", "G1 X2.", "M30"],
                half,
            ),
            (
                &[
                    "G66 P9010",
                    "G66 P9011",
                    "X1.",
                    "G67",
                    "G67",
                    "S500 M3",
                    "G1 X2.",
                ],
                &[(6, "S250 M3")],
            ),
        ],
    );
    let said = |program, changed, says| Tap {
        entry: MILL,
        command: SPEED,
        program,
        changed,
        says,
    };
    hold(&[
        // The call is still on: the value is named.
        said(
            &[
                "O1",
                "G66 P9010",
                "X1.",
                "X3.",
                "S500 M3",
                "G1 X2.",
                "G67",
                "M30",
            ],
            half,
            &[(2, "S500 (line 5) was scaled")],
        ),
        said(
            &[
                "O1",
                "M96 P9010",
                "X1.",
                "X3.",
                "S500 M3",
                "G1 X2.",
                "M97",
                "M30",
            ],
            half,
            &[(2, "a speed that can be in force then was scaled")],
        ),
        // One of two calls has ended, and the end may not run.
        said(
            &[
                "G66 P9010",
                "G66 P9011",
                "X1.",
                "G67",
                "S500 M3",
                "G1 X2.",
                "G67",
            ],
            half,
            &[(1, "S500 (line 5) was scaled")],
        ),
        said(
            &["O1", "G66 P9010", "X1.", "/G67", "S500 M3", "G1 X2.", "M30"],
            half,
            &[(2, "S500 (line 5) was scaled")],
        ),
    ]);
}

/// More than one blank stands between the words of a Klartext call, and Sinumerik `G34` writes the
/// lead with `K` and its change with `F` (840D sl NC programming, SW 4.94, p. 227-229).
#[test]
fn blanks_in_a_call_and_the_change_of_a_lead() {
    hold(&[
        Tap {
            entry: "heidenhain-iso/defaults",
            command: SPEED,
            program: &[
                "%P G71 *",
                "N10 T4 G17 S1000 M3 *",
                "N20 CALL  PGM  B.H *",
                "N99999999 %P G71 *",
            ],
            changed: &[(2, "N10 T4 G17 S500 M3 *")],
            says: &[(3, "S1000 (line 2) was scaled")],
        },
        Tap {
            entry: "sinumerik/defaults",
            command: ARITHMETIC,
            program: &["G95 G1 X0 Z5 F1.5", "G34 Z-10 K2 F0.1"],
            changed: &[(1, "G95 G1 X0 Z5 F0.75")],
            says: &[(2, "F0.1: the change of the lead of the thread (G34)")],
        },
    ]);
}

/// A program part repeat runs the lines above it again, down to its own block: they are in this file,
/// and the call of another program behind it is the one that is named. The jump to the program start
/// calls nothing (840D sl/828D Arbeitsvorbereitung, 2013, p. 96-97).
#[test]
fn a_part_that_is_repeated_from_below_is_in_this_file() {
    const TOOL: &[(usize, &str)] = &[(1, "TOOL CALL 1 Z S1600")];
    hands_nothing_over(
        "heidenhain-klartext/defaults",
        &[
            (
                &[
                    "TOOL CALL 1 Z S3200",
                    "LBL 1",
                    "L X+1 F100",
                    "CALL LBL 1 REP2",
                    "M30",
                ],
                TOOL,
            ),
            (
                &[
                    "TOOL CALL 1 Z S3200",
                    "LBL \"ROW\"",
                    "L X+1 F100",
                    "CALL LBL \"ROW\"",
                    "M30",
                ],
                TOOL,
            ),
        ],
    );
    hands_nothing_over(
        "heidenhain-iso/defaults",
        &[(
            &[
                "%P G71 *",
                "N10 T4 G17 S1000 M3 *",
                "N20 G98 L1 *",
                "N30 G01 X+1 F100 *",
                "N40 L1,2 *",
                "N99999999 %P G71 *",
            ],
            &[(2, "N10 T4 G17 S500 M3 *")],
        )],
    );
    hands_nothing_over(
        "haas/defaults",
        &[(
            &["S500 M3", "N100 G1 X1. F100.", "M97 P100", "M30"],
            &[(1, "S250 M3")],
        )],
    );
    hands_nothing_over(
        "sinumerik-mill/defaults",
        &[(&["S500 M3", "G1 X1", "GOTOS"], &[(1, "S250 M3")])],
    );
    let tap = |command, changed| Tap {
        entry: "heidenhain-klartext/defaults",
        command,
        program: &[
            "TOOL CALL 1 Z S3200",
            "L Z+5 F200",
            "LBL 1",
            "L X+1",
            "CALL LBL 1 REP2",
            "CALL PGM B",
            "M30",
        ],
        changed,
        says: &[(
            6,
            "CALL PGM B calls a program or a part that is not in this file",
        )],
    };
    let programs = [
        tap(SPEED, TOOL),
        tap(FEED, &[(2, "L Z+5 F100")]),
        tap(ARITHMETIC, &[(2, "L Z+5 F100")]),
    ];
    for tap in &programs {
        assert_eq!(handed(tap).len(), 1, "{:?}", handed(tap));
    }
    hold(&programs);
}

/// On a Sinumerik a name alone in a block calls the program of that name. The statements of the
/// control are no programs, and a cycle of the control that gEdit does not know is named as one
/// (840D sl NC programming, SW 4.94, p. 1241-1275).
#[test]
fn a_name_alone_calls_a_program_but_a_statement_of_the_control_does_not() {
    const MILL: &str = "sinumerik-mill/defaults";
    const CALLS: &str = "calls a program or a part that is not in this file. S500 (line 1)";
    let half: &[(usize, &str)] = &[(1, "S250 M3")];
    let said = |program, says| Tap {
        entry: MILL,
        command: SPEED,
        program,
        changed: half,
        says,
    };
    hold(&[
        said(&["S500 M3", "TAPSUB", "G1 X1", "M30"], &[(2, CALLS)]),
        said(
            &["S500 M3", "N20 tapsub ; now", "G1 X1", "M30"],
            &[(2, CALLS)],
        ),
        said(&["S500 M3", "/TAPSUB", "G1 X1", "M30"], &[(2, CALLS)]),
        // The statement above the call is not the one that is named.
        said(
            &[
                "S500 M3",
                "GROUP_BEGIN(0,\"X\",0,0)",
                "WALIMON",
                "TAPSUB(3)",
                "M30",
            ],
            &[(4, "TAPSUB calls a program or a part")],
        ),
        said(
            &["S500 M3", "CYCLE899(1,2)", "TAPSUB", "M30"],
            &[
                (
                    2,
                    "gEdit does not know what the cycle CYCLE899 does. S500 (line 1)",
                ),
                (3, CALLS),
            ],
        ),
        said(
            &["S500 M3", "MCALL POCKET1(1,2)", "X1", "MCALL", "M30"],
            &[(2, "gEdit does not know what the cycle")],
        ),
    ]);
    hands_nothing_over(
        MILL,
        &[
            (
                &["S500 M3", "GROUP_BEGIN(0,\"X\",0,0)", "G1 X1", "M30"],
                half,
            ),
            (
                &[
                    "S500 M3",
                    "WORKPIECE(,\"\",,\"BOX\",112,0,-10,-80,0,0,100,100)",
                    "G1 X1",
                    "M30",
                ],
                half,
            ),
            (&["S500 M3", "SETAL(65000)", "G1 X1", "M30"], half),
            (
                &["S500 M3", "WRITE(ERR,\"LOG\",\"T\")", "G1 X1", "M30"],
                half,
            ),
            (&["S500 M3", "MMC(\"X\",\"A\")", "G1 X1", "M30"], half),
            (&["S500 M3", "COUPDEF(S2,S1,1,1)", "G1 X1", "M30"], half),
            (&["S500 M3", "COUPON(S2,S1)", "G1 X1", "M30"], half),
            (&["S500 M3", "TRAILON(V,Y)", "G1 X1", "M30"], half),
            (&["S500 M3", "LEADON(X,Y)", "G1 X1", "M30"], half),
            (&["S500 M3", "SPCON(1)", "G1 X1", "M30"], half),
            (&["S500 M3", "GETD(X)", "G1 X1", "M30"], half),
            (&["S500 M3", "WALIMON", "G1 X1", "M30"], half),
            (&["S500 M3", "BRISK", "G1 X1", "M30"], half),
            (&["S500 M3", "STOPRE", "G1 X1", "M30"], half),
        ],
    );
}

/// Sinumerik `G70` switches the positions to inch, and `F` stays in the basic system of the control
/// (840D sl/828D Grundlagen, 2013, p. 166-167); `G700` switches both. A machine where `F120` counts
/// tenths of an inch a minute in an inch program, and millimetres a minute in a metric one, shows
/// the difference (5b-15).
#[test]
fn a_feed_below_g70_is_read_in_the_basic_system() {
    let mut dialect = dialect("sinumerik-mill/defaults");
    let real = load(&fixtures().join("resolved/effective/okuma-osp-mill/preset-okuma-real.json"));
    let input = real.get("machine").get("params").get("numberInput");
    assert_eq!(input.get("mode").as_str(), Some("increment"));
    let mut params = dialect.machine.get("params").as_obj().unwrap().clone();
    params.insert("numberInput", input.clone());
    let mut machine = dialect.machine.as_obj().unwrap().clone();
    machine.insert("params", Json::Obj(params));
    let source = object(vec![("numberInput", Json::from("machine"))]);
    machine.insert("source", source);
    dialect.machine = Json::Obj(machine);
    let line = |command: &str, params: Vec<(&str, Json)>, code: &str| {
        let program = lines_of(&[code, "G94 G1 X1. F120", "M30"]);
        let (text, _, found) =
            run(command, &dialect, &object(params), &program, None).expect("a run");
        assert!(!text[1].is_empty(), "{found:?}");
        text[1].clone()
    };
    let limit = || vec![("percent", Json::Int(100)), ("maxFeed", Json::Int(100))];
    assert_eq!(line(FEED, limit(), "G71"), "G94 G1 X1. F100");
    assert_eq!(line(FEED, limit(), "G70"), "G94 G1 X1. F100");
    assert_eq!(line(FEED, limit(), "G700"), "G94 G1 X1. F120");
    let add = || {
        vec![
            ("operation", Json::from("add")),
            ("operand", Json::Int(10)),
            ("addresses", Json::Arr(vec![Json::from("F")])),
        ]
    };
    assert_eq!(line(ARITHMETIC, add(), "G71"), "G94 G1 X1. F130");
    assert_eq!(line(ARITHMETIC, add(), "G70"), "G94 G1 X1. F130");
    assert_eq!(line(ARITHMETIC, add(), "G700"), "G94 G1 X1. F220");
}

/// A profile of the user that extends a shipped one has an id of its own and the members of its
/// parent: the rules above hold there too (5b-04).
#[test]
fn an_own_profile_keeps_the_rules_of_the_one_it_extends() {
    let own = |entry: &str| {
        let mut dialect = dialect(entry);
        let mut profile = dialect.profile.as_obj().expect("a profile").clone();
        let parent = profile.get("id").cloned().unwrap_or(Json::Null);
        profile.insert("id", Json::from("my-machine"));
        profile.insert("extends", parent);
        dialect.profile = Json::Obj(profile);
        dialect
    };
    let left = |entry: &str, command: &str, program: &[&str]| {
        let lines = lines_of(program);
        let answer = run(command, &own(entry), &halving(command), &lines, None);
        let (text, _, found) = answer.expect("a run");
        let changed = (1..).zip(text.iter().zip(&lines));
        let changed = changed.filter(|(_, (new, old))| new != old);
        let changed: Vec<i64> = changed.map(|(line, _)| line).collect();
        (
            changed,
            found.iter().map(|(line, _)| *line).collect::<Vec<_>>(),
        )
    };
    let two = [
        "G97 S500 M3",
        "G97 S1000 M203",
        "G84 Z-10. R2. F1.25",
        "G80",
    ];
    for entry in ["fanuc-lathe/defaults", "mazak/defaults"] {
        assert_eq!(left(entry, SPEED, &two), (vec![], vec![1, 2]), "{entry}");
    }
    // Series T has the mark of its parent, the Fanuc lathe, and reads its own codes.
    let known = [
        "G97 S900 M3",
        "G97 S500 M3",
        "G97 S1000 M203",
        "G84 Z-10. F1.25",
        "G80",
    ];
    for dialect in [dialect("mazak-t/defaults"), own("mazak-t/defaults")] {
        let (_, _, found) = run(SPEED, &dialect, &half(), &lines_of(&known), None).expect("a run");
        let said: Vec<&(i64, String)> = found.iter().collect();
        assert!(said.iter().any(|(line, _)| *line == 3), "{said:?}");
        assert!(
            said.iter()
                .all(|(_, text)| !text.contains("gEdit does not know M")),
            "{said:?}"
        );
    }
    // On a mill one spindle takes the `S`.
    assert_eq!(left("fanuc-gcode/defaults", SPEED, &two).0, [1]);
    // The feed of a tap that writes none stays, whatever the id says about the manual.
    let modal = ["G98 G97 S500 M3", "G1 Z5. F625.", "G84 Z-10.", "G80"];
    assert_eq!(
        left("fanuc-lathe/defaults", FEED, &modal),
        (vec![], vec![2])
    );
}

/// Speeds of more than one spindle are scaled together, and one finding says which they are (5d-23).
#[test]
fn a_run_says_when_it_scales_the_speeds_of_more_than_one_spindle() {
    let several = |entry: &str, program: &[&str]| -> Vec<(i64, String)> {
        let answer = run(SPEED, &dialect(entry), &half(), &lines_of(program), None);
        let (_, _, found) = answer.expect("a run");
        let found = found.into_iter();
        found
            .filter(|(_, said)| said.contains("more than one spindle"))
            .collect()
    };
    let found = several(
        "mazak-t/defaults",
        &["S400 M3", "S2000 M203", "S600 M3", "M30"],
    );
    let said =
        "The speeds this run scaled belong to more than one spindle: S400 in line 1 (the main \
                spindle) and S2000 in line 2 (the milling spindle). They share the word S, so this \
                command scales them together. To scale one spindle only, select its lines and run \
                the command again.";
    assert_eq!(found, [(2, said.to_string())]);
    // The spindle starts in a block of its own.
    for program in [
        &["S500", "M3", "S1000 M203", "M30"][..],
        &["S500 M3", "G0 X100.", "S1000", "M203", "M30"],
    ] {
        for entry in ["mazak-t/defaults", "fanuc-lathe/defaults", "mazak/defaults"] {
            let found = several(entry, program);
            assert_eq!(found.len(), 1, "{entry} {program:?}: {found:?}");
        }
    }
    let found = several("fanuc-lathe/defaults", &["S400 M3", "S2000 M13", "M30"]);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0]
            .1
            .contains("M13 may start another spindle, gEdit does not know this code"),
        "{found:?}"
    );
    for (entry, program) in [
        ("fanuc-lathe/defaults", ["S400 M3", "S2000 M3", "M30"]),
        ("fanuc-gcode/defaults", ["S400 M3", "S2000 M13", "M30"]),
    ] {
        assert_eq!(several(entry, &program), [], "{entry}");
    }
}

/// A spindle that starts without a speed of its own can take the last `S` of the program, which was
/// written for the other spindle, or go on with its own last one: no manual says which. Both stay,
/// and no other speed does (5b-74).
#[test]
fn a_spindle_that_starts_again_without_a_speed_can_take_the_last_one() {
    const T: &str = "mazak-t/defaults";
    const MAY: &str = "may be the speed of the tapping block on line";
    const TAP: &str = "G84 Z-10. F1.";
    let turn = |program, changed, says| Tap {
        entry: T,
        command: SPEED,
        program,
        changed,
        says,
    };
    hold(&[
        turn(
            &["S700 M203", "M205", "M3", "S600 M203", TAP, "G80", "M30"],
            &[],
            &[(1, MAY), (4, MAY)],
        ),
        turn(
            &["S500 M3", "M203", "S600 M3", TAP, "G80", "M30"],
            &[],
            &[(1, MAY), (3, MAY)],
        ),
        // The start stands in a subprogram, or may not run.
        turn(
            &[
                "O1",
                "S700 M203",
                "M205",
                "M98 P2",
                "S600 M203",
                TAP,
                "G80",
                "M30",
                "O2",
                "M3",
                "M99",
            ],
            &[],
            &[(2, MAY), (5, MAY)],
        ),
        turn(
            &["S700 M203", "M205", "/M3", "S600 M203", TAP, "G80", "M30"],
            &[],
            &[(1, MAY), (4, MAY)],
        ),
        // The speeds before and behind the one in force at that start are no tap's.
        turn(
            &[
                "S800 M203",
                "S700 M203",
                "M205",
                "M3",
                "S900 M203",
                "S600 M203",
                TAP,
                "G80",
                "M30",
            ],
            &[(1, "S400 M203"), (5, "S450 M203")],
            &[(2, MAY), (6, MAY)],
        ),
        // The spindle got a speed of its own, or stands still at the tap.
        turn(
            &[
                "S700 M203",
                "M205",
                "S400 M3",
                "S600 M203",
                TAP,
                "G80",
                "M30",
            ],
            &[(1, "S350 M203")],
            &[(3, MAY), (4, MAY)],
        ),
        turn(
            &[
                "S700 M203",
                "M205",
                "M3",
                "S500 M3",
                "S600 M203",
                TAP,
                "G80",
                "M30",
            ],
            &[(1, "S350 M203")],
            &[(4, MAY), (5, MAY)],
        ),
        turn(
            &[
                "S700 M203",
                "M205",
                "M3",
                "G1 X1. F.2",
                "M5",
                "S600 M203",
                TAP,
                "G80",
                "M30",
            ],
            &[(1, "S350 M203")],
            &[(6, MAY)],
        ),
        // It takes up its own speed again.
        turn(
            &["S700 M3", "M5", "M3", "S500 M3", TAP, "G80", "M30"],
            &[(1, "S350 M3")],
            &[(4, "is the speed in force when the tapping block")],
        ),
        // The same on the lathe whose other spindles gEdit does not know by name.
        Tap {
            entry: "fanuc-lathe/defaults",
            command: SPEED,
            program: &[
                "G97 S700 M203",
                "M3",
                "S900 M203",
                "S600 M203",
                TAP,
                "G80",
                "M30",
            ],
            changed: &[(3, "S450 M203")],
            says: &[
                (1, "gEdit does not know M203"),
                (4, "gEdit does not know M203"),
            ],
        },
    ]);
}

/// A plain `S` in front of `SETMS(1)` is the speed of spindle 1 where the machine starts with it,
/// and an `S1=` above it is where the machine starts with another one: both stay (5b-75).
#[test]
fn a_plain_speed_before_the_main_spindle_is_chosen_by_its_number_is_left() {
    const TAP: &str = "G63 Z-10 F100";
    const IS: &str = "is the speed in force when the tapping block on line";
    const CAN: &str = "can be the speed in force when the tapping block on line";
    for entry in ["sinumerik/defaults", "sinumerik-mill/defaults"] {
        let turn = |program, changed, says| Tap {
            entry,
            command: SPEED,
            program,
            changed,
            says,
        };
        hold(&[
            turn(
                &["S1=600 M1=3", "S1000", "SETMS(1)", TAP, "M30"],
                &[],
                &[(1, CAN), (2, CAN)],
            ),
            turn(
                &[
                    "S1=600 M1=3",
                    "S1000",
                    "SETMS(2)",
                    "S300",
                    "SETMS(1)",
                    TAP,
                    "M30",
                ],
                &[],
                &[(1, CAN), (2, CAN)],
            ),
            // One speed alone, as before: the last one that can be the master spindle's.
            turn(
                &["S500 M3", "S1000", "SETMS(1)", TAP, "M30"],
                &[(1, "S250 M3")],
                &[(2, IS)],
            ),
            turn(
                &["S1000", "S1=600 M1=3", "SETMS(1)", TAP, "M30"],
                &[(1, "S500")],
                &[(2, IS)],
            ),
            turn(
                &["S1000", "SETMS(1)", "S1=600 M1=3", TAP, "M30"],
                &[(1, "S500")],
                &[(3, IS)],
            ),
            turn(
                &["S1=600 M1=3", "S1000", "SETMS(1)", "S700", TAP, "M30"],
                &[(1, "S1=300 M1=3"), (2, "S500")],
                &[(4, IS)],
            ),
            turn(
                &["S1=600 M1=3", "SETMS(1)", "S1000", TAP, "M30"],
                &[(1, "S1=300 M1=3")],
                &[(3, IS)],
            ),
            // The speed of another spindle that is chosen, and no choice at all.
            turn(
                &["S2=600 M2=3", "S1000", "SETMS(2)", TAP, "M30"],
                &[(2, "S500")],
                &[],
            ),
            turn(
                &["S1=600 M1=3", "S1000", TAP, "M30"],
                &[(1, "S1=300 M1=3")],
                &[(2, IS)],
            ),
        ]);
    }
}

/// `GOTOS` behind an `IF` goes back to the start of the program like the one alone in its block, so a
/// tap up there runs at the speed in force at the jump (5b-76).
#[test]
fn a_jump_to_the_program_start_behind_a_condition_is_followed() {
    const CAN: &str = "can be the speed in force when the tapping block on line 1 (G63) runs";
    for entry in ["sinumerik/defaults", "sinumerik-mill/defaults"] {
        let turn = |program, changed, says| Tap {
            entry,
            command: SPEED,
            program,
            changed,
            says,
        };
        const TAP: &str = "G63 Z-10 F100";
        hold(&[
            turn(
                &[TAP, "S500 M3", "G1 X1", "IF R1==1 GOTOS", "S600", "M30"],
                &[(5, "S300")],
                &[(2, CAN)],
            ),
            turn(
                &[TAP, "S500 M3", "G1 X1", "GOTOS", "S600", "M30"],
                &[(5, "S300")],
                &[(2, CAN)],
            ),
            // The `IF` of the jump opens no branch: the `ENDIF` is that of the one above.
            turn(
                &[
                    TAP,
                    "IF R2==1",
                    "S500 M3",
                    "IF R1==1 GOTOS",
                    "S600",
                    "ENDIF",
                    "M30",
                ],
                &[(5, "S300")],
                &[(3, CAN)],
            ),
            // Another jump behind the condition goes where it did.
            turn(
                &[
                    TAP,
                    "S500 M3",
                    "IF R1==1 GOTOF END1",
                    "S600",
                    "END1:",
                    "M30",
                ],
                &[(2, "S250 M3"), (4, "S300")],
                &[],
            ),
        ]);
    }
}

/// A statement of the control behind `DO` or `IF` calls no program (5b-76); a name the control does
/// not keep for itself still may.
#[test]
fn a_statement_of_a_synchronized_action_calls_no_program() {
    for entry in ["sinumerik/defaults", "sinumerik-mill/defaults"] {
        for command in [SPEED, FEED, ARITHMETIC] {
            let said = |block: &'static str| -> Vec<(i64, String)> {
                let program = lines_of(&["S500 M3", "G1 X1 F500", block, "M30"]);
                let answer = run(command, &dialect(entry), &halving(command), &program, None);
                let (lines, _, found) = answer.unwrap();
                assert_ne!(lines, program, "{entry} {command}: {block}");
                found.into_iter().filter(|(line, _)| *line == 3).collect()
            };
            for block in [
                "WHEN $AA_IW[X]>5 DO DELDTG",
                "WHENEVER R1>2 DO RDISABLE",
                "DO RDISABLE",
                "WHEN R1==1 DO STOPREOF",
                "ID=1 WHENEVER R1>2 DO STOPRE",
                "IF R1==1 GOTOS",
                "GOTOS",
            ] {
                assert_eq!(said(block), [], "{entry} {command}: {block}");
            }
            for block in ["DO MYCYC", "MYCYC"] {
                let found = said(block);
                assert!(
                    found.iter().any(|(_, said)| handed_over(said)),
                    "{entry} {command}: {block}: {found:?}"
                );
            }
        }
    }
}

/// The finding at a call away names what is in force there (5b-78): not a value the program writes
/// after the call, and not the `S` of a spindle that stands still.
#[test]
fn a_call_of_another_program_names_the_value_in_force() {
    let case = |entry, program: &'static [&'static str]| {
        let tap = Tap {
            entry,
            command: SPEED,
            program,
            changed: &[],
            says: &[],
        };
        handed(&tap)
    };
    for entry in [
        "brother/defaults",
        "fanuc-gcode/defaults",
        "fanuc-lathe/defaults",
    ] {
        // `O1` is called above and below the `S500`; it comes back to the block that called it.
        let later = &[
            "O9", "M98 P1", "M98 P77", "S500 M3", "M98 P1", "M30", "O1", "G1 X1.", "M99",
        ];
        assert_eq!(case(entry, later), [], "{entry}");
        let before = &[
            "O9", "S400 M3", "M98 P1", "M98 P77", "S500 M3", "M98 P1", "M30", "O1", "G1 X1.", "M99",
        ];
        let found = case(entry, before);
        assert_eq!(found.len(), 1, "{entry}: {found:?}");
        assert_eq!(found[0].0, 4, "{entry}");
        let said = "S400 (line 2) was scaled and is in force there";
        assert!(found[0].1.contains(said), "{entry}: {found:?}");
        // The call away stands in the program that is called twice: both speeds.
        let inside = &[
            "O9", "S400 M3", "M98 P1", "S500 M3", "M98 P1", "M30", "O1", "M98 P77", "M99",
        ];
        let found = case(entry, inside);
        assert_eq!(found.len(), 1, "{entry}: {found:?}");
        let said = "S400 (line 2) and S500 (line 4) were scaled and can be in force there";
        assert!(found[0].1.contains(said), "{entry}: {found:?}");
    }
    let klartext = &[
        "0 BEGIN PGM A MM",
        "1 CALL PGM B",
        "2 TOOL CALL 1 Z S900",
        "3 CALL PGM B",
        "4 END PGM A MM",
    ];
    let found = case("heidenhain-klartext/defaults", klartext);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, 4, "{found:?}");
    // `M5` has stopped the spindle of S900, and S1000 stays as written because of the tap.
    let stopped = &[
        "G97 S900 M3",
        "M5",
        "G97 S1000 M13",
        "G84 Z-10. F1.",
        "G80",
        "M98 P77",
        "M30",
    ];
    assert_eq!(case("fanuc-lathe/defaults", stopped), []);
    // It stands still, but its `S` is the last one of the program; and it turns.
    for program in [
        &["G97 S900 M3", "M5", "M98 P77", "M30"][..],
        &["G97 S900 M3", "G97 S1000 M13", "M98 P77", "M30"],
    ] {
        let found = case("fanuc-lathe/defaults", program);
        assert_eq!(found.len(), 1, "{program:?}: {found:?}");
        assert!(found[0].1.contains("S900 (line 1)"), "{found:?}");
    }
}

/// Address Arithmetic says a call of a program once (5b-78), and calls no statement of the control a
/// program.
#[test]
fn address_arithmetic_has_one_row_for_a_call() {
    let on = |entry: &str, addresses: &[&str], block: &'static str| -> Vec<String> {
        let program = lines_of(&["G1 X10. F500", block, "M30"]);
        let addresses = addresses.iter().map(|word| Json::from(*word)).collect();
        let params = object(vec![
            ("operation", Json::from("multiply")),
            ("operand", Json::Float(0.5)),
            ("addresses", Json::Arr(addresses)),
        ]);
        let answer = run(ARITHMETIC, &dialect(entry), &params, &program, None);
        let (lines, _, found) = answer.unwrap();
        assert_ne!(lines, program, "{entry}: {block}");
        let at = found.into_iter().filter(|(line, _)| *line == 2);
        at.map(|(_, said)| said).collect()
    };
    const NOT: &str = "the program it calls is not changed";
    for (entry, block) in [
        ("sinumerik/defaults", "TAPSUB"),
        ("sinumerik-mill/defaults", "L77"),
        ("fanuc-gcode/defaults", "M98 P77"),
    ] {
        let found = on(entry, &["F"], block);
        assert_eq!(found.len(), 1, "{entry}: {found:?}");
        assert!(handed_over(&found[0]), "{entry}: {found:?}");
        // The positions of that program are not changed either, and no row but this one says it.
        let found = on(entry, &["X", "F"], block);
        assert!(found.iter().any(|said| said.contains(NOT)), "{found:?}");
        let found = on(entry, &["X"], block);
        assert_eq!(found.len(), 1, "{entry}: {found:?}");
        assert!(found[0].contains(NOT), "{entry}: {found:?}");
    }
    for block in [
        "WRITE(R1,\"A\",\"B\")",
        "FGROUP(X,Y)",
        "WORKPIECE(,\"\",,\"BOX\",112,0,-20,-80,0,0,100,100)",
        "GOTOS",
        "IF R1==1 GOTOS",
        "WALIMON",
    ] {
        for addresses in [&["F"][..], &["X"]] {
            let found = on("sinumerik-mill/defaults", addresses, block);
            let calls = |said: &String| said.contains(NOT) || handed_over(said);
            assert!(!found.iter().any(calls), "{block}: {found:?}");
        }
    }
}

/// A cycle gEdit does not know, or a program run as a cycle, may tap: the `S` and the `F` in force
/// at its call are changed, and a finding says so, once a run (5b-73).
#[test]
fn a_changed_value_at_the_call_of_an_unknown_cycle_is_said() {
    const CALL: &str = "3 L X+1 Y+1 R0 FMAX M99";
    let klartext = |command, program| Tap {
        entry: "heidenhain-klartext/defaults",
        command,
        program,
        changed: &[],
        says: &[],
    };
    let told = |tap: Tap, line: i64, cycle: &str, value: &str| {
        let what = tap.program.join(" | ");
        let found = handed(&tap);
        assert_eq!(found.len(), 1, "{what}: {found:?}");
        assert_eq!(found[0].0, line, "{what}: {found:?}");
        let cycle = format!("gEdit does not know what the cycle {cycle} does. {value} (line ");
        assert!(found[0].1.contains(&cycle), "{what}: {found:?}");
    };
    for (command, value) in [(SPEED, "S1000"), (FEED, "F300"), (ARITHMETIC, "F300")] {
        for (program, line, cycle) in [
            (
                &[
                    "1 TOOL CALL 1 Z S1000 F300",
                    "2 CYCL DEF 380 OWN Q200=2",
                    CALL,
                ][..],
                3,
                "CYCL DEF 380",
            ),
            (
                &[
                    "1 TOOL CALL 1 Z S1000 F300",
                    "2 CYCL DEF 380 OWN ~",
                    "Q200=2 ;SET-UP CLEARANCE",
                    CALL,
                    "4 L X+5 M99",
                ],
                4,
                "CYCL DEF 380",
            ),
            (
                &[
                    "1 TOOL CALL 1 Z S1000 F300",
                    "2 SEL CYCLE \"OWN.H\"",
                    "3 CYCL CALL M3",
                ],
                3,
                "SEL CYCLE",
            ),
            (
                &[
                    "1 TOOL CALL 1 Z S1000 F300",
                    "2 CYCL DEF 12.0 PGM CALL",
                    "3 CYCL DEF 12.1 PGM OWN.H",
                    "4 L X+1 Y+1 R0 FMAX M89",
                    "5 L X+5",
                ],
                4,
                "CYCL DEF 12",
            ),
            // The definition stands in a part that is called.
            (
                &[
                    "1 TOOL CALL 1 Z S1000 F300",
                    "2 CALL LBL 1",
                    CALL,
                    "4 M30",
                    "5 LBL 1",
                    "6 CYCL DEF 380 OWN Q200=2",
                    "7 LBL 0",
                ],
                3,
                "CYCL DEF 380",
            ),
        ] {
            told(klartext(command, program), line, cycle, value);
        }
        for program in [
            // It is never called, or another cycle is defined before the call.
            &[
                "1 TOOL CALL 1 Z S1000 F300",
                "2 CYCL DEF 380 OWN Q200=2",
                "3 L X+1 Y+1 R0 F200",
            ][..],
            &[
                "1 TOOL CALL 1 Z S1000 F300",
                "2 CYCL DEF 380 OWN Q200=2",
                "2 CYCL DEF 200 DRILLING Q200=2",
                CALL,
            ],
            // The manual says what these do: a slot, a pocket, a probe that runs by itself.
            &[
                "1 TOOL CALL 1 Z S1000 F300",
                "2 CYCL DEF 275 TROCHOIDAL SLOT Q200=2",
                CALL,
            ],
            &[
                "1 TOOL CALL 1 Z S1000 F300",
                "2 CYCL DEF 4.0 POCKET MILLING",
                CALL,
            ],
            &[
                "1 TOOL CALL 1 Z S1000 F300",
                "2 CYCL DEF 200 DRILLING Q200=2",
                "2 CYCL DEF 499 PROBE Q200=2",
                CALL,
            ],
            // The values stand below the last call.
            &[
                "1 CYCL DEF 380 OWN Q200=2",
                "2 L X+1",
                "3 TOOL CALL 1 Z S1000 F300",
            ],
        ] {
            let tap = klartext(command, program);
            let found = handed(&tap);
            assert_eq!(found, [], "{command}: {program:?}");
        }
    }
    let iso = |program| Tap {
        entry: "heidenhain-iso/defaults",
        command: SPEED,
        program,
        changed: &[],
        says: &[],
    };
    told(
        iso(&["N10 T1 G17 S1000 *", "N20 G380 Q200=2 *", "N30 G79 *"]),
        3,
        "G380",
        "S1000",
    );
    told(
        iso(&[
            "N10 T1 G17 S1000 *",
            "N20 G39 P01 OWN *",
            "N30 G00 X+1 M99 *",
        ]),
        3,
        "G39",
        "S1000",
    );
    let drill = iso(&["N10 T1 G17 S1000 *", "N20 G200 Q200=2 *", "N30 G79 *"]);
    assert_eq!(handed(&drill), []);
}

/// A block above the selection writes an `F` with a code gEdit does not know: the whole program gets
/// a finding there, so the selection says it too (5b-09).
#[test]
fn a_selection_below_an_unknown_code_with_a_feed_says_so() {
    let above = |program: &[&str], part: (usize, usize)| -> Vec<(i64, String)> {
        let program = lines_of(program);
        let dialect = dialect("fanuc-gcode/defaults");
        let answer = run(FEED, &dialect, &half(), &program, Some(part));
        let (lines, _, found) = answer.unwrap();
        assert_ne!(lines, program[part.0 - 1..part.1], "{program:?}");
        let said = |said: &str| said.contains("G777");
        found.into_iter().filter(|(_, text)| said(text)).collect()
    };
    let program = [
        "O1",
        "S500 M3",
        "G777 X1. F200.",
        "X2. F150.",
        "G0 X0.",
        "G1 X1. F100.",
        "M30",
    ];
    let found = above(&program, (4, 6));
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, 4);
    let said = "The block on line 3, which is not selected, writes an F with G777";
    assert!(found[0].1.contains(said), "{found:?}");
    assert_eq!(above(&program, (6, 6)).len(), 1);
    // The whole program has its own finding, and so has a selection with the block of the code.
    for part in [(1, 7), (3, 4)] {
        let found = above(&program, part);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].0, 3, "{found:?}");
        assert!(found[0].1.contains("F200. is not scaled"), "{found:?}");
    }
    // Silent: a code without an `F`, one the data knows, one in another program, one below.
    for (program, part) in [
        (&["O1", "G777", "G1 X1. F100.", "M30"][..], (3, 3)),
        (&["O1", "G1 X1. F200.", "G1 X1. F100.", "M30"], (3, 3)),
        (
            &["O1", "G777 X1. F200.", "M30", "O2", "G1 X1. F100.", "M30"],
            (5, 5),
        ),
        (&["O1", "G1 X1. F100.", "G777 X1. F200.", "M30"], (2, 2)),
    ] {
        assert_eq!(above(program, part), [], "{program:?}");
    }
}

/// Many speeds beside `M` codes gEdit does not know have one row together, with the codes to
/// describe; up to three keep a row each (5b-79).
#[test]
fn many_speeds_beside_unknown_codes_have_one_row() {
    let run_on = |program: &[&str]| {
        let dialect = dialect("fanuc-lathe/defaults");
        let program = lines_of(program);
        run(SPEED, &dialect, &half(), &program, None).unwrap()
    };
    let rows = |found: &[(i64, String)]| -> Vec<(i64, String)> {
        let rows = found.iter().cloned();
        rows.filter(|(_, text)| text.contains("gEdit does not know M"))
            .collect()
    };
    let program = [
        "G97 S900 M13",
        "S1000 M14",
        "S1100 M88",
        "G50 S3000",
        "S1200 M303",
        "G84 Z-10. F1.",
        "G80",
        "M30",
    ];
    let (lines, message, found) = run_on(&program);
    assert_eq!(lines, program, "{message}");
    assert!(
        message.contains("4 speeds left as written because a tap"),
        "{message}"
    );
    let together = rows(&found);
    assert_eq!(together.len(), 1, "{found:?}");
    assert_eq!(together[0].0, 1);
    for part in [
        "gEdit does not know M13, M14, M88 and M303. Each of them may start another spindle",
        "the tapping block on line 6 (G84)",
        "S900 (line 1), S1000 (line 2), S1100 (line 3) and S1200 (line 5)",
        "If you describe these codes in a code file of your own, gEdit knows them.",
    ] {
        assert!(together[0].1.contains(part), "{part}: {together:?}");
    }
    // The rows stay in the order of the lines.
    let order: Vec<i64> = found.iter().map(|(line, _)| *line).collect();
    assert_eq!(order, [1, 4], "{found:?}");
    // Three speeds: a row each.
    let (_, _, found) = run_on(&[
        "S1000 M13",
        "S1100 M14",
        "G50 S3000",
        "S1200 M88",
        "G84 Z-10. F1.",
        "G80",
        "M30",
    ]);
    let order: Vec<i64> = found.iter().map(|(line, _)| *line).collect();
    assert_eq!(order, [1, 2, 3, 4], "{found:?}");
    assert_eq!(rows(&found).len(), 3, "{found:?}");
    // One word beside two codes is named once.
    let (_, _, found) = run_on(&[
        "S400 M3",
        "G1 X1. F.2",
        "M133",
        "M135",
        "S500",
        "G1 X2.",
        "M30",
    ]);
    assert_eq!(found.len(), 1, "{found:?}");
    let said = "S400 in line 1 (the main spindle) and S500 in line 5 (M133 and M135 may start \
                another spindle, gEdit does not know these codes). They share the word S";
    assert!(found[0].1.contains(said), "{found:?}");
}

/// A thread cycle that is defined first and called later cuts its thread at the speed in force at the
/// call (5h-38). Before, Scale Spindle Speeds named the speed in force at the definition: one that no
/// thread was cut at, and nothing at all for the right one.
#[test]
fn a_thread_cycle_is_cut_at_the_speed_of_its_call() {
    type Rows = &'static [(i64, &'static str)];
    const CUTS: &str = "The thread of CYCL DEF 830 (line";
    let klartext = |program: &[&str], selection, rows: Rows| {
        threads_said("heidenhain-klartext/defaults", program, selection, rows);
    };
    const DEFINED: &str = "CYCL DEF 830 Q471=0 Q460=2 Q472=+2";
    // One speed for both: as before, on the line of the definition.
    klartext(
        &[
            "TOOL CALL 5 Z S500",
            DEFINED,
            "L X+10 R0 FMAX M3",
            "CYCL CALL",
            "M30",
        ],
        None,
        &[(
            2,
            "This thread block (CYCL DEF 830) runs at S500, which was scaled on line 1",
        )],
    );
    // Another `S` between the definition and the call.
    let between = [
        "TOOL CALL 5 Z S500",
        DEFINED,
        "TOOL CALL 6 Z S800",
        "L X+10 M99",
        "M30",
    ];
    const AT_THE_CALL: Rows = &[(
        4,
        "The thread of CYCL DEF 830 (line 2) runs here at S800, which was scaled on line 3",
    )];
    klartext(&between, None, AT_THE_CALL);
    // A selection of the `S` alone says it on the line of the call below, one of another `S` nothing.
    klartext(&between, Some((3, 3)), AT_THE_CALL);
    klartext(&between, Some((1, 1)), &[]);
    // The definition called at two speeds: one row for each.
    klartext(
        &[
            "TOOL CALL 5 Z S500",
            DEFINED,
            "L X+10 M99",
            "TOOL CALL 5 Z S800",
            "L X+20 M99",
            "L X+30 M99",
            "M30",
        ],
        None,
        &[(2, "runs at S500"), (5, "runs here at S800")],
    );
    // Two cycles at one speed: one row for each cycle.
    klartext(
        &[
            "TOOL CALL 5 Z S500",
            DEFINED,
            "L X+10 M99",
            "CYCL DEF 831 Q471=0",
            "L X+20 M99",
            "M30",
        ],
        None,
        &[
            (2, "(CYCL DEF 830) runs at S500"),
            (4, "(CYCL DEF 831) runs at S500"),
        ],
    );
    // `M89` calls it at every position until `M99`.
    klartext(
        &[
            DEFINED,
            "TOOL CALL 5 Z S500",
            "L X+10 M89",
            "TOOL CALL 5 Z S800",
            "L X+20",
            "L X+30 M99",
            "TOOL CALL 5 Z S900",
            "L X+40",
            "M30",
        ],
        None,
        &[(3, CUTS), (5, CUTS)],
    );
    // Never called: nothing is cut. Where the program comes back to one that may call it, one row.
    klartext(
        &["TOOL CALL 5 Z S500", DEFINED, "L X+10 R0 F100", "M30"],
        None,
        &[],
    );
    klartext(
        &["BEGIN PGM T MM", "TOOL CALL 5 Z S500", DEFINED, "L X+10 R0 F100", "END PGM T MM"],
        None,
        &[(3, "CYCL DEF 830 is still active where the program ends or comes back (line 5), and S500 is in force there, which was scaled on line 2")],
    );
    // Another cycle takes its place, and one that only sets something does not.
    klartext(
        &[
            DEFINED,
            "TOOL CALL 5 Z S500",
            "CYCL DEF 200 Q200=2",
            "L X+10 M99",
            "M30",
        ],
        None,
        &[],
    );
    klartext(
        &[
            DEFINED,
            "TOOL CALL 5 Z S500",
            "CYCL DEF 7.0 DATUM SHIFT",
            "CYCL DEF 7.1 X+10",
            "L X+10 M99",
            "M30",
        ],
        None,
        &[(5, "runs here at S500")],
    );
    // A pattern that two cycles share: only the speed of the thread counts.
    klartext(
        &[
            "TOOL CALL 1 Z S500",
            "CYCL DEF 200 Q200=2",
            "CALL LBL 1",
            "TOOL CALL 2 Z S800",
            DEFINED,
            "CALL LBL 1",
            "M30",
            "LBL 1",
            "L X+10 M99",
            "LBL 0",
        ],
        None,
        &[(5, "S800")],
    );
    // The call may run at both.
    klartext(
        &[
            DEFINED,
            "TOOL CALL 5 Z S500",
            "FN 9: IF +Q1 EQU +1 GOTO LBL 2",
            "TOOL CALL 5 Z S800",
            "LBL 2",
            "L X+10 M99",
            "M30",
        ],
        None,
        &[(6, "can run here at S500"), (6, "runs here at S800")],
    );
    // Many speeds of one cycle share a row.
    let mut many = vec![DEFINED.to_string()];
    for at in 1..=6 {
        many.push(format!("TOOL CALL 5 Z S{at}00"));
        many.push(format!("L X+{at}0 M99"));
    }
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    klartext(
        &many,
        None,
        &[(1, "can run at 6 speeds that were scaled, S100 (line 2), S200 (line 4), S300 (line 6) and 3 more")],
    );

    for code in ["G830", "G831", "G832", "G86"] {
        let defined = format!("N20 {code} P01 -10 P02 +1 *");
        let said =
            format!("The thread of {code} (line 2) runs here at S800, which was scaled on line 3");
        for call in ["N40 G00 X+30 M99 *", "N40 G79 *"] {
            threads_said(
                "heidenhain-iso/defaults",
                &[
                    "N10 T1 G17 S500 *",
                    &defined,
                    "N30 T2 G17 S800 *",
                    call,
                    "N50 M30 *",
                ],
                None,
                &[(4, &said)],
            );
        }
    }
}

/// Runs Scale Spindle Speeds at half the speeds and holds the rows about threads against `rows`.
fn threads_said(
    entry: &str,
    program: &[&str],
    selection: Option<(usize, usize)>,
    rows: &[(i64, &str)],
) {
    let dialect = dialect(entry);
    let program = lines_of(program);
    let (_, message, found) = run(SPEED, &dialect, &half(), &program, selection)
        .unwrap_or_else(|e| panic!("{program:?}: {e}"));
    let said: Vec<&(i64, String)> = found
        .iter()
        .filter(|(_, said)| said.contains("pitch"))
        .collect();
    let what = format!("{entry} {program:?} {selection:?}: {found:?}");
    assert_eq!(said.len(), rows.len(), "{what}");
    for ((line, text), (at, is)) in rows.iter().zip(&said) {
        assert!(at == line && is.contains(text), "{text}: {what}");
    }
    if rows.iter().any(|(_, text)| !text.contains("tapping")) {
        let count = format!("{} thread block", rows.len());
        assert!(message.contains(&count), "{message}: {what}");
    }
}

/// A tapping cycle that is defined first keeps the speed of its call, as before, also beside a thread
/// cycle (5h-38).
#[test]
fn a_tapping_cycle_beside_a_defined_thread_keeps_its_speed() {
    hold(&[Tap {
        entry: "heidenhain-klartext/defaults",
        command: SPEED,
        program: &[
            "TOOL CALL 5 Z S500",
            "CYCL DEF 207 Q239=+1",
            "TOOL CALL 5 Z S800",
            "L X+10 M99",
            "M30",
        ],
        changed: &[(1, "TOOL CALL 5 Z S250")],
        says: &[(3, "is the speed in force when the tapping block on line 4")],
    }]);
    // The same `S` for the tap and the thread: it stays, and nothing is said of the thread.
    threads_said(
        "heidenhain-klartext/defaults",
        &[
            "TOOL CALL 5 Z S500",
            "CYCL DEF 830 Q472=+2",
            "L X+10 M99",
            "CYCL DEF 207 Q239=+1",
            "L X+10 M99",
            "M30",
        ],
        None,
        &[(1, "S500 is the speed in force when the tapping block")],
    );
}

/// `G36` of a Fanuc lathe measures a tool or cuts a thread along an arc: a setting of the control
/// decides. With an arc and without an `F` the feed in force can be the lead of the thread, so it
/// stays. Before, it was scaled without a word (5b-83).
#[test]
fn the_lead_in_force_at_a_thread_along_an_arc_is_left() {
    for entry in ["fanuc-lathe/defaults", "fanuc-lathe/variant-gcodeSystem-B"] {
        for command in [FEED, ARITHMETIC] {
            let left = |program: &[&str]| {
                let program = lines_of(program);
                let answer = run(command, &dialect(entry), &halving(command), &program, None);
                let (lines, _, found) = answer.unwrap_or_else(|e| panic!("{entry} {command}: {e}"));
                (lines[0] == program[0], found)
            };
            for arc in ["R4.", "I2. K0.", "U1. I2."] {
                let block = format!("G36 X10. Z-5. {arc}");
                let (stays, found) = left(&["G1 X1. F1.5", &block, "M30"]);
                assert!(stays, "{entry} {command} {block}: {found:?}");
                let said = found
                    .iter()
                    .any(|(line, said)| *line == 1 && said.contains("G36"));
                assert!(said, "{entry} {command} {block}: {found:?}");
            }
            // The measuring of a tool, and a thread with its lead.
            for block in [
                "G36 X10.",
                "G36 X10. Z-5. R4. F2.",
                "G37 Z10.",
                "G37.1 X10.",
            ] {
                let (stays, found) = left(&["G1 X1. F1.5", block, "M30"]);
                assert!(!stays, "{entry} {command} {block}: {found:?}");
            }
        }
    }
}

/// The `/` of a division leaves out nothing, so the words behind it always run: a speed or a feed
/// there takes the place of the one above. Behind a skip mark in the middle of a block both can be in
/// force. Before, every `/` counted as a mark, and the value above stayed for no reason.
#[test]
fn a_division_is_no_skip_mark_and_a_mark_in_the_middle_of_a_block_is_one() {
    const TAP: &str = "G84 X0. Z-10. R2. F625.";
    const IS: &str = "is the speed in force when the tapping block on line";
    const CAN: &str = "can be the speed in force when the tapping block on line";
    let turn = |entry, command, program, changed, says| Tap {
        entry,
        command,
        program,
        changed,
        says,
    };
    for entry in ["sinumerik/defaults", "sinumerik-mill/defaults"] {
        const G63: &str = "G63 Z-10 F100";
        hold(&[
            turn(
                entry,
                SPEED,
                &["S500 M3", "G1 X=R1/2 S600 F90", G63, "M30"],
                &[(1, "S250 M3")],
                &[(2, IS)],
            ),
            turn(
                entry,
                SPEED,
                &["S500 M3", "G1 X10 /S600", G63, "M30"],
                &[],
                &[(1, CAN), (2, CAN)],
            ),
            turn(
                entry,
                SPEED,
                &["S500 M3", "G1 X=R1/2 /S600", G63, "M30"],
                &[],
                &[(1, CAN), (2, CAN)],
            ),
            turn(
                entry,
                SPEED,
                &["S500 M3", "IF R1/2>3 S600", G63, "M30"],
                &[],
                &[(1, CAN), (2, CAN)],
            ),
            turn(
                entry,
                FEED,
                &["G1 X1 F400", "X=R1/2 F500", "G63 Z-10", "M30"],
                &[(1, "G1 X1 F200")],
                &[(2, "F500")],
            ),
        ]);
    }
    hold(&[
        turn(
            "fanuc-gcode/defaults",
            SPEED,
            &["S500 M3", "G1 X[#1/2] S600 F90.", TAP, "G80", "M30"],
            &[(1, "S250 M3")],
            &[(2, IS)],
        ),
        turn(
            "fanuc-gcode/defaults",
            SPEED,
            &["S500 M3", "G1 X10. /S600", TAP, "G80", "M30"],
            &[],
            &[(1, CAN), (2, CAN)],
        ),
        turn(
            "fanuc-gcode/defaults",
            SPEED,
            &["S500 M3", "/2 S600", TAP, "G80", "M30"],
            &[],
            &[(1, CAN), (2, CAN)],
        ),
        // The end of a tap beside a mark: the whole block counts as one that may not run (5b-90).
        turn(
            "fanuc-gcode/defaults",
            SPEED,
            &["S500 M3", TAP, "G80 /M8", "S600", "X10.", "M30"],
            &[],
            &[(1, IS), (4, CAN)],
        ),
        turn(
            "fanuc-gcode/defaults",
            SPEED,
            &["S500 M3", TAP, "/G80", "S600", "X10.", "M30"],
            &[],
            &[(1, IS), (4, CAN)],
        ),
        turn(
            "fanuc-gcode/defaults",
            SPEED,
            &["S500 M3", TAP, "G80 /S700", "X10.", "M30"],
            &[],
            &[(1, IS), (3, CAN)],
        ),
        // The ways of a program take the `/` of a division for a mark still: a way more, never one
        // less, so a value stays that could have been changed.
        turn(
            "fanuc-gcode/defaults",
            SPEED,
            &["S500 M3", "#2=#1/2 GOTO 5", "S600", "N5", TAP, "G80", "M30"],
            &[],
            &[(1, CAN), (3, IS)],
        ),
    ]);
}

/// A word behind a variable that the same block sets (`#1=5 S2000`): no manual says that a control
/// reads both in one block (5d-68). The scale commands leave it and say so, and the value above it
/// can still be in force at a tap. Before, the word was scaled, and it ended the value above.
#[test]
fn a_speed_or_a_feed_behind_a_variable_of_the_block_is_left() {
    const CAN: &str = "can be the speed in force when the tapping block on line";
    const BEHIND: &str = "is left as written: it stands behind a variable that this block sets";
    for (entry, set, tap, end) in [
        (
            "fanuc-gcode/defaults",
            "#1=5",
            "G84 X0. Z-10. R2. F625.",
            "G80",
        ),
        (
            "fanuc-lathe/defaults",
            "#1=5",
            "G84 X0. Z-10. R2. F625.",
            "G80",
        ),
        ("haas/defaults", "#1=5", "G84 X0. Z-10. R2. F625.", "G80"),
        ("mazak/defaults", "#1=5", "G84 X0. Z-10. R2. F625.", "G80"),
        ("sinumerik/defaults", "R1=5", "G63 Z-10 F100", "G1 X1"),
        ("okuma-osp/defaults", "V1=5", "G77 X0 Z-10 K2 F1", "G80"),
    ] {
        for skip in ["", "/"] {
            let speed = format!("{skip}{set} S2000");
            let program = lines_of(&["S500 M3", &speed, tap, end, "S700", "G1 X2", "M30"]);
            let answer = run(SPEED, &dialect(entry), &half(), &program, None);
            let (lines, message, found) = answer.unwrap();
            let what = format!("{entry} {speed}: {message} {found:?}");
            assert_eq!(lines[0], program[0], "{what}");
            assert_eq!(lines[1], program[1], "{what}");
            assert_eq!(lines[4], "S350", "{what}");
            let on = |at: i64, text: &str| {
                let mut said = found.iter().filter(|(line, _)| *line == at);
                assert!(
                    said.next().is_some_and(|(_, said)| said.contains(text)),
                    "{what}"
                );
                assert!(said.next().is_none(), "{what}");
            };
            on(1, CAN);
            on(2, BEHIND);

            let feed = format!("{skip}{set} F300");
            let program = lines_of(&["S500 M3", "G1 X1 F200", &feed, "X2", "X3 F400", "M30"]);
            let answer = run(FEED, &dialect(entry), &half(), &program, None);
            let (lines, message, found) = answer.unwrap();
            let what = format!("{entry} {feed}: {message} {found:?}");
            assert_eq!(lines[1], "G1 X1 F100", "{what}");
            assert_eq!(lines[2], program[2], "{what}");
            assert_eq!(lines[4], "X3 F200", "{what}");
            let said: Vec<_> = found.iter().filter(|(line, _)| *line == 3).collect();
            assert_eq!(said.len(), 1, "{what}");
            assert!(said[0].1.contains(BEHIND), "{what}");
        }
    }
    // The end of a tap behind the variable: the tap may go on.
    let program = [
        "S500 M3",
        "G84 X0. Z-10. R2. F625.",
        "#1=5 G80",
        "S600",
        "X10.",
        "M30",
    ];
    let answer = run(
        SPEED,
        &dialect("fanuc-gcode/defaults"),
        &half(),
        &lines_of(&program),
        None,
    );
    let (lines, _, found) = answer.unwrap();
    assert_eq!(lines, lines_of(&program), "{found:?}");
    // The feed above it at a tap without one.
    let program = ["G1 X1 F400", "R1=5 F500", "G63 Z-10", "M30"];
    let answer = run(
        FEED,
        &dialect("sinumerik/defaults"),
        &half(),
        &lines_of(&program),
        None,
    );
    let (lines, _, found) = answer.unwrap();
    assert_eq!(lines, lines_of(&program), "{found:?}");
    assert!(
        found
            .iter()
            .any(|(line, said)| *line == 1 && said.contains("G63")),
        "{found:?}"
    );
    assert!(
        found
            .iter()
            .any(|(line, said)| *line == 2 && said.contains("G63")),
        "{found:?}"
    );
}

/// What sets no variable of its own is changed as before: a word in front of the variable, a variable
/// as the value of a word, and the words of a Heidenhain cycle (5d-68).
#[test]
fn a_word_beside_a_variable_that_the_block_only_reads_is_changed() {
    for (entry, command, line, want) in [
        ("fanuc-gcode/defaults", SPEED, "S2000 #1=5", "S1000 #1=5"),
        (
            "fanuc-gcode/defaults",
            SPEED,
            "G1 X#1 S2000",
            "G1 X#1 S1000",
        ),
        (
            "sinumerik/defaults",
            SPEED,
            "G1 X=R1 S2000",
            "G1 X=R1 S1000",
        ),
        ("sinumerik/defaults", FEED, "G1 X=R1 F300", "G1 X=R1 F150"),
        (
            "sinumerik/defaults",
            SPEED,
            "IF R1==5 S2000",
            "IF R1==5 S1000",
        ),
        (
            "okuma-osp/defaults",
            SPEED,
            "G1 X=V1 S2000",
            "G1 X=V1 S1000",
        ),
        (
            "heidenhain-klartext/defaults",
            FEED,
            "CYCL DEF 200 Q200=2 Q201=-20 F300",
            "CYCL DEF 200 Q200=2 Q201=-20 F150",
        ),
        (
            "heidenhain-iso/defaults",
            SPEED,
            "N10 G01 X+Q1 S2000 *",
            "N10 G01 X+Q1 S1000 *",
        ),
    ] {
        let answer = run(command, &dialect(entry), &half(), &lines_of(&[line]), None);
        let (lines, message, found) = answer.unwrap();
        assert_eq!(lines, [want], "{entry}: {message} {found:?}");
    }
}
