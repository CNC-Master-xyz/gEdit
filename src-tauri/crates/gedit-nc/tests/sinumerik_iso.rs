//! A Sinumerik program with a part in the ISO dialect: behind `G291`, or above the first `G290`
//! (D7.6). The control reads Fanuc-style code there, which the Siemens profile reads as something
//! else, so the commands that compute or change positions, and Scale Spindle Speeds, refuse the
//! whole program and name the block. The switch: programming manual NC programming, 840D sl, 2019, p. 1025-1026. Every program is
//! synthetic. `src/lib/core/profiles/isoSwitch.test.ts` reads the same cases.

use std::path::PathBuf;

use gedit_nc::json::{Json, Obj};
use gedit_nc::script::Outcome;
use gedit_nc::{backplot, commands, run};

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

fn lines_of(program: &[&str]) -> Vec<String> {
    program.iter().map(|line| line.to_string()).collect()
}

/// A whole document (`above` empty), or a selection with the lines `above` it and none below.
fn context(params: &str, machine: &str, above: &[&str], lines: usize) -> Json {
    let start = above.len() as i64 + 1;
    let mut input = vec![
        ("startLine", Json::Int(start)),
        ("endLine", Json::Int(start + lines as i64 - 1)),
    ];
    if above.is_empty() {
        input.push(("scope", Json::from("document")));
    } else {
        input.push(("scope", Json::from("selection")));
        let above = above.iter().map(|line| Json::from(*line)).collect();
        input.push(("precedingLines", Json::Arr(above)));
        input.push(("followingLines", Json::Arr(Vec::new())));
    }
    object(vec![
        ("contract", Json::Int(2)),
        ("input", object(input)),
        ("params", json(params)),
        ("machine", json(machine)),
        (
            "profile",
            load("tests/fixtures/resolved/profiles/sinumerik-mill.json"),
        ),
        (
            "codes",
            load("src/lib/data/codes/sinumerik.json")
                .get("codes")
                .clone(),
        ),
    ])
}

fn outcome(command: &str, params: &str, program: &[&str]) -> Outcome {
    let lines = lines_of(program);
    commands::run(command, &context(params, "{}", &[], lines.len()), &lines).expect("a command")
}

/// The Siemens part is lines 1 to 5, the ISO part lines 6 to 9.
const MIXED: [&str; 11] = [
    "N10 G290",
    "N20 G17 G54 G90 G71",
    "N30 T=\"MILL10\" M6",
    "N40 S5000 M3",
    "N50 G0 X10 Y10 Z5",
    "N60 G291",
    "N70 G01 X40. Y10. F500",
    "N80 G04 X2.",
    "N90 G01 Y30. (X50.)",
    "N100 G290",
    "N110 M30",
];

const REFUSAL: &str = "G291 in line 6 switches this program to the ISO dialect, and gEdit reads its positions in the Siemens language only.";

/// [`MIXED`] without the switch and without the ISO part: the program the command may run over.
fn siemens_only() -> Vec<&'static str> {
    [&MIXED[..5], &MIXED[10..]].concat()
}

/// The whole program is refused before the form is read (`{}` is no form of most commands),
/// with one sentence and no result. The Siemens part alone is not.
fn refuses(command: &str) {
    let refused = outcome(command, "{}", &MIXED);
    assert_eq!((refused.code, refused.stdout.as_str()), (1, ""));
    assert_eq!(refused.stderr, format!("{REFUSAL}\n"));
    let read = outcome(command, "{}", &siemens_only());
    assert!(!read.stderr.contains("ISO dialect"), "{}", read.stderr);
}

#[test]
fn translate_refuses() {
    refuses("translate");
}

#[test]
fn rotate_refuses() {
    refuses("rotate");
}

/// Before D7.6 the dwell `G04 X2.` of the ISO part became `G04 X-2.` without a word about it, and
/// the X in the comment got its sign turned.
#[test]
fn mirror_refuses() {
    refuses("mirror");
    let outcome = outcome("mirror", r#"{"about": "y-axis"}"#, &MIXED);
    assert_eq!((outcome.code, outcome.stdout.as_str()), (1, ""));
}

/// Before D7.6 5 more in X made the dwell of 2 seconds one of 7, and changed the comment.
#[test]
fn address_arithmetic_refuses() {
    refuses("address_arithmetic");
    let form = r#"{"operation": "add", "operand": 5, "addresses": ["X"]}"#;
    let outcome = outcome("address_arithmetic", form, &MIXED);
    assert_eq!((outcome.code, outcome.stdout.as_str()), (1, ""));
}

#[test]
fn extents_refuses() {
    refuses("extents");
}

#[test]
fn statistics_and_time_refuses() {
    refuses("time_estimate");
}

#[test]
fn expand_drilling_cycles_refuses() {
    refuses("expand_cycles");
}

#[test]
fn scale_feed_rates_refuses() {
    refuses("scale_feed");
}

const SPEED_REFUSAL: &str = "G291 in line 6 switches this program to the ISO dialect, and gEdit reads its speeds in the Siemens language only.";

fn lines_in(case: &Json) -> Vec<&str> {
    let lines = case.get("lines").items();
    lines.iter().filter_map(Json::as_str).collect()
}

/// Before this rule S500 became S250 without a word, and the tap `G84 ... F1.25` ran with a feed
/// that fits the old speed. The Siemens database has no `G84`, so the tap was not seen.
#[test]
fn scale_spindle_speeds_refuses() {
    let form = r#"{"percent": 50}"#;
    let shared = load("tests/fixtures/iso-switch.json");
    assert_eq!(shared.get("taps").items().len(), 3);
    for case in shared.get("taps").items() {
        let refused = outcome("scale_speed", form, &lines_in(case));
        assert_eq!((refused.code, refused.stdout.as_str()), (1, ""));
        let line = format!("in line {}", case.get("line").as_int().expect("a line"));
        let want = SPEED_REFUSAL.replace("in line 6", &line);
        assert_eq!(refused.stderr, format!("{want}\n"));
    }
    // The Siemens part alone, and a switch with no block behind it, are scaled.
    let siemens = outcome("scale_speed", form, &siemens_only());
    assert_eq!((siemens.code, siemens.stderr.as_str()), (0, ""));
    assert!(siemens.stdout.contains("S2500"), "{}", siemens.stdout);
    let nothing_behind = ["N10 S600 M3", "N20 G291", "N30 G290", "N40 G1 X10 F200"];
    let scaled = outcome("scale_speed", form, &nothing_behind);
    assert_eq!((scaled.code, scaled.stderr.as_str()), (0, ""));
    assert!(scaled.stdout.contains("S300"), "{}", scaled.stdout);
}

/// A selection above the ISO part runs. The speed in force where that part starts is left and said:
/// `G84` is no code of the Siemens language, so a tap down there would not be seen. A speed that is
/// replaced above the part is scaled, and a part that holds nothing but program ends stops nothing.
#[test]
fn the_speed_in_force_at_an_iso_part_below_the_selection_is_left() {
    let scale = |program: &[&str], from: usize, to: usize| {
        let program = lines_of(program);
        let mut context = context(r#"{"percent": 50}"#, "{}", &[], program.len());
        let input = selection(&program, from, to).get("input").clone();
        let members = context.as_obj().expect("an object").clone();
        let mut out = members;
        out.insert("input", input);
        context = Json::Obj(out);
        let outcome =
            commands::run("scale_speed", &context, &program[from - 1..to]).expect("a command");
        assert_eq!(outcome.code, 0, "{}", outcome.stderr);
        Json::parse(&outcome.stdout).expect("a result")
    };
    let text = |result: &Json| result.get("text").as_str().expect("a text").to_string();
    let program = [
        "N10 S800 M3",
        "N15 G1 X5 F100",
        "N20 S500",
        "N30 G291",
        "N40 G84 X0 Z-10. F1.25",
        "N50 G290",
        "N60 M30",
    ];
    let left = scale(&program, 1, 3);
    assert_eq!(text(&left), "N10 S400 M3\nN15 G1 X5 F100\nN20 S500");
    let said = left.get("findings").dump();
    assert!(
        said.contains("S500 is the speed in force where G291 in line 4 switches this program"),
        "{said}"
    );
    let message = left.get("message").as_str().expect("a message");
    assert!(
        message.contains("1 speed left as written because of the ISO part below"),
        "{message}"
    );
    assert_eq!(text(&scale(&program, 1, 1)), "N10 S400 M3");
    // The switch in the last selected line, and the blocks above the first G290 of the next program.
    assert_eq!(text(&scale(&program, 3, 4)), "N20 S500\nN30 G291");
    let next = [
        "PROC MAIN",
        "S500 M3",
        "M30",
        "%_N_SUB_SPF",
        "G84 X0 Z-10. R2. F1.25",
        "G290",
        "M17",
    ];
    let above = scale(&next, 2, 2);
    assert_eq!(text(&above), "S500 M3");
    assert!(
        above
            .get("findings")
            .dump()
            .contains("the blocks above G290 in line 6 start"),
        "{}",
        above.dump()
    );
    let nothing = ["N10 S600 M3", "N20 G291", "N30 M99", "N40 G290"];
    assert_eq!(text(&scale(&nothing, 1, 1)), "N10 S300 M3");
}

#[test]
fn the_backplot_refuses() {
    let lines = lines_of(&MIXED);
    let refused = backplot::compute(&context("{}", "{}", &[], lines.len()), &lines);
    assert_eq!(refused, Err(REFUSAL.to_string()));
    let lines = lines_of(&siemens_only());
    assert!(backplot::compute(&context("{}", "{}", &[], lines.len()), &lines).is_ok());
}

/// The same commands as on a dialect whose positions are not read, the ones that change speeds, and
/// no other.
#[test]
fn only_the_commands_that_need_the_positions_or_change_speeds_refuse() {
    let shared = load("tests/fixtures/heidenhain-iso/position-commands.json");
    let listed: Vec<&str> = shared.items().iter().filter_map(Json::as_str).collect();
    let shared = load("tests/fixtures/iso-switch.json");
    let speeds = shared.get("speedCommands").items();
    let speeds: Vec<&str> = speeds.iter().filter_map(Json::as_str).collect();
    for name in commands::NAMES {
        let refused = outcome(name, "{}", &MIXED).stderr;
        let positions = refused.contains(REFUSAL);
        assert_eq!(positions, listed.contains(&name), "{name}");
        let scales = refused.contains(SPEED_REFUSAL);
        assert_eq!(scales, speeds.contains(&name), "{name}");
    }
}

/// The lines above a selection count: the control reads it in the mode they left.
#[test]
fn a_selection_below_the_switch_is_refused_and_one_above_it_is_not() {
    let form = r#"{"operation": "add", "operand": 5, "addresses": ["X"]}"#;
    let run = |above: &[&str], selected: &[&str]| {
        let lines = lines_of(selected);
        let context = context(form, "{}", above, lines.len());
        commands::run("address_arithmetic", &context, &lines).expect("a command")
    };
    let below = run(&MIXED[..6], &MIXED[6..7]);
    assert_eq!((below.code, below.stdout.as_str()), (1, ""));
    assert_eq!(below.stderr, format!("{REFUSAL}\n"));
    let above = run(&MIXED[..4], &MIXED[4..5]);
    assert_eq!((above.code, above.stderr.as_str()), (0, ""));
    assert!(above.stdout.contains("X15"), "{}", above.stdout);
    let scale = |above: &[&str], selected: &[&str]| {
        let lines = lines_of(selected);
        let context = context(r#"{"percent": 50}"#, "{}", above, lines.len());
        commands::run("scale_speed", &context, &lines).expect("a command")
    };
    let below = scale(&MIXED[..6], &MIXED[6..7]);
    assert_eq!(below.stderr, format!("{SPEED_REFUSAL}\n"));
    let above = scale(&MIXED[..3], &MIXED[3..4]);
    assert_eq!((above.code, above.stderr.as_str()), (0, ""));
    assert!(above.stdout.contains("S2500"), "{}", above.stdout);
}

/// The context of the lines `from` to `to` of `program`, with the lines around them, as the app
/// sends them.
fn selection(program: &[String], from: usize, to: usize) -> Json {
    let texts = |lines: &[String]| {
        let lines = lines.iter().map(|line| Json::from(line.as_str()));
        Json::Arr(lines.collect())
    };
    let whole = context("{}", "{}", &[], program.len());
    object(vec![
        (
            "input",
            object(vec![
                ("scope", Json::from("selection")),
                ("startLine", Json::Int(from as i64)),
                ("endLine", Json::Int(to as i64)),
                ("precedingLines", texts(&program[..from - 1])),
                ("followingLines", texts(&program[to..])),
            ]),
        ),
        ("profile", whole.get("profile").clone()),
        ("codes", whole.get("codes").clone()),
    ])
}

#[test]
fn the_switch_is_found_where_the_app_finds_it() {
    let shared = load("tests/fixtures/iso-switch.json");
    assert!(shared.get("cases").items().len() >= 40);
    for case in shared.get("cases").items() {
        let lines = lines_of(&lines_in(case));
        let selected = case.get("selection").items();
        let got = match selected {
            [from, to] => {
                let line = |number: &Json| number.as_int().expect("a line") as usize;
                let (from, to) = (line(from), line(to));
                run::program_refusal(&selection(&lines, from, to), &lines[from - 1..to])
            }
            _ => run::program_refusal(&context("{}", "{}", &[], lines.len()), &lines),
        };
        let want = case.get("line").as_int().map(|line| {
            let code = case.get("code").as_str().expect("a code");
            if matches!(case.get("above"), Json::Bool(true)) {
                format!("The blocks above {code} in line {line} are written in the ISO dialect, and gEdit reads their positions in the Siemens language only.")
            } else {
                REFUSAL.replace("G291 in line 6", &format!("{code} in line {line}"))
            }
        });
        assert_eq!(got, want, "{}", case.get("name").dump());
    }
}

/// `R` with a number is a mark, and the R parameters of the Siemens language are none. The pages are
/// in `isoSwitch.test.ts`, which reads the same blocks.
#[test]
fn r_with_a_number_is_a_mark() {
    let shared = load("tests/fixtures/iso-switch.json");
    let refusal = |block: &Json| {
        let block = block.as_str().expect("a block");
        let lines = lines_of(&["N10 G17 G90 G54", block, "N30 G290", "N40 M30"]);
        let context = context("{}", "{}", &[], lines.len());
        (block.to_string(), run::program_refusal(&context, &lines))
    };
    assert!(shared.get("rMarks").items().len() >= 8);
    assert!(shared.get("rNoMarks").items().len() >= 15);
    for (block, refused) in shared.get("rMarks").items().iter().map(refusal) {
        let refused = refused.unwrap_or_else(|| panic!("{block}"));
        assert!(refused.contains("above G290 in line 3"), "{block}");
    }
    for (block, refused) in shared.get("rNoMarks").items().iter().map(refusal) {
        assert_eq!(refused, None, "{block}");
    }
}

/// 500 rev/min and `F625` are a pitch of 1.25 mm (ISO milling, 840D sl / 828D, 2012, p. 106): before,
/// Scale Feed wrote `F313` and Scale Speed `S250`, both without a word.
#[test]
fn a_left_hand_tap_above_the_first_g290_is_not_scaled() {
    let program = [
        "N10 G90 G54",
        "N20 S500 M04",
        "N30 G00 X10. Y10.",
        "N35 G74 Z-10. R2. F625",
        "N40 G80",
        "N900 G290",
        "N910 M30",
    ];
    for (command, what) in [("scale_feed", "positions"), ("scale_speed", "speeds")] {
        let refused = outcome(command, r#"{"percent": 50}"#, &program);
        assert_eq!((refused.code, refused.stdout.as_str()), (1, ""));
        assert_eq!(refused.stderr, format!("The blocks above G290 in line 6 are written in the ISO dialect, and gEdit reads their {what} in the Siemens language only.\n"));
    }
}

/// The macro example of ISO milling, 840D sl / 828D, 2012, p. 137 switches right before its end. It
/// ran before the refusal was written, and so did the program of the fixed-point check.
#[test]
fn a_program_that_switches_right_before_its_end_runs() {
    let shift = r#"{"dx": 1}"#;
    let macro_example = ["G290", "G90 G54", "G0 X10 Y0 Z5", "G291", "M17"];
    let moved = outcome("translate", shift, &macro_example);
    assert_eq!((moved.code, moved.stderr.contains("ISO")), (0, false));
    assert!(moved.stdout.contains("X11"), "{}", moved.stdout);
    let text = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../../tests/fixtures/scripts/program_checks/sinumerik-fixed-point/input.nc"),
    );
    let text = text.expect("the fixture");
    let lines: Vec<&str> = text.lines().collect();
    assert!(text.contains("G291"));
    for name in commands::NAMES {
        let ran = outcome(name, "{}", &lines);
        assert!(
            !ran.stderr.contains("ISO dialect"),
            "{name}: {}",
            ran.stderr
        );
        assert!(
            !ran.stdout.contains("in the Siemens language only"),
            "{name}: {}",
            ran.stdout
        );
    }
}

/// Check Program runs and warns at the switch, but does not compare positions with the travel.
#[test]
fn check_program_leaves_the_travel_out_and_says_so() {
    let limits = r#"{"limits": {"units": "mm", "travel": {"X": {"min": 0, "max": 20}}}}"#;
    let checked = |program: &[&str]| {
        let lines = lines_of(program);
        let context = context("{}", limits, &[], lines.len());
        let outcome = commands::run("program_checks", &context, &lines).expect("a command");
        assert_eq!((outcome.code, outcome.stderr.as_str()), (0, ""));
        outcome.stdout
    };
    let mixed = checked(&MIXED);
    assert!(
        mixed.contains(&format!("Travel is not checked: {REFUSAL}")),
        "{mixed}"
    );
    assert!(!mixed.contains("travelLimit"), "{mixed}");
    let mut siemens = siemens_only();
    siemens.insert(5, "N55 X40");
    let siemens = checked(&siemens);
    assert!(siemens.contains("travelLimit"), "{siemens}");
    assert!(!siemens.contains("Travel is not checked"), "{siemens}");
}

/// The checks read an ISO part above the first `G290` too, so they say it, once, at its first block.
/// A Siemens program with a `G290` further down gets no such finding.
#[test]
fn check_program_warns_of_an_iso_part_above_the_first_g290() {
    let above = [
        "%_N_PART_MPF",
        "N1 G90 G54 S600 M3",
        "N2 G04 X2.",
        "N3 G01 X10. (x5. ; b) F100",
        "N5 G290",
        "N10 G0 X200",
        "N30 M30",
    ];
    let finding = |outcome: Outcome| {
        let report = json(&outcome.stdout);
        let rows = report.get("rows").items().iter();
        let rows = rows.filter(|row| row.get("checkId").as_str() == Some("languageSwitch"));
        let rows = rows.map(|row| {
            let message = row.get("message").as_str().expect("a message").to_string();
            (row.get("line").as_int().expect("a line"), message)
        });
        rows.collect::<Vec<_>>()
    };
    let text = "The control reads the blocks above G290 in line 5 in its ISO dialect; these checks read them as written for this profile";
    let whole = finding(outcome("program_checks", "{}", &above));
    assert_eq!(whole, [(2, text.to_string())]);
    // A selection inside the part, whose G290 stands below it; and one below the G290.
    let lines = lines_of(&above);
    let run = |from: usize, to: usize| {
        let context = selection(&lines, from, to);
        commands::run("program_checks", &context, &lines[from - 1..to]).expect("a command")
    };
    assert_eq!(finding(run(3, 3)), [(3, text.to_string())]);
    assert_eq!(finding(run(6, 7)), []);
    let shared = load("tests/fixtures/iso-switch.json");
    for case in shared.get("plainSiemens").items() {
        let found = finding(outcome("program_checks", "{}", &lines_in(case)));
        assert_eq!(found, [], "{}", case.get("name").dump());
    }
}

/// Every built-in command with a form that it accepts for these programs.
const FORMS: [(&str, &str); 11] = [
    ("translate", r#"{"dx": 1}"#),
    ("rotate", r#"{"angle": 90}"#),
    ("mirror", r#"{"about": "y-axis"}"#),
    (
        "address_arithmetic",
        r#"{"operation": "add", "operand": 5, "addresses": ["X"]}"#,
    ),
    ("scale_feed", r#"{"percent": 50}"#),
    ("scale_speed", r#"{"percent": 50}"#),
    ("extents", "{}"),
    ("time_estimate", "{}"),
    ("tool_list", "{}"),
    ("expand_cycles", "{}"),
    ("program_checks", "{}"),
];

const CHANGING: [&str; 6] = [
    "translate",
    "rotate",
    "mirror",
    "address_arithmetic",
    "scale_feed",
    "scale_speed",
];

/// A `G290` further down in a Siemens program is no sign of an ISO part: every command ran over
/// these programs before D7.6, and one that needs the positions does its work again.
#[test]
fn a_siemens_program_with_a_g290_further_down_runs() {
    let shared = load("tests/fixtures/iso-switch.json");
    assert_eq!(shared.get("plainSiemens").items().len(), 4);
    for case in shared.get("plainSiemens").items() {
        let program = lines_in(case);
        let without: Vec<&str> = program
            .iter()
            .map(|line| if line.contains("G290") { "" } else { line })
            .collect();
        let name = case.get("name").dump();
        assert_eq!(FORMS.len(), commands::NAMES.len());
        for (command, form) in FORMS {
            let ran = outcome(command, form, &program);
            assert_eq!((ran.code, ran.stderr.as_str()), (0, ""), "{name} {command}");
            assert!(!ran.stdout.contains("ISO dialect"), "{name} {command}");
            // The block with the G290 changes nothing in what the command does with the others.
            let read = outcome(command, form, &without);
            assert_eq!(read.code, 0, "{name} {command}");
            if CHANGING.contains(&command) {
                let g290 = program.iter().find(|line| line.contains("G290"));
                let ran = ran.stdout.replace(g290.expect("a G290"), "");
                assert_eq!(ran, read.stdout, "{name} {command}");
            }
        }
    }
}

// -- 5d-55: a machine whose control starts in ISO mode ----------------------------------

/// `context` on the milling profile as the app sends it with the machine setting `startLanguage`.
fn on_machine(mut context: Json, choice: &str) -> Json {
    let path = format!(
        "tests/fixtures/resolved/effective/sinumerik-mill/variant-startLanguage-{choice}.json"
    );
    if let Json::Obj(members) = &mut context {
        members.insert("profile", load(&path).get("profile").clone());
    }
    context
}

const ALL_ISO: &str = "The machine starts in ISO mode and nothing switches this program to the Siemens language, so all of it is in the ISO dialect, and gEdit reads its positions in the Siemens language only.";

#[test]
fn a_program_is_iso_from_its_first_line_where_the_machine_starts_in_iso_mode() {
    let shared = load("tests/fixtures/iso-switch.json");
    assert!(shared.get("startsIso").items().len() >= 20);
    for case in shared.get("startsIso").items() {
        let lines = lines_of(&lines_in(case));
        let (from, to) = match case.get("selection").items() {
            [from, to] => (from.as_int().expect("a line"), to.as_int().expect("a line")),
            _ => (1, lines.len() as i64),
        };
        let (from, to) = (from as usize, to as usize);
        let whole = to - from + 1 == lines.len();
        let document = on_machine(context("{}", "{}", &[], lines.len()), "iso");
        let context = if whole {
            context("{}", "{}", &[], lines.len())
        } else {
            selection(&lines, from, to)
        };
        let got = run::program_refusal(&on_machine(context, "iso"), &lines[from - 1..to]);
        let above = matches!(case.get("above"), Json::Bool(true));
        let want = case.get("line").as_int().map(|line| match case.get("code").as_str() {
            Some(code) if above => format!("The blocks above {code} in line {line} are written in the ISO dialect, and gEdit reads their positions in the Siemens language only."),
            Some(code) => REFUSAL.replace("G291 in line 6", &format!("{code} in line {line}")),
            None => ALL_ISO.to_string(),
        });
        assert_eq!(got, want, "{}", case.get("name").dump());
        // The lines of the parts with a block in them are among the ones the app finds.
        let iso = case.get("iso").items().iter();
        let iso: Vec<_> = iso.filter_map(Json::as_int).collect();
        for part in run::iso_lines(&document, &run::scope_of(&document), &lines) {
            let found = (part.first..=part.last).all(|line| iso.contains(&line));
            assert!(found, "{}: {}", case.get("name").dump(), part.text());
        }
    }
}

/// The start language counts again at a program end, so a second program with a head of the ISO
/// dialect is ISO code: the commands refuse the file, and the tool list reads the first program only.
#[test]
fn a_second_program_with_an_iso_head_is_not_read_as_siemens_code() {
    let first = ["O0001", "G290", "T1 M6", "S500 F100", "G1 X5", "M30"];
    let second = ["S800 F200", "G1 X50 Y5", "M30"];
    for head in ["O0002", ":0002", "%", "%MPF200"] {
        let program = lines_of(&[&first[..], &[head], &second[..]].concat());
        let run = |command: &str, form: &str, choice: &str| {
            let context = on_machine(context(form, "{}", &[], program.len()), choice);
            commands::run(command, &context, &program).expect("a command")
        };
        for (command, form) in FORMS {
            if CHANGING.contains(&command) {
                let ran = run(command, form, "iso");
                assert_eq!((ran.code, ran.stdout.as_str()), (1, ""), "{head} {command}");
                assert!(ran.stderr.contains("starts in ISO mode"), "{}", ran.stderr);
                let siemens = run(command, form, "siemens");
                assert!(!siemens.stderr.contains("ISO"), "{}", siemens.stderr);
            }
        }
        let report = json(&run("tool_list", "{}", "iso").stdout);
        let rows = report.get("rows").items();
        assert_eq!(rows[0].get("feed").as_str(), Some("100"), "{head}");
        assert_eq!(tool_rows(&report)[1].3, "iso-part", "{head}");
    }
}

/// A program that starts with `PROC`, and one with its `G290` in the first block, are Siemens code on
/// such a machine too: every command answers what it answers on the other one, byte for byte.
#[test]
fn a_siemens_program_runs_the_same_where_the_machine_starts_in_iso_mode() {
    let body = [
        "N10 G17 G54 G90 G71",
        "N20 T=\"MILL10\" M6",
        "N30 S5000 M3 F500",
        "N40 G0 X10 Y10 Z5",
        "N50 G1 Z-5",
        "N60 X40 Y20",
        "N70 G0 Z50",
        "N80 M30",
    ];
    for head in ["PROC PART", "G290"] {
        let program = lines_of(&[&[head][..], &body[..]].concat());
        for (command, form) in FORMS {
            let run = |choice: &str| {
                let context = on_machine(context(form, "{}", &[], program.len()), choice);
                commands::run(command, &context, &program).expect("a command")
            };
            let (iso, siemens) = (run("iso"), run("siemens"));
            assert_eq!((iso.code, iso.stderr.as_str()), (0, ""), "{head} {command}");
            assert_eq!(iso.stdout, siemens.stdout, "{head} {command}");
        }
    }
}

/// Without a `G290` the commands refuse with the reason, and Check Program says it once.
#[test]
fn a_program_without_a_g290_is_refused_and_names_no_code() {
    let program = lines_of(&["N10 G54 S600 M3", "N20 G01 X10. F200", "N30 M30"]);
    let run = |command: &str| {
        let context = on_machine(context("{}", "{}", &[], program.len()), "iso");
        commands::run(command, &context, &program).expect("a command")
    };
    assert_eq!(run("mirror").stderr, format!("{ALL_ISO}\n"));
    let speeds = ALL_ISO.replace("positions", "speeds");
    assert_eq!(run("scale_speed").stderr, format!("{speeds}\n"));
    let report = json(&run("program_checks").stdout);
    let rows = report.get("rows").items().iter();
    let rows: Vec<_> = rows
        .filter(|row| row.get("checkId").as_str() == Some("languageSwitch"))
        .map(|row| {
            (
                row.get("line").as_int(),
                row.get("message").as_str().unwrap_or_default().to_string(),
            )
        })
        .collect();
    assert_eq!(rows, [(Some(1), "The machine starts in ISO mode and nothing switches this program to the Siemens language: the control reads all of it in its ISO dialect; these checks read it as written for this profile".to_string())]);
}

/// The feed and the speed still in force where the next program of the file starts in ISO mode stay
/// as written, and the text names the line, not a code that is not there.
#[test]
fn what_is_in_force_above_a_program_in_iso_mode_is_left() {
    let program = lines_of(&[
        "%_N_ONE_MPF",
        "N10 G290",
        "N20 G1 X10 F200 S600 M3",
        "%_N_TWO_MPF",
        "N10 G84 Z-10. F200",
        "N20 M30",
    ]);
    for command in ["scale_speed", "scale_feed"] {
        let mut context = on_machine(selection(&program, 2, 3), "iso");
        if let Json::Obj(members) = &mut context {
            members.insert("params", json(r#"{"percent": 50}"#));
        }
        let ran = commands::run(command, &context, &program[1..3]).expect("a command");
        assert_eq!((ran.code, ran.stderr.as_str()), (0, ""), "{command}");
        assert!(
            ran.stdout
                .contains("line 5, on a machine that starts in ISO mode"),
            "{command}: {}",
            ran.stdout
        );
    }
}

// -- 5d-54: the tool list leaves the ISO part unread and says so ------------------------

fn tool_rows(report: &Json) -> Vec<(i64, String, String, String)> {
    let text = |row: &Json, key: &str| row.get(key).as_str().unwrap_or_default().to_string();
    let rows = report.get("rows").items().iter();
    rows.map(|row| {
        (
            row.get("line").as_int().expect("a line"),
            text(row, "tool"),
            text(row, "description"),
            text(row, "reason"),
        )
    })
    .collect()
}

const WITH_ISO_TOOLS: [&str; 11] = [
    "N10 T1 M6",
    "N20 S1000 M3",
    "N30 G1 X10 F100",
    "N40 G291",
    "N50 T0202 M6 (DRILL 5)",
    "N60 S800 M3 (S900)",
    "N70 G290",
    "N80 G1 X20 F150",
    "N90 T3 M6",
    "N100 G1 X30 F200",
    "N110 M30",
];

#[test]
fn the_tool_list_names_the_iso_part_and_reads_no_tool_out_of_it() {
    let report = json(&outcome("tool_list", "{}", &WITH_ISO_TOOLS).stdout);
    let not_read = "Not read: lines 4 to 6 in the ISO dialect (G291 in line 4)";
    let row = |line, tool: &str, text: &str, reason: &str| {
        (line, tool.to_string(), text.to_string(), reason.to_string())
    };
    assert_eq!(
        tool_rows(&report),
        [
            row(1, "T1", "", ""),
            row(4, "", not_read, "iso-part"),
            row(9, "T3", "", ""),
        ]
    );
    let feeds: Vec<_> = report
        .get("rows")
        .items()
        .iter()
        .map(|row| row.get("feed").as_str())
        .collect();
    assert_eq!(feeds, [Some("100"), None, Some("200")]);
    let message = report.get("message").as_str().unwrap_or_default();
    assert!(
        message.ends_with("Not read: lines 4 to 6 in the ISO dialect."),
        "{message}"
    );
    // The tool of `N80` may be another one: its feed is in no range, and the list says so.
    let findings = report.get("findings").items();
    assert_eq!(findings.len(), 1, "{}", report.get("findings").dump());
    let text = findings[0].get("message").as_str().unwrap_or_default();
    assert_eq!(findings[0].get("line").as_int(), Some(4));
    assert!(
        text.starts_with("1 feed (F150) stands beside or behind this ISO part"),
        "{text}"
    );
}

#[test]
fn the_tool_list_reads_a_selection_beside_an_iso_part() {
    let lines = lines_of(&WITH_ISO_TOOLS);
    let rows = |from: usize, to: usize| {
        let context = selection(&lines, from, to);
        let ran = commands::run("tool_list", &context, &lines[from - 1..to]).expect("a command");
        assert_eq!((ran.code, ran.stderr.as_str()), (0, ""));
        let rows = tool_rows(&json(&ran.stdout));
        rows.into_iter()
            .map(|(line, tool, text, _)| (line, tool, text))
            .collect::<Vec<_>>()
    };
    let not_read = |lines: &str| format!("Not read: {lines} in the ISO dialect (G291 in line 4)");
    assert_eq!(rows(5, 5), [(5, String::new(), not_read("line 5"))]);
    assert_eq!(
        rows(6, 10),
        [
            (6, String::new(), not_read("line 6")),
            (9, "T3".to_string(), String::new())
        ]
    );
    assert_eq!(rows(8, 10), [(9, "T3".to_string(), String::new())]);
}

#[test]
fn the_tool_list_of_a_program_that_is_iso_as_a_whole_names_no_tool() {
    let program = lines_of(&["N10 T0202 M6", "N20 G1 X1. F200", "N30 M30"]);
    let context = on_machine(context("{}", "{}", &[], program.len()), "iso");
    let ran = commands::run("tool_list", &context, &program).expect("a command");
    let report = json(&ran.stdout);
    assert_eq!(
        tool_rows(&report),
        [(
            1,
            String::new(),
            "Not read: lines 1 to 3 in the ISO dialect (the machine starts in ISO mode)"
                .to_string(),
            "iso-part".to_string()
        )]
    );
    assert_eq!(
        report.get("message").as_str(),
        Some("No tool changes found. Not read: lines 1 to 3 in the ISO dialect.")
    );
}
