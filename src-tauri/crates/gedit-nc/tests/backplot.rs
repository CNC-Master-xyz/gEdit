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
    // In small letters, and in a packed block.
    assert_eq!(
        corners(
            "okuma-osp-mill",
            concat!(
                "G17 G90\nG0 X0 Y0 Z5\nG1 X10 chfc=2 F100\nG01X30CHFC=2\nX40CHFR1Y5\n",
                "Y20 CHFC=V1 F50\nX50 CHFR=[V1+2]F60\nX60 Chfc = 1.5\nM2\n",
            )
        ),
        rows(&[
            (3, "chfc=2"),
            (4, "CHFC=2"),
            (5, "CHFR1"),
            (6, "CHFC=V1"),
            (7, "CHFR=[V1+2]"),
            (8, "Chfc = 1.5"),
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

/// `(line, reason, detail)` of every `notDrawn` entry.
fn rows_of(out: &Json) -> Vec<(i64, String, String)> {
    out.get("notDrawn")
        .items()
        .iter()
        .map(|row| {
            let text = |key: &str| row.get(key).as_str().expect("a text").to_string();
            (
                row.get("line").as_int().expect("a line"),
                text("reason"),
                text("detail"),
            )
        })
        .collect()
}

/// The lines and reasons listed, without the first positioning (its start is never known).
fn rows_after_start(out: &Json) -> Vec<(i64, String)> {
    let mut rows = not_drawn(out);
    let first = rows.remove(0);
    assert_eq!(first.1, "start-unknown", "{rows:?}");
    rows
}

/// 5c-22: a call the walker follows is drawn from where the caller stands, with its modes, each
/// time it runs, and the caller goes on from where it ends. The called program is not drawn
/// again where it stands.
#[test]
fn a_subprogram_is_drawn_where_it_is_called() {
    let main = concat!(
        "O0001\nG21 G17 G90\nG0 X0. Y0. Z5.\nG1 X10. F100. M98 P1000\n",
        "G0 X100. Y0. M98 P1000\nM30\n",
    );
    let sub = "O1000\nG91\nX2.\nG2 X4. Y4. I4. J0.\nG90\nM99\n";
    let expected = |main_at: i64, sub_at: i64| {
        let (m, b) = (main_at, sub_at);
        vec![
            s(m + 4, m + 3, 1, 0, p(0., 0., 5.), p(10., 0., 5.)),
            s(b + 3, m + 4, 1, 0, p(10., 0., 5.), p(12., 0., 5.)),
            s(b + 4, b + 3, 2, 0, p(12., 0., 5.), p(16., 4., 5.)),
            s(m + 5, b + 4, 0, 0, p(16., 4., 5.), p(100., 0., 5.)),
            s(b + 3, m + 5, 0, 0, p(100., 0., 5.), p(102., 0., 5.)),
            s(b + 4, b + 3, 2, 0, p(102., 0., 5.), p(106., 4., 5.)),
        ]
    };
    for (text, main_at, sub_at) in [
        (format!("{main}{sub}"), 0, 6),
        // The order of the programs in the file does not matter.
        (format!("{sub}{main}"), 6, 0),
    ] {
        let out = run(MILL, &text);
        assert_eq!(segs(&out), expected(main_at, sub_at), "{text}");
        assert_eq!(rows_after_start(&out), vec![], "{text}");
        let arcs: Vec<i64> = out
            .get("arcs")
            .items()
            .iter()
            .map(|arc| arc.get("seg").as_int().unwrap())
            .collect();
        assert_eq!(arcs, vec![2, 5], "{text}");
        // One point per position a line writes, each time it runs.
        let lines: Vec<i64> = points(&out).iter().map(|(line, ..)| *line).collect();
        let (m, b) = (main_at, sub_at);
        assert_eq!(
            lines,
            vec![m + 3, m + 4, b + 3, b + 4, m + 5, b + 3, b + 4],
            "{text}"
        );
    }
}

/// A cycle of the caller drills at the positions of the subprogram, and a cycle of the
/// subprogram from the height the caller stands at.
#[test]
fn the_cycle_in_force_runs_through_a_call() {
    let holes = run(
        MILL,
        concat!(
            "O1\nG21 G17 G90\nG0 X0. Y0. Z5.\nG99 G81 X0. Y0. Z-3. R1. F100.\nM98 P20\n",
            "G80\nG0 X50.\nM30\nO20\nX10.\nX20.\nM99\n",
        ),
    );
    assert_eq!(rows_after_start(&holes), vec![]);
    let drilled = |line: i64| segs(&holes).iter().filter(|s| s.line == line).count();
    assert_eq!((drilled(4), drilled(10), drilled(11)), (3, 3, 3));
    assert_eq!(
        segs(&holes).last(),
        Some(&s(7, 11, 0, 0, p(20., 0., 1.), p(50., 0., 1.)))
    );
    let inside = run(
        MILL,
        concat!(
            "O1\nG21 G17 G90\nG0 X0. Y0. Z5.\nM98 P20\nG0 X50.\nM30\n",
            "O20\nG98 G81 X10. Z-3. R1. F100.\nX20.\nG80\nM99\n",
        ),
    );
    assert_eq!(rows_after_start(&inside), vec![]);
    assert_eq!(
        segs(&inside).last(),
        Some(&s(5, 9, 0, 0, p(20., 0., 5.), p(50., 0., 5.)))
    );
}

/// A row of a called program comes once however often it runs, and names the call.
#[test]
fn a_called_program_lists_a_row_once() {
    let out = run(
        MILL,
        concat!(
            "O1\nG21 G17 G90\nG0 X0. Y0. Z5.\nM98 P20\nM98 P20\nM30\n",
            "O20\nG1 X10. F100.\nX#1\nX20.\nM99\n",
        ),
    );
    let rows = rows_of(&out);
    let of_9: Vec<_> = rows.iter().filter(|row| row.0 == 9).collect();
    assert_eq!(of_9.len(), 1, "{rows:?}");
    assert!(of_9[0].2.ends_with("(in the call on line 4)"), "{rows:?}");
    // The second call starts from X20, where the first one ends.
    let of_8: Vec<Seg> = segs(&out).into_iter().filter(|s| s.line == 8).collect();
    assert_eq!(
        of_8,
        vec![
            s(8, 3, 1, 0, p(0., 0., 5.), p(10., 0., 5.)),
            s(8, 10, 1, 0, p(20., 0., 5.), p(10., 0., 5.)),
        ]
    );
}

/// `/M98 P20` is drawn, but where it leaves the tool is not known: the block may not run.
#[test]
fn a_call_that_can_be_skipped_leaves_the_tool_open() {
    // Where X starts on lines 5, 6 and 7.
    let after = |call: &str| -> Vec<Option<f64>> {
        let text = format!(
            "O1\nG21 G17 G90\nG0 X0. Y0. Z5.\n{call}\nG91 X5.\nG90 X50.\nX60.\nM30\n{}",
            "O20\nG0 X20.\nM99\n"
        );
        let all = segs(&run(MILL, &text));
        assert_eq!(all[0].to, p(20., 0., 5.), "{call}");
        (5..8)
            .map(|line| all.iter().find(|s| s.line == line).and_then(|s| s.from[0]))
            .collect()
    };
    assert_eq!(after("M98 P20"), vec![Some(20.), Some(25.), Some(50.)]);
    assert_eq!(after("/M98 P20"), vec![None, None, Some(50.)]);
    // As a move of the block itself.
    assert_eq!(after("/G0 X20."), after("/M98 P20"));
}

/// The words behind the name of a called program are its first block.
#[test]
fn the_words_on_the_o_line_of_a_called_program_run() {
    let program = |sub: &str| {
        let text = format!("O1\nG21 G17 G90\nG0 X0. Y0. Z5.\nM98 P20\nG0 X99.\nM30\n{sub}");
        (run(MILL, &text), extents_ranges(MILL, &text))
    };
    let (out, ranges) = program("O20 G1 X-5. F100. (SLOT)\nY5.\nM99\n");
    assert_eq!(
        segs(&out),
        vec![
            s(7, 3, 1, 0, p(0., 0., 5.), p(-5., 0., 5.)),
            s(8, 7, 1, 0, p(-5., 0., 5.), p(-5., 5., 5.)),
            s(5, 8, 0, 0, p(-5., 5., 5.), p(99., 5., 5.)),
        ]
    );
    assert_eq!(rows_after_start(&out), vec![]);
    let x = ranges.iter().find(|range| range.0 == "X").expect("X");
    assert_eq!((x.1, x.2), (-5., 99.));
    // `G91` there is in force in the program.
    let (out, _) = program("O20 G91\nG1 X5. F100.\nX5.\nG90\nM99\n");
    let ends: Vec<_> = segs(&out).iter().map(|s| (s.line, s.to[0])).collect();
    assert_eq!(ends, vec![(8, Some(5.)), (9, Some(10.)), (5, Some(99.))]);
    // The end on that line: which lines the program has is not certain.
    let (out, _) = program("O20 G1 X5. F100. M99\nY5.\nM99\n");
    assert!(has(&out, 4, "called-program"));
}

/// Over the first `M99` a program goes on at another place, and comes back from there; behind
/// `M30` it does not come back at all.
#[test]
fn a_called_program_that_may_not_come_back_from_its_first_end_is_not_followed() {
    let program = |profile: &str, sub: &str| {
        let text = format!("O1\nG21 G17 G90\nG0 X0. Y0. Z5.\nM98 P20\nG0 X99.\nM30\n{sub}");
        let lines = lines_of(&text);
        let report = gedit_nc::extents::run(&context(profile, lines.len()), &lines).stdout;
        let report = Json::parse(&report).unwrap();
        let open = report.get("findings").items().iter();
        let open = open
            .filter(|f| f.get("reason").as_str() == Some("call"))
            .count()
            == 1;
        let out = run(profile, &text);
        let listed = has(&out, 4, "called-program");
        // The Extents follow the same calls.
        assert_eq!(open, listed, "{sub}");
        assert!(!listed || has(&out, 5, "start-unknown"), "{sub}");
        listed
    };
    for (sub, listed) in [
        (
            "O20\nIF[#1EQ0]GOTO9\nG1 X5. F100.\nM99\nN9 G1 X50. F100.\nM99\n",
            true,
        ),
        ("O20\nIF[#1EQ0]GOTO#2\nG1 X5. F100.\nM99\n", true),
        ("O20\nG0 X73.\nM30\n", true),
        ("O20\nIF[#1EQ0]GOTO9\nG1 X5. F100.\nN9 M99\n", false),
        ("O20\nIF[#1EQ0]GOTO009\nG1 X5. F100.\nN9 Y5.\nM99\n", false),
    ] {
        for profile in [MILL, "haas"] {
            assert_eq!(program(profile, sub), listed, "{profile} {sub}");
        }
    }
    let input = "O20\nM96 P9 Q1\nG1 X5. F100.\nM99\nN9 X8.\nM99\n";
    assert!(program("haas", input));
}

/// `/M98 P20`: `X` of a dwell is no position, X stays open behind it.
#[test]
fn a_dwell_in_x_does_not_say_where_the_tool_stands() {
    let x_of = |between: &str| {
        let text = format!(
            "O1\nG21 G17 G90\nG0 X0. Y0. Z5.\n/M98 P20\n{between}\nG1 X86. Y8. F100.\nM30\n{}",
            "O20\nG0 X73.\nM99\n"
        );
        let all = segs(&run(MILL, &text));
        all.iter().find(|s| s.line == 6).expect("line 6").from[0]
    };
    assert_eq!(x_of("G4 X1."), None);
    assert_eq!(x_of("G4 P1000"), None);
    assert_eq!(x_of("G0 X1."), Some(1.));
}

/// The taper the passes share is known behind a call that is followed: 0 where no pass writes
/// one. Behind one that is not followed the row says what to write.
#[test]
fn a_pass_without_r_behind_a_call_is_drawn_where_the_taper_is_known() {
    let sub = "O20\nG92 X39. Z-20. F1.5\nX38.\nM99\n";
    let main = "O1\nG21 G99 G40\nG0 X42. Z5.\nM98 P20\nG92 X37. Z-20. F1.5\nM30\n";
    let out = run(LATHE, &format!("{main}{sub}"));
    assert_eq!(rows_after_start(&out), vec![]);
    let lines: Vec<i64> = segs(&out).iter().map(|s| s.line).collect();
    assert_eq!(lines, [[8; 4], [9; 4], [5; 4]].concat());
    // A taper the called program writes stays for the passes of the caller.
    let taper = sub.replace("F1.5", "R-1. F1.5");
    let out = run(LATHE, &format!("{main}{taper}"));
    let first = segs(&out).into_iter().find(|s| s.line == 5).unwrap();
    assert_eq!(first.to[0], Some(17.5));
    let unknown = main.replace("G0 X42. Z5.\nM98 P20", "M98 P77\nG0 X42. Z5.");
    let out = run(LATHE, &unknown);
    let row = rows_of(&out).into_iter().find(|row| row.0 == 5).unwrap();
    assert_eq!(
        (row.1.as_str(), row.2.as_str()),
        (
            "cycle",
            "G92: the taper R of the pass is not known after M98 (line 3); write R in the block (R0. for no taper)"
        )
    );
}

/// Above the main program the called one is read first for itself, where the tracker says once
/// that `G90` or `G91` is missing: the row stays though that walk is not drawn.
#[test]
fn a_called_program_above_the_main_one_keeps_the_row_of_a_move_it_cannot_draw() {
    let sub = "O20\nG1 X33.\nM99\n";
    let main = "O1\nM98 P20\nM30\n";
    for (text, line) in [(format!("{sub}{main}"), 2), (format!("{main}{sub}"), 5)] {
        let out = run(MILL, &text);
        assert_eq!(segs(&out), vec![], "{text}");
        assert_eq!(
            not_drawn(&out),
            vec![(line, "distance-unknown".to_string())],
            "{text}"
        );
    }
    // A row that only the walk by itself has goes out with it.
    let text = "O20\nG1 X33. F100.\nM99\nO1\nG21 G17 G90\nG0 X0. Y0. Z5.\nM98 P20\nM30\n";
    assert_eq!(
        not_drawn(&run(MILL, text)),
        vec![(6, "start-unknown".to_string())]
    );
}

/// What Extents does not follow either: a repeat count, a jump into the program, a program that
/// calls another, one written twice, one that is missing, a macro with arguments.
#[test]
fn a_call_that_is_not_followed_stays_listed() {
    let program = |call: &str, sub: &str| {
        run(
            MILL,
            &format!("O1\nG21 G17 G90\nG0 X0. Y0. Z5.\n{call}\nG1 X10. F100.\nM30\n{sub}"),
        )
    };
    let good = "O20\nG0 X1. Y1. Z1.\nM99\n";
    for (call, sub) in [
        ("M98 P20 L3", good.to_string()),
        ("M98 P30020", good.to_string()),
        ("M98 P21", good.to_string()),
        ("G65 P20 A1.", good.to_string()),
        ("M98 P20", format!("{good}{good}")),
        ("M98 P20", "O20\nG0 X1. Y1. Z1.\nM98 P30\nM99\n".to_string()),
    ] {
        let out = program(call, &sub);
        assert!(has(&out, 4, "called-program"), "{call} {sub}");
        assert!(has(&out, 5, "start-unknown"), "{call} {sub}");
        // The program is then drawn for itself, from its first position on.
        assert!(points(&out).iter().any(|p| p.0 == 8), "{call} {sub}");
    }
    let followed = program("M98 P20", good);
    assert_eq!(rows_after_start(&followed), vec![]);
}

/// The contour of a roughing cycle ends at the block number of its own program: `N20` of the
/// subprogram is another block.
#[test]
fn a_block_number_of_the_called_program_is_not_the_callers_contour() {
    let out = run(
        LATHE,
        concat!(
            "O1\nG0 X60. Z2.\nM98 P20\nG71 U2. R1.\nG71 P10 Q20 U0.5 W0.1 F0.3\n",
            "N10 G0 X20.\nG1 Z-10.\nN20 X60.\nM30\n",
            "O20\nN10 G0 X50.\nN20 G0 X60.\nM99\n",
        ),
    );
    let flagged: Vec<i64> = segs(&out)
        .iter()
        .filter(|s| s.flags & i64::from(backplot::FLAG_CONTOUR) != 0)
        .map(|s| s.line)
        .collect();
    assert_eq!(flagged, vec![6, 7, 8]);
}

/// Each channel has programs of its own: the same number in both is two programs.
#[test]
fn a_channel_calls_its_own_programs() {
    let resolved = fixtures().join("resolved/channels");
    let index = load(&resolved.join("index.json"));
    let file = index
        .get("channels/resolve/c01-twin-single.json")
        .as_str()
        .expect("indexed");
    let view = load(&fixtures().join("resolved").join(file));
    // Channel 1 is lines 4 to 24, channel 2 lines 25 to 44.
    let mut lines = vec![String::new(); 44];
    for (at, text) in [
        (4, "O1"),
        (5, "G21 G99"),
        (6, "G0 X40. Z2."),
        (7, "M98 P20"),
        (8, "M30"),
        (9, "O20"),
        (10, "G1 Z-10. F0.2"),
        (11, "M99"),
        (25, "O2"),
        (26, "G21 G99"),
        (27, "G0 X60. Z5."),
        (28, "M98 P20"),
        (29, "M98 P30"),
        (30, "M30"),
        (31, "O20"),
        (32, "G1 Z-20. F0.2"),
        (33, "M99"),
    ] {
        lines[at - 1] = text.to_string();
    }
    let ctx = context_from(&view, lines.len());
    let out = Json::parse(&backplot::compute(&ctx, &lines).expect("a backplot")).unwrap();
    let xz = |x: f64, z: f64| [Some(x), None, Some(z)];
    assert_eq!(
        segs(&out),
        vec![
            s(10, 6, 1, 0, xz(20., 2.), xz(20., -10.)),
            s(32, 27, 1, 0, xz(30., 5.), xz(30., -20.)),
        ]
    );
    assert_eq!(ints(out.get("seg").get("channel")), vec![0, 1]);
    assert_eq!(
        not_drawn(&out),
        vec![
            (6, "start-unknown".to_string()),
            (27, "start-unknown".to_string()),
            (29, "called-program".to_string())
        ]
    );
}

/// What the calls draw is what Extents measures, and both follow the same calls.
#[test]
fn the_calls_agree_with_the_extents() {
    for (profile, text) in [
        (
            "fanuc-gcode",
            concat!(
                "O1\nG21 G17 G90\nG0 X0. Y0. Z5.\nM98 P20\nG0 X100. Y50. Z5.\nM98 P20\n",
                "M98 P30 L2\nG90 G0 X10. Y10. Z10.\nM98 P40\nG0 Z30.\nM30\n",
                "O20\nG91 G1 Z-7. F200.\nX20.\nG3 X10. Y10. I0. J10.\nX-20. G1\nG90 G0 Z5.\nM99\n",
                "O30\nG90 G0 X5. Y5. Z5.\nM99\n",
                "O40\nG90 G99 G81 X12. Y14. Z-13. R2. F100.\nX90.\nG80\nM99\n",
            ),
        ),
        (
            "fanuc-lathe",
            concat!(
                "O1\nG21 G99\nG0 X40. Z2.\nM98 P20\nG0 X40. Z-30.\nM98 P20\nG0 X100. Z100.\nM30\n",
                "O20\nG1 W-12. F0.2\nU6.\nG0 W12.\nM99\n",
            ),
        ),
    ] {
        let out = run(profile, text);
        let ranges = extents_ranges(profile, text);
        let lathe = profile == "fanuc-lathe";
        let axes: &[usize] = if lathe { &[0, 2] } else { &[0, 1, 2] };
        for &i in axes {
            let axis = ["X", "Y", "Z"][i];
            let factor = if lathe && i == 0 { 2.0 } else { 1.0 };
            let mut ends: Vec<f64> = points(&out).iter().filter_map(|p| p.1[i]).collect();
            for seg in segs(&out) {
                ends.extend(seg.from[i].iter().chain(&seg.to[i]));
            }
            let ends = ends.into_iter().map(|v| v * factor);
            let (low, high) = ends.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| {
                (a.min(v), b.max(v))
            });
            let (_, min, max) = ranges.iter().find(|r| r.0 == axis).expect("a range");
            assert_eq!((low, high), (*min, *max), "{profile} {axis}");
        }
        let lines = lines_of(text);
        let report = gedit_nc::extents::run(&context(profile, lines.len()), &lines).stdout;
        let report = Json::parse(&report).unwrap();
        // Extents counts the calls it does not follow and names the first.
        let theirs = report.get("findings").items().iter().find_map(|f| {
            (f.get("reason").as_str() == Some("call")).then(|| {
                let message = f.get("message").as_str().unwrap();
                let count: usize = message.split(' ').next().unwrap().parse().unwrap();
                (f.get("line").as_int().unwrap(), count)
            })
        });
        let lines: Vec<i64> = not_drawn(&out)
            .into_iter()
            .filter(|(_, reason)| reason == "called-program")
            .map(|(line, _)| line)
            .collect();
        let ours = lines.first().map(|first| (*first, lines.len()));
        assert_eq!(ours, theirs, "{profile}: {}", report.get("findings").dump());
    }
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
