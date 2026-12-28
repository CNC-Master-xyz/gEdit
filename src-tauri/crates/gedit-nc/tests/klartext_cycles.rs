//! The Klartext cycles that got an entry with roadmap item 5h-06 (TNC 640 cycle manual
//! 892905-18, 2019). An entry only explains a cycle: no command may become quieter by it, neither
//! over the whole program nor over a selection that starts behind the cycle. Every program is
//! synthetic.

use std::collections::BTreeSet;
use std::path::PathBuf;

use gedit_nc::commands;
use gedit_nc::json::{Json, Obj};

fn load(path: &str) -> Json {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../tests/fixtures/resolved");
    let text = std::fs::read_to_string(root.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
    Json::parse(&text).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn object(pairs: &[(&str, Json)]) -> Json {
    let mut out = Obj::new();
    for (key, value) in pairs {
        out.insert(*key, value.clone());
    }
    Json::Obj(out)
}

fn texts(lines: &[String]) -> Json {
    let lines = lines.iter().map(|line| Json::from(line.as_str()));
    Json::Arr(lines.collect())
}

/// The profile, the codes and the machine of the Klartext dialect.
struct Klartext {
    profile: Json,
    codes: Vec<Json>,
    machine: Json,
}

impl Klartext {
    fn new() -> Klartext {
        let effective = load("effective/heidenhain-klartext/defaults.json");
        let codes = effective.get("codes").as_str().expect("codes");
        let codes = load(&format!("codes/{codes}.json"));
        Klartext {
            profile: effective.get("profile").clone(),
            codes: codes.get("codes").items().to_vec(),
            machine: effective.get("machine").clone(),
        }
    }

    /// The same data as it was before the entry `code`.
    fn without(mut self, code: &str) -> Klartext {
        let before = self.codes.len();
        self.codes.retain(|e| e.get("code").as_str() != Some(code));
        assert_eq!(self.codes.len() + 1, before, "{code}");
        self
    }

    /// `command` over `program` from line `from` to its end, or over all of it.
    fn run(&self, command: &str, params: &Json, program: &[String], from: Option<usize>) -> Answer {
        let first = from.unwrap_or(1);
        let mut input = vec![
            ("startLine", Json::Int(first as i64)),
            ("endLine", Json::Int(program.len() as i64)),
        ];
        if from.is_some() {
            input.push(("scope", Json::from("selection")));
            input.push(("precedingLines", texts(&program[..first - 1])));
        } else {
            input.push(("scope", Json::from("document")));
        }
        let context = object(&[
            ("contract", Json::Int(2)),
            ("input", object(&input)),
            ("params", params.clone()),
            ("profile", self.profile.clone()),
            ("codes", Json::Arr(self.codes.clone())),
            ("machine", self.machine.clone()),
        ]);
        let outcome = commands::run(command, &context, &program[first - 1..]).expect("a command");
        assert_eq!(
            (outcome.code, outcome.stderr.as_str()),
            (0, ""),
            "{command}"
        );
        let answer = Json::parse(&outcome.stdout).expect("an answer");
        let mut spoken = Vec::new();
        for row in answer.get("findings").items() {
            let severity = row.get("severity").as_str().unwrap_or("");
            if severity != "info" {
                spoken.push(row.get("line").as_int().unwrap_or(0) as usize);
            }
        }
        for row in answer.get("rows").items() {
            if let Some(line) = row.get("line").as_int() {
                spoken.push(line as usize);
            }
        }
        Answer {
            text: answer.get("text").as_str().unwrap_or("").to_string(),
            spoken,
        }
    }
}

/// What a command answers: the text, and the lines of its errors, warnings and rows.
struct Answer {
    text: String,
    spoken: Vec<usize>,
}

/// The commands every entry is probed with.
fn probes() -> Vec<(&'static str, Json)> {
    let arithmetic = |operation: &str| {
        let addresses = ["X", "Y", "Z"].map(Json::from).to_vec();
        object(&[
            ("operation", Json::from(operation)),
            ("operand", Json::Int(2)),
            ("addresses", Json::Arr(addresses)),
        ])
    };
    let half = object(&[("percent", Json::Int(50))]);
    vec![
        (
            "translate",
            object(&[("dx", Json::Int(5)), ("dz", Json::Int(7))]),
        ),
        ("rotate", object(&[("angle", Json::Int(90))])),
        ("mirror", object(&[("about", Json::from("y-axis"))])),
        ("mirror", object(&[("about", Json::from("z"))])),
        ("address_arithmetic", arithmetic("add")),
        ("address_arithmetic", arithmetic("multiply")),
        ("scale_feed", half.clone()),
        ("scale_speed", half),
        ("extents", object(&[])),
        ("time_estimate", object(&[])),
        ("program_checks", object(&[])),
    ]
}

const CYLINDER: &str = "Q1=-10 Q3=+0 Q6=2 Q10=3 Q11=100 Q12=350 Q16=25 Q17=0";

/// The cycles that run at the next call, with the words the control writes.
const CALLED: [(&str, &str); 18] = [
    // iTNC 530 cycle manual 670388-12, p. 264, 267-268.
    (
        "CYCL DEF 230",
        "Q225=-20 Q226=+4 Q227=+1 Q218=90 Q219=60 Q240=12 Q206=200 Q207=700 Q209=300 Q200=3",
    ),
    (
        "CYCL DEF 231",
        "Q225=+2 Q226=+3 Q227=-4 Q228=+80 Q229=+6 Q230=-1 Q231=+8 Q232=+70 Q233=+9 Q234=+75 Q235=+72 Q236=+11 Q240=30 Q207=700",
    ),
    ("CYCL DEF 27", CYLINDER),
    (
        "CYCL DEF 28",
        "Q1=-10 Q3=+0 Q6=2 Q10=3 Q11=100 Q12=350 Q16=25 Q17=0 Q20=12 Q21=0",
    ),
    (
        "CYCL DEF 29",
        "Q1=-10 Q3=+0 Q6=2 Q10=3 Q11=100 Q12=350 Q16=25 Q17=0 Q20=12",
    ),
    ("CYCL DEF 39", CYLINDER),
    (
        "CYCL DEF 272",
        "Q202=20 Q370=0.4 Q207=500 Q568=0.6 Q253=750 Q200=2 Q438=-1 Q577=0.2 Q351=+1",
    ),
    (
        "CYCL DEF 273",
        "Q370=1 Q385=500 Q568=0.3 Q253=750 Q200=2 Q438=-1",
    ),
    (
        "CYCL DEF 274",
        "Q338=0 Q385=500 Q253=750 Q200=2 Q14=+0 Q438=-1 Q351=+1",
    ),
    (
        "CYCL DEF 275",
        "Q215=0 Q219=12 Q368=0.2 Q436=2 Q207=500 Q351=+1 Q201=-20 Q202=5 Q206=150 Q338=5 Q385=500 Q200=2 Q203=+0 Q204=50 Q366=2 Q369=0 Q439=0",
    ),
    (
        "CYCL DEF 276",
        "Q1=-20 Q3=+0 Q7=+50 Q10=-5 Q11=150 Q12=500 Q15=+1 Q18=0 Q446=0.01 Q447=10 Q448=2",
    ),
    (
        "CYCL DEF 286",
        "Q215=0 Q200=2 Q260=+100 Q545=0 Q546=0 Q547=0 Q550=1 Q533=0 Q530=2 Q253=750 Q553=10 Q554=0 Q548=0 Q463=1 Q488=0.3 Q478=0.3 Q483=0.4 Q505=0.2 Q549=0",
    ),
    (
        "CYCL DEF 287",
        "Q240=0 Q584=+1 Q585=+999 Q200=2 Q260=+100 Q545=0 Q546=0 Q547=0 Q550=1 Q533=0 Q530=2 Q253=750 Q586=1 Q587=0.1 Q588=0.2 Q589=0.05 Q580=0.2",
    ),
    (
        "CYCL DEF 292",
        "Q560=1 Q336=0 Q546=3 Q529=0 Q221=0 Q441=0.5 Q449=2000 Q491=+15 Q357=2 Q445=+50",
    ),
    (
        "CYCL DEF 810",
        "Q215=0 Q460=2 Q499=0 Q463=1 Q478=0.3 Q483=0.4 Q484=+0.2 Q505=0.2 Q487=1 Q488=+0 Q479=0 Q480=+0 Q482=+0 Q506=0",
    ),
    (
        "CYCL DEF 831",
        "Q471=0 Q460=2 Q491=+75 Q472=+2 Q473=+0 Q492=+0 Q494=-20 Q474=+0 Q463=1 Q467=+30 Q468=0 Q470=+0 Q475=1 Q476=1",
    ),
    (
        "CYCL DEF 862",
        "Q215=0 Q460=2 Q491=+75 Q492=+0 Q493=+50 Q494=-20 Q495=+5 Q501=1 Q502=0.5 Q500=1.5 Q496=+5 Q503=1 Q504=0.5 Q478=0.3 Q483=0.4 Q484=+0.2 Q505=0.2 Q463=1 Q510=0.8 Q511=100 Q462=0 Q211=3",
    ),
    (
        "CYCL DEF 880",
        "Q215=0 Q540=0 Q541=20 Q542=0 Q543=0.1 Q544=+0 Q545=+0 Q546=3 Q547=+0 Q550=1 Q533=0 Q530=2 Q253=750 Q260=+100 Q553=10 Q551=+0 Q552=-10 Q463=1 Q460=2 Q488=+0 Q478=0.3 Q483=0.4 Q505=0.2",
    ),
];
const OCM_DATA: (&str, &str) = (
    "CYCL DEF 271",
    "Q203=+0 Q201=-20 Q368=0.5 Q369=0.5 Q260=+100 Q578=0.2 Q569=1",
);
const GEAR_DATA: (&str, &str) = (
    "CYCL DEF 285",
    "Q551=+0 Q552=-10 Q540=1 Q541=+20 Q542=0 Q563=10 Q543=0.1 Q544=0",
);

const FIRST: usize = 5;

/// A program that defines `cycle` on the lines from `FIRST` on, and the line behind it.
fn program((code, words): (&str, &str), behind: &[&str]) -> (Vec<String>, usize) {
    let mut lines = vec![
        "BEGIN PGM T MM".to_string(),
        "TOOL CALL 5 Z S3000 F500".to_string(),
        "L Z+100 R0 FMAX M3".to_string(),
        "L X+0 Y+0 R0 FMAX".to_string(),
        format!("{code} NAME ~"),
    ];
    let words: Vec<&str> = words.split(' ').collect();
    for (at, word) in words.iter().enumerate() {
        let more = if at + 1 < words.len() { " ~" } else { "" };
        lines.push(format!("  {word}{more}"));
    }
    let next = lines.len() + 1;
    lines.extend(behind.iter().map(|line| line.to_string()));
    (lines, next)
}

/// One call only: a report may name the cycle once for all its calls.
const CALLS: [&str; 6] = [
    "L X+20 Y+20 R0 FMAX M99",
    "L IX+10 R0 FMAX",
    "L X+50 Y+0 F300",
    "L Z+100 R0 FMAX",
    "M30",
    "END PGM T MM",
];

/// The lines an answer speaks of, all lines of the definition as its first.
fn blocks(answer: &Answer, next: usize) -> BTreeSet<usize> {
    let block = |line: &usize| {
        if (FIRST..next).contains(line) {
            FIRST
        } else {
            *line
        }
    };
    answer.spoken.iter().map(block).collect()
}

#[test]
fn a_cycle_with_an_entry_is_never_quieter_than_an_unknown_one() {
    for cycle in CALLED.iter().chain([&OCM_DATA, &GEAR_DATA]) {
        let new = Klartext::new();
        let old = Klartext::new().without(cycle.0);
        let (program, next) = program(*cycle, &CALLS);
        for from in [
            None,
            Some(FIRST),
            Some(next),
            Some(next + 1),
            Some(next + 2),
        ] {
            for (command, params) in probes() {
                // The levels of cycle 271 are reviewed, as the ones of cycle 20: Address
                // Arithmetic moves them (`the_levels_of_the_ocm_data_move_with_z`).
                if cycle.0 == OCM_DATA.0 && command == "address_arithmetic" {
                    continue;
                }
                let was = blocks(&old.run(command, &params, &program, from), next);
                let is = blocks(&new.run(command, &params, &program, from), next);
                let gone: Vec<&usize> = was.difference(&is).collect();
                assert!(
                    gone.is_empty(),
                    "{} {command} from {from:?}: quiet on {gone:?}",
                    cycle.0
                );
            }
        }
    }
}

/// The contour of a cylinder cycle is written flat, Y of it is an angle (or a length) around the
/// cylinder (p. 333-345): a shift, a turn or a mirror of the program is not one of the part.
#[test]
fn the_transformations_refuse_a_cycle_whose_positions_nobody_reviewed() {
    let klartext = Klartext::new();
    for cycle in CALLED.iter().chain([&OCM_DATA, &GEAR_DATA]) {
        let (program, next) = program(*cycle, &CALLS);
        for (command, params) in probes() {
            if !["translate", "rotate", "mirror"].contains(&command) {
                continue;
            }
            let answer = klartext.run(command, &params, &program, None);
            // A mirror about Z only moves nothing in the plane, but the depth of a cycle turns.
            assert_eq!(answer.text, program.join("\n"), "{} {command}", cycle.0);
            let spoken = blocks(&answer, next);
            assert!(
                spoken.contains(&FIRST) || spoken.contains(&next),
                "{} {command}: {spoken:?}",
                cycle.0
            );
        }
    }
}

/// 270 and 239 act where they stand and hold no position, so an entry would let the
/// transformations pass; 238 runs a program of the machine builder. They stay without one.
#[test]
fn the_cycles_no_mark_can_describe_are_still_refused() {
    let klartext = Klartext::new();
    let translate = object(&[("dx", Json::Int(5))]);
    for cycle in [
        ("CYCL DEF 270", "Q390=1 Q391=1 Q392=5 Q393=90 Q394=0"),
        ("CYCL DEF 239", "Q570=1"),
        ("CYCL DEF 238", "Q570=1"),
    ] {
        let (program, next) = program(cycle, &CALLS);
        let answer = klartext.run("translate", &translate, &program, None);
        assert_eq!(answer.text, program.join("\n"), "{}", cycle.0);
        assert!(blocks(&answer, next).contains(&FIRST), "{}", cycle.0);
    }
}

fn add(axis: &str, operand: i64) -> Json {
    object(&[
        ("operation", Json::from("add")),
        ("operand", Json::Int(operand)),
        ("addresses", Json::Arr(vec![Json::from(axis)])),
    ])
}

/// p. 315, 316: Q203 is the surface and Q260 the clearance height, both absolute; the depth Q201
/// counts from the surface.
#[test]
fn the_levels_of_the_ocm_data_move_with_z() {
    let klartext = Klartext::new();
    let (program, _) = program(OCM_DATA, &["L Z+100 R0 FMAX", "M30", "END PGM T MM"]);
    let answer = klartext.run("address_arithmetic", &add("Z", 5), &program, None);
    for line in ["  Q203=+5 ~", "  Q260=+105 ~", "  Q201=-20 ~"] {
        assert!(
            answer.text.contains(line),
            "{line} is not in\n{}",
            answer.text
        );
    }
}

/// p. 547-567: 830 to 832 cut a thread, so a speed scaled for them is said on their block (5h-33).
/// Before, Scale Spindle Speeds passed them without a word.
#[test]
fn a_speed_scaled_for_a_turned_thread_is_said() {
    let klartext = Klartext::new();
    let half = object(&[("percent", Json::Int(50))]);
    for code in ["CYCL DEF 830", "CYCL DEF 831", "CYCL DEF 832"] {
        let (program, next) = program((code, "Q471=0 Q460=2 Q472=+2"), &CALLS);
        let answer = klartext.run("scale_speed", &half, &program, None);
        assert!(blocks(&answer, next).contains(&FIRST), "{code}");
    }
}

/// Cycle 30 of the iTNC 530 (670388-12 p. 261-262): X, Y and Z of its sub-blocks are the area to be
/// milled. The transformations leave the program, and since the cycle has an entry they name the
/// call too (5h-33).
#[test]
fn cycle_30_is_left_with_its_call() {
    let new = Klartext::new();
    let old = Klartext::new().without("CYCL DEF 30");
    let program: Vec<String> = [
        "BEGIN PGM T MM",
        "TOOL CALL 5 Z S3000 F500",
        "L Z+100 R0 FMAX M3",
        "L X+0 Y+0 R0 FMAX",
        "CYCL DEF 30.0 3-D DATA",
        "CYCL DEF 30.1 PGM DIGIT.: SHAPE.H",
        "CYCL DEF 30.2 X+0 Y+0 Z-15",
        "CYCL DEF 30.3 X+80 Y+60 Z+0",
        "CYCL DEF 30.4 ABST 3",
        "CYCL DEF 30.5 ZUSTLG -4 F120",
        "CYCL DEF 30.6 F400 M8",
        "CYCL CALL",
        "L Z+100 R0 FMAX",
        "M30",
        "END PGM T MM",
    ]
    .iter()
    .map(|line| line.to_string())
    .collect();
    let call = 12;
    for from in [None, Some(5), Some(call), Some(call + 1)] {
        for (command, params) in probes() {
            let was = old.run(command, &params, &program, from).spoken;
            let is = new.run(command, &params, &program, from).spoken;
            // The scale commands name the call of a cycle they do not know (5b-73). This one is known.
            let known = |line: usize| command.starts_with("scale_") && line == call;
            let quiet = |line: &&usize| !is.contains(line) && !known(**line);
            let quiet: Vec<&usize> = was.iter().filter(quiet).collect();
            assert!(quiet.is_empty(), "{command} from {from:?}: {quiet:?}");
        }
    }
    let translate = object(&[("dx", Json::Int(5))]);
    let answer = new.run("translate", &translate, &program, None);
    assert_eq!(answer.text, program.join("\n"));
    for line in 5..=call {
        assert!(answer.spoken.contains(&line), "{line}");
    }
}

/// p. 377, 412, 418: the centre of cycle 291 and the clearance height of the gear cycles are absolute
/// positions, but not ones the tool goes to as the program writes them (5h-31).
#[test]
fn address_arithmetic_leaves_the_gear_cycles_and_the_coupling() {
    let klartext = Klartext::new();
    let coupling = ("CYCL DEF 291", "Q560=1 Q336=0 Q216=50 Q217=50 Q561=1");
    let gears = CALLED
        .iter()
        .filter(|c| c.0 == "CYCL DEF 286" || c.0 == "CYCL DEF 287");
    for cycle in gears.chain([&coupling]) {
        let (program, next) = program(*cycle, &CALLS);
        for axis in ["X", "Y", "Z"] {
            let answer = klartext.run("address_arithmetic", &add(axis, 5), &program, None);
            let text: Vec<&str> = answer.text.split('\n').collect();
            assert_eq!(text[FIRST - 1..next - 1], program[FIRST - 1..next - 1]);
            assert!(blocks(&answer, next).contains(&FIRST), "{} {axis}", cycle.0);
        }
    }
}

/// p. 286: Q438 of cycle 24 names the tool that cleared before. It is no reason to leave the
/// cycle: with it, the levels of cycle 20 move as without it.
#[test]
fn the_coarse_tool_of_cycle_24_does_not_stop_address_arithmetic() {
    let klartext = Klartext::new();
    let words = "Q1=-10 Q2=1 Q3=+0.3 Q4=+0.2 Q5=+0 Q6=2 Q7=+50 Q8=0.1 Q9=+1";
    for coarse in ["", " Q438=-1", " QS438=\"MILL\""] {
        let side = format!("CYCL DEF 24 SIDE Q9=+1 Q10=5 Q11=100 Q12=200 Q14=+0{coarse}");
        let behind = [side.as_str(), "CYCL CALL", "M30", "END PGM T MM"];
        let (program, _) = program(("CYCL DEF 20", words), &behind);
        let answer = klartext.run("address_arithmetic", &add("Z", 5), &program, None);
        for line in ["  Q5=+5 ~", "  Q7=+55 ~"] {
            assert!(
                answer.text.contains(line),
                "{coarse}: {line} is not in\n{}",
                answer.text
            );
        }
    }
}

/// TNC 640 Klartext manual 892903-18, p. 450, 451: the F with a value is the highest feed of the
/// compensating moves, as the one of M128; the path goes on with the feed before it.
#[test]
fn the_feed_of_function_tcpm_is_not_scaled_with_the_path() {
    let half = object(&[("percent", Json::Int(50))]);
    let on = "FUNCTION TCPM F TCP AXIS POS PATHCTRL AXIS F2000";
    let program: Vec<String> = [
        "BEGIN PGM T MM",
        "TOOL CALL 5 Z S3000 F500",
        "L Z+100 R0 FMAX M3",
        "L X+0 Y+0 F800",
        on,
        "L X+50 Y+0 A+10 C+10",
        "FUNCTION RESET TCPM",
        "M30",
        "END PGM T MM",
    ]
    .map(str::to_string)
    .to_vec();
    let klartext = Klartext::new();
    let lines = |klartext: &Klartext| -> Vec<String> {
        let answer = klartext.run("scale_feed", &half, &program, None);
        answer.text.split('\n').map(str::to_string).collect()
    };
    let is = lines(&klartext);
    assert_eq!([is[3].as_str(), is[4].as_str()], ["L X+0 Y+0 F400", on]);
    // Without the entry the F was scaled as a feed of the path.
    let was = lines(&Klartext::new().without("FUNCTION TCPM"));
    assert!(was[4].ends_with("F1000"), "{}", was[4]);
}
