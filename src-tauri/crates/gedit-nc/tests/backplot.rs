//! The backplot (`gedit_nc::backplot`): small programs with the segments they must draw, the
//! lines they must list as not drawn, and the fixtures of `tests/fixtures/nc`.
//!
//! The context is built as `tests/scripts.rs` builds it: the effective profile, its code
//! database and its machine from `tests/fixtures/resolved/effective/<profile>/defaults.json`.

use std::path::{Path, PathBuf};

use gedit_nc::backplot;
use gedit_nc::json::{Json, Obj};

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../tests/fixtures")
}

fn load(path: &Path) -> Json {
    let text =
        std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {}", path.display(), e));
    Json::parse(&text).unwrap_or_else(|e| panic!("{}: {}", path.display(), e))
}

fn read_text(path: &Path) -> String {
    let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("{}: {}", path.display(), e));
    String::from_utf8_lossy(&bytes)
        .replace("\r\n", "\n")
        .replace('\r', "\n")
}

fn lines_of(text: &str) -> Vec<String> {
    text.split('\n').map(str::to_string).collect()
}

/// The context of a document of the profile `profile_id`, from a resolved view.
fn context_from(effective: &Json, count: usize) -> Json {
    let resolved = fixtures().join("resolved");
    let codes_name = effective.get("codes").as_str().expect("codes");
    let codes = load(&resolved.join(format!("codes/{}.json", codes_name)));
    let mut scope = Obj::new();
    scope.insert("scope", Json::from("document"));
    scope.insert("startLine", Json::Int(1));
    scope.insert("endLine", Json::Int(count as i64));
    let mut context = Obj::new();
    context.insert("contract", Json::Int(2));
    context.insert("input", Json::Obj(scope));
    context.insert("profile", effective.get("profile").clone());
    context.insert("codes", Json::Arr(codes.get("codes").items().to_vec()));
    context.insert("machine", effective.get("machine").clone());
    if !effective.get("channels").is_null() {
        context.insert("channels", effective.get("channels").clone());
    }
    Json::Obj(context)
}

/// `profile_id` with its defaults, or `profile_id/view` for another resolved view of it
/// (`fanuc-gcode/preset-calculator`: a number without a decimal point is read as written).
fn context(profile_id: &str, count: usize) -> Json {
    let (profile, view) = profile_id
        .split_once('/')
        .unwrap_or((profile_id, "defaults"));
    let effective = load(
        &fixtures()
            .join("resolved/effective")
            .join(profile)
            .join(format!("{}.json", view)),
    );
    context_from(&effective, count)
}

fn run(profile_id: &str, text: &str) -> Json {
    let lines = lines_of(text);
    let ctx = context(profile_id, lines.len());
    let out = backplot::compute(&ctx, &lines).expect("a backplot");
    Json::parse(&out).unwrap_or_else(|e| panic!("not JSON ({}): {}", e, out))
}

// ---------------------------------------------------------------------------
// Reading the result
// ---------------------------------------------------------------------------

/// A number of the result (`null` is `None`).
fn num(value: &Json) -> Option<f64> {
    match value {
        Json::Int(v) => Some(*v as f64),
        Json::Float(v) => Some(*v),
        Json::Null => None,
        other => panic!("not a number: {}", other.dump()),
    }
}

fn ints(value: &Json) -> Vec<i64> {
    value
        .items()
        .iter()
        .map(|v| v.as_int().expect("an integer"))
        .collect()
}

fn nums(value: &Json) -> Vec<Option<f64>> {
    value.items().iter().map(num).collect()
}

/// One segment, flat.
#[derive(Debug, PartialEq)]
struct Seg {
    line: i64,
    from_line: i64,
    kind: i64,
    flags: i64,
    from: [Option<f64>; 3],
    to: [Option<f64>; 3],
}

fn segs(out: &Json) -> Vec<Seg> {
    let seg = out.get("seg");
    let (line, from_line, kind, flags) = (
        ints(seg.get("line")),
        ints(seg.get("fromLine")),
        ints(seg.get("kind")),
        ints(seg.get("flags")),
    );
    let (from, to) = (nums(seg.get("from")), nums(seg.get("to")));
    for key in ["tool", "channel"] {
        assert_eq!(seg.get(key).items().len(), line.len(), "{}", key);
    }
    assert_eq!(from.len(), line.len() * 3);
    assert_eq!(to.len(), line.len() * 3);
    (0..line.len())
        .map(|i| Seg {
            line: line[i],
            from_line: from_line[i],
            kind: kind[i],
            flags: flags[i],
            from: [from[i * 3], from[i * 3 + 1], from[i * 3 + 2]],
            to: [to[i * 3], to[i * 3 + 1], to[i * 3 + 2]],
        })
        .collect()
}

fn s(
    line: i64,
    from_line: i64,
    kind: i64,
    flags: i64,
    from: [Option<f64>; 3],
    to: [Option<f64>; 3],
) -> Seg {
    Seg {
        line,
        from_line,
        kind,
        flags,
        from,
        to,
    }
}

fn p(x: f64, y: f64, z: f64) -> [Option<f64>; 3] {
    [Some(x), Some(y), Some(z)]
}

/// `(line, reason)` of every `notDrawn` entry.
fn not_drawn(out: &Json) -> Vec<(i64, String)> {
    out.get("notDrawn")
        .items()
        .iter()
        .map(|e| {
            (
                e.get("line").as_int().expect("a line"),
                e.get("reason").as_str().expect("a reason").to_string(),
            )
        })
        .collect()
}

fn has(out: &Json, line: i64, reason: &str) -> bool {
    not_drawn(out)
        .iter()
        .any(|(l, r)| *l == line && r == reason)
}

/// `(line, at, vec, source)` of every programmed point.
#[allow(clippy::type_complexity)]
fn points(out: &Json) -> Vec<(i64, [Option<f64>; 3], [Option<f64>; 3], i64)> {
    let pt = out.get("pt");
    let (line, at, vec, source) = (
        ints(pt.get("line")),
        nums(pt.get("at")),
        nums(pt.get("vec")),
        ints(pt.get("vecSource")),
    );
    (0..line.len())
        .map(|i| {
            (
                line[i],
                [at[i * 3], at[i * 3 + 1], at[i * 3 + 2]],
                [vec[i * 3], vec[i * 3 + 1], vec[i * 3 + 2]],
                source[i],
            )
        })
        .collect()
}

const MILL: &str = "fanuc-gcode/preset-calculator";
const LATHE: &str = "fanuc-lathe/preset-calculator";

// ---------------------------------------------------------------------------
// Small programs
// ---------------------------------------------------------------------------

#[test]
fn rapid_and_feed_moves_with_their_lines() {
    let out = run(
        MILL,
        "O1000\nG21 G17 G90 G54\nG0 X0. Y0. Z50.\nG1 Z-1. F100.\nX10.\n\nY5.\nG0 Z50.\nM30\n",
    );
    assert_eq!(out.get("units").as_str(), Some("mm"));
    assert_eq!(out.get("machineType").as_str(), Some("mill"));
    assert_eq!(out.get("lines").as_int(), Some(9));
    assert_eq!(out.get("channels").items().len(), 0);
    assert_eq!(
        segs(&out),
        vec![
            s(4, 3, 1, 0, p(0.0, 0.0, 50.0), p(0.0, 0.0, -1.0)),
            s(5, 4, 1, 0, p(0.0, 0.0, -1.0), p(10.0, 0.0, -1.0)),
            // The empty line 6 does not take the place of the block before it.
            s(7, 5, 1, 0, p(10.0, 0.0, -1.0), p(10.0, 5.0, -1.0)),
            s(8, 7, 0, 0, p(10.0, 5.0, -1.0), p(10.0, 5.0, 50.0)),
        ]
    );
    // The first move starts from nowhere the program says.
    assert_eq!(not_drawn(&out), vec![(3, "start-unknown".to_string())]);
    assert!(ints(out.get("seg").get("tool")).iter().all(|t| *t == -1));
    assert!(ints(out.get("seg").get("channel")).iter().all(|c| *c == -1));
    let pts = points(&out);
    assert_eq!(
        pts.iter().map(|p| p.0).collect::<Vec<_>>(),
        vec![3, 4, 5, 7, 8]
    );
    assert_eq!(pts[2].1, p(10.0, 0.0, -1.0));
}

#[test]
fn an_arc_and_a_helix() {
    let out = run(
        MILL,
        "G21 G17 G90\nG0 X0. Y0. Z5.\nG1 Z0. F100.\nG2 X10. Y0. I5. J0.\nG3 X0. Y0. Z-2. R5.\nM30\n",
    );
    let found = segs(&out);
    assert_eq!(found.len(), 3);
    assert_eq!(found[1], s(4, 3, 2, 0, p(0.0, 0.0, 0.0), p(10.0, 0.0, 0.0)));
    // The helix: Z is in `to`.
    assert_eq!(
        found[2],
        s(5, 4, 3, 0, p(10.0, 0.0, 0.0), p(0.0, 0.0, -2.0))
    );
    let arcs = out.get("arcs").items();
    assert_eq!(arcs.len(), 2);
    assert_eq!(arcs[0].get("seg").as_int(), Some(1));
    assert_eq!(arcs[0].get("plane").as_str(), Some("XY"));
    assert_eq!(nums(arcs[0].get("centre")), vec![Some(5.0), Some(0.0)]);
    assert_eq!(arcs[0].get("full"), &Json::Bool(false));
    assert_eq!(arcs[0].get("turns").as_int(), Some(0));
    assert_eq!(arcs[1].get("seg").as_int(), Some(2));
    assert_eq!(nums(arcs[1].get("centre")), vec![Some(5.0), Some(0.0)]);
}

#[test]
fn a_full_circle() {
    let out = run(
        MILL,
        "G21 G17 G90\nG0 X0. Y0. Z5.\nG1 Z0. F100.\nG2 I5. J0.\nM30\n",
    );
    let arcs = out.get("arcs").items();
    assert_eq!(arcs.len(), 1);
    assert_eq!(arcs[0].get("full"), &Json::Bool(true));
    assert_eq!(nums(arcs[0].get("centre")), vec![Some(5.0), Some(0.0)]);
}

#[test]
fn a_lathe_writes_x_as_a_radius() {
    let out = run(
        LATHE,
        "O2000\nG21 G18 G99\nT0101\nG0 X50. Z5.\nG1 X40. Z0. F0.2\nZ-20.\nG2 X50. Z-25. R5.\nM30\n",
    );
    assert_eq!(out.get("machineType").as_str(), Some("lathe"));
    assert_eq!(out.get("tools").items(), &[Json::from("T0101")]);
    let found = segs(&out);
    assert_eq!(
        found[0],
        s(
            5,
            4,
            1,
            0,
            [Some(25.0), None, Some(5.0)],
            [Some(20.0), None, Some(0.0)]
        )
    );
    assert_eq!(
        found[2],
        s(
            7,
            6,
            2,
            0,
            [Some(20.0), None, Some(-20.0)],
            [Some(25.0), None, Some(-25.0)]
        )
    );
    assert_eq!(ints(out.get("seg").get("tool")), vec![0, 0, 0]);
    let arcs = out.get("arcs").items();
    assert_eq!(arcs[0].get("plane").as_str(), Some("ZX"));
    // (Z, X): the centre's X is a radius too.
    assert_eq!(nums(arcs[0].get("centre")), vec![Some(-20.0), Some(25.0)]);
    // No tool vector on a lathe.
    assert!(points(&out).iter().all(|p| p.3 == 0 && p.2 == [None; 3]));
    // A lathe without a Y move lists nothing about Y.
    assert_eq!(not_drawn(&out), vec![(4, "start-unknown".to_string())]);
}

#[test]
fn a_drilling_cycle_is_drawn_as_its_moves() {
    let out = run(
        MILL,
        "G21 G17 G90 G98\nG0 X0. Y0. Z10.\nG81 X5. Y5. Z-3. R2. F50.\nX15.\nG80\nG0 Z50.\nM30\n",
    );
    let found = segs(&out);
    let cycle: Vec<&Seg> = found.iter().filter(|s| s.flags & 1 == 1).collect();
    // Each hole: to the hole, down to R, feed to the bottom, back to the initial level.
    assert_eq!(cycle.len(), 8);
    assert_eq!(
        *cycle[0],
        s(3, 2, 0, 1, p(0.0, 0.0, 10.0), p(5.0, 5.0, 10.0))
    );
    assert_eq!(
        *cycle[1],
        s(3, 3, 0, 1, p(5.0, 5.0, 10.0), p(5.0, 5.0, 2.0))
    );
    assert_eq!(
        *cycle[2],
        s(3, 3, 1, 1, p(5.0, 5.0, 2.0), p(5.0, 5.0, -3.0))
    );
    assert_eq!(
        *cycle[3],
        s(3, 3, 0, 1, p(5.0, 5.0, -3.0), p(5.0, 5.0, 10.0))
    );
    assert_eq!(
        *cycle[4],
        s(4, 3, 0, 1, p(5.0, 5.0, 10.0), p(15.0, 5.0, 10.0))
    );
    // After the cycle the tool is where the last hole left it.
    let last = found.last().unwrap();
    assert_eq!(*last, s(6, 4, 0, 0, p(15.0, 5.0, 10.0), p(15.0, 5.0, 50.0)));
    // The hole positions are programmed points, at the bottom.
    let pts = points(&out);
    assert!(pts.iter().any(|p| p.0 == 3 && p.1 == p3(5.0, 5.0, -3.0)));
    assert!(pts.iter().any(|p| p.0 == 4 && p.1 == p3(15.0, 5.0, -3.0)));
    assert_eq!(not_drawn(&out), vec![(2, "start-unknown".to_string())]);
}

fn p3(x: f64, y: f64, z: f64) -> [Option<f64>; 3] {
    p(x, y, z)
}

/// 5c-25: a block that writes the position the tool stands at moves nothing: a programmed
/// point, no segment. A full circle does move.
#[test]
fn a_block_that_stays_where_the_tool_stands_has_a_point_and_no_segment() {
    let out = run(
        MILL,
        concat!(
            "G21 G17 G90 G98\n",
            "G0 X0. Y0. Z10.\n",
            "G1 X0. Y0. F100.\n",       // 3: stays
            "X5.\n",                    // 4
            "G2 X5. Y0. I5. J0.\n",     // 5: a full circle
            "G81 X5. Z-3. R10. F50.\n", // 6: over the tool, R at the start level
            "G80\n",
            "G0 X5. Z10.\n", // 8: stays
            "X9.\n",
            "M30\n",
        ),
    );
    assert_eq!(
        segs(&out),
        vec![
            // The line still begins at the block that brought the tool there.
            s(4, 2, 1, 0, p(0.0, 0.0, 10.0), p(5.0, 0.0, 10.0)),
            s(5, 4, 2, 0, p(5.0, 0.0, 10.0), p(5.0, 0.0, 10.0)),
            s(6, 4, 1, 1, p(5.0, 0.0, 10.0), p(5.0, 0.0, -3.0)),
            s(6, 6, 0, 1, p(5.0, 0.0, -3.0), p(5.0, 0.0, 10.0)),
            s(9, 6, 0, 0, p(5.0, 0.0, 10.0), p(9.0, 0.0, 10.0)),
        ]
    );
    let pts: Vec<i64> = points(&out).iter().map(|p| p.0).collect();
    assert_eq!(pts, vec![2, 3, 4, 5, 6, 8, 9]);
    assert_eq!(not_drawn(&out), vec![(2, "start-unknown".to_string())]);
    // A single pass that starts at the diameter it cuts: no move in.
    let out = run(
        LATHE,
        "G21 G18 G99\nG0 X42. Z2.\nG90 X42. Z-20. F0.25\nM30\n",
    );
    assert_eq!(
        segs(&out),
        vec![
            s(3, 2, 1, 1, xz(21.0, 2.0), xz(21.0, -20.0)),
            s(3, 3, 0, 1, xz(21.0, -20.0), xz(21.0, 2.0)),
        ]
    );
}

/// The lines listed with the reason `corner`, and the words of their blocks.
fn corners(profile: &str, text: &str) -> Vec<(i64, String)> {
    let out = run(profile, text);
    out.get("notDrawn")
        .items()
        .iter()
        .filter(|row| row.get("reason").as_str() == Some("corner"))
        .map(|row| {
            let detail = row.get("detail").as_str().expect("a detail");
            let (word, says) = detail.split_once(": ").expect("the word");
            assert!(
                says.ends_with("the moves are drawn to the corner"),
                "{detail}"
            );
            (row.get("line").as_int().expect("a line"), word.to_string())
        })
        .collect()
}

fn rows(rows: &[(i64, &str)]) -> Vec<(i64, String)> {
    rows.iter().map(|(l, w)| (*l, w.to_string())).collect()
}

/// 5c-28: a rounding or a chamfer at a corner is not drawn, and every block that writes one says
/// so; the moves are drawn to the corner.
#[test]
fn a_rounding_or_a_chamfer_at_a_corner_is_listed() {
    let text = concat!(
        "BEGIN PGM A MM\nTOOL CALL 1 Z S1000\nL X+0 Y+0 Z+5 R0 FMAX\n",
        "L X+20 F100\nRND R5\nL Y+20\nRND5\nL X+0\nCHF 2\nL Y+0\nCHF2 F50\nL X+10\n",
        "END PGM A MM\n",
    );
    assert_eq!(
        corners("heidenhain-klartext", text),
        rows(&[(5, "RND R5"), (7, "RND5"), (9, "CHF 2"), (11, "CHF2 F50")])
    );
    // The moves on both sides meet in the corner.
    let out = run("heidenhain-klartext", text);
    let found = segs(&out);
    assert_eq!(found[0], s(4, 3, 1, 0, p(0.0, 0.0, 5.0), p(20.0, 0.0, 5.0)));
    assert_eq!(
        found[1],
        s(6, 4, 1, 0, p(20.0, 0.0, 5.0), p(20.0, 20.0, 5.0))
    );
    // `,R` and `,C`; one of 0 is none, a variable may be one.
    let comma = "G17 G90\nG0 X0. Y0. Z5.\nG1 X10. ,R2. F100.\nY10. ,C1.\nX20. ,R0\nM30\n";
    for profile in [MILL, "haas", "brother", "mazak"] {
        assert_eq!(
            corners(profile, comma),
            rows(&[(3, ",R2."), (4, ",C1.")]),
            "{profile}"
        );
    }
    assert_eq!(
        corners(MILL, "G17 G90\nG0 X0. Y0. Z5.\nG1 X10. ,R#1 F100.\nM30\n"),
        rows(&[(3, ",R#1")])
    );
    // Mazak: `,R1` of a tapping cycle asks for synchronous tapping.
    let tap = "G17 G90\nG0 X0. Y0. Z5.\nG84 X20. Y0. Z-5. R2. F100. ,R1\nG80\nM30\n";
    assert_eq!(corners("mazak", tap), rows(&[]));
    // A lathe writes them with plain letters too, in a move along one axis.
    let turning = concat!(
        "G0 X50. Z5.\nG1 X40. K-1. F0.2\nZ-20. R3.\nX60. ,R1.\nZ-30. C2.\n",
        "X70. Z-40.\nG0 C0.\nG1 Z-50. C30.\nM30\n",
    );
    assert_eq!(
        corners(LATHE, turning),
        rows(&[(2, "K-1."), (3, "R3."), (4, ",R1."), (5, "C2.")])
    );
    assert_eq!(
        corners("mazak-t", turning),
        rows(&[(2, "K-1."), (3, "R3."), (4, ",R1.")])
    );
    assert_eq!(
        corners(
            "okuma-osp",
            "G0 X50 Z5\nG75 G1 X40 L-2 F0.2\nG76 G1 Z-20 L2\nG1 X60\nM2\n"
        ),
        rows(&[(2, "G75 L-2"), (3, "G76 L2")])
    );
    assert_eq!(
        corners(
            "okuma-osp-mill",
            "G17 G90\nG0 X0 Y0 Z5\nCHFR G1 X10 R2 F100\nY10\nM2\n"
        ),
        rows(&[(3, "CHFR")])
    );
    // Sinumerik: RNDM holds, so only the block that switches it on has a row.
    assert_eq!(
        corners(
            "sinumerik-mill/preset-calculator",
            concat!(
                "G17 G90 G710\nG0 X0 Y0 Z5\nG1 X10 RND=2 F100\nY10 CHF=1\nX20 CHR=R1\n",
                "RNDM=2\nY20\nX30 RNDM=0\nX40 RND=0\nM30\n",
            )
        ),
        rows(&[(3, "RND=2"), (4, "CHF=1"), (5, "CHR=R1"), (6, "RNDM=2")])
    );
}

/// 5c-50: a `C` that is an axis is no chamfer, the Okuma mill codes are shown as written, and a
/// `,R` the control ignores has no row.
#[test]
fn a_corner_row_names_what_the_block_writes_and_nothing_else() {
    // Under polar coordinate interpolation C is an axis of the plane; so it is after it.
    assert_eq!(
        corners(
            LATHE,
            concat!(
                "G0 X50. Z5.\nG1 X40. C2. F0.2\nG12.1\nG1 X30. C5.\nX20. ,R1.\nC-5.\n",
                "X10. C4.\nG13.1\nG1 X60. C3.\nM30\n",
            )
        ),
        rows(&[(2, "C2."), (5, ",R1.")])
    );
    // Okuma mill: with or without a number, however it is attached.
    assert_eq!(
        corners(
            "okuma-osp-mill",
            concat!(
                "G17 G90\nG0 X0 Y0 Z5\nG1 X10 CHFC2 F100\nY10 CHFR1\nX20 CHFC=2\n",
                "Y20 CHFC = 3 F50\nCHFR X30\nY30\nM2\n",
            )
        ),
        rows(&[
            (3, "CHFC2"),
            (4, "CHFR1"),
            (5, "CHFC=2"),
            (6, "CHFC = 3"),
            (7, "CHFR")
        ])
    );
    // `,R` and `,C` count in a feed move only: the control ignores them elsewhere.
    assert_eq!(
        corners(
            MILL,
            "G17 G90\nG0 X0. Y0. Z5. ,R2.\nG1 X10. F100.\n,R2.\nY10. ,R3.\nM30\n"
        ),
        rows(&[(5, ",R3.")])
    );
    // A line given by its angle has its end in the next block.
    assert_eq!(
        corners(
            LATHE,
            "G0 X50. Z5.\nG1 ,A135. ,R2. F0.2\nX60. Z-40. ,A180.\nM30\n"
        ),
        rows(&[(2, ",R2.")])
    );
}

#[test]
fn a_variable_is_not_drawn_and_says_why() {
    let out = run(
        MILL,
        "G21 G17 G90\nG0 X0. Y0. Z5.\nG1 X#1 F100.\nY5.\nX10.\nM30\n",
    );
    // Line 3: X is an expression; the move is drawn only where X is not needed.
    assert!(has(&out, 3, "expression"));
    // Line 4 moves Y alone while X is not known: drawn in Y and Z only, and listed.
    assert!(has(&out, 4, "axis-unknown"));
    // Line 5 writes X again: it starts where X is not known.
    assert!(has(&out, 5, "start-unknown"));
    let found = segs(&out);
    let line4 = found.iter().find(|s| s.line == 4).expect("line 4");
    assert_eq!(line4.from, [None, Some(0.0), Some(5.0)]);
    assert_eq!(line4.to, [None, Some(5.0), Some(5.0)]);
    let line5 = found.iter().find(|s| s.line == 5).expect("line 5");
    assert_eq!(line5.from[0], None);
}

#[test]
fn a_subprogram_call_is_not_followed() {
    let out = run(
        MILL,
        "G21 G17 G90\nG0 X0. Y0. Z5.\nM98 P2000\nG1 X10. F100.\nM30\n",
    );
    assert!(has(&out, 3, "called-program"));
    // Nothing is known after the call: line 4 starts from nowhere.
    assert!(has(&out, 4, "start-unknown"));
    assert!(segs(&out).iter().all(|s| s.line != 4));
}

#[test]
fn a_machine_position_is_listed_not_drawn() {
    let out = run(
        MILL,
        "G21 G17 G90\nG0 X0. Y0. Z5.\nG53 Z0.\nG0 X10. Y10.\nZ5.\nM30\n",
    );
    assert!(has(&out, 3, "machine-position"));
    assert!(segs(&out).iter().all(|s| s.line != 3));
    // X and Y are still known after it, Z is not.
    let line4 = segs(&out)
        .into_iter()
        .find(|s| s.line == 4)
        .expect("line 4");
    assert_eq!(line4.from, [Some(0.0), Some(0.0), None]);
    assert!(has(&out, 5, "start-unknown"));
}

#[test]
fn a_helix_with_extra_turns() {
    let out = run(
        "sinumerik-mill/preset-calculator",
        "G17 G90 G710\nG0 X0 Y0 Z5\nG1 Z0 F100\nG3 X0 Y0 Z-6 I5 J0 TURN=2\nM30\n",
    );
    let arcs = out.get("arcs").items();
    assert_eq!(arcs.len(), 1);
    assert_eq!(arcs[0].get("full"), &Json::Bool(true));
    assert_eq!(arcs[0].get("turns").as_int(), Some(2));
    let last = segs(&out).pop().unwrap();
    assert_eq!(last.kind, 3);
    assert_eq!(last.to, p(0.0, 0.0, -6.0));
}

#[test]
fn a_helix_with_a_variable_number_of_turns_is_not_drawn() {
    let out = run(
        "sinumerik-mill/preset-calculator",
        "G17 G90\nG0 X10 Y0 Z0\nG3 X0 Y10 Z-3 I-10 J0 TURN=R1 F200\nG0 Z50",
    );
    assert!(has(&out, 3, "arc"), "{:?}", not_drawn(&out));
    assert!(out.get("notDrawn").items().iter().any(|entry| {
        entry.get("detail").as_str()
            == Some("an arc gEdit cannot compute (its number of turns, TURN, is a variable)")
    }));
    assert!(out.get("arcs").items().is_empty());
}

#[test]
fn a_tool_vector_under_tool_centre_point_control_by_direction() {
    let out = run(
        MILL,
        "G21 G17 G90\nG0 X0. Y0. Z50.\nG43.5 H1 X0. Y0. Z50. I0. J0. K1.\nG1 X10. I0.6 J0. K0.8 F100.\nX20. I0.6\nM30\n",
    );
    let pts = points(&out);
    let at = |line: i64| pts.iter().find(|p| p.0 == line).expect("a point");
    assert_eq!(at(3).3, 2);
    assert_eq!(at(3).2, [Some(0.0), Some(0.0), Some(1.0)]);
    assert_eq!(at(4).2, [Some(0.6), Some(0.0), Some(0.8)]);
    // I alone: the vector is not certain.
    assert_eq!(at(5).3, 0);
    assert!(has(&out, 5, "vector"));
}

#[test]
fn the_tool_vector_of_the_plane_and_of_the_rotary_axes() {
    // A 3-axis program: +Z under G17, the tool axis of the working plane.
    let out = run(MILL, "G21 G17 G90\nG0 X0. Y0. Z5.\nM30\n");
    let pts = points(&out);
    assert_eq!(pts[0].2, [Some(0.0), Some(0.0), Some(1.0)]);
    assert_eq!(pts[0].3, 1);
    // G19: +X.
    let out = run(MILL, "G21 G19 G90\nG0 X0. Y0. Z5.\nM30\n");
    assert_eq!(points(&out)[0].2, [Some(1.0), Some(0.0), Some(0.0)]);

    // A and C turned (Sinumerik, five-axis): computed from the angles, an assumption.
    let out = run(
        "sinumerik-mill/preset-calculator",
        "G17 G90 G710\nG0 X0 Y0 Z50 A0 C0\nG1 X10 A90 C0 F1000\nX20 A10 C15\nM30\n",
    );
    let pts = points(&out);
    assert_eq!(pts[0].3, 1);
    assert_eq!(pts[1].3, 3);
    assert_eq!(pts[1].2, [Some(0.0), Some(1.0), Some(0.0)]);
    assert_eq!(pts[2].3, 3);
    let v = pts[2].2;
    let expected = backplot::tool_vector_from_angles([0.0, 0.0, 1.0], 10.0, 0.0, 15.0);
    for k in 0..3 {
        assert!((v[k].unwrap() - expected[k]).abs() < 1e-6);
    }
    assert!((v[0].unwrap() - 0.044943).abs() < 1e-6);
    assert!(out
        .get("notes")
        .items()
        .contains(&Json::from("vector-from-angles")));
    // The rotary axes stand turned and no TCP is on: drawn as programmed.
    assert!(segs(&out).iter().all(|s| s.flags & 2 == 2));
}

#[test]
fn a_written_tool_vector() {
    let out = run(
        "sinumerik-mill/preset-calculator",
        "G17 G90 G710\nG0 X0 Y0 Z50\nG1 X10 Y0 Z0 A3=0 B3=0.6 C3=0.8 F1000\nX20 A3=1\nM30\n",
    );
    let pts = points(&out);
    assert_eq!(pts[1].3, 2);
    assert_eq!(pts[1].2, [Some(0.0), Some(0.6), Some(0.8)]);
    // Only one component written: not certain.
    assert_eq!(pts[2].3, 0);
    assert!(has(&out, 4, "vector"));
}

#[test]
fn the_contour_of_a_roughing_cycle_is_flagged_and_lost_after() {
    let out = run(
        LATHE,
        "G21 G18 G99\nG0 X50. Z5.\nG71 U2. R0.5\nG71 P100 Q200 U0.4 W0.1 F0.3\nN100 G0 X20.\nG1 Z-10.\nN200 X40.\nG0 X60. Z10.\nM30\n",
    );
    assert!(has(&out, 4, "multi-pass"));
    let found = segs(&out);
    let contour: Vec<i64> = found
        .iter()
        .filter(|s| s.flags & 4 == 4)
        .map(|s| s.line)
        .collect();
    assert_eq!(contour, vec![5, 6, 7]);
    // Where the cycle leaves the tool is not in the file.
    assert!(has(&out, 8, "start-unknown"));
}

/// A point of a lathe: X (a radius) and Z, no Y.
fn xz(x: f64, z: f64) -> [Option<f64>; 3] {
    [Some(x), None, Some(z)]
}

#[test]
fn a_threading_move_is_drawn_as_the_feed_move_it_is() {
    // `G32` is a move of the motion group whose F is a lead: the interpreter makes it the
    // block's cycle, and it is still one straight feed move (tapered too).
    let out = run(
        LATHE,
        "G21 G18 G99\nG0 X30. Z5.\nG32 Z-20. F1.5\nX34. Z-30.\nG0 X40.\nM30\n",
    );
    assert_eq!(
        segs(&out),
        vec![
            s(3, 2, 1, 0, xz(15.0, 5.0), xz(15.0, -20.0)),
            s(4, 3, 1, 0, xz(15.0, -20.0), xz(17.0, -30.0)),
            s(5, 4, 0, 0, xz(17.0, -30.0), xz(20.0, -30.0)),
        ]
    );
    assert_eq!(not_drawn(&out), vec![(2, "start-unknown".to_string())]);
    assert!(out.get("notes").items().is_empty());
}

#[test]
fn a_single_pass_is_drawn_as_its_four_moves() {
    let out = run(
        LATHE,
        concat!(
            "G21 G18 G99\n",              // 1
            "G0 X42. Z2.\n",              // 2
            "G90 X38. Z-20. F0.25\n",     // 3: a turning pass
            "X36.\n",                     // 4: the next one, Z kept
            "R-1.\n",                     // 5: the same pass, tapered
            "G94 X10. Z-1. R-0.5 F0.2\n", // 6: a facing pass, tapered along Z
            "G0 X50. Z10.\n",             // 7
            "G92 X39. Z-20. R0 F1.5\n",   // 8: a threading pass
            "X#1\n",                      // 9: a pass end that is not known
            "G90 X30. Z-10. R#2 F0.2\n",  // 10: a taper that is not known
            "X28.\n",                     // 11: ... and still not known
            "G0 X60.\n",                  // 12
            "M30\n",
        ),
    );
    let (rapid, feed, cycle) = (0, 1, 1);
    assert_eq!(
        segs(&out),
        vec![
            // In along X at rapid, the cut along Z, out along X at feed, back along Z.
            s(3, 2, rapid, cycle, xz(21.0, 2.0), xz(19.0, 2.0)),
            s(3, 3, feed, cycle, xz(19.0, 2.0), xz(19.0, -20.0)),
            s(3, 3, feed, cycle, xz(19.0, -20.0), xz(21.0, -20.0)),
            s(3, 3, rapid, cycle, xz(21.0, -20.0), xz(21.0, 2.0)),
            s(4, 3, rapid, cycle, xz(21.0, 2.0), xz(18.0, 2.0)),
            s(4, 4, feed, cycle, xz(18.0, 2.0), xz(18.0, -20.0)),
            s(4, 4, feed, cycle, xz(18.0, -20.0), xz(21.0, -20.0)),
            s(4, 4, rapid, cycle, xz(21.0, -20.0), xz(21.0, 2.0)),
            // The taper: the cut starts 1 (a radius) below the end.
            s(5, 4, rapid, cycle, xz(21.0, 2.0), xz(17.0, 2.0)),
            s(5, 5, feed, cycle, xz(17.0, 2.0), xz(18.0, -20.0)),
            s(5, 5, feed, cycle, xz(18.0, -20.0), xz(21.0, -20.0)),
            s(5, 5, rapid, cycle, xz(21.0, -20.0), xz(21.0, 2.0)),
            // Facing: in along Z (to the end moved by the taper), the cut along X.
            s(6, 5, rapid, cycle, xz(21.0, 2.0), xz(21.0, -1.5)),
            s(6, 6, feed, cycle, xz(21.0, -1.5), xz(5.0, -1.0)),
            s(6, 6, feed, cycle, xz(5.0, -1.0), xz(5.0, 2.0)),
            s(6, 6, rapid, cycle, xz(5.0, 2.0), xz(21.0, 2.0)),
            s(7, 6, rapid, 0, xz(21.0, 2.0), xz(25.0, 10.0)),
            // Threading: out along X at rapid.
            s(8, 7, rapid, cycle, xz(25.0, 10.0), xz(19.5, 10.0)),
            s(8, 8, feed, cycle, xz(19.5, 10.0), xz(19.5, -20.0)),
            s(8, 8, rapid, cycle, xz(19.5, -20.0), xz(25.0, -20.0)),
            s(8, 8, rapid, cycle, xz(25.0, -20.0), xz(25.0, 10.0)),
            s(12, 8, rapid, 0, xz(25.0, 10.0), xz(30.0, 10.0)),
        ]
    );
    assert_eq!(
        not_drawn(&out),
        vec![
            (2, "start-unknown".to_string()),
            (9, "expression".to_string()),
            (10, "expression".to_string()),
            (11, "expression".to_string()),
        ]
    );
    // The programmed point of a pass is its end.
    assert!(points(&out)
        .iter()
        .any(|p| p.0 == 5 && p.1 == xz(18.0, -20.0)));
    assert_eq!(out.get("notes").items(), &[Json::from("pass-runout")]);
}

#[test]
fn offsets_are_overlaid_and_noted() {
    let out = run(
        MILL,
        "G21 G17 G90 G54\nG0 X0. Y0. Z5.\nG55\nG0 X0. Y0. Z5.\nM30\n",
    );
    assert!(out
        .get("notes")
        .items()
        .contains(&Json::from("offsets-overlaid")));
}

// Two offsets that differ only in their number are two offsets.
#[test]
fn offsets_that_differ_only_in_their_number_are_noted() {
    let noted = |profile: &str, text: &str| {
        run(profile, text)
            .get("notes")
            .items()
            .contains(&Json::from("offsets-overlaid"))
    };
    assert!(noted(
        "okuma-osp",
        "G15 H1\nG0 X50. Z5.\nG15 H2\nG0 X60. Z5.\nM30"
    ));
    assert!(!noted(
        "okuma-osp",
        "G15 H1\nG0 X50. Z5.\nG15 H01\nG0 X60. Z5.\nM30"
    ));
}

#[test]
fn a_profile_is_needed() {
    let lines = lines_of("G0 X0\n");
    let empty = Json::Obj(Obj::new());
    assert!(backplot::compute(&empty, &lines).is_err());
}

// ---------------------------------------------------------------------------
// Channels
// ---------------------------------------------------------------------------

#[test]
fn each_channel_is_walked_with_a_tracker_of_its_own() {
    let resolved = fixtures().join("resolved/channels");
    let index = load(&resolved.join("index.json"));
    let file = index
        .get("channels/resolve/c01-twin-single.json")
        .as_str()
        .expect("indexed");
    let view = load(&fixtures().join("resolved").join(file));
    let text = read_text(&fixtures().join("channels/nc/fanuc-lathe/c01-twin-single.nc"));
    let lines = lines_of(&text);
    let ctx = context_from(&view, lines.len());
    let out = Json::parse(&backplot::compute(&ctx, &lines).expect("a backplot")).unwrap();
    assert_eq!(
        out.get("channels").items(),
        &[Json::from("Channel 1"), Json::from("Channel 2")]
    );
    let found = segs(&out);
    let channel = ints(out.get("seg").get("channel"));
    for (seg, channel) in found.iter().zip(&channel) {
        let expected = if seg.line <= 24 { 0 } else { 1 };
        assert_eq!(*channel, expected, "line {}", seg.line);
    }
    assert!(channel.contains(&0) && channel.contains(&1));
    // Channel 2 does not start where channel 1 ended: its first move is not drawn.
    assert!(has(&out, 30, "start-unknown"));
    // Real document lines.
    assert!(found.iter().any(|s| s.line == 12));
    assert!(found.iter().any(|s| s.line == 38));
    let tools: Vec<String> = out
        .get("tools")
        .items()
        .iter()
        .map(|t| t.as_str().unwrap().to_string())
        .collect();
    assert_eq!(tools, vec!["T0101", "T0303", "T0202", "T0404"]);
}

// ---------------------------------------------------------------------------
// Against the extents
// ---------------------------------------------------------------------------

/// The program range of each axis the extents report, as column values.
fn extents_ranges(profile_id: &str, text: &str) -> Vec<(String, f64, f64)> {
    let lines = lines_of(text);
    let ctx = context(profile_id, lines.len());
    let outcome = gedit_nc::extents::run(&ctx, &lines);
    assert_eq!(outcome.code, 0, "{}", outcome.stderr);
    let report = Json::parse(&outcome.stdout).unwrap();
    let mut out = Vec::new();
    for row in report.get("rows").items() {
        if row.get("scope").as_str() != Some("program") {
            continue;
        }
        let (Some(min), Some(max)) = (row.get("min").as_str(), row.get("max").as_str()) else {
            continue;
        };
        if min.is_empty() {
            continue;
        }
        out.push((
            row.get("axisId").as_str().unwrap().to_string(),
            min.parse().unwrap(),
            max.parse().unwrap(),
        ));
    }
    out
}

fn check_against_extents(profile_id: &str, file: &str) {
    let text = read_text(&fixtures().join("nc").join(file));
    let out = run(profile_id, &text);
    let ranges = extents_ranges(profile_id, &text);
    let lathe = out.get("machineType").as_str() == Some("lathe");
    let found = segs(&out);
    assert!(!found.is_empty(), "{}: nothing drawn", file);
    let mut checked = 0;
    for (i, axis) in ["X", "Y", "Z"].iter().enumerate() {
        let ends: Vec<f64> = found.iter().filter_map(|s| s.to[i]).collect();
        if ends.is_empty() {
            continue;
        }
        // Back to column values: a lathe's X is a diameter there.
        let factor = if lathe && *axis == "X" { 2.0 } else { 1.0 };
        let low = ends.iter().cloned().fold(f64::INFINITY, f64::min) * factor;
        let high = ends.iter().cloned().fold(f64::NEG_INFINITY, f64::max) * factor;
        let (_, min, max) = ranges
            .iter()
            .find(|(a, _, _)| a == axis)
            .unwrap_or_else(|| panic!("{}: no extents range for {}", file, axis));
        let slack = 1e-3;
        assert!(
            low >= min - slack && high <= max + slack,
            "{}: {} drawn {}..{}, extents {}..{}",
            file,
            axis,
            low,
            high,
            min,
            max
        );
        checked += 1;
    }
    assert!(checked >= 2, "{}: {} axes checked", file, checked);
}

#[test]
fn the_drawn_ends_lie_inside_the_extents() {
    check_against_extents("fanuc-gcode", "fanuc/f01-mill-3tools.nc");
    check_against_extents("fanuc-lathe", "fanuc-lathe/l01-turning-a.nc");
    check_against_extents("heidenhain-klartext", "heidenhain/h01-3tools.h");
}

// ---------------------------------------------------------------------------
// Every fixture
// ---------------------------------------------------------------------------

#[test]
fn every_fixture_computes() {
    let folders = [
        ("fanuc", "fanuc-gcode"),
        ("fanuc-lathe", "fanuc-lathe"),
        ("heidenhain", "heidenhain-klartext"),
        ("sinumerik-mill", "sinumerik-mill"),
        ("sinumerik", "sinumerik"),
        ("okuma", "okuma-osp"),
        ("okuma-osp-mill", "okuma-osp-mill"),
        ("haas", "haas"),
        ("mazak", "mazak"),
        ("brother", "brother"),
        ("mazak-t", "mazak-t"),
        // Heidenhain DIN/ISO has no path yet (`syntax.positionsUnread`): `heidenhain_iso.rs` proves
        // that the backplot refuses each of its fixtures.
    ];
    let mut count = 0;
    for (folder, profile) in folders {
        let dir = fixtures().join("nc").join(folder);
        let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
            .unwrap_or_else(|e| panic!("{}: {}", dir.display(), e))
            .filter_map(|entry| Some(entry.ok()?.path()))
            .filter(|path| path.is_file())
            .collect();
        files.sort();
        for file in files {
            let text = read_text(&file);
            let out = run(profile, &text);
            let lines = lines_of(&text);
            let walked = if lines.len() > 1 && lines.last().is_some_and(String::is_empty) {
                lines.len() - 1
            } else {
                lines.len()
            };
            assert_eq!(
                out.get("lines").as_int(),
                Some(walked as i64),
                "{}",
                file.display()
            );
            let found = segs(&out);
            let n = out.get("seg").get("line").items().len();
            assert_eq!(found.len(), n);
            let line_order: Vec<i64> = not_drawn(&out).iter().map(|(l, _)| *l).collect();
            assert!(line_order.windows(2).all(|w| w[0] <= w[1]));
            count += 1;
        }
    }
    assert!(count >= 30, "{} fixtures", count);
}

/// `BP_FILE=<file> BP_PROFILE=<profile> cargo test --release --test backplot summary --
/// --ignored --nocapture`: how much is drawn, why the rest is not, and how long it took.
#[test]
#[ignore]
fn summary() {
    let profile = std::env::var("BP_PROFILE").unwrap_or_else(|_| "fanuc-gcode".to_string());
    let file = std::env::var("BP_FILE").expect("BP_FILE");
    let mut text = read_text(Path::new(&file));
    if let Ok(repeat) = std::env::var("BP_LINES") {
        // Repeat the motion blocks of the file up to that many lines.
        let wanted: usize = repeat.parse().expect("a count");
        let body: Vec<&str> = text.lines().collect();
        let mut lines: Vec<String> = Vec::with_capacity(wanted);
        while lines.len() < wanted {
            for line in &body {
                lines.push(line.to_string());
            }
        }
        lines.truncate(wanted);
        text = lines.join("\n");
    }
    let lines = lines_of(&text);
    let ctx = context(&profile, lines.len());
    if std::env::var("BP_TRACKER").is_ok() {
        // The path tracker alone, for comparison.
        let cp = gedit_nc::lex::compile_profile(ctx.get("profile")).unwrap();
        let mut tracker = gedit_nc::path::PathTracker::new(&ctx, &cp, false, true);
        let started = std::time::Instant::now();
        let mut state = None;
        for (i, line) in lines.iter().enumerate() {
            let (next, _) = tracker.line(line, i as i64 + 1, state, true);
            state = Some(next);
        }
        println!("tracker alone: {:?}", started.elapsed());
    }
    if std::env::var("BP_EXTENTS").is_ok() {
        let started = std::time::Instant::now();
        let _ = gedit_nc::extents::run(&ctx, &lines);
        println!("extents: {:?}", started.elapsed());
    }
    let started = std::time::Instant::now();
    let out = backplot::compute(&ctx, &lines).expect("a backplot");
    let took = started.elapsed();
    let parsed = Json::parse(&out).expect("JSON");
    let mut reasons: std::collections::BTreeMap<String, usize> = Default::default();
    for (_, reason) in not_drawn(&parsed) {
        *reasons.entry(reason).or_default() += 1;
    }
    let vec_sources: Vec<i64> = ints(parsed.get("pt").get("vecSource"));
    println!(
        "{} lines, {} segments, {} arcs, {} points (sources 0/1/2/3: {}/{}/{}/{}), notes {}, {} bytes, {:?}\nnot drawn: {:?}\ntools: {}",
        lines.len(),
        parsed.get("seg").get("line").items().len(),
        parsed.get("arcs").items().len(),
        vec_sources.len(),
        vec_sources.iter().filter(|s| **s == 0).count(),
        vec_sources.iter().filter(|s| **s == 1).count(),
        vec_sources.iter().filter(|s| **s == 2).count(),
        vec_sources.iter().filter(|s| **s == 3).count(),
        parsed.get("notes").dump(),
        out.len(),
        took,
        reasons,
        parsed.get("tools").dump()
    );
}

#[test]
#[ignore]
fn show() {
    let profile = std::env::var("BP_PROFILE").unwrap_or_else(|_| "fanuc-gcode".to_string());
    let file = std::env::var("BP_FILE").expect("BP_FILE");
    let text = read_text(Path::new(&file));
    println!("{}", run(&profile, &text).dump());
}
