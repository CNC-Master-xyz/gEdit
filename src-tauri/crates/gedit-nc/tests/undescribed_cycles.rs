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
    run(command, &context(id, params, lines.len()), &lines)
}

/// The same for the lines `from` to `to` of the program, counted from 1.
fn answer_for(
    id: &str,
    command: &str,
    params: &str,
    program: &[&str],
    (from, to): (usize, usize),
) -> Answer {
    let texts = |lines: &[&str]| {
        Json::Arr(
            lines
                .iter()
                .map(|line| Json::Str(line.to_string()))
                .collect(),
        )
    };
    let whole = context(id, params, program.len());
    let mut input = whole.get("input").clone();
    for (key, value) in [
        ("scope", Json::Str("selection".to_string())),
        ("startLine", Json::Int(from as i64)),
        ("endLine", Json::Int(to as i64)),
        ("precedingLines", texts(&program[..from - 1])),
        ("followingLines", texts(&program[to..])),
    ] {
        input = with(&input, key, value);
    }
    let lines: Vec<String> = program[from - 1..to]
        .iter()
        .map(|line| line.to_string())
        .collect();
    run(command, &with(&whole, "input", input), &lines)
}

fn run(command: &str, context: &Json, lines: &[String]) -> Answer {
    let outcome = commands::run(command, context, lines).expect("a command");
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
/// none that says how they move, so they are left like the other two, which have none. 880 has words
/// that hold positions since 5h-33, so Address Arithmetic gives them as the reason.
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
        let reason = match cycle.starts_with("CYCL DEF 880") {
            true => "cycle-position",
            false => "cycle-not-reviewed",
        };
        assert!(said.contains(&reason), "{}", got.whole);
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

/// The Klartext probing cycles run where they are written, hold absolute positions, and some set the
/// datum or turn the coordinate system. Their entries say that gEdit does not read that
/// (`effectUnread`, 5h-34), so the commands that move positions refuse the block, and a selection
/// behind it gets the warning about an unknown code. An entry that makes one of these answers
/// quieter is no help.
#[test]
fn a_probing_cycle_never_passes_a_command_that_moves_positions() {
    const MOVES: [(&str, &str); 3] = [
        ("translate", r#"{"dx": 5, "dy": 0, "dz": 7}"#),
        ("rotate", r#"{"angle": 90}"#),
        ("mirror", r#"{"about": "y-axis"}"#),
    ];
    const ADD: (&str, &str) = (
        "address_arithmetic",
        r#"{"operation": "add", "operand": 5, "addresses": ["X"]}"#,
    );
    for cycle in [
        "TCH PROBE 0.0 REF. PLANE Q5 X-",
        "TCH PROBE 9.0 CALIBRATE LENGTH",
        "TCH PROBE 30.0 CALIBRATE TT",
        "TCH PROBE 400 BASIC ROTATION Q263=+10 Q264=+3",
        "TCH PROBE 410 DATUM Q321=+50 Q322=+50",
        "TCH PROBE 421 MEASURE Q273=+50 Q274=+50",
        "TCH PROBE 451 KINEMATICS Q406=1",
        "TCH PROBE 483 MEASURE TOOL Q340=1",
        "TCH PROBE 600 CAMERA Q616=500",
        "TCH PROBE 1410 EDGE Q1100=+0",
    ] {
        let program = [
            "BEGIN PGM T MM",
            "TOOL CALL 5 Z S3000",
            "L X+0 Y+0 Z+100 R0 FMAX M3",
            cycle,
            "L X+20 Y+10 Z+100 R0 F300",
            "L X+30 Y+20 F300",
            "L X+40 Y+30",
            "L Z+100 R0 FMAX M30",
            "END PGM T MM",
        ];
        for (command, params) in MOVES {
            let got = answer(KLARTEXT, command, params, &program);
            assert_eq!(got.text, program.join("\n"), "{command}: {}", got.whole);
            let said = got.on(4);
            assert!(
                said.contains(&"unknown-code") || said.contains(&"expression"),
                "{command}: {}",
                got.whole
            );
        }
        for (command, params) in MOVES.into_iter().chain([ADD]) {
            let got = answer_for(KLARTEXT, command, params, &program, (5, 7));
            assert!(
                got.on(5).contains(&"unknown-code-note"),
                "{command} behind {cycle}: {}",
                got.whole
            );
        }
    }
}

/// In DIN/ISO they have their words, and the program is still refused as a whole as long as its
/// positions are not read; Address Arithmetic leaves their Q words and says so.
#[test]
fn the_words_of_a_din_iso_probing_cycle_let_no_command_pass() {
    let program = |cycle| {
        [
            "%T G71 *",
            "N10 T5 G17 S3000 *",
            "N30 G00 G40 G90 X+0 Y+0 Z+100 M3 *",
            cycle,
            "N50 G01 X+20 Y+10 Z+100 F300 *",
            "N100 Z+100 M30 *",
            "N99999999 %T G71 *",
        ]
    };
    const ADD: &str = r#"{"operation": "add", "operand": 5, "addresses": ["X", "Y"]}"#;
    for cycle in [
        "N40 G400 Q263=+10 Q264=+3 *",
        "N40 G410 Q321=+50 Q322=+50 *",
        "N40 G421 Q273=+50 Q274=+50 *",
        "N40 G483 Q340=1 *",
        "N40 G1410 Q1100=+0 *",
    ] {
        let program = program(cycle);
        let got = answer(DIN_ISO, "address_arithmetic", ADD, &program);
        assert!(got.text.contains(cycle), "{}", got.whole);
        // 5h-37: the whole block is held back, as one with a code gEdit does not know.
        assert!(got.on(4).contains(&"unknown-code"), "{}", got.whole);

        let lines: Vec<String> = program.iter().map(|line| line.to_string()).collect();
        let effective = load(&format!("resolved/effective/{DIN_ISO}/defaults.json"));
        let context = with(
            &context(DIN_ISO, r#"{"dx": 5, "dy": 0, "dz": 0}"#, lines.len()),
            "profile",
            effective.get("profile").clone(),
        );
        let outcome = commands::run("translate", &context, &lines).expect("a command");
        assert_ne!(outcome.code, 0, "{cycle}: {}", outcome.stdout);
    }
}

/// The commands that move the positions of a program, and the one that changes its numbers.
const MOVES: [(&str, &str); 3] = [
    ("translate", r#"{"dx": 5, "dy": 0, "dz": 7}"#),
    ("rotate", r#"{"angle": 90}"#),
    ("mirror", r#"{"about": "y-axis"}"#),
];
const ADD: (&str, &str) = (
    "address_arithmetic",
    r#"{"operation": "add", "operand": 5, "addresses": ["X"]}"#,
);

/// A probing cycle on line 4: the commands that move positions leave the program and say why, and a
/// selection of the lines 5 to 7 gets the warning about it.
fn never_passes(id: &str, cycle: &str, program: &[&str]) {
    for (command, params) in MOVES {
        let got = answer(id, command, params, program);
        assert_eq!(got.text, program.join("\n"), "{command}: {}", got.whole);
        let said = got.on(4);
        assert!(
            said.contains(&"unknown-code") || said.contains(&"expression"),
            "{command}: {}",
            got.whole
        );
    }
    for (command, params) in MOVES.into_iter().chain([ADD]) {
        let got = answer_for(id, command, params, program, (5, 7));
        assert!(
            got.on(5).contains(&"unknown-code-note"),
            "{command} behind {cycle}: {}",
            got.whole
        );
    }
}

/// The same as for Klartext once the positions of DIN/ISO are read: the marks of the entries alone
/// hold every command back (5h-37).
#[test]
fn a_din_iso_probing_cycle_never_passes_a_command_that_moves_positions() {
    for cycle in [
        "N40 G55 P01 10 P02 X- X+0 Y+0 Z-5 *",
        "N40 G400 Q263=+10 Q264=+3 *",
        "N40 G404 Q307=+0 *",
        "N40 G410 Q321=+50 Q322=+50 *",
        "N40 G421 Q273=+50 Q274=+50 *",
        "N40 G451 Q406=1 *",
        "N40 G483 Q340=1 *",
        "N40 G600 Q616=500 *",
        "N40 G1410 Q1100=+0 *",
    ] {
        never_passes(
            DIN_ISO,
            cycle,
            &[
                "%T G71 *",
                "N10 T5 G17 S3000 *",
                "N30 G00 G40 G90 X+0 Y+0 Z+100 M3 *",
                cycle,
                "N50 G01 X+20 Y+10 Z+100 F300 *",
                "N60 X+30 Y+20 *",
                "N70 X+40 Y+30 *",
                "N100 Z+100 M30 *",
                "N99999999 %T G71 *",
            ],
        );
    }
}

/// The old cycles over several blocks, a cycle whose words stand on lines of their own, and a number
/// the database does not have: each refused, and warned about in front of a selection.
#[test]
fn a_probing_cycle_over_several_blocks_and_one_without_an_entry_are_held_back_too() {
    for cycle in [
        "TCH PROBE 0.0 REF. PLANE Q5 X-\nTCH PROBE 0.1 X+5 Y+0 Z-5",
        "TCH PROBE 1.0 DATUM PLANE POLAR\nTCH PROBE 1.1 X ANGLE: +30\nTCH PROBE 1.2 X+5 Y+0 Z-5",
        "TCH PROBE 410 DATUM ~\nQ321=+50 ;CENTER ~\nQ322=+50 ;CENTER",
        "TCH PROBE 499 OWN CYCLE Q263=+10",
    ] {
        let mut program = vec![
            "BEGIN PGM T MM",
            "TOOL CALL 5 Z S3000",
            "L X+0 Y+0 Z+100 R0 FMAX M3",
        ];
        program.extend(cycle.lines());
        let behind = program.len() + 1;
        program.extend([
            "L X+20 Y+10 Z+100 R0 F300",
            "L X+30 Y+20 F300",
            "END PGM T MM",
        ]);
        for (command, params) in MOVES {
            let got = answer(KLARTEXT, command, params, &program);
            assert_eq!(got.text, program.join("\n"), "{command}: {}", got.whole);
        }
        for (command, params) in MOVES.into_iter().chain([ADD]) {
            let range = (behind, behind + 1);
            let got = answer_for(KLARTEXT, command, params, &program, range);
            assert!(
                got.on(behind as i64).contains(&"unknown-code-note"),
                "{command} behind {cycle}: {}",
                got.whole
            );
        }
    }
}

/// Wherever the probing block leaves the tool, a run on a selection does not move that point: an
/// arc, a distance and a plunge right behind it are refused, not only warned about.
#[test]
fn a_selection_that_goes_on_from_a_probing_block_is_refused() {
    let klartext = ["L IX-43 F300", "CR X+20 Y+20 R+30 DR+", "L Z-5 F300"];
    let din_iso = ["G91 G01 X-43 F300 *", "G02 X+20 Y+20 R+30 F300 *"];
    let klartext = klartext.map(|first| (KLARTEXT, "", first, "L X-22 Y-14 F300"));
    let din_iso = din_iso.map(|first| (DIN_ISO, " *", first, "G90 G01 X-22 Y-14 *"));
    for (id, end, first, last) in klartext.into_iter().chain(din_iso) {
        let start: &[&str] = match id {
            KLARTEXT => &["TOOL CALL 5 Z S3000", "L Z+100 R0 FMAX M3"],
            _ => &["T5 G17 S3000 *", "G00 G40 G90 Z+100 M3 *"],
        };
        let probes: &[&str] = match id {
            KLARTEXT => &[
                "TCH PROBE 0.1 X+24 Y+14 Z+16",
                "TCH PROBE 499.1 X+24 Y+14",
                "TCH PROBE 410 DATUM Q321=+50",
                "TCH PROBE 444 PROBING IN 3-D Q263=+50",
            ],
            _ => &["G55 P01 10 P02 Z- X+24 Y+14 Z+16", "G410 Q321=+50"],
        };
        for place in ["", "X+10 Y+7"] {
            // Without a position in front only the cycles that go back to theirs leave one.
            let count = if place.is_empty() { 1 } else { probes.len() };
            for probe in &probes[..count] {
                let moved = match id {
                    KLARTEXT => format!("L {place} F300"),
                    _ => format!("G01 {place} F300 *"),
                };
                let probe = format!("{probe}{end}");
                let mut program = start.to_vec();
                if !place.is_empty() {
                    program.push(&moved);
                }
                program.extend([probe.as_str(), first, last]);
                let line = program.len() - 1;
                for command in ["rotate", "mirror"] {
                    let params = match command {
                        "rotate" => r#"{"angle": 90}"#,
                        _ => r#"{"about": "y-axis"}"#,
                    };
                    let got = answer_for(id, command, params, &program, (line, line + 1));
                    let whole = format!("{command} {program:?}: {}", got.whole);
                    assert_eq!(got.text, program[line - 1..].join("\n"), "{whole}");
                    let why = got.on(line as i64);
                    let refused = ["selection-start", "position-unknown"];
                    assert!(why.iter().any(|why| refused.contains(why)), "{whole}");
                }
            }
        }
    }
}

/// A probing cycle moves the tool: Translate does not write an axis into a move behind it from
/// where the tool stood in front of it.
#[test]
fn no_word_is_added_from_the_point_in_front_of_a_probing_cycle() {
    for cycle in [
        "TCH PROBE 410 DATUM Q321=+50",
        "TCH PROBE 444 PROBING IN 3-D Q263=+50",
    ] {
        let program = [
            "TOOL CALL 5 Z S3000",
            "L X+10 Y+7 Z+100 R0 FMAX M3",
            cycle,
            "L X+21 F300",
            "L X-22 Y-14 Z+50 F300",
        ];
        let (command, params) = MOVES[0];
        let got = answer_for(KLARTEXT, command, params, &program, (4, 5));
        assert_eq!(got.text, program[3..].join("\n"), "{}", got.whole);
        assert!(got.on(4).contains(&"selection-start"), "{}", got.whole);
    }
}

/// The message does not say that gEdit does not know a code it has help for.
#[test]
fn the_message_about_a_probing_cycle_says_what_gedit_does_not_read() {
    let program = |cycle| {
        [
            "BEGIN PGM T MM",
            "L X+0 Y+0 Z+100 R0 FMAX M3",
            cycle,
            "L X+20 Y+10 Z+100 F300",
            "END PGM T MM",
        ]
    };
    let (known, own) = (program("TCH PROBE 410 DATUM"), program("TCH PROBE 499 OWN"));
    let (translate, params) = MOVES[0];
    let refused = answer(KLARTEXT, translate, params, &known).on(3).join(" ");
    assert!(
        refused.contains("does not read the positions of TCH PROBE 410"),
        "{refused}"
    );
    let behind = |program: &[&str]| {
        answer_for(KLARTEXT, translate, params, program, (4, 4))
            .on(4)
            .join(" ")
    };
    assert!(
        behind(&known).contains("gEdit does not read its positions"),
        "{}",
        behind(&known)
    );
    assert!(
        behind(&own).contains("a code gEdit does not know"),
        "{}",
        behind(&own)
    );
    let (_, add) = ADD;
    let whole = answer(KLARTEXT, ADD.0, add, &known).whole;
    assert!(
        whole.contains("1 with positions gEdit does not read"),
        "{whole}"
    );
    // It has run where it stands: nothing of it is in force behind it.
    let feed = answer_for(KLARTEXT, "scale_feed", r#"{"percent": 50}"#, &known, (4, 4));
    assert!(!feed.whole.contains("in force here"), "{}", feed.whole);
    // Cycle 441 only sets how the probe moves, so it holds nothing back.
    let quiet = answer(
        KLARTEXT,
        translate,
        params,
        &program("TCH PROBE 441 FAST PROBING Q396=2000"),
    );
    assert!(quiet.text.contains("L X+25 Y+10 F300"), "{}", quiet.whole);
}
