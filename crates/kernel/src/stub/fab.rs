//! The stub build's Slice for Laser / CNC meshes, under the names the solidcore build's adapter
//! gives them: the plain values are kernel-api's, and every plate and fill is empty, as the stub
//! triangulates nothing.

pub use solidcraft_kernel_api::{Mesh, Vec2, Vec3};

use super::unanswered;

/// Where a plate sits: its point `(x, y)` is at `origin + x u + y v`, and the slab reaches
/// `thickness / 2` to each side along `n`. The solidcore build's, field for field.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlateFrame {
    /// The plane's point for `(0, 0)`.
    pub origin: Vec3,
    /// The plane's x direction.
    pub u: Vec3,
    /// The plane's y direction.
    pub v: Vec3,
    /// The direction the slab is thick along.
    pub n: Vec3,
}

/// The mesh of a flat part: empty, in the stub build.
#[must_use]
pub fn plate(_rings: &[Vec<[f64; 2]>], _frame: &PlateFrame, _thickness: f64) -> Mesh {
    unanswered("fab::plate", Mesh::default())
}

/// The triangles that fill `rings`: none, in the stub build.
#[must_use]
pub fn fill(_rings: &[Vec<[f64; 2]>]) -> Vec<[Vec2; 3]> {
    unanswered("fab::fill", Vec::new())
}

/// The corners of a [`plate`]'s triangles, each with its normal: none, as the stub's plate is
/// empty.
#[must_use]
pub fn plate_corners(_mesh: &Mesh) -> Vec<(Vec3, Vec3)> {
    Vec::new()
}

/// How many triangles a [`plate`] has: none, as the stub's plate is empty.
#[must_use]
pub fn plate_triangles(_mesh: &Mesh) -> usize {
    0
}
