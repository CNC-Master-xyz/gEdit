//! Mirror: reflects the path about a line in the XY plane, or in Z for the counter spindle on
//! a lathe (`mirror.py`). The run is [`run::plane_main`], the same for rotate and mirror.

use crate::decimal::Decimal;
use crate::geom::{self, Op};
use crate::json::{py_repr, Json};
use crate::modal;
use crate::run::{self, number_param, plane_decimals_param, trim, PlaneParams};
use crate::script::Outcome;

/// The command's name in an error on stderr.
pub const SCRIPT: &str = "Mirror";

/// The mirror lines of the form.
pub const ABOUT: [&str; 5] = ["auto", "y-axis", "x-axis", "line", "z"];

/// The form, checked. A value that cannot be used is an error, not a guess.
pub struct Params {
    pub lathe: bool,
    pub about: String,
    pub px: Decimal,
    pub py: Decimal,
    pub angle: Decimal,
    pub z0: Decimal,
    pub decimals: Option<i64>,
    pub y_turns: bool,
}

impl Params {
    pub fn new(values: &Json, profile: &Json, context: &Json) -> Result<Params, String> {
        let lathe = modal::machine_type_of(profile) == "lathe";
        let raw = values.get("about");
        let empty = raw.is_null() || raw.as_str() == Some("");
        let known = raw.as_str().is_some_and(|about| ABOUT.contains(&about));
        if !empty && !known {
            return Err(format!(
                "Mirror: {} is not auto, y-axis, x-axis, line or z.",
                py_repr(raw)
            ));
        }
        let about = match raw.as_str() {
            Some(about) if !about.is_empty() && about != "auto" => about.to_string(),
            _ => if lathe { "z" } else { "y-axis" }.to_string(),
        };
        let px = number_param(values, "px", "Point X")?;
        let py = number_param(values, "py", "Point Y")?;
        let angle = number_param(values, "angle", "Line angle")?;
        let z0 = number_param(values, "z0", "Mirror Z")?;
        let decimals = plane_decimals_param(values)?;
        let y_turns = if about == "z" {
            geom::counter_spindle_y_turns(context)
        } else {
            true
        };
        Ok(Params {
            lathe,
            about,
            px,
            py,
            angle,
            z0,
            decimals,
            y_turns,
        })
    }
}

impl PlaneParams for Params {
    fn op(&self) -> Op {
        if self.about == "z" {
            return Op::LatheZMirror(geom::LatheZMirror {
                z0: self.z0.clone(),
                y_turns: self.y_turns,
            });
        }
        let degrees = match self.about.as_str() {
            "x-axis" => Decimal::zero(),
            "y-axis" => Decimal::from_int(90),
            _ => self.angle.clone(),
        };
        Op::Mirror(geom::Mirror {
            point: (self.px.clone(), self.py.clone()),
            degrees,
        })
    }

    fn headline(&self) -> String {
        match self.about.as_str() {
            "z" => format!(
                "Mirrored in Z about Z{} for the counter spindle",
                trim(&self.z0)
            ),
            "y-axis" => format!("Mirrored in X about X{}", trim(&self.px)),
            "x-axis" => format!("Mirrored in Y about Y{}", trim(&self.py)),
            _ => format!(
                "Mirrored about the line through X{} Y{} at {}°",
                trim(&self.px),
                trim(&self.py),
                trim(&self.angle)
            ),
        }
    }

    fn verb(&self) -> String {
        if self.about == "z" {
            "mirrored for the counter spindle".to_string()
        } else {
            "mirrored".to_string()
        }
    }

    fn decimals(&self) -> Option<i64> {
        self.decimals
    }
}

/// The text of the run's own refusal `selection-start`.
pub const SELECTION_START: &str = "this first move of the selection starts where the lines above the selection leave the tool, and that point is not moved with the selection, so an arc, a move that continues the direction of the block before it (CT, DEP), an incremental move or (on a lathe) a move without Z, or without Y away from the turning axis, or a turning or facing pass (which goes back to that point) from there would miss the moved path, and so would a pass that takes its Z from a block above the selection. Start the selection at a block that moves to an absolute position, with Z on a lathe (and Y where Y is not 0), and give its first pass every value";

/// The refusals of the run itself, beside [`geom::REASONS`].
pub const RUN_REASONS: [(&str, &str); 1] = [("selection-start", SELECTION_START)];

/// Runs the command over `lines` with the script context `context`.
pub fn run(context: &Json, lines: &[String]) -> Outcome {
    run::plane_main(SCRIPT, context, lines, Params::new, &RUN_REASONS)
}
