//! The openings of a carried face whose hole runs through it at an angle (tangency-labs/solidcraft#41303).
//! A blend carried on past the face is kept over it square to it, and left out square to it over each
//! opening. Where the hole runs another way that leaves the wrong part of the blend open: under a wall
//! that leans over a floor, a hole drilled up from the floor through the wall.

use super::{
    edge, face_get_boundary_loops, foot_outline, foot_rises, hole_axis, is_concave_edge, middle,
    run_on_in_plane, CarriedFace, EdgeId, OrientType, BORE_ASIDE,
};
use crate::geom::vector2d::Point2;
use crate::prism::profile::Loop2;
use crate::{Brep, Kernel, Point3, Result, Vec3};

/// The least cosine between a hole's axis and the face's normal at which the hole is followed out of the
/// face: a flatter one is gone from over its mouth before it is clear of the face.
const STEEP: f64 = 1e-3;

/// How far in from a hole's wall it is followed, as a share of the way to its middle: a point on the
/// wall itself is in no material and in no void.
const INSIDE: f64 = 0.02;

/// Every how many points of an outline ([`super::FOOT_SAMPLES`] an edge) one is read.
const EVERY: usize = 2;

/// Lines out of a carried face, each from a point of it, one length of its direction per unit of height
/// over the face.
pub type Lines = Vec<(Point3, Vec3)>;

/// The lines out of the face of `c` along which a blend kept over it square to it comes out wrong, if it
/// covers any of them: from the rim of each hole that runs at an angle to the face ([`BORE_ASIDE`]),
/// square to the face, where the blend would be left out beside the hole, and along the hole, where it
/// would fill it. With `feet`, for a face whose feet are left as they are ([`super::raised`] finds none
/// beside a hole at an angle), those from the feet's rims too, over which it would be left out. None for
/// what stands round `picked`, the edge the blend is of, and none where the walls at a rim run no one way.
///
/// # Errors
/// Those of [`super::raised`].
pub fn slanted_openings(
    k: &Kernel,
    b: &mut Brep,
    c: &CarriedFace,
    picked: EdgeId,
    feet: bool,
) -> Result<Lines> {
    let up = c.along.cross(c.across);
    let faces = run_on_in_plane(k, b, c)?;
    let mut lines = Lines::new();
    for &face in &faces {
        let loops = face_get_boundary_loops(b, face)?;
        let mut uses = loops.edges.into_iter().zip(loops.orientations);
        // the first loop is the face's outer one
        for (i, &count) in loops.edge_counts.iter().enumerate() {
            let rim: Vec<(EdgeId, OrientType)> = uses.by_ref().take(count).collect();
            if i == 0 || rim.is_empty() || rim.iter().any(|&(e, _)| e == picked) {
                continue;
            }
            let mut falls = Vec::new();
            let mut piece = true;
            for &(e, way) in &rim {
                let beyond = edge::faces(b, e, None)?;
                piece = piece && beyond.iter().all(|f| faces.contains(f));
                if !(is_concave_edge(k, b, e)? || foot_rises(k, b, face, c, e, up)?) {
                    falls.push((e, way));
                }
            }
            // (round another piece of the face)
            if piece {
                continue;
            }
            if falls.is_empty() {
                if feet {
                    square_lines(c, up, &foot_outline(k, b, c, &rim)?, &mut lines);
                }
                continue;
            }
            // the hole's own walls: what stands beside it in the same loop may end level with the face
            let piece = CarriedFace { face, ..*c };
            let Some(axis) = hole_axis(k, b, &piece, &falls)? else {
                continue;
            };
            let rise = axis.dot(up);
            if axis.cross(up).length() <= 2.0 * BORE_ASIDE || rise <= STEEP {
                continue;
            }
            square_lines(c, up, &foot_outline(k, b, c, &rim)?, &mut lines);
            let mouth = foot_outline(k, b, c, &falls)?;
            let at = middle(&mouth);
            let along = axis * (1.0 / rise);
            for p in points(&mouth) {
                let inside = Point2::new(p.x + (at.x - p.x) * INSIDE, p.y + (at.y - p.y) * INSIDE);
                lines.push((on_face(c, inside), along));
            }
            lines.push((on_face(c, at), along));
        }
    }
    Ok(lines)
}

/// The points an outline is read at.
fn points(outline: &Loop2) -> impl Iterator<Item = Point2> + '_ {
    outline.segs.iter().step_by(EVERY).map(|s| s.point_at(0.0))
}

/// The point `p` of the frame of `c`'s slab.
fn on_face(c: &CarriedFace, p: Point2) -> Point3 {
    c.origin + c.along * p.x + c.across * p.y
}

/// The lines square to the face from the points of `outline`.
fn square_lines(c: &CarriedFace, up: Vec3, outline: &Loop2, lines: &mut Lines) {
    lines.extend(points(outline).map(|p| (on_face(c, p), up)));
}
