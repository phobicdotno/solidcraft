//! Flat parts for sheet fabrication: a solid cut into parts to laser or CNC from sheet stock
//! (wood, acrylic), finished for the machine and packed onto sheets.
//!
//! Not upstream. The geometry of SolidCraft's "Slice for Laser / CNC":
//! - [`region`]: polygonal regions (outlines with holes, flattened to a chord tolerance) and the
//!   polygon booleans, offsets and clipping done on them;
//! - [`section`]: the section of a B-rep by a plane as a region, from the kernel's exact planar
//!   section curves;
//! - [`slice`]: the five ways of building a solid back up from flat parts (stacked layers,
//!   slices on a rod, on a base plate or a back plate, a waffle grid);
//! - [`finish`]: a part as a machine cuts it (laser kerf, router corner reliefs cut out of its
//!   material) and its engraved labels;
//! - `relief`: the circles of the router's corner reliefs in a part's rings, placed by the wedge
//!   computation of [`crate::dogbone`];
//! - [`font`]: single-stroke lettering for those labels;
//! - [`nest`]: parts packed onto sheets.
//!
//! Regions here are polygons, not the exact lines-arcs-Béziers regions of [`solidcore::prism`]: each
//! part of a sliced model takes many booleans and offsets (slots, tabs, dowel holes, kerf, label
//! room), some of them offsets that overlap themselves and need non-zero winding, and a polygon
//! engine (iOverlay, MIT OR Apache-2.0) does that work far more cheaply than the kernel's exact
//! profile offset
//! ([`create_offset_profile`](solidcore::primitive::api_primitives::create_offset_profile)) and exact
//! 2D boolean ([`boolean_2d`](solidcore::boolean::api_brep::boolean_2d)). Section outlines are made
//! from the exact section curves and stay within the caller's chord tolerance of the exact
//! section.
//!
//! Deviations: none (no upstream counterpart). No recursion.

pub mod finish;
pub mod font;
pub mod mesh_section;
pub mod nest;
pub mod region;
mod relief;
pub mod section;
pub mod slice;

use serde::{Deserialize, Serialize};
// A feature crate reaches the kernel only through solidcraft-kernel; its plain values are
// solidcraft-math's (docs/design/kernel-layer.md).
use solidcraft_kernel::KernelError;
use solidcraft_math::Vec3;

/// The transcendental functions the flat module calls, through one module (as the kernel's own
/// `det`): each calls the `std` method of the same name, so pinning one libm later is one place.
pub(crate) mod det {
    pub(crate) fn sin(x: f64) -> f64 {
        x.sin()
    }
    pub(crate) fn cos(x: f64) -> f64 {
        x.cos()
    }
    pub(crate) fn sin_cos(x: f64) -> (f64, f64) {
        x.sin_cos()
    }
    pub(crate) fn acos(x: f64) -> f64 {
        x.acos()
    }
    pub(crate) fn hypot(x: f64, y: f64) -> f64 {
        x.hypot(y)
    }
    pub(crate) fn powi(x: f64, n: i32) -> f64 {
        x.powi(n)
    }
    pub(crate) fn log2(x: f64) -> f64 {
        x.log2()
    }
}

/// A point in a flat part's own 2D frame (mm).
pub type P2 = [f64; 2];

/// A closed ring of points (the closing point not repeated) or an open polyline.
pub type Ring = Vec<P2>;

/// One connected piece of material: its outline (counter-clockwise) and its holes (clockwise).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Shape {
    /// The outline, counter-clockwise.
    pub outer: Ring,
    /// The holes, clockwise.
    pub holes: Vec<Ring>,
}

impl Shape {
    /// The outline, then the holes.
    pub fn rings(&self) -> impl Iterator<Item = &Ring> {
        std::iter::once(&self.outer).chain(&self.holes)
    }
}

/// Material in a plane: disjoint shapes.
pub type Region = Vec<Shape>;

/// Why a flat-part computation gave no result.
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum FlatError {
    /// A setting out of range or not finite: the setting's name and the range it must be in.
    #[error("`{name}` must be {limit}")]
    Setting {
        /// The setting's name.
        name: &'static str,
        /// The range the setting must be in, as words ("more than 0 and at most 1000 mm").
        limit: &'static str,
    },
    /// The slices miss the model: nothing to cut.
    #[error("nothing to cut: the slices miss the model")]
    Nothing,
    /// Part `part` (`width` x `height` mm, its index in the list given) fits on no sheet.
    #[error("part {part} ({width:.1} x {height:.1} mm) does not fit on the sheet")]
    DoesNotFit {
        /// Index of the part in the list given to the packer.
        part: usize,
        /// Its width (mm).
        width: f64,
        /// Its height (mm).
        height: f64,
    },
    /// More geometry than the budget allows (points, parts, slices).
    #[error("too much geometry: {0}")]
    TooBig(&'static str),
    /// The kernel failed to section the body by the plane `axis = at` (the position asked for,
    /// before any nudge off a vertex).
    #[error("the kernel cannot section the body at {axis} = {at:.3} mm: {error}")]
    Section {
        /// The axis the plane is square to.
        axis: slice::Axis,
        /// Where the plane crosses that axis (mm).
        at: f64,
        /// The kernel's error.
        error: KernelError,
    },
    /// The section of the body by the plane `axis = at` does not close: an outline's ends stay
    /// `gap` mm apart, more than the section curves' ends may be and still join.
    #[error("the section of the body at {axis} = {at:.3} mm does not close: a {gap:.3} mm gap")]
    OpenSection {
        /// The axis the plane is square to.
        axis: slice::Axis,
        /// Where the plane crosses that axis (mm).
        at: f64,
        /// How far apart the open outline's ends are (mm).
        gap: f64,
    },
    /// The mesh is open where the plane `axis = at` (the position asked for) crosses it: closing
    /// its section's open ends takes a `gap` mm line, more than the `limit` mm the `mesh_gap`
    /// setting bridges. The text rounds `gap` up, so the `mesh_gap` it names closes the layer.
    #[error(
        "the mesh is open where the slice at {axis} = {at:.3} mm crosses it: a {up:.3} mm gap, \
         wider than the {limit:.3} mm the mesh_gap setting closes; set mesh_gap to at least \
         {up:.3} mm or repair the mesh",
        up = round_up_mm(*.gap)
    )]
    MeshOpen {
        /// The axis the plane is square to.
        axis: slice::Axis,
        /// Where the plane crosses that axis (mm).
        at: f64,
        /// The smallest `mesh_gap` (mm) that closes this section's open ends: the widest pair
        /// the closest-first pairing uses when it may pair any two ends.
        gap: f64,
        /// The widest gap the `mesh_gap` setting bridges (mm).
        limit: f64,
    },
    /// The kernel failed reading the body (its vertices or its bounding box).
    #[error(transparent)]
    Kernel(#[from] KernelError),
    /// A part's corner reliefs refused ([`finish::relieve_corners`]).
    #[error(transparent)]
    Relief(#[from] crate::Refused),
}

/// `mm` rounded up to the next thousandth, the precision [`FlatError::MeshOpen`] prints, so a
/// `mesh_gap` set to the printed figure is never below the gap (infinity and NaN pass through).
fn round_up_mm(mm: f64) -> f64 {
    let up = (mm * 1000.0).ceil() / 1000.0;
    if up < mm { up + 0.001 } else { up }
}

/// The result type of this module.
pub type FlatResult<T> = Result<T, FlatError>;
