//! Slice for Laser / CNC: a body cut into flat parts for sheet stock and those parts packed onto
//! sheets, through the recipe ([`crate::ops::fab`]). Nothing here computes geometry; every call
//! runs under [`solidcraft_kernel::guard`].

pub use crate::ops::fab::Sheet;
pub use crate::ops::fab::{
    Axis, DEFAULT_KERF, DEFAULT_SETTINGS, DEFAULT_SHEETS, DEFAULT_TOOL_DIAMETER, FabResult, FabSettings, FlatError, Frame, Loose, MAX_DOWELS,
    MAX_SLICES, Machine, PartKind, Shape, SheetSettings, Style, Warning,
};

use crate::ops::fab as ops_fab;
use solidcraft_kernel::{Body, Result, guard};

/// `body` cut into flat parts as `settings` say: the outer error when the kernel fails, the inner
/// one when the slicing refuses (callers report the [`FlatError`] itself). A mesh body is
/// sectioned from its triangles directly, defects and all (`settings.mesh_gap` bridges open
/// gaps); a solid body through its B-rep. `body` is unchanged.
///
/// # Errors
/// [`solidcraft_kernel::KernelError::Failed`] for a body the kernel cannot take as it stands (its record converted
/// once, as every face query converts it) or a slicing it fails; [`solidcraft_kernel::KernelError::Internal`] for a
/// panic in the kernel.
pub fn slice_body(body: &Body, settings: &FabSettings) -> Result<std::result::Result<FabResult, FlatError>> {
    if let Some((points, triangles)) = body.packed_triangle_mesh() {
        return guard("slice for laser / CNC", || Ok(ops_fab::slice_mesh(&points, triangles, settings)));
    }
    body.require_brep("Slice for Laser / CNC")?;
    guard("slice for laser / CNC", || Ok(ops_fab::slice_body(body, settings)))
}

/// The parts of `result` finished for the machine of `sheets` and packed onto sheets: the outer
/// error when the kernel fails, the inner one when the packing refuses (a part that fits on no
/// sheet).
pub fn layout_sheets(result: &FabResult, sheets: &SheetSettings) -> Result<std::result::Result<Vec<Sheet>, FlatError>> {
    guard("packing parts onto sheets", || Ok(ops_fab::layout_sheets(result, sheets)))
}

/// The area of a part's material (mm²).
pub fn part_area(shape: &Shape) -> Result<f64> {
    guard("the area of a flat part", || Ok(ops_fab::part_area(shape)))
}

/// The width and height `[w, h]` of a part's outline in its own frame (mm), `None` without
/// points.
pub fn part_size(shape: &Shape) -> Result<Option<[f64; 2]>> {
    guard("the size of a flat part", || Ok(ops_fab::part_size(shape)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use cad_values::Vec3;

    /// A box as a mesh body is sliced through the kernel into the same parts as the box as a
    /// solid body (the B-rep path unchanged); other operations still refuse the mesh body.
    #[test]
    fn a_mesh_body_box_is_sliced_like_the_solid_box() {
        let [x1, y1, z1] = [200.0, 120.0, 80.0];
        let solid = solidcraft_kernel::box_solid(Vec3::new(0.0, 0.0, 0.0), Vec3::new(x1, y1, z1)).unwrap();
        let p = [[0.0, 0.0, 0.0], [x1, 0.0, 0.0], [x1, y1, 0.0], [0.0, y1, 0.0], [0.0, 0.0, z1], [x1, 0.0, z1], [x1, y1, z1], [0.0, y1, z1]];
        let t = [[0, 2, 1], [0, 3, 2], [4, 5, 6], [4, 6, 7], [0, 1, 5], [0, 5, 4], [1, 2, 6], [1, 6, 5], [2, 3, 7], [2, 7, 6], [3, 0, 4], [3, 4, 7]];
        let mesh = solidcraft_kernel::mesh_body(&p.map(Vec3::from), &t).unwrap();
        assert!(mesh.is_mesh() && mesh.is_closed_mesh());
        for s in [
            FabSettings { thickness: 6.0, dowels: 0, ..DEFAULT_SETTINGS },
            FabSettings { style: Style::Waffle, axis: Axis::X, thickness: 5.0, count: 4, ..DEFAULT_SETTINGS },
        ] {
            let b = slice_body(&solid, &s).unwrap().unwrap();
            let m = slice_body(&mesh, &s).unwrap().unwrap();
            assert_eq!(m.parts.len(), b.parts.len(), "{:?}", s.style);
            assert!(!b.parts.is_empty());
            for (mp, bp) in m.parts.iter().zip(&b.parts) {
                assert_eq!((&mp.name, mp.kind), (&bp.name, bp.kind));
                let (am, ab) = (part_area(&mp.shape).unwrap(), part_area(&bp.shape).unwrap());
                assert!((am - ab).abs() < 1e-6 * ab, "{}: {am} vs {ab}", mp.name);
            }
        }
        assert!(matches!(mesh.require_brep("fillet"), Err(solidcraft_kernel::KernelError::Invalid(_))));
        assert!(solid.require_brep("fillet").is_ok());
    }
}
