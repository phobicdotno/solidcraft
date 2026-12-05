//! A body's section by a plane as closed regions of the plane's frame.
//!
//! Not upstream: SolidCraft's planar sections, the geometric steps moved into the kernel
//! (docs/layers.md §1).
//!
//! Deviations: none (no upstream counterpart). No recursion.

use super::profile::{axes, Loop2, Region2, Seg2};
use super::read::{planar_pieces, Run};
use super::sheet::{canonical, READ_WORK};
use crate::error::{Failure, Reason, Result, Site, SolidError, OPEN_SECTION};
use crate::eval::Frame;
use crate::intersect::api_intersectors::intersect_brep_with_plane;
use crate::kernel::Kernel;
use crate::math::{det, Point2};
use crate::topology::Brep;

const OP: &str = "prism::section::plane_section_regions";

fn refused(reason: &'static str) -> SolidError {
    SolidError::Unsupported {
        operation: OP,
        reason,
    }
}

/// `b`'s section by the plane of `frame`, as regions of the frame. The section is the kernel's
/// own ([`intersect_brep_with_plane`], each face's section trimmed to the face) on a scratch copy
/// of `b` (the section takes the B-rep mutably; `b` is not changed and no boolean runs). Each
/// section curve is read exactly ([`planar_pieces`]), the curves are joined end to end (within
/// `tol`) into closed loops, and a loop inside an odd number of others is a hole of the smallest
/// loop holding it.
///
/// # Errors
///
/// [`SolidError::InvalidInput`] for `tol` not positive and finite; `Unsupported` for a section
/// curve not read exactly in the frame, or a loop whose turning or place is not decided;
/// [`SolidError::Failed`] for a section that does not close ([`OPEN_SECTION`]), at the point in
/// model space where its loop stays open (the [`Site`]'s `at`), caused by the `Unsupported` it was
/// refused with before; those of the section.
///
/// `b`'s faces lying in the plane (a body flush with it, #24937) are taken whole: the kernel's
/// section gives only some of such a face's edges, an open run, so the runs along those faces'
/// edges are left out. A line given twice (the plane touching a curved face along the seam of the
/// flat face it bounds, #25109) is kept once.
pub fn plane_section_regions(
    k: &Kernel,
    b: &Brep,
    frame: &Frame,
    tol: f64,
) -> Result<Vec<Region2>> {
    if !(tol.is_finite() && tol > 0.0) {
        return Err(SolidError::InvalidInput {
            operation: OP,
            reason: "tol must be positive and finite",
        });
    }
    let (origin, _, _, n) = axes(frame);
    let mut scratch = b.clone_standing_for_self()?;
    let curves = intersect_brep_with_plane(k, &mut scratch, origin, n)?;
    let mut work = READ_WORK;
    let mut runs: Vec<Vec<Seg2>> = Vec::new();
    for curve in &curves {
        let iv = curve.natural_interval();
        let ends = [
            curve.evaluate_point(k, iv.min())?,
            curve.evaluate_point(k, iv.max())?,
        ];
        let run = Run {
            curve,
            interval: iv,
            forward: true,
            ends,
        };
        let pieces = planar_pieces(k, &run, frame, tol, &mut work, true)
            .ok_or_else(|| refused("a section curve not read exactly in the plane"))?;
        if !pieces.is_empty() {
            runs.push(pieces);
        }
    }
    // b's faces lying in the plane (a body flush with it, #24937): the section there is the face
    // itself. The kernel's section gives only some of such a face's edges, an open run; the runs
    // along those faces' edges are left out and the faces taken whole.
    let in_plane = super::sheet::planar_face_regions(k, b, frame, tol, |face, normal| {
        if normal.is_none() {
            return Ok(false);
        }
        let loops = crate::query::api_queries::face_get_boundary_loops(b, face)?;
        for &e in &loops.edges {
            let ends = [
                crate::topology::edge::start_vertex(b, e)?,
                crate::topology::edge::end_vertex(b, e)?,
            ];
            for v in ends.into_iter().flatten() {
                let level = super::profile::height(frame, b.vertex(v)?.point);
                if level.is_nan() || level.abs() > tol {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    })?
    .regions;
    let on_face_edge = |seg: &Seg2| {
        let q = seg.point_at(0.5);
        in_plane.iter().any(|r| {
            std::iter::once(&r.outer)
                .chain(&r.holes)
                .any(|lp| lp.segs.iter().any(|s| seg_distance(s, q) <= tol))
        })
    };
    runs.retain(|r| !r.iter().all(on_face_edge));
    let near = |a: Point2, b: Point2| det::hypot(a.x - b.x, a.y - b.y) <= tol;
    let start = |r: &[Seg2]| r.first().map(|s| s.point_at(0.0));
    let end = |r: &[Seg2]| r.last().map(|s| s.point_at(1.0));
    // The plane touching a curved face of b along a line (the plane through a fillet's tangent
    // seam, #25109) gives that line twice: from the flat face it bounds and from the curved face
    // it touches. The copy adds no area and would leave its loop open; one copy is kept.
    let same_run = |a: &[Seg2], c: &[Seg2]| {
        let (Some(sa), Some(ea), Some(sc), Some(ec)) = (start(a), end(a), start(c), end(c)) else {
            return false;
        };
        ((near(sa, sc) && near(ea, ec)) || (near(sa, ec) && near(ea, sc)))
            && a.iter()
                .all(|s| c.iter().any(|o| seg_distance(o, s.point_at(0.5)) <= tol))
            && c.iter()
                .all(|s| a.iter().any(|o| seg_distance(o, s.point_at(0.5)) <= tol))
    };
    let mut kept: Vec<Vec<Seg2>> = Vec::new();
    for r in runs {
        if !kept.iter().any(|k| same_run(k, &r)) {
            kept.push(r);
        }
    }
    let mut runs = kept;
    // join the curves end to end into closed loops
    let mut loops: Vec<Loop2> = Vec::new();
    while let Some(first) = runs.pop() {
        let begin = start(first.as_slice()).ok_or_else(|| refused("an empty section curve"))?;
        let mut segs = first;
        loop {
            let at = end(segs.as_slice()).ok_or_else(|| refused("an empty section curve"))?;
            if segs.len() > 1 && near(at, begin) {
                break;
            }
            let next = runs.iter().position(|r| {
                start(r.as_slice()).is_some_and(|p| near(p, at))
                    || end(r.as_slice()).is_some_and(|p| near(p, at))
            });
            let Some(i) = next else {
                if near(at, begin) {
                    break;
                }
                return Err(open_section(frame, at));
            };
            // `swap_remove(i)` without a panic path: the last run takes the place of run i
            let Some(last) = runs.pop() else {
                return Err(open_section(frame, at));
            };
            let run = match runs.get_mut(i) {
                Some(slot) => std::mem::replace(slot, last),
                None => last,
            };
            if start(run.as_slice()).is_some_and(|p| near(p, at)) {
                segs.extend(run);
            } else {
                segs.extend(run.iter().rev().map(Seg2::reversed));
            }
        }
        let lp = Loop2 { segs };
        // every loop counter-clockwise; holes are turned once their place is known
        loops.push(match lp.signed_area()?.sign() {
            Some(true) => lp,
            Some(false) => lp.reversed(),
            None => return Err(refused("a section loop whose turning is not decided")),
        });
    }
    let mid = |lp: &Loop2| {
        lp.segs
            .first()
            .map(|s| s.point_at(0.5))
            .ok_or_else(|| refused("an empty loop"))
    };
    let mut holders: Vec<Vec<usize>> = Vec::new();
    for (i, lp) in loops.iter().enumerate() {
        let p = mid(lp)?;
        let mut held_by = Vec::new();
        for (j, other) in loops.iter().enumerate() {
            if i != j
                && other
                    .holds(p)
                    .ok_or_else(|| refused("a section loop whose place is not decided"))?
            {
                held_by.push(j);
            }
        }
        holders.push(held_by);
    }
    let mut regions: Vec<Option<Region2>> = Vec::new();
    for (lp, held_by) in loops.iter().zip(&holders) {
        regions.push((held_by.len() % 2 == 0).then(|| Region2 {
            outer: lp.clone(),
            holes: Vec::new(),
        }));
    }
    for (lp, held_by) in loops.iter().zip(&holders) {
        if held_by.len() % 2 == 0 {
            continue;
        }
        let mut best: Option<(f64, usize)> = None;
        for &j in held_by {
            if let Some(Some(r)) = regions.get(j) {
                let area = r.outer.signed_area()?.value;
                if best.is_none_or(|(a, _)| area < a) {
                    best = Some((area, j));
                }
            }
        }
        let hole = best
            .and_then(|(_, j)| regions.get_mut(j))
            .and_then(Option::as_mut)
            .ok_or_else(|| refused("a hole outside the section's material"))?;
        hole.holes.push(lp.reversed());
    }
    let mut out: Vec<Region2> = regions.into_iter().flatten().collect();
    out.extend(in_plane);
    canonical(&mut out, tol)?;
    Ok(out)
}

/// [`plane_section_regions`]' refusal of a section whose loop stays open at `at` (in `frame`'s
/// plane): [`OPEN_SECTION`], sited at `at` in model space, caused by the `Unsupported` it was.
fn open_section(frame: &Frame, at: Point2) -> SolidError {
    Failure::new(OP, Reason::Failed(OPEN_SECTION))
        .or_at(Site::point(super::profile::to_world(frame, at, 0.0)))
        .caused_by(refused(OPEN_SECTION))
        .into_error()
}

/// The distance from `q` to `seg` (exact for lines and arcs; a curve's ends otherwise).
fn seg_distance(seg: &Seg2, q: Point2) -> f64 {
    let d = |a: Point2| det::hypot(a.x - q.x, a.y - q.y);
    match *seg {
        Seg2::Line { a, b } => {
            let (ex, ey) = (b.x - a.x, b.y - a.y);
            let l2 = ex * ex + ey * ey;
            let s = if l2 > 0.0 {
                (((q.x - a.x) * ex + (q.y - a.y) * ey) / l2).clamp(0.0, 1.0)
            } else {
                0.0
            };
            det::hypot(a.x + s * ex - q.x, a.y + s * ey - q.y)
        }
        Seg2::Arc {
            center,
            radius,
            start,
            sweep,
        } => {
            let at = |t: f64| {
                Point2::new(
                    center.x + radius * det::cos(t),
                    center.y + radius * det::sin(t),
                )
            };
            let ang = det::atan2(q.y - center.y, q.x - center.x);
            let rel = if sweep >= 0.0 {
                (ang - start).rem_euclid(core::f64::consts::TAU)
            } else {
                (start - ang).rem_euclid(core::f64::consts::TAU)
            };
            if rel <= sweep.abs() {
                (d(center) - radius).abs()
            } else {
                d(at(start)).min(d(at(start + sweep)))
            }
        }
        Seg2::Cubic { p0, p3, .. } => d(p0).min(d(p3)),
        Seg2::Conic { a, b, .. } => d(a).min(d(b)),
        Seg2::Bezier { n, p } => p
            .iter()
            .take(usize::from(n) + 1)
            .enumerate()
            .filter(|&(i, _)| i == 0 || i == usize::from(n))
            .map(|(_, &a)| d(a))
            .fold(f64::INFINITY, f64::min),
    }
}
