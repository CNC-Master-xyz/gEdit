//! Address Arithmetic, what stays with the words a run changes and what is said: the lead of a
//! thread (5a-18), the surface of a Klartext `PATTERN DEF` (5a-68), its distances (5a-69), a
//! keyword gEdit does not know (5a-06), a cycle that `/` can skip (5a-21). Every program is
//! synthetic.

use std::path::PathBuf;

use gedit_nc::commands;
use gedit_nc::json::{Json, Obj};

const KLARTEXT: &str = "heidenhain-klartext/defaults";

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

fn texts(lines: &[&str]) -> Json {
    Json::Arr(lines.iter().map(|line| Json::from(*line)).collect())
}

struct Answer {
    /// `line: text` of every changed line.
    changed: Vec<String>,
    /// `line reason` of every finding.
    found: Vec<String>,
    messages: String,
}

/// Runs the operation `how` (`+5`, `*2`) on the words `addresses` of the program, or of the lines
/// `selected`.
fn run(
    entry: &str,
    how: &str,
    addresses: &[&str],
    program: &[&str],
    selected: Option<(usize, usize)>,
) -> Answer {
    let effective = load(&format!("effective/{entry}.json"));
    let codes = effective.get("codes").as_str().expect("codes");
    let codes = load(&format!("codes/{codes}.json"));
    let (from, to) = selected.unwrap_or((1, program.len()));
    let mut input = vec![
        ("startLine", Json::Int(from as i64)),
        ("endLine", Json::Int(to as i64)),
    ];
    if selected.is_some() {
        input.push(("scope", Json::from("selection")));
        input.push(("precedingLines", texts(&program[..from - 1])));
        input.push(("followingLines", texts(&program[to..])));
    } else {
        input.push(("scope", Json::from("document")));
    }
    let (operation, operand) = how.split_at(1);
    let operation = if operation == "+" { "add" } else { "multiply" };
    let context = object(&[
        ("contract", Json::Int(2)),
        ("input", object(&input)),
        (
            "params",
            object(&[
                ("operation", Json::from(operation)),
                ("operand", Json::from(operand)),
                ("addresses", texts(addresses)),
            ]),
        ),
        ("profile", effective.get("profile").clone()),
        ("codes", codes.get("codes").clone()),
        ("machine", effective.get("machine").clone()),
    ]);
    let lines: Vec<String> = program[from - 1..to]
        .iter()
        .map(|line| line.to_string())
        .collect();
    let outcome = commands::run("address_arithmetic", &context, &lines).expect("a command");
    assert_eq!((outcome.code, outcome.stderr.as_str()), (0, ""), "{entry}");
    let answer = Json::parse(&outcome.stdout).expect("an answer");
    let text = answer.get("text").as_str().expect("a text");
    let pairs = lines.iter().zip(text.split('\n')).enumerate();
    let changed = pairs.filter(|(_, (old, new))| old != new);
    let changed = changed.map(|(at, (_, new))| format!("{}: {new}", from + at));
    let findings = answer.get("findings").items();
    let word = |row: &Json, key: &str| row.get(key).as_str().unwrap_or("").to_string();
    let line = |row: &Json| row.get("line").as_int().unwrap_or(0);
    Answer {
        changed: changed.collect(),
        found: findings
            .iter()
            .map(|row| format!("{} {}", line(row), word(row, "reason")))
            .collect(),
        messages: findings
            .iter()
            .map(|row| word(row, "message") + "\n")
            .collect(),
    }
}

// The lead of a thread ------------------------------------------------------------------------

/// The `F` a thread or a tap writes is its lead or follows from it, on every dialect; the feed of
/// the cut behind it is changed.
#[test]
fn the_lead_under_f_stays_and_a_feed_is_changed() {
    let system_b = "fanuc-lathe/variant-gcodeSystem-B";
    let threads: [(&str, &str); 16] = [
        ("fanuc-lathe/defaults", "G99 G32 Z-10. F1.5"),
        ("fanuc-lathe/defaults", "G99 G34 Z-10. F1.5 K0.1"),
        ("fanuc-lathe/defaults", "G99 G92 X20. Z-10. F1.5"),
        ("fanuc-lathe/defaults", "G76 X18. Z-20. P900 Q200 F1.5"),
        ("fanuc-lathe/defaults", "G98 G84 Z-10. F150."),
        (system_b, "G95 G33 Z-10. F1.5"),
        (system_b, "G95 G78 X20. Z-10. F1.5"),
        ("fanuc-gcode/defaults", "G17 G95 G33 Z-10. F1.5"),
        ("fanuc-gcode/defaults", "G17 G84 X1. Y1. Z-10. R2. F150."),
        ("fanuc-gcode/defaults", "G17 G74 X1. Y1. Z-10. R2. F150."),
        ("haas/defaults", "G17 G84 X1. Y1. Z-10. R2. F150."),
        ("brother/defaults", "G17 G33 Z-10. F1.5"),
        ("mazak/defaults", "G17 G34 Z-10. F1.5 K0.1"),
        ("mazak-t/defaults", "G99 G32 Z-10. F1.5"),
        ("okuma-osp/defaults", "G95 G34 X20 Z-10 F1.5 E0.1"),
        ("okuma-osp-mill/defaults", "G17 G84 X1. Y1. Z-10. R2. F150."),
    ];
    for (entry, thread) in threads {
        let program = [thread, "G80", "G0 X50.", "G1 X40. F3."];
        // `G80` is no code of the lathes that end a thread with the next move.
        let answer = run(entry, "*0.5", &["F"], &program, None);
        assert_eq!(answer.changed, ["4: G1 X40. F1.5"], "{entry} {thread}");
        let said = ["1 thread-lead", "1 data"];
        let first = answer.found.first().map(String::as_str);
        assert!(
            first.is_some_and(|first| said.contains(&first)),
            "{entry} {thread}: {:?}",
            answer.found
        );
    }
    // Under `G63` the feed of the move is the tap's.
    for entry in ["fanuc-gcode/defaults", "mazak/defaults"] {
        let program = ["G63", "G1 Z-10. F1000.", "G64", "G1 X5. F300."];
        let answer = run(entry, "*0.5", &["F"], &program, None);
        assert_eq!(answer.changed, ["4: G1 X5. F150."], "{entry}");
        assert_eq!(answer.found, ["2 tap-feed"], "{entry}");
    }
}

/// A lead in another word than `F`, and the change of it, stay too: `Z` times 2 takes the arc centre
/// `K` along, and made another thread of `G34 Z-10. F1.5 K0.1`.
#[test]
fn the_lead_and_its_change_stay_under_another_word() {
    let kept: [(&str, &str, &str, &str); 9] = [
        ("fanuc-lathe/defaults", "K", "G34 Z-10. F1.5 K0.1", "change"),
        ("fanuc-gcode/defaults", "K", "G34 Z-10. F1.5 K0.1", "change"),
        ("haas/defaults", "K", "G34 Z-10. F1.5 K0.1", "change"),
        ("mazak/defaults", "K", "G34 Z-10. F1.5 K0.1", "change"),
        ("okuma-osp/defaults", "E", "G34 Z-10 F1.5 E0.1", "change"),
        ("sinumerik/defaults", "K", "G33 Z-10 K1.5", "lead"),
        ("sinumerik/defaults", "K", "G34 Z-10 K1.5 F0.1", "lead"),
        ("sinumerik-mill/defaults", "K", "G331 Z-10 K1.5", "lead"),
        ("sinumerik-mill/defaults", "I", "G331 X10 I1.5", "lead"),
    ];
    for (entry, word, thread, what) in kept {
        let answer = run(entry, "*2", &[word], &[thread], None);
        assert!(answer.changed.is_empty(), "{entry}: {:?}", answer.changed);
        assert_eq!(answer.found, ["1 thread-lead"], "{entry} {thread}");
        let change = answer.messages.contains("the change of the lead");
        assert_eq!(change, what == "change", "{entry}: {}", answer.messages);
    }
    for entry in ["fanuc-lathe/defaults", "fanuc-gcode/defaults"] {
        let program = ["G17 G34 Z-10. F1.5 K0.1"];
        let answer = run(entry, "*2", &["Z"], &program, None);
        assert_eq!(answer.changed, ["1: G17 G34 Z-20. F1.5 K0.1"], "{entry}");
        assert_eq!(answer.found, ["1 thread-lead"], "{entry}");
    }
    // The next block of the thread, and an arc centre as before.
    let program = ["G33 Z-10 K1.5", "Z-20 K1.5", "G18 G2 X5 Z5 I0 K1.5"];
    let answer = run("sinumerik/defaults", "*2", &["K"], &program, None);
    assert_eq!(answer.found[..2], ["1 thread-lead", "2 thread-lead"]);
    let program = ["G17 G90 G2 X5. Y5. I1.5 J0. F100."];
    let answer = run("fanuc-gcode/defaults", "*2", &["X", "Y"], &program, None);
    assert_eq!(answer.changed, ["1: G17 G90 G2 X10. Y10. I3.0 J0. F100."]);
}

// Klartext point patterns ---------------------------------------------------------------------

/// A drilling cycle, `middle` and a call on the pattern: line 6 is the surface, line 9 the first of
/// `middle`.
fn pattern<'l>(middle: &[&'l str]) -> Vec<&'l str> {
    let mut program = vec![
        "0 BEGIN PGM T MM",
        "1 TOOL CALL 5 Z S2000 F200",
        "2 CYCL DEF 200 DRILLING ~",
        "    Q200=+2 Q201=-15 ~",
        "    Q206=+150 Q202=+5 Q210=+0 ~",
        "    Q203=+0 ~",
        "    Q204=+50 ~",
        "    Q211=+0",
    ];
    program.extend(middle);
    program.extend(["8 CYCL CALL PAT FMAX M3", "9 END PGM T MM"]);
    program
}

/// The control adds the surface of the pattern to the one of the cycle, so only one of them may
/// move (TNC 640 cycles, 892905-18, p. 75).
#[test]
fn a_selection_moves_the_surface_of_a_pattern_once() {
    let points = "3 PATTERN DEF POS1 (X+25 Y+33 Z+0 ) POS2 (X+15 Y+3 Z+2 )";
    let moved = "9: 3 PATTERN DEF POS1 (X+25 Y+33 Z+5 ) POS2 (X+15 Y+3 Z+7 )";
    let program = pattern(&[points]);
    // As the whole program answers: the pattern moves, the cycle stays and is named.
    for selected in [None, Some((3, 9)), Some((3, 10))] {
        let answer = run(KLARTEXT, "+5", &["Z"], &program, selected);
        assert_eq!(answer.changed, [moved], "{selected:?}");
        assert_eq!(answer.found[0], "3 cycle-position", "{selected:?}");
    }
    let answer = run(KLARTEXT, "+5", &["Z"], &program, Some((3, 9)));
    assert!(
        answer
            .messages
            .contains("the pattern in line 9 writes a surface Z of its own"),
        "{}",
        answer.messages
    );
    // One of the two alone moves the holes once.
    let answer = run(KLARTEXT, "+5", &["Z"], &program, Some((3, 8)));
    assert_eq!(answer.changed, ["6:     Q203=+5 ~"]);
    assert!(answer.found.is_empty(), "{:?}", answer.found);
    let answer = run(KLARTEXT, "+5", &["Z"], &program, Some((9, 9)));
    assert_eq!(answer.changed, [moved]);
    assert!(answer.found.is_empty(), "{:?}", answer.found);
    // A pattern without a surface adds nothing.
    let program = pattern(&["3 PATTERN DEF POS1 (X+25 Y+33 )"]);
    let answer = run(KLARTEXT, "+5", &["Z"], &program, Some((3, 9)));
    assert_eq!(answer.changed, ["6:     Q203=+5 ~"]);
    assert!(answer.found.is_empty(), "{:?}", answer.found);
}

/// The pattern in front of the cycle, a call in a subprogram, and a cycle that ends before the call.
#[test]
fn the_cycle_a_pattern_adds_to_is_the_one_in_force_at_the_call() {
    const POINTS: &str = "PATTERN DEF POS1 (X+25 Y+33 Z+0 )";
    const MOVED: &str = "PATTERN DEF POS1 (X+25 Y+33 Z+5 )";
    let cycle = ["CYCL DEF 200 ~", "Q201=-15 ~", "Q203=+0"];
    let other = ["CYCL DEF 201 ~", "Q201=-15 ~", "Q203=+0"];
    let program = |parts: &[&[&'static str]]| {
        let head = ["BEGIN PGM T MM", "TOOL CALL 5 Z S2000 F200"];
        [&head[..], &parts.concat()].concat()
    };
    let before = program(&[&[POINTS], &cycle, &["CYCL CALL PAT FMAX"]]);
    let answer = run(KLARTEXT, "+5", &["Z"], &before, Some((3, 6)));
    assert_eq!(answer.changed, [format!("3: {MOVED}")]);
    assert_eq!(answer.found, ["4 cycle-position"]);

    // `CALL LBL 1` runs the first cycle at the pattern, and the second one stands behind it.
    let sub = ["M30", "LBL 1", "CYCL CALL PAT FMAX", "LBL 0"];
    let called = program(&[&cycle, &[POINTS, "CALL LBL 1"], &other, &sub]);
    let answer = run(KLARTEXT, "+5", &["Z"], &called, Some((3, 10)));
    assert_eq!(answer.changed, [format!("6: {MOVED}")]);
    assert_eq!(
        answer.found,
        ["3 cycle-position", "7 call-note", "8 cycle-position"]
    );

    // The first cycle is never called at the pattern: it moves.
    let single = program(&[&cycle, &["L X+1 Y+1 R0 FMAX M99", POINTS], &other]);
    let answer = run(KLARTEXT, "+5", &["Z"], &single, Some((3, 10)));
    assert_eq!(
        answer.changed,
        ["5: Q203=+5".to_string(), format!("7: {MOVED}")]
    );
    assert_eq!(answer.found, ["8 cycle-position"]);
}

/// The spelling of the control, with the word right at the bracket, on one line and over several.
#[test]
fn the_surface_at_the_bracket_is_moved_once_too() {
    let one = pattern(&["3 PATTERN DEF POS1 (X+25 Y+33 Z+0) POS2 (X+15 Y+3 Z+2)"]);
    let answer = run(KLARTEXT, "+5", &["Z"], &one, Some((3, 9)));
    let moved = "9: 3 PATTERN DEF POS1 (X+25 Y+33 Z+5) POS2 (X+15 Y+3 Z+7)";
    assert_eq!(answer.changed, [moved]);
    assert_eq!(answer.found, ["3 cycle-position"]);
    let lines = [
        "3 PATTERN DEF ~",
        "POS1(X+25 Y+33 Z+0) ~",
        "POS2(X+15 ~",
        "Y+3 Z+2)",
    ];
    let several = pattern(&lines);
    let answer = run(KLARTEXT, "+5", &["Z"], &several, Some((3, 12)));
    let moved = ["10: POS1(X+25 Y+33 Z+5) ~", "12: Y+3 Z+7)"];
    assert_eq!(answer.changed, moved);
    assert_eq!(answer.found, ["3 cycle-position"]);
    // The cycle alone, and the pattern alone.
    let answer = run(KLARTEXT, "+5", &["Z"], &several, Some((3, 8)));
    assert_eq!(answer.changed, ["6:     Q203=+5 ~"]);
    let answer = run(KLARTEXT, "+5", &["Z"], &several, Some((9, 12)));
    assert_eq!(answer.changed, moved);
    assert!(answer.found.is_empty(), "{:?}", answer.found);
}

/// The contour data of cycle 271 for a cycle 272 below the selection.
#[test]
fn the_surface_of_contour_data_follows_the_pattern_too() {
    let points = "PATTERN DEF POS1 (X+25 Y+33 Z+0 )";
    let program = [
        "BEGIN PGM T MM",
        "TOOL CALL 5 Z S2000 F200",
        "CYCL DEF 271 ~",
        "Q203=+0 ~",
        "Q201=-20 ~",
        "Q260=+100",
        points,
        "CYCL DEF 272 ~",
        "Q202=5",
        "CYCL CALL PAT FMAX",
    ];
    let answer = run(KLARTEXT, "+5", &["Z"], &program, Some((3, 7)));
    assert_eq!(answer.changed, ["7: PATTERN DEF POS1 (X+25 Y+33 Z+5 )"]);
    assert_eq!(answer.found, ["3 cycle-position"]);
    // Without the pattern both levels move, as before.
    let answer = run(KLARTEXT, "+5", &["Z"], &program, Some((3, 6)));
    assert_eq!(answer.changed, ["4: Q203=+5 ~", "6: Q260=+105"]);
}

/// `X` times 2 takes the start of a row along and not its distances: the pattern stays in one piece,
/// as a corner with `RND R8` does.
#[test]
fn the_distances_of_a_pattern_are_named() {
    let patterns = [
        ("ROW1 (X+20 Y+20 D+15 NUM5 ROT+0 Z+0 )", "D+15"),
        (
            "PAT1 (X+20 Y+20 DX+15 DY+10 NUMX5 NUMY4 ROT+0 ROTX+0 ROTY+0 Z+0 )",
            "DX+15",
        ),
        (
            "FRAME1 (X+20 Y+20 DX+0 DY+10 NUMX5 NUMY4 ROT+0 ROTX+0 ROTY+0 Z+0 )",
            "DY+10",
        ),
        ("CIRC1 (X+25 Y+33 D80 START+45 NUM8 Z+0 )", "D80"),
        ("CIRC1(X+25 Y+33 START+45 NUM8 Z+0 D80)", "D80"),
        (
            "PITCHCIRC1 (X+25 Y+33 D80 START+45 STEP30 NUM8 Z+0 )",
            "D80",
        ),
        ("ROW1 (X+20 Y+20 D+Q1 NUM5 ROT+0 Z+0 )", "D+Q1"),
    ];
    for (points, size) in patterns {
        let points = format!("3 PATTERN DEF {points}");
        let program = pattern(&[&points]);
        for axes in [&["X"][..], &["Y"], &["X", "Y"]] {
            let answer = run(KLARTEXT, "*2", axes, &program, Some((9, 9)));
            assert!(answer.changed.is_empty(), "{points}: {:?}", answer.changed);
            assert_eq!(answer.found, ["9 not-scaled"], "{points} {axes:?}");
            assert!(answer.messages.contains(size), "{}", answer.messages);
        }
        // A shift moves the pattern as it is.
        let answer = run(KLARTEXT, "+5", &["X"], &program, Some((9, 9)));
        assert_eq!(answer.changed.len(), 1, "{points}");
        assert!(answer.found.is_empty(), "{points}: {:?}", answer.found);
    }
    // Single points have no distance.
    let program = pattern(&["3 PATTERN DEF POS1 (X+25 Y+33 Z+0 ) POS2 (X+15 Y+3 Z+0 )"]);
    let answer = run(KLARTEXT, "*2", &["X"], &program, Some((9, 9)));
    let doubled = "9: 3 PATTERN DEF POS1 (X+50 Y+33 Z+0 ) POS2 (X+30 Y+3 Z+0 )";
    assert_eq!(answer.changed, [doubled]);
    assert!(answer.found.is_empty(), "{:?}", answer.found);
}

/// Two holes, and the first ends right at the bracket: both move.
#[test]
fn the_holes_of_a_pattern_move_together() {
    let program = pattern(&["3 PATTERN DEF POS1 (X+25 Y+33.5) POS2 (X+15 Y+3 Z+0)"]);
    let rows = [
        ("+5", "Y", "POS1 (X+25 Y+38.5) POS2 (X+15 Y+8 Z+0)"),
        ("*2", "Y", "POS1 (X+25 Y+67.0) POS2 (X+15 Y+6 Z+0)"),
        ("+5", "X", "POS1 (X+30 Y+33.5) POS2 (X+20 Y+3 Z+0)"),
    ];
    for (how, axis, points) in rows {
        let answer = run(KLARTEXT, how, &[axis], &program, Some((9, 9)));
        assert_eq!(answer.changed, [format!("9: 3 PATTERN DEF {points}")]);
        assert!(answer.found.is_empty(), "{how} {axis}: {:?}", answer.found);
    }
}

/// A word that gEdit cannot read (5d-76) would leave its hole in place and move the other one: all
/// of them stay, and it is said.
#[test]
fn a_word_nobody_can_read_leaves_the_whole_pattern() {
    for point in ["X+25 Y +33.5", "X+25 Y+(Q1+3)"] {
        let points = format!("3 PATTERN DEF POS1 ({point}) POS2 (X+15 Y+3 Z+0)");
        let program = pattern(&[&points]);
        for how in ["+5", "*2"] {
            let answer = run(KLARTEXT, how, &["Y"], &program, Some((9, 9)));
            assert!(answer.changed.is_empty(), "{point}: {:?}", answer.changed);
            assert_eq!(answer.found, ["9 unreadable"], "{point} {how}");
        }
        let answer = run(KLARTEXT, "+5", &["X"], &program, Some((9, 9)));
        assert_eq!(answer.changed.len(), 1, "{point}");
        assert!(answer.found.is_empty(), "{point}: {:?}", answer.found);
    }
}

// A keyword gEdit does not know ----------------------------------------------------------------

/// A run over the whole program says what a run over a selection says.
#[test]
fn a_keyword_nobody_described_is_named_in_the_whole_program() {
    let program = [
        "0 BEGIN PGM T MM",
        "1 TOOL CALL 5 Z S2000 F200",
        "2 FUNCTION PARAXMODE X Y W",
        "3 L X+10 Y+10 R0 FMAX",
        "4 FUNCTION PARAXMODE X Y Z",
        "5 L X+20",
        "6 STOP",
        "7 END PGM T MM",
    ];
    for selected in [None, Some((2, 8))] {
        let answer = run(KLARTEXT, "+5", &["X"], &program, selected);
        assert_eq!(answer.changed.len(), 2, "{selected:?}");
        assert_eq!(answer.found, ["3 unknown-code-note"], "{selected:?}");
        assert!(
            answer
                .messages
                .starts_with("FUNCTION: a code the database does not know, in 2 blocks"),
            "{}",
            answer.messages
        );
    }
    // Nothing is changed behind it, or nothing at all.
    let answer = run(KLARTEXT, "+5", &["X"], &program, Some((2, 3)));
    assert!(answer.found.is_empty(), "{:?}", answer.found);
    let answer = run(KLARTEXT, "+5", &["Z"], &program, None);
    assert!(answer.found.is_empty(), "{:?}", answer.found);
    // A letter with a number is counted once.
    let program = ["G17 G90", "G777", "G0 X1.", "G777", "G0 X2."];
    let answer = run("fanuc-gcode/defaults", "+5", &["X"], &program, None);
    assert_eq!(answer.found, ["2 unknown-code-note"]);
    assert!(answer.messages.contains("in 2 blocks"));
}

// A cycle on some ways only --------------------------------------------------------------------

/// `/` can skip the `MCALL`: the position behind it is the same with and without the cycle.
#[test]
fn a_position_behind_a_skipped_mcall_is_changed() {
    let program = [
        "N10 G17 G90 G0 X0 Y0 Z10",
        "/N40 MCALL CYCLE81(10,0,2,-5)",
        "N50 X10 Y10",
        "N60 MCALL",
        "N70 X0 Y0",
    ];
    let moved = [
        "1: N10 G17 G90 G0 X5 Y0 Z10",
        "3: N50 X15 Y10",
        "5: N70 X5 Y0",
    ];
    for entry in ["sinumerik-mill/defaults", "sinumerik/defaults"] {
        let answer = run(entry, "+5", &["X"], &program, None);
        if entry == "sinumerik-mill/defaults" {
            assert_eq!(answer.changed, moved);
        }
        let other = answer.found.iter().any(|row| row.ends_with("other-way"));
        assert!(!other, "{entry}: {:?}", answer.found);
    }
    // The depth of the hole and the height of the move are not the same thing.
    let program = [
        "N10 G17 G90 G0 X0 Y0 Z10",
        "/N40 MCALL CYCLE81(10,0,2,-5)",
        "N50 X10 Y10 Z20",
        "N60 MCALL",
    ];
    let answer = run("sinumerik-mill/defaults", "+5", &["Z"], &program, None);
    assert_eq!(answer.found, ["2 other-way", "3 other-way"]);
}
