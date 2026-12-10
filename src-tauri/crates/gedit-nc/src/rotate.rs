//! Rotate: turns the path in the XY plane about a centre (`rotate.py`). The run is
//! [`run::plane_main`], the same for rotate and mirror.

use crate::decimal::Decimal;
use crate::geom::{self, Op};
use crate::json::Json;
use crate::modal;
use crate::run::{self, number_param, plane_decimals_param, trim, PlaneParams};
use crate::script::Outcome;

/// The command's name in an error on stderr.
pub const SCRIPT: &str = "Rotate";

/// The form, checked. A value that cannot be used is an error, not a guess.
pub struct Params {
    pub cx: Decimal,
    pub cy: Decimal,
    pub angle: Decimal,
    pub decimals: Option<i64>,
    pub lathe: bool,
}

impl Params {
    pub fn new(values: &Json, profile: &Json) -> Result<Params, String> {
        let cx = number_param(values, "cx", "Centre X")?;
        let cy = number_param(values, "cy", "Centre Y")?;
        let angle = values.get("angle");
        if angle.is_null() || angle.as_str() == Some("") {
            return Err("Angle: enter the angle to rotate by, in degrees.".to_string());
        }
        let angle = number_param(values, "angle", "Angle")?;
        let decimals = plane_decimals_param(values)?;
        Ok(Params {
            cx,
            cy,
            angle,
            decimals,
            lathe: modal::machine_type_of(profile) == "lathe",
        })
    }
}

impl PlaneParams for Params {
    fn op(&self) -> Op {
        Op::Rotate(geom::Rotate {
            centre: (self.cx.clone(), self.cy.clone()),
            degrees: self.angle.clone(),
        })
    }

    fn headline(&self) -> String {
        format!(
            "Rotated by {}° about X{} Y{}",
            trim(&self.angle),
            trim(&self.cx),
            trim(&self.cy)
        )
    }

    fn verb(&self) -> String {
        "rotated".to_string()
    }

    fn decimals(&self) -> Option<i64> {
        self.decimals
    }
}

/// The text of the run's own refusal `selection-start`.
pub const SELECTION_START: &str = "this first move of the selection starts where the lines above the selection leave the tool, and that point is not moved with the selection, so an arc, a move that continues the direction of the block before it (CT, DEP), an incremental move or (on a lathe) a move without Z, or without Y away from the turning axis, from there would miss the moved path. Start the selection at a block that moves to an absolute position, with Z on a lathe (and Y where Y is not 0)";

/// The refusals of the run itself, beside [`geom::REASONS`].
pub const RUN_REASONS: [(&str, &str); 1] = [("selection-start", SELECTION_START)];

/// Runs the command over `lines` with the script context `context`.
pub fn run(context: &Json, lines: &[String]) -> Outcome {
    run::plane_main(
        SCRIPT,
        context,
        lines,
        |values, profile, _| Params::new(values, profile),
        &RUN_REASONS,
    )
}
