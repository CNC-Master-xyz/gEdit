//! Short programs of the Okuma OSP lathe, each a case where a built-in command must leave a
//! number alone. Facts: `docs/planning/syntax/syntax-okuma.md`; the manual page stands with
//! each case.
//!
//! The context is the resolved profile, code database and machine of the dialect, as the app
//! hands them over.

use std::path::{Path, PathBuf};

use gedit_nc::commands;
use gedit_nc::json::{Json, Obj};

const OKUMA_LATHE: &str = "okuma-osp";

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

/// What a command answered: the text, the message and the findings.
struct Answer {
    before: String,
    payload: Json,
}

impl Answer {
    fn text(&self) -> &str {
        self.payload.get("text").as_str().unwrap_or("")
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

/// Runs `command` on the lines `from` to `to` of `program` (`None`: the whole document).
fn run(
    command: &str,
    params: &[(&str, Json)],
    program: &[&str],
    selection: Option<(usize, usize)>,
) -> Answer {
    let resolved =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../tests/fixtures/resolved");
    // An Okuma number is not read without the unit system of its machine.
    let effective =
        load(&resolved.join(format!("effective/{}/preset-okuma-1mm.json", OKUMA_LATHE)));
    let codes = effective.get("codes").as_str().expect("codes");
    let codes = load(&resolved.join(format!("codes/{}.json", codes)));
    let texts = |lines: &[&str]| Json::Arr(lines.iter().map(|line| Json::from(*line)).collect());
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
    let context = object(&[
        ("contract", Json::Int(2)),
        (
            "document",
            object(&[
                ("path", Json::Null),
                ("name", Json::from("input.nc")),
                ("profile", Json::from(OKUMA_LATHE)),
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
        ("profile", effective.get("profile").clone()),
        ("codes", Json::Arr(codes.get("codes").items().to_vec())),
        ("machine", effective.get("machine").clone()),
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

type Lines = Option<(usize, usize)>;

/// Translate by `(x, y, z)`.
fn translate(shift: (i64, i64, i64), program: &[&str], selection: Lines) -> Answer {
    let params = [
        ("dx", Json::Int(shift.0)),
        ("dy", Json::Int(shift.1)),
        ("dz", Json::Int(shift.2)),
    ];
    run("translate", &params, program, selection)
}

/// Address Arithmetic: adds `operand` to the words `axes`.
fn add(operand: i64, axes: &[&str], program: &[&str], selection: Lines) -> Answer {
    let addresses = Json::Arr(axes.iter().map(|axis| Json::from(*axis)).collect());
    let params = [
        ("operation", Json::from("add")),
        ("operand", Json::Int(operand)),
        ("addresses", addresses),
    ];
    run("address_arithmetic", &params, program, selection)
}

// ---------------------------------------------------------------------------
// G178, G179: LD and LK are lengths of the cycle, written without `=` (5h-02)
// ---------------------------------------------------------------------------

/// LG33-019-R22 p. 237-238.
const DEEP_TAPPING: [&str; 7] = [
    "G0 X60 Z5",
    "G94 SB=500 M13",
    "G178 X50 Z-20 K3 F500 L10 LD5 LK1",
    "G179X50Z-20K3F500L10LD5LK1",
    "G180",
    "L10",
    "M2",
];

#[test]
fn the_deep_hole_words_of_the_tapping_cycles_are_words_of_their_own() {
    // L is not the L of LD, and D and K are not in them.
    for axis in ["D", "K"] {
        let answer = add(1, &[axis], &DEEP_TAPPING, None);
        assert!(!answer.text().contains("LD6"), "{}", answer.text());
        assert!(!answer.text().contains("LK2"), "{}", answer.text());
    }
    // They are lengths, not positions: no command that moves positions changes them.
    let answer = translate((0, 0, 1), &DEEP_TAPPING, None);
    assert!(answer.text().contains("L10 LD5 LK1"), "{}", answer.text());
    assert!(answer.text().contains("L10LD5LK1"), "{}", answer.text());
    let answer = run(
        "scale_feed",
        &[("percent", Json::Int(50))],
        &DEEP_TAPPING,
        None,
    );
    assert_eq!(answer.text(), answer.before);
    // Asked for by name, both words are found, packed or not. The cycles are not reviewed, so
    // the command says so and writes nothing; before, it did not see the words at all.
    for axis in ["LD", "LK"] {
        let answer = add(1, &[axis], &DEEP_TAPPING, None);
        answer.wrote(&DEEP_TAPPING);
        assert_eq!(
            answer.findings(),
            ["3 cycle-not-reviewed", "4 cycle-not-reviewed"],
            "{axis}"
        );
    }
}

// ---------------------------------------------------------------------------
// DEF WORK to END: the blank for the graphic (5h-07)
// ---------------------------------------------------------------------------

/// LG32-110-R5 p. 92-106. `D10` in the brackets is a variable (LG37-005-R4 p. 258).
const BLANK: [&str; 10] = [
    "DEF WORK",
    "PS LC,[0,0],[70,96],4",
    "PAINTS LC,[-100,0],[D10,46],0",
    "PT LF,LC,[0,0],[120,120],[50,0]",
    "END",
    "DRAW",
    "G0 X60 Z5",
    "G1 X50 Z-20 F0.2",
    "G0 X60 Z5",
    "M2",
];

#[test]
fn the_numbers_of_the_blank_are_data() {
    let blank = |answer: &Answer| {
        answer
            .text()
            .split('\n')
            .take(6)
            .collect::<Vec<_>>()
            .join("\n")
    };
    let before = BLANK[..6].join("\n");
    let answers = [
        translate((10, 0, 10), &BLANK, None),
        run("mirror", &[("about", Json::from("z"))], &BLANK, None),
        add(5, &["X", "Z", "D", "L", "C", "S", "F"], &BLANK, None),
        run("scale_feed", &[("percent", Json::Int(50))], &BLANK, None),
        run("scale_speed", &[("percent", Json::Int(50))], &BLANK, None),
    ];
    for answer in &answers {
        assert_eq!(blank(answer), before, "{}", answer.payload.dump());
    }
}

#[test]
fn the_blank_is_not_measured() {
    // The two rows of the moves (X and Z), and no line above line 7.
    let answer = run("extents", &[], &BLANK, None);
    let rows = answer.payload.get("rows");
    assert_eq!(rows.items().len(), 2, "{}", answer.payload.dump());
    for row in rows.items() {
        for key in ["minLine", "maxLine"] {
            assert!(row.get(key).as_int().unwrap_or(0) >= 7, "{}", row.dump());
        }
    }
}
