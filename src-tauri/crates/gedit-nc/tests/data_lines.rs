//! The lines of a data entry (Fanuc `G10 L52` … `G11`) and the built-in commands: what stands
//! there is written into the control, so no command may read a tool, a feed or a position from it.
//! Each program is run twice, once with the data lines as they are and once with nothing but plain
//! parameter numbers in them, and the two answers have to be the same.

use std::path::{Path, PathBuf};

use gedit_nc::commands;
use gedit_nc::json::{Json, Obj};
use gedit_nc::{lex, run};

const MILL: &str = "fanuc-gcode";
const LATHE: &str = "fanuc-lathe";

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

/// The context of a run on the lines `from` to the last of `program`.
fn context(id: &str, params: &[(&str, Json)], program: &[&str], from: usize) -> Json {
    let resolved =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../tests/fixtures/resolved");
    let effective = load(&resolved.join(format!("effective/{id}/defaults.json")));
    let codes = effective.get("codes").as_str().expect("codes");
    let codes = load(&resolved.join(format!("codes/{codes}.json")));
    let texts = |lines: &[&str]| Json::Arr(lines.iter().map(|line| Json::from(*line)).collect());
    let mut input = vec![
        ("startLine", Json::Int(from as i64)),
        ("endLine", Json::Int(program.len() as i64)),
        (
            "scope",
            Json::from(if from > 1 { "selection" } else { "document" }),
        ),
    ];
    if from > 1 {
        input.push(("precedingLines", texts(&program[..from - 1])));
        input.push(("followingLines", texts(&[])));
    }
    object(vec![
        ("contract", Json::Int(2)),
        ("input", object(input)),
        ("params", object(params.to_vec())),
        ("profile", effective.get("profile").clone()),
        ("codes", codes.get("codes").clone()),
        ("machine", effective.get("machine").clone()),
    ])
}

/// What `command` answers for the lines `from` to the last of `program`.
fn answer(id: &str, command: &str, params: &[(&str, Json)], program: &[&str], from: usize) -> Json {
    let context = context(id, params, program, from);
    let lines: Vec<String> = program[from - 1..].iter().map(|l| l.to_string()).collect();
    let outcome = commands::run(command, &context, &lines).expect("a command");
    assert_eq!(outcome.code, 0, "{command}: {}", outcome.stderr);
    Json::parse(&outcome.stdout).expect("a JSON answer")
}

/// `program` with every line behind a `G10 L` up to the next `G11` as a plain parameter line.
fn emptied<'a>(program: &[&'a str]) -> Vec<&'a str> {
    let mut on = false;
    let mut out = Vec::new();
    for line in program {
        let ends = line.contains("G11");
        out.push(if on && !ends { "N9999 R1" } else { *line });
        on = (on && !ends) || line.contains("G10 L");
    }
    out
}

/// Tool List, the whole program and a selection below the data: no tool, no unit and no
/// description of a data line.
#[test]
fn the_tool_list_reads_nothing_from_a_data_line() {
    let program = [
        "O1",
        "G21 G99",
        "G97 S1000 M3",
        "G10 L75 P1",
        "N1 T303 (DRILL)",
        "G96 G20 G98 S250 F900.",
        "G11",
        "T0404 M6",
        "G1 X20. F0.1",
        "M30",
    ];
    for id in [MILL, LATHE] {
        for from in [1, 7, 8] {
            let got = answer(id, "tool_list", &[], &program, from);
            let want = answer(id, "tool_list", &[], &emptied(&program), from);
            assert_eq!(got.dump(), want.dump(), "{id} from line {from}");
            assert!(!got.dump().contains("DRILL"), "{id} from line {from}");
        }
    }
}

/// The commands on contours ask which block numbers the program has: a parameter number is none.
#[test]
fn a_parameter_number_is_no_block_number() {
    let effective = "../../../tests/fixtures/resolved/effective/fanuc-lathe/defaults.json";
    let effective = load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(effective));
    let profile = lex::compile_profile(effective.get("profile")).expect("a profile");
    let lines = |lines: &[&str]| -> Vec<String> { lines.iter().map(|l| l.to_string()).collect() };
    // The entry opens above the scope and runs on into it.
    let above = lines(&["N10 G10 L52", "N100 P1 R20000"]);
    let scope = lines(&["N110 R1", "N20 G11", "N100 G0 X20."]);
    let below = lines(&["G10 L75 P1", "N30 (POCKET)", "G11", "N40 M30"]);
    let found = run::block_numbers(&profile, &above, &scope, 3, &below, &[]);
    assert_eq!(found.scope, [("100".to_string(), vec![5])]);
    assert_eq!(found.outside, ["10", "40"]);
    assert_eq!(found.carried.len(), 3);
}
