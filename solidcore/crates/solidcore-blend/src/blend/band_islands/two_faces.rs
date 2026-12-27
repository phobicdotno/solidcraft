//! A boss with a hole in its top that stands on one of the faces beside an edge and runs into the other:
//! at the foot of a wall that leans over the floor. Its own faces end at both, so it is no island
//! ([`super::islands_in_band`]), and a blend of the edge can close its hole all the same: the hole's
//! faces go, the void with them, and the part has more material than the blend adds
//! (tangency-labs/solidcraft#41303).

use std::collections::BTreeSet;

use super::{
    band_width, bored, brep_zone_tol_3d, edge, face_internal_point, face_normal_at_edge,
    face_normal_at_point, is_concave_edge, island, loopuse, probe_step, rim_in_band,
    wedge_at_middle, BandIsland, Brep, EdgeId, FaceId, Kernel, Point3, Result, SmallTopoType, Vec3,
    BAND_MARGIN, RIM_SAMPLES,
};
use crate::error::ignored;

/// The least cosine between the normals of a boss's top and of the face it stands on.
const LEVEL_TOP: f64 = 0.99;

/// The bosses with a hole in their top that stand whole on one of the faces beside a concave one of the
/// `picked` edges, their foot in the band of the round of the radius given with it, and run into another
/// face the blend rolls on. Each as [`super::islands_in_band`] gives a bored boss, but with its sides
/// and top alone as its faces, and no points round its far face.
///
/// # Errors
/// The topology queries' and the evaluators' errors, and a cancellation. A boss that cannot be read is
/// left out.
pub fn bored_bosses_on_two_faces(
    k: &Kernel,
    b: &mut Brep,
    picked: &[(EdgeId, f64)],
) -> Result<Vec<BandIsland>> {
    let mut supports: BTreeSet<FaceId> = BTreeSet::new();
    for &(e, _) in picked {
        supports.extend(edge::faces(b, e, None)?);
    }
    let mut found: Vec<BandIsland> = Vec::new();
    for &(e, r) in picked {
        if !ignored(is_concave_edge(k, b, e))?.unwrap_or(false) {
            continue;
        }
        let width = band_width(r, wedge_at_middle(k, b, e)?) * BAND_MARGIN;
        if !(width.is_finite() && width > 0.0) {
            continue;
        }
        for floor in edge::faces(b, e, None)? {
            for l in crate::topology::face::p2::loops(b, floor, false, None)? {
                let rim: Vec<EdgeId> = loopuse::loop_edges(b, l)?.into_iter().flatten().collect();
                if rim.is_empty() || rim.iter().any(|g| picked.iter().any(|(p, _)| p == g)) {
                    continue;
                }
                let Some(sides) = sides_of_a_foot(k, b, floor, &rim)? else {
                    continue;
                };
                let known = found.iter().any(|i| !i.faces.is_disjoint(&sides));
                let Some(&side) = sides.first() else {
                    continue;
                };
                // (one that stands on this face alone is an island)
                if known
                    || !sides.is_disjoint(&supports)
                    || island(b, floor, side, &supports)?.is_some()
                    || !rim_in_band(k, b, &rim, e, width)?
                {
                    continue;
                }
                if let Some(boss) = ignored(bored_boss(k, b, floor, &rim, sides, &supports))? {
                    found.extend(boss);
                }
            }
        }
    }
    Ok(found)
}

/// The faces across the edges `rim` from `floor`, where every one of them rises from it: a boss's
/// sides. `None` for any other loop.
fn sides_of_a_foot(
    k: &Kernel,
    b: &mut Brep,
    floor: FaceId,
    rim: &[EdgeId],
) -> Result<Option<BTreeSet<FaceId>>> {
    let mut sides = BTreeSet::new();
    for &g in rim {
        if !ignored(is_concave_edge(k, b, g))?.unwrap_or(false) {
            return Ok(None);
        }
        sides.extend(edge::faces(b, g, None)?.into_iter().filter(|f| *f != floor));
    }
    Ok(Some(sides))
}

/// The boss with the foot `rim` on `floor` and the sides `sides`, where a face across them is a level
/// top with a hole in it.
fn bored_boss(
    k: &Kernel,
    b: &mut Brep,
    floor: FaceId,
    rim: &[EdgeId],
    sides: BTreeSet<FaceId>,
    supports: &BTreeSet<FaceId>,
) -> Result<Option<BandIsland>> {
    let (Some(at), Some(&first)) = (middle_of(k, b, rim)?, rim.first()) else {
        return Ok(None);
    };
    let Some(fu) = crate::topology::face::p2::outer_faceuse(b, floor)? else {
        return Ok(None);
    };
    let up: Vec3 = face_normal_at_edge(k, b, first, floor, fu)?.normal.value;
    let zone = brep_zone_tol_3d(k, b, SmallTopoType::NormalSize);
    let mut tops: BTreeSet<FaceId> = BTreeSet::new();
    for &side in &sides {
        for g in crate::topology::face::p4::edges(b, side, None, false, None)? {
            tops.extend(edge::faces(b, g, None)?);
        }
    }
    for top in tops {
        if supports.contains(&top) || sides.contains(&top) {
            continue;
        }
        let inner = face_internal_point(k, b, top)?;
        let height = (inner - at).dot(up);
        let Some(fu) = crate::topology::face::p2::outer_faceuse(b, top)? else {
            continue;
        };
        let normal = face_normal_at_point(k, b, top, inner, b.tolerance(), fu)?;
        if height <= 2.0 * zone || normal.is_none_or(|n| n.value.dot(up) < LEVEL_TOP) {
            continue;
        }
        let (bores, brim) = bored(k, b, top, (height, up), zone)?;
        if bores.is_empty() {
            continue;
        }
        let off = up * -probe_step(height, zone);
        let mut faces = sides;
        faces.insert(top);
        return Ok(Some(BandIsland {
            faces,
            at,
            probe: inner + off,
            past: inner - off,
            around: Vec::new(),
            bores,
            brim,
            // (every edge of its foot rises from `floor`: it covers no part of a hole there)
            pit: None,
            fills: true,
            far: top,
            off,
        }));
    }
    Ok(None)
}

/// The middle of the points along the edges `rim`; `None` where one has no curve.
fn middle_of(k: &Kernel, b: &Brep, rim: &[EdgeId]) -> Result<Option<Point3>> {
    let mut points: Vec<Point3> = Vec::new();
    for &g in rim {
        let Some(curve) = b.edge(g)?.curve.as_ref() else {
            return Ok(None);
        };
        let span = edge::interval(b, g)?;
        for i in 0..RIM_SAMPLES {
            #[allow(clippy::cast_precision_loss)]
            let t = span.evaluate(i as f64 / RIM_SAMPLES as f64);
            points.push(curve.evaluate_point(k, t)?);
        }
    }
    let Some(&first) = points.first() else {
        return Ok(None);
    };
    #[allow(clippy::cast_precision_loss)]
    let share = 1.0 / points.len() as f64;
    Ok(Some(
        points.iter().fold(first, |at, &p| at + (p - first) * share),
    ))
}
