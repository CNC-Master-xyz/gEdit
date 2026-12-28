//! The backplot: the tool path of a whole document as straight lines and arcs, for the
//! editor's drawing of it.
//!
//! Where the tool is comes from the [`PathWalker`], walked over the whole document as
//! [`crate::extents`] walks it; a drilling cycle of a milling program is drawn as the holes
//! the walker gives for it ([`cycles::holes_of`]), and a block of a single-pass turning
//! cycle (`G90`, `G92`, `G94`) as the four moves of its pass. What the tracker does not
//! resolve is not drawn: it is listed in `notDrawn` with its line and the reason, never
//! guessed (the owner's rule).
//!
//! The result is one JSON text (see [`compute`]); its numbers are geometric (a lathe's X is
//! a radius) and in the one unit the tracker reports in (`report_units`).
//!
//! Not drawn, and listed: a move whose start or end is not known, a move whose kind (a rapid
//! or a feed move) is not known, an arc the tracker cannot compute, a move in machine
//! coordinates (`G53`, `G28`, `M91`: out of scope), a cycle that is not a drilling cycle of a
//! milling program or a single pass, one that [`cycles::holes_of`] refuses, a single pass
//! whose end, start or taper is not known, a corner rounding or a chamfer ([`corner`]; the
//! moves are drawn to the corner), and a call the walker does not follow (the positions after
//! one are not known until a block writes them).
//!
//! A call the walker follows ([`PathWalker::call`], as in Extents) is drawn where the caller
//! stands, each time it runs, with the lines of the called program. The walk comes to that
//! program once more where it stands in the document, with the modes the lines above it leave;
//! the machine does not run it so, and nothing of it is drawn ([`Followed`]).
//!
//! Drawn "as programmed" and flagged: a move made while a rotary axis that turns the linear
//! axes stands turned and neither tool centre point control nor a frame resolves it, and a
//! block of the contour of a multi-pass turning cycle (which the control runs inside the
//! cycle, not where it stands).

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt::Write as _;
use std::ops::Range;
use std::rc::Rc;

use crate::code_entry::{self, CodeEntries};
use crate::corner;
use crate::cycles::{self, Hole};
use crate::data_entry;
use crate::decimal::{Context, Decimal};
use crate::json::Json;
use crate::lex::{self, CompiledProfile, Kind, LineState, Token};
use crate::modal::{self, py_str, Rotary};
use crate::path::{self, Event, Positions, Step};
use crate::run;
use crate::walker::{hole_event, Call, PathWalker};

/// The linear axes a segment has, in this order.
const LINEAR: [&str; 3] = ["X", "Y", "Z"];
/// The rotary axes a tool vector is computed from, in this order.
const ROTARY: [&str; 3] = ["A", "B", "C"];

/// `seg.kind`.
pub const KIND_RAPID: u8 = 0;
pub const KIND_FEED: u8 = 1;
pub const KIND_CW: u8 = 2;
pub const KIND_CCW: u8 = 3;

/// `seg.flags`: a move of an expanded drilling cycle or of a single pass.
pub const FLAG_CYCLE: u8 = 1;
/// `seg.flags`: made while a rotary axis that turns the linear axes stands turned (or at an
/// angle that is not known) and no tool centre point control or frame resolves it: drawn as
/// programmed.
pub const FLAG_ROTARY: u8 = 2;
/// `seg.flags`: a block of the contour of a multi-pass cycle (Fanuc `G71`-`G73` ns..nf, the
/// Okuma LAP contour): drawn where it stands, though the control runs it inside the cycle.
pub const FLAG_CONTOUR: u8 = 4;

/// The most lines the walk runs in calls. A line in a call costs as much as one written out, and
/// a short program can ask for any number of them.
const MOST_FOLLOWED: usize = 300_000;

/// `pt.vecSource`.
pub const VEC_NONE: u8 = 0;
pub const VEC_PLANE: u8 = 1;
pub const VEC_WRITTEN: u8 = 2;
pub const VEC_ANGLES: u8 = 3;

fn d28_mul(a: &Decimal, b: &Decimal) -> Decimal {
    a.mul(b, Context::DEFAULT)
}

fn d28_div(a: &Decimal, b: &Decimal) -> Decimal {
    a.div(b, Context::DEFAULT).unwrap_or_else(Decimal::zero)
}

fn index_of(axis: &str) -> Option<usize> {
    LINEAR.iter().position(|known| *known == axis)
}

/// X, Y and Z of a table of positions, as column values.
fn xyz(positions: &Positions) -> [Option<Decimal>; 3] {
    [
        path::position(positions, "X").cloned(),
        path::position(positions, "Y").cloned(),
        path::position(positions, "Z").cloned(),
    ]
}

/// `X`, `X and Y`, `X, Y and Z`.
fn and_list(items: &[&str]) -> String {
    match items {
        [] => String::new(),
        [one] => one.to_string(),
        [rest @ .., last] => format!("{} and {}", rest.join(", "), last),
    }
}

fn d28_add(a: &Decimal, b: &Decimal) -> Decimal {
    a.add(b, Context::DEFAULT)
}

// ---------------------------------------------------------------------------
// The tool vector
// ---------------------------------------------------------------------------

/// The tool direction seen from the workpiece, computed from the positions of the rotary
/// axes: `v = Rz(-C) · Ry(-B) · Rx(-A) · t`, angles in degrees, `t` the tool axis of the
/// working plane (`G17`: +Z).
///
/// **An assumption, to be verified for each machine.** It holds for a table-table machine
/// whose rotary axes turn the workpiece, A about X, B about Y and C about Z, each positive by
/// the right-hand rule, with the tool fixed along `t`: turning the table by the angles turns
/// the workpiece, so the tool seen from the workpiece is turned back by the same angles in
/// the opposite order. It does not hold for a machine that tilts the head (head-head or
/// head-table), for an axis whose positive direction is mirrored, or for a machine whose
/// rotary axes are not A, B, C about X, Y, Z. The result is marked `vecSource` 3 and the note
/// `vector-from-angles` says so.
pub fn tool_vector_from_angles(t: [f64; 3], a: f64, b: f64, c: f64) -> [f64; 3] {
    let rx = |v: [f64; 3], deg: f64| {
        let (s, c) = deg.to_radians().sin_cos();
        [v[0], c * v[1] - s * v[2], s * v[1] + c * v[2]]
    };
    let ry = |v: [f64; 3], deg: f64| {
        let (s, c) = deg.to_radians().sin_cos();
        [c * v[0] + s * v[2], v[1], -s * v[0] + c * v[2]]
    };
    let rz = |v: [f64; 3], deg: f64| {
        let (s, c) = deg.to_radians().sin_cos();
        [c * v[0] - s * v[1], s * v[0] + c * v[1], v[2]]
    };
    rz(ry(rx(t, -a), -b), -c)
}

/// The tool axis of a working plane: the normal pointing from the tool tip to the spindle.
fn plane_tool_axis(plane: &str) -> Option<[f64; 3]> {
    match plane {
        "XY" => Some([0.0, 0.0, 1.0]),
        "ZX" => Some([0.0, 1.0, 0.0]),
        "YZ" => Some([1.0, 0.0, 0.0]),
        _ => None,
    }
}

/// What a block writes as its tool vector.
enum WrittenVector {
    None,
    Vector([f64; 3]),
    Unclear(String),
}

/// A vector of three words, all literal numbers, of non-zero length, made a unit vector.
fn vector_of(step: &Step, names: [&str; 3]) -> WrittenVector {
    let found: Vec<Option<&Token>> = names.iter().map(|name| step.word(name)).collect();
    if found.iter().all(Option::is_none) {
        return WrittenVector::None;
    }
    if found.iter().any(Option::is_none) {
        return WrittenVector::Unclear(format!(
            "{} {} {} are not all written: the tool vector is not known",
            names[0], names[1], names[2]
        ));
    }
    let mut v = [0.0f64; 3];
    for (i, token) in found.iter().enumerate() {
        let token = token.expect("checked above");
        match path::literal_of(token) {
            (Some(literal), None) => v[i] = lex::decimal_of(&literal).to_f64(),
            _ => {
                return WrittenVector::Unclear(format!(
                    "{} is a variable or an expression: the tool vector is not known",
                    lex::py_strip(&token.text)
                ))
            }
        }
    }
    let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if !length.is_finite() || length == 0.0 {
        return WrittenVector::Unclear("a tool vector of length 0".to_string());
    }
    WrittenVector::Vector([v[0] / length, v[1] / length, v[2] / length])
}

// ---------------------------------------------------------------------------
// The result
// ---------------------------------------------------------------------------

struct ArcOut {
    seg: usize,
    plane: &'static str,
    centre: (f64, f64),
    full: bool,
    turns: i64,
}

#[derive(Default)]
struct Out {
    seg_line: Vec<i64>,
    seg_from_line: Vec<i64>,
    seg_kind: Vec<u8>,
    seg_flags: Vec<u8>,
    seg_tool: Vec<i64>,
    seg_channel: Vec<i64>,
    /// x, y, z per segment, geometric; NaN for null.
    seg_from: Vec<f64>,
    seg_to: Vec<f64>,
    arcs: Vec<ArcOut>,
    pt_line: Vec<i64>,
    pt_at: Vec<f64>,
    pt_vec: Vec<f64>,
    pt_source: Vec<u8>,
    not_drawn: Vec<(i64, &'static str, String)>,
    tools: Vec<String>,
    tool_index: HashMap<String, usize>,
    offsets: BTreeSet<String>,
    units: Option<String>,
    units_switched: bool,
    vector_from_angles: bool,
    tool_axis_unknown: bool,
    pass_runout: bool,
    /// The lines run in calls ([`MOST_FOLLOWED`]).
    followed_lines: usize,
}

impl Out {
    fn tool_id(&mut self, word: &str) -> i64 {
        if let Some(found) = self.tool_index.get(word) {
            return *found as i64;
        }
        self.tools.push(word.to_string());
        self.tool_index
            .insert(word.to_string(), self.tools.len() - 1);
        (self.tools.len() - 1) as i64
    }
}

/// Where a walker's values start in the result, so that they can be brought into the unit of
/// the result when its tracker reported in the other one.
struct Marks {
    seg: usize,
    arcs: usize,
    pt: usize,
    rows: usize,
}

/// What the calls the walk followed gave.
#[derive(Default)]
struct Followed {
    /// The lines of the programs they ran.
    lines: HashSet<i64>,
    /// Where in the result their segments, points and rows are.
    seg: Vec<Range<usize>>,
    pt: Vec<Range<usize>>,
    rows: Vec<Range<usize>>,
    /// Their rows, once per line and reason however often a program is called.
    listed: HashSet<(i64, &'static str)>,
}

/// Which of the entries from `start` on stay, given the line of each: those a call gave, and
/// those of a line that no call ran.
fn kept(lines: &[i64], start: usize, ran: &HashSet<i64>, calls: &[Range<usize>]) -> Vec<bool> {
    let mut keep: Vec<bool> = lines[start..].iter().map(|l| !ran.contains(l)).collect();
    for call in calls {
        keep[call.start - start..call.end - start].fill(true);
    }
    keep
}

/// Drops the entries of `list` from `start` on that do not stay; each has `width` values.
fn drop_rest<T>(list: &mut Vec<T>, start: usize, width: usize, keep: &[bool]) {
    let mut at = 0;
    list.retain(|_| {
        let index = at / width;
        at += 1;
        index < start || keep[index - start]
    });
}

// ---------------------------------------------------------------------------
// One walk: a channel's lines (or the whole document) with a tracker of its own
// ---------------------------------------------------------------------------

struct Walk<'a, 'o> {
    walker: PathWalker<'a>,
    cp: &'a CompiledProfile,
    out: &'o mut Out,
    channel: i64,
    state: Option<LineState>,
    lathe: bool,
    rapid_word: Option<String>,
    /// The profile's rotary axes among A, B and C, in that order.
    abc: Vec<&'static str>,
    /// Where a drilling cycle left an axis the tracker forgets (column values).
    held: [Option<Decimal>; 3],
    /// The axes not known after the contour of a multi-pass cycle, until a block writes them.
    lost: [bool; 3],
    lose_after: bool,
    /// The linear axes the walk has known a position of: a move drawn without one of them
    /// is listed (`axis-unknown`); an axis the program never uses is not.
    seen: [bool; 3],
    called: Option<String>,
    /// The last line that moved the tool or set its position.
    last_line: i64,
    tool: i64,
    /// The program has moved a C axis.
    c_axis: bool,
    corner_codes: Vec<&'static str>,
    contour_ahead: Option<(Decimal, Decimal)>,
    contour_end: Option<Decimal>,
    in_lap: bool,
    contour_groups: BTreeSet<String>,
    last_vector: Option<[f64; 3]>,
    /// Segments and points made while a rotary axis was still unwritten: settled at the end,
    /// when the walk knows whether that axis is written later (as the extents do it).
    pending_seg: Vec<(usize, Vec<String>)>,
    pending_pt: Vec<(usize, i64, Vec<String>)>,
    /// The reasons already listed for the line in hand.
    listed: Vec<&'static str>,
    line_now: i64,
    /// The lines of the walk with their numbers, for the programs a call runs; read at the
    /// first call.
    lines: &'o run::Group<'o>,
    read: bool,
    /// The line of the call the walk is in, and whether that call is in a contour.
    caller: Option<(i64, bool)>,
    followed: Followed,
}

impl<'a, 'o> Walk<'a, 'o> {
    fn new(
        context: &'a Json,
        cp: &'a CompiledProfile,
        entries: Rc<CodeEntries<'a>>,
        out: &'o mut Out,
        lines: &'o run::Group<'o>,
    ) -> Walk<'a, 'o> {
        // The tracker's flow says which axes a jump, a loop, a call of a label or a block
        // that can be skipped leaves uncertain (`Step::unsure`).
        let walker = PathWalker::with_entries(context, cp, entries, false);
        let profile = walker.tracker.profile;
        let lathe = modal::machine_type_of(profile) == "lathe";
        let rapid_word = match profile.get("addresses").get("rapid").as_str() {
            Some(rapid) if !rapid.is_empty() => Some(lex::normalize_code(rapid)),
            _ => None,
        };
        let abc: Vec<&'static str> = ROTARY
            .iter()
            .copied()
            .filter(|axis| walker.rotary.rotary.contains(*axis))
            .collect();
        let contour_groups = walker
            .tracker
            .codes
            .iter()
            .filter(|e| e.as_obj().is_some() && !e.get("contour").is_null())
            .filter_map(|e| e.get("group").as_str().map(str::to_string))
            .collect();
        let corner_codes = corner::CODES
            .into_iter()
            .filter(|code| walker.tracker.interp.entry(code).is_some())
            .collect();
        Walk {
            cp,
            out,
            channel: lines.index.map_or(-1, |index| index as i64),
            state: None,
            lathe,
            rapid_word,
            abc,
            held: [None, None, None],
            lost: [false; 3],
            lose_after: false,
            seen: [false; 3],
            called: None,
            last_line: 0,
            tool: -1,
            c_axis: false,
            corner_codes,
            contour_ahead: None,
            contour_end: None,
            in_lap: false,
            contour_groups,
            last_vector: None,
            pending_seg: Vec::new(),
            pending_pt: Vec::new(),
            listed: Vec::new(),
            line_now: 0,
            lines,
            read: false,
            caller: None,
            followed: Followed::default(),
            walker,
        }
    }

    /// Lists a line as not drawn, once per reason.
    fn not_drawn(&mut self, line: i64, reason: &'static str, detail: String) {
        if self.line_now != line {
            self.line_now = line;
            self.listed.clear();
        }
        if self.listed.contains(&reason) {
            return;
        }
        self.listed.push(reason);
        let detail = match self.caller {
            Some(_) if !self.followed.listed.insert((line, reason)) => return,
            Some((caller, _)) => format!("{} (in the call on line {})", detail, caller),
            None => detail,
        };
        self.out.not_drawn.push((line, reason, detail));
    }

    /// Whether the line already says why its move is not drawn (the tool vector aside).
    fn listed_now(&self, line: i64) -> bool {
        self.line_now == line && self.listed.iter().any(|reason| *reason != "vector")
    }

    // -- units ------------------------------------------------------------------

    fn block_units(&self, step: &Step) -> String {
        if let Some(units @ ("mm" | "inch")) = step.units.as_deref() {
            return units.to_string();
        }
        match self.walker.tracker.interp.units().value.as_str() {
            units @ ("mm" | "inch") => units.to_string(),
            _ => "mm".to_string(),
        }
    }

    /// A value in the block's units, in the units the tracker reports in.
    fn to_report(&self, value: &Decimal, units: &str) -> Decimal {
        match self.walker.tracker.report_units.as_deref() {
            Some(report @ ("mm" | "inch")) if report != units => {
                if units == "inch" {
                    d28_mul(value, &path::inch())
                } else {
                    d28_div(value, &path::inch())
                }
            }
            _ => value.clone(),
        }
    }

    /// A column value of linear axis `i` as a geometric f64.
    fn geo_f(&self, i: usize, value: &Decimal) -> f64 {
        let v = value.to_f64();
        if i == 0 && self.walker.tracker.axes.lathe_column {
            v / 2.0
        } else {
            v
        }
    }

    // -- one line -----------------------------------------------------------------

    /// One line of the program. A hole pattern is drawn as its holes where their order is known;
    /// any other is listed as a cycle without a description of its moves.
    fn line(&mut self, text: &str, number: i64) {
        match self.walker.pattern(text, self.state) {
            Some(pattern) if pattern.ordered => {
                for line in &pattern.lines {
                    self.block_line(line, number);
                }
            }
            _ => self.block_line(text, number),
        }
    }

    fn block_line(&mut self, text: &str, number: i64) {
        let taper_unknown = self.walker.tracker.pass_unknown.clone();
        let walked = self.walker.line(text, number, self.state.take(), true);
        self.state = Some(walked.state);
        let (step, holes, refusals) = (walked.step, walked.holes, walked.refusals);
        for offset in walked.offsets {
            self.out.offsets.insert(offset.name);
        }
        // The tool in the spindle (as the time estimate counts a change).
        let changed = if self.walker.tracker.interp.block_flags().tool_change {
            self.walker.tool_named(&step, number)
        } else {
            None
        };
        if let Some((tool, mut word)) = changed {
            // The profile's pattern may take the block number with it (`N40 T1`).
            if let Some(found) = lex::block_number_of(&word, self.cp) {
                if found.start == 0 {
                    word = lex::py_strip(&word.chars().skip(found.end).collect::<String>())
                        .to_string();
                }
            }
            let word = if word.is_empty() {
                tool.station.clone()
            } else {
                word
            };
            self.tool = self.out.tool_id(&word);
            self.last_vector = None;
        }
        // The contour of a multi-pass cycle.
        let mut flags = 0u8;
        if self.contour_line(text) || matches!(self.caller, Some((_, true))) {
            flags |= FLAG_CONTOUR;
        }
        for (entry, _, _) in &step.entries {
            match entry.get("contour").as_str() {
                Some("open") => {
                    self.in_lap = true;
                    flags |= FLAG_CONTOUR;
                }
                Some("close") => {
                    if self.in_lap {
                        self.lose_after = true;
                    }
                    self.in_lap = false;
                    flags |= FLAG_CONTOUR;
                }
                _ => {}
            }
        }
        if self.in_lap {
            flags |= FLAG_CONTOUR;
        }

        // The rotary axes: drawn as programmed while one stands turned.
        let mut unwritten: Vec<String> = Vec::new();
        if !self.walker.rotary.rotary.is_empty() {
            let (turned, open) = self.track_rotary(&step, number);
            if turned {
                flags |= FLAG_ROTARY;
            }
            unwritten = open;
        }

        let start = self.start_of(&step);
        let end = self.end_of(&step);
        for i in 0..3 {
            self.seen[i] = self.seen[i] || start[i].is_some() || end[i].is_some();
        }
        self.block(
            &step, number, &holes, &refusals, &start, &end, flags, &unwritten,
        );
        self.corner(&step, number);

        let call = self.call(&step, number);
        if matches!(call, Call::Follow(_)) && step.reads.is_empty() {
            // The holes a cycle in force makes in the called program are drawn there: the
            // refusal of the block that calls it says nothing.
            while matches!(self.out.not_drawn.last(), Some((line, "cycle", _)) if *line == number) {
                self.out.not_drawn.pop();
            }
        }
        if let Call::Lost(call) = &call {
            let why = if self.out.followed_lines < MOST_FOLLOWED {
                "the called program is not followed"
            } else {
                "the calls above it run more lines than the Backplot follows"
            };
            self.not_drawn(
                number,
                "called-program",
                format!(
                    "{}: {}; the positions after it are not known until a block writes them",
                    call, why
                ),
            );
            self.held = [None, None, None];
        } else if step
            .entries
            .iter()
            .any(|(entry, _, _)| entry.get("flow").as_str() == Some("label"))
        {
            // A label is where a jump or a call goes: the tool comes there from elsewhere
            // too (a subprogram after the program's end is reached only so), so the straight
            // walk does not know where it stands.
            self.walker
                .tracker
                .forget_all(&format!("label (line {})", number));
            self.held = [None, None, None];
        } else {
            let ran = self.runs_cycle(&step) || !refusals.is_empty();
            self.update_held(&step, &holes, ran, !refusals.is_empty());
        }

        // The line that set the position.
        if !holes.is_empty() || (0..3).any(|i| end[i].is_some() && end[i] != start[i]) {
            self.last_line = number;
        }
        // (`X` of a dwell, `G4 X1.`, is no position.)
        let moves = matches!(step.kind, "move" | "frame");
        for read in &step.reads {
            if moves && read.incremental == Some(false) && read.value.is_some() {
                if let Some(i) = index_of(&read.axis) {
                    self.lost[i] = false;
                }
            }
        }
        if self.lose_after {
            self.lose_after = false;
            self.lost = [true; 3];
            self.held = [None, None, None];
        }
        if self.walker.tracker.called != self.called {
            self.called = self.walker.tracker.called.clone();
        }
        if let Call::Follow(body) = call {
            let before = self.stands();
            // The called program is read, so the taper it leaves for the passes is known.
            self.walker.tracker.pass_unknown = taper_unknown;
            self.follow(&body, number, flags & FLAG_CONTOUR != 0);
            // Where a call that can be skipped (`/M98 P2000`) leaves the tool, it may not stand.
            if step.tokens.iter().any(|token| token.kind == Kind::Skip) {
                let after = self.stands();
                for i in 0..3 {
                    self.lost[i] |= before[i] != after[i];
                }
            }
        }
    }

    /// Where the tool stands (column values).
    fn stands(&self) -> [Option<Decimal>; 3] {
        let mut at = xyz(&self.walker.tracker.pos);
        for (value, held) in at.iter_mut().zip(&self.held) {
            *value = value.take().or_else(|| held.clone());
        }
        at
    }

    /// The call of the block. The programs of the walk are read at the first block that may run
    /// one of them; a program that a followed call runs calls none itself ([`PathWalker::call`]).
    fn call(&mut self, step: &Step<'a>, number: i64) -> Call {
        let entries = &self.walker.tracker.entries;
        let mut follow = self.caller.is_none()
            && self.out.followed_lines < MOST_FOLLOWED
            && step.entries.iter().any(|(e, _, _)| entries.of(e).calls());
        if follow && !self.read {
            self.read = true;
            // The lines of other channels stay out, and the numbers those of the document.
            if let (Some(&first), Some(&last)) =
                (self.lines.numbers.first(), self.lines.numbers.last())
            {
                let mut program = vec![String::new(); (last - first + 1) as usize];
                for (&number, &text) in self.lines.numbers.iter().zip(&self.lines.lines) {
                    program[(number - first) as usize] =
                        text.strip_suffix('\r').unwrap_or(text).to_string();
                }
                self.walker.read_programs(&program, first);
            }
        }
        follow &= self.read;
        self.walker.call(step, number, follow)
    }

    /// Walks the lines of a called program from where the caller stands. What belongs to the
    /// text of the caller (its line state, the contour it is in) is put aside.
    fn follow(&mut self, body: &[(i64, String)], number: i64, contour: bool) {
        let starts = (
            self.out.seg_line.len(),
            self.out.pt_line.len(),
            self.out.not_drawn.len(),
        );
        self.out.followed_lines += body.len();
        self.followed
            .lines
            .extend(body.iter().map(|(line, _)| *line));
        let state = self.state.take();
        let ahead = self.contour_ahead.take();
        let end = self.contour_end.take();
        let in_lap = std::mem::replace(&mut self.in_lap, false);
        self.caller = Some((number, contour));
        for (line, text) in body {
            self.line(text, *line);
        }
        self.caller = None;
        self.in_lap = in_lap;
        self.contour_end = end;
        self.contour_ahead = ahead;
        self.state = state;
        self.followed.seg.push(starts.0..self.out.seg_line.len());
        self.followed.pt.push(starts.1..self.out.pt_line.len());
        self.followed.rows.push(starts.2..self.out.not_drawn.len());
    }

    /// Whether the block runs a cycle. The interpreter makes a threading move (`G32`, `G33`)
    /// and a threading pass (`G92`) the block's cycle too (its rule 3: a move whose feed is a
    /// lead); those are codes of the motion group, drawn as the moves they are.
    fn runs_cycle(&self, step: &Step) -> bool {
        let code = match step.cycle.as_deref().filter(|code| !code.is_empty()) {
            Some(code) => code,
            None => return false,
        };
        !self
            .walker
            .tracker
            .interp
            .entry(code)
            .is_some_and(|entry| entry.get("group").as_str() == Some("motion"))
    }

    /// Where the tool stands before the block: the tracker's position, the level a cycle left,
    /// nothing for an axis lost after a cycle's contour.
    fn start_of(&self, step: &Step) -> [Option<Decimal>; 3] {
        let mut out = xyz(&step.before);
        for i in 0..3 {
            if out[i].is_none() {
                out[i] = self.held[i].clone();
            }
            // Lost after a cycle's contour, or reached from elsewhere too (a label a jump or a
            // call goes to, a block that can be skipped): the straight walk cannot tell.
            if self.lost[i] || step.unsure.contains(LINEAR[i]) {
                out[i] = None;
            }
        }
        out
    }

    /// Where the block leaves the tool.
    fn end_of(&self, step: &Step) -> [Option<Decimal>; 3] {
        let mut out = xyz(&step.after);
        for i in 0..3 {
            let written = step.reads.iter().any(|r| r.axis == LINEAR[i]);
            if out[i].is_none() && !written {
                out[i] = self.held[i].clone();
            }
            if (self.lost[i] || step.unsure.contains(LINEAR[i]))
                && !step.reads.iter().any(|r| {
                    r.axis == LINEAR[i] && r.incremental == Some(false) && r.value.is_some()
                })
            {
                out[i] = None;
            }
        }
        out
    }

    /// `update_held` of the time estimate: what a drilling cycle leaves where the tracker
    /// forgets the axis.
    fn update_held(&mut self, step: &Step<'a>, holes: &[Hole], ran: bool, refused: bool) {
        if self.walker.tracker.called != self.called {
            self.held = [None, None, None];
            return;
        }
        let after = xyz(&step.after);
        if let Some(last) = holes.last() {
            let units = self.block_units(step);
            let mut held = [None, None, None];
            for (axis, value) in last.end.iter() {
                if let Some(i) = index_of(axis) {
                    if after[i].is_none() {
                        held[i] = Some(self.to_report(value, &units));
                    }
                }
            }
            self.held = held;
            return;
        }
        if ran && !refused {
            let before = xyz(&step.before);
            let mut held = [None, None, None];
            for i in 0..3 {
                if after[i].is_none() {
                    held[i] = before[i].clone().or_else(|| self.held[i].clone());
                }
            }
            self.held = held;
            return;
        }
        if ran {
            self.held = [None, None, None];
            return;
        }
        if self.held.iter().all(Option::is_none) {
            return;
        }
        if step.kind == "machine"
            || step
                .entries
                .iter()
                .any(|(entry, _, _)| self.walker.tracker.entries.of(entry).words_are_data)
        {
            self.held = [None, None, None];
            return;
        }
        for i in 0..3 {
            if after[i].is_some() || step.reads.iter().any(|r| r.axis == LINEAR[i]) {
                self.held[i] = None;
            }
        }
    }

    // -- the rotary axes ------------------------------------------------------------

    /// Feeds the block's rotary words to the walker, and answers whether a linear axis stands
    /// turned, and the rotary axes still unwritten.
    fn track_rotary(&mut self, step: &Step<'a>, line: i64) -> (bool, Vec<String>) {
        let turn = self.walker.turn(step, line);
        if turn.written {
            // A rotary word turns the tool: a vector written before no longer holds.
            self.last_vector = None;
        }
        if turn.resolved {
            return (false, Vec::new());
        }
        let mut turned = false;
        let mut open: BTreeSet<String> = BTreeSet::new();
        for axis in LINEAR {
            let (t, u) = self.walker.blocking(axis, &turn);
            turned = turned || !t.is_empty();
            open.extend(u);
        }
        (turned, open.into_iter().collect())
    }

    /// The tool vector at a point of the block: (vector, source), and the rotary axes still
    /// unwritten that it took as zero.
    fn vector(
        &mut self,
        step: &Step<'a>,
        line: i64,
        unclear: bool,
    ) -> (Option<[f64; 3]>, u8, Vec<String>) {
        if self.lathe || unclear {
            return (None, VEC_NONE, Vec::new());
        }
        if let Some(v) = self.last_vector {
            return (Some(v), VEC_WRITTEN, Vec::new());
        }
        let t = match plane_tool_axis(self.walker.tracker.interp.plane()) {
            Some(t) => t,
            None => {
                self.out.tool_axis_unknown = true;
                return (None, VEC_NONE, Vec::new());
            }
        };
        let mut angles = [0.0f64; 3];
        let mut open: Vec<String> = Vec::new();
        for axis in self.abc.clone() {
            let slot = ROTARY.iter().position(|a| *a == axis).expect("A, B or C");
            match path::position(&step.after, axis) {
                Some(value) => angles[slot] = value.to_f64(),
                None => {
                    let state = self.walker.rotary.state.get(axis);
                    if state == Some(&Rotary::Unwritten) {
                        open.push(axis.to_string());
                    } else if state != Some(&Rotary::Zero) {
                        // (At zero, the machine's own zero included: `G53 C0`, `M91 C+0`.)
                        self.not_drawn(
                            line,
                            "vector",
                            format!(
                                "the position of {} is not known, so the tool vector is not known",
                                axis
                            ),
                        );
                        return (None, VEC_NONE, Vec::new());
                    }
                }
            }
        }
        if angles.iter().all(|a| *a == 0.0) {
            return (Some(t), VEC_PLANE, open);
        }
        self.out.vector_from_angles = true;
        (
            Some(tool_vector_from_angles(t, angles[0], angles[1], angles[2])),
            VEC_ANGLES,
            open,
        )
    }

    /// The tool vector the block writes (Sinumerik `A3= B3= C3=`, Klartext `TX TY TZ`, the
    /// `I J K` of a tool centre point control by direction such as Fanuc `G43.5`). Answers
    /// whether the block's vector is unclear.
    fn read_written_vector(&mut self, step: &Step<'a>, line: i64, arc: bool) -> bool {
        let mut found = vector_of(step, ["A3", "B3", "C3"]);
        if matches!(found, WrittenVector::None) {
            found = vector_of(step, ["TX", "TY", "TZ"]);
        }
        if matches!(found, WrittenVector::None) {
            let by_direction = self.walker.tracker.interp.tcp().is_some_and(|tcp| {
                self.walker
                    .tracker
                    .interp
                    .entry(&tcp.code)
                    .is_some_and(|entry| {
                        let params: Vec<String> = run::entry_params(Some(entry))
                            .iter()
                            .map(|p| py_str(p.get("address")).to_uppercase())
                            .collect();
                        ["I", "J", "K"]
                            .iter()
                            .all(|word| params.iter().any(|p| p == word))
                    })
            });
            if by_direction {
                found = vector_of(step, ["I", "J", "K"]);
                if arc && !matches!(found, WrittenVector::None) {
                    found = WrittenVector::Unclear(
                        "I, J, K in an arc while tool centre point control by direction is on: \
                         a tool vector or an arc centre is not certain"
                            .to_string(),
                    );
                }
            }
        }
        match found {
            WrittenVector::None => false,
            WrittenVector::Vector(v) => {
                self.last_vector = Some(v);
                false
            }
            WrittenVector::Unclear(detail) => {
                self.last_vector = None;
                self.not_drawn(line, "vector", detail);
                true
            }
        }
    }

    // -- one block ------------------------------------------------------------------

    #[allow(clippy::too_many_arguments)]
    fn block(
        &mut self,
        step: &Step<'a>,
        number: i64,
        holes: &[Hole],
        refusals: &[cycles::CycleRefusal],
        start: &[Option<Decimal>; 3],
        end: &[Option<Decimal>; 3],
        flags: u8,
        unwritten: &[String],
    ) {
        let entries: Vec<&'a Json> = step.entries.iter().map(|(e, _, _)| *e).collect();
        let motion = self.walker.tracker.pass_motion(&entries);
        let arc_motion = motion.is_some_and(|m| {
            self.walker.tracker.entries.of(m).sets.get("path").as_str() == Some("arc")
        });
        let unclear = self.read_written_vector(step, number, step.arc.is_some() || arc_motion);

        if step.kind == "machine" {
            let away = step
                .entries
                .iter()
                .find(|(e, _, _)| modal::axis_words_of(e) == Some("machine"));
            let code = away.map(|(_, code, _)| code.clone()).unwrap_or_default();
            if away.is_some_and(|(e, _, _)| code_entry::measured_point_of(e)) {
                self.not_drawn(
                    number,
                    "measured-position",
                    format!(
                        "{}: a move to a point counted from a measured position; not drawn, and the position after it is not known",
                        code
                    ),
                );
                return;
            }
            self.not_drawn(
                number,
                "machine-position",
                format!(
                    "{}: a move in machine coordinates; not drawn, and the position after it is not known",
                    code
                ),
            );
            return;
        }
        if step.kind == "multi-pass" {
            if let Some(found) = self.roughing_contour(step, &entries) {
                self.contour_ahead = Some(found);
            }
            let code = step
                .cycle
                .clone()
                .filter(|c| !c.is_empty())
                .or_else(|| {
                    entries
                        .iter()
                        .find(|e| {
                            self.walker.tracker.entries.of(e).sets.get("cycle").as_str()
                                == Some("start")
                        })
                        .map(|e| py_str(e.get("code")))
                })
                .unwrap_or_default();
            self.not_drawn(
                number,
                "multi-pass",
                format!(
                    "{}: the control computes the passes of this cycle; they are not drawn",
                    code
                ),
            );
            return;
        }
        // What the tracker could not tell about the block's linear axes.
        let mut tracker_unknown = false;
        for event in &step.events {
            if let Event::Unknown(unknown) = event {
                if unknown.kind == "data" {
                    continue;
                }
                if !holes.is_empty() && hole_event(event) {
                    continue;
                }
                let linear =
                    unknown.axes.is_empty() || unknown.axes.iter().any(|a| index_of(a).is_some());
                if !linear {
                    continue;
                }
                let detail = if unknown.key == path::TURNS_UNREAD {
                    "an arc gEdit cannot compute (its number of turns, TURN, is a variable)"
                        .to_string()
                } else if unknown.key == path::COUNT_UNREAD {
                    "an arc gEdit cannot compute (a word of the block counts its turns or \
                     repeats it)"
                        .to_string()
                } else if let Some(detail) = self.taper_unknown(&unknown.detail) {
                    detail
                } else if unknown.detail.is_empty() {
                    unknown.kind.to_string()
                } else {
                    unknown.detail.clone()
                };
                self.not_drawn(number, unknown.kind, detail);
                tracker_unknown = true;
            }
        }
        // The Okuma LAP call: its passes run inside the control.
        if let Some(code) = step
            .entries
            .iter()
            .find(|(e, _, _)| {
                e.get("contour").is_null()
                    && e.get("group")
                        .as_str()
                        .is_some_and(|g| self.contour_groups.contains(g))
            })
            .map(|(_, code, _)| code.clone())
        {
            self.not_drawn(
                number,
                "multi-pass",
                format!(
                    "{}: the control computes the passes of this cycle; they are not drawn",
                    code
                ),
            );
            return;
        }
        if !holes.is_empty() {
            let keep_block =
                cycles::last_read(&self.walker.tracker).is_some_and(|read| read.keep_block);
            let mut cur = start.clone();
            if keep_block && step.kind == "move" {
                // The block's own move runs first (a positioning block under `M99`, `M89`,
                // `MCALL`); an axis it does not write stays where it was (the tracker
                // forgets the tool axis for the cycle that follows).
                let moved = Self::moved(step);
                let own: [Option<Decimal>; 3] = std::array::from_fn(|i| {
                    if moved[i] {
                        end[i].clone()
                    } else {
                        start[i].clone()
                    }
                });
                self.draw_move(step, number, start, &own, flags, unwritten, motion, unclear);
                cur = own;
            }
            self.draw_holes(step, number, holes, cur, flags, unwritten, unclear);
            return;
        }
        if !refusals.is_empty() {
            let first = refusals
                .iter()
                .min_by_key(|r| cycles::reason_place(&r.reason).unwrap_or(999))
                .expect("a refusal");
            let mut detail = cycles::reason_text(&first.reason)
                .map(str::to_string)
                .unwrap_or_else(|| first.reason.clone());
            if !first.detail.is_empty() {
                detail.push_str(&format!(" ({})", first.detail));
            }
            let name = step
                .cycle
                .clone()
                .filter(|c| !c.is_empty())
                .unwrap_or_else(|| first.written.clone());
            self.not_drawn(number, "cycle", format!("{}: {}", name, detail));
            return;
        }
        if self.runs_cycle(step) {
            if !self.walker.holes_on() {
                let code = step.cycle.clone().unwrap_or_default();
                let why = if self.lathe {
                    "cycles are drawn as their moves on milling programs only (drilling cycles)"
                } else {
                    "gEdit has no description of how this cycle moves"
                };
                self.not_drawn(number, "cycle", format!("{}: {}", code, why));
            }
            // A cycle block that drills nothing (a definition) moves nothing.
            return;
        }
        // A single pass (`G90`, `G92`, `G94`): a block that moves runs it, and so does one that
        // writes only a length of it (`R-1.`).
        if let Some(pass) = motion.filter(|m| {
            self.walker.tracker.entries.of(m).sets.get("path").as_str() == Some("cycle")
        }) {
            // (A pass the tracker could not resolve is listed above with its reason.)
            let runs =
                step.kind == "move" || (step.kind == "none" && self.writes_pass_length(step, pass));
            if runs && !tracker_unknown {
                self.draw_pass(step, number, pass, start, flags, unwritten, unclear);
            }
            return;
        }
        if step.kind != "move" {
            return;
        }
        self.draw_move(step, number, start, end, flags, unwritten, motion, unclear);
    }

    /// A pass without `R` where the taper of the passes above is not known: what to write.
    fn taper_unknown(&self, detail: &str) -> Option<String> {
        let place = detail.strip_prefix("the taper start of ")?;
        let taper = self.walker.tracker.pass_taper("R")?;
        (taper.why == Some("unknown")).then(|| {
            format!(
                "{}: the taper R of the pass is not known after {}; write R in the block (R0. for no taper)",
                place.split(" (line").next().unwrap_or(place),
                taper.word
            )
        })
    }

    /// Lists a rounding or a chamfer the block writes: its moves are drawn to the corner.
    fn corner(&mut self, step: &Step<'a>, number: i64) {
        let entries: Vec<&'a Json> = step.entries.iter().map(|(e, _, _)| *e).collect();
        let motion = self.walker.tracker.pass_motion(&entries);
        let sets = motion.map(|m| self.walker.tracker.entries.of(m).sets);
        let block = corner::Block {
            step,
            motion,
            feed: sets.is_some_and(|sets| sets.text("motion") == Some("feed")),
            straight: sets.is_some_and(|sets| sets.get("path").is_null()),
            lathe: self.lathe,
            runs_cycle: self.runs_cycle(step),
            c_axis: self.c_axis,
            in_frame: self.walker.tracker.interp.frame().is_some(),
            codes: &self.corner_codes,
        };
        match corner::left_out(&block) {
            Some(detail) => self.not_drawn(number, "corner", detail),
            None => {
                self.c_axis = self.c_axis || step.reads.iter().any(|read| read.axis == "C");
            }
        }
    }

    /// Whether the block writes a length of the single pass `pass` (its taper `R`).
    fn writes_pass_length(&self, step: &Step, pass: &Json) -> bool {
        let lengths = self.walker.tracker.pass_lengths_of(Some(pass));
        step.tokens.iter().any(|token| {
            token.kind == Kind::Word
                && token
                    .address
                    .as_deref()
                    .is_some_and(|address| lengths.contains_key(&address.to_uppercase()))
                && !token.value_text.as_deref().unwrap_or("").is_empty()
        })
    }

    /// A block of a single-pass cycle, as the four moves it stands for. The pass feeds in
    /// along the axis its taper `R` lies along (the code database's `lengthAlong`, as the
    /// tracker reads it: X for a turning or threading pass, Z for a facing pass) and cuts
    /// along the other one:
    ///
    /// 1. rapid along the infeed axis to the pass end there, moved by the taper;
    /// 2. feed to the pass end (both axes: tapered when the taper is not 0);
    /// 3. back along the infeed axis to the start there: a feed move, a rapid one for a
    ///    threading pass (a code whose feed is a lead, `pitchFeed`);
    /// 4. rapid along the cut axis back to the start.
    ///
    /// The kinds of moves 1, 3 and 4 are the FANUC single-pass cycles' (the operator's
    /// manual's figures: turning and facing R F F R, threading R F R R); neither the code
    /// database nor the time estimate (which does not time these passes) says them. The
    /// pass end comes from the tracker (`pass_end`: the X and Z the pass blocks wrote, kept
    /// from block to block) and the taper from `pass_taper`. The run-out (the chamfer) at
    /// the end of a threading pass is a machine parameter: not drawn, and noted
    /// (`pass-runout`).
    #[allow(clippy::too_many_arguments)]
    fn draw_pass(
        &mut self,
        step: &Step<'a>,
        number: i64,
        pass: &Json,
        start: &[Option<Decimal>; 3],
        flags: u8,
        unwritten: &[String],
        unclear: bool,
    ) {
        let code = py_str(pass.get("code"));
        let lengths = self.walker.tracker.pass_lengths_of(Some(pass));
        let (infeed, cut) = match lengths.get("R").and_then(|along| index_of(along)) {
            Some(0) => (0, 2),
            Some(2) => (2, 0),
            _ => {
                self.not_drawn(
                    number,
                    "cycle",
                    format!(
                        "{}: the code database gives this pass no taper R along X or Z, so gEdit does not know along which axis it cuts",
                        code
                    ),
                );
                return;
            }
        };
        let end_infeed = self.walker.tracker.pass_end.get(LINEAR[infeed]).cloned();
        let end_cut = self.walker.tracker.pass_end.get(LINEAR[cut]).cloned();
        let ends: Vec<&str> = [(infeed, &end_infeed), (cut, &end_cut)]
            .into_iter()
            .filter(|(_, end)| end.is_none())
            .map(|(i, _)| LINEAR[i])
            .collect();
        let (Some(end_infeed), Some(end_cut)) = (end_infeed, end_cut) else {
            self.not_drawn(
                number,
                "cycle",
                format!(
                    "{}: where the pass ends along {} is not known (no pass block since the axis last moved writes it)",
                    code,
                    and_list(&ends)
                ),
            );
            return;
        };
        let starts: Vec<&str> = [infeed, cut]
            .into_iter()
            .filter(|i| start[*i].is_none())
            .map(|i| LINEAR[i])
            .collect();
        let (Some(s_infeed), Some(s_cut)) = (start[infeed].clone(), start[cut].clone()) else {
            self.not_drawn(
                number,
                "start-unknown",
                format!(
                    "where {} {} is not known, so neither is where the pass starts and returns to",
                    and_list(&starts),
                    if starts.len() == 1 { "stands" } else { "stand" }
                ),
            );
            return;
        };
        let taper = match self.walker.tracker.pass_taper("R") {
            None => Decimal::zero(),
            Some(found) => match &found.value {
                Some(value) => self.walker.tracker.axes.col(LINEAR[infeed], value),
                None => {
                    self.not_drawn(
                        number,
                        "cycle",
                        format!("{}: the taper R is not known ({})", code, found.word),
                    );
                    return;
                }
            },
        };
        let at = |infeed_value: &Decimal, cut_value: &Decimal| {
            let mut point = start.clone();
            point[infeed] = Some(infeed_value.clone());
            point[cut] = Some(cut_value.clone());
            point
        };
        let thread = self.walker.tracker.entries.of(pass).pitch_feed;
        let corners = [
            (KIND_RAPID, at(&d28_add(&end_infeed, &taper), &s_cut)),
            (KIND_FEED, at(&end_infeed, &end_cut)),
            (
                if thread { KIND_RAPID } else { KIND_FEED },
                at(&s_infeed, &end_cut),
            ),
            (KIND_RAPID, at(&s_infeed, &s_cut)),
        ];
        // The programmed point: the end of the pass.
        self.point(step, number, &corners[1].1, unclear);
        let mut from = start.clone();
        let mut from_line = self.last_line;
        for (kind, to) in corners {
            if to == from {
                continue; // the pass has no way to go here (it starts at the diameter it cuts)
            }
            self.emit(
                number,
                from_line,
                kind,
                flags | FLAG_CYCLE,
                &from,
                &to,
                unwritten,
            );
            from = to;
            from_line = number;
        }
        if thread {
            self.out.pass_runout = true;
        }
        self.last_line = number;
    }

    /// The linear axes a move block moves.
    fn moved(step: &Step) -> [bool; 3] {
        let mut out = [false; 3];
        for read in &step.reads {
            if let Some(i) = index_of(&read.axis) {
                out[i] = true;
            }
        }
        if let Some(arc) = &step.arc {
            for axis in [&arc.plane.0, &arc.plane.1] {
                if let Some(i) = index_of(axis) {
                    out[i] = true;
                }
            }
            for (axis, _) in &arc.helix {
                if let Some(i) = index_of(axis) {
                    out[i] = true;
                }
            }
        }
        if let Some(polar) = &step.polar {
            for axis in [&polar.plane.0, &polar.plane.1] {
                if let Some(i) = index_of(axis) {
                    out[i] = true;
                }
            }
        }
        out
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_move(
        &mut self,
        step: &Step<'a>,
        number: i64,
        start: &[Option<Decimal>; 3],
        end: &[Option<Decimal>; 3],
        flags: u8,
        unwritten: &[String],
        motion: Option<&'a Json>,
        unclear: bool,
    ) {
        let moved = Self::moved(step);
        // The programmed point.
        if (0..3).any(|i| moved[i] && end[i].is_some()) {
            self.point(step, number, end, unclear);
        }
        let rapid = self.rapid_word.as_ref().is_some_and(|word| {
            step.entries
                .iter()
                .any(|(e, _, _)| lex::normalize_code(&py_str(e.get("code"))) == *word)
        });
        let sets = motion.map(|m| self.walker.tracker.entries.of(m).sets);
        let arc_motion = sets.is_some_and(|s| s.get("path").as_str() == Some("arc"));
        let kind = match &step.arc {
            Some(arc) => {
                if arc.direction == "cw" {
                    KIND_CW
                } else {
                    KIND_CCW
                }
            }
            None if arc_motion => {
                self.not_drawn(
                    number,
                    "arc",
                    "an arc gEdit cannot compute (its centre, radius or plane is not known)"
                        .to_string(),
                );
                return;
            }
            None if rapid => KIND_RAPID,
            None => match sets.and_then(|s| s.get("motion").as_str()) {
                Some("rapid") => KIND_RAPID,
                Some("feed") => KIND_FEED,
                _ => {
                    self.not_drawn(
                        number,
                        "motion-unknown",
                        "the motion mode (a rapid or a feed move) is not known".to_string(),
                    );
                    return;
                }
            },
        };
        let starts_unknown: Vec<&str> = (0..3)
            .filter(|i| moved[*i] && end[*i].is_some() && start[*i].is_none())
            .map(|i| LINEAR[i])
            .collect();
        if !starts_unknown.is_empty() {
            self.not_drawn(
                number,
                "start-unknown",
                format!(
                    "where {} {} is not known (the program's first move of the axis, or the first after a machine position, a call, a label or a block gEdit cannot place)",
                    and_list(&starts_unknown),
                    if starts_unknown.len() == 1 { "starts" } else { "start" }
                ),
            );
        }
        if let Some(arc) = &step.arc {
            let plane_known = [&arc.plane.0, &arc.plane.1]
                .iter()
                .all(|axis| index_of(axis).is_some_and(|i| start[i].is_some() && end[i].is_some()));
            if !plane_known {
                self.not_drawn(
                    number,
                    "start-unknown",
                    "where the arc starts is not known".to_string(),
                );
                return;
            }
        }
        // The block writes the position the tool stands at: its point is all there is to draw.
        if step.arc.is_none()
            && (0..3).all(|i| start[i] == end[i] && (!moved[i] || end[i].is_some()))
        {
            return;
        }
        let from_line = self.last_line;
        let seg = match self.emit(number, from_line, kind, flags, start, end, unwritten) {
            Some(seg) => seg,
            None => {
                if !self.listed_now(number) {
                    self.not_drawn(
                        number,
                        "start-unknown",
                        "fewer than two of X, Y and Z are known at both ends of the move"
                            .to_string(),
                    );
                }
                return;
            }
        };
        // Drawn without an axis the profile has: not in a view that needs it.
        let missing: Vec<&str> = (0..3)
            .filter(|i| self.out.seg_from[seg * 3 + i].is_nan() && self.seen[*i])
            .map(|i| LINEAR[i])
            .collect();
        if !missing.is_empty() && !self.listed_now(number) {
            self.not_drawn(
                number,
                "axis-unknown",
                format!(
                    "where {} stands is not known: the move is drawn only in views without {}",
                    and_list(&missing),
                    if missing.len() == 1 { "it" } else { "them" }
                ),
            );
        }
        if let Some(arc) = &step.arc {
            let plane = match (arc.plane.0.as_str(), arc.plane.1.as_str()) {
                ("X", "Y") => "XY",
                ("Z", "X") => "ZX",
                _ => "YZ",
            };
            let same = arc.start == arc.end;
            let mut full = arc.full && same;
            let mut turns = step
                .word(path::TURNS_WORD)
                .and_then(|token| token.value.as_ref())
                .and_then(|value| lex::decimal_of(value).to_i64())
                .unwrap_or(0)
                .max(0);
            if let Some(whole) = arc.turns {
                turns = whole - 1;
            }
            if let Some(sweep) = arc.sweep {
                let whole = (sweep.abs() / 360.0 + 1e-9).floor();
                let rest = sweep.abs() - whole * 360.0;
                if whole >= 1.0 && rest.abs() < 1e-6 {
                    full = true;
                    turns = whole as i64 - 1;
                } else {
                    full = false;
                    turns = whole as i64;
                }
            }
            self.out.arcs.push(ArcOut {
                seg,
                plane,
                centre: (arc.centre.0.to_f64(), arc.centre.1.to_f64()),
                full,
                turns,
            });
        }
    }

    fn point(&mut self, step: &Step<'a>, line: i64, at: &[Option<Decimal>; 3], unclear: bool) {
        let (vec, source, open) = self.vector(step, line, unclear);
        let index = self.out.pt_line.len();
        self.out.pt_line.push(line);
        for (i, value) in at.iter().enumerate() {
            let v = value.as_ref().map_or(f64::NAN, |v| self.geo_f(i, v));
            self.out.pt_at.push(v);
        }
        match vec {
            Some(v) => self.out.pt_vec.extend_from_slice(&v),
            None => self.out.pt_vec.extend_from_slice(&[f64::NAN; 3]),
        }
        self.out.pt_source.push(source);
        if !open.is_empty() {
            self.pending_pt.push((index, line, open));
        }
    }

    /// One segment, when at least two of X, Y, Z are known at both ends; a component known at
    /// one end only is null at both.
    #[allow(clippy::too_many_arguments)]
    fn emit(
        &mut self,
        line: i64,
        from_line: i64,
        kind: u8,
        flags: u8,
        from: &[Option<Decimal>; 3],
        to: &[Option<Decimal>; 3],
        unwritten: &[String],
    ) -> Option<usize> {
        let both: Vec<bool> = (0..3)
            .map(|i| from[i].is_some() && to[i].is_some())
            .collect();
        if both.iter().filter(|b| **b).count() < 2 {
            return None;
        }
        for i in 0..3 {
            let (a, b) = match (&from[i], &to[i]) {
                (Some(a), Some(b)) => (self.geo_f(i, a), self.geo_f(i, b)),
                _ => (f64::NAN, f64::NAN),
            };
            self.out.seg_from.push(a);
            self.out.seg_to.push(b);
        }
        let index = self.out.seg_line.len();
        self.out.seg_line.push(line);
        self.out.seg_from_line.push(from_line);
        self.out.seg_kind.push(kind);
        self.out.seg_flags.push(flags);
        self.out.seg_tool.push(self.tool);
        self.out.seg_channel.push(self.channel);
        if !unwritten.is_empty() {
            self.pending_seg.push((index, unwritten.to_vec()));
        }
        Some(index)
    }

    /// The holes of a cycle block, each as its moves: the move to the hole, the moves down
    /// and up as the cycle makes them.
    #[allow(clippy::too_many_arguments)]
    fn draw_holes(
        &mut self,
        step: &Step<'a>,
        number: i64,
        holes: &[Hole],
        mut cur: [Option<Decimal>; 3],
        flags: u8,
        unwritten: &[String],
        unclear: bool,
    ) {
        let units = self.block_units(step);
        let mut first = true;
        for hole in holes {
            cur[2] = Some(self.to_report(&hole.start, &units));
            // The programmed point: the hole's position at its depth.
            let mut at: [Option<Decimal>; 3] = [None, None, None];
            for (axis, value) in hole.position.iter() {
                if let Some(i) = index_of(axis) {
                    at[i] = Some(self.to_report(value, &units));
                }
            }
            let depth = hole.levels.get("depth").unwrap_or(&hole.start);
            at[2] = Some(self.to_report(depth, &units));
            self.point(step, number, &at, unclear);
            for mv in &hole.moves {
                let kind = match mv.kind {
                    "rapid" => KIND_RAPID,
                    "feed" => KIND_FEED,
                    // A dwell, a spindle stop or an oriented stop moves nothing.
                    _ => continue,
                };
                let mut to = cur.clone();
                for (axis, value) in mv.to.iter() {
                    if let Some(i) = index_of(axis) {
                        to[i] = Some(self.to_report(value, &units));
                    }
                }
                if to == cur {
                    continue; // a hole under the tool, or an R at the level it stands on
                }
                let from_line = if first { self.last_line } else { number };
                first = false;
                if self
                    .emit(
                        number,
                        from_line,
                        kind,
                        flags | FLAG_CYCLE,
                        &cur,
                        &to,
                        unwritten,
                    )
                    .is_none()
                {
                    self.not_drawn(
                        number,
                        "start-unknown",
                        "where the cycle starts is not known".to_string(),
                    );
                }
                cur = to;
            }
        }
    }

    // -- the contour of a multi-pass cycle ---------------------------------------------

    /// `(ns, nf)` of a multi-pass cycle block that names its contour by block numbers (the
    /// time estimate's `roughing_contour`).
    fn roughing_contour(&self, step: &Step, entries: &[&Json]) -> Option<(Decimal, Decimal)> {
        for entry in entries {
            if self
                .walker
                .tracker
                .entries
                .of(entry)
                .sets
                .get("cycle")
                .as_str()
                != Some("start")
                || modal::axis_words_of(entry) != Some("data")
            {
                continue;
            }
            let counts: Vec<(&Json, i64)> = run::entry_params(Some(entry))
                .into_iter()
                .filter(|p| p.get("unit").as_str() == Some("count"))
                .filter_map(|p| match p.get("block") {
                    Json::Int(block) => Some((p, *block)),
                    Json::Bool(flag) => Some((p, *flag as i64)),
                    _ => None,
                })
                .collect();
            let blocks: BTreeSet<i64> = counts.iter().map(|(_, block)| *block).collect();
            for block in blocks {
                let pair: Vec<String> = counts
                    .iter()
                    .filter(|(_, b)| *b == block)
                    .map(|(p, _)| py_str(p.get("address")).to_uppercase())
                    .take(2)
                    .collect();
                if pair.len() == 2 && pair.iter().all(|a| step.words.contains_key(a)) {
                    let values: Vec<Option<Decimal>> = pair
                        .iter()
                        .map(|a| {
                            step.word(a)
                                .and_then(|t| t.value.as_ref())
                                .map(lex::decimal_of)
                        })
                        .collect();
                    if values.iter().all(|v| {
                        v.as_ref()
                            .is_some_and(|v| v.is_integral() && *v > Decimal::zero())
                    }) {
                        let mut values = values.into_iter().flatten();
                        let ns = values.next().expect("two values");
                        let nf = values.next().expect("two values");
                        return Some((ns, nf));
                    }
                }
            }
        }
        None
    }

    /// Whether the line is a block of the contour of a roughing cycle (ns to nf); after nf
    /// every axis is not known until a block writes it.
    fn contour_line(&mut self, text: &str) -> bool {
        if self.contour_ahead.is_none() && self.contour_end.is_none() {
            return false;
        }
        let number =
            lex::block_number_of(text, self.cp).and_then(|found| Decimal::parse(&found.text));
        if self.contour_end.is_none() {
            let (ns, nf) = self.contour_ahead.clone().expect("a contour ahead");
            if number.as_ref() != Some(&ns) {
                return false;
            }
            self.contour_end = Some(nf);
            self.contour_ahead = None;
        }
        if number.is_some() && number == self.contour_end {
            self.contour_end = None;
            self.lose_after = true;
        }
        true
    }

    // -- the end of the walk ------------------------------------------------------------

    /// Settles what waited for the end of the walk, and brings the walker's values into the
    /// unit of the result.
    fn finish(mut self, marks: Marks) {
        let pending_seg = std::mem::take(&mut self.pending_seg);
        for (index, open) in pending_seg {
            if !self
                .walker
                .rotary
                .known_later(open.iter().map(String::as_str))
                .is_empty()
            {
                self.out.seg_flags[index] |= FLAG_ROTARY;
            }
        }
        let pending_pt = std::mem::take(&mut self.pending_pt);
        let followed = std::mem::take(&mut self.followed);
        let row_lines: Vec<i64> = self.out.not_drawn.iter().map(|row| row.0).collect();
        let keep = (!followed.lines.is_empty()).then(|| {
            let ran = &followed.lines;
            // What the tracker says once it said in the walk that goes out: a line the calls
            // neither draw nor list keeps its row.
            let shown: HashSet<i64> = [
                (&self.out.seg_line, &followed.seg),
                (&self.out.pt_line, &followed.pt),
                (&row_lines, &followed.rows),
            ]
            .into_iter()
            .flat_map(|(lines, calls)| calls.iter().flat_map(move |call| &lines[call.clone()]))
            .copied()
            .collect();
            let shown: HashSet<i64> = ran.intersection(&shown).copied().collect();
            (
                kept(&self.out.seg_line, marks.seg, ran, &followed.seg),
                kept(&self.out.pt_line, marks.pt, ran, &followed.pt),
                kept(&row_lines, marks.rows, &shown, &followed.rows),
            )
        });
        if let Some((_, _, rows)) = &keep {
            drop_rest(&mut self.out.not_drawn, marks.rows, 1, rows);
        }
        let mut listed = followed.listed;
        for (index, line, open) in pending_pt {
            if keep.as_ref().is_some_and(|k| !k.1[index - marks.pt]) {
                continue;
            }
            let later = self
                .walker
                .rotary
                .known_later(open.iter().map(String::as_str));
            if later.is_empty() {
                continue;
            }
            for k in 0..3 {
                self.out.pt_vec[index * 3 + k] = f64::NAN;
            }
            self.out.pt_source[index] = VEC_NONE;
            if followed.lines.contains(&line) && !listed.insert((line, "vector")) {
                continue;
            }
            self.out.not_drawn.push((
                line,
                "vector",
                format!(
                    "{} is written later in the program, so where it stands here is not known",
                    later.join(" and ")
                ),
            ));
        }
        if let Some((segments, points, _)) = &keep {
            self.drop_second_walk(&marks, segments, points);
        }
        if self.walker.tracker.units_switched {
            self.out.units_switched = true;
        }
        let units = self.walker.tracker.report_units.clone();
        let factor = match (&self.out.units, &units) {
            (None, Some(_)) => {
                self.out.units = units;
                None
            }
            (Some(result), Some(mine)) if result != mine => {
                self.out.units_switched = true;
                Some(if mine == "inch" { 25.4 } else { 1.0 / 25.4 })
            }
            _ => None,
        };
        if let Some(factor) = factor {
            for v in &mut self.out.seg_from[marks.seg * 3..] {
                *v *= factor;
            }
            for v in &mut self.out.seg_to[marks.seg * 3..] {
                *v *= factor;
            }
            for v in &mut self.out.pt_at[marks.pt * 3..] {
                *v *= factor;
            }
            for arc in &mut self.out.arcs[marks.arcs..] {
                arc.centre = (arc.centre.0 * factor, arc.centre.1 * factor);
            }
        }
    }
}

impl Walk<'_, '_> {
    /// Takes the segments, arcs and points out that do not stay.
    fn drop_second_walk(&mut self, marks: &Marks, segments: &[bool], points: &[bool]) {
        let out = &mut *self.out;
        // The new place of each segment, for the arcs.
        let mut next = marks.seg;
        let places: Vec<Option<usize>> = segments
            .iter()
            .map(|&stays| {
                let place = stays.then_some(next);
                next += usize::from(stays);
                place
            })
            .collect();
        let mut arc = 0;
        out.arcs.retain_mut(|found| {
            arc += 1;
            if arc <= marks.arcs {
                return true;
            }
            let place = places[found.seg - marks.seg];
            found.seg = place.unwrap_or(found.seg);
            place.is_some()
        });
        drop_rest(&mut out.seg_line, marks.seg, 1, segments);
        drop_rest(&mut out.seg_from_line, marks.seg, 1, segments);
        drop_rest(&mut out.seg_kind, marks.seg, 1, segments);
        drop_rest(&mut out.seg_flags, marks.seg, 1, segments);
        drop_rest(&mut out.seg_tool, marks.seg, 1, segments);
        drop_rest(&mut out.seg_channel, marks.seg, 1, segments);
        drop_rest(&mut out.seg_from, marks.seg, 3, segments);
        drop_rest(&mut out.seg_to, marks.seg, 3, segments);
        drop_rest(&mut out.pt_line, marks.pt, 1, points);
        drop_rest(&mut out.pt_at, marks.pt, 3, points);
        drop_rest(&mut out.pt_vec, marks.pt, 3, points);
        drop_rest(&mut out.pt_source, marks.pt, 1, points);
    }
}

// ---------------------------------------------------------------------------
// The JSON text
// ---------------------------------------------------------------------------

/// A number rounded to 6 decimals, `null` for NaN.
fn push_num(out: &mut String, value: f64) {
    if !value.is_finite() {
        out.push_str("null");
        return;
    }
    let scaled = value * 1e6;
    let rounded = if scaled.is_finite() {
        scaled.round() / 1e6
    } else {
        value
    };
    let rounded = if rounded == 0.0 { 0.0 } else { rounded };
    let _ = write!(out, "{}", rounded);
}

fn push_list<T: Copy>(out: &mut String, key: &str, items: &[T], each: impl Fn(&mut String, T)) {
    out.push('"');
    out.push_str(key);
    out.push_str("\":[");
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        each(out, *item);
    }
    out.push(']');
}

fn push_str(out: &mut String, text: &str) {
    out.push_str(&Json::from(text).dump());
}

fn render(out: &Out, machine_type: &str, lines: usize, channels: &[String]) -> String {
    let mut s = String::with_capacity(64 + out.seg_line.len() * 120 + out.pt_line.len() * 80);
    s.push_str("{\"units\":");
    match out.units.as_deref() {
        Some(units) => push_str(&mut s, units),
        None => s.push_str("null"),
    }
    s.push_str(",\"machineType\":");
    push_str(&mut s, machine_type);
    let _ = write!(s, ",\"lines\":{}", lines);
    s.push_str(",\"channels\":[");
    for (i, name) in channels.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        push_str(&mut s, name);
    }
    s.push_str("],\"tools\":[");
    for (i, name) in out.tools.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        push_str(&mut s, name);
    }
    s.push_str("],\"seg\":{");
    let int = |s: &mut String, v: i64| {
        let _ = write!(s, "{}", v);
    };
    let small = |s: &mut String, v: u8| {
        let _ = write!(s, "{}", v);
    };
    push_list(&mut s, "line", &out.seg_line, int);
    s.push(',');
    push_list(&mut s, "fromLine", &out.seg_from_line, int);
    s.push(',');
    push_list(&mut s, "kind", &out.seg_kind, small);
    s.push(',');
    push_list(&mut s, "flags", &out.seg_flags, small);
    s.push(',');
    push_list(&mut s, "tool", &out.seg_tool, int);
    s.push(',');
    push_list(&mut s, "channel", &out.seg_channel, int);
    s.push(',');
    push_list(&mut s, "from", &out.seg_from, push_num);
    s.push(',');
    push_list(&mut s, "to", &out.seg_to, push_num);
    s.push_str("},\"arcs\":[");
    for (i, arc) in out.arcs.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        let _ = write!(
            s,
            "{{\"seg\":{},\"plane\":\"{}\",\"centre\":[",
            arc.seg, arc.plane
        );
        push_num(&mut s, arc.centre.0);
        s.push(',');
        push_num(&mut s, arc.centre.1);
        let _ = write!(
            s,
            "],\"full\":{},\"turns\":{}}}",
            if arc.full { "true" } else { "false" },
            arc.turns
        );
    }
    s.push_str("],\"pt\":{");
    push_list(&mut s, "line", &out.pt_line, int);
    s.push(',');
    push_list(&mut s, "at", &out.pt_at, push_num);
    s.push(',');
    push_list(&mut s, "vec", &out.pt_vec, push_num);
    s.push(',');
    push_list(&mut s, "vecSource", &out.pt_source, small);
    s.push_str("},\"notDrawn\":[");
    for (i, (line, reason, detail)) in out.not_drawn.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        let _ = write!(s, "{{\"line\":{},\"reason\":", line);
        push_str(&mut s, reason);
        s.push_str(",\"detail\":");
        push_str(&mut s, detail);
        s.push('}');
    }
    s.push_str("],\"notes\":[");
    let mut notes: Vec<&str> = Vec::new();
    if out.offsets.len() > 1 {
        notes.push("offsets-overlaid");
    }
    if out.vector_from_angles {
        notes.push("vector-from-angles");
    }
    if out.units_switched {
        notes.push("units-switched");
    }
    if out.tool_axis_unknown {
        notes.push("tool-axis-unknown");
    }
    if out.pass_runout {
        notes.push("pass-runout");
    }
    for (i, note) in notes.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        push_str(&mut s, note);
    }
    s.push_str("]}");
    s
}

// ---------------------------------------------------------------------------
// The command
// ---------------------------------------------------------------------------

/// The channels of the document (their names) and the walks over it: one per channel of a
/// `single-file` document plus the lines outside every channel, else one over everything. The
/// whole document is drawn, whatever the context says the input is.
fn groups_of<'l>(context: &Json, body: &'l [String]) -> (Vec<String>, Vec<run::Group<'l>>) {
    let view = run::document_view(context);
    match run::channel_groups(&view, body, 1, &[]) {
        Some(groups) => (run::channel_names(context), groups),
        None => match run::own_channel(context) {
            Some(name) => {
                let mut whole = run::Group::whole(body, 1);
                whole.index = Some(0);
                (vec![name], vec![whole])
            }
            None => (
                run::channel_names(context),
                vec![run::Group::whole(body, 1)],
            ),
        },
    }
}

/// The backplot of the whole document `lines` (line `i` is document line `i + 1`) with the
/// script context `context` (its `profile`, `codes`, `machine` and `channels`), as JSON text:
///
/// ```text
/// {"units", "machineType", "lines", "channels", "tools",
///  "seg": {"line", "fromLine", "kind", "flags", "tool", "channel", "from", "to"},
///  "arcs": [{"seg", "plane", "centre", "full", "turns"}],
///  "pt": {"line", "at", "vec", "vecSource"},
///  "notDrawn": [{"line", "reason", "detail"}], "notes": [...]}
/// ```
///
/// `Err` is a refusal: no profile, a dialect whose positions are not read, a program that switches
/// to the ISO dialect, a profile that does not compile, no code database.
pub fn compute(context: &Json, lines: &[String]) -> Result<String, String> {
    let profile = run::profile_of(context).ok_or_else(|| {
        "The backplot needs a dialect profile. gEdit puts the profile of the \
                    document into the context."
            .to_string()
    })?;
    if let Some(refusal) = run::program_refusal(context, lines) {
        return Err(refusal);
    }
    let entries = run::entries_of(context);
    if entries.is_empty() {
        return Err(
            "The backplot needs the code database of this control, which tells a \
                    rapid from a feed move."
                .to_string(),
        );
    }
    let cp = lex::compile_profile(profile)
        .map_err(|error| format!("The backplot cannot use this profile: {}", error))?;
    // A trailing newline leaves one empty element that is not a line of the program.
    let body: &[String] = if lines.len() > 1 && lines[lines.len() - 1].is_empty() {
        &lines[..lines.len() - 1]
    } else {
        lines
    };
    let (names, groups) = groups_of(context, body);
    let mut out = Out::default();
    for group in &groups {
        let marks = Marks {
            seg: out.seg_line.len(),
            arcs: out.arcs.len(),
            pt: out.pt_line.len(),
            rows: out.not_drawn.len(),
        };
        let mut walker = Walk::new(context, &cp, Rc::clone(&entries), &mut out, group);
        for (&number, &text) in group.numbers.iter().zip(&group.lines) {
            let text = text.strip_suffix('\r').unwrap_or(text);
            walker.line(text, number);
        }
        walker.finish(marks);
    }
    for open in data_entry::unclosed(&cp, &[], body, Some(&[]), 1).inside {
        let detail = open.warning("drawn");
        out.not_drawn
            .push((open.line, data_entry::UNCLOSED, detail));
    }
    out.not_drawn.sort_by_key(|(line, _, _)| *line);
    Ok(render(
        &out,
        modal::machine_type_of(profile),
        body.len(),
        &names,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: [f64; 3], b: [f64; 3]) -> bool {
        (0..3).all(|i| (a[i] - b[i]).abs() < 1e-9)
    }

    #[test]
    fn the_vector_from_angles_turns_back_the_table() {
        let t = [0.0, 0.0, 1.0];
        assert!(close(tool_vector_from_angles(t, 0.0, 0.0, 0.0), t));
        // A turns the table +90 about X: the tool, seen from the workpiece, leans to +Y.
        assert!(close(
            tool_vector_from_angles(t, 90.0, 0.0, 0.0),
            [0.0, 1.0, 0.0]
        ));
        // B +90 about Y: to -X.
        assert!(close(
            tool_vector_from_angles(t, 0.0, 90.0, 0.0),
            [-1.0, 0.0, 0.0]
        ));
        // C alone does not turn a tool along Z.
        assert!(close(tool_vector_from_angles(t, 0.0, 0.0, 37.0), t));
    }

    #[test]
    fn numbers_are_rounded_to_six_decimals() {
        let mut s = String::new();
        push_num(&mut s, 12.3000000001);
        s.push(' ');
        push_num(&mut s, -0.0000001);
        s.push(' ');
        push_num(&mut s, f64::NAN);
        s.push(' ');
        push_num(&mut s, 25.0);
        assert_eq!(s, "12.3 0 null 25");
    }
}
