//! A cylinder wall as data: a whole-turn cylinder wall of a body as the kernel measured it, for
//! a cell grid on a wall (`solidcraft_feature_cell_grid`, #23010). Plain data: reading the wall
//! off a B-rep is the kernel's (`solidcore::query::cylinder_wall`).

/// A whole-turn cylinder wall of a body, outside or bore. Lengths along the axis are measured
/// from `axis_point`; the unrolled wall has x as arc length from `x_dir` along `tangent` and y
/// along `axis`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CylinderWall {
    /// A point on the axis.
    pub axis_point: [f64; 3],
    /// The axis, unit, with the sign of the record's frame.
    pub axis: [f64; 3],
    /// The record frame's x axis: angle 0, unrolled x = 0.
    pub x_dir: [f64; 3],
    /// The direction x grows in at `x_dir`: `axis × x_dir` on an outside wall, `x_dir × axis` in
    /// a bore.
    pub tangent: [f64; 3],
    /// The wall's radius.
    pub radius: f64,
    /// True for an outside wall, false for a bore.
    pub convex: bool,
    /// The wall's lower end along the axis.
    pub z_lo: f64,
    /// The wall's upper end along the axis.
    pub z_hi: f64,
    /// The radius of the other surface of the wall where one faces it over all of
    /// `[z_lo, z_hi]`.
    pub facing_radius: Option<f64>,
    /// The lower end is a planar cap square to the axis.
    pub open_lo: bool,
    /// The upper end is a planar cap square to the axis.
    pub open_hi: bool,
    /// The body's length tolerance.
    pub tol: f64,
}
