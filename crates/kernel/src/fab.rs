//! Slice for Laser / CNC's meshes: a flat part as a plate, a sheet's fill and their shaded
//! corners. The slicing itself is the fabrication crate's
//! ([`solidcraft_feature_fabrication::slice_body`]), which reaches the kernel through this crate.

pub use solidcore_record::{Vec2, Vec3};
pub use solidcore_tess::PlateFrame;

/// The mesh of a flat part `thickness` thick, its `rings` (outer first, then holes, in the part's
/// own 2D coordinates) placed by `frame`: what the Slice preview draws for each part.
#[must_use]
pub fn plate(rings: &[Vec<[f64; 2]>], frame: &PlateFrame, thickness: f64) -> solidcore_tess::Mesh {
    solidcore_tess::plate(rings, frame, thickness)
}

/// The triangles that fill `rings` (outer first, then holes): what the Sheets view shades.
#[must_use]
pub fn fill(rings: &[Vec<[f64; 2]>]) -> Vec<[solidcore_record::Vec2; 3]> {
    solidcore_tess::fill(rings)
}

/// The corners of a [`plate`]'s triangles in drawing order, three a triangle, each with its
/// normal: what the Slice preview shades.
#[must_use]
pub fn plate_corners(mesh: &solidcore_tess::Mesh) -> Vec<(solidcore_record::Vec3, solidcore_record::Vec3)> {
    solidcore_tess::shaded_corners(mesh)
}

/// How many triangles a [`plate`] has: what the Slice preview counts against its budget.
#[must_use]
pub fn plate_triangles(mesh: &solidcore_tess::Mesh) -> usize {
    mesh.triangle_count()
}
