//! A body's whole-turn cylinder wall as the record's data (a cell grid on a wall, #23010): the
//! record made a kernel body, the face read by `solidcore::query::cylinder_wall`, the answer
//! copied field for field into [`CylinderWall`].

use solidcore::query::cylinder_wall::cylinder_wall as kernel_cylinder_wall;
use solidcore_record::brep::Brep;
use solidcore_record::cell_grid_wall::CylinderWall;

use crate::body::Body;
use crate::session::read_body;

/// The whole-turn cylinder wall, outside or bore, that is face `face` (record order) of `record`,
/// measured to the record's tolerance.
///
/// # Errors
///
/// The refusal's words: the record is refused, the face index is past the faces, or the face is
/// not a whole-turn cylinder wall without openings (the words say what it is and what to pick).
pub fn cylinder_wall(record: &Brep, face: usize) -> Result<CylinderWall, String> {
    let ops = |e: crate::Error| e.to_string();
    let (body, order) = Body::from_record(record, true).map_err(ops)?;
    let id = crate::order::face(&order, face).map_err(ops)?;
    let tol = record.tolerance;
    let wall = read_body("cylinder_wall", &body, |k, b| {
        Ok(Some(kernel_cylinder_wall(k, b, id, tol)))
    })
    .map_err(ops)?;
    match wall {
        Some(Ok(w)) => Ok(CylinderWall {
            axis_point: w.axis_point,
            axis: w.axis,
            x_dir: w.x_dir,
            tangent: w.tangent,
            radius: w.radius,
            convex: w.convex,
            z_lo: w.z_lo,
            z_hi: w.z_hi,
            facing_radius: w.facing_radius,
            open_lo: w.open_lo,
            open_hi: w.open_hi,
            tol: w.tol,
        }),
        Some(Err(e)) => Err(e.0),
        None => Err(crate::Error::Exception.to_string()),
    }
}
