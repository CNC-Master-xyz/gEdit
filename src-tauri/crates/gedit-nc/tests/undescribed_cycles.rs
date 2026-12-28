//! A Heidenhain program that defines a cycle the code data does not describe (5c-42): from there
//! on nobody knows what a call runs, so no command may read the call as the cycle defined before.
//! Every program is synthetic.

use std::path::PathBuf;

use gedit_nc::json::{Json, Obj};
use gedit_nc::modal::ModalInterpreter;
use gedit_nc::{backplot, commands, lex};

const KLARTEXT: &str = "heidenhain-klartext";
const DIN_ISO: &str = "heidenhain-iso";

fn load(path: &str) -> Json {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../tests/fixtures");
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

/// The profile, the codes and the machine of a dialect; DIN/ISO as if its positions were read, so
/// that the commands do not refuse the program as a whole.
fn dialect(id: &str) -> (Json, Json, Json) {
    let effective = load(&format!("resolved/effective/{id}/defaults.json"));
    let codes = effective.get("codes").as_str().expect("codes");
    let codes = load(&format!("resolved/codes/{codes}.json"));
    let profile = effective.get("profile").clone();
    let syntax = with(profile.get("syntax"), "positionsUnread", Json::Null);
    (
        with(&profile, "syntax", syntax),
        codes.get("codes").clone(),
        effective.get("machine").clone(),
    )
}

fn context(id: &str, params: &str, lines: usize) -> Json {
    let (profile, codes, machine) = dialect(id);
    let mut out = json(r#"{"contract": 2, "input": {"scope": "document", "startLine": 1}}"#);
    let input = with(out.get("input"), "endLine", Json::Int(lines as i64));
    for (key, value) in [
        ("input", input),
        ("params", json(params)),
        ("profile", profile),
        ("codes", codes),
        ("machine", machine),
    ] {
        out = with(&out, key, value);
    }
    out
}

/// What a command answers: its text and its findings.
struct Answer {
    text: String,
    findings: Vec<(i64, String, String)>,
    whole: String,
}

impl Answer {
    /// The reasons and messages of the findings on `line`.
    fn on(&self, line: i64) -> Vec<&str> {
        let on = |finding: &&(i64, String, String)| finding.0 == line;
        let rows = self.findings.iter().filter(on);
        rows.flat_map(|row| [row.1.as_str(), row.2.as_str()])
            .collect()
    }
}

fn answer(id: &str, command: &str, params: &str, program: &[&str]) -> Answer {
    let lines: Vec<String> = program.iter().map(|line| line.to_string()).collect();
    let context = context(id, params, lines.len());
    let outcome = commands::run(command, &context, &lines).expect("a command");
    assert_eq!(
        (outcome.code, outcome.stderr.as_str()),
        (0, ""),
        "{command}"
    );
    let answer = json(&outcome.stdout);
    let text = |row: &Json, key: &str| row.get(key).as_str().unwrap_or("").to_string();
    Answer {
        text: text(&answer, "text"),
        findings: answer
            .get("findings")
            .items()
            .iter()
            .map(|row| {
                let line = row.get("line").as_int().unwrap_or(0);
                (line, text(row, "reason"), text(row, "message"))
            })
            .collect(),
        whole: outcome.stdout,
    }
}

const EXPAND: &str = r#"{"peckRetract": "0.25", "peckClearance": "0.25", "motionUnits": "mm"}"#;
const TIME: &str = r#"{"motionUnits": "mm", "rapidX": 30000, "rapidY": 30000, "rapidZ": 20000,
                       "rapidKind": "straight", "toolChange": 4}"#;

/// A drilled hole, `cycle`, and the second position on line `CALLED` with the call `call`.
fn klartext<'a>(cycle: &'a str, call: &'a str) -> Vec<&'a str> {
    vec![
        "BEGIN PGM T MM",
        "TOOL CALL 5 Z S3000",
        "L Z+100 R0 FMAX M3",
        "CYCL DEF 200 DRILLING ~",
        "  Q200=2 ~",
        "  Q201=-20 ~",
        "  Q206=150 ~",
        "  Q202=20 ~",
        "  Q210=0 ~",
        "  Q203=+0 ~",
        "  Q204=50 ~",
        "  Q211=0",
        "L X+10 Y+10 R0 FMAX M99",
        cycle,
        "L Z+100 R0 FMAX",
        call,
        "M99",
        "M30",
        "END PGM T MM",
    ]
}

const CALLED: i64 = 16;
const CALLS: [&str; 2] = ["L X+50 Y+50 R0 FMAX M99", "L X+50 Y+50 R0 FMAX M89"];

/// (the definition, the name the call has from there on). 272 and 880 have an entry since 5h-06, but
/// none that says how they move, so nothing changes for them; the other two have none.
const REPLACE: [(&str, &str); 4] = [
    ("CYCL DEF 272 OCM ROUGHING Q201=-7", "CYCL DEF 272"),
    ("CYCL DEF 880 HOBBING", "CYCL DEF 880"),
    ("CYCL DEF 380 OWN", "CYCL DEF 380"),
    ("SEL CYCLE \"TNC:\\X.H\"", "SEL CYCLE"),
];

/// Both twins of the interpreter are held to the same list (`modal.test.ts` reads it too).
#[test]
fn the_interpreter_gives_up_the_cycle_it_cannot_know() {
    let shared = load("defined-cycle/cases.json");
    assert!(shared.get("cases").items().len() >= 30);
    for case in shared.get("cases").items() {
        let text = |json: &Json| json.as_str().expect("a text").to_string();
        let (profile, codes, _) = dialect(&text(case.get("profile")));
        let cp = lex::compile_profile(&profile).expect("the profile compiles");
        let mut interp = ModalInterpreter::new(Some(&cp), codes.items());
        let mut state = None;
        for (at, row) in case.get("lines").items().iter().enumerate() {
            let row: Vec<String> = row.items().iter().map(text).collect();
            let (tokens, next) = lex::tokenize_line(&row[2], &cp, state);
            state = Some(next);
            let masked = lex::mask_comments_in(&row[2], &cp, false);
            interp.update(&tokens, at as i64 + 1, &masked, None);
            let defined = interp.defined_cycle().map(|cycle| cycle.code.clone());
            let runs = interp.block_flags().cycle;
            assert_eq!(
                [defined.unwrap_or_default(), runs.unwrap_or_default()],
                [row[0].clone(), row[1].clone()],
                "{}: {}",
                text(case.get("name")),
                row[2]
            );
        }
    }
}

#[test]
fn expand_refuses_the_call_of_a_cycle_without_data() {
    for call in CALLS {
        for (cycle, _) in REPLACE {
            let program = klartext(cycle, call);
            let got = answer(KLARTEXT, "expand_cycles", EXPAND, &program);
            assert_eq!(got.text, program.join("\n"), "{cycle}");
            assert!(
                got.on(CALLED).contains(&"no-schema"),
                "{cycle}: {}",
                got.whole
            );
        }
        // One that works where it is defined leaves the hole.
        for cycle in [
            "CYCL DEF 400 PROBE Q1=2",
            "CYCL DEF 270 CONTOUR DATA",
            "CYCL DEF 239 LOAD Q570=1",
            "CYCL DEF 800 ADJUST",
            "CYCL DEF 1032 WHEEL",
        ] {
            let got = answer(KLARTEXT, "expand_cycles", EXPAND, &klartext(cycle, call));
            assert!(got.text.matches("L Z-20").count() > 1, "{cycle}");
        }
    }
    // DIN/ISO: no cycle is written out there, so the reason says which cycle the call runs.
    for (cycle, own) in [
        ("G880 Q1=2", true),
        ("G300 Q1=2", true),
        ("G400 Q1=2", false),
    ] {
        let program = [
            "%T G71 *",
            "T5 G17 S3000",
            "G00 G40 G90 Z+100 M3",
            "G200 Q200=2 Q201=-20 Q206=150 Q202=20 Q210=0 Q203=+0 Q204=50 Q211=0",
            "G00 X+10 Y+10 M99",
            cycle,
            "G00 X+50 Y+50 M99",
            "N99999999 %T G71 *",
        ];
        let time = answer(DIN_ISO, "time_estimate", TIME, &program);
        let code = if own { &cycle[..4] } else { "G200" };
        assert!(time.on(7).join(" ").contains(code), "{}", time.whole);
    }
}

#[test]
fn the_reports_do_not_take_the_call_for_the_old_cycle() {
    for call in CALLS {
        for (cycle, name) in REPLACE {
            let program = klartext(cycle, call);
            let time = answer(KLARTEXT, "time_estimate", TIME, &program);
            assert!(time.on(CALLED).join(" ").contains(name), "{}", time.whole);
            let extents = answer(KLARTEXT, "extents", "{}", &program);
            assert!(
                extents.on(CALLED).join(" ").contains(name),
                "{}",
                extents.whole
            );
            let lines: Vec<String> = program.iter().map(|line| line.to_string()).collect();
            let drawn = backplot::compute(&context(KLARTEXT, "{}", lines.len()), &lines);
            let drawn = json(&drawn.expect("a drawing"));
            assert!(drawn.dump().contains(name), "{}", drawn.dump());
        }
    }
}

/// A definition that is no machining cycle for certain does not end `M89` (TNC 640 cycles p. 66
/// names `M99` and a machining cycle defined with `CYCL DEF`): the positions behind it may be
/// calls, so none is read as a plain move.
#[test]
fn a_definition_nobody_knows_does_not_end_the_modal_call() {
    for (cycle, name) in [
        ("CYCL DEF 892 CHECK UNBALANCE Q450=0", "CYCL DEF 892"),
        ("SEL CYCLE \"TNC:\\X.H\"", "SEL CYCLE"),
    ] {
        let mut program = klartext(cycle, "L X+50 Y+50 R0 FMAX");
        program[12] = "L X+10 Y+10 R0 FMAX M89";
        let got = answer(KLARTEXT, "expand_cycles", EXPAND, &program);
        assert_eq!(got.text, program.join("\n"), "{cycle}");
        assert!(got.on(CALLED).contains(&"no-schema"), "{}", got.whole);
        let time = answer(KLARTEXT, "time_estimate", TIME, &program);
        assert!(time.on(CALLED).join(" ").contains(name), "{}", time.whole);
        // Extents says it once, at the first block that runs the cycle.
        let extents = answer(KLARTEXT, "extents", "{}", &program);
        let said = extents.on(CALLED - 1).join(" ");
        assert!(said.contains(name), "{}", extents.whole);
    }
}

/// Address Arithmetic groups a call with its definition and does so by the interpreter: a call of
/// a cycle nobody described is left and said, not changed with the cycle defined before.
#[test]
fn address_arithmetic_leaves_the_call_of_a_cycle_without_data() {
    const ADD: &str = r#"{"operation": "add", "operand": 5, "addresses": ["X"]}"#;
    for (cycle, _) in REPLACE {
        let last = "L X+50 Y+50 R0 FMAX M99";
        let got = answer(KLARTEXT, "address_arithmetic", ADD, &klartext(cycle, last));
        assert!(got.text.contains(last), "{cycle}: {}", got.text);
        let said = got.on(CALLED);
        assert!(said.contains(&"cycle-not-reviewed"), "{}", got.whole);
    }
    // The positions behind it under `M89` too.
    for cycle in ["SEL CYCLE \"TNC:\\X.H\"", "CYCL DEF 892 CHECK UNBALANCE"] {
        let mut program = klartext(cycle, "L X+50 Y+50 R0 FMAX");
        program[12] = "L X+10 Y+10 R0 FMAX M89";
        let got = answer(KLARTEXT, "address_arithmetic", ADD, &program);
        assert!(got.text.contains(program[15]), "{cycle}: {}", got.text);
        let said = got.on(CALLED);
        assert!(said.contains(&"cycle-not-reviewed"), "{}", got.whole);
    }
    // One that works where it is defined leaves the cycle that is described.
    let program = klartext("CYCL DEF 400 PROBE", "L X+50 Y+50 R0 FMAX M99");
    let got = answer(KLARTEXT, "address_arithmetic", ADD, &program);
    assert!(
        got.text.contains("L X+55 Y+50 R0 FMAX M99"),
        "{}",
        got.whole
    );
}
