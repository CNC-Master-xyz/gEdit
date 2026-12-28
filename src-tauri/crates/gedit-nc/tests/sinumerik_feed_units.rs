//! Sinumerik `G70` and `G71` switch the units of the positions alone; the control reads `F` in its
//! basic system, a setting of the machine (840D sl/828D Grundlagen, 2013, p. 166-167). A run without
//! a machine assumes these units and says so once, where the result rests on them (5b-15).

use std::path::PathBuf;

use gedit_nc::commands;
use gedit_nc::json::{Json, Obj};

fn load(path: &str) -> Json {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let text = std::fs::read_to_string(root.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
    json(&text)
}

fn json(text: &str) -> Json {
    Json::parse(text).unwrap_or_else(|e| panic!("{text}: {e}"))
}

fn object(members: Vec<(&str, Json)>) -> Json {
    let mut out = Obj::new();
    for (name, value) in members {
        out.insert(name, value);
    }
    Json::Obj(out)
}

/// The findings that speak of an assumption, as `line severity: message`.
fn assumed(
    command: &str,
    params: &str,
    machine: &str,
    above: &[&str],
    program: &[&str],
) -> Vec<String> {
    let start = above.len() as i64 + 1;
    let texts = |lines: &[&str]| Json::Arr(lines.iter().map(|line| Json::from(*line)).collect());
    let mut input = vec![
        ("startLine", Json::Int(start)),
        ("endLine", Json::Int(start + program.len() as i64 - 1)),
        ("scope", Json::from("document")),
    ];
    if !above.is_empty() {
        input[2].1 = Json::from("selection");
        input.push(("precedingLines", texts(above)));
        input.push(("followingLines", texts(&[])));
    }
    let context = object(vec![
        ("contract", Json::Int(2)),
        ("input", object(input)),
        ("params", json(params)),
        ("machine", json(machine)),
        (
            "profile",
            // With the units the profile assumes, as the app sends it.
            load("tests/fixtures/resolved/effective/sinumerik-mill/defaults.json")
                .get("profile")
                .clone(),
        ),
        (
            "codes",
            load("src/lib/data/codes/sinumerik.json")
                .get("codes")
                .clone(),
        ),
    ]);
    let lines: Vec<String> = program.iter().map(|line| line.to_string()).collect();
    let outcome = commands::run(command, &context, &lines).expect("a command");
    assert_eq!(outcome.code, 0, "{}", outcome.stderr);
    let answer = json(&outcome.stdout);
    let rows = answer.get("findings").items().iter();
    rows.filter(|row| {
        row.get("message")
            .as_str()
            .is_some_and(|m| m.contains("assumes"))
    })
    .map(|row| {
        let Json::Int(line) = row.get("line") else {
            panic!("a row without a line");
        };
        let text = |key: &str| row.get(key).as_str().unwrap_or("").to_string();
        format!("{line} {}: {}", text("severity"), text("message"))
    })
    .collect()
}

fn said(line: i64, code: &str, code_line: i64, feed: &str, effect: &str) -> String {
    format!(
        "{line} info: {code} (line {code_line}) sets the units of the positions only: the control \
         reads F in the units the machine is set up in. No machine is chosen, so gEdit assumes mm: \
         {feed}. On a machine that is set up in inch, {effect}. To settle it, choose the machine \
         of this program."
    )
}

const PROGRAM: [&str; 4] = ["G17 G70 G90 G94 G0 X0 Y0 Z0", "G1 X1 F20", "G1 X11", "M30"];
const MACHINE: &str = r#"{"id": "m1", "name": "Mill", "params": {"units": "mm"}}"#;
const TIMES: &str = "the times of the feed moves are different";
const LIMITS: &str = "the limits are compared with feeds in inch";

#[test]
fn the_time_says_once_that_the_units_of_the_feed_are_assumed() {
    let time = |machine: &str, above: &[&str], program: &[&str]| {
        assumed("time_estimate", "{}", machine, above, program)
    };
    let f20 = "F20 is read as mm/min";
    assert_eq!(time("{}", &[], &PROGRAM), [said(1, "G70", 1, f20, TIMES)]);
    assert_eq!(time(MACHINE, &[], &PROGRAM), Vec::<String>::new());
    // The code above a selection.
    assert_eq!(
        time("{}", &PROGRAM[..1], &PROGRAM[1..]),
        [said(2, "G70", 1, f20, TIMES)]
    );
    // G71 on a machine that is set up in inch is the same case.
    let metric = [
        "G17 G90 G95 S1000 M3",
        "G71",
        "G0 X0 Y0 Z0",
        "G1 X1 F0.2",
        "G70 X2 F0.3",
        "M30",
    ];
    assert_eq!(
        time("{}", &[], &metric),
        [said(2, "G71", 2, "F0.2 is read as mm/rev", TIMES)]
    );
    for program in [
        // G700 switches the feed too, and G0 has none.
        ["G17 G700 G90 G94 G0 X0 Y0 Z0", "G1 X1 F20", "M30"],
        ["G17 G70 G90 G94 G0 X0 Y0 Z0", "G0 X1", "M30"],
        ["G17 G90 G94 G0 X0 Y0 Z0", "G1 X1 F20", "M30"],
    ] {
        assert_eq!(time("{}", &[], &program), Vec::<String>::new());
    }
}

#[test]
fn a_feed_limit_says_once_that_the_units_of_the_feed_are_assumed() {
    let scale = |params: &str, machine: &str, above: &[&str], program: &[&str]| {
        assumed("scale_feed", params, machine, above, program)
    };
    let f20 = "F20 is read as mm/min";
    let limit = r#"{"percent": 150, "maxFeed": 25}"#;
    let filter = r#"{"percent": 150, "onlyAbove": 10}"#;
    for params in [limit, filter] {
        let row = said(1, "G70", 1, f20, LIMITS);
        assert_eq!(scale(params, "{}", &[], &PROGRAM), [row], "{params}");
        assert_eq!(scale(params, MACHINE, &[], &PROGRAM), Vec::<String>::new());
    }
    assert_eq!(
        scale(limit, "{}", &PROGRAM[..1], &PROGRAM[1..]),
        [said(2, "G70", 1, f20, LIMITS)]
    );
    // Without a limit a percentage is right in both units.
    let percent = r#"{"percent": 150}"#;
    assert_eq!(scale(percent, "{}", &[], &PROGRAM), Vec::<String>::new());
    let both = ["G700 G90 G94 G0 X0", "G1 X1 F20", "M30"];
    assert_eq!(scale(limit, "{}", &[], &both), Vec::<String>::new());
}
