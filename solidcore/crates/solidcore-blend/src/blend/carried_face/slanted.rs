//! The openings of a carried face whose hole runs through it at an angle (tangency-labs/solidcraft#41303).
//! A blend carried on past the face is kept over it square to it, and left out square to it over each
//! opening. Where the hole runs another way that leaves the wrong part of the blend open: under a wall
//! that leans over a floor, a hole drilled up from the floor through the wall.

use super::{
    edge, face_get_boundary_loops, foot_outline, foot_rises, half_width, hole_axis,
    is_concave_edge, run_on_in_plane, wall_support, AnalyticSupport, CarriedFace, EdgeId,
    OrientType, BORE_ASIDE,
};
use crate::geom::vector2d::Point2;
use crate::prism::profile::{Loop2, Seg2};
use crate::{Brep, Kernel, Point3, Result, Vec3};

/// The least cosine between a hole's axis and the face's normal at which it opens on the face: the walls
/// of a groove or a round along the face run flatter.
const STEEP: f64 = 1e-3;

/// How far inside an opening its outline is read, as a share of its half width: a point over the outline
/// itself may lie on the side of what stands there, in no material and in no void.
const INSIDE: f64 = 1e-3;

/// Every how many points of an outline ([`super::FOOT_SAMPLES`] an edge) one is read.
const EVERY: usize = 2;

/// Points of the face of `c` over which, square to it, a blend kept over the face comes out wrong if it
/// covers any of them: just inside the rim of each hole that runs at an angle to the face
/// ([`BORE_ASIDE`]), also of one that breaks through the face's end. With `feet`, for a face whose feet
/// are left as they are ([`super::raised`] finds none beside a hole at an angle), those just inside the
/// feet too, over which it would be left out. None for what stands round `picked`, the edge the blend is
/// of, and none where the walls at a rim run no one way.
///
/// A blend that covers no rim is not in the hole's way at the face, wherever the hole's own line goes
/// (one in the floor that leans towards the wall): it is as right as with no hole there.
///
/// # Errors
/// Those of [`super::raised`].
pub fn slanted_openings(
    k: &Kernel,
    b: &mut Brep,
    c: &CarriedFace,
    picked: EdgeId,
    feet: bool,
) -> Result<Vec<Point3>> {
    let up = c.along.cross(c.across);
    let tol = b.tolerance();
    let slanted =
        |axis: Vec3| axis.dot(up).abs() > STEEP && axis.cross(up).length() > 2.0 * BORE_ASIDE;
    let faces = run_on_in_plane(k, b, c)?;
    let mut found: Vec<Point2> = Vec::new();
    for &face in &faces {
        let piece = CarriedFace { face, ..*c };
        let loops = face_get_boundary_loops(b, face)?;
        let mut uses = loops.edges.into_iter().zip(loops.orientations);
        // the first loop is the face's outer one
        for (i, &count) in loops.edge_counts.iter().enumerate() {
            let rim: Vec<(EdgeId, OrientType)> = uses.by_ref().take(count).collect();
            if rim.is_empty() {
                continue;
            }
            let outline = foot_outline(k, b, c, &rim)?;
            let off = (INSIDE * half_width(&outline)).max(10.0 * tol);
            if i == 0 {
                for &(e, way) in &rim {
                    if let Some((axis, at)) = bore_beside(k, b, &piece, e)? {
                        if e != picked && slanted(axis) {
                            let bite = foot_outline(k, b, c, &[(e, way)])?;
                            found.extend(in_a_bite(&outline, &bite, at, off));
                        }
                    }
                }
                continue;
            }
            if rim.iter().any(|&(e, _)| e == picked) {
                continue;
            }
            let mut falls = Vec::new();
            let mut inner = true;
            for &(e, way) in &rim {
                let beyond = edge::faces(b, e, None)?;
                inner = inner && beyond.iter().all(|f| faces.contains(f));
                if !(is_concave_edge(k, b, e)? || foot_rises(k, b, face, c, e, up)?) {
                    falls.push((e, way));
                }
            }
            // (round another piece of the face)
            if inner {
                continue;
            }
            if falls.is_empty() {
                if feet {
                    found.extend(just_inside(&outline, &outline, off));
                }
                continue;
            }
            // the hole's own walls: what stands beside it in the same loop may end level with the face
            if hole_axis(k, b, &piece, &falls)?.is_some_and(slanted) {
                let mouth = foot_outline(k, b, c, &falls)?;
                found.extend(just_inside(&outline, &mouth, off));
            }
        }
    }
    Ok(found
        .into_iter()
        .map(|p| c.origin + c.along * p.x + c.across * p.y)
        .collect())
}

/// The axis of the cylinder or cone beside the edge `e` of the face of `c`, and where it crosses that
/// face, in the frame of the slab: `None` for any other wall, and for an axis along the face.
fn bore_beside(k: &Kernel, b: &Brep, c: &CarriedFace, e: EdgeId) -> Result<Option<(Vec3, Point2)>> {
    let up = c.along.cross(c.across);
    for wall in edge::faces(b, e, None)? {
        if wall == c.face {
            continue;
        }
        if let Some(
            AnalyticSupport::Cylinder { placement, .. } | AnalyticSupport::Cone { placement, .. },
        ) = wall_support(k, b, wall)?
        {
            let axis = placement.z_axis();
            let rise = axis.dot(up);
            if rise.abs() <= STEEP {
                continue;
            }
            let from = placement.origin() - c.origin;
            let at = from - axis * (from.dot(up) / rise);
            return Ok(Some((axis, Point2::new(at.dot(c.along), at.dot(c.across)))));
        }
    }
    Ok(None)
}

/// The points of `bite`, a part of the face's outer outline `outline`, moved `off` towards `at`, where the
/// axis of the wall there crosses the face: those that leave the face so, as a hole that breaks through its
/// end does. A wall the face lies inside of (a rounded end) gives none.
fn in_a_bite(outline: &Loop2, bite: &Loop2, at: Point2, off: f64) -> Vec<Point2> {
    // (the first point of an edge is a corner)
    points(bite)
        .skip(1)
        .filter_map(|p| {
            let (x, y) = (at.x - p.x, at.y - p.y);
            let len = crate::math::det::hypot(x, y);
            if len <= off {
                return None;
            }
            let (x, y) = (x / len * off, y / len * off);
            let (void, solid) = (Point2::new(p.x + x, p.y + y), Point2::new(p.x - x, p.y - y));
            let sides = (outline.holds(void), outline.holds(solid));
            (sides == (Some(false), Some(true))).then_some(void)
        })
        .collect()
}

/// The points of `part`, a part of the closed `outline`, moved `off` into it, square to the outline there.
/// A corner, from which neither way or both lead into it, is left out.
fn just_inside(outline: &Loop2, part: &Loop2, off: f64) -> Vec<Point2> {
    let mut found = Vec::new();
    for s in segments_read(part) {
        // the middle of a side of the polygon: `part` may close with one that is none of the outline's
        let (a, b, p) = (s.point_at(0.0), s.point_at(1.0), s.point_at(0.5));
        let (x, y) = (b.x - a.x, b.y - a.y);
        let len = crate::math::det::hypot(x, y);
        if len <= 0.0 {
            continue;
        }
        let (x, y) = (x / len * off, y / len * off);
        let sides = [Point2::new(p.x - y, p.y + x), Point2::new(p.x + y, p.y - x)];
        match sides.map(|q| outline.holds(q) == Some(true)) {
            [true, false] => found.push(sides[0]),
            [false, true] => found.push(sides[1]),
            _ => {}
        }
    }
    found
}

/// The segments of an outline that are read: the first of every [`EVERY`].
fn segments_read(outline: &Loop2) -> impl Iterator<Item = &Seg2> + '_ {
    outline
        .segs
        .iter()
        .zip((0..EVERY).cycle())
        .filter_map(|(s, nth)| (nth == 0).then_some(s))
}

/// The points an outline is read at.
fn points(outline: &Loop2) -> impl Iterator<Item = Point2> + '_ {
    segments_read(outline).map(|s| s.point_at(0.0))
}
