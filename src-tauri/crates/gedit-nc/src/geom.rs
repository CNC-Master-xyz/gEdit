//! The transform rules: what each word of a block is to a geometry transform, and how it moves
//! (`_nc_geom.py`, Phase 4 plan §6.1, AD-41 to AD-44).
//!
//! A script walks the program with [`PathTracker`] and, for each step and before the next
//! line, asks [`roles_of`], [`refusals_of`] and [`notes_of`], then [`read_word`],
//! [`transform`] and [`write_word`] for each word it changes. The facts read once per tracker
//! (Python's `_data(tracker)`) live in `tracker.ext` under [`DATA_KEY`] as a [`GeomData`]; the
//! functions taking `&mut PathTracker` create it on first use ([`ensure_data`]) and the rest
//! read it with [`data_of`]; the `*_in` forms take both explicitly.
//!
//! Where Python raises, these functions answer `Err(message)` and the command exits 1.

#![allow(clippy::too_many_arguments)]

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;

use crate::code_entry::{self, CallReading, CallSigns, Sets};
use crate::cycles;
use crate::decimal::{Context, Decimal, Rounding};
use crate::json::{float_repr, Json};
use crate::lex::{self, Kind, Token};
use crate::machine;
use crate::modal::{self, RotaryState};
use crate::path::{self, OrdMap, PathTracker, Step};
use crate::re::Regex;
use crate::thread_words;
use crate::unread;
use crate::ways;

// ---------------------------------------------------------------------------
// Tolerances and rounding (Q4-4)
// ---------------------------------------------------------------------------

/// The most the distance from an arc's centre to its start and to its end may differ after
/// rounding, by program units (`mm` 0.002, `inch` 0.0001).
pub fn arc_tolerance(units: &str) -> Option<Decimal> {
    match units {
        "mm" => Decimal::parse("0.002"),
        "inch" => Decimal::parse("0.0001"),
        _ => None,
    }
}

/// `MIN_DECIMALS`: the fewest decimals a word with a point is written with when a rounding
/// operation changes it (`mm` 3, `inch` 4).
pub fn min_decimals(units: &str) -> Option<i64> {
    match units {
        "mm" => Some(3),
        "inch" => Some(4),
        _ => None,
    }
}

/// Role -> what it is. Every word of a block gets exactly one (`ROLES`).
pub const ROLES: [(&str, &str); 21] = [
    ("point", "an absolute coordinate of an axis (X10., Klartext X+10, Z=AC(3), an absolute arc end point)"),
    ("point-inc", "an incremental distance along an axis (G91 X5., the twins U and W, Klartext IX, X=IC(2))"),
    ("centre", "an absolute coordinate of an arc centre (I=AC(…), I/J/K under arcCenterMode 'absolute', the CIP point I1=, J1=, K1=)"),
    ("centre-inc", "a component of the vector from the arc start to its centre (I, J, K under arcCenterMode 'incremental')"),
    ("radius", "an arc radius, its sign choosing the arc over 180 degrees or the side of an approach (R, CR=, Klartext CR … R, APPR CT R, Okuma L)"),
    ("arc-angle", "an arc's opening angle, 0 to 360, unsigned (Sinumerik AR=); the direction is the code's"),
    ("turns", "the extra full turns of a helix (Sinumerik TURN=)"),
    ("direction", "a word that gives an arc its direction (Klartext DR+, DR-; addresses.arcDirectionWords)"),
    ("polar-radius", "the polar radius about the pole (Klartext PR)"),
    ("polar-radius-inc", "an incremental polar radius (Klartext IPR)"),
    ("polar-angle", "the polar angle about the pole, from the plane's first axis (Klartext PA)"),
    ("polar-angle-inc", "an incremental polar angle, signed like the arc direction (Klartext IPA)"),
    ("pole", "an absolute coordinate of the pole (Klartext CC X, CC Y; pole: 'set')"),
    ("pole-inc", "an incremental pole coordinate (Klartext CC IX, IY)"),
    ("cycle-position", "an axis word of a block that positions or calls a cycle (X Y under G81, CYCL CALL POS X Y Z)"),
    ("tool-axis", "a cycle parameter that is an absolute coordinate on the tool axis (CodeParam.position 'tool-axis': R of G81 under G90, Q203, RTP, RFP, DP)"),
    ("length", "a length that keeps its value under every transform (LEN, a chamfer CHF, a rounding RND, a peck depth Q, Klartext CCA as an unsigned angle of an approach arc)"),
    ("data", "a value of a data code, not a position (G4 X, the words of G10, G52, G92 as data)"),
    ("code-arc", "a motion code with an arc direction (CodeSets.arcDirection: G2, G3); a mirror swaps it"),
    ("code-comp", "a radius-compensation code with a side (CodeSets.compSide: G41, G42, RL, RR); a mirror swaps it"),
    ("untouched", "a word no transform changes (a feed, a speed, a tool, an M code, a block number, a dwell, a count, an offset number)"),
];

/// The one role not in [`ROLES`]'s list above but in Python's table: a word nothing describes.
pub const UNKNOWN_ROLE: (&str, &str) = (
    "unknown",
    "a word no profile member, database entry or modal state describes",
);

/// Whether `role` is a role of Python's `ROLES` (the 21 above and `unknown`).
pub fn is_role(role: &str) -> bool {
    role == UNKNOWN_ROLE.0 || ROLES.iter().any(|(name, _)| *name == role)
}

// ---------------------------------------------------------------------------
// The operations
// ---------------------------------------------------------------------------

/// Shift every absolute position by `shift` (axis -> distance, program units). `x_reading` is
/// how the form's X shift is meant on a profile with diameter words (`diameter` or `radius`).
#[derive(Clone, Debug)]
pub struct Translate {
    pub shift: OrdMap<Decimal>,
    pub x_reading: Option<String>,
}

/// Turn the path in the XY plane about `centre` by `degrees`, counter-clockwise positive.
#[derive(Clone, Debug)]
pub struct Rotate {
    pub centre: (Decimal, Decimal),
    pub degrees: Decimal,
}

/// Reflect the path in the XY plane about the line through `point` at `degrees` from X.
#[derive(Clone, Debug)]
pub struct Mirror {
    pub point: (Decimal, Decimal),
    pub degrees: Decimal,
}

/// The counter-spindle mirror of Q4-2: `Z' = 2·z0 − Z` in the ZX plane; Y turns too unless
/// `y_turns` is false (D5-7).
#[derive(Clone, Debug)]
pub struct LatheZMirror {
    pub z0: Decimal,
    pub y_turns: bool,
}

impl Default for LatheZMirror {
    fn default() -> LatheZMirror {
        LatheZMirror {
            z0: Decimal::zero(),
            y_turns: true,
        }
    }
}

/// One of the four operations (`Op`).
#[derive(Clone, Debug)]
pub enum Op {
    Translate(Translate),
    Rotate(Rotate),
    Mirror(Mirror),
    LatheZMirror(LatheZMirror),
}

/// The axes the lathe Z mirror changes the sign of (Q4-2, and Y by Q-B).
pub const LATHE_MIRROR_AXES: [&str; 2] = ["Z", "Y"];

/// The axes `op` changes: [`LATHE_MIRROR_AXES`], or Z alone on a machine whose Y stays.
pub fn lathe_mirror_axes(op: &LatheZMirror) -> &'static [&'static str] {
    if op.y_turns {
        &LATHE_MIRROR_AXES
    } else {
        &["Z"]
    }
}

/// D5-7: the machine setting that says whether Y turns with Z under the counter-spindle mirror.
pub const COUNTER_SPINDLE_VARIANT: &str = "counterSpindleY";
pub const COUNTER_SPINDLE_Y_STAYS: &str = "stays";
/// Nobody has said how Y runs there: the mirror refuses a move along Y (Mazak series T).
pub const COUNTER_SPINDLE_Y_UNKNOWN: &str = "unknown";

/// Whether the document's machine turns Y with Z under the lathe Z mirror (D5-7).
pub fn counter_spindle_y_turns(context: &Json) -> bool {
    !counter_spindle_y_is(context, COUNTER_SPINDLE_Y_STAYS)
}

fn counter_spindle_y_is(context: &Json, choice: &str) -> bool {
    let params = machine::machine_params(context);
    let variants = dict(dict(params.get("params")).get("variants"));
    variants.get(COUNTER_SPINDLE_VARIANT).as_str() == Some(choice)
}

/// The operations by the name a script and a finding use (`OPS`).
pub const OPS: [&str; 4] = ["translate", "rotate", "mirror", "lathe-z-mirror"];

// ---------------------------------------------------------------------------
// What a classification and a refusal look like
// ---------------------------------------------------------------------------

/// A code entry a word belongs to: one of the database (`tracker.codes`, compared by
/// identity) or one lent by `machine::arc_centre_modes` (a copy with a changed mode).
#[derive(Clone, Debug)]
pub enum Ent<'a> {
    Db(&'a Json),
    Lent(Rc<Json>),
}

impl<'a> Ent<'a> {
    pub fn json(&self) -> &Json {
        match self {
            Ent::Db(entry) => entry,
            Ent::Lent(entry) => entry,
        }
    }

    /// `is`: the same object.
    pub fn same(&self, other: &Ent<'a>) -> bool {
        match (self, other) {
            (Ent::Db(a), Ent::Db(b)) => std::ptr::eq(*a, *b),
            (Ent::Lent(a), Ent::Lent(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }

    /// The database entry, or `None` for a lent one.
    pub fn db(&self) -> Option<&'a Json> {
        match self {
            Ent::Db(entry) => Some(entry),
            Ent::Lent(_) => None,
        }
    }
}

/// One word of a block and its role (`WordRole`). `token` is the token (a copy); `place` is
/// its index in `step.tokens`, `None` for a token a caller made up.
#[derive(Clone, Debug)]
pub struct WordRole<'a> {
    pub token: Token,
    pub place: Option<usize>,
    pub role: &'static str,
    pub axis: Option<String>,
    pub number_class: Option<String>,
    pub entry: Option<Ent<'a>>,
}

impl<'a> WordRole<'a> {
    /// `WordRole(token, role, axis, number_class, None)` for a word a caller builds.
    pub fn of(
        token: Token,
        place: Option<usize>,
        role: &'static str,
        axis: Option<&str>,
        number_class: Option<&str>,
    ) -> WordRole<'a> {
        WordRole {
            token,
            place,
            role,
            axis: axis.map(str::to_string),
            number_class: number_class.map(str::to_string),
            entry: None,
        }
    }
}

/// One refused block: its line, the reason id of [`REASONS`], and what it names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub line: i64,
    pub reason: String,
    pub written: String,
    pub detail: String,
}

impl Refusal {
    pub fn new(line: i64, reason: &str, written: &str, detail: &str) -> Refusal {
        Refusal {
            line,
            reason: reason.to_string(),
            written: written.to_string(),
            detail: detail.to_string(),
        }
    }
}

/// One word written back by [`write_word`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Written {
    pub text: String,
    pub rounded: bool,
}

/// What [`write_word`] answers: the word, or the refusal that stops the run.
#[derive(Clone, Debug)]
pub enum Wrote {
    Written(Written),
    Refused(Refusal),
}

// ---------------------------------------------------------------------------
// The refusal reasons (stable ids; plain texts)
// ---------------------------------------------------------------------------

pub const ALL_OPS: &[&str] = &["translate", "rotate", "mirror", "lathe-z-mirror"];
pub const TURNING: &[&str] = &["rotate", "mirror", "lathe-z-mirror"];

/// Id -> (the operations it applies to, the plain text after `"<as written>: "`), in order.
pub const REASONS: &[(&str, &[&str], &str)] = &[
    ("frame", ALL_OPS, "a coordinate rotation, mirror, scaling, polar command or tilted plane is in force here; gEdit cannot tell where these positions are. Move the path without it, or cancel it first"),
    ("coordinate-shift", ALL_OPS, "this sets or shifts the coordinate system or writes offsets (a local shift, a coordinate set, a data setting that changes offsets); gEdit does not move the values it sets, so the positions after it would no longer match the moved path"),
    ("intermediate-point", ALL_OPS, "the return to the reference point goes through this absolute intermediate point, which the transform would move; write it as an incremental zero return or check it by hand"),
    ("machine-distance", TURNING, "a machine position written as a distance (under G91, or as U, V or W): the control takes no position from it, so gEdit cannot tell what the block does. Write it under G90, or turn the block by hand"),
    ("call", ALL_OPS, "a subprogram or macro call: the called program's positions are not in this document, so it cannot be moved with the rest"),
    ("jump", ALL_OPS, "a jump, a loop or a block that may be skipped reaches this block with another distance mode, plane, unit, frame or cycle than the program written above it has, or jumps to a block gEdit cannot find; gEdit cannot tell which one is in force"),
    ("expression", ALL_OPS, "a variable or a calculation in a word the transform has to change; gEdit only changes written numbers"),
    ("machine-dependent", ALL_OPS, "this number is read differently on the machines of this control; choose the machine of this document"),
    ("distance-assumed", ALL_OPS, "the program does not say whether its positions are absolute or incremental before this block, and the machine sets no power-on mode; add G90 or G91 (or the control's form) at the top"),
    ("axis-unwritten", &["translate"], "the shift moves an axis the program has not written before this block, so where it starts is not known"),
    ("position-unknown", TURNING, "where the tool is at the start of this block is not known (an axis not written yet, a machine position, a calculation or a subprogram call before it, a jump or a loop that brings the tool here from another place or runs this block again from another position), and the transform needs it"),
    ("unknown-code", ALL_OPS, "a code the database for this control does not know; it may change how the positions after it are read"),
    ("word-unknown", ALL_OPS, "a word gEdit cannot place: it may be a position, an angle or a direction, and it would be left as written"),
    ("rotary-word", TURNING, "a rotary axis moves to an angle other than 0 here, or stands at one; turning or mirroring the path would need its angle changed too, which gEdit does not do"),
    ("rotary-turned", &["translate"], "a rotary axis stands turned here and tool centre point control is off, so a shift of the program is not a shift of these machine axes"),
    ("shift-increment", TURNING, "an incremental move along an axis the program has not written absolutely since the zero point was shifted or the work offset changed (TRANS, ATRANS, G54 to G57, G500); with the control's setting SD42440 at 1 such a move also travels the change of the shift, which a turn or a mirror cannot carry over. Write the axis absolutely first"),
    ("selection-inside", ALL_OPS, "the selection starts or ends inside a cycle or a block that runs over several lines; select the whole of it"),
    ("selection-mode", &["mirror", "lathe-z-mirror"], "this block runs under an arc direction or a compensation side (G2/G3, G41/G42) set above the selection; the mirror would have to swap that code outside the selection. Start the selection at the block that sets it"),
    ("cycle-not-reviewed", ALL_OPS, "a cycle whose parameters gEdit has not been told about (or one the database does not know); its positions could not be moved with the path"),
    ("cycle-probe", ALL_OPS, "a move that a signal can end (a probe move) while a drilling cycle is in force; the control's manual does not say what the block does there. Cancel the cycle before it"),
    ("cycle-position", ALL_OPS, "a cycle with positions of its own (a pattern, a pocket, a contour elsewhere) that gEdit does not move"),
    ("cycle-angle", TURNING, "a cycle that turns or places what it cuts by an angle or a corner of its own (a pocket's angle, the corner the tool stands at); gEdit does not turn or mirror those values, so the cycle would cut in the old direction"),
    ("cycle-level-empty", &["translate"], "a level of this cycle on the tool axis (its retract plane, reference plane or depth) is left empty, which the control reads as 0; a shift cannot move a value that is not written. Write the level as a number"),
    ("cycle-plane", ALL_OPS, "a cycle with a position on the tool axis while the working plane is not XY; the tool axis is not certain"),
    ("fk-contour", ALL_OPS, "a free contour (FK): its points depend on each other and on the elements around them; gEdit does not move them"),
    ("arc-tangential", TURNING, "a tangential arc or an arc through a point; gEdit cannot check it after a turn or a mirror that rounds. Turn by 90, 180 or 270 degrees, or mirror in X or Y"),
    ("arc-unsupported", ALL_OPS, "an arc gEdit cannot compute, or cannot check after a turn or a mirror that rounds (an arc by an L radius, a contour arc with the C axis)"),
    ("swap-unknown", TURNING, "this arc direction or compensation side has no single opposite code in the database, so the mirror cannot write it"),
    ("arc-check", &["rotate", "mirror"], "after rounding, this arc's start and end are not the same distance from its centre (within 0.002 mm or 0.0001 in); a control rejects or misreads such an arc. Use more decimals or an angle of 90, 180 or 270"),
    ("resolution", ALL_OPS, "the result does not fit this word's form (its decimals, or whole increments of the machine) without rounding; give a shift the machine can write"),
    ("pole-unknown", ALL_OPS, "a move around the pole while the pole is not known or not moved with the path"),
    ("plane", TURNING, "the working plane is not the one this transform works in (XY on a milling program, ZX with G18 for the lathe Z mirror)"),
    ("lathe-rotate", &["rotate"], "a turning program cannot be rotated; translate it, or mirror it in Z for the counter spindle"),
    ("lathe-x-mirror", &["mirror"], "a turning program can be mirrored in Z for the counter spindle, not in X"),
    ("mill-z-mirror", &["lathe-z-mirror"], "the Z mirror for the counter spindle is for turning programs; a milling program is mirrored about a line in the XY plane"),
    ("thread", &["lathe-z-mirror"], "a thread or tapping move or cycle: mirrored in Z it would cut the other hand of thread unless the counter spindle turns the other way, which the program does not say. Write the threads for the counter spindle by hand"),
    ("roughing-cycle", &["lathe-z-mirror"], "a roughing cycle that works from a contour (its finishing allowance along Z has a direction): gEdit mirrors G70 to G73 only together with both their blocks and their whole contour, and does not mirror the Okuma LAP"),
    ("lathe-cycle", &["lathe-z-mirror"], "a turning, grooving or drilling cycle; its parameters are not mirrored, so the cycle would work on the wrong side"),
    ("single-pass-taper", &["lathe-z-mirror"], "a turning or facing pass with a taper (R): whether the taper changes sign depends on the cycle; write the taper for the counter spindle by hand"),
    ("counter-spindle-y", &["lathe-z-mirror"], "a move along Y: how Y runs on the counter spindle of this machine is not known. Choose it in the machine settings (Counter spindle), then mirror again"),
    ("chamfer-sign", &["lathe-z-mirror"], "a chamfer or a corner round whose sign gives the direction of the next move along the other axis; gEdit does not mirror it yet. Write it for the counter spindle by hand"),
];

/// The information rows: the block is left as written and the run still writes.
pub const INFO: &[(&str, &[&str], &str)] = &[
    ("machine-position", ALL_OPS, "a position in machine coordinates or an incremental return to the reference point; left as written"),
    ("word-left", &["translate"], "a word gEdit cannot place; left as written (a shift does not change angles or lengths)"),
    ("rounded", &["rotate", "mirror"], "rounded to the word's decimals or to whole increments"),
    ("blank", &["rotate", "mirror"], "the workpiece blank is left as written: it only sets the blank the control's graphics show. Check it there"),
    ("tcp-table", &["translate"], "tool centre point control is on here, and the shift assumes the table coordinate system, in which the coordinates turn with the table. Check your machine"),
    ("cycle-r-left", &["translate"], "R left as written: this machine is set to the Series 15 format, where R can be an absolute position (parameter 5102 bit 6). If your machine reads R as absolute, shift it too"),
];

/// The warnings a result carries (one finding each, at the first line it concerns).
pub const WARNINGS: &[(&str, &[&str], &str)] = &[
    ("climb-milling", &["mirror"], "mirroring reverses the cutting direction: climb milling is now conventional milling, and the other way round. Check the cutting data"),
    ("helix-hand", &["mirror", "lathe-z-mirror"], "a helical move (an arc with a move along the third axis) now turns the other way: a thread milled with it is now the other hand"),
    ("tool-nose", &["lathe-z-mirror"], "mirrored for the counter spindle: the tool nose direction (the cutting edge position in each tool's offset) is not in the program. Set it for the counter spindle before this program runs"),
];

/// The details of a refusal whose text is not the one of its reason ([`detail_text`]).
const UNREAD_FRAME: &str = "unread:";
const START_FRAME: &str = "start:";
const OTHER_SYSTEM: &str = "system:";
const UNKNOWN_SYSTEM: &str = "unknown-system:";
const SECOND_AXIS: &str = "second-axis:";
const SET_IN_MACHINE: &str = "machine:";
const SET_IN_UNKNOWN: &str = "unknown-machine:";

/// The machine setting that chooses the coordinate system of tool centre point control, as the
/// profile names it (`syntax.tcpTableSetting`; empty: no manual names one). A profile without
/// the key is one of the Fanuc family.
pub fn tcp_setting(profile: &Json) -> &str {
    let setting = profile.get("syntax").get("tcpTableSetting");
    setting.as_str().unwrap_or("parameter 19696 bit 5 = 0")
}

/// `the table coordinate system`, with the setting behind it that chooses it.
pub fn tcp_table_system(setting: &str) -> String {
    let setting = lex::py_strip(setting);
    if setting.is_empty() {
        return "the table coordinate system".to_string();
    }
    format!("the table coordinate system ({})", setting)
}

/// `frameFromStart` (Mazak `G52.5`): `at` is the code, with its line where it is in force.
pub fn start_frame_text(at: &str) -> String {
    format!(
        "{} is the first code that chooses the zero points, and it stands below a position: a parameter of the machine decides which ones hold above it, so gEdit cannot tell whether the positions above and below count from the same zero point. Write it before the first position",
        at
    )
}

/// In front of the detail of a refusal: what is in force on another way to the block, with the
/// line that way comes from; for a rotary axis the axis stands in front of it (`B|line 9 (END1)`).
pub const OTHER_WAY: &str = "another way: ";
/// In front of the detail of a `jump`: a jump that does not say where it goes.
pub const LOST_JUMP: &str = "no target: ";
/// The detail of a `jump` in a program with more ways than gEdit follows.
pub const TOO_MANY_WAYS: &str = "too many ways";
/// What a program with more ways than gEdit follows says. The walk reads the whole program, so a
/// smaller selection does not help.
pub const TOO_MANY_WAYS_TEXT: &str = "the program has more jumps, loops and calls than gEdit can follow, so what is in force at this block cannot be told. Copy the part you want to change, with the lines that set its modes, into a file of its own and run the command there";
/// Behind the line in the detail of a `position-unknown`: a block that needs the point it starts
/// from, which a jump back changes.
const RUNS_AGAIN: &str = " runs again from here";
/// In front of the detail of a `word-unknown` that stands outside the selection.
pub const UNKNOWN_ABOVE: &str = "outside the selection: ";
/// In front of the detail of a `word-unknown` that stands behind a variable the block sets
/// ([`unread::behind_assignment`]).
pub const BEHIND_VARIABLE: &str = "behind a variable: ";

/// In front of `line|axes` in the detail of a `position-unknown`: the line sets the zero
/// point, and no block since has written the axes.
pub const OLD_ZERO: &str = "from another zero point: ";
/// In front of `line|axes|block` in the detail of a `position-unknown` at a jump back: the line sets
/// the zero point, and the block that runs again needs the axes from in front of it.
pub const ZERO_AGAIN: &str = "again behind another zero point: ";
/// In front of the detail of a `position-unknown` that says which line has moved the tool to a point
/// its words do not say, and in which axes.
pub const MOVED_ON: &str = "moved on by: ";
/// In front of the line that leaves the tool where the first block of a selection moves it along Z,
/// in the detail of a `selection-start`: that point is not moved with the selection.
pub const UNMOVED_POINT: &str = "along Z at the point of ";
/// The same for a rapid move down, where the next move in the plane runs at feed.
pub const RAPID_POINT: &str = "at rapid along Z at the point of ";

/// The warning of a changed selection with a code outside it that gEdit does not know: nobody can
/// say whether it is still in force there.
pub fn unknown_code_note(code: &str, line: i64) -> String {
    format!(
        "{code} (line {line}) is a code gEdit does not know, and it stands outside the selection. If it is still in force at the selection and changes how positions are read, the result is wrong there: check the changed blocks. If you describe the code in a code file of your own, gEdit knows it."
    )
}

/// The text of a refusal about another way to the block, or about what stands outside the
/// selection.
pub fn way_text(item: &Refusal) -> Option<String> {
    let detail = item.detail.as_str();
    match item.reason.as_str() {
        "jump" => {
            if detail == TOO_MANY_WAYS {
                return Some(TOO_MANY_WAYS_TEXT.to_string());
            }
            if let Some(jump) = detail.strip_prefix(LOST_JUMP) {
                return Some(format!(
                    "{} does not say where it goes, or names a block gEdit cannot find, so what is in force at this block, and where the tool comes from, cannot be told",
                    jump
                ));
            }
            let from = detail.strip_prefix(OTHER_WAY)?;
            Some(format!(
                "the program can also come to this block from {}, and then another distance mode, plane, unit, frame, cycle or macro call is in force than the lines above it have; gEdit cannot tell which one counts",
                from
            ))
        }
        "rotary-turned" | "rotary-word" => {
            let (axis, from) = detail.strip_prefix(OTHER_WAY)?.split_once('|')?;
            Some(format!(
                "the program can also come to this block from {}, and then {} stands turned, or at an angle that is not known; {}",
                from,
                axis,
                if item.reason == "rotary-turned" {
                    "tool centre point control is off, so a shift of the program is not a shift of these machine axes"
                } else {
                    "turning or mirroring the path would need that angle changed too, which gEdit does not do"
                }
            ))
        }
        "selection-start" if detail.starts_with(UNMOVED_POINT) || detail.starts_with(RAPID_POINT) => {
            let (cuts, goes_on, point) = match detail.strip_prefix(RAPID_POINT) {
                Some(point) => ("goes down at rapid", "cut", point),
                None => ("cuts along Z", "go", detail.strip_prefix(UNMOVED_POINT)?),
            };
            let (from, advice) = match point {
                "" => (
                    "the lines above leave it",
                    "Write X and Y in a move of its own in front of the plunge, and start the selection at that move",
                ),
                line => (&*format!("{line} leaves it"), "Start the selection at that line"),
            };
            Some(format!(
                "the selection has written no X and no Y yet, so the tool {cuts} where {from}. That point is not moved with the selection, and the moves behind this one would {goes_on} from there to the changed path. {advice}"
            ))
        }
        "selection-start" => Some(format!(
            "the program can also come to the selection from {}, and gEdit cannot tell whether the tool then stands at a point that this run moves with the selection. When it does not, an arc, an incremental move, a cycle or a move that does not write every changed axis misses the changed path from there. Select that block with the rest, or run the command on the whole program",
            detail.strip_prefix(OTHER_WAY)?
        )),
        "position-unknown" if detail.starts_with(OLD_ZERO) => {
            let (line, axes) = detail.strip_prefix(OLD_ZERO)?.rsplit_once('|')?;
            if axes.is_empty() {
                return Some(format!(
                    "{line} sets the zero point, and the pole of this block stands above that line. gEdit cannot tell where the pole is then. Write the pole again behind the new zero point"
                ));
            }
            Some(format!(
                "{line} sets the zero point, and behind it no block that always runs writes {axes}. The value above it can count from another zero point, so gEdit cannot tell where the tool stands here. Write {axes} as a position in a move behind the new zero point and in front of this block, or in this block when it is a straight move that already writes X or Y"
            ))
        }
        "position-unknown" if detail.starts_with(ZERO_AGAIN) => {
            let (rest, block) = detail.strip_prefix(ZERO_AGAIN)?.rsplit_once('|')?;
            let (line, axes) = rest.rsplit_once('|')?;
            Some(format!(
                "the program goes back from here, and {line} has set the zero point by then. Line {block} runs again and starts from the {axes} in front of it, and no block behind the new zero point that always runs has written {axes}, so gEdit cannot tell where the tool stands there. Write {axes} as a position behind the new zero point, before the program goes back"
            ))
        }
        "position-unknown" if detail.starts_with(MOVED_ON) => Some(format!(
            "{}, and gEdit cannot tell where it leaves it, so it does not know where this block starts, and the transform needs that point. Write both X and Y as positions in a move behind that line, or in this block",
            detail.strip_prefix(MOVED_ON)?
        )),
        "position-unknown" => {
            let line = detail.strip_suffix(RUNS_AGAIN)?;
            Some(format!(
                "the program goes back from here, and the tool then stands at another point than when it first came there; {} runs again, and its result depends on that point. Write both X and Y as positions in that block",
                line
            ))
        }
        "word-unknown" if detail.starts_with(BEHIND_VARIABLE) => {
            Some(unread::apart_text(detail.strip_prefix(BEHIND_VARIABLE)?))
        }
        "word-unknown" => Some(format!(
            "{} is a word gEdit cannot place; if it moves an axis, that axis still stands there, and turning or mirroring the path would need it changed too",
            detail.strip_prefix(UNKNOWN_ABOVE)?
        )),
        _ => None,
    }
}

/// The text of a refusal that names what it found, or `None` for the text of its reason.
fn detail_text(item: &Refusal) -> Option<String> {
    if let Some(text) = way_text(item) {
        return Some(text);
    }
    let detail = item.detail.as_str();
    match item.reason.as_str() {
        "tcp-table" => info_text("tcp-table")
            .map(|text| text.replace("the table coordinate system", &tcp_table_system(detail))),
        "frame" => {
            if let Some(at) = detail.strip_prefix(UNREAD_FRAME) {
                let place = if at.contains(" (line ") {
                    "is in force here"
                } else {
                    "is written here"
                };
                return Some(format!(
                    "{} {}, and gEdit cannot read the positions under it as positions of the program. Move the path without it, or cancel it first",
                    at, place
                ));
            }
            if let Some(at) = detail.strip_prefix(START_FRAME) {
                return Some(start_frame_text(at));
            }
            if let Some(at) = detail.strip_prefix(UNKNOWN_SYSTEM) {
                return Some(format!(
                    "gEdit cannot tell which work coordinate system {} selects, because its number is not written as a plain number; it may be the machine's own. Write the number, or change the positions by hand",
                    at
                ));
            }
            let code = detail.strip_prefix(OTHER_SYSTEM)?;
            Some(format!(
                "{} puts the positions of this block in another work coordinate system, so they would not move with the program. Write them in the coordinate system in force, or change them by hand",
                code
            ))
        }
        "cycle-plane" => {
            let word = detail.strip_prefix(SECOND_AXIS)?;
            Some(format!(
                "{} is written while a drilling cycle is in force: U, V and W can stand for X, Y and Z there, so the tool axis is not certain",
                word
            ))
        }
        "selection-mode" => {
            let (code, place) = match detail.strip_prefix(SET_IN_UNKNOWN) {
                Some(code) => (code, "where gEdit cannot tell the work coordinate system"),
                None => (
                    detail.strip_prefix(SET_IN_MACHINE)?,
                    "in machine coordinates",
                ),
            };
            Some(format!(
                "this block runs under {}, which was written {} and is left as written there; the mirror would have to swap it. Write the arc direction or the compensation side again in this block",
                code, place
            ))
        }
        _ => None,
    }
}

fn table_text(
    table: &'static [(&'static str, &'static [&'static str], &'static str)],
    id: &str,
) -> Option<&'static str> {
    table
        .iter()
        .find(|(known, _, _)| *known == id)
        .map(|(_, _, text)| *text)
}

/// The plain text of a refusal reason.
pub fn reason_text(id: &str) -> Option<&'static str> {
    table_text(REASONS, id)
}

/// The plain text of an information row.
pub fn info_text(id: &str) -> Option<&'static str> {
    table_text(INFO, id)
}

/// The plain text of a warning.
pub fn warning_text(id: &str) -> Option<&'static str> {
    table_text(WARNINGS, id)
}

/// The detail of a `word-unknown` for a word, or a call, of [`unread::behind_assignment`].
pub fn behind_variable(token: &Token) -> String {
    format!("{BEHIND_VARIABLE}{}", unread::behind_word(token))
}

/// False for the reason that is said before any other of its block: whether the control reads the
/// words behind a variable at all decides about everything else in the block.
pub fn is_said_later(refusal: &Refusal) -> bool {
    !refusal.detail.starts_with(BEHIND_VARIABLE)
}

/// The place of each reason in [`REASONS`] (`_REASON_ORDER`).
pub fn reason_order(id: &str) -> Option<usize> {
    REASONS.iter().position(|(known, _, _)| *known == id)
}

// ---------------------------------------------------------------------------
// The rules
// ---------------------------------------------------------------------------

/// The roles [`transform`] takes a mapping axis -> coordinate for.
pub const VECTOR_ROLES: [&str; 8] = [
    "point",
    "point-inc",
    "centre",
    "centre-inc",
    "pole",
    "pole-inc",
    "cycle-position",
    "tool-axis",
];
/// Of them, the absolute coordinates.
pub const ABSOLUTE_ROLES: [&str; 5] = ["point", "centre", "pole", "cycle-position", "tool-axis"];
/// The vectors (from the start point, from the last pole).
pub const INCREMENTAL_ROLES: [&str; 3] = ["point-inc", "centre-inc", "pole-inc"];
/// The roles a mirror swaps instead of computing.
pub const SWAPPED_ROLES: [&str; 3] = ["direction", "code-arc", "code-comp"];

/// The elements of a Klartext free contour (FK).
pub const FK_WORDS: [&str; 6] = ["FL", "FLT", "FC", "FCT", "FPOL", "FSELECT"];

/// The most decimals an exact result is written with.
pub const MAX_DECIMALS: i64 = 6;
/// Decimals a value computed in double precision is carried with before the word rounds it.
const CARRIED: i64 = 12;
/// How much of a block a refusal quotes.
pub const QUOTE_LENGTH: usize = 60;

/// The cycle values that run a cycle in the block or define one.
const CYCLE_RUNS: [&str; 4] = ["start", "define", "call", "call-modal"];

// -- Decimal arithmetic in Python's contexts ---------------------------------------

const D28: Context = Context::DEFAULT;

fn int(value: i64) -> Decimal {
    Decimal::from_int(value)
}

fn add(a: &Decimal, b: &Decimal) -> Decimal {
    a.add(b, D28)
}

fn sub(a: &Decimal, b: &Decimal) -> Decimal {
    a.sub(b, D28)
}

fn mul(a: &Decimal, b: &Decimal) -> Decimal {
    a.mul(b, D28)
}

fn div(a: &Decimal, b: &Decimal) -> Result<Decimal, String> {
    a.div(b, D28)
        .ok_or_else(|| "decimal.DivisionByZero".to_string())
}

/// Python's unary minus in a context: a zero loses its sign, the result is rounded.
pub fn neg_in(value: &Decimal, ctx: Context) -> Decimal {
    let turned = if value.is_zero() {
        value.abs()
    } else {
        value.neg()
    };
    turned.mul(&int(1), ctx)
}

/// `-value` in the default context.
pub fn neg(value: &Decimal) -> Decimal {
    neg_in(value, D28)
}

/// `value.to_integral_value(rounding=ROUND_DOWN)`: the whole part toward zero.
pub fn trunc(value: &Decimal) -> Decimal {
    if value.exponent() >= 0 {
        return value.clone();
    }
    let text = value.to_plain();
    let whole = text.split('.').next().unwrap_or("0");
    Decimal::parse(whole).unwrap_or_else(Decimal::zero)
}

/// `value.adjusted()`: the exponent of the most significant digit.
fn adjusted(value: &Decimal) -> i64 {
    value.exponent() + value.digit_count() as i64 - 1
}

/// Python's `a % b` for `b` a positive whole number (the sign of the dividend), in a context
/// of `prec` digits.
fn rem_whole(a: &Decimal, b: &Decimal, prec: usize) -> Decimal {
    let fraction = (-a.exponent()).max(0) as usize;
    let whole = (adjusted(a) + 1).max(1) as usize;
    let wide = Context::new(whole + fraction + 8, Rounding::HalfEven);
    let quotient = a.div(b, wide).unwrap_or_else(Decimal::zero);
    let q = trunc(&quotient);
    let exact = Context::new(whole + fraction + b.digit_count() + 16, Rounding::HalfEven);
    let rest = a.sub(&b.mul(&q, exact), exact);
    rest.mul(&int(1), Context::new(prec, Rounding::HalfEven))
}

/// `value % Decimal(360)` in the default context.
pub fn rem_360(value: &Decimal) -> Decimal {
    rem_whole(value, &int(360), 28)
}

fn frac_digits(value: &Decimal) -> i64 {
    let exponent = value.normalize(D28).exponent();
    if exponent < 0 {
        -exponent
    } else {
        0
    }
}

/// `_trim`: `0`, or the value without trailing zeros, written out.
pub fn trim(value: &Decimal) -> String {
    if value.is_zero() {
        return "0".to_string();
    }
    value.normalize(D28).to_plain()
}

/// `_quote`: blanks folded, at most [`QUOTE_LENGTH`] characters.
pub fn quote(text: &str) -> String {
    let folded = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let chars: Vec<char> = folded.chars().collect();
    if chars.len() <= QUOTE_LENGTH {
        return folded;
    }
    let head: String = chars[..QUOTE_LENGTH - 1].iter().collect();
    format!("{}…", head.trim_end())
}

/// The name of `op` as the findings use it.
pub fn op_name(op: &Op) -> &'static str {
    match op {
        Op::Translate(_) => "translate",
        Op::Rotate(_) => "rotate",
        Op::Mirror(_) => "mirror",
        Op::LatheZMirror(_) => "lathe-z-mirror",
    }
}

// ---------------------------------------------------------------------------
// Exactness and the arithmetic of one value (contract item 3, AD-44)
// ---------------------------------------------------------------------------

/// The answers [`quarter`] and [`trig`] last gave, by the angle as written.
///
/// A run turns or mirrors every word by the same angle (and a mirror asks for twice it as
/// well), and working an answer out again (a division in 28 digits, two cosines written out
/// as text) cost more than the turn itself: on an arc-heavy program it was a quarter of the
/// run. The key is the number written the same way ([`Decimal::is_same`]), so a kept answer
/// never stands for another number; the few angles of a run fit in [`ANGLES_KEPT`].
struct Angles {
    quarters: Vec<(Decimal, Option<u32>)>,
    trig: Vec<(Decimal, (Decimal, Decimal, bool))>,
}

const ANGLES_KEPT: usize = 8;

thread_local! {
    static ANGLES: std::cell::RefCell<Angles> = const {
        std::cell::RefCell::new(Angles { quarters: Vec::new(), trig: Vec::new() })
    };
}

/// The answer `table` of [`ANGLES`] keeps for `key`, or `work()`, kept from now on. The work
/// is done outside the borrow: [`trig_of`] asks [`quarter`], which looks in the table too.
fn remembered<T: Clone>(
    table: fn(&mut Angles) -> &mut Vec<(Decimal, T)>,
    key: &Decimal,
    work: impl FnOnce() -> T,
) -> T {
    let held = ANGLES.with(|angles| {
        table(&mut angles.borrow_mut())
            .iter()
            .find(|(held, _)| held.is_same(key))
            .map(|(_, found)| found.clone())
    });
    if let Some(found) = held {
        return found;
    }
    let found = work();
    ANGLES.with(|angles| {
        let mut angles = angles.borrow_mut();
        let kept = table(&mut angles);
        if kept.len() == ANGLES_KEPT {
            kept.remove(0);
        }
        kept.push((key.clone(), found.clone()));
    });
    found
}

/// `degrees` as a whole number of quarter turns (0 to 3), or `None`.
fn quarter(degrees: &Decimal) -> Option<u32> {
    remembered(
        |angles| &mut angles.quarters,
        degrees,
        || quarter_of(degrees),
    )
}

fn quarter_of(degrees: &Decimal) -> Option<u32> {
    let quarter = degrees.div(&int(90), D28)?;
    if !quarter.is_integral() {
        return None;
    }
    Some(quarter.int_mod(4))
}

/// `(cos, sin, exact)`: exact on the quarter turns, double precision elsewhere.
fn trig(degrees: &Decimal) -> (Decimal, Decimal, bool) {
    remembered(|angles| &mut angles.trig, degrees, || trig_of(degrees))
}

fn trig_of(degrees: &Decimal) -> (Decimal, Decimal, bool) {
    if let Some(quarter) = quarter(degrees) {
        let (c, s) = match quarter {
            0 => (1, 0),
            1 => (0, 1),
            2 => (-1, 0),
            _ => (0, -1),
        };
        return (int(c), int(s), true);
    }
    let a = degrees.to_f64() * (std::f64::consts::PI / 180.0);
    let text = |value: f64| Decimal::parse(&float_repr(value)).unwrap_or_else(Decimal::zero);
    (text(a.cos()), text(a.sin()), false)
}

/// Whether `op` is computed exactly on decimal text (Q4-4).
pub fn is_exact(op: &Op) -> bool {
    match op {
        Op::Translate(_) | Op::LatheZMirror(_) => true,
        Op::Rotate(rotate) => quarter(&rotate.degrees).is_some(),
        Op::Mirror(mirror) => quarter(&mirror.degrees).is_some(),
    }
}

/// `value` degrees with its whole turns taken off, its sign kept.
fn without_turns(value: &Decimal) -> Decimal {
    let full = int(360);
    let turns = trunc(&value.div(&full, D28).unwrap_or_else(Decimal::zero));
    sub(value, &mul(&full, &turns))
}

/// An absolute polar angle brought back into -360..360 after a turn added to it.
fn normal_angle(value: &Decimal) -> Decimal {
    let full = int(360);
    if neg(&full) <= *value && *value <= full {
        return value.clone();
    }
    let digits = adjusted(value) + 1;
    let prec = 28.max(digits + 12) as usize;
    let rest = rem_whole(value, &full, prec);
    if rest.is_zero() {
        return if *value > Decimal::zero() {
            full
        } else {
            neg(&full)
        };
    }
    rest
}

fn carried(value: Decimal, exact: bool) -> Decimal {
    if exact {
        value
    } else {
        path::rounded(&value, CARRIED)
    }
}

fn p50() -> Context {
    Context::new(50, Rounding::HalfEven)
}

fn turn(dx: &Decimal, dy: &Decimal, c: &Decimal, s: &Decimal) -> (Decimal, Decimal) {
    let ctx = p50();
    (
        dx.mul(c, ctx).sub(&dy.mul(s, ctx), ctx),
        dx.mul(s, ctx).add(&dy.mul(c, ctx), ctx),
    )
}

/// The reflection of a vector in a line through the origin at half the angle of `(c2, s2)`.
fn reflect(dx: &Decimal, dy: &Decimal, c2: &Decimal, s2: &Decimal) -> (Decimal, Decimal) {
    let ctx = p50();
    (
        dx.mul(c2, ctx).add(&dy.mul(s2, ctx), ctx),
        dx.mul(s2, ctx).sub(&dy.mul(c2, ctx), ctx),
    )
}

/// The X and Y of a vector value for a turn or a mirror; `None` when it has neither.
fn plane_pair(value: &OrdMap<Decimal>, role: &str) -> Result<Option<(Decimal, Decimal)>, String> {
    let (x, y) = (value.get("X"), value.get("Y"));
    match (x, y) {
        (None, None) => Ok(None),
        (Some(x), Some(y)) => Ok(Some((x.clone(), y.clone()))),
        _ if INCREMENTAL_ROLES.contains(&role) => Ok(Some((
            x.cloned().unwrap_or_else(Decimal::zero),
            y.cloned().unwrap_or_else(Decimal::zero),
        ))),
        _ => Err(format!(
            "a rotation or a mirror of an absolute {} needs both X and Y (the caller fills the one the block does not write from the tracker)",
            role
        )),
    }
}

/// A value [`transform`] takes and gives: one number, or axis -> coordinate.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Scalar(Decimal),
    Vector(OrdMap<Decimal>),
}

/// `(new value, exact)`: one value of one role moved by `op` (contract item 3). `Err` where
/// Python raises `ValueError`.
pub fn transform(role: &str, value: &Value, op: &Op) -> Result<(Value, bool), String> {
    if SWAPPED_ROLES.contains(&role) {
        return Err(format!(
            "{} is swapped by swap_partner or swap_word, not computed",
            role
        ));
    }
    if !is_role(role) || role == "unknown" {
        return Err(format!(
            "a word with the role {} has no transform",
            crate::json::py_repr(&Json::Str(role.to_string()))
        ));
    }
    if !VECTOR_ROLES.contains(&role) {
        let number = match value {
            Value::Scalar(number) => number.clone(),
            Value::Vector(_) => {
                return Err("conversion from dict to Decimal is not supported".to_string())
            }
        };
        let (number, exact) = transform_scalar(role, &number, op);
        return Ok((Value::Scalar(number), exact));
    }
    let value = match value {
        Value::Vector(value) => value,
        Value::Scalar(_) => {
            return Err(format!(
                "the role {} takes a mapping axis -> coordinate",
                role
            ))
        }
    };
    let (out, exact) = transform_vector(role, value, op)?;
    Ok((Value::Vector(out), exact))
}

/// [`transform`] of a scalar role (`radius`, the polar roles, `length`, ...).
pub fn transform_scalar(role: &str, number: &Decimal, op: &Op) -> (Decimal, bool) {
    if role == "polar-angle" {
        match op {
            Op::Rotate(rotate) => {
                return (
                    normal_angle(&add(number, &without_turns(&rotate.degrees))),
                    true,
                )
            }
            Op::Mirror(mirror) => {
                let twice = without_turns(&mul(&int(2), &mirror.degrees));
                return (normal_angle(&sub(&twice, number)), true);
            }
            _ => {}
        }
    }
    if role == "polar-angle-inc" {
        if let Op::Mirror(_) = op {
            return (neg(number), true);
        }
    }
    (number.clone(), true)
}

/// [`transform`] of a vector role (`point`, `centre`, `pole`, ...).
pub fn transform_vector(
    role: &str,
    value: &OrdMap<Decimal>,
    op: &Op,
) -> Result<(OrdMap<Decimal>, bool), String> {
    let mut out = value.clone();
    let absolute = ABSOLUTE_ROLES.contains(&role);
    match op {
        Op::Translate(translate) => {
            if !absolute {
                return Ok((out, true));
            }
            for (axis, coordinate) in value.iter() {
                let mut shift = match translate.shift.get(axis) {
                    Some(shift) => shift.clone(),
                    None => continue,
                };
                if axis == "X" && translate.x_reading.as_deref() == Some("diameter") {
                    shift = div(&shift, &int(2))?;
                }
                out.insert(axis, add(coordinate, &shift));
            }
            Ok((out, true))
        }
        Op::LatheZMirror(mirror) => {
            if let Some(z) = value.get("Z") {
                let moved = if absolute {
                    sub(&mul(&int(2), &mirror.z0), z)
                } else {
                    neg(z)
                };
                out.insert("Z", moved);
            }
            if let (Some(y), true) = (value.get("Y"), mirror.y_turns) {
                out.insert("Y", neg(y));
            }
            Ok((out, true))
        }
        Op::Rotate(_) | Op::Mirror(_) if role == "tool-axis" => Ok((out, true)),
        Op::Rotate(rotate) => {
            let (x, y) = match plane_pair(value, role)? {
                Some(pair) => pair,
                None => return Ok((out, true)),
            };
            let (c, s, exact) = trig(&rotate.degrees);
            let (nx, ny) = if absolute {
                let (cx, cy) = (&rotate.centre.0, &rotate.centre.1);
                let (dx, dy) = turn(&sub(&x, cx), &sub(&y, cy), &c, &s);
                (add(cx, &dx), add(cy, &dy))
            } else {
                turn(&x, &y, &c, &s)
            };
            out.insert("X", carried(nx, exact));
            out.insert("Y", carried(ny, exact));
            Ok((out, exact))
        }
        Op::Mirror(mirror) => {
            let (x, y) = match plane_pair(value, role)? {
                Some(pair) => pair,
                None => return Ok((out, true)),
            };
            let (c2, s2, exact2) = trig(&mul(&int(2), &mirror.degrees));
            let exact = is_exact(op);
            let (nx, ny) = if absolute {
                let (px, py) = (&mirror.point.0, &mirror.point.1);
                let (dx, dy) = reflect(&sub(&x, px), &sub(&y, py), &c2, &s2);
                (add(px, &dx), add(py, &dy))
            } else {
                reflect(&x, &y, &c2, &s2)
            };
            out.insert("X", carried(nx, exact2));
            out.insert("Y", carried(ny, exact2));
            Ok((out, exact || exact2))
        }
    }
}

/// Whether `op` may change the word of `role`.
pub fn affects(role: &WordRole, op: &Op) -> bool {
    let kind = role.role;
    let axis = role.axis.as_deref();
    match op {
        Op::Translate(translate) => {
            let axis = match axis {
                Some(axis) if ABSOLUTE_ROLES.contains(&kind) => axis,
                _ => return false,
            };
            translate
                .shift
                .get(axis)
                .is_some_and(|shift| !shift.is_zero())
        }
        Op::LatheZMirror(mirror) => {
            if SWAPPED_ROLES.contains(&kind) {
                return true;
            }
            VECTOR_ROLES.contains(&kind)
                && axis.is_some_and(|axis| lathe_mirror_axes(mirror).contains(&axis))
        }
        Op::Rotate(_) | Op::Mirror(_) => {
            if VECTOR_ROLES.contains(&kind) {
                return kind != "tool-axis" && matches!(axis, Some("X") | Some("Y"));
            }
            if kind == "polar-angle" {
                return true;
            }
            if let Op::Mirror(_) = op {
                return kind == "polar-angle-inc" || SWAPPED_ROLES.contains(&kind);
            }
            false
        }
    }
}

// ---------------------------------------------------------------------------
// Small readers of the profile and the database
// ---------------------------------------------------------------------------

static NULL: Json = Json::Null;

/// `_dict`: the value when it is an object, else null (whose `get` is null too).
fn dict(value: &Json) -> &Json {
    if value.as_obj().is_some() {
        value
    } else {
        &NULL
    }
}

/// `_sets`: the `sets` of `entry`, one of the tracker's database.
fn sets<'a: 'e, 'e>(tracker: &PathTracker<'a>, entry: &'e Json) -> Sets<'e> {
    tracker.entries.of(entry).sets
}

/// The `sets` of the motion code a block runs with, or of none.
fn motion_sets<'a: 'e, 'e>(tracker: &PathTracker<'a>, motion: Option<&'e Json>) -> Sets<'e> {
    motion.map_or_else(Sets::default, |motion| sets(tracker, motion))
}

/// `_params`: the entry's parameters that are objects with a text address.
pub fn params(entry: &Json) -> Vec<&Json> {
    code_entry::addressed_params_of(entry).collect()
}

fn param_address(param: &Json) -> String {
    param.get("address").as_str().unwrap_or("").to_uppercase()
}

/// `_param` over database entries: `(entry, param)` of the first that declares `address`.
pub fn param_db<'a>(entries: &[&'a Json], address: &str) -> Option<(&'a Json, &'a Json)> {
    let word = address.to_uppercase();
    for entry in entries {
        for param in params(entry) {
            if param_address(param) == word {
                return Some((entry, param));
            }
        }
    }
    None
}

/// `_param` over entries some of which are lent.
pub fn param_ent<'e, 'a>(entries: &'e [Ent<'a>], address: &str) -> Option<(&'e Ent<'a>, &'e Json)> {
    let word = address.to_uppercase();
    for entry in entries {
        for param in params(entry.json()) {
            if param_address(param) == word {
                return Some((entry, param));
            }
        }
    }
    None
}

/// `_upper`: the non-empty texts of a list, upper case.
fn upper_strs(values: &Json) -> Vec<String> {
    values
        .items()
        .iter()
        .filter_map(|value| value.as_str())
        .filter(|value| !value.is_empty())
        .map(str::to_uppercase)
        .collect()
}

/// `_head` of a text: its leading letters, upper case.
fn head_text(text: &str) -> String {
    text.chars()
        .take_while(|c| c.is_alphabetic())
        .collect::<String>()
        .to_uppercase()
}

/// `_canonical`: the database's spelling of a code.
fn canonical(entry: &Json, written: &str) -> String {
    match entry.get("code").as_str() {
        Some(code) if !code.is_empty() => code.to_string(),
        _ => written.to_string(),
    }
}

fn is_cycle_run(sets: Sets) -> bool {
    sets.text("cycle")
        .is_some_and(|cycle| CYCLE_RUNS.contains(&cycle))
}

fn same_json(a: &Json, b: &Json) -> bool {
    std::ptr::eq(a, b) || a == b
}

/// Python's `str.isdigit` for what a database writes (ASCII digits, at least one).
fn is_digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

// ---------------------------------------------------------------------------
// What the profile and the database say, read once per tracker (`_Data`)
// ---------------------------------------------------------------------------

/// The key of [`GeomData`] in `tracker.ext`.
pub const DATA_KEY: &str = "_nc_geom";

type ReadKey = (usize, String, bool, String, String);
type ReadCache = HashMap<ReadKey, (Option<String>, Vec<machine::Reading>)>;

/// The facts [`roles_of`] and [`refusals_of`] read from the profile and the database, and
/// the little a run carries from one block to the next (`_Data`). Code entries are kept as
/// their place in `tracker.codes`.
pub struct GeomData {
    pub twins: Vec<(String, String)>,
    pub axes: BTreeSet<String>,
    pub angular: BTreeSet<String>,
    pub rotary: BTreeSet<String>,
    pub diameter: BTreeSet<String>,
    pub centre_words: BTreeSet<String>,
    pub centre_absolute: bool,
    pub direction_words: Vec<(String, String)>,
    pub untouched: BTreeSet<String>,
    pub rapid: Option<String>,
    pub rapid_spellings: BTreeSet<String>,
    pub spindle: Option<String>,
    pub lathe: bool,
    pub plane_codes: bool,
    pub heads: BTreeSet<String>,
    /// Keyword -> the places of the entries of that family, in the order first met.
    pub families: Vec<(String, Vec<usize>)>,
    pub distance_groups: BTreeSet<String>,
    pub contour_groups: BTreeSet<String>,
    pub fmt: Json,
    /// Address -> the place of the entry whose group alone declares it.
    pub group_params: HashMap<String, usize>,
    pub own_params: HashMap<String, usize>,
    pub calls: Vec<Regex>,
    pub ranges: Vec<(Regex, Vec<String>)>,
    pub scope_numbers: std::cell::RefCell<Option<HashMap<String, Vec<i64>>>>,
    pub numbers_above: std::cell::RefCell<BTreeSet<String>>,
    pub rotary_state: std::cell::RefCell<RotaryState>,
    pub system_variables: Option<Regex>,
    pub continuation_start: Option<Regex>,
    pub system_from: Option<i64>,
    pub first_line: std::cell::Cell<Option<i64>>,
    pub needs: std::cell::RefCell<Vec<Need>>,
    pub blank_noted: std::cell::Cell<bool>,
    pub increment_travels_shift: bool,
    pub shift_pending: std::cell::RefCell<BTreeSet<String>>,
    pub tcp_table: bool,
    pub tcp_noted: std::cell::Cell<bool>,
    pub cycle_r_with: Vec<String>,
    pub feed_choices: Vec<Json>,
    pub presets: Vec<Json>,
    machine: std::cell::RefCell<Option<(usize, Rc<Json>)>>,
    reads: std::cell::RefCell<ReadCache>,
}

impl GeomData {
    pub fn new(tracker: &PathTracker) -> GeomData {
        let profile = dict(tracker.profile);
        let codes: Vec<(usize, &Json)> = tracker
            .codes
            .iter()
            .enumerate()
            .filter(|(_, entry)| entry.as_obj().is_some())
            .collect();
        let addresses = dict(profile.get("addresses"));
        let twins = modal::incremental_axes(profile);
        let listed = upper_strs(addresses.get("axes"));
        let mut axes: BTreeSet<String> = listed.iter().cloned().collect();
        axes.extend(twins.iter().map(|(twin, _)| twin.clone()));
        let angular: BTreeSet<String> = upper_strs(addresses.get("angular")).into_iter().collect();
        let is_twin = |word: &str| twins.iter().any(|(twin, _)| twin == word);
        let mut rotary: BTreeSet<String> = listed
            .iter()
            .filter(|axis| angular.contains(*axis) && !is_twin(axis))
            .cloned()
            .collect();
        rotary.extend(
            twins
                .iter()
                .filter(|(_, axis)| angular.contains(axis))
                .map(|(twin, _)| twin.clone()),
        );
        let diameter: BTreeSet<String> = modal::diameter_axes(profile).into_iter().collect();
        let centre_words = upper_strs(addresses.get("arcCenter"))
            .into_iter()
            .filter(|word| path::centre_axis(word).is_some())
            .collect();
        let centre_absolute = addresses.get("arcCenterMode").as_str() == Some("absolute");
        let direction_words = modal::arc_direction_words_of(profile);
        let mut untouched = BTreeSet::new();
        for key in ["feed", "spindle", "tool", "rapid"] {
            if let Some(word) = addresses.get(key).as_str().filter(|w| !w.is_empty()) {
                untouched.insert(word.to_uppercase());
            }
        }
        if let Some(words) = dict(addresses.get("feedUnitWords")).as_obj() {
            untouched.extend(words.iter().map(|(key, _)| key.to_uppercase()));
        }
        untouched.extend(upper_strs(addresses.get("speedLimitWords")));
        untouched.extend(upper_strs(addresses.get("offsetWords")));
        let rapid = addresses
            .get("rapid")
            .as_str()
            .filter(|w| !w.is_empty())
            .map(str::to_uppercase);
        let mut rapid_spellings = BTreeSet::new();
        if let Some(rapid) = &rapid {
            rapid_spellings.insert(rapid.clone());
            for (_, entry) in &codes {
                if entry.get("code").as_str().unwrap_or("").to_uppercase() == *rapid {
                    for alias in entry.get("aliases").items() {
                        if let Some(alias) = alias.as_str() {
                            rapid_spellings.insert(
                                alias
                                    .to_uppercase()
                                    .split_whitespace()
                                    .collect::<Vec<_>>()
                                    .join(" "),
                            );
                        }
                    }
                }
            }
        }
        let spindle = addresses
            .get("spindle")
            .as_str()
            .filter(|w| !w.is_empty())
            .map(str::to_uppercase);
        let lathe = modal::machine_type_of(profile) == "lathe";
        let plane_codes = codes.iter().any(|(_, entry)| {
            sets(tracker, entry)
                .get("plane")
                .as_str()
                .is_some_and(|plane| path::plane_axes(plane).is_some())
        });
        let mut heads = BTreeSet::new();
        for (_, entry) in &codes {
            heads.insert(path::head_of(entry.get("code")));
            for alias in entry.get("aliases").items() {
                heads.insert(path::head_of(alias));
            }
        }
        heads.remove("");
        let mut all_families: Vec<(String, Vec<usize>)> = Vec::new();
        for (place, entry) in &codes {
            if let Some(code) = entry.get("code").as_str().filter(|code| code.contains(' ')) {
                let at = code.rfind(' ').unwrap_or(0);
                let (name, number) = (&code[..at], &code[at + 1..]);
                if is_digits(&number.replacen('.', "", 1)) {
                    let key = lex::normalize_code(name);
                    match all_families.iter_mut().find(|(known, _)| *known == key) {
                        Some((_, members)) => members.push(*place),
                        None => all_families.push((key, vec![*place])),
                    }
                }
            }
        }
        let families = all_families
            .into_iter()
            .filter(|(_, members)| {
                members
                    .iter()
                    .any(|place| is_cycle_run(tracker.entries[*place].sets))
            })
            .collect();
        let distance_groups = codes
            .iter()
            .filter(|(_, e)| {
                matches!(
                    sets(tracker, e).get("distance").as_str(),
                    Some("absolute") | Some("incremental")
                )
            })
            .filter_map(|(_, e)| e.get("group").as_str().map(str::to_string))
            .collect();
        let contour_groups = codes
            .iter()
            .filter(|(_, e)| !e.get("contour").is_null())
            .filter_map(|(_, e)| e.get("group").as_str().map(str::to_string))
            .collect();
        let fmt = lex::number_format_of(profile);
        let axis_of = |address: &str| -> Option<String> {
            let word = address.to_uppercase();
            if let Some((_, axis)) = twins.iter().find(|(twin, _)| *twin == word) {
                return Some(axis.clone());
            }
            axes.contains(&word).then_some(word)
        };
        // address -> (groups, first entry), in the order first met.
        let mut owners: Vec<(String, BTreeSet<Option<String>>, Option<usize>)> = Vec::new();
        for (place, entry) in &codes {
            let group = entry.get("group").as_str().map(str::to_string);
            let positions = modal::axis_words_of(entry).is_some();
            for param in params(entry) {
                let address = param_address(param);
                let at = match owners.iter().position(|(known, _, _)| *known == address) {
                    Some(at) => at,
                    None => {
                        owners.push((address.clone(), BTreeSet::new(), None));
                        owners.len() - 1
                    }
                };
                let slot = &mut owners[at];
                slot.1.insert(group.clone());
                if group.as_deref() == Some("motion")
                    || !sets(tracker, entry).get("cycle").is_null()
                {
                    slot.1.insert(Some("motion or cycle".to_string()));
                }
                if positions || axis_of(param.get("address").as_str().unwrap_or("")).is_some() {
                    slot.1.insert(Some("axis words".to_string()));
                }
                let keep_first = match slot.2 {
                    None => false,
                    Some(first) => {
                        !(tracker.codes[first].get("group").as_str() == Some("nonmodal")
                            && group.as_deref() != Some("nonmodal"))
                    }
                };
                if !keep_first {
                    slot.2 = Some(*place);
                }
            }
        }
        for slot in owners.iter_mut() {
            let (_, groups, entry) = slot;
            if let Some(place) = entry {
                let group = tracker.codes[*place].get("group").as_str();
                if groups.contains(&Some("nonmodal".to_string()))
                    && groups.len() == 2
                    && !groups.contains(&None)
                    && group != Some("nonmodal")
                {
                    *groups = [group.map(str::to_string)].into_iter().collect();
                }
            }
        }
        let group_params = owners
            .into_iter()
            .filter(|(_, groups, entry)| {
                groups.len() == 1 && !groups.contains(&None) && entry.is_some()
            })
            .map(|(address, _, entry)| (address, entry.unwrap_or(0)))
            .collect();
        let mut own_params = HashMap::new();
        for (place, entry) in &codes {
            if let Some(code) = entry.get("code").as_str() {
                if param_db(&[*entry], code).is_some() {
                    own_params.insert(code.to_uppercase(), *place);
                }
            }
        }
        let patterns = &tracker.cp.patterns;
        let calls = call_rules(patterns);
        let ranges = patterns
            .references
            .iter()
            .filter(|(_, addresses)| addresses.len() == 2)
            .map(|(regex, addresses)| {
                (
                    regex.clone(),
                    addresses.iter().map(|a| a.to_uppercase()).collect(),
                )
            })
            .collect();
        let syntax = dict(profile.get("syntax"));
        let system_from = match syntax.get("systemVariableNumbers") {
            Json::Int(first) if *first > 0 => Some(*first),
            _ => None,
        };
        let cycle_r_with = syntax
            .get("cycleRAbsoluteWith")
            .items()
            .iter()
            .filter_map(|v| v.as_str().map(str::to_string))
            .collect();
        let decl = dict(profile.get("machineParams"));
        let number_input = dict(decl.get("numberInput"));
        let feed_choices = dict(number_input.get("pointlessFeeds"))
            .get("choices")
            .items()
            .iter()
            .filter(|c| c.as_obj().is_some())
            .cloned()
            .collect();
        let presets = number_input
            .get("presets")
            .items()
            .iter()
            .filter(|p| p.as_obj().is_some() && p.get("value").as_obj().is_some())
            .map(|p| {
                let mut preset = crate::json::Obj::new();
                preset.insert("numberInput", p.get("value").clone());
                Json::Obj(preset)
            })
            .collect();
        GeomData {
            twins: twins.clone(),
            axes: axes.clone(),
            angular,
            rotary,
            diameter,
            centre_words,
            centre_absolute,
            direction_words,
            untouched,
            rapid,
            rapid_spellings,
            spindle,
            lathe,
            plane_codes,
            heads,
            families,
            distance_groups,
            contour_groups,
            fmt,
            group_params,
            own_params,
            calls,
            ranges,
            scope_numbers: std::cell::RefCell::new(None),
            numbers_above: std::cell::RefCell::new(BTreeSet::new()),
            rotary_state: std::cell::RefCell::new(RotaryState::new(profile)),
            system_variables: patterns.system_variables.clone(),
            continuation_start: patterns.continuation_start.clone(),
            system_from,
            first_line: std::cell::Cell::new(None),
            needs: std::cell::RefCell::new(Vec::new()),
            blank_noted: std::cell::Cell::new(false),
            increment_travels_shift: syntax.get("incrementTravelsShift").is_true(),
            shift_pending: std::cell::RefCell::new(BTreeSet::new()),
            tcp_table: syntax.get("tcpTableCoordinates").is_true(),
            tcp_noted: std::cell::Cell::new(false),
            cycle_r_with,
            feed_choices,
            presets,
            machine: std::cell::RefCell::new(None),
            reads: std::cell::RefCell::new(HashMap::new()),
        }
    }

    /// `machine_params(context)`, read once per context.
    pub fn machine_of(&self, context: &Json) -> Rc<Json> {
        let key = context as *const Json as usize;
        let mut held = self.machine.borrow_mut();
        if let Some((known, machine)) = held.as_ref() {
            if *known == key {
                return machine.clone();
            }
        }
        let machine = Rc::new(machine::machine_params(context));
        *held = Some((key, machine.clone()));
        self.reads.borrow_mut().clear();
        machine
    }

    /// `resolve_value(literal, cls, machine_of(context), profile, units)`, remembered.
    pub fn resolve(
        &self,
        literal: &lex::NumericLiteral,
        cls: &str,
        context: &Json,
        profile: &Json,
        units: &str,
    ) -> (Option<String>, Vec<machine::Reading>) {
        if cls == "count" {
            return (None, Vec::new());
        }
        let machine = self.machine_of(context);
        let key = (
            context as *const Json as usize,
            literal.raw.clone(),
            literal.has_point,
            cls.to_string(),
            units.to_string(),
        );
        if let Some(found) = self.reads.borrow().get(&key) {
            return found.clone();
        }
        let found = machine::resolve_value(literal, Some(cls), &machine, profile, units);
        let mut reads = self.reads.borrow_mut();
        if reads.len() > 4096 {
            reads.clear();
        }
        reads.insert(key, found.clone());
        found
    }

    /// Some code of the database starts with the letters of `address`.
    pub fn has_head(&self, address: &str) -> bool {
        self.heads.contains(&head_text(address))
    }

    /// The value of a `1` written like the word on `machine`.
    pub fn unit_of(
        &self,
        has_point: bool,
        cls: &str,
        machine: &Json,
        units: &str,
    ) -> Option<Decimal> {
        let probe = lex::parse_number(if has_point { "1." } else { "1" })?;
        path::dec(machine::value_of(&probe, Some(cls), machine, units).as_deref())
    }

    /// `machine` reads a word with a point of this class exactly as written.
    pub fn reads_as_written(
        &self,
        has_point: bool,
        cls: &str,
        machine: &Json,
        units: &str,
    ) -> bool {
        if !(has_point
            && cls != "increment"
            && self.unit_of(has_point, cls, machine, units).is_some())
        {
            return false;
        }
        let params = if machine.get("params").as_obj().is_some() {
            machine.get("params")
        } else {
            machine
        };
        let number_input = params.get("numberInput");
        if number_input.as_obj().is_none() {
            return true;
        }
        let entry = dict(dict(number_input.get("classes")).get(cls));
        let mode = if !entry.get("mode").is_null() {
            entry.get("mode")
        } else {
            number_input.get("mode")
        };
        matches!(mode.as_str(), Some("calculator") | Some("increment"))
    }

    /// Every preset of the profile writes a result back as `machine` does.
    pub fn writes_alike(&self, has_point: bool, cls: &str, machine: &Json, units: &str) -> bool {
        if as_written_everywhere(has_point, cls, &self.presets) {
            return true;
        }
        match self.unit_of(has_point, cls, machine, units) {
            Some(mine) if mine != int(1) => self
                .presets
                .iter()
                .all(|preset| self.unit_of(has_point, cls, preset, units).as_ref() == Some(&mine)),
            _ => false,
        }
    }

    pub fn axis_of(&self, address: &str) -> Option<String> {
        let word = address.to_uppercase();
        if let Some((_, axis)) = self.twins.iter().find(|(twin, _)| *twin == word) {
            return Some(axis.clone());
        }
        self.axes.contains(&word).then_some(word)
    }

    pub fn is_twin(&self, word: &str) -> bool {
        self.twins.iter().any(|(twin, _)| twin == word)
    }

    pub fn family(&self, name: &str) -> Option<&Vec<usize>> {
        self.families
            .iter()
            .find(|(known, _)| known == name)
            .map(|(_, members)| members)
    }
}

/// Makes sure the tracker carries its [`GeomData`] (`_data`).
pub fn ensure_data(tracker: &mut PathTracker) {
    let fresh = match tracker.ext.get(DATA_KEY) {
        Some(found) => !found.is::<GeomData>(),
        None => true,
    };
    if fresh {
        let data = GeomData::new(tracker);
        tracker.put_ext(DATA_KEY, Box::new(data));
    }
}

/// The tracker's [`GeomData`]; [`ensure_data`] first.
pub fn data_of<'t>(tracker: &'t PathTracker) -> &'t GeomData {
    tracker
        .ext
        .get(DATA_KEY)
        .and_then(|found| found.downcast_ref::<GeomData>())
        .expect("ensure_data before data_of")
}

/// `_data(tracker)`: the tracker's [`GeomData`], made on first use.
pub fn data<'t>(tracker: &'t mut PathTracker) -> &'t GeomData {
    ensure_data(tracker);
    data_of(tracker)
}

/// D6-7, SD42440: what a line leaves for the blocks after it (`observe`).
pub fn observe(step: &Step, tracker: &mut PathTracker) {
    ensure_data(tracker);
    observe_in(step, data_of(tracker));
}

pub fn observe_in(step: &Step, data: &GeomData) {
    if !data.increment_travels_shift {
        return;
    }
    if shifts_zero(step) {
        let linear = linear_axes(data);
        let written = absolute_axes(step);
        *data.shift_pending.borrow_mut() = linear.difference(&written).cloned().collect();
        return;
    }
    let pending = !data.shift_pending.borrow().is_empty();
    if pending {
        let written = absolute_axes(step);
        if !written.is_empty() {
            let mut held = data.shift_pending.borrow_mut();
            *held = held.difference(&written).cloned().collect();
        }
    }
}

/// Whether `step` carries a code that shifts the zero point or changes the work offset.
fn shifts_zero(step: &Step) -> bool {
    step.entries.iter().any(|(entry, _, _)| {
        let entry = dict(entry);
        entry.get("shift").is_true() || entry.get("group").as_str() == Some("offset")
    })
}

/// The axes a change of the zero point shifts: every axis but the rotary ones and the twins.
fn linear_axes(data: &GeomData) -> BTreeSet<String> {
    data.axes
        .iter()
        .filter(|a| !data.rotary.contains(*a) && !data.is_twin(a))
        .cloned()
        .collect()
}

/// The axes a move `step` writes absolutely.
fn absolute_axes(step: &Step) -> BTreeSet<String> {
    if step.kind != "move" {
        return BTreeSet::new();
    }
    step.reads
        .iter()
        .filter(|r| r.incremental == Some(false) && r.value.is_some())
        .map(|r| r.axis.clone())
        .collect()
}

// ---------------------------------------------------------------------------
// One block, as roles_of and refusals_of read it
// ---------------------------------------------------------------------------

/// A word made up for a value the tokenizer does not give as one (`_synthetic`).
pub fn synthetic(
    text: &str,
    start: usize,
    end: usize,
    address: &str,
    value_text: &str,
    literal: Option<lex::NumericLiteral>,
) -> Token {
    Token {
        kind: Kind::Word,
        start,
        end,
        text: text.to_string(),
        address: Some(address.to_string()),
        value_text: Some(value_text.to_string()),
        value: literal,
        incremental: false,
        index: None,
        mark: None,
    }
}

/// The arguments of a call as written with their spans (in characters) in `text`.
pub fn split_arguments(text: &str) -> Vec<(String, usize, usize)> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut depth = 0i64;
    let mut quoted = false;
    let mut start = 0usize;
    let push = |out: &mut Vec<(String, usize, usize)>, start: usize, end: usize| {
        let piece: String = chars[start..end].iter().collect();
        let lstripped = piece.trim_start();
        let lead = piece.chars().count() - lstripped.chars().count();
        let stripped = piece.trim();
        let length = stripped.chars().count();
        out.push((stripped.to_string(), start + lead, start + lead + length));
    };
    for (i, ch) in chars.iter().enumerate() {
        if *ch == '"' {
            quoted = !quoted;
        } else if quoted {
            continue;
        } else if *ch == '(' || *ch == '[' {
            depth += 1;
        } else if *ch == ')' || *ch == ']' {
            depth -= 1;
        } else if *ch == ',' && depth == 0 {
            push(&mut out, start, i);
            start = i + 1;
        }
    }
    push(&mut out, start, chars.len());
    out
}

/// What one step says, read once for [`roles_of`], [`refusals_of`] and [`notes_of`].
pub struct Block<'s, 'a> {
    pub step: &'s Step<'a>,
    pub tracker: &'s PathTracker<'a>,
    pub data: &'s GeomData,
    pub tokens: &'s [Token],
    /// Code token place -> (entry, canonical code).
    pub codes: BTreeMap<usize, (&'a Json, String)>,
    pub consumed: BTreeSet<usize>,
    pub unknown_family: Vec<String>,
    pub entries: Vec<&'a Json>,
    pub cycle_block: Option<i64>,
    pub motion_written: bool,
    pub motion: Option<&'a Json>,
    pub arc: Option<&'a Json>,
    pub cycles: Vec<&'a Json>,
    pub call_entries: Vec<&'a Json>,
    pub judged: Vec<&'a Json>,
    pub defined: Option<&'a Json>,
    pub in_force: Vec<Ent<'a>>,
    pub data_entries: Vec<&'a Json>,
    pub words_are_data: bool,
    /// The codes whose axis words are positions of the machine: written in the block, and the
    /// code that selected the machine coordinate system (Okuma `G15 H0`).
    pub machine_entries: Vec<&'a Json>,
    /// Every position of the block is in the machine coordinate system.
    pub in_machine: bool,
    /// The block writes the level the drilling cycles return to (Okuma `G71`).
    pub return_level: bool,
    pub pole_set: bool,
    pub blank: bool,
    pub pole_use: bool,
    pub plane: Option<String>,
    pub off_turning_plane: Option<String>,
    pub tool_axis: String,
    pub distance: String,
    pub units: String,
}

impl<'s, 'a> Block<'s, 'a> {
    pub fn new(
        step: &'s Step<'a>,
        tracker: &'s PathTracker<'a>,
        data: &'s GeomData,
    ) -> Block<'s, 'a> {
        let interp = &tracker.interp;
        let tokens: &[Token] = &step.tokens;
        let mut codes = BTreeMap::new();
        let mut consumed = BTreeSet::new();
        let mut unknown_family = Vec::new();
        read_codes(
            tracker,
            data,
            tokens,
            &mut codes,
            &mut consumed,
            &mut unknown_family,
        );
        let entries: Vec<&'a Json> = codes.values().map(|(entry, _)| *entry).collect();
        let cycle_block = modal::block_cycle_of(&entries, tokens);
        let motion_code = interp.group_code("motion").map(str::to_string);
        let written_motion: Vec<&'a Json> = entries
            .iter()
            .filter(|e| {
                e.get("group").as_str() == Some("motion")
                    && (sets(tracker, e).get("motion").truthy()
                        || sets(tracker, e).get("path").truthy())
            })
            .copied()
            .collect();
        let motion_written = !written_motion.is_empty();
        let in_force_motion = motion_code.as_deref().and_then(|code| interp.entry(code));
        let motion = written_motion.last().copied().or(in_force_motion);
        let arc = motion.filter(|m| sets(tracker, m).get("path").as_str() == Some("arc"));
        let cycle_entry = step
            .cycle
            .as_deref()
            .filter(|c| !c.is_empty())
            .and_then(|c| interp.entry(c));
        let active_entry = interp
            .active_cycle()
            .filter(|c| !c.is_empty())
            .and_then(|c| interp.entry(c));
        let mut cycles: Vec<&'a Json> = Vec::new();
        for entry in entries.iter().copied().chain(cycle_entry) {
            if is_cycle_run(sets(tracker, entry))
                && !cycles.iter().any(|known| same_json(known, entry))
            {
                cycles.push(entry);
            }
        }
        let call_entries = entries
            .iter()
            .filter(|e| {
                matches!(
                    sets(tracker, e).get("cycle").as_str(),
                    Some("call") | Some("call-modal")
                )
            })
            .copied()
            .collect();
        let judged = cycles
            .iter()
            .filter(|e| {
                matches!(
                    sets(tracker, e).get("cycle").as_str(),
                    Some("start") | Some("define")
                )
            })
            .copied()
            .collect();
        let defined = interp
            .defined_cycle()
            .filter(|c| !c.code.is_empty())
            .and_then(|c| interp.entry(&c.code));
        let mut in_force: Vec<Ent<'a>> = [in_force_motion, active_entry]
            .into_iter()
            .flatten()
            .filter(|e| !entries.iter().any(|known| same_json(known, e)))
            .map(Ent::Db)
            .collect();
        let mut groups = crate::json::Obj::new();
        for (group, value) in interp.groups() {
            let mut held = crate::json::Obj::new();
            held.insert("code", Json::Str(value.code.clone()));
            groups.insert(group.as_str(), Json::Obj(held));
        }
        let lent = machine::arc_centre_modes(
            &Json::Obj(groups),
            |code| interp.entry(code),
            tracker.profile,
            &entries,
        );
        in_force.extend(lent.into_iter().map(|e| Ent::Lent(Rc::new(e))));
        let data_entries = entries
            .iter()
            .filter(|e| modal::axis_words_of(e) == Some("data"))
            .copied()
            .collect();
        let words_are_data = entries.iter().any(|e| tracker.entries.of(e).words_are_data);
        let system = interp
            .machine_system()
            .and_then(|system| interp.entry(&system.code));
        let mut machine_entries: Vec<&'a Json> = entries
            .iter()
            .filter(|e| modal::axis_words_of(e) == Some("machine"))
            .copied()
            .collect();
        if let Some(system) = system.filter(|e| !contains_json(&machine_entries, e)) {
            machine_entries.push(system);
        }
        let in_machine = system.is_some();
        let return_level = entries.iter().any(|e| tracker.entries.of(e).return_level);
        let pole_set = entries
            .iter()
            .any(|e| e.get("pole").as_str() == Some("set"));
        let blank = entries.iter().any(|e| e.get("blank").is_true());
        let pole_use = entries
            .iter()
            .any(|e| e.get("pole").as_str() == Some("use"));
        let plane_now = interp.plane();
        let mut plane = path::plane_axes(plane_now).map(|_| plane_now.to_string());
        if plane.is_none() && data.lathe && !data.plane_codes {
            plane = Some("ZX".to_string());
        }
        let mut off_turning_plane = None;
        if data.lathe && !data.plane_codes && !path::turning_plane_in_force(interp) {
            off_turning_plane = Some(
                interp
                    .group_code("plane")
                    .map(str::to_string)
                    .unwrap_or_else(|| "None".to_string()),
            );
        }
        let tool_axis = path::plane_normal(plane.as_deref().unwrap_or("XY"))
            .unwrap_or("Z")
            .to_string();
        let distance = interp.distance().to_string();
        let units = match step.units.as_deref() {
            Some(units @ ("mm" | "inch")) => units.to_string(),
            _ => match interp.units().value.as_str() {
                units @ ("mm" | "inch") => units.to_string(),
                _ => "mm".to_string(),
            },
        };
        Block {
            step,
            tracker,
            data,
            tokens,
            codes,
            consumed,
            unknown_family,
            entries,
            cycle_block,
            motion_written,
            motion,
            arc,
            cycles,
            call_entries,
            judged,
            defined,
            in_force,
            data_entries,
            words_are_data,
            machine_entries,
            in_machine,
            return_level,
            pole_set,
            blank,
            pole_use,
            plane,
            off_turning_plane,
            tool_axis,
            distance,
            units,
        }
    }

    /// The block as written, for a finding (a cleaned and cut copy of its text).
    pub fn written(&self) -> String {
        quote(
            &self
                .tokens
                .iter()
                .map(|t| t.text.as_str())
                .collect::<String>(),
        )
    }

    /// Every modal code in force, by group.
    pub fn in_force_all(&self) -> Vec<&'a Json> {
        self.tracker
            .interp
            .groups()
            .iter()
            .filter_map(|(_, value)| self.tracker.interp.entry(&value.code))
            .collect()
    }

    /// The tracker's reading of the word at `place`.
    pub fn read(&self, place: Option<usize>) -> Option<&'s path::WordRead> {
        let place = place?;
        self.step.reads.iter().rev().find(|r| r.token == place)
    }

    /// The keyword tokens of the block.
    pub fn keywords(&self) -> Vec<&'s Token> {
        self.tokens
            .iter()
            .filter(|t| t.kind == Kind::Keyword)
            .collect()
    }

    pub fn has_keywords(&self) -> bool {
        self.tokens.iter().any(|t| t.kind == Kind::Keyword)
    }

    /// `param(address, extra)`: over the block's entries, `extra` and those in force.
    pub fn param(&self, address: &str, extra: &[&'a Json]) -> Option<(Ent<'a>, &Json)> {
        if let Some((entry, param)) = param_db(&self.entries, address) {
            return Some((Ent::Db(entry), param));
        }
        if let Some((entry, param)) = param_db(extra, address) {
            return Some((Ent::Db(entry), param));
        }
        param_ent(&self.in_force, address).map(|(entry, param)| (entry.clone(), param))
    }

    /// `number_class(address, entries)`: `number_class_of` with the block's state.
    pub fn number_class(&self, address: &str, entries: Option<&[&Json]>) -> Option<String> {
        let interp = &self.tracker.interp;
        let in_force: Vec<&Json> = self.in_force.iter().map(Ent::json).collect();
        machine::number_class_of(
            address,
            self.tracker.profile,
            interp.feed_unit(),
            entries.unwrap_or(&self.entries),
            interp.pitch_feed(),
            &in_force,
            self.cycle_block,
        )
    }

    /// How an axis word is read (`incremental`).
    pub fn incremental(&self, token: &Token, place: Option<usize>, address: &str) -> Option<bool> {
        if let Some(read) = self.read(place) {
            if let Some(incremental) = read.incremental {
                return Some(incremental);
            }
        }
        if self.data.is_twin(address) || token.incremental {
            return Some(true);
        }
        let (_, function) = path::literal_of(token);
        if let Some(function) = function {
            return Some(function == "incremental");
        }
        match self.distance.as_str() {
            "incremental" => Some(true),
            "absolute" => Some(false),
            _ => None,
        }
    }

    /// The word is absolute or incremental only because of the distance mode in force.
    pub fn mode_from_distance(&self, token: &Token, address: &str) -> bool {
        if self.data.is_twin(address) || token.incremental {
            return false;
        }
        path::literal_of(token).1.is_none()
    }

    /// Q4-5: the distance mode is not known, or only assumed from the profile's default.
    pub fn distance_assumed(&self) -> bool {
        let known = matches!(self.distance.as_str(), "absolute" | "incremental");
        if self.data.distance_groups.is_empty() {
            return !known;
        }
        if !known {
            return true;
        }
        for group in &self.data.distance_groups {
            if let Some((_, found)) = self
                .tracker
                .interp
                .groups()
                .iter()
                .find(|(name, _)| name == group)
            {
                if found.assumed && found.from.as_deref() != Some("machine") {
                    return true;
                }
            }
        }
        false
    }
}

fn read_codes<'a>(
    tracker: &PathTracker<'a>,
    data: &GeomData,
    tokens: &[Token],
    codes: &mut BTreeMap<usize, (&'a Json, String)>,
    consumed: &mut BTreeSet<usize>,
    unknown_family: &mut Vec<String>,
) {
    let interp = &tracker.interp;
    for (i, token) in tokens.iter().enumerate() {
        match token.kind {
            Kind::Word => {
                let address = token.address.as_deref().unwrap_or("").to_uppercase();
                if address.is_empty() || !data.has_head(&address) || modal::is_assignment(token) {
                    continue;
                }
                let code = format!("{}{}", address, token.value_text.as_deref().unwrap_or(""));
                if let Some(entry) = interp.entry(&code) {
                    codes.insert(i, (entry, canonical(entry, &code)));
                }
            }
            Kind::Call => {
                let address = token.address.as_deref().unwrap_or("");
                if let Some(entry) = interp.entry(address) {
                    codes.insert(i, (entry, canonical(entry, address)));
                }
            }
            Kind::Keyword => {
                let name = token
                    .address
                    .clone()
                    .filter(|address| !address.is_empty())
                    .unwrap_or_else(|| token.text.clone());
                let mut number = token.value_text.clone();
                if number.is_none() {
                    let next = tokens[i + 1..]
                        .iter()
                        .enumerate()
                        .find(|(_, t)| t.kind != Kind::Whitespace);
                    if let Some((at, next)) = next {
                        if next.kind == Kind::Word
                            && next.address.is_none()
                            && next.value_text.is_some()
                        {
                            number = next.value_text.clone();
                            consumed.insert(i + 1 + at);
                        }
                    }
                }
                let mut entry = None;
                if let Some(number) = &number {
                    entry = interp.entry(&format!("{} {}", name, number));
                    if entry.is_none() {
                        if let Some((whole, _)) = number.split_once('.') {
                            if is_digits(whole) {
                                entry = interp.entry(&format!("{} {}", name, whole));
                            }
                        }
                    }
                    if entry.is_none() && data.family(&lex::normalize_code(&name)).is_some() {
                        unknown_family.push(format!("{} {}", lex::py_strip(&name), number));
                    }
                }
                if entry.is_none() {
                    entry = interp.entry(&name);
                }
                if let Some(entry) = entry {
                    codes.insert(i, (entry, canonical(entry, &name)));
                }
            }
            _ => {}
        }
    }
}

/// `_block_of(step, tracker)`.
pub fn block_of<'s, 'a>(step: &'s Step<'a>, tracker: &'s PathTracker<'a>) -> Block<'s, 'a> {
    Block::new(step, tracker, data_of(tracker))
}

// ---------------------------------------------------------------------------
// The roles (contract items 1, 2)
// ---------------------------------------------------------------------------

/// The number class a role gives its word where the profile does not list the address.
fn role_class(role: &str) -> Option<&'static str> {
    match role {
        "polar-angle" | "polar-angle-inc" => Some("angle"),
        "polar-radius" | "polar-radius-inc" | "radius" => Some("length"),
        "turns" => Some("count"),
        _ => None,
    }
}

fn kept_role(number_class: Option<&str>) -> &'static str {
    if matches!(number_class, Some("length") | Some("increment")) {
        "length"
    } else {
        "untouched"
    }
}

/// The number class a parameter declares; the feed marker `feed` is none.
fn class_of_param(param: Option<&Json>) -> Option<String> {
    let unit = dict(param.unwrap_or(&NULL)).get("unit").as_str()?;
    (unit != "feed").then(|| unit.to_string())
}

/// `(role, axis, entry)` of one word with an address (`_classify`).
fn classify<'a>(
    block: &Block<'_, 'a>,
    token: &Token,
    place: Option<usize>,
) -> (&'static str, Option<String>, Option<Ent<'a>>) {
    let data = block.data;
    let address = token.address.as_deref().unwrap_or("").to_uppercase();
    let value_text = token.value_text.as_deref().unwrap_or("");
    let assignment = modal::is_assignment(token);

    if !assignment {
        let word = format!("{}{}", address, value_text);
        if data.direction_words.iter().any(|(known, _)| *known == word) {
            return ("direction", None, None);
        }
    }
    if value_text.is_empty() {
        if data.untouched.contains(&address) {
            return ("untouched", None, None);
        }
        if block.blank && data.axis_of(&address).is_some() {
            return ("untouched", None, None);
        }
        return ("unknown", None, None);
    }
    let axis = data.axis_of(&address);

    if block.words_are_data {
        return ("data", None, block.data_entries.first().map(|e| Ent::Db(e)));
    }
    if block.pole_set && axis.is_some() {
        let incremental = block.incremental(token, place, &address);
        let role = if incremental == Some(true) {
            "pole-inc"
        } else {
            "pole"
        };
        return (role, axis, None);
    }
    if block.return_level && axis.is_some() {
        // The level the drilling cycles return to: absolute in every distance mode. A level on
        // another axis belongs to cycles outside the XY plane, which no transform changes.
        return if axis.as_deref() == Some("Z") {
            ("tool-axis", axis, None)
        } else {
            ("cycle-position", None, None)
        };
    }
    if !block.data_entries.is_empty() {
        let found = param_db(&block.data_entries, &address);
        if axis.is_some() || found.is_some() {
            let entry = found.map(|(e, _)| e).unwrap_or(block.data_entries[0]);
            return ("data", None, Some(Ent::Db(entry)));
        }
    }
    if !block.machine_entries.is_empty() && axis.is_some() {
        return ("data", None, Some(Ent::Db(block.machine_entries[0])));
    }

    if address == path::POLAR_RADIUS {
        let role = if token.incremental {
            "polar-radius-inc"
        } else {
            "polar-radius"
        };
        return (role, None, None);
    }
    if address == path::POLAR_ANGLE {
        let role = if token.incremental {
            "polar-angle-inc"
        } else {
            "polar-angle"
        };
        return (role, None, None);
    }
    if let Some(arc) = block.arc {
        if address == path::TURNS_WORD {
            return ("turns", None, Some(Ent::Db(arc)));
        }
        if address == path::ANGLE_WORD {
            return ("arc-angle", None, Some(Ent::Db(arc)));
        }
    }

    if !block.cycles.is_empty() {
        let found = param_db(&block.cycles, &address);
        if axis.is_some() {
            let incremental = block.incremental(token, place, &address);
            let role = if incremental == Some(true) {
                "point-inc"
            } else {
                "cycle-position"
            };
            let entry = found.map(|(e, _)| e).unwrap_or(block.cycles[0]);
            return (role, axis, Some(Ent::Db(entry)));
        }
        if let Some((entry, param)) = found {
            match modal::position_of(param) {
                Some("tool-axis") => {
                    let incremental = block.incremental(token, place, &address);
                    let role = if incremental == Some(true) {
                        "point-inc"
                    } else {
                        "tool-axis"
                    };
                    return (role, Some(block.tool_axis.clone()), Some(Ent::Db(entry)));
                }
                Some("other") => return ("cycle-position", None, Some(Ent::Db(entry))),
                Some("mode") => return ("data", None, Some(Ent::Db(entry))),
                _ => {
                    let cls = block.number_class(&address, None);
                    return (kept_role(cls.as_deref()), None, Some(Ent::Db(entry)));
                }
            }
        }
    }

    if let Some(arc) = block.arc {
        let found = param_db(&[arc], &address);
        if let Some((_, param)) = found {
            if let Some(coordinate) = param.get("axis").as_str().filter(|a| !a.is_empty()) {
                let incremental = block.incremental(token, place, &address);
                let role = if incremental == Some(true) {
                    "centre-inc"
                } else {
                    "centre"
                };
                return (role, Some(coordinate.to_uppercase()), Some(Ent::Db(arc)));
            }
        }
        if data.centre_words.contains(&address)
            && block.number_class(&address, None).as_deref() == Some("length")
        {
            let (_, function) = path::literal_of(token);
            let absolute =
                function == Some("absolute") || (function.is_none() && data.centre_absolute);
            let role = if absolute { "centre" } else { "centre-inc" };
            let axis = path::centre_axis(&address).map(str::to_string);
            return (role, axis, Some(Ent::Db(arc)));
        }
        if path::RADIUS_WORDS.contains(&address.as_str()) {
            return ("radius", None, Some(Ent::Db(arc)));
        }
        if found.is_some()
            && axis.is_none()
            && path::declared_radius(Some(arc)).as_deref() == Some(address.as_str())
            && block.number_class(&address, None).as_deref() == Some("length")
        {
            return ("radius", None, Some(Ent::Db(arc)));
        }
    }

    if axis.is_some() {
        let incremental = block.incremental(token, place, &address);
        let role = if incremental == Some(true) {
            "point-inc"
        } else {
            "point"
        };
        return (role, axis, None);
    }

    if data.untouched.contains(&address) {
        return ("untouched", None, None);
    }
    if let Some(spindle) = &data.spindle {
        if assignment && address.starts_with(spindle.as_str()) {
            return ("untouched", None, None);
        }
    }
    if let Some((entry, param)) = block.param(&address, &[]) {
        if let Some(coordinate) = param.get("axis").as_str().filter(|a| !a.is_empty()) {
            if let Some(axis) = data.axis_of(&coordinate.to_uppercase()) {
                if block.incremental(token, place, &address) == Some(false) {
                    return ("cycle-position", Some(axis), Some(entry));
                }
                return ("cycle-position", None, Some(entry));
            }
        }
        let cls = block.number_class(&address, None);
        return (kept_role(cls.as_deref()), None, Some(entry));
    }
    if data.angular.contains(&address) {
        return ("untouched", None, None);
    }
    let owner = data.group_params.get(&address).or_else(|| {
        if assignment {
            data.own_params.get(&address)
        } else {
            None
        }
    });
    if let Some(place) = owner {
        let owner = &block.tracker.codes[*place];
        let cls = block.number_class(&address, Some(&[owner]));
        return (kept_role(cls.as_deref()), None, Some(Ent::Db(owner)));
    }
    ("unknown", None, None)
}

/// The arguments of a cycle written as a call (`CYCLE81(10,0,2,-5)`), by position.
fn call_roles<'a>(block: &Block<'_, 'a>, token: &Token, entry: &'a Json) -> Vec<WordRole<'a>> {
    let text = token.value_text.as_deref().unwrap_or("");
    let chars: Vec<char> = token.text.chars().collect();
    let offset = match chars.iter().position(|c| *c == '(') {
        Some(offset) => offset,
        None => return Vec::new(),
    };
    let length = text.chars().count();
    let from = (offset + 1).min(chars.len());
    let to = (offset + 1 + length).min(chars.len());
    if chars[from..to].iter().collect::<String>() != text {
        return Vec::new();
    }
    let base = token.start + offset + 1;
    let declared = params(entry);
    let mut out = Vec::new();
    for (position, (arg, start, end)) in split_arguments(text).into_iter().enumerate() {
        let position = position + 1;
        if arg.is_empty() {
            continue;
        }
        let param = declared.get(position - 1).copied();
        let literal = lex::parse_number(&arg);
        let address = match param {
            Some(param) => param_address(param),
            None => format!("#{}", position),
        };
        let made = synthetic(&arg, base + start, base + end, &address, &arg, literal);
        out.push(param_role(block, made, entry, param));
    }
    out
}

/// A cycle parameter that is not a word of its own (a call argument, a Klartext Q parameter).
fn param_role<'a>(
    block: &Block<'_, 'a>,
    token: Token,
    entry: &'a Json,
    param: Option<&Json>,
) -> WordRole<'a> {
    let role = |role: &'static str, axis: Option<String>, cls: Option<String>| WordRole {
        token: token.clone(),
        place: None,
        role,
        axis,
        number_class: cls,
        entry: Some(Ent::Db(entry)),
    };
    let param = match param {
        Some(param) => param,
        None => return role("unknown", None, None),
    };
    match modal::position_of(param) {
        Some("tool-axis") => {
            let cls = machine::number_class_of(
                &block.tool_axis,
                block.tracker.profile,
                block.tracker.interp.feed_unit(),
                &[],
                false,
                &[],
                None,
            );
            role("tool-axis", Some(block.tool_axis.clone()), cls)
        }
        Some("other") => role("cycle-position", None, None),
        Some("mode") => role("data", None, class_of_param(Some(param))),
        _ => {
            let cls = class_of_param(Some(param));
            role(kept_role(cls.as_deref()), None, cls)
        }
    }
}

/// A Klartext parameter written `Q203=+0`: its role, and the index of the token after it.
fn q_role<'a>(block: &Block<'_, 'a>, i: usize) -> (Option<WordRole<'a>>, usize) {
    let tokens = block.tokens;
    let count = tokens.len();
    let token = &tokens[i];
    let mut j = i + 1;
    while j < count && tokens[j].kind == Kind::Whitespace {
        j += 1;
    }
    if j >= count || tokens[j].kind != Kind::Operator || lex::py_strip(&tokens[j].text) != "=" {
        return (None, i + 1);
    }
    let mut k = j + 1;
    while k < count && tokens[k].kind == Kind::Whitespace {
        k += 1;
    }
    let end = unread::formula_end(tokens, k);
    let values: Vec<usize> = (k..end)
        .filter(|at| tokens[*at].kind != Kind::Whitespace)
        .collect();
    if values.is_empty() {
        return (None, end);
    }
    let defines: Vec<&'a Json> = block
        .judged
        .iter()
        .filter(|e| sets(block.tracker, e).get("cycle").as_str() == Some("define"))
        .copied()
        .collect();
    let owners: Vec<&'a Json> = if !defines.is_empty() {
        defines
    } else {
        match block.defined {
            Some(defined) if !block.has_keywords() => vec![defined],
            _ => Vec::new(),
        }
    };
    if owners.is_empty() {
        return (None, end);
    }
    let first = &tokens[values[0]];
    let last_at = values[values.len() - 1];
    let last = &tokens[last_at];
    let literal = if values.len() == 1 && first.kind == Kind::Word && first.address.is_none() {
        first.value.clone()
    } else {
        None
    };
    let text: String = tokens[i..=last_at]
        .iter()
        .map(|t| t.text.as_str())
        .collect();
    let name = lex::py_strip(&token.text).to_uppercase();
    let value_text: String = tokens[k..=last_at]
        .iter()
        .map(|t| t.text.as_str())
        .collect();
    let made = synthetic(&text, token.start, last.end, &name, &value_text, literal);
    let found = param_db(&owners, &name);
    (
        Some(param_role(block, made, owners[0], found.map(|(_, p)| p))),
        end,
    )
}

/// The words that a value of the block runs into (`X=DIA1Z5`, 5d-67), each with the role it has as
/// a word of its own, and the words of the positioning axes (`POS[Z]=40`, 5d-73): positions of their
/// axis that no command changes.
fn swallowed_roles<'a>(block: &Block<'_, 'a>) -> Vec<WordRole<'a>> {
    let names = block.tracker.names.as_deref();
    let mut out = Vec::new();
    let axis_of = |name: &str| {
        let axis = block.tracker.axes.axis_of(&name.to_uppercase());
        axis.map(str::to_string)
    };
    for (place, token) in block.tokens.iter().enumerate() {
        if let Some(axis) = unread::positioned_axis(token).and_then(axis_of) {
            let (token, place) = (token.clone(), Some(place));
            out.push(WordRole::of(token, place, "point", Some(&axis), None));
        }
        for word in unread::swallowed(token, names) {
            let value = word.value();
            let address = word.address.to_uppercase();
            let made = synthetic(word.text, token.start, token.end, &address, value, None);
            let (role, axis, entry) = match word.index.and_then(|_| axis_of(word.axis())) {
                Some(axis) => ("point", Some(axis), None),
                None => classify(block, &made, None),
            };
            out.push(WordRole {
                token: made,
                place: None,
                role,
                axis,
                number_class: None,
                entry,
            });
        }
    }
    out
}

/// The token at `i` is the leading mark of a line that continues the block above it.
fn continuation_mark(data: &GeomData, tokens: &[Token], i: usize) -> bool {
    let pattern = match &data.continuation_start {
        Some(pattern) => pattern,
        None => return false,
    };
    if tokens[..i].iter().any(|t| t.kind != Kind::Whitespace) {
        return false;
    }
    let text: Vec<char> = tokens[i].text.chars().collect();
    let length = tokens[i].text.trim_end().chars().count();
    match pattern.match_at(&text, 0) {
        Some(found) => found.end() >= length,
        None => false,
    }
}

/// A token the tokenizer leaves unread whose text is a one-shot marker code of the database.
fn marker_code(block: &Block, token: &Token) -> bool {
    let entry = match block.tracker.interp.entry(lex::py_strip(&token.text)) {
        Some(entry) if entry.as_obj().is_some() => entry,
        _ => return false,
    };
    if entry.get("group").as_str() != Some("nonmodal") {
        return false;
    }
    params(entry).is_empty()
        && !sets(block.tracker, entry).truthy()
        && modal::axis_words_of(entry).is_none()
}

/// Every word and every code of `step`, in written order, with its role (contract items 1, 2).
pub fn roles_of<'a>(step: &Step<'a>, tracker: &mut PathTracker<'a>) -> Vec<WordRole<'a>> {
    ensure_data(tracker);
    let tracker = &*tracker;
    roles_in(&block_of(step, tracker))
}

/// [`roles_of`] for a block already read.
pub fn roles_in<'a>(block: &Block<'_, 'a>) -> Vec<WordRole<'a>> {
    let tokens = block.tokens;
    let mut out = Vec::new();
    let mut i = 0;
    let count = tokens.len();
    while i < count {
        let token = &tokens[i];
        let kind = token.kind;
        if let Some((entry, _)) = block.codes.get(&i) {
            let entry = *entry;
            let role = |role: &'static str| WordRole {
                token: token.clone(),
                place: Some(i),
                role,
                axis: None,
                number_class: None,
                entry: Some(Ent::Db(entry)),
            };
            if modal::arc_direction_of(entry).is_some() {
                out.push(role("code-arc"));
            } else if modal::comp_side_of(entry).is_some() {
                out.push(role("code-comp"));
            }
            if kind == Kind::Call && is_cycle_run(sets(block.tracker, entry)) {
                out.extend(call_roles(block, token, entry));
            }
            i += 1;
            continue;
        }
        if kind == Kind::Variable {
            let (role, next) = q_role(block, i);
            if let Some(role) = role {
                out.push(role);
            }
            i = next;
            continue;
        }
        let unknown = || WordRole {
            token: token.clone(),
            place: Some(i),
            role: "unknown",
            axis: None,
            number_class: None,
            entry: None,
        };
        if kind == Kind::Unknown && !lex::py_strip(&token.text).is_empty() {
            if !continuation_mark(block.data, tokens, i) && !marker_code(block, token) {
                out.push(unknown());
            }
        } else if kind == Kind::Word && !block.consumed.contains(&i) {
            if token.address.as_deref().unwrap_or("").is_empty() {
                out.push(unknown());
            } else {
                let (role, axis, entry) = classify(block, token, Some(i));
                let cls = match role_class(role) {
                    Some(cls) => Some(cls.to_string()),
                    None if role == "unknown" || role == "direction" => None,
                    None => block.number_class(token.address.as_deref().unwrap_or(""), None),
                };
                out.push(WordRole {
                    token: token.clone(),
                    place: Some(i),
                    role,
                    axis,
                    number_class: cls,
                    entry,
                });
            }
        }
        i += 1;
    }
    if block.in_machine {
        // Positions of the machine do not move with the program, and their arcs do not turn.
        out.retain(|role| !matches!(role.role, "code-arc" | "code-comp"));
        for role in &mut out {
            if VECTOR_ROLES.contains(&role.role)
                || role.role.starts_with("polar")
                || role.role == "direction"
            {
                role.role = "data";
                role.axis = None;
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Reading and writing one word (contract item 5)
// ---------------------------------------------------------------------------

fn diameter_mode(tracker: &PathTracker) -> Option<String> {
    tracker
        .interp
        .diameter()
        .map(|setting| setting.value.clone())
}

/// `diameter`, `radius` or `unknown`: how the control reads this word's X (`_reading`).
fn reading_of(
    token: &Token,
    tracker: &PathTracker,
    data: &GeomData,
    role: Option<&WordRole>,
) -> &'static str {
    let interp = &tracker.interp;
    if let Some(role) = role {
        if role.role == "centre"
            && role
                .axis
                .as_ref()
                .is_some_and(|a| data.diameter.contains(a))
        {
            let mode = diameter_mode(tracker);
            return path::centre_reading(
                interp,
                role.axis.as_deref().unwrap_or(""),
                mode.as_deref(),
            )
            .unwrap_or("unknown");
        }
    }
    let mut address = token.address.as_deref().unwrap_or("").to_uppercase();
    if let Some(role) = role {
        if role.role == "cycle-position" {
            if let Some(axis) = role.axis.as_ref().filter(|a| data.diameter.contains(*a)) {
                if !data.diameter.contains(&address) {
                    address = axis.clone();
                }
            }
        }
    }
    if !data.diameter.contains(&address) {
        return "radius";
    }
    let mut reading = interp.diameter_reading(Some(&address));
    let mode = diameter_mode(tracker);
    let (_, function) = path::literal_of(token);
    if mode.as_deref() == Some("absolute-only") {
        if let Some(function) = function {
            reading = if function == "absolute" {
                "diameter"
            } else {
                "radius"
            };
        }
    }
    if reading == "diameter" || reading == "radius" {
        reading
    } else {
        "unknown"
    }
}

fn units_of(tracker: &PathTracker, units: Option<&str>) -> String {
    match units {
        Some(units @ ("mm" | "inch")) => units.to_string(),
        _ => match tracker.interp.units().value.as_str() {
            value @ ("mm" | "inch") => value.to_string(),
            _ => "mm".to_string(),
        },
    }
}

/// `(value, readings)`: the word's value in `units`, geometric (a diameter word is halved),
/// or `None` and the readings the profile's presets give it when no machine settles it.
pub fn read_word(
    role: &WordRole,
    tracker: &mut PathTracker,
    units: Option<&str>,
    context: &Json,
) -> (Option<Decimal>, Vec<machine::Reading>) {
    ensure_data(tracker);
    read_word_in(role, tracker, data_of(tracker), units, context)
}

pub fn read_word_in(
    role: &WordRole,
    tracker: &PathTracker,
    data: &GeomData,
    units: Option<&str>,
    context: &Json,
) -> (Option<Decimal>, Vec<machine::Reading>) {
    let token = &role.token;
    let (literal, _) = path::literal_of(token);
    let (literal, cls) = match (literal, role.number_class.as_deref()) {
        (Some(literal), Some(cls)) => (literal, cls),
        _ => return (None, Vec::new()),
    };
    let units = units_of(tracker, units);
    let (text, readings) = data.resolve(&literal, cls, context, tracker.profile, &units);
    let value = match path::dec(text.as_deref()) {
        Some(value) => value,
        None => return (None, readings),
    };
    let reading = reading_of(token, tracker, data, Some(role));
    if reading == "unknown" {
        return (None, Vec::new());
    }
    if reading == "diameter" {
        let half = value.div(&int(2), D28).unwrap_or_else(Decimal::zero);
        return (Some(half), Vec::new());
    }
    (Some(value), Vec::new())
}

/// `write_back` with the decimals of Q4-4 (`_write_value`): `(text, rounded, error)`.
fn write_value(
    target: &Decimal,
    literal: &lex::NumericLiteral,
    cls: &str,
    machine: &Json,
    units: &str,
    exact: bool,
    fmt: &Json,
    data: &GeomData,
) -> Result<(Option<String>, bool, Option<&'static str>), String> {
    let mut used = fmt.as_obj().cloned().unwrap_or_default();
    let own = literal.frac_part.as_deref().unwrap_or("").chars().count() as i64;
    let as_written = data.reads_as_written(literal.has_point, cls, machine, units);
    let in_literal = if as_written {
        target.clone()
    } else {
        let unit = data.unit_of(literal.has_point, cls, machine, units);
        match unit {
            Some(unit) if !unit.is_zero() => target
                .div(&unit, Context::new(80, Rounding::HalfEven))
                .unwrap_or_else(|| target.clone()),
            _ => target.clone(),
        }
    };
    let decimals = if exact {
        own.max(frac_digits(&in_literal).min(MAX_DECIMALS))
    } else {
        own.max(min_decimals(units).unwrap_or(3))
    };
    used.insert("decimals", Json::Int(decimals));
    if !literal.has_point {
        used.insert("trailingZeros", Json::Str("drop".to_string()));
    }
    let used = Json::Obj(used);
    if as_written {
        let wanted = trim(target);
        let text = lex::format_number(&wanted, Some(literal), &used, true)?;
        let back = lex::decimal_of_text(&text);
        let rounded = match back {
            Some(back) => trim(&back) != wanted,
            None => true,
        };
        if rounded && exact {
            return Ok((None, true, Some(machine::ERROR_ROUNDED)));
        }
        return Ok((Some(text), rounded, None));
    }
    let wrote = machine::write_back(
        &trim(target),
        literal,
        Some(cls),
        machine,
        units,
        &used,
        exact,
    )?;
    Ok((wrote.text, wrote.rounded, wrote.error))
}

/// Every preset reads this word as written (`_as_written_everywhere`).
fn as_written_everywhere(has_point: bool, cls: &str, presets: &[Json]) -> bool {
    if cls == "increment" {
        return false;
    }
    for preset in presets {
        let number_input = dict(preset.get("numberInput"));
        let entry = dict(dict(number_input.get("classes")).get(cls));
        let mode = if entry.get("mode").truthy() {
            entry.get("mode")
        } else {
            number_input.get("mode")
        };
        let mode = mode.as_str();
        if !(mode == Some("calculator") || (mode == Some("increment") && has_point)) {
            return false;
        }
    }
    true
}

/// The word's text with its number replaced: the address, `=` and a value function stay.
pub fn with_value(token: &Token, number_text: &str) -> String {
    let text = &token.text;
    let value = token.value_text.as_deref().unwrap_or("");
    let prefix = match text.strip_suffix(value) {
        Some(prefix) if !value.is_empty() => prefix,
        _ => return number_text.to_string(),
    };
    let open_at = value.find('(');
    let close_at = value.trim_end().rfind(')');
    if let (None, Some(open_at), Some(close_at)) = (&token.value, open_at, close_at) {
        if open_at > 0 && close_at > open_at {
            let inner = &value[open_at + 1..close_at];
            let lead = &inner[..inner.len() - inner.trim_start().len()];
            let trail = &inner[inner.trim_end().len()..];
            return format!(
                "{}{}{}{}{}{}",
                prefix,
                &value[..open_at + 1],
                lead,
                number_text,
                trail,
                &value[close_at..]
            );
        }
    }
    format!("{}{}", prefix, number_text)
}

/// The word `role.token` with `value` (geometric: a diameter word is doubled here) in its own
/// form (contract item 5). A refusal carries line 0.
pub fn write_word(
    role: &WordRole,
    value: &Decimal,
    tracker: &mut PathTracker,
    units: &str,
    exact: bool,
    context: &Json,
) -> Result<Wrote, String> {
    ensure_data(tracker);
    write_word_in(
        role,
        value,
        tracker,
        data_of(tracker),
        units,
        exact,
        context,
    )
}

pub fn write_word_in(
    role: &WordRole,
    value: &Decimal,
    tracker: &PathTracker,
    data: &GeomData,
    units: &str,
    exact: bool,
    context: &Json,
) -> Result<Wrote, String> {
    let token = &role.token;
    let written = quote(&token.text);
    let stripped = lex::py_strip(&token.text).to_string();
    let refuse =
        |reason: &str, detail: &str| Ok(Wrote::Refused(Refusal::new(0, reason, &written, detail)));
    let (literal, _) = path::literal_of(token);
    let literal = match literal {
        Some(literal) => literal,
        None => return refuse("expression", &stripped),
    };
    let cls = match role.number_class.as_deref() {
        Some(cls) if cls != "count" => cls,
        _ => return refuse("machine-dependent", &stripped),
    };
    let reading = reading_of(token, tracker, data, Some(role));
    if reading == "unknown" {
        return refuse("distance-assumed", &stripped);
    }
    let target = if reading == "diameter" {
        mul(value, &int(2))
    } else {
        value.clone()
    };
    let units = units_of(tracker, Some(units));
    let machine = data.machine_of(context);
    let (text, rounded, error) = write_value(
        &target, &literal, cls, &machine, &units, exact, &data.fmt, data,
    )?;
    let text = match (text, error) {
        (Some(text), None) => text,
        (_, error) => {
            let reason = if error == Some(machine::ERROR_ROUNDED) {
                "resolution"
            } else {
                "machine-dependent"
            };
            return refuse(reason, error.unwrap_or(""));
        }
    };
    let chosen = dict(machine.get("source")).get("numberInput").as_str() == Some("machine");
    if !data.presets.is_empty()
        && !chosen
        && !data.writes_alike(literal.has_point, cls, &machine, &units)
    {
        for preset in &data.presets {
            let other = write_value(
                &target, &literal, cls, preset, &units, exact, &data.fmt, data,
            )?;
            if other != (Some(text.clone()), rounded, None) {
                return refuse("machine-dependent", &stripped);
            }
        }
    }
    Ok(Wrote::Written(Written {
        text: with_value(token, &text),
        rounded,
    }))
}

/// A word a rotation adds to a block that wrote only one axis of the plane: `address` written
/// in the form of `like` (`write_added`).
pub fn write_added(
    address: &str,
    like: &WordRole,
    value: &Decimal,
    tracker: &mut PathTracker,
    units: &str,
    exact: bool,
    context: &Json,
) -> Result<Wrote, String> {
    ensure_data(tracker);
    write_added_in(
        address,
        like,
        value,
        tracker,
        data_of(tracker),
        units,
        exact,
        context,
    )
}

pub fn write_added_in(
    address: &str,
    like: &WordRole,
    value: &Decimal,
    tracker: &PathTracker,
    data: &GeomData,
    units: &str,
    exact: bool,
    context: &Json,
) -> Result<Wrote, String> {
    let token = &like.token;
    let old = token.address.as_deref().unwrap_or("").to_uppercase();
    let text = &token.text;
    let value_text = token.value_text.as_deref().unwrap_or("");
    let prefix = match text.strip_suffix(value_text) {
        Some(prefix) if !value_text.is_empty() => prefix,
        _ => text.as_str(),
    };
    let upper: Vec<char> = prefix.chars().flat_map(char::to_uppercase).collect();
    let chars: Vec<char> = prefix.chars().collect();
    let old_chars: Vec<char> = old.chars().collect();
    let at = if old.is_empty() || upper.len() != chars.len() {
        if old.is_empty() {
            None
        } else {
            prefix
                .to_uppercase()
                .find(&old)
                .map(|byte| prefix.to_uppercase()[..byte].chars().count())
        }
    } else {
        (0..=upper.len().saturating_sub(old_chars.len())).find(|start| {
            upper.len() >= old_chars.len()
                && upper[*start..*start + old_chars.len()] == old_chars[..]
        })
    };
    let new_prefix = match at {
        Some(at) => {
            let head: String = chars[..at.min(chars.len())].iter().collect();
            let tail: String = chars[(at + old_chars.len()).min(chars.len())..]
                .iter()
                .collect();
            format!("{}{}{}", head, address, tail)
        }
        None => address.to_string(),
    };
    let made = Token {
        kind: Kind::Word,
        start: token.start,
        end: token.end,
        text: format!("{}{}", new_prefix, value_text),
        address: Some(address.to_string()),
        value_text: Some(value_text.to_string()),
        value: token.value.clone(),
        incremental: token.incremental,
        index: token.index.clone(),
        mark: None,
    };
    let role = WordRole {
        token: made,
        place: None,
        role: like.role,
        axis: like.axis.clone(),
        number_class: like.number_class.clone(),
        entry: like.entry.clone(),
    };
    write_word_in(&role, value, tracker, data, units, exact, context)
}

// ---------------------------------------------------------------------------
// The swaps of AD-42 (contract item 4)
// ---------------------------------------------------------------------------

fn other_flag(value: &str) -> &'static str {
    match value {
        "cw" => "ccw",
        "ccw" => "cw",
        "left" => "right",
        _ => "left",
    }
}

fn flag_of<'j>(entry: &'j Json, flag: &str) -> Result<Option<&'j str>, String> {
    match flag {
        "arcDirection" => Ok(modal::arc_direction_of(entry)),
        "compSide" => Ok(modal::comp_side_of(entry)),
        _ => Err(format!(
            "no such flag: {} (arcDirection or compSide)",
            crate::json::py_repr(&Json::Str(flag.to_string()))
        )),
    }
}

/// The canonical code a mirror writes instead of `entry`: the one entry of its group whose
/// `sets[flag]` is the other value; `None` when there is none or more than one.
pub fn swap_partner(entry: &Json, codes: &[Json], flag: &str) -> Result<Option<String>, String> {
    let value = flag_of(entry, flag)?;
    let group = dict(entry).get("group").as_str();
    let (value, group) = match (value, group) {
        (Some(value), Some(group)) => (value, group),
        _ => return Ok(None),
    };
    let wanted = other_flag(value);
    let mut found = Vec::new();
    for e in codes {
        if e.as_obj().is_some()
            && e.get("group").as_str() == Some(group)
            && flag_of(e, flag)? == Some(wanted)
        {
            found.push(e);
        }
    }
    if found.len() != 1 {
        return Ok(None);
    }
    Ok(found[0]
        .get("code")
        .as_str()
        .filter(|code| !code.is_empty())
        .map(str::to_string))
}

/// The direction word a mirror writes instead of `word` (`DR+` -> `DR-`).
pub fn swap_word(word: &str, profile: &Json) -> Option<String> {
    let words = modal::arc_direction_words_of(profile);
    let key = lex::py_strip(word).to_uppercase();
    let direction = words.iter().find(|(known, _)| *known == key)?.1.clone();
    let others: Vec<&String> = words
        .iter()
        .filter(|(_, d)| d == other_flag(&direction))
        .map(|(w, _)| w)
        .collect();
    if others.len() == 1 {
        Some(others[0].clone())
    } else {
        None
    }
}

fn is_space(c: char) -> bool {
    c.is_whitespace()
}

/// `partner` in the written style of the code it replaces (`G02` -> `G03`, `g2` -> `g3`).
pub fn partner_text(written: &str, partner: &str) -> String {
    let chars: Vec<char> = written.chars().collect();
    let mut at = 0;
    let lead_end = chars.iter().take_while(|c| is_space(**c)).count();
    at += lead_end;
    let letters_end = at
        + chars[at..]
            .iter()
            .take_while(|c| c.is_ascii_alphabetic())
            .count();
    if letters_end == at {
        return partner.to_string();
    }
    let gap_end = letters_end
        + chars[letters_end..]
            .iter()
            .take_while(|c| is_space(**c))
            .count();
    let trail_start = chars.len()
        - chars[gap_end..]
            .iter()
            .rev()
            .take_while(|c| is_space(**c))
            .count();
    let body: String = chars[gap_end..trail_start.max(gap_end)].iter().collect();
    let number_ok = |text: &str| -> bool {
        let (whole, fraction) = match text.split_once('.') {
            Some((whole, fraction)) => (whole, Some(fraction)),
            None => (text, None),
        };
        is_digits(whole) && fraction.is_none_or(is_digits)
    };
    if !number_ok(&body) {
        return partner.to_string();
    }
    let target_letters = partner
        .chars()
        .take_while(|c| c.is_ascii_alphabetic())
        .count();
    if target_letters == 0 || !number_ok(&partner[target_letters..]) {
        return partner.to_string();
    }
    let lead: String = chars[..lead_end].iter().collect();
    let letters: String = chars[lead_end..letters_end].iter().collect();
    let gap: String = chars[letters_end..gap_end].iter().collect();
    let trail: String = chars[trail_start.max(gap_end)..].iter().collect();
    let width = body.split('.').next().unwrap_or("").len();
    let mut head = partner[..target_letters].to_string();
    if letters.chars().all(|c| c.is_ascii_lowercase()) {
        head = head.to_lowercase();
    }
    let number = &partner[target_letters..];
    let (whole, dot, fraction) = match number.split_once('.') {
        Some((whole, fraction)) => (whole, ".", fraction),
        None => (number, "", ""),
    };
    format!(
        "{}{}{}{:0>width$}{}{}{}",
        lead,
        head,
        gap,
        whole,
        dot,
        fraction,
        trail,
        width = width
    )
}

// ---------------------------------------------------------------------------
// The refusals and the information rows
// ---------------------------------------------------------------------------

fn masked_text(block: &Block) -> String {
    if block.step.masked.is_empty() {
        block.tokens.iter().map(|t| t.text.as_str()).collect()
    } else {
        block.step.masked.clone()
    }
}

/// The subprogram or macro call the block writes, or `None` (`_line_has_call`).
pub fn line_has_call(block: &Block) -> Option<String> {
    for entry in &block.entries {
        if block.tracker.entries.of(entry).calls_addressed() {
            return Some(modal::py_str(entry.get("code")));
        }
    }
    for (i, token) in block.tokens.iter().enumerate() {
        if token.kind == Kind::Call && !block.codes.contains_key(&i) {
            return Some(lex::py_strip(&token.text).to_string());
        }
    }
    let text: Vec<char> = masked_text(block).chars().collect();
    for regex in &block.data.calls {
        let found = match regex.search(&text) {
            Some(found) => found,
            None => continue,
        };
        let span =
            |span: Option<(usize, usize)>| span.map(|(a, b)| text[a..b].iter().collect::<String>());
        let named = regex
            .group_index("text")
            .and_then(|index| span(found.group(index)))
            .filter(|t| !t.is_empty());
        let found_text = named.or_else(|| span(found.group(0))).unwrap_or_default();
        let name = call_name(&found_text);
        let entry = name.and_then(|name| block.tracker.interp.entry(&name));
        if let Some(entry) = entry {
            if !sets(block.tracker, entry).get("cycle").is_null()
                || modal::frame_of(entry).is_some()
            {
                continue;
            }
        }
        return Some(lex::py_strip(&found_text).to_string());
    }
    for entry in block.in_force_all() {
        let read = block.tracker.entries.of(entry);
        if read.modal_data() && read.program_number_addressed && writes_axis(block) {
            return Some(modal::py_str(entry.get("code")));
        }
    }
    None
}

/// [`line_has_call`], and a move while the control runs a program after every move (Okuma
/// `MODIN`, Sinumerik `MCALL` with a program). For the commands that change positions; the
/// [`crate::walker`] follows the calls a line writes.
pub fn call_at(block: &Block) -> Option<String> {
    line_has_call(block).or_else(|| program_at_move(block))
}

/// The program that runs after the move of the block.
fn program_at_move(block: &Block) -> Option<String> {
    let program = block.tracker.interp.modal_program()?;
    writes_axis(block).then(|| program.to_string())
}

fn writes_axis(block: &Block) -> bool {
    block.tokens.iter().any(|t| {
        t.kind == Kind::Word
            && block
                .data
                .axis_of(t.address.as_deref().unwrap_or(""))
                .is_some()
            && !t.value_text.as_deref().unwrap_or("").is_empty()
    })
}

/// `re.match(r"\s*([A-Za-z_][A-Za-z0-9_]*)", text)`: the name.
pub fn call_name(text: &str) -> Option<String> {
    let body = text.trim_start();
    let first = body.chars().next()?;
    if !(first.is_ascii_alphabetic() || first == '_') {
        return None;
    }
    Some(
        body.chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect(),
    )
}

/// [`line_has_call`] for a step (`_line_has_call(_block_of(step, tracker))`).
pub fn line_has_call_of(step: &Step, tracker: &mut PathTracker) -> Option<String> {
    ensure_data(tracker);
    line_has_call(&block_of(step, tracker))
}

/// A cheap test before [`line_has_call_of`]: may the block of `step` call a program?
pub fn may_call(step: &Step, tracker: &mut PathTracker) -> bool {
    let entries = Rc::clone(&tracker.entries);
    let signs = CallSigns {
        calls_found: !step.calls.is_empty(),
        written: step.entries.iter().map(|(entry, _, _)| entries.of(entry)),
        macro_seen: &mut false,
    };
    let in_force = |tracker: &&mut PathTracker| {
        let interp = &tracker.interp;
        interp.groups().iter().any(|(_, value)| {
            interp
                .code_entry(&value.code)
                .is_some_and(|read| read.modal_data())
        })
    };
    let text_calls = |tracker: &mut &mut PathTracker| {
        let text: Vec<char> = step.masked.chars().collect();
        data(tracker)
            .calls
            .iter()
            .any(|regex| regex.search(&text).is_some())
    };
    code_entry::may_call(
        CallReading::Walk,
        signs,
        &mut { tracker },
        in_force,
        text_calls,
    )
}

/// What a block leaves behind for a command that writes moves from where the tool stands
/// ([`forget_after_call`]).
#[derive(Clone, Debug, Default)]
pub struct Left {
    /// The block runs another program or another section of this one.
    pub calls: bool,
    /// The program comes back from another program, or comes to a label from elsewhere: nothing of
    /// what stood above counts.
    pub anew: bool,
    /// The axes in which the block itself, of this program, has taken the tool somewhere the text does
    /// not give: a pocket, a pattern of holes, a word gEdit does not read.
    pub beside: Vec<&'static str>,
}

/// After the block of `step`, for a command that writes moves from where the tool stands
/// (Expand, Rotate, Mirror): a call that is not followed leaves every axis not known, as `G65`
/// does, and so does a label, which a call or a jump reaches from elsewhere. A cycle that may end
/// beside its position leaves the plane axes not known. Asked after the command's own work for the
/// block.
///
/// Extents and the Backplot follow calls and do this in [`crate::walker::PathWalker::call`]; for
/// them and for Translate the tracker keeps the point a cycle was called at.
pub fn forget_after_call(step: &Step, tracker: &mut PathTracker) -> Left {
    if tracker.interp.modal_program().is_some() || may_call(step, tracker) {
        ensure_data(tracker);
        let block = block_of(step, tracker);
        // The program of `MCALL L10` runs at the move, whatever the data says about `MCALL`.
        let call = line_has_call(&block)
            .filter(|call| !sets_only(call, tracker))
            .or_else(|| program_at_move(&block));
        if let Some(call) = call {
            forget_linear(tracker, &format!("{} (line {})", call, step.line));
            return Left {
                calls: true,
                anew: true,
                ..Left::default()
            };
        }
    }
    if let Some(run) = runs_elsewhere(step) {
        forget_linear(tracker, &format!("{} (line {})", run, step.line));
        return Left {
            calls: true,
            anew: false,
            beside: vec!["X", "Y", "Z"],
        };
    }
    let flow = |kind: &str| {
        step.entries
            .iter()
            .any(|(entry, _, _)| entry.get("flow").as_str() == Some(kind))
    };
    // A jump names the label it goes to (`FN 9: ... GOTO LBL 1`); the line after it is reached
    // from the line before it.
    if flow("label") && !flow("jump") {
        forget_linear(tracker, &format!("label (line {})", step.line));
        return Left {
            anew: true,
            ..Left::default()
        };
    }
    Left {
        beside: forget_beside(step, tracker),
        ..Left::default()
    }
}

/// A block that runs other blocks without a call token: the cycle that calls a program (Klartext
/// `CYCL DEF 12`, `SEL CYCLE`) where it is called, and a section of this program that ends somewhere
/// else (Sinumerik `REPEAT AA BB`, `REPEATB AA`). `REPEAT AA` alone ends where it stands.
fn runs_elsewhere(step: &Step) -> Option<String> {
    if let Some(cycle @ ("CYCL DEF 12" | "SEL CYCLE")) = step.cycle.as_deref() {
        return Some(cycle.to_string());
    }
    let repeats = |entry: &Json| entry.get("flow").as_str() == Some("repeat");
    let (_, code, _) = step.entries.iter().find(|(entry, _, _)| repeats(entry))?;
    let label = |token: &&Token| matches!(token.kind, Kind::Label | Kind::Unknown);
    let labels = step.tokens.iter().skip(1).filter(label).count();
    (labels > 1 || code == "REPEATB").then(|| code.clone())
}

/// After the block of `step`: forgets the plane axes the control has moved to a place the words of
/// the block do not say. The tracker keeps the point a cycle was called at, which is where a
/// drilling cycle ends; a pocket, a pattern of holes or a cycle nobody describes may end elsewhere
/// ([`code_entry::CodeEntry::leaves_point`]). Answers the axes it forgets.
fn forget_beside(step: &Step, tracker: &mut PathTracker) -> Vec<&'static str> {
    let code = |of: &str| step.entries.iter().any(|(_, code, _)| code == of);
    let pole = |t: &Token| t.address.as_deref() == Some("FPOL");
    if code("PATTERN DEF") || step.tokens.iter().any(pole) || patterns(step, tracker) {
        // Klartext: the `X` and `Y` are holes or a pole, and the tracker takes them for a move.
        tracker.put_back(&["X", "Y"], &step.before);
        return Vec::new();
    }
    let entries = Rc::clone(&tracker.entries);
    let written = || step.entries.iter().map(|(entry, _, _)| entries.of(entry));
    let sets = |kind: &str| written().any(|entry| entry.sets.text("cycle") == Some(kind));
    let beside = match step.cycle.as_deref() {
        // `MCALL POCKET3(..)` runs at the positions below it, not here.
        _ if sets("call-modal-next") && step.moves.is_empty() => false,
        Some(cycle) => {
            let interp = &tracker.interp;
            let known = interp.code_entry(cycle);
            interp.is_undescribed(cycle) || known.is_none_or(|entry| entry.leaves_point())
        }
        // The cycle it calls is defined in another program.
        None => sets("call"),
    };
    let on_a_pattern =
        written().any(|entry| entry.sets.text("cycle") == Some("call") && entry.leaves_point());
    let mut axes = moved_unread(step, tracker);
    if beside || on_a_pattern {
        axes.extend(["X", "Y"]);
    }
    axes.extend(left_out_by_an_angle(step, tracker));
    tracker.forget_axes(&axes);
    axes
}

/// The axes a straight line with an angle leaves out: the control calculates them, from the angle or
/// from the line below (Sinumerik `G1 X60 ANG=45`, 840D sl NC programming, SW 4.94, p. 211-215;
/// Fanuc and Mazak `G1 X60. ,A45.`). A rule for every word gEdit cannot place would hit plain
/// programs (`M1=3`, `OVR=50`, `F AUTO`, `M120 LA3`).
fn left_out_by_an_angle(step: &Step, tracker: &mut PathTracker) -> Vec<&'static str> {
    let written = |names: &[&str]| {
        let mut words = step.tokens.iter().filter(|t| t.kind == Kind::Word);
        words.any(|t| {
            let address = t.address.as_deref().unwrap_or("").to_uppercase();
            names.contains(&address.as_str())
        })
    };
    if !written(&["ANG", ",A"]) {
        return Vec::new();
    }
    ensure_data(tracker);
    let lathe = data(tracker).lathe;
    let mut axes = vec!["X", "Y"];
    axes.extend(lathe.then_some("Z"));
    axes.retain(|axis| !written(&[axis]));
    axes
}

/// The linear axes a block moves with words that gEdit does not turn into a position.
fn moved_unread(step: &Step, tracker: &PathTracker) -> Vec<&'static str> {
    let words = || {
        let words = step.tokens.iter().filter(|t| t.kind == Kind::Word);
        words.map(|t| (t.address.as_deref().unwrap_or("").to_uppercase(), t))
    };
    let written = |names: &[&str]| words().any(|(address, _)| names.contains(&address.as_str()));
    // Whether the control reads a word behind a variable that the block sets is not known, and no
    // word that runs into the value of another one is read (`X=DIA1Y5.`).
    let mut axes: Vec<&'static str> = Vec::new();
    let behind = unread::behind_assignment(&step.tokens);
    let doubted = step
        .reads
        .iter()
        .filter(|read| behind.contains(&read.token));
    let mut unread: Vec<&str> = doubted.map(|read| read.axis.as_str()).collect();
    let swallowed = |t| unread::swallowed(t, tracker.names.as_deref());
    let swallowed: Vec<String> = step
        .tokens
        .iter()
        .flat_map(swallowed)
        .map(|word| word.axis().to_uppercase())
        .collect();
    unread.extend(
        swallowed
            .iter()
            .filter_map(|word| tracker.axes.axis_of(word)),
    );
    axes.extend(
        ["X", "Y", "Z"]
            .into_iter()
            .filter(|axis| unread.contains(axis)),
    );
    if tracker.interp.code_entry("MCALL").is_some() {
        // Sinumerik: the polar words, an axis by the name the machine gives it (`G74 X1=0`), an
        // axis that moves on its own (`POS[X]=20`), swings (`OS[X]=1`) or ends a polynomial.
        if written(&["AP", "RP"]) {
            axes.extend(["X", "Y"]);
        }
        // Measuring with delete distance-to-go stops where the probe touches, on the way to the
        // written end; `MEAW` and `MEAWA` go there (840D sl NC programming, SW 4.94, p. 613-620).
        if written(&["MEAS", "MEASA"]) {
            axes.extend(["X", "Y", "Z"].into_iter().filter(|axis| written(&[axis])));
        }
        for (address, token) in words() {
            let own = ["POS", "POSA", "POSP", "MOV", "AX", "OS", "PO"].contains(&address.as_str());
            let name = match &token.index {
                Some(index) if own => index.trim().to_uppercase(),
                _ => address,
            };
            let axis = name.trim_end_matches(|c: char| c.is_ascii_digit());
            if own || axis != name {
                axes.extend(["X", "Y", "Z"].into_iter().filter(|a| *a == axis));
            }
        }
    }
    // A Klartext probing cycle ends at a place its data gives. Cycles 0 and 1 go back to the written
    // position (TNC 640, cycles, 892905-18, p. 736-737).
    let mut probe = step.tokens.iter().filter(|t| t.kind == Kind::Word);
    if probe
        .next()
        .is_some_and(|t| t.address.as_deref() == Some("TCH"))
    {
        let number = probe.nth(1).map_or("", |t| t.text.as_str());
        if !(number.starts_with("0.") || number.starts_with("1.")) {
            axes.extend(["X", "Y", "Z"]);
        }
    }
    // `G45` to `G48`: the move is longer or shorter by an offset than it is written, on every axis
    // the block names (Mazak SmoothG programming, H749PB0026E, p. 182).
    let entries = Rc::clone(&tracker.entries);
    let stretched = |entry: &Json| {
        let mut params = code_entry::addressed_params_of(entry);
        entries.of(entry).sets.text("cycle").is_none()
            && params.any(|param| {
                param.get("address").as_str() == Some("D")
                    && modal::position_of(param) == Some("other")
            })
    };
    if step.entries.iter().any(|(entry, _, _)| stretched(entry)) {
        axes.extend(["X", "Y", "Z"].into_iter().filter(|axis| written(&[axis])));
    }
    // A move the data says gEdit cannot read may go along each axis it knows: a Fanuc grinding cycle
    // cuts in along one its block does not write (`G75 I1. J1. K5. X60.`, B-64484EN-2, p. 125-126 and
    // 131-135). The Brother `G102` moves X and Z only.
    for (entry, _, _) in &step.entries {
        let read = entries.of(entry);
        if read.frame_unread && read.sets.text("motion").is_some() {
            let moves = |axis: &&str| {
                let mut params = code_entry::addressed_params_of(entry);
                params.any(|param| param.get("address").as_str() == Some(*axis))
            };
            axes.extend(["X", "Y", "Z"].into_iter().filter(moves));
        }
    }
    let code = |of: &[&str]| {
        let mut codes = step.entries.iter();
        codes.any(|(_, code, _)| of.contains(&code.as_str()))
    };
    // The end of a free contour element is calculated from its neighbours, that of a departure from
    // its length.
    let ends = written(&["X"]) && written(&["Y"]);
    if (written(&["FL", "FLT", "FC", "FCT", "FSELECT"]) && !ends)
        || code(&["DEP LT", "DEP LN", "DEP CT"])
    {
        axes.extend(["X", "Y"]);
    }
    axes
}

/// A line of a Klartext pattern definition over several lines: `POS2 (X+10 Y+20 Z+0)`, `POS2(X+10`.
fn patterns(step: &Step, tracker: &PathTracker) -> bool {
    let shapes = ["POS", "ROW", "PAT", "FRAME", "CIRC", "PITCHCIRC"];
    let words = step.tokens.iter().filter(|t| !LEAD_KINDS.contains(&t.kind));
    let head: String = words.take(2).map(|t| t.text.to_uppercase()).collect();
    let shape = head.split_once('(').map_or("", |(name, _)| name);
    shapes.contains(&shape.trim_end_matches(|c: char| c.is_ascii_digit()))
        && tracker.interp.code_entry("PATTERN DEF").is_some()
}

/// [`PathTracker::forget_all`], except that a rotary axis stays where the program wrote it: an
/// axis that stands turned refuses the blocks below it, and an axis that is not known does not.
fn forget_linear(tracker: &mut PathTracker, why: &str) {
    let rotary: Vec<(String, Option<Decimal>)> = {
        let axes = data(tracker).rotary.clone();
        axes.iter()
            .filter(|axis| tracker.pos.contains_key(axis))
            .map(|axis| (axis.clone(), path::position(&tracker.pos, axis).cloned()))
            .collect()
    };
    tracker.forget_all(why);
    for (axis, value) in rotary {
        tracker.pos.insert(&axis, value);
    }
}

/// A name the database describes and does not mark as a call, although it is written like one
/// (Sinumerik `CYCLE832(0.05)`): it sets something on the control and moves no axis.
fn sets_only(call: &str, tracker: &PathTracker) -> bool {
    call_name(call)
        .and_then(|name| tracker.interp.code_entry(&name))
        .is_some_and(|read| !read.calls() && !read.modal_data() && !read.words_are_data)
}

/// The rules of the profile that find a program call in the text of a line.
pub fn call_rules(patterns: &lex::Patterns) -> Vec<Regex> {
    patterns
        .outline
        .iter()
        .filter(|(kind, _)| kind.as_str() == Some("subprogram-call"))
        .map(|(_, regex)| regex.clone())
        .collect()
}

/// What the call rules of the profile (`outline` of kind `subprogram-call`) find in the masked
/// text of a line, as it shows there (`L SUB.nc`, `ISOCALL PRG1`).
pub fn calls_in(masked: &str, patterns: &lex::Patterns) -> Vec<String> {
    let text: Vec<char> = masked.chars().collect();
    let rules = patterns.outline.iter();
    let calls = rules.filter(|(kind, _)| kind.as_str() == Some("subprogram-call"));
    calls
        .filter_map(|(_, regex)| {
            let found = regex.search(&text)?;
            let named = regex.group_index("text").and_then(|at| found.group(at));
            let (from, to) = named
                .filter(|(from, to)| to > from)
                .or_else(|| found.group(0))?;
            Some(text[from..to].iter().collect())
        })
        .collect()
}

/// Whether a call rule of the profile (`outline` of kind `subprogram-call`) finds a program
/// call in the text of a line. A name the database knows as a cycle or a setting is none.
pub fn text_calls(text: &str, calls: &[Regex], interp: &modal::ModalInterpreter) -> bool {
    let text: Vec<char> = text.chars().collect();
    calls.iter().any(|regex| {
        let Some(found) = regex.search(&text) else {
            return false;
        };
        let part =
            |span: Option<(usize, usize)>| span.map(|(a, b)| text[a..b].iter().collect::<String>());
        let written = regex
            .group_index("text")
            .and_then(|index| part(found.group(index)))
            .filter(|t| !t.is_empty())
            .or_else(|| part(found.group(0)))
            .unwrap_or_default();
        call_name(&written)
            .and_then(|name| interp.code_entry(&name))
            .is_none_or(|read| read.calls())
    })
}

fn writes_values(block: &Block, axes_only: bool) -> Vec<String> {
    let mut out = Vec::new();
    for (i, token) in block.tokens.iter().enumerate() {
        if token.kind != Kind::Word
            || block.codes.contains_key(&i)
            || block.consumed.contains(&i)
            || token.value_text.as_deref().unwrap_or("").is_empty()
        {
            continue;
        }
        let address = match token.address.as_deref() {
            Some(address) if !address.is_empty() => address,
            _ => continue,
        };
        if axes_only && block.data.axis_of(address).is_none() {
            continue;
        }
        out.push(lex::py_strip(&token.text).to_string());
    }
    out
}

fn writes_tool_offset(block: &Block, entry: &Json) -> bool {
    let codes: Vec<usize> = block.codes.keys().copied().collect();
    path::writes_tool_offset(entry, block.tokens, &codes)
}

/// The taper `R` a pass block writes, unless it is written as a plain 0.
fn taper_word(block: &Block) -> Option<String> {
    for token in block.tokens {
        if token.kind != Kind::Word
            || token.address.as_deref().unwrap_or("").to_uppercase() != "R"
            || token.value_text.as_deref().unwrap_or("").is_empty()
        {
            continue;
        }
        let (literal, function) = path::literal_of(token);
        let number = match (literal, function) {
            (Some(literal), None) => Some(lex::decimal_of(&literal)),
            _ => None,
        };
        if number.is_none_or(|n| !n.is_zero()) {
            return Some(lex::py_strip(&token.text).to_string());
        }
    }
    None
}

/// Every axis value the block writes is a written zero.
fn all_zero(block: &Block) -> bool {
    let mut found = false;
    for (i, token) in block.tokens.iter().enumerate() {
        if token.kind != Kind::Word
            || block.codes.contains_key(&i)
            || block.consumed.contains(&i)
            || token.value_text.as_deref().unwrap_or("").is_empty()
        {
            continue;
        }
        let address = token.address.as_deref().unwrap_or("");
        if address.is_empty() || block.data.axis_of(address).is_none() {
            continue;
        }
        let (literal, _) = path::literal_of(token);
        match literal {
            Some(literal) if lex::decimal_of(&literal).is_zero() => found = true,
            _ => return false,
        }
    }
    found
}

/// For a machine block whose code takes its axis words as an intermediate point: whether
/// `op` would move that point (`None` when it cannot be told).
fn machine_change(
    block: &Block,
    roles: &[WordRole],
    op: &Op,
    context: &Json,
) -> Result<Option<bool>, String> {
    let declared: Vec<&Json> = block
        .machine_entries
        .iter()
        .filter(|e| !params(e).is_empty())
        .copied()
        .collect();
    // `G53` declares no words of its own: its positions are the machine's. Written as
    // distances they are none (Fanuc 16i/18i-MB, B-63534EN, p. 149: the command is ignored;
    // Mazak: the axes move by them), so a turn would have to change them or drop the block.
    let distances = declared.is_empty();
    if distances && (matches!(op, Op::Translate(_)) || !moves_to_machine(block)) {
        return Ok(Some(false));
    }
    let mut absolute: OrdMap<Decimal> = OrdMap::new();
    let mut incremental: OrdMap<Decimal> = OrdMap::new();
    for role in roles {
        let token = &role.token;
        let address = token.address.as_deref().unwrap_or("").to_uppercase();
        let axis = match block.data.axis_of(&address) {
            Some(axis) if distances || param_db(&declared, &address).is_some() => axis,
            _ => continue,
        };
        let mode = match block.incremental(token, role.place, &address) {
            mode if distances && mode != Some(true) => continue,
            Some(mode) => mode,
            None => return Ok(None),
        };
        if path::literal_of(token).0.is_none() {
            return Ok(None);
        }
        let cls = block.number_class(&address, None);
        let point = WordRole {
            token: token.clone(),
            place: role.place,
            role: "point",
            axis: Some(axis.clone()),
            number_class: cls,
            entry: None,
        };
        let (value, _) = read_word_in(
            &point,
            block.tracker,
            block.data,
            Some(&block.units),
            context,
        );
        let value = match value {
            Some(value) => value,
            None => return Ok(None),
        };
        if mode {
            incremental.insert(&axis, value);
        } else {
            absolute.insert(&axis, value);
        }
    }
    let zero = Decimal::zero();
    let nonzero = |map: &OrdMap<Decimal>, axis: &str| map.get(axis).is_some_and(|v| *v != zero);
    match op {
        Op::Translate(translate) => {
            return Ok(Some(absolute.keys().any(|axis| {
                translate
                    .shift
                    .get(axis)
                    .is_some_and(|shift| !shift.is_zero())
            })));
        }
        Op::LatheZMirror(mirror) => {
            if mirror.y_turns && (nonzero(&absolute, "Y") || nonzero(&incremental, "Y")) {
                return Ok(Some(true));
            }
            return Ok(Some(
                absolute.get("Z").is_some_and(|z| *z != mirror.z0) || nonzero(&incremental, "Z"),
            ));
        }
        Op::Rotate(rotate) => {
            if quarter(&rotate.degrees) == Some(0)
                && rem_whole(&rotate.degrees, &int(360), 28).is_zero()
            {
                return Ok(Some(false));
            }
        }
        Op::Mirror(_) => {}
    }
    if incremental.contains_key("X") || incremental.contains_key("Y") {
        let mut pair = OrdMap::new();
        pair.insert(
            "X",
            incremental.get("X").cloned().unwrap_or_else(Decimal::zero),
        );
        pair.insert(
            "Y",
            incremental.get("Y").cloned().unwrap_or_else(Decimal::zero),
        );
        let (moved, _) = transform_vector("point-inc", &pair, op)?;
        if moved != pair {
            return Ok(Some(true));
        }
    }
    if let Op::Mirror(mirror) = op {
        if let Some(quarter) = quarter(&mirror.degrees) {
            if quarter == 1 || quarter == 3 {
                return Ok(Some(
                    absolute.get("X").is_some_and(|x| *x != mirror.point.0),
                ));
            }
            return Ok(Some(
                absolute.get("Y").is_some_and(|y| *y != mirror.point.1),
            ));
        }
    }
    Ok(Some(
        absolute.contains_key("X") || absolute.contains_key("Y"),
    ))
}

/// The block moves to a position of the machine by a code of its own (Fanuc `G53`).
fn moves_to_machine(block: &Block) -> bool {
    let entries = &block.tracker.entries;
    block
        .machine_entries
        .iter()
        .any(|e| matches!(entries.of(e).sets.text("motion"), Some("rapid" | "feed")))
}

/// The detail of the `roughing-cycle` refusal of the first block of a two-block roughing
/// cycle, which its second block settles.
pub const SECOND_BLOCK: &str = "waits for its second block";

/// A block number as a key: its digits without the leading zeros, or `None`.
pub fn number_of(text: Option<&str>) -> Option<String> {
    let mut digits = lex::py_strip(text.unwrap_or(""));
    if digits.starts_with('N') || digits.starts_with('n') {
        digits = &digits[1..];
    }
    if !is_digits(digits) {
        return None;
    }
    let bare = digits.trim_start_matches('0');
    Some(if bare.is_empty() { "0" } else { bare }.to_string())
}

/// The block numbers of the scope (number -> its lines) and of the lines above it.
pub fn set_block_numbers(
    tracker: &mut PathTracker,
    scope: &[(String, Vec<i64>)],
    above: &[String],
) {
    ensure_data(tracker);
    let data = data_of(tracker);
    *data.scope_numbers.borrow_mut() = Some(scope.iter().cloned().collect());
    *data.numbers_above.borrow_mut() = above.iter().cloned().collect();
}

/// The first and the last block number of the contour a cycle block names, or `None`.
fn contour_range(block: &Block) -> Option<(String, String)> {
    let data = block.data;
    if data.ranges.is_empty() {
        return None;
    }
    let text: Vec<char> = masked_text(block).chars().collect();
    for (regex, addresses) in &data.ranges {
        if regex.search(&text).is_none() {
            continue;
        }
        let word = |address: &str| {
            block
                .step
                .word(address)
                .and_then(|token| token.value_text.as_deref())
        };
        let a = number_of(word(&addresses[0]));
        let b = number_of(word(&addresses[1]));
        if let (Some(a), Some(b)) = (a, b) {
            return Some((a, b));
        }
    }
    None
}

/// The contour from block number `found.0` to `found.1` lies in the scope.
fn contour_in_scope(block: &Block, found: &(String, String)) -> bool {
    let data = block.data;
    let numbers = data.scope_numbers.borrow();
    let numbers = match numbers.as_ref() {
        Some(numbers) => numbers,
        None => return false,
    };
    let empty = Vec::new();
    let first = numbers.get(&found.0).unwrap_or(&empty);
    let last = numbers.get(&found.1).unwrap_or(&empty);
    let above = data.numbers_above.borrow();
    if first.len() != 1 || last.len() != 1 || above.contains(&found.0) || above.contains(&found.1) {
        return false;
    }
    first[0] <= last[0]
}

/// Words that mean the same beside every cycle: none of them has a direction.
const PLAIN_WORDS: [&str; 9] = ["N", "G", "M", "S", "T", "F", "E", "O", "L"];

/// The words of a lathe roughing cycle block that the Z mirror changes the sign of, or
/// `None` when one cannot be judged (`contour_flips`).
pub fn contour_flips<'a>(
    block: &Block<'_, 'a>,
    roles: &[WordRole<'a>],
    op: &Op,
) -> Option<Vec<WordRole<'a>>> {
    let entries: Vec<&Json> = block
        .entries
        .iter()
        .filter(|e| {
            sets(block.tracker, e).get("cycle").as_str() == Some("start")
                && modal::axis_words_of(e) == Some("data")
        })
        .copied()
        .collect();
    let entry = match entries.last() {
        Some(entry) => *entry,
        None => return Some(Vec::new()),
    };
    let written: Vec<String> = roles
        .iter()
        .filter(|r| {
            r.token.kind == Kind::Word && !r.token.address.as_deref().unwrap_or("").is_empty()
        })
        .map(|r| r.token.address.as_deref().unwrap_or("").to_uppercase())
        .collect();
    let written: Vec<&str> = written.iter().map(String::as_str).collect();
    let number = modal::cycle_block_of(entry, &written);
    let declared = modal::params_of_block(entry, number);
    let turned: &[&str] = match op {
        Op::LatheZMirror(mirror) => lathe_mirror_axes(mirror),
        _ => &[],
    };
    let param_of = |address: &str| {
        let is = |p: &&&Json| modal::py_str(p.get("address")).to_uppercase() == address;
        declared.iter().find(is)
    };
    if !turned.is_empty() && thread_words::kept_by(&block.tracker.entries) {
        // Mazak series T: `G71 P Q I K D F` in one line (MX, PDF page 31). No page says what I, K
        // and D do, and an allowance along Z would have to turn.
        let unread = block.tokens.iter().any(|token| {
            let address = token.address.as_deref().unwrap_or("").to_uppercase();
            token.kind == Kind::Word
                && address.chars().count() == 1
                && !PLAIN_WORDS.contains(&address.as_str())
                && param_of(&address).is_none()
        });
        if unread {
            return None;
        }
    }
    let mut out = Vec::new();
    for role in roles {
        let address = role.token.address.as_deref().unwrap_or("").to_uppercase();
        if role.role != "data" || address.is_empty() {
            continue;
        }
        match block.data.axis_of(&address) {
            Some(axis) if turned.contains(&axis.as_str()) => {}
            _ => continue,
        }
        let param = param_of(&address)?;
        let low = match param.get("min") {
            Json::Int(low) => Some(*low as f64),
            Json::Float(low) => Some(*low),
            _ => None,
        };
        if low.is_some_and(|low| low >= 0.0) {
            continue;
        }
        out.push(role.clone());
    }
    Some(out)
}

fn contains_json(list: &[&Json], entry: &Json) -> bool {
    list.iter().any(|known| same_json(known, entry))
}

fn group_in(entry: &Json, groups: &BTreeSet<String>) -> bool {
    entry
        .get("group")
        .as_str()
        .is_some_and(|group| groups.contains(group))
}

/// The case list of the prelude for the lathe Z mirror (contract item 7), from data.
fn lathe_reasons(block: &Block, moving: bool) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    let written: Vec<&Json> = block.entries.clone();
    let running: Vec<&Json> = block
        .cycles
        .iter()
        .filter(|e| !contains_json(&written, e))
        .copied()
        .collect();
    let mut considered: Vec<&Json> = written.iter().chain(running.iter()).copied().collect();
    if moving {
        considered.extend(
            block
                .in_force_all()
                .into_iter()
                .filter(|e| !contains_json(&written, e)),
        );
    }
    for entry in &considered {
        if block.tracker.entries.of(entry).pitch_feed || block.tracker.entries.of(entry).tapping {
            out.push(("thread".to_string(), modal::py_str(entry.get("code"))));
            break;
        }
    }
    let contour = if written.is_empty() {
        None
    } else {
        contour_range(block)
    };
    let along = contour
        .as_ref()
        .is_some_and(|found| contour_in_scope(block, found));
    let mut first_block = false;
    if !along && !written.is_empty() && running.is_empty() {
        let starts: Vec<&Json> = written
            .iter()
            .filter(|e| {
                sets(block.tracker, e).get("cycle").as_str() == Some("start")
                    && modal::axis_words_of(e) == Some("data")
            })
            .copied()
            .collect();
        if let Some(last) = starts.last() {
            let names: Vec<String> = block
                .tokens
                .iter()
                .filter(|t| {
                    t.kind == Kind::Word
                        && !t.address.as_deref().unwrap_or("").is_empty()
                        && !t.value_text.as_deref().unwrap_or("").is_empty()
                })
                .map(|t| t.address.as_deref().unwrap_or("").to_uppercase())
                .collect();
            let names: Vec<&str> = names.iter().map(String::as_str).collect();
            first_block = modal::cycle_block_of(last, &names) == Some(1);
        }
    }
    let contour_groups = &block.data.contour_groups;
    let both: Vec<&Json> = written.iter().chain(running.iter()).copied().collect();
    for entry in &both {
        let cycle = sets(block.tracker, entry).get("cycle");
        let start_data =
            cycle.as_str() == Some("start") && modal::axis_words_of(entry) == Some("data");
        if start_data || group_in(entry, contour_groups) {
            if !group_in(entry, contour_groups)
                && (along || first_block)
                && contains_json(&written, entry)
            {
                break;
            }
            out.push((
                "roughing-cycle".to_string(),
                modal::py_str(entry.get("code")),
            ));
            break;
        }
    }
    for entry in &both {
        let cycle = sets(block.tracker, entry).get("cycle");
        if !cycle.is_null() && !matches!(cycle.as_str(), Some("cancel") | Some("call-modal-next")) {
            if cycle.as_str() == Some("start")
                && contains_json(&written, entry)
                && !group_in(entry, contour_groups)
                && (along || first_block)
            {
                break;
            }
            out.push(("lathe-cycle".to_string(), modal::py_str(entry.get("code"))));
            break;
        }
    }
    if first_block
        && !out
            .iter()
            .any(|(reason, _)| reason == "roughing-cycle" || reason == "lathe-cycle")
    {
        out.push(("roughing-cycle".to_string(), SECOND_BLOCK.to_string()));
    }
    let motion = block.motion;
    let threaded = out.iter().any(|(reason, _)| reason == "thread");
    if motion_sets(block.tracker, motion).get("path").as_str() == Some("cycle")
        && (moving || block.motion_written)
        && !threaded
    {
        let code = modal::py_str(dict(motion.unwrap_or(&NULL)).get("code"));
        if taper_word(block).is_some() {
            out.push(("single-pass-taper".to_string(), code));
        } else {
            let tracker = block.tracker;
            for (address, along) in tracker.pass_lengths_of(motion).iter() {
                if along != "Z" {
                    continue;
                }
                let found = match tracker.pass_taper(address) {
                    Some(found) => found,
                    None => continue,
                };
                if found.value.as_ref().is_none_or(|value| !value.is_zero()) {
                    out.push((
                        "single-pass-taper".to_string(),
                        format!("{}, {} in force: {}", code, address, found.word),
                    ));
                    break;
                }
            }
        }
    }
    out
}

/// The detail of a `cycle-position` refusal whose only positions are a contour written in the
/// program between two labels, followed by the labels.
pub const CONTOUR_LABELS: &str = "contour between the labels ";

fn name_at(chars: &[char], at: usize) -> Option<usize> {
    let first = *chars.get(at)?;
    if !(first.is_ascii_alphabetic() || first == '_') {
        return None;
    }
    Some(
        at + chars[at..]
            .iter()
            .take_while(|c| c.is_ascii_alphanumeric() || **c == '_')
            .count(),
    )
}

/// The two labels of a contour written as a section of the program (`"START:END"`), upper
/// case, or `None` for any other form.
pub fn contour_labels(text: &str) -> Option<(String, String)> {
    let chars: Vec<char> = lex::py_strip(text).chars().collect();
    let skip = |at: usize| at + chars[at..].iter().take_while(|c| c.is_whitespace()).count();
    if chars.first() != Some(&'"') {
        return None;
    }
    let a0 = skip(1);
    let a1 = name_at(&chars, a0)?;
    let colon = skip(a1);
    if chars.get(colon) != Some(&':') {
        return None;
    }
    let b0 = skip(colon + 1);
    let b1 = name_at(&chars, b0)?;
    let close = skip(b1);
    if close + 1 != chars.len() || chars[close] != '"' {
        return None;
    }
    let first: String = chars[a0..a1].iter().collect();
    let second: String = chars[b0..b1].iter().collect();
    Some((first.to_uppercase(), second.to_uppercase()))
}

fn ent_id(entry: &Ent) -> usize {
    match entry {
        Ent::Db(entry) => *entry as *const Json as usize,
        Ent::Lent(entry) => Rc::as_ptr(entry) as usize,
    }
}

/// Contract item 6: a cycle the database describes, whose every value has a reviewed role.
/// Returns the contours written as a section of the program between two labels.
fn judge_cycles(
    block: &Block,
    roles: &[WordRole],
    add: &mut dyn FnMut(&str, &str),
    op: Option<&Op>,
) -> Vec<(String, String)> {
    let data = block.data;
    let translate = matches!(op, Some(Op::Translate(_)));
    let mut sections = Vec::new();
    for name in &block.unknown_family {
        add("cycle-not-reviewed", name);
    }
    for entry in &block.judged {
        if !params(entry)
            .iter()
            .any(|p| modal::position_of(p).is_some())
        {
            add("cycle-not-reviewed", &modal::py_str(entry.get("code")));
        }
    }
    let written: BTreeSet<String> = block
        .tokens
        .iter()
        .filter(|t| {
            t.kind == Kind::Word
                && !t.address.as_deref().unwrap_or("").is_empty()
                && !t.value_text.as_deref().unwrap_or("").is_empty()
        })
        .map(|t| t.address.as_deref().unwrap_or("").to_uppercase())
        .collect();
    let in_program: BTreeSet<(usize, String)> = roles
        .iter()
        .filter(|r| {
            r.role == "cycle-position"
                && r.axis.is_none()
                && translate
                && contour_labels(&r.token.text).is_some()
        })
        .map(|r| {
            (
                r.entry.as_ref().map(ent_id).unwrap_or(0),
                r.token.address.as_deref().unwrap_or("").to_uppercase(),
            )
        })
        .collect();
    for entry in block.judged.iter().chain(block.call_entries.iter()) {
        let id = *entry as *const Json as usize;
        let mut others: Vec<String> = params(entry)
            .iter()
            .filter(|p| {
                let address = p.get("address").as_str().unwrap_or("");
                modal::position_of(p) == Some("other")
                    && data.axis_of(address).is_none()
                    && !in_program.contains(&(id, address.to_uppercase()))
            })
            .map(|p| p.get("address").as_str().unwrap_or("").to_string())
            .collect();
        let named: Vec<String> = params(entry)
            .iter()
            .filter(|p| {
                modal::position_of(p) == Some("other")
                    && data
                        .axis_of(p.get("address").as_str().unwrap_or(""))
                        .is_some()
            })
            .map(|p| p.get("address").as_str().unwrap_or("").to_string())
            .collect();
        if !named.is_empty() && !named.iter().any(|a| written.contains(&a.to_uppercase())) {
            others.extend(named);
        }
        if !others.is_empty() {
            add(
                "cycle-position",
                &format!(
                    "{} ({})",
                    modal::py_str(entry.get("code")),
                    others.join(", ")
                ),
            );
        }
    }
    for entry in &block.entries {
        if entry.get("group").as_str() == Some("cycle")
            && !sets(block.tracker, entry).get("cycle").truthy()
        {
            let held: Vec<String> = params(entry)
                .iter()
                .filter(|p| matches!(modal::position_of(p), Some("tool-axis") | Some("other")))
                .map(|p| modal::py_str(p.get("address")))
                .collect();
            if !held.is_empty() {
                add(
                    "cycle-position",
                    &format!("{} ({})", modal::py_str(entry.get("code")), held.join(", ")),
                );
            }
        }
    }
    for entry in &block.entries {
        let declared = params(entry);
        if !declared.is_empty()
            && !contains_json(&block.judged, entry)
            && !contains_json(&block.call_entries, entry)
            && declared
                .iter()
                .all(|p| modal::position_of(p) == Some("other"))
        {
            add("cycle-position", &modal::py_str(entry.get("code")));
        }
    }
    for role in roles {
        if role.role == "cycle-position" && role.axis.is_none() {
            let labels = if translate {
                contour_labels(&role.token.text)
            } else {
                None
            };
            match labels {
                Some(labels) => sections.push(labels),
                None => add("cycle-position", lex::py_strip(&role.token.text)),
            }
        }
        let entry = match &role.entry {
            Some(entry) => entry,
            None => continue,
        };
        let is_defined = match (entry, block.defined) {
            (Ent::Db(e), Some(defined)) => std::ptr::eq(*e, defined),
            _ => false,
        };
        if !contains_json(&block.judged, entry.json()) && !is_defined {
            continue;
        }
        let address = role.token.address.as_deref().unwrap_or("").to_uppercase();
        if data.axis_of(&address).is_some() && !address.starts_with('#') {
            continue;
        }
        let found = params(entry.json())
            .into_iter()
            .find(|p| param_address(p) == address);
        let stripped = lex::py_strip(&role.token.text);
        match found {
            None => add("cycle-not-reviewed", stripped),
            Some(_) if role.role == "unknown" => add("cycle-not-reviewed", stripped),
            Some(param) => match modal::position_of(param) {
                None => add("cycle-not-reviewed", stripped),
                Some("mode") => {
                    let number = role.token.value.as_ref().map(lex::decimal_of);
                    if !lex::py_strip(role.token.value_text.as_deref().unwrap_or("")).is_empty()
                        && number.is_none_or(|n| !n.is_zero())
                    {
                        add("cycle-not-reviewed", stripped);
                    }
                }
                Some(_) => {}
            },
        }
    }
    if roles.iter().any(|r| r.role == "tool-axis")
        && !block.return_level
        && block.plane.as_deref() != Some("XY")
    {
        add("cycle-plane", block.plane.as_deref().unwrap_or(""));
    }
    if let Some(axis) = second_axis(block, op) {
        add("cycle-plane", &format!("{}{}", SECOND_AXIS, axis));
    }
    sections
}

/// The word of an axis beside X, Y and Z (U, V, W) that a block running a drilling cycle
/// writes, when the transform moves the axis it runs along. A drilling cycle with a level on
/// the tool axis can drill along W in place of Z (Okuma and Fanuc alike) and take its hole
/// position from U and V, so only a part of the cycle would be moved.
fn second_axis(block: &Block, op: Option<&Op>) -> Option<String> {
    let drills = block.judged.iter().any(|entry| {
        sets(block.tracker, entry).get("cycle").as_str() == Some("start")
            && params(entry)
                .iter()
                .any(|p| modal::position_of(p) == Some("tool-axis"))
    });
    if !drills {
        return None;
    }
    let data = block.data;
    let (_, place) = block.step.moves.iter().find(|(axis, _)| {
        !["X", "Y", "Z"].contains(&axis.as_str())
            && !data.rotary.contains(axis)
            && !data.angular.contains(axis)
            && !data.is_twin(axis)
            && op.is_none_or(|op| moves_along(op, path::parallel_axis(axis)))
    })?;
    Some(lex::py_strip(&block.tokens[*place].text).to_string())
}

/// Whether `op` moves positions along `axis` (`None`: not known, so it may).
fn moves_along(op: &Op, axis: Option<&str>) -> bool {
    let Some(axis) = axis else {
        return true;
    };
    match op {
        Op::Translate(translate) => translate
            .shift
            .get(axis)
            .is_some_and(|shift| !shift.is_zero()),
        Op::Rotate(_) | Op::Mirror(_) => axis != "Z",
        Op::LatheZMirror(_) => true,
    }
}

// ---------------------------------------------------------------------------
// What the straight walk does not see, unknown keywords, system data
// ---------------------------------------------------------------------------

/// The token kinds that stand in front of a block's first word without being one.
const LEAD_KINDS: [Kind; 6] = [
    Kind::Whitespace,
    Kind::BlockNumber,
    Kind::Skip,
    Kind::Comment,
    Kind::Continuation,
    Kind::Label,
];

/// The code of a block that sets or shifts the coordinate system or writes an offset, with its
/// values.
fn shift_set(block: &Block, roles: &[WordRole]) -> Option<String> {
    for entry in &block.entries {
        let setting = entry.get("shift").is_true()
            || (modal::axis_words_of(entry) == Some("data")
                && entry.get("group").as_str() == Some("offset"));
        if !setting || writes_tool_offset(block, entry) {
            continue;
        }
        let values = writes_values(block, !block.tracker.entries.of(entry).words_are_data);
        if !values.is_empty() && entry.get("shiftZeroIsNone").is_true() && all_zero(block) {
            continue;
        }
        let unplaced = roles.iter().any(|r| {
            r.role == "unknown" && !r.token.value_text.as_deref().unwrap_or("").is_empty()
        });
        if !values.is_empty() || unplaced {
            return Some(modal::py_str(entry.get("code")));
        }
    }
    None
}

/// What a block says about a shift of the coordinate system: `Some(true)` for one it sets
/// (`G52 X10.`), `Some(false)` for one it takes back (`G52 X0.`), `None` for neither.
pub fn shift_in(step: &Step, tracker: &PathTracker) -> Option<bool> {
    let shifts = |entry: &Json| {
        entry.get("shift").is_true() || entry.get("group").as_str() == Some("offset")
    };
    if !step.entries.iter().any(|(entry, _, _)| shifts(entry)) {
        return None;
    }
    let block = block_of(step, tracker);
    if shift_set(&block, &roles_in(&block)).is_some() {
        return Some(true);
    }
    let back = |entry: &&Json| entry.get("shiftZeroIsNone").is_true();
    (block.entries.iter().any(back) && all_zero(&block)).then_some(false)
}

/// The work coordinate system a block selects (`G54.1 P2`), as far as the block says: `Some(None)`
/// where its number is not a plain one, or stands in the next line.
pub fn system_in(step: &Step, tracker: &PathTracker) -> Option<Option<String>> {
    let offset = |entry: &&Json| {
        entry.get("group").as_str() == Some("offset") && !entry.get("shiftZeroIsNone").is_true()
    };
    let entry = step
        .entries
        .iter()
        .map(|(entry, _, _)| *entry)
        .find(offset)?;
    let mut name = modal::py_str(entry.get("code"));
    let has = |kind: Kind| step.tokens.iter().filter(move |token| token.kind == kind);
    // `Q339=2`: the number stands behind a parameter.
    if has(Kind::Continuation).next().is_some() || has(Kind::Variable).count() > 1 {
        return Some(None);
    }
    let written = step
        .tokens
        .iter()
        .skip_while(|token| token.kind != Kind::Variable)
        .filter(|token| !matches!(token.kind, Kind::Whitespace | Kind::Comment));
    for token in written {
        name.push(' ');
        name.push_str(&token.text);
    }
    for param in params(entry) {
        let address = param_address(param);
        if let Some(token) = step
            .word(&address)
            .filter(|_| !tracker.axes.known.contains(&address))
        {
            let number = token.value.as_ref().map(lex::decimal_of);
            let Some(number) = number.and_then(|number| number.to_i64()) else {
                return Some(None);
            };
            name.push_str(&format!(" {address}{number}"));
        }
    }
    Some(Some(name))
}

/// The words of a move that may be an axis gEdit cannot place (`B30.` on a lathe), each with
/// whether it goes back to 0. Such an axis stands where it is until it moves again.
pub fn unplaced_axes(step: &Step, tracker: &PathTracker) -> Vec<(String, String, bool)> {
    let letters = ["A", "B", "C", "U", "V", "W"];
    let named = |token: &Token| {
        let address = token.address.as_deref().unwrap_or("").to_uppercase();
        (token.kind == Kind::Word && letters.contains(&address.as_str())).then_some(address)
    };
    if step.cycle.is_some() || !step.tokens.iter().any(|t| named(t).is_some()) {
        return Vec::new();
    }
    let block = block_of(step, tracker);
    let calls = line_has_call(&block).is_some();
    if calls || !(block.motion_written || !step.moves.is_empty()) {
        return Vec::new();
    }
    let roles = roles_in(&block);
    let unknown = roles.iter().filter(|role| role.role == "unknown");
    unknown
        // Klartext `M138 A C` names axes and moves none.
        .filter(|role| !role.token.value_text.as_deref().unwrap_or("").is_empty())
        .filter(|role| !modal::is_assignment(&role.token))
        .filter_map(|role| {
            let zeros = |digits: &str| digits.chars().all(|c| c == '0');
            let value = role.token.value.as_ref();
            let zero = value
                .is_some_and(|v| zeros(&v.int_part) && zeros(v.frac_part.as_deref().unwrap_or("")));
            let text = lex::py_strip(&role.token.text).to_string();
            named(&role.token).map(|axis| (axis, text, zero))
        })
        .collect()
}

/// Whether the control may pass over the block (`/`, behind an `IF`).
pub fn may_not_run(step: &Step) -> bool {
    step.tokens.iter().any(|token| token.kind == Kind::Skip)
        || ways::may_not_run_from(&step.tokens).is_some()
}

/// The mark (`/`, `/2`) with which the control passes over the block: blocks with the same one run
/// together or not at all.
pub fn skip_mark(step: &Step) -> Option<String> {
    let mark = step.tokens.iter().find(|token| token.kind == Kind::Skip)?;
    Some(lex::py_strip(&mark.text).to_string())
}

/// The block and its line, for a message.
pub fn written_at(step: &Step) -> String {
    let text: String = step.tokens.iter().map(|token| &*token.text).collect();
    format!("line {} ({})", step.line, quote(&text))
}

/// The axes that stand at another value when the control passes over a block it may pass over.
pub fn skipped_axes(step: &Step) -> Vec<String> {
    if step.reads.is_empty() || !may_not_run(step) {
        return Vec::new();
    }
    let differs = |axis: &str| {
        let before = path::position(&step.before, axis);
        before.is_none() || before != path::position(&step.after, axis)
    };
    let axes = step.reads.iter().map(|read| read.axis.clone());
    axes.filter(|axis| differs(axis)).collect()
}

/// The rotary axes of the control.
pub fn rotary_axes(tracker: &PathTracker) -> BTreeSet<String> {
    data_of(tracker).rotary_state.borrow().rotary.clone()
}

/// The first code or keyword of a block that the database does not know.
pub fn unknown_code(step: &Step, tracker: &PathTracker) -> Option<String> {
    if let Some(code) = step.unknown_codes.first() {
        return Some(lex::py_strip(code).to_string());
    }
    if !may_be_keyword(&step.tokens) {
        return None;
    }
    unknown_head(&block_of(step, tracker))
}

/// Only a word of letters alone can be such a keyword, or the letters in front of words that are
/// not read ([`unread::unread_head`]); most blocks start with something else.
pub fn may_be_keyword(tokens: &[Token]) -> bool {
    let first = tokens
        .iter()
        .find(|token| !LEAD_KINDS.contains(&token.kind));
    first.is_some_and(|first| {
        first.kind == Kind::Word && first.value_text.as_deref().unwrap_or("").is_empty()
    }) || unread::unread_head(tokens).is_some()
}

/// A block that starts with a keyword the database does not know (`_unknown_head`).
fn unknown_head(block: &Block) -> Option<String> {
    let data = block.data;
    for (i, token) in block.tokens.iter().enumerate() {
        if LEAD_KINDS.contains(&token.kind) {
            continue;
        }
        if token.kind != Kind::Word || block.codes.contains_key(&i) || block.consumed.contains(&i) {
            return None;
        }
        let address = token.address.as_deref().unwrap_or("").to_uppercase();
        if !token.value_text.as_deref().unwrap_or("").is_empty()
            || address.chars().count() < 2
            || !address.chars().all(char::is_alphabetic)
        {
            return None;
        }
        if data.untouched.contains(&address)
            || FK_WORDS.contains(&address.as_str())
            || data.axis_of(&address).is_some()
        {
            return None;
        }
        return Some(lex::py_strip(&token.text).to_string());
    }
    None
}

/// `^\D*(\d+)$`: the number a variable's name ends in.
fn trailing_number(text: &str) -> Option<&str> {
    let digits = text.len() - text.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    if digits == 0 {
        return None;
    }
    let (head, tail) = text.split_at(text.len() - digits);
    if head.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    Some(tail)
}

/// `int(digits) >= at_least` for a run of ASCII digits.
fn digits_at_least(digits: &str, at_least: i64) -> bool {
    let bare = digits.trim_start_matches('0');
    if bare.len() > 18 {
        return true;
    }
    bare.parse::<i64>().unwrap_or(0) >= at_least
}

/// The system variable a block assigns, or `None` (`_system_write`).
fn system_write(block: &Block) -> Option<String> {
    let data = block.data;
    if data.system_variables.is_none() && data.system_from.is_none() {
        return None;
    }
    let tokens = block.tokens;
    let count = tokens.len();
    for (i, token) in tokens.iter().enumerate() {
        if token.kind != Kind::Variable {
            continue;
        }
        let text = lex::py_strip(&token.text);
        let mut system = false;
        if let Some(pattern) = &data.system_variables {
            let chars: Vec<char> = text.chars().collect();
            system = pattern
                .match_at(&chars, 0)
                .is_some_and(|found| found.end() == chars.len());
        }
        if !system {
            if let Some(from) = data.system_from {
                system = trailing_number(text).is_some_and(|digits| digits_at_least(digits, from));
            }
        }
        if !system {
            continue;
        }
        let mut j = i + 1;
        while j < count && matches!(tokens[j].kind, Kind::Whitespace | Kind::Expression) {
            j += 1;
        }
        if j < count && tokens[j].kind == Kind::Operator && lex::py_strip(&tokens[j].text) == "=" {
            let k = j + 1;
            if k < count
                && tokens[k].kind == Kind::Operator
                && lex::py_strip(&tokens[k].text) == "="
            {
                continue;
            }
            return Some(text.to_string());
        }
    }
    None
}

/// The first line of the scope.
fn scope_start(tracker: &PathTracker, data: &GeomData, line: i64) -> i64 {
    if let Some(first) = tracker.first_recorded {
        return first;
    }
    data.first_line.get().unwrap_or(line)
}

/// The parameters of `entry` that are an angle or a side of the working plane (NC-2).
fn in_plane(entry: &Json) -> Vec<String> {
    params(entry)
        .iter()
        .filter(|p| matches!(p.get("inPlane").as_str(), Some("angle") | Some("side")))
        .map(|p| p.get("address").as_str().unwrap_or("").to_string())
        .collect()
}

/// What the lines behind a selection do with the point it leaves the tool at.
pub enum Behind {
    /// Nothing yet: the next line can tell.
    Open,
    /// They leave it behind.
    Free,
    /// The first move takes it, and it has changed: its line and the warning.
    Takes(i64, String),
}

/// Reads one block behind a selection. `pair` holds the axes of its plane, and `moved` those on
/// which the tool stands at another value than in the program as written.
pub fn behind(
    step: &Step,
    tracker: &PathTracker,
    pair: &[&str],
    moved: &BTreeSet<&'static str>,
) -> Behind {
    let masked: Vec<char> = step.masked.chars().collect();
    let mut ends = tracker.cp.patterns.program_end.iter();
    // A called program leaves the tool where it ends.
    let called = call_at(&block_of(step, tracker)).is_some();
    if step.parts || called || ends.any(|end| end.search(&masked).is_some()) {
        return Behind::Free;
    }
    let in_plane = |axis: &str| pair.contains(&axis);
    if step.kind == "machine" && step.moves.iter().any(|(axis, _)| in_plane(axis)) {
        return Behind::Free;
    }
    let reads: Vec<&path::WordRead> = step.reads.iter().filter(|r| in_plane(&r.axis)).collect();
    let arc = step.arc.is_some() || step.polar.is_some();
    if reads.is_empty() && !arc {
        return Behind::Open;
    }
    let says = |what: String| {
        let text = format!(
            "{} is the first move behind the selection, and {what}, which this run has changed. The tool now goes another way there than in the program as written. Select on to a block that writes {} as positions, or check that block.",
            written_at(step),
            pair.join(" and ")
        );
        Behind::Takes(step.line, text)
    };
    if arc || reads.iter().any(|read| read.incremental != Some(false)) {
        if moved.is_empty() {
            return Behind::Free;
        }
        return says("it counts from the end of the selection".to_string());
    }
    let mut missing = pair.iter().filter(|axis| moved.contains(*axis));
    let missing = missing.find(|axis| reads.iter().all(|read| read.axis != **axis));
    match missing {
        Some(axis) => says(format!(
            "it writes no {axis}: it takes {axis} from the end of the selection"
        )),
        None if may_not_run(step) => Behind::Open,
        None => Behind::Free,
    }
}

/// The block above a selection that puts the tool where the selection starts in X and Y.
pub struct PlaneAbove {
    line: String,
    /// It is a rapid move to that point, and the tool is the same since.
    positions: bool,
}

impl PlaneAbove {
    /// The line, where a selection can start at it.
    pub fn start(&self) -> Option<&str> {
        self.positions.then_some(&*self.line)
    }
}

/// Keeps the last block above a selection that writes X or Y.
pub fn follow_plane(above: &mut Option<PlaneAbove>, step: &Step, tracker: &PathTracker) {
    note_tool(above, step, tracker);
    if step.polar.is_some() || step.reads.iter().any(|r| matches!(&*r.axis, "X" | "Y")) {
        *above = Some(PlaneAbove {
            line: written_at(step),
            positions: step.kind == "move" && !cuts(step, tracker) && !may_not_run(step),
        });
    }
}

/// Behind a tool change the lines above belong to another tool.
pub fn note_tool(above: &mut Option<PlaneAbove>, step: &Step, tracker: &PathTracker) {
    let trigger = tracker.cp.patterns.tool_trigger.as_ref();
    let tool = step.entries.iter().any(|(entry, _, _)| {
        let code: Vec<char> = modal::py_str(entry.get("code")).chars().collect();
        entry.get("group").as_str() == Some("tool")
            || trigger.is_some_and(|trigger| trigger.is_match(&code))
    });
    if let Some(above) = above.as_mut().filter(|_| tool) {
        above.positions = false;
    }
}

/// The block runs at feed, or runs a cycle. Where the text does not say yet whether a move runs at
/// feed or at rapid, it counts as feed.
pub fn cuts(step: &Step, tracker: &PathTracker) -> bool {
    step.cycle.is_some() || !rapid(&block_of(step, tracker))
}

/// The block moves at rapid, whatever cycle it calls.
pub fn at_rapid(step: &Step, tracker: &PathTracker) -> bool {
    rapid(&block_of(step, tracker))
}

/// The block moves at rapid (`_rapid`).
fn rapid(block: &Block) -> bool {
    if motion_sets(block.tracker, block.motion)
        .get("motion")
        .as_str()
        == Some("rapid")
    {
        return true;
    }
    let rapid = match &block.data.rapid {
        Some(rapid) => rapid,
        None => return false,
    };
    if block
        .entries
        .iter()
        .any(|e| modal::py_str(e.get("code")).to_uppercase() == *rapid && e.get("code").truthy())
    {
        return true;
    }
    let spellings = &block.data.rapid_spellings;
    let words: Vec<String> = block
        .tokens
        .iter()
        .filter(|t| {
            matches!(t.kind, Kind::Word | Kind::Keyword)
                && t.value_text.as_deref().unwrap_or("").is_empty()
        })
        .map(|t| t.address.as_deref().unwrap_or("").to_uppercase())
        .collect();
    if words.iter().any(|w| spellings.contains(w)) {
        return true;
    }
    words
        .windows(2)
        .any(|pair| spellings.contains(&format!("{} {}", pair[0], pair[1])))
}

/// The axes whose positions `op` changes (NC-9).
fn changed_axes(op: &Op, data: &GeomData) -> Vec<String> {
    match op {
        Op::Translate(translate) => translate
            .shift
            .iter()
            .filter(|(axis, shift)| !shift.is_zero() && data.axes.contains(*axis))
            .map(|(axis, _)| axis.to_string())
            .collect(),
        Op::LatheZMirror(_) => vec!["Z".to_string()],
        Op::Mirror(mirror) if quarter(&mirror.degrees).is_some() => {
            if matches!(quarter(&mirror.degrees), Some(1) | Some(3)) {
                vec!["X".to_string()]
            } else {
                vec!["Y".to_string()]
            }
        }
        _ => vec!["X".to_string(), "Y".to_string()],
    }
}

/// What a block takes from the block before it, for a jump back to a block above it.
#[derive(Clone, Copy)]
pub struct Need {
    line: i64,
    /// The axes whose place at the start of the block it needs, as a [`mask`].
    axes: u8,
    /// The axes it writes as an absolute position. Kept only where a block number can be a
    /// target: a loop and a label say themselves which axes differ.
    writes: u8,
    /// Whether the control may leave the order of the lines here, or skip the block.
    leaves: bool,
}

fn mask<'x>(axes: impl IntoIterator<Item = &'x String>) -> u8 {
    let mut out = 0;
    for axis in axes {
        out |= match axis.as_str() {
            "X" => 1,
            "Y" => 2,
            "pole" => 4,
            _ => 0,
        };
    }
    out
}

/// The axes of the plane (and `pole`) whose position at the start of the block a rotation or
/// a mirror reads to write the block.
pub(crate) fn needs(block: &Block, roles: &[WordRole], op: &Op) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    if !matches!(op, Op::Rotate(_) | Op::Mirror(_)) {
        return out;
    }
    let exact = is_exact(op);
    let both = matches!(op, Op::Rotate(_)) || !exact;
    let plane: BTreeSet<String> = ["X".to_string(), "Y".to_string()].into_iter().collect();
    let in_plane = |r: &WordRole| r.axis.as_ref().is_some_and(|a| plane.contains(a));
    let groups: [(&[&str], &str); 2] = [
        (&["point", "cycle-position"], "point-inc"),
        (&["pole"], "pole-inc"),
    ];
    for (absolute_roles, increment) in groups {
        let absolute: BTreeSet<String> = roles
            .iter()
            .filter(|r| absolute_roles.contains(&r.role) && in_plane(r))
            .filter_map(|r| r.axis.clone())
            .collect();
        let increments: BTreeSet<String> = roles
            .iter()
            .filter(|r| r.role == increment && in_plane(r))
            .filter_map(|r| r.axis.clone())
            .collect();
        if absolute.is_empty() && increments.is_empty() {
            continue;
        }
        if absolute.is_empty() {
            if !exact {
                out.extend(plane.iter().cloned());
            }
            continue;
        }
        if !increments.is_empty() {
            out.extend(plane.iter().cloned());
        } else if both && absolute.len() == 1 {
            out.extend(plane.difference(&absolute).cloned());
        }
    }
    if roles.iter().any(|r| r.role.starts_with("polar"))
        || (block.pole_use && roles.iter().any(|r| VECTOR_ROLES.contains(&r.role)))
    {
        out.insert("pole".to_string());
    }
    out
}

/// What the straight walk does not see (`_flow_reasons`).
fn flow_reasons(
    step: &Step,
    block: &Block,
    roles: &[WordRole],
    op: &Op,
    add: &mut dyn FnMut(&str, &str),
    found: &std::cell::RefCell<OrdMap<Refusal>>,
) {
    let data = block.data;
    let tracker = block.tracker;
    let line = step.line;
    let name = op_name(op);
    let turning = TURNING.contains(&name);
    let unsure = &step.unsure;
    let needs = if turning {
        needs(block, roles, op)
    } else {
        BTreeSet::new()
    };
    // A block number a jump goes back to is not seen before the jump, so every block counts
    // where the control has jumps.
    if tracker.flow.recording {
        if !needs.is_empty() {
            data.needs.borrow_mut().push(Need {
                line,
                axes: mask(&needs),
                writes: 0,
                leaves: false,
            });
        }
    } else if tracker.flow.jumps && turning {
        let writes = step.reads.iter().filter(|r| r.incremental == Some(false));
        let need = Need {
            line,
            axes: mask(&needs),
            writes: mask(writes.map(|r| &r.axis)),
            leaves: tracker.flow.left == line || step.tokens.iter().any(|t| t.kind == Kind::Skip),
        };
        if need.axes != 0 || need.writes != 0 || need.leaves {
            data.needs.borrow_mut().push(need);
        }
    }
    for event in &step.flow {
        if event.kind == "modal" || event.kind == "target" {
            add("jump", &event.detail);
        } else if event.kind == "reentry" && turning {
            let first = scope_start(tracker, data, line);
            if event.line < first {
                add(
                    "position-unknown",
                    &format!("the blocks from line {} run again from here", event.line),
                );
                continue;
            }
            let wanted = mask(&event.axes);
            let held = data.needs.borrow();
            let from = held.partition_point(|need| need.line < event.line);
            // What every pass has written by itself, as long as no block could be left out.
            let (mut written, mut sure) = (0, true);
            for need in held[from..].iter().take_while(|need| need.line <= line) {
                if need.axes & wanted & !written != 0 {
                    add(
                        "position-unknown",
                        &format!("line {}{}", need.line, RUNS_AGAIN),
                    );
                    break;
                }
                sure = sure && !need.leaves;
                if sure {
                    written |= need.writes;
                }
            }
        }
    }
    if !unsure.is_empty() && !needs.is_empty() {
        let plane: Vec<String> = needs
            .iter()
            .filter(|a| unsure.contains(*a) && *a != "pole")
            .cloned()
            .collect();
        if !plane.is_empty() {
            add("position-unknown", &plane.join(", "));
        }
    }
    if unsure.contains("pole") && needs.contains("pole") {
        add("pole-unknown", "");
    }
    if !unsure.is_empty() {
        let affected: Vec<&WordRole> = roles.iter().filter(|r| affects(r, op)).collect();
        let state = data.rotary_state.borrow();
        let rotary: Vec<&String> = state
            .rotary
            .iter()
            .filter(|a| unsure.contains(*a))
            .collect();
        if !affected.is_empty() && !rotary.is_empty() {
            if turning {
                add("rotary-word", &format!("{} (not known)", rotary[0]));
            } else if matches!(op, Op::Translate(_)) && tracker.interp.tcp().is_none() {
                for role in &affected {
                    let turned: Vec<String> = state
                        .turning(role.axis.as_deref().unwrap_or(""))
                        .into_iter()
                        .filter(|a| unsure.contains(a))
                        .collect();
                    if let Some(first) = turned.first() {
                        add("rotary-turned", first);
                        break;
                    }
                }
            }
        }
    }
    let mut unwritten: BTreeSet<String> = step.unwritten.iter().cloned().collect();
    if !unwritten.is_empty() {
        let motion = motion_sets(block.tracker, block.motion)
            .get("motion")
            .as_str();
        let linear = step
            .moves
            .iter()
            .any(|(axis, _)| !data.rotary.contains(axis));
        let moves = linear || step.arc.is_some();
        let mut cut =
            motion == Some("feed") && moves && block.machine_entries.is_empty() && !rapid(block);
        let mut changed = changed_axes(op, data);
        let has_cycle = step.cycle.as_deref().is_some_and(|c| !c.is_empty());
        if !cut && has_cycle && !found.borrow().contains_key("cycle-position") {
            let written_here: BTreeSet<String> =
                step.moves.iter().map(|(axis, _)| axis.clone()).collect();
            unwritten = unwritten.difference(&written_here).cloned().collect();
            changed.retain(|a| *a != block.tool_axis);
            cut = true;
        }
        if cut {
            for axis in &changed {
                if unwritten.contains(axis) {
                    let reason = if matches!(op, Op::Translate(_)) {
                        "axis-unwritten"
                    } else {
                        "position-unknown"
                    };
                    add(reason, axis);
                    break;
                }
            }
        }
    }
}

/// FB-2: whether `role` is a component of the tool direction that a turn or a mirror would
/// change.
fn tool_direction_turned(block: &Block, role: &WordRole, op: &Op) -> bool {
    let address = role.token.address.as_deref().unwrap_or("").to_uppercase();
    let entry = match &role.entry {
        Some(entry)
            if role.role == "untouched"
                && role.number_class.as_deref() == Some("count")
                && block.data.centre_words.contains(&address) =>
        {
            entry.json()
        }
        _ => return false,
    };
    if matches!(
        dict(entry).get("group").as_str(),
        Some("cycle") | Some("motion")
    ) {
        return false;
    }
    // A number the database says is no position (Haas `M101 I1.`, a time in seconds).
    let written = param_db(&[entry], &address);
    if written.is_some_and(|(_, param)| modal::position_of(param) == Some("none")) {
        return false;
    }
    if !machine::redefines_arc_centre(entry, block.tracker.profile) {
        return false;
    }
    let axis = path::centre_axis(&address);
    let moved: &[&str] = match op {
        Op::LatheZMirror(mirror) => lathe_mirror_axes(mirror),
        _ => &["X", "Y"],
    };
    if !axis.is_some_and(|axis| moved.contains(&axis)) {
        return false;
    }
    let (literal, _) = path::literal_of(&role.token);
    let literal = match literal {
        Some(literal) => literal,
        None => return true,
    };
    let digits = format!(
        "{}{}",
        literal.int_part,
        literal.frac_part.as_deref().unwrap_or("")
    );
    !digits.trim_matches('0').is_empty()
}

fn applies(table: &[(&str, &[&str], &str)], reason: &str, name: &str) -> bool {
    table
        .iter()
        .find(|(known, _, _)| *known == reason)
        .is_some_and(|(_, ops, _)| ops.contains(&name))
}

fn nonzero_at(positions: &path::Positions, axis: &str) -> bool {
    path::position(positions, axis).is_some_and(|value| !value.is_zero())
}

/// Why `step` cannot be changed by `op`: the reasons of [`REASONS`] that apply, in the
/// table's order (`refusals_of`).
pub fn refusals_of<'a>(
    step: &Step<'a>,
    roles: &[WordRole<'a>],
    tracker: &mut PathTracker<'a>,
    op: &Op,
    context: &Json,
) -> Result<Vec<Refusal>, String> {
    ensure_data(tracker);
    let tracker = &*tracker;
    refusals_in(step, roles, &block_of(step, tracker), op, context)
}

/// [`refusals_of`] for a block already read.
pub fn refusals_in<'a>(
    step: &Step<'a>,
    roles: &[WordRole<'a>],
    block: &Block<'_, 'a>,
    op: &Op,
    context: &Json,
) -> Result<Vec<Refusal>, String> {
    let name = op_name(op);
    let data = block.data;
    let tracker = block.tracker;
    let interp = &tracker.interp;
    let line = step.line;
    if data.first_line.get().is_none() {
        data.first_line.set(Some(line));
    }
    let written = block.written();
    let found: std::cell::RefCell<OrdMap<Refusal>> = std::cell::RefCell::new(OrdMap::new());
    let mut add = |reason: &str, detail: &str| {
        let mut held = found.borrow_mut();
        if !held.contains_key(reason) && applies(REASONS, reason, name) {
            held.insert(reason, Refusal::new(line, reason, &written, detail));
        }
    };

    let affected: Vec<&WordRole> = roles.iter().filter(|r| affects(r, op)).collect();
    let positions: Vec<&WordRole> = roles
        .iter()
        .filter(|r| VECTOR_ROLES.contains(&r.role) || r.role.starts_with("polar"))
        .collect();
    let moving = !affected.is_empty()
        || !positions.is_empty()
        || block.motion_written
        || !step.moves.is_empty();
    let lathe_z = matches!(op, Op::LatheZMirror(_));

    if moving {
        if name == "rotate" && data.lathe {
            add("lathe-rotate", "");
        }
        if name == "mirror" && data.lathe {
            add("lathe-x-mirror", "");
        }
        if lathe_z && !data.lathe {
            add("mill-z-mirror", "");
        }
        if !found.borrow().is_empty() {
            let held = found.borrow();
            return Ok(held.iter().map(|(_, r)| r.clone()).collect());
        }
    }
    if !affected.is_empty() && TURNING.contains(&name) && found.borrow().is_empty() {
        let wanted = if lathe_z { "ZX" } else { "XY" };
        if block.plane.as_deref() != Some(wanted) {
            add("plane", block.plane.as_deref().unwrap_or("not known"));
        }
    }

    let opened: Vec<_> = interp
        .open_frames()
        .into_iter()
        .filter(|f| f.line == line)
        .collect();
    if !opened.is_empty()
        && block
            .entries
            .iter()
            .any(|e| modal::frame_of(e) == Some("open"))
    {
        add(
            "frame",
            &frame_detail(interp, &opened[opened.len() - 1], false),
        );
    }
    if let Some(frame) = interp.frame() {
        if moving {
            add("frame", &frame_detail(interp, &frame, true));
        }
    }
    if let Some(system) = interp.other_system() {
        if moving {
            match interp.unknown_system() {
                Some(at) => add(
                    "frame",
                    &format!("{}{} (line {})", UNKNOWN_SYSTEM, at.code, at.line),
                ),
                None => add("frame", &format!("{}{}", OTHER_SYSTEM, system.code)),
            }
        }
    }
    if block.in_machine && TURNING.contains(&name) {
        for (axis, place) in &step.moves {
            let token = &block.tokens[*place];
            let zero = token
                .value
                .as_ref()
                .is_some_and(|value| lex::decimal_of(value).is_zero());
            if data.rotary.contains(axis) && !zero {
                add("rotary-word", lex::py_strip(&token.text));
            }
        }
    }
    if let Some(shift) = shift_set(block, roles) {
        add("coordinate-shift", &shift);
    }
    if !block.machine_entries.is_empty() {
        let change = machine_change(block, roles, op, context)?;
        if change != Some(false) {
            let through = block.machine_entries.iter().any(|e| !params(e).is_empty());
            add(
                if through {
                    "intermediate-point"
                } else {
                    "machine-distance"
                },
                &modal::py_str(block.machine_entries[0].get("code")),
            );
        }
    }

    if let Some(system) = system_write(block) {
        add("coordinate-shift", &system);
    }

    if let Some(call) = call_at(block) {
        add("call", &call);
    }
    if let Some(probe) = cycles::probe_under_cycle(step, &tracker.interp) {
        add("cycle-probe", &probe);
    }
    if let Some(first) = step.unknown_codes.first() {
        add("unknown-code", first);
    } else if let Some(head) = unknown_head(block) {
        add("unknown-code", &head);
    }
    let behind = unread::behind_assignment(block.tokens);
    for role in &affected {
        // An argument of a call has no place of its own.
        let at = match role.place {
            Some(place) => behind.iter().find(|at| **at == place),
            None => (behind.iter()).find(|at| block.tokens[**at].kind == Kind::Call),
        };
        if let Some(at) = at {
            add("word-unknown", &behind_variable(&block.tokens[*at]));
            continue;
        }
        if SWAPPED_ROLES.contains(&role.role) {
            continue;
        }
        let token = &role.token;
        let stripped = lex::py_strip(&token.text);
        if path::literal_of(token).0.is_none() {
            add("expression", stripped);
            continue;
        }
        let (value, _) = read_word_in(role, tracker, data, Some(&block.units), context);
        if value.is_none() {
            let reason = if reading_of(token, tracker, data, Some(role)) == "unknown" {
                "distance-assumed"
            } else {
                "machine-dependent"
            };
            add(reason, stripped);
        }
    }
    for role in &affected {
        if matches!(
            role.role,
            "point" | "point-inc" | "cycle-position" | "tool-axis" | "pole" | "pole-inc"
        ) {
            let address = role.token.address.as_deref().unwrap_or("").to_uppercase();
            if !block.return_level
                && block.mode_from_distance(&role.token, &address)
                && block.distance_assumed()
            {
                add("distance-assumed", lex::py_strip(&role.token.text));
            }
        }
    }
    let before = &step.before;
    if let Op::Translate(translate) = op {
        let shifted: Vec<&str> = translate
            .shift
            .iter()
            .filter(|(axis, shift)| !shift.is_zero() && data.axes.contains(*axis))
            .map(|(axis, _)| axis)
            .collect();
        let moved: BTreeSet<&str> = roles
            .iter()
            .filter(|r| r.role == "point-inc")
            .filter_map(|r| r.axis.as_deref())
            .collect();
        for axis in &shifted {
            if moved.contains(axis) && path::position(before, axis).is_none() {
                add("axis-unwritten", axis);
            }
        }
        if shifted.contains(&block.tool_axis.as_str()) {
            for (i, token) in block.tokens.iter().enumerate() {
                if token.kind != Kind::Call {
                    continue;
                }
                let (entry, code) = match block.codes.get(&i) {
                    Some(found) => found,
                    None => continue,
                };
                let empty = path::empty_levels(token, entry);
                if !empty.is_empty() {
                    add(
                        "cycle-level-empty",
                        &format!("{} {}", code, empty.join(", ")),
                    );
                    break;
                }
            }
        }
    }
    let rounding_mirror = matches!(op, Op::Mirror(mirror) if quarter(&mirror.degrees).is_none());
    if matches!(op, Op::Rotate(_)) || rounding_mirror {
        let written_axes: BTreeSet<&str> = roles
            .iter()
            .filter(|r| matches!(r.role, "point" | "cycle-position"))
            .filter_map(|r| r.axis.as_deref())
            .filter(|a| *a == "X" || *a == "Y")
            .collect();
        if written_axes.len() == 1 {
            let other = if written_axes.contains("X") { "Y" } else { "X" };
            if path::position(before, other).is_none() {
                add("position-unknown", other);
            }
        }
    }

    let fk: Vec<&str> = block
        .tokens
        .iter()
        .filter(|t| {
            t.kind == Kind::Word
                && FK_WORDS.contains(&t.address.as_deref().unwrap_or("").to_uppercase().as_str())
                && t.value_text.as_deref().unwrap_or("").is_empty()
        })
        .map(|t| lex::py_strip(&t.text))
        .collect();
    if let Some(first) = fk.first() {
        add("fk-contour", first);
    } else if moving {
        for role in roles {
            if role.role != "unknown" {
                continue;
            }
            if TURNING.contains(&name) || modal::is_assignment(&role.token) {
                add("word-unknown", lex::py_strip(&role.token.text));
            }
        }
    }
    if !block.in_machine {
        for role in &swallowed_roles(block) {
            let unplaced = role.role == "unknown" && moving && TURNING.contains(&name);
            if unplaced || affects(role, op) {
                add("word-unknown", lex::py_strip(&role.token.text));
            }
        }
    }
    let after = &step.after;
    if TURNING.contains(&name) {
        for role in roles {
            if tool_direction_turned(block, role, op) {
                add("word-unknown", lex::py_strip(&role.token.text));
            }
        }
        for role in roles {
            let axis = match role.axis.as_deref() {
                Some(axis) if VECTOR_ROLES.contains(&role.role) => axis,
                _ => continue,
            };
            let address = role.token.address.as_deref().unwrap_or("").to_uppercase();
            if data.rotary.contains(axis) || data.rotary.contains(&address) {
                let value = path::position(after, axis);
                if value.is_none_or(|v| !v.is_zero()) {
                    add("rotary-word", lex::py_strip(&role.token.text));
                }
            }
        }
        if !affected.is_empty() {
            let state = data.rotary_state.borrow();
            for rotary in &state.rotary {
                for positions in [before, after] {
                    if let Some(value) = path::position(positions, rotary) {
                        if !value.is_zero() {
                            add("rotary-word", &format!("{}{}", rotary, trim(value)));
                        }
                    }
                }
                if tracker.unread_turns.contains(rotary) {
                    add("rotary-word", &format!("{rotary} (not known)"));
                }
            }
        }
    }
    let shift_pending: BTreeSet<String> = if data.increment_travels_shift && shifts_zero(step) {
        linear_axes(data)
    } else {
        data.shift_pending.borrow().clone()
    };
    if TURNING.contains(&name) && !shift_pending.is_empty() {
        let pending: Vec<String> = changed_axes(op, data)
            .into_iter()
            .filter(|a| shift_pending.contains(a))
            .collect();
        if !pending.is_empty() && affected.iter().any(|r| r.role == "point-inc") {
            add("shift-increment", &pending.join(", "));
        }
    }
    if matches!(op, Op::Translate(_)) && interp.tcp().is_none() && !affected.is_empty() {
        let state = data.rotary_state.borrow();
        for role in &affected {
            for rotary in state.turning(role.axis.as_deref().unwrap_or("")) {
                for positions in [before, after] {
                    if nonzero_at(positions, &rotary) {
                        add("rotary-turned", &rotary);
                    }
                }
                if tracker.unread_turns.contains(&rotary) {
                    add("rotary-turned", &format!("{rotary}, not known"));
                }
            }
        }
    }

    if lathe_z {
        for (reason, detail) in lathe_reasons(block, moving) {
            add(&reason, &detail);
        }
        if counter_spindle_y_is(context, COUNTER_SPINDLE_Y_UNKNOWN) {
            let moves_y = |role: &&&WordRole| {
                let value = role.token.value.as_ref();
                role.axis.as_deref() == Some("Y")
                    && value.is_none_or(|value| !lex::decimal_of(value).is_zero())
            };
            if let Some(role) = affected.iter().find(|role| moves_y(role)) {
                add("counter-spindle-y", lex::py_strip(&role.token.text));
            }
        }
        if !found.borrow().contains_key("roughing-cycle")
            && contour_flips(block, roles, op).is_none()
        {
            add("roughing-cycle", "");
        }
        let written_words: BTreeSet<String> = block
            .tokens
            .iter()
            .filter(|t| t.kind == Kind::Word && !t.value_text.as_deref().unwrap_or("").is_empty())
            .map(|t| t.address.as_deref().unwrap_or("").to_uppercase())
            .collect();
        for entry in &block.entries {
            let signed: Vec<String> = params(entry)
                .iter()
                .filter(|p| {
                    p.get("signOf").as_str() == Some("next-move")
                        && written_words.contains(&param_address(p))
                })
                .map(|p| p.get("address").as_str().unwrap_or("").to_string())
                .collect();
            if let Some(first) = signed.first() {
                add(
                    "chamfer-sign",
                    &format!("{} {}", modal::py_str(entry.get("code")), first),
                );
            }
        }
    } else {
        let sections = judge_cycles(block, roles, &mut add, Some(op));
        if !sections.is_empty() && !found.borrow().contains_key("cycle-position") {
            let joined: Vec<String> = sections
                .iter()
                .map(|(a, b)| format!("{}:{}", a, b))
                .collect();
            add(
                "cycle-position",
                &format!("{}{}", CONTOUR_LABELS, joined.join(";")),
            );
        }
        let mut cycles: Vec<&Json> = block.judged.clone();
        if let Some(defined) = block.defined {
            let runs_here = !block.call_entries.is_empty()
                || step
                    .cycle
                    .as_deref()
                    .is_some_and(|c| Some(c) == defined.get("code").as_str());
            if !contains_json(&cycles, defined) && runs_here {
                cycles.push(defined);
            }
        }
        for entry in &cycles {
            let angles = in_plane(entry);
            if !angles.is_empty() {
                add(
                    "cycle-angle",
                    &format!(
                        "{} ({})",
                        modal::py_str(entry.get("code")),
                        angles.join(", ")
                    ),
                );
                break;
            }
        }
    }

    if let (Some(arc), true) = (block.arc, moving) {
        let code = modal::py_str(arc.get("code"));
        if let Some(off) = &block.off_turning_plane {
            if TURNING.contains(&name) {
                add("arc-unsupported", &format!("{} ({} in force)", code, off));
            }
        }
        let other_radius = |r: &&WordRole| {
            r.role == "radius"
                && !path::RADIUS_WORDS.contains(
                    &r.token
                        .address
                        .as_deref()
                        .unwrap_or("")
                        .to_uppercase()
                        .as_str(),
                )
        };
        if path::UNRESOLVED_ARCS.contains(&code.as_str()) {
            if !is_exact(op) {
                add("arc-tangential", &code);
            }
        } else if modal::arc_direction_of(arc).is_none() && data.direction_words.is_empty() {
            add("arc-unsupported", &code);
        } else if modal::arc_direction_of(arc).is_some() && roles.iter().any(|r| other_radius(&r)) {
            let declared = path::declared_radius(Some(arc));
            let plain = roles
                .iter()
                .filter(|r| other_radius(r))
                .all(|r| Some(r.token.address.as_deref().unwrap_or("").to_uppercase()) == declared);
            if !(plain && declared.is_some() && is_exact(op)) {
                add("arc-unsupported", &code);
            }
        }
    }
    if name == "mirror" || name == "lathe-z-mirror" {
        for role in roles {
            let entry = role.entry.as_ref().map(Ent::json).unwrap_or(&NULL);
            let stripped = lex::py_strip(&role.token.text);
            if role.role == "code-arc" {
                if swap_partner(entry, tracker.codes, "arcDirection")?.is_none() {
                    add("swap-unknown", stripped);
                }
            } else if role.role == "code-comp" {
                if swap_partner(entry, tracker.codes, "compSide")?.is_none() {
                    add("swap-unknown", stripped);
                }
            } else if role.role == "direction"
                && swap_word(&role.token.text, tracker.profile).is_none()
            {
                add("swap-unknown", stripped);
            }
        }
        if let Some((place, code)) = set_in_machine(block, moving) {
            add("selection-mode", &format!("{}{}", place, code));
        }
        for entry in &block.entries {
            if sets(block.tracker, entry).get("radiusComp").as_str() == Some("on")
                && modal::comp_side_of(entry).is_none()
            {
                add("swap-unknown", &modal::py_str(entry.get("code")));
            }
        }
    }
    if block.pole_use && (!positions.is_empty() || !step.moves.is_empty()) {
        let pair = path::plane_axes(block.plane.as_deref().unwrap_or(""));
        let pole = &step.pole;
        let known = pair.is_some_and(|(a, b)| pole.get(a).is_some() && pole.get(b).is_some());
        if !known {
            add("pole-unknown", "");
        } else {
            let set_at = step.pole_line;
            let first = scope_start(tracker, data, line);
            if set_at != 0 && set_at < first {
                add("pole-unknown", &format!("set on line {}", set_at));
            }
        }
    }

    flow_reasons(step, block, roles, op, &mut add, &found);

    let mut out: Vec<Refusal> = found.borrow().iter().map(|(_, r)| r.clone()).collect();
    let place = |r: &Refusal| reason_order(&r.reason).unwrap_or(usize::MAX);
    out.sort_by_key(|r| (is_said_later(r), place(r)));
    Ok(out)
}

/// The detail of a `frame` refusal, for [`detail_text`]: the code that opened the frame and
/// (with `line`) where, marked when the frame is one gEdit cannot read (`frameUnread`).
fn frame_detail(interp: &modal::ModalInterpreter, frame: &modal::CodeAt, line: bool) -> String {
    let at = if line {
        format!("{} (line {})", frame.code, frame.line)
    } else {
        frame.code.clone()
    };
    let unread = interp
        .code_entry(&frame.code)
        .is_some_and(|entry| entry.frame_unread);
    let from_start = interp
        .entry(&frame.code)
        .is_some_and(crate::modal::from_start);
    if unread {
        format!("{}{}", UNREAD_FRAME, at)
    } else if from_start {
        format!("{}{}", START_FRAME, at)
    } else {
        at
    }
}

/// For a mirror: the arc direction or the compensation side this block takes over from a
/// block in the machine coordinate system, or under a work system gEdit cannot tell, where it
/// was left as written; with the prefix of the text that says which.
fn set_in_machine(block: &Block, moving: bool) -> Option<(&'static str, String)> {
    let interp = &block.tracker.interp;
    if !moving || block.in_machine {
        return None;
    }
    interp.groups().iter().find_map(|(_, value)| {
        let entry = interp.entry(&value.code)?;
        let sided = modal::comp_side_of(entry).is_some()
            || (modal::arc_direction_of(entry).is_some()
                && block.arc.is_some_and(|arc| same_json(arc, entry)));
        if !sided {
            return None;
        }
        if interp.in_machine_span(value.line) {
            Some((SET_IN_MACHINE, value.code.clone()))
        } else if interp.in_unknown_span(value.line) {
            Some((SET_IN_UNKNOWN, value.code.clone()))
        } else {
            None
        }
    })
}

/// The information rows of [`INFO`] for `step` (`notes_of`).
pub fn notes_of<'a>(
    step: &Step<'a>,
    roles: &[WordRole<'a>],
    tracker: &mut PathTracker<'a>,
    op: &Op,
    context: &Json,
) -> Result<Vec<Refusal>, String> {
    ensure_data(tracker);
    let tracker = &*tracker;
    notes_in(step, roles, &block_of(step, tracker), op, context)
}

/// [`notes_of`] for a block already read.
pub fn notes_in<'a>(
    step: &Step<'a>,
    roles: &[WordRole<'a>],
    block: &Block<'_, 'a>,
    op: &Op,
    context: &Json,
) -> Result<Vec<Refusal>, String> {
    let name = op_name(op);
    let line = step.line;
    let data = block.data;
    let mut out = Vec::new();
    if !block.machine_entries.is_empty()
        && block.tracker.interp.other_system().is_none()
        && !writes_values(block, true).is_empty()
        && machine_change(block, roles, op, context)? == Some(false)
    {
        out.push(Refusal::new(
            line,
            "machine-position",
            &block.written(),
            &modal::py_str(block.machine_entries[0].get("code")),
        ));
    }
    if block.blank && applies(INFO, "blank", name) && !data.blank_noted.get() {
        data.blank_noted.set(true);
        out.push(Refusal::new(line, "blank", &block.written(), "BLK FORM"));
    }
    if name == "translate" {
        let moving = roles.iter().any(|r| VECTOR_ROLES.contains(&r.role)) || block.motion_written;
        for role in roles {
            if moving && role.role == "unknown" && !modal::is_assignment(&role.token) {
                out.push(Refusal::new(
                    line,
                    "word-left",
                    &block.written(),
                    lex::py_strip(&role.token.text),
                ));
                break;
            }
        }
        let affected = roles.iter().any(|r| affects(r, op));
        if data.tcp_table
            && !data.tcp_noted.get()
            && block.tracker.interp.tcp().is_some()
            && affected
        {
            data.tcp_noted.set(true);
            let setting = tcp_setting(block.tracker.profile);
            out.push(Refusal::new(line, "tcp-table", &block.written(), setting));
        }
        if !data.cycle_r_with.is_empty() && affected {
            if let Some(left) = cycle_r_left(block, context) {
                out.push(Refusal::new(line, "cycle-r-left", &block.written(), &left));
            }
        }
    }
    Ok(out)
}

/// Python's `==` of two JSON values (a whole number equals the same float).
fn py_eq(a: &Json, b: &Json) -> bool {
    match (a, b) {
        (Json::Int(x), Json::Float(y)) | (Json::Float(y), Json::Int(x)) => (*x as f64) == *y,
        (Json::Bool(x), Json::Int(y)) | (Json::Int(y), Json::Bool(x)) => (*x as i64) == *y,
        _ => a == b,
    }
}

/// NC-9: the `R` word a drilling cycle writes and the shift leaves, on a machine set to the
/// Series 15 format (`_cycle_r_left`).
fn cycle_r_left(block: &Block, context: &Json) -> Option<String> {
    let data = block.data;
    let kept = block.cycles.iter().any(|e| {
        params(e).iter().any(|p| {
            modal::py_str(p.get("address")).to_uppercase() == "R"
                && p.get("position").as_str() == Some("none")
        })
    });
    if !kept {
        return None;
    }
    let word = block.tokens.iter().find(|t| {
        t.kind == Kind::Word
            && t.address.as_deref().unwrap_or("").to_uppercase() == "R"
            && !lex::py_strip(t.value_text.as_deref().unwrap_or("")).is_empty()
    })?;
    let machine = data.machine_of(context);
    let number_input = dict(dict(machine.get("params")).get("numberInput"));
    let classes = dict(number_input.get("classes"));
    for choice in &data.feed_choices {
        let value = choice.get("value").as_str();
        if !value.is_some_and(|v| data.cycle_r_with.iter().any(|w| w == v)) {
            continue;
        }
        let steps = match dict(choice.get("classes")).as_obj() {
            Some(steps) if !steps.is_empty() => steps,
            _ => continue,
        };
        let all = steps.iter().all(|(cls, step)| {
            let class = dict(classes.get(cls));
            let mode = if class.get("mode").truthy() {
                class.get("mode")
            } else {
                number_input.get("mode")
            };
            mode.as_str() == Some("increment")
                && py_eq(class.get("increment"), dict(step).get("increment"))
        });
        if all {
            return Some(lex::py_strip(&word.text).to_string());
        }
    }
    None
}

// ---------------------------------------------------------------------------
// The arc check of AD-44
// ---------------------------------------------------------------------------

fn tolerance_of(units: &str) -> Decimal {
    arc_tolerance(units).unwrap_or_else(|| arc_tolerance("mm").unwrap_or_else(Decimal::zero))
}

/// The arc check of AD-44 on the arcs of the written program (`check_arcs`).
pub fn check_arcs(arcs: &[path::Arc], units: &str) -> Vec<Refusal> {
    let tolerance = tolerance_of(units);
    let mut out = Vec::new();
    for arc in arcs {
        let (start, end) = path::arc_radii(arc);
        if sub(&start, &end).abs() > tolerance {
            out.push(Refusal::new(
                arc.line,
                "arc-check",
                "",
                &format!("{} at the start, {} at the end", trim(&start), trim(&end)),
            ));
        }
    }
    out
}

/// The arc check of a radius arc after rounding (`check_chord`).
pub fn check_chord(
    line: i64,
    start: (&Decimal, &Decimal),
    end: (&Decimal, &Decimal),
    radius: &Decimal,
    units: &str,
) -> Option<Refusal> {
    let tolerance = tolerance_of(units);
    let chord = path::distance(&sub(end.0, start.0), &sub(end.1, start.1));
    let radius = radius.abs();
    if sub(&chord, &mul(&int(2), &radius)) > tolerance {
        return Some(Refusal::new(
            line,
            "arc-check",
            "",
            &format!("chord {}, radius {}", trim(&chord), trim(&radius)),
        ));
    }
    None
}

// ---------------------------------------------------------------------------
// Findings (contract item 8)
// ---------------------------------------------------------------------------

fn capitalised(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
        None => String::new(),
    }
}

fn finding_json(line: i64, severity: &str, message: String, reason: &str) -> Json {
    let mut out = crate::json::Obj::new();
    out.insert("line", Json::Int(line));
    out.insert("severity", Json::Str(severity.to_string()));
    out.insert("message", Json::Str(message));
    out.insert("reason", Json::Str(reason.to_string()));
    Json::Obj(out)
}

/// A refusal of [`REASONS`] (`error`) or a row of [`INFO`] (`info`) as a finding.
pub fn finding_of(item: &Refusal) -> Result<Json, String> {
    let (severity, text) = if let Some(text) = reason_text(&item.reason) {
        ("error", text)
    } else if let Some(text) = info_text(&item.reason) {
        ("info", text)
    } else {
        return Err(format!(
            "not a reason of _nc_geom: {}",
            crate::json::py_repr(&Json::Str(item.reason.clone()))
        ));
    };
    let own = detail_text(item);
    let text = own.as_deref().unwrap_or(text);
    let message = if item.written.is_empty() {
        format!("{}.", capitalised(text))
    } else {
        format!("{}: {}.", item.written, text)
    };
    Ok(finding_json(item.line, severity, message, &item.reason))
}

/// A warning of [`WARNINGS`] as a finding: the text with a capital and a full stop.
pub fn warning_of(reason: &str, line: i64) -> Result<Json, String> {
    let text = warning_text(reason).ok_or_else(|| format!("KeyError: '{}'", reason))?;
    Ok(finding_json(
        line,
        "warning",
        format!("{}.", capitalised(text)),
        reason,
    ))
}
