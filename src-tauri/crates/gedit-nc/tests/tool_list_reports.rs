//! The programs of `tests/fixtures/tool-list/cases.json`, each a case the Tool List once got
//! wrong without saying so. The program map and the modal state of the app read the same file
//! (`src/lib/core/profiles/toolListReports.test.ts`), so both readers answer alike.
//!
//! The context is the resolved profile, code database and machine defaults of the dialect,
//! as the app hands them over.

use std::path::{Path, PathBuf};

use gedit_nc::commands;
use gedit_nc::json::{Json, Obj};
use gedit_nc::lex;
use gedit_nc::modal::ModalInterpreter;

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../tests/fixtures")
}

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

/// The resolved profile and code database of a dialect.
fn resolved(profile: &str) -> (Json, Json) {
    let folder = fixtures().join("resolved");
    let effective = load(&folder.join(format!("effective/{profile}/defaults.json")));
    let codes = effective.get("codes").as_str().unwrap().to_string();
    let codes = load(&folder.join(format!("codes/{codes}.json")));
    (effective, codes.get("codes").clone())
}

fn answer(command: &str, profile: &str, lines: &[String]) -> Json {
    answer_with(command, profile, lines, object(&[]))
}

fn answer_with(command: &str, profile: &str, lines: &[String], params: Json) -> Json {
    let (effective, codes) = resolved(profile);
    let context = object(&[
        ("contract", Json::from(2i64)),
        (
            "document",
            object(&[
                ("name", Json::from("case.nc")),
                ("profile", Json::from(profile)),
            ]),
        ),
        (
            "input",
            object(&[
                ("scope", Json::from("document")),
                ("startLine", Json::from(1i64)),
                ("endLine", Json::from(lines.len() as i64)),
            ]),
        ),
        ("params", params),
        ("profile", effective.get("profile").clone()),
        ("codes", codes),
        ("machine", effective.get("machine").clone()),
    ]);
    let outcome = commands::run(command, &context, lines).expect("a built-in command");
    assert_eq!((outcome.code, outcome.stderr.as_str()), (0, ""));
    Json::parse(&outcome.stdout).expect("a JSON answer")
}

fn strings(json: &Json) -> Vec<String> {
    let items = json.items().iter();
    items
        .map(|item| item.as_str().unwrap().to_string())
        .collect()
}

/// `T5@1 S500 F100 D05`: a row as the case file writes it.
fn row_text(row: &Json) -> String {
    let mut out = format!(
        "{}@{}",
        row.get("tool").as_str().unwrap_or(""),
        row.get("line").dump()
    );
    for (letter, key) in [("S", "speed"), ("F", "feed"), ("D", "offsets")] {
        let value = row.get(key).as_str().unwrap_or("");
        if !value.is_empty() {
            out.push_str(&format!(" {letter}{value}"));
        }
    }
    out
}

fn findings(payload: &Json) -> Vec<String> {
    let found = payload.get("findings").items().iter();
    found
        .map(|finding| {
            format!(
                "{}: {}",
                finding.get("line").dump(),
                finding.get("message").as_str().unwrap_or("")
            )
        })
        .collect()
}

#[test]
fn the_list_answers_every_case() {
    let cases = load(&fixtures().join("tool-list/cases.json"));
    let mut wrong = Vec::new();
    for case in cases.items() {
        let profile = case.get("profile").as_str().unwrap();
        let lines = strings(case.get("lines"));
        let payload = answer("tool_list", profile, &lines);
        let rows: Vec<String> = payload.get("rows").items().iter().map(row_text).collect();
        let says = findings(&payload);
        let wanted = strings(case.get("says"));
        let agree = says.len() == wanted.len()
            && says
                .iter()
                .zip(&wanted)
                .all(|(said, part)| said.starts_with(part));
        if rows != strings(case.get("rows")) || !agree {
            wrong.push(format!(
                "{profile}: {}\n  {}\n  rows: {rows:?}\n  says: {says:?}",
                case.get("fault").as_str().unwrap_or(""),
                lines.join(" | ")
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn the_speed_in_force_after_every_case() {
    let cases = load(&fixtures().join("tool-list/cases.json"));
    for case in cases.items() {
        if !case.as_obj().unwrap().contains_key("speed") {
            continue;
        }
        let (effective, codes) = resolved(case.get("profile").as_str().unwrap());
        let cp = lex::compile_profile(effective.get("profile")).expect("a profile that compiles");
        let mut interp = ModalInterpreter::new(Some(&cp), codes.items());
        let mut state = None;
        let mut speed = None;
        for (i, line) in strings(case.get("lines")).iter().enumerate() {
            let (tokens, next) = lex::tokenize_line(line, &cp, state);
            state = Some(next);
            let masked = lex::mask_comments_in(line, &cp, false);
            interp.update(&tokens, i as i64 + 1, &masked, None);
            speed = interp.speed().map(|seen| seen.value_text.clone());
        }
        assert_eq!(
            speed.as_deref(),
            case.get("speed").as_str(),
            "{}",
            case.dump()
        );
    }
}

/// The feed of a macro call was the feed of the moves behind it: 100 mm at `F900` took 6.7 s.
#[test]
fn the_time_behind_a_macro_call() {
    let lines: Vec<String> = [
        "T1 M6",
        "G90 G54",
        "S500 M3",
        "G0 X0. Y0. Z0.",
        "G1 X100. F100.",
        "G65 P9010 S600 F900",
        "G1 X200.",
        "G1 X300.",
        "M30",
    ]
    .map(str::to_string)
    .to_vec();
    for profile in ["fanuc-gcode", "haas", "brother", "mazak"] {
        let message = answer("time_estimate", profile, &lines);
        let message = message.get("message").as_str().unwrap();
        assert!(message.contains("feed 2:00.0"), "{profile}: {message}");
    }
}

/// The commands that rewrite a program changed the name of a file: `PART S500` became
/// `PART S250`, so the block deleted another file. The words of the moves are scaled as before.
#[test]
fn the_name_of_a_file_is_not_scaled() {
    let lines: Vec<String> = [
        "0 BEGIN PGM A MM",
        "1 TOOL CALL 5 Z S800",
        "2 L X+10 R0 F100 M3",
        "3 FUNCTION FILE DELETE PART S500 F900",
        "4 L X+20",
        "5 END PGM A MM",
    ]
    .map(str::to_string)
    .to_vec();
    let half = object(&[("percent", Json::from(50i64))]);
    let halved = object(&[
        ("operation", Json::from("multiply")),
        ("operand", Json::Float(0.5)),
        ("addresses", Json::Arr(vec![Json::from("F")])),
    ]);
    for (command, params, scaled) in [
        ("scale_speed", &half, "TOOL CALL 5 Z S400"),
        ("scale_feed", &half, "R0 F50 M3"),
        ("address_arithmetic", &halved, "R0 F50 M3"),
    ] {
        let out = answer_with(command, "heidenhain-klartext", &lines, params.clone());
        let text = out.get("text").as_str().unwrap();
        assert!(text.contains(scaled), "{command}: {text}");
        assert!(text.contains(&lines[3]), "{command}: {text}");
    }
}

/// On an Okuma machining centre `G71` is the return level and `G180` no cycle, so `M6 T2` in
/// their block is a tool change like any other. The lathe leaves the `T` there open, and the
/// machining centre took that over: Check Program then no longer looked at the change.
#[test]
fn the_checks_behind_a_tool_change_of_an_okuma_machining_centre() {
    let checks = |lines: &[&str]| -> String {
        let lines: Vec<String> = lines.iter().map(|line| line.to_string()).collect();
        let out = answer("program_checks", "okuma-osp-mill", &lines);
        out.get("rows").dump()
    };
    let spindle = checks(&[
        "O1",
        "G15 H1",
        "G0 G90",
        "T1 M6",
        "G56 H1 Z50.",
        "S500 M3",
        "G1 X10. F100",
        "G180 M6 T2",
        "G1 X50. F200",
        "M02",
    ]);
    assert!(
        spindle.contains("the first cut after the tool change on line 8"),
        "{spindle}"
    );
    let cycle = checks(&[
        "O1",
        "G15 H1",
        "G0 G90",
        "T1 M6",
        "G56 H1 Z50.",
        "S500 M3",
        "G81 X10. Y10. Z-5. R2. F100",
        "G71 Z200. M6 T2",
        "M02",
    ]);
    assert!(cycle.contains("Tool change in a cycle"), "{cycle}");
}

/// Scale Spindle Speeds halved the stop angle of a spindle named by its number (`M19 S1=45`),
/// which the list calls an angle. The plain `S` beside `M19` was left alone already.
#[test]
fn the_angle_of_a_numbered_spindle_is_not_scaled() {
    let program = |block: &str| -> Vec<String> {
        ["T1 D1 M6", "S1000 M3", "G1 X10 F100", block, "S2=600 M2=3"]
            .map(str::to_string)
            .to_vec()
    };
    for profile in ["sinumerik", "sinumerik-mill"] {
        for (block, word) in [
            ("M19 S1=45", "S1=45"),
            ("S1=45 M19", "S1=45"),
            ("M2=19 S2=30", "S2=30"),
            ("S45 M19", "S45"),
        ] {
            let params = object(&[
                ("percent", Json::from(50i64)),
                ("otherSpindles", Json::Bool(true)),
            ]);
            let out = answer_with("scale_speed", profile, &program(block), params);
            let text = out.get("text").as_str().unwrap();
            assert_eq!(
                text,
                format!("T1 D1 M6\nS500 M3\nG1 X10 F100\n{block}\nS2=300 M2=3"),
                "{profile}"
            );
            let said =
                format!("{word} is a value of M19, not a spindle speed, so it is left as written.");
            assert!(out.get("findings").dump().contains(&said), "{}", out.dump());
        }
        // A spindle the block starts has a speed.
        let out = answer_with(
            "scale_speed",
            profile,
            &program("M19 S2=900 M2=3"),
            object(&[
                ("percent", Json::from(50i64)),
                ("otherSpindles", Json::Bool(true)),
            ]),
        );
        let text = out.get("text").as_str().unwrap();
        assert!(text.contains("M19 S2=450 M2=3"), "{profile}: {text}");
    }
}

/// Statistics and Time failed on the whole program where a feed ran at diameter 0 under a
/// constant surface speed that nothing limits: the spindle speed there has no end.
#[test]
fn the_time_of_a_feed_at_diameter_0_without_a_speed_limit() {
    for (profile, lines) in [
        (
            "fanuc-lathe",
            "T0101|G99 G96 S100 M3|G0 X0. Z2.|G1 Z-5. F.2|G97 S1000|G1 Z-25. F.2|M30",
        ),
        (
            "mazak-t",
            "T0101|G99 G96 S100 M3|G0 X0. Z2.|G1 Z-5. F.2|G97 S1000|G1 Z-25. F.2|M30",
        ),
        (
            "sinumerik",
            "T1 D1|G95 G96 S100 M3|G0 X0 Z2|G1 Z-5 F.2|G97 S1000|G1 Z-25 F.2|M30",
        ),
    ] {
        let lines: Vec<String> = lines.split('|').map(str::to_string).collect();
        let out = answer("time_estimate", profile, &lines);
        // The feed behind it is still timed: 20 mm at 0.2 mm x 1000 rpm.
        let message = out.get("message").as_str().unwrap();
        assert!(message.contains("feed 0:06.0"), "{profile}: {message}");
        let findings = out.get("findings").dump();
        assert!(
            findings.contains("diameter 0 under constant surface speed"),
            "{profile}: {findings}"
        );
        // With a limit it is timed as before: 7 mm at 0.2 mm x 3000 rpm more.
        let mut limited = lines.clone();
        let limit = match profile {
            "sinumerik" => "LIMS=3000",
            _ => "G50 S3000",
        };
        limited.insert(1, limit.to_string());
        let out = answer("time_estimate", profile, &limited);
        let message = out.get("message").as_str().unwrap();
        assert!(message.contains("feed 0:06.7"), "{profile}: {message}");
    }
}

/// 5b-06: between Fanuc `G66.1` and `G67` every word is an argument of the macro (B-64694EN,
/// p. 486-487; Mazak H740PB6043G, p. 283-284). The commands scaled and moved such words, and the
/// statistics counted their positions.
#[test]
fn the_arguments_behind_a_macro_call_for_every_block() {
    let program = |call: &str| -> Vec<String> {
        [
            "G90 G54 G0 X0. Y0. Z0.",
            "S500 M3",
            "G1 X100. F100.",
            call,
            "X900. S600 F700.",
            "G67",
            "G1 X200.",
            "X300. S800 F200.",
        ]
        .map(str::to_string)
        .to_vec()
    };
    let half = object(&[("percent", Json::from(50i64))]);
    let halved = |address: &str| {
        object(&[
            ("operation", Json::from("multiply")),
            ("operand", Json::Float(0.5)),
            ("addresses", Json::Arr(vec![Json::from(address)])),
        ])
    };
    for profile in ["fanuc-gcode", "haas", "mazak"] {
        let lines = program("G66.1 P9010 A1.");
        for (command, params, changed) in [
            ("scale_speed", half.clone(), "X300. S400 F200."),
            ("scale_feed", half.clone(), "X300. S800 F100."),
            ("address_arithmetic", halved("F"), "X300. S800 F100."),
            ("address_arithmetic", halved("X"), "X150. S800 F200."),
            ("translate", object(&[("dx", Json::from(5i64))]), ""),
        ] {
            let out = answer_with(command, profile, &lines, params);
            // An answer without a text changes nothing.
            if let Some(text) = out.get("text").as_str() {
                assert!(text.contains(changed), "{profile} {command}: {text}");
                assert!(text.contains(&lines[4]), "{profile} {command}: {text}");
            } else {
                assert_eq!(changed, "", "{profile} {command}: {}", out.dump());
            }
        }
        let out = answer("extents", profile, &lines).dump();
        assert!(
            out.contains("300") && !out.contains("900"),
            "{profile}: {out}"
        );
        // A rotation among the arguments is in force behind them, and the move under it is nowhere.
        let turned = [
            "G17 G21 G90 G0 X0. Y0.",
            "G66.1 P1",
            "G68 X0 Y0 R45.",
            "G67",
            "G0 X10. Y10.",
            "M30",
        ];
        let turned = turned.map(str::to_string);
        let out = answer("extents", profile, &turned);
        for row in out.get("rows").items() {
            assert_eq!(row.get("max").as_str(), Some("0"), "{profile}");
            assert_eq!(row.get("unresolved").as_int(), Some(1), "{profile}");
        }
        assert!(!out.get("rows").items().is_empty(), "{profile}");
        // The moves of 100 mm at F100 and, behind `G67`, at F200: the block between them is none.
        let time = answer("time_estimate", profile, &lines);
        let time = time.get("message").as_str().unwrap();
        assert!(time.contains("feed 1:30.0"), "{profile}: {time}");
        // `G66` runs its macro behind the moves, so its blocks are blocks of the program.
        let out = answer_with(
            "scale_speed",
            profile,
            &program("G66 P9010 A1."),
            half.clone(),
        );
        let text = out.get("text").as_str().unwrap();
        assert!(text.contains("X900. S300 F700."), "{profile}: {text}");
    }
}

/// 5b-12: a `T` among the words of a macro call is no tool change, so no check of a tool change
/// looks at its block.
#[test]
fn the_checks_leave_the_tool_word_of_a_macro_call() {
    let lines: Vec<String> = [
        "T0101",
        "G97 S500 M3",
        "G65 P9010 T0100",
        "G1 X10. F.1",
        "M30",
    ]
    .map(str::to_string)
    .to_vec();
    let out = answer("program_checks", "fanuc-lathe", &lines)
        .get("rows")
        .dump();
    assert!(!out.contains("cancelled the tool offset"), "{out}");
    let plain: Vec<String> = ["T0101", "G97 S500 M3", "T0100", "G1 X10. F.1", "M30"]
        .map(str::to_string)
        .to_vec();
    let out = answer("program_checks", "fanuc-lathe", &plain)
        .get("rows")
        .dump();
    assert!(out.contains("cancelled the tool offset"), "{out}");
}

/// 5b-07: the name behind `CYCL DEF 12.1 PGM` and `SEL PATTERN` goes to the end of the block, so
/// the `S500` in it is no speed. The commands rewrote the name.
#[test]
fn the_name_of_a_program_or_a_pattern_is_not_scaled() {
    let half = object(&[("percent", Json::from(50i64))]);
    for block in [
        "3 CYCL DEF 12.1 PGM PART S500 F900",
        "3 SEL PATTERN PART S500 F900",
        "3 SEL PGM PART S500 F900",
        "3 CALL PGM PART S500 F900",
        "3 SEL TABLE PART S500 F900 ; S1",
    ] {
        let lines: Vec<String> = [
            "0 BEGIN PGM A MM",
            "1 TOOL CALL 5 Z S800",
            "2 L X+10 R0 F100 M3",
            block,
            "4 L X+20",
            "5 END PGM A MM",
        ]
        .map(str::to_string)
        .to_vec();
        for (command, scaled) in [
            ("scale_speed", "TOOL CALL 5 Z S400"),
            ("scale_feed", "R0 F50 M3"),
        ] {
            let out = answer_with(command, "heidenhain-klartext", &lines, half.clone());
            let text = out.get("text").as_str().unwrap();
            assert!(text.contains(scaled), "{command}: {text}");
            assert!(text.contains(block), "{command}: {text}");
        }
        let list = answer("tool_list", "heidenhain-klartext", &lines);
        assert_eq!(row_text(&list.get("rows").items()[0]), "T5@2 S800 F100");
    }
}

/// 5b-08: the angle beside `M19` was a speed where it is written as an assignment (`S=45` is
/// `S45`), and where `M19` names the master spindle by its number (`S45 M1=19`).
#[test]
fn the_angle_beside_m19_is_no_speed_however_it_is_written() {
    let run = |profile: &str, blocks: &[&str]| {
        let mut program: Vec<String> = ["T1 D1 M6", "S1000 M3", "G1 X10 F100"]
            .map(str::to_string)
            .to_vec();
        program.extend(blocks.iter().map(|block| block.to_string()));
        let list = answer("tool_list", profile, &program);
        let params = object(&[
            ("percent", Json::from(50i64)),
            ("otherSpindles", Json::Bool(false)),
        ]);
        let scaled = answer_with("scale_speed", profile, &program, params);
        let text = scaled.get("text").as_str().unwrap();
        let written: Vec<String> = text.split('\n').skip(3).map(str::to_string).collect();
        let speed = list.get("rows").items()[0]
            .get("speed")
            .as_str()
            .unwrap()
            .to_string();
        let said = scaled.get("findings").dump() + &list.get("findings").dump();
        (written, speed, said)
    };
    for profile in ["sinumerik", "sinumerik-mill"] {
        for (blocks, word) in [
            (&["M19 S=45"][..], "S=45"),
            (&["S=45 M19"], "S=45"),
            (&["S45 M1=19"], "S45"),
            (&["M1=19 S=45"], "S=45"),
            (&["M[1]=19 S45"], "S45"),
            (&["M0=19 S45"], "S45"),
            (&["SETMS(2)", "S45 M2=19"], "S45"),
        ] {
            let (written, speed, said) = run(profile, blocks);
            assert_eq!(written, blocks, "{profile}");
            assert_eq!(speed, "1000", "{profile}: {blocks:?}");
            for says in [
                format!("{word} is a value of M19, not a spindle speed, so it is left as written."),
                format!("{word} beside M19 is taken as the angle the spindle turns to"),
            ] {
                assert!(said.contains(&says), "{profile}: {blocks:?}: {said}");
            }
        }
        // The speed of the master spindle beside an `M19` of another one, and of one that starts.
        for (block, scaled) in [
            ("S500 M2=19", "S250 M2=19"),
            ("S=500 M2=19", "S=250 M2=19"),
            ("S500 M3 M2=19", "S250 M3 M2=19"),
            ("S=500 M1=3 M2=19", "S=250 M1=3 M2=19"),
            ("S=500 M3", "S=250 M3"),
        ] {
            let (written, speed, said) = run(profile, &[block]);
            assert_eq!(written, [scaled], "{profile}");
            assert_eq!(speed, "500-1000", "{profile}: {block}");
            assert!(!said.contains("M19,"), "{profile}: {block}: {said}");
        }
        // `SETMS` alone goes back to the spindle the machine is set up with.
        let (written, ..) = run(profile, &["SETMS(2)", "SETMS", "S500 M2=19"]);
        assert_eq!(written[2], "S250 M2=19", "{profile}");
    }
}

/// `#1=5 S2000`: whether the control reads a word behind a variable of the same block is not known
/// (5d-68), so the list names it and does not count it. In front of the variable it is listed.
#[test]
fn a_rate_behind_a_variable_of_the_block_is_named() {
    for (profile, set) in [("fanuc-gcode", "#1=5"), ("sinumerik", "R1=5")] {
        let lines = |rates: String| {
            let block = ["T1 M6", "G94 S500 M3", &rates, "G1 X1 F100", "X2", "M30"];
            block.map(String::from).to_vec()
        };
        let listed = |answer: &Json| {
            let row = &answer.get("rows").items()[0];
            ["feed", "speed"].map(|key| {
                let text = row.get(key).as_str().unwrap_or("");
                text.split(' ').next().unwrap_or("").to_string()
            })
        };
        let behind = answer("tool_list", profile, &lines(format!("{set} S2000 F300")));
        assert_eq!(listed(&behind), ["100", "500"], "{profile}");
        let said = behind.dump();
        for word in ["S2000", "F300"] {
            let text = format!("{word} stands behind a variable that its block sets");
            assert!(said.contains(&text), "{profile}: {said}");
        }
        let front = answer("tool_list", profile, &lines(format!("S2000 F300 {set}")));
        assert_eq!(listed(&front), ["100-300", "500-2000"], "{profile}");
        assert!(front.get("findings").items().is_empty(), "{profile}");
    }
}
