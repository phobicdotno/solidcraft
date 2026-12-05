//! The cell grid as the rest of SolidCraft calls it: the crate's planner, a refusal as
//! [`solidcraft_kernel::KernelError::Invalid`] with the planner's words.

use crate::api::CellGridLimits;
use crate::data::{CellGridPlan, CellGridSpec, GridCell, SketchCell};
use crate::wall::{WallCellPlan, WallDepth};
use crate::{CellGridError, MAX_SIDES, MAX_SNAP_INSET, MIN_SIZE};
use cad_values::{Loop2, Region2, Vec2, Vec3};

use solidcraft_kernel::cell_grid_wall::CylinderWall;
use solidcraft_kernel::{Body, KernelError, Result};

/// The ranges a cell grid's spec is taken in.
pub const CELL_GRID_LIMITS: CellGridLimits = CellGridLimits { min_size: MIN_SIZE, max_sides: MAX_SIDES, max_snap_inset: MAX_SNAP_INSET };

/// The planner's refusal, its words whole.
fn refused(e: CellGridError) -> KernelError {
    KernelError::Invalid(e.to_string())
}

/// The grid a new cell grid starts from.
pub fn default_cell_grid() -> CellGridSpec {
    CellGridSpec::default()
}

/// The cells of the grid `spec` over `field` (nested closed loops: a field, a keep-out inside it,
/// and so on). A refusal is [`solidcraft_kernel::KernelError::Invalid`] with the planner's words.
pub fn plan_cell_grid(field: &[Loop2], spec: &CellGridSpec) -> Result<CellGridPlan> {
    crate::plan(field, spec).map_err(refused)
}

/// The cells of a grid of the sketched cell `cell` over `field`, nested as for [`plan_cell_grid`].
/// A refusal is [`solidcraft_kernel::KernelError::Invalid`] with the planner's words.
pub fn plan_sketch_cell_grid(field: &[Loop2], cell: &SketchCell, spec: &CellGridSpec) -> Result<CellGridPlan> {
    crate::plan_sketch(field, cell, spec).map_err(refused)
}

/// The opening of `cell` as regions. A refusal is [`solidcraft_kernel::KernelError::Invalid`] with the
/// planner's words.
pub fn cell_regions(cell: &GridCell) -> Result<Vec<Region2>> {
    cell.regions().map_err(refused)
}

/// The whole-turn cylinder wall of face `face` of `body`, outside or bore, as the kernel measures
/// it ([`solidcraft_kernel::cylinder_wall`]). A mesh body, a face that is not such a wall and a
/// face index out of range are [`solidcraft_kernel::KernelError::Invalid`] with the kernel's words.
pub fn cylinder_wall(body: &Body, face: usize) -> Result<CylinderWall> {
    solidcraft_kernel::cylinder_wall(body, face)
}

/// The cells of the grid `spec` round `wall`, cut `depth` into it ([`crate::wall::plan_wall`]). A
/// refusal is [`solidcraft_kernel::KernelError::Invalid`] with the planner's words.
pub fn plan_wall_cell_grid(wall: &CylinderWall, spec: &CellGridSpec, depth: WallDepth) -> Result<WallCellPlan> {
    crate::wall::plan_wall(wall, spec, depth).map_err(refused)
}

/// The point `p` as unrolled coordinates of `wall`: x the arc length from the wall's angle zero,
/// y along the axis. A refusal is [`solidcraft_kernel::KernelError::Invalid`].
pub fn unroll_wall_point(wall: &CylinderWall, p: Vec3) -> Result<Vec2> {
    let [x, y] = crate::wall::unroll_point(wall, [p.x, p.y, p.z]).map_err(refused)?;
    Ok(Vec2::new(x, y))
}

/// The anchor a cell grid on `wall` gets when none is given: half a pitch from the wall's angle
/// zero, at mid height. A refusal is [`solidcraft_kernel::KernelError::Invalid`].
pub fn default_wall_anchor(wall: &CylinderWall, spec: &CellGridSpec) -> Result<Vec2> {
    let [x, y] = crate::wall::default_anchor(wall, spec).map_err(refused)?;
    Ok(Vec2::new(x, y))
}

#[cfg(test)]
mod tests {
    use super::*;
    use cad_values::Vec2;

    fn square(side: f64) -> Loop2 {
        let p = |x, y| Vec2::new(x, y);
        Loop2::polygon(&[p(0.0, 0.0), p(side, 0.0), p(side, side), p(0.0, side)])
    }

    #[test]
    fn the_routed_grid_is_solidcores() {
        use crate::ops::cell_grid as ops;
        assert_eq!(CELL_GRID_LIMITS, CellGridLimits { min_size: ops::MIN_SIZE, max_sides: ops::MAX_SIDES, max_snap_inset: ops::MAX_SNAP_INSET });
        let spec = default_cell_grid();
        assert_eq!(spec, ops::default_spec());
        let field = [square(40.0)];
        let plan = plan_cell_grid(&field, &spec).unwrap();
        assert_eq!(plan, ops::plan_cell_grid(&field, &spec).unwrap());
        let cell = plan.cells.first().unwrap();
        assert_eq!(cell_regions(cell).unwrap(), ops::cell_regions(cell).unwrap());
        // a refusal carries solidcore's words whole
        let bad = CellGridSpec { size: f64::NAN, ..spec };
        let words = ops::plan_cell_grid(&field, &bad).unwrap_err().to_string();
        assert_eq!(plan_cell_grid(&field, &bad).unwrap_err(), solidcraft_kernel::KernelError::Invalid(words));
    }

    #[test]
    fn the_routed_sketched_grid_is_solidcores() {
        use crate::data::{Clip, SketchCell};
        use crate::ops::cell_grid as ops;
        // a sketched cell has no chords of its own to snap along, so it takes whole cells
        let spec = CellGridSpec { clip: Clip::Whole, ..default_cell_grid() };
        let field = [square(60.0)];
        let cell = SketchCell { profile: square(8.0), origin: None, pitch_x: 12.0, pitch_y: 12.0, stagger: 0.5, cell_angle: 0.0, flip: false };
        let plan = plan_sketch_cell_grid(&field, &cell, &spec).unwrap();
        assert!(!plan.cells.is_empty());
        assert_eq!(plan, ops::plan_sketch_cell_grid(&field, &cell, &spec).unwrap());
        // a refusal carries solidcore's words whole
        let bad = SketchCell { pitch_x: f64::NAN, ..cell };
        let words = ops::plan_sketch_cell_grid(&field, &bad, &spec).unwrap_err().to_string();
        assert_eq!(plan_sketch_cell_grid(&field, &bad, &spec).unwrap_err(), solidcraft_kernel::KernelError::Invalid(words));
    }
}
