//! The path walker (`gedit_nc::walker`) at its interface: a call into a program of the scope,
//! a call it does not follow, a block that may not call, a rotary tilt, the holes of a
//! drilling cycle and the word that names a tool.

use gedit_nc::decimal::Decimal;
use gedit_nc::json::{Json, Obj};
use gedit_nc::lex::{self, CompiledProfile, LineState};
use gedit_nc::path::{self, Event, Positions};
use gedit_nc::walker::{hole_event, Call, PathWalker, Walked};

fn fixtures() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../tests/fixtures")
}

fn load(path: &std::path::Path) -> Json {
    let text =
        std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {}", path.display(), e));
    Json::parse(&text).unwrap_or_else(|e| panic!("{}: {}", path.display(), e))
}

/// The context of a document of `profile` with its defaults, as the app builds it.
fn context(profile: &str) -> Json {
    let effective = load(
        &fixtures()
            .join("resolved/effective")
            .join(profile)
            .join("defaults.json"),
    );
    let codes = load(&fixtures().join(format!(
        "resolved/codes/{}.json",
        effective.get("codes").as_str().expect("codes")
    )));
    let mut context = Obj::new();
    context.insert("profile", effective.get("profile").clone());
    context.insert("codes", Json::Arr(codes.get("codes").items().to_vec()));
    context.insert("machine", effective.get("machine").clone());
    Json::Obj(context)
}

fn compiled(context: &Json) -> CompiledProfile {
    lex::compile_profile(context.get("profile")).expect("a profile")
}

fn lines(texts: &[&str]) -> Vec<String> {
    texts.iter().map(|text| text.to_string()).collect()
}

fn at(positions: &Positions, axis: &str) -> Option<Decimal> {
    path::position(positions, axis).cloned()
}

fn num(text: &str) -> Option<Decimal> {
    Decimal::parse(text)
}

/// Walks `lines` from line 1 as Extents does, into the programs the walker follows: every
/// line walked, in the order walked, with what its call meant.
fn walk<'a>(walker: &mut PathWalker<'a>, lines: &[String]) -> Vec<(Walked<'a>, Call)> {
    fn one<'a>(
        walker: &mut PathWalker<'a>,
        text: &str,
        number: i64,
        state: Option<LineState>,
        following: bool,
        out: &mut Vec<(Walked<'a>, Call)>,
    ) -> LineState {
        let walked = walker.line(text, number, state, true);
        let call = if following {
            Call::None
        } else {
            walker.call(&walked.step, number, true)
        };
        let body = match &call {
            Call::Follow(body) => body.clone(),
            _ => Vec::new(),
        };
        let state = walked.state;
        out.push((walked, call));
        let mut inner: Option<LineState> = None;
        for (line, text) in body {
            inner = Some(one(walker, &text, line, inner, true, out));
        }
        state
    }
    walker.read_programs(lines, 1);
    let mut out = Vec::new();
    let mut state: Option<LineState> = None;
    for (index, text) in lines.iter().enumerate() {
        state = Some(one(walker, text, index as i64 + 1, state, false, &mut out));
    }
    out
}

// ---------------------------------------------------------------------------
// Subprogram calls
// ---------------------------------------------------------------------------

#[test]
fn a_call_into_a_program_of_the_scope_is_walked_from_where_the_caller_stands() {
    let context = context("fanuc-gcode");
    let cp = compiled(&context);
    let mut walker = PathWalker::new(&context, &cp, true);
    let program = lines(&[
        "O0001",
        "G90 G0 X0. Y0. Z10.",
        "M98 P1000",
        "G90 G1 Y5. F100.",
        "M30",
        "O1000",
        "G91 G1 X10.",
        "M99",
    ]);
    let walked = walk(&mut walker, &program);
    let order: Vec<i64> = walked.iter().map(|(w, _)| w.step.line).collect();
    // The body (line 7) runs right after the call, before the line after it.
    assert_eq!(order, vec![1, 2, 3, 7, 4, 5, 6, 7, 8]);
    assert_eq!(
        walked[2].1,
        Call::Follow(vec![(7, "G91 G1 X10.".to_string())])
    );
    // The body moves on from X0, and the caller goes on from where it ends.
    assert_eq!(at(&walked[3].0.step.before, "X"), num("0"));
    assert_eq!(at(&walked[3].0.step.after, "X"), num("10"));
    assert_eq!(at(&walked[4].0.step.before, "X"), num("10"));
}

#[test]
fn a_call_the_walker_does_not_follow_leaves_every_axis_not_known() {
    let context = context("fanuc-gcode");
    let cp = compiled(&context);
    // No program 2000 in the scope; a repeat count; a program the walk is not asked to follow.
    for (call, follow) in [
        ("M98 P2000", true),
        ("M98 P1000 L2", true),
        ("M98 P1000", false),
    ] {
        let mut walker = PathWalker::new(&context, &cp, true);
        let program = lines(&[
            "G90 G0 X1. Y2. Z3.",
            call,
            "G1 X5. F100.",
            "M30",
            "O1000",
            "M99",
        ]);
        walker.read_programs(&program, 1);
        let mut state = None;
        let mut steps = Vec::new();
        for (index, text) in program.iter().take(3).enumerate() {
            let number = index as i64 + 1;
            let walked = walker.line(text, number, state, true);
            let answer = walker.call(&walked.step, number, follow);
            if number == 2 {
                assert!(matches!(answer, Call::Lost(_)), "{}: {:?}", call, answer);
            } else {
                assert_eq!(answer, Call::None, "{}", text);
            }
            state = Some(walked.state);
            steps.push(walked.step);
        }
        for axis in ["X", "Y", "Z"] {
            assert_eq!(at(&steps[2].before, axis), None, "{} {}", call, axis);
        }
        assert_eq!(at(&steps[2].after, "X"), num("5"), "{}", call);
    }
}

#[test]
fn a_block_that_may_not_call_calls_nothing() {
    let context = context("fanuc-gcode");
    let cp = compiled(&context);
    let mut walker = PathWalker::new(&context, &cp, true);
    let program = lines(&["G90 G0 X1. Y2. Z3.", "G1 X5. F100. (M98 P1000)", "Y6."]);
    let walked = walk(&mut walker, &program);
    assert!(walked.iter().all(|(_, call)| *call == Call::None));
    assert_eq!(at(&walked[2].0.step.before, "X"), num("5"));
    assert_eq!(at(&walked[2].0.step.before, "Z"), num("3"));
}

// ---------------------------------------------------------------------------
// The rotary axes
// ---------------------------------------------------------------------------

fn names(set: &std::collections::BTreeSet<String>) -> Vec<&str> {
    set.iter().map(String::as_str).collect()
}

#[test]
fn a_rotary_tilt_turns_the_linear_axes_until_tool_centre_point_control() {
    let context = context("fanuc-gcode");
    let cp = compiled(&context);
    let mut walker = PathWalker::new(&context, &cp, true);
    let mut state = None;
    let mut turns = Vec::new();
    let program = [
        "G90 G0 X0. Y0. Z50.",
        "G0 B30.",
        "G1 X10. F100.",
        "G43.5 H1 X0. Y0. Z50. I0. J0. K1.",
    ];
    for (index, text) in program.iter().enumerate() {
        let number = index as i64 + 1;
        let walked = walker.line(text, number, state, true);
        let turn = walker.turn(&walked.step, number);
        turns.push((
            turn.written,
            turn.resolved,
            walker.blocking("X", &turn),
            walker.blocking("Y", &turn),
        ));
        state = Some(walked.state);
    }
    // Before any rotary word: nothing turned, the rotary axes that turn X still unwritten.
    let (written, resolved, (turned, unwritten), _) = &turns[0];
    assert!(!*written && !*resolved);
    assert!(turned.is_empty());
    assert!(unwritten.contains("B"), "{:?}", unwritten);
    // B30 turns X, not Y, and is no longer unwritten.
    let (written, resolved, (turned_x, unwritten_x), (turned_y, _)) = &turns[1];
    assert!(*written && !*resolved);
    assert_eq!(names(turned_x), vec!["B"]);
    assert!(!unwritten_x.contains("B"));
    assert!(!turned_y.contains("B"));
    // A move without a rotary word: still turned.
    let (written, _, (turned_x, _), _) = &turns[2];
    assert!(!*written);
    assert_eq!(names(turned_x), vec!["B"]);
    // Tool centre point control resolves it.
    let (_, resolved, _, _) = &turns[3];
    assert!(*resolved);
    assert!(walker.rotary.known_later(["B"]).contains(&"B".to_string()));
}

// ---------------------------------------------------------------------------
// Drilling cycles
// ---------------------------------------------------------------------------

#[test]
fn a_drilling_cycle_is_walked_as_its_holes() {
    let context = context("fanuc-gcode");
    let cp = compiled(&context);
    let mut walker = PathWalker::new(&context, &cp, true);
    assert!(walker.holes_on());
    let program = [
        "G90 G17 G0 X0. Y0. Z10.",
        "G99 G81 X10. Y20. Z-5. R2. F100.",
        "X30.",
        "G80",
    ];
    let mut state = None;
    let mut walked = Vec::new();
    for (index, text) in program.iter().enumerate() {
        let w = walker.line(text, index as i64 + 1, state, true);
        state = Some(w.state);
        walked.push(w);
    }
    assert!(walked[0].holes.is_empty());
    for (w, x) in [(&walked[1], "10"), (&walked[2], "30")] {
        assert_eq!(w.holes.len(), 1, "line {}", w.step.line);
        assert!(w.refusals.is_empty());
        let hole = &w.holes[0];
        assert_eq!(hole.position.get("X"), num(x).as_ref());
        assert_eq!(hole.position.get("Y"), num("20").as_ref());
        assert!(!hole.moves.is_empty());
        // What the tracker says about X, Y and Z of the block, the holes say instead.
        let reached: Vec<&Event> = w
            .step
            .events
            .iter()
            .filter(|e| matches!(e, Event::Reach(_)))
            .collect();
        assert!(!reached.is_empty());
        assert!(reached.iter().all(|e| hole_event(e)));
    }
    assert!(walked[3].holes.is_empty());
}

#[test]
fn a_lathe_walks_no_holes() {
    let context = context("fanuc-lathe");
    let cp = compiled(&context);
    let walker = PathWalker::new(&context, &cp, true);
    assert!(!walker.holes_on());
}

// ---------------------------------------------------------------------------
// The tool
// ---------------------------------------------------------------------------

#[test]
fn the_word_that_names_the_tool() {
    for (profile, text, word) in [
        ("fanuc-gcode", "N10 T1 M6", "T1"),
        ("fanuc-lathe", "T0101", "T0101"),
    ] {
        let context = context(profile);
        let cp = compiled(&context);
        let mut walker = PathWalker::new(&context, &cp, true);
        let walked = walker.line(text, 1, None, true);
        let (tool, found) = walker.tool_named(&walked.step, 1).expect("a tool line");
        assert_eq!(tool.line, 1);
        assert_eq!(found, word, "{}", profile);
        // Another line names no tool.
        let next = walker.line("G0 X1.", 2, Some(walked.state), true);
        assert!(walker.tool_named(&next.step, 2).is_none());
    }
}

// A tool number gEdit cannot read is a change to an unknown tool: a variable, and a number
// the profile's own tool pattern does not match. Neither leaves the tool before in place.
#[test]
fn a_tool_number_that_cannot_be_read_names_no_tool() {
    let shipped = context("fanuc-gcode");
    let mut profile = shipped.get("profile").as_obj().expect("a profile").clone();
    let mut call = profile
        .get("toolCall")
        .and_then(Json::as_obj)
        .expect("toolCall")
        .clone();
    call.insert(
        "tool",
        Json::Str(r"(?<![A-Z])T(?<tool>\d{1,4})(?!\d)".into()),
    );
    profile.insert("toolCall", Json::Obj(call));
    let mut narrow = shipped.as_obj().expect("a context").clone();
    narrow.insert("profile", Json::Obj(profile));
    let context = Json::Obj(narrow);

    let cp = compiled(&context);
    let mut walker = PathWalker::new(&context, &cp, true);
    let mut state = None;
    let mut change = |line: &str, number: i64| {
        let walked = walker.line(line, number, state.take(), true);
        let tool = walker.tool_named(&walked.step, number);
        state = Some(walked.state);
        tool.map(|(tool, _)| (tool.station, tool.written))
    };
    assert_eq!(change("T1 M6", 1), Some(("1".into(), "T1".into())));
    change("T12345", 2);
    assert_eq!(change("M6", 3), Some((String::new(), "T12345".into())));
    change("T#5", 4);
    assert_eq!(change("M6", 5), Some((String::new(), "T#5".into())));
}
