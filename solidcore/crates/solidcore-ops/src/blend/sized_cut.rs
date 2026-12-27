//! Not upstream: a chamfer of two sizes, or of a distance and an angle, on a straight convex edge
//! beside a round face, built at the size asked wherever that size fits (solidcraft#40686). The
//! blend executives hold a chamfer by its offsets from its two faces. Beside a round face some
//! chamfers that fit have no offsets, and the executives built another size with no message; others
//! they refuse, or build at the faces' other crossing. Each is one flat cut. The kernel decides
//! where that holds and lays the cut out ([`plan_sized_chamfer_cut`]); this checks that the piece
//! it takes is the chamfer's alone, and cuts it. Where the cut is not made, the executives'
//! answer stands, unless it is a chamfer at another place than the one asked: that is refused.
//!
//! A distance can be wider than the face it is measured on (solidcraft#41301). The chamfer then
//! takes that face whole and goes on into the next, as the executives make it between flat faces.
//! Beside a round face they make some so, refuse most, and built others far too large with no
//! message: those are cut at the size asked. What they refuse stays refused.

use solidcore::blend::run_out::{
    beside_a_round_face, plan_sized_chamfer_cut, InItsWay, SizedChamferCut,
};
use solidcore::surface::procedural_blend::chamfer::ChamferSize;

use super::{
    blend_expect, blend_pieces, done, first_faces, run_out_mark, without_run_out_marks, Along,
    Prism,
};
use crate::body::{Body, Contract, Expect};
use crate::boolean::boolean;
use crate::session::{code_back, code_now, note, note_back, read_body, with_body};
use crate::{BooleanOp, Error, PointClass, Result};

/// The faces of the piece a chamfer takes off an edge that are neither the edge's walls nor the
/// chamfer's own: the one at each end.
const ENDS: usize = 2;

/// The chamfer asked for: `body`'s edges `edges` (through `order`, or the body's own edge order),
/// the first size along the face `along` names.
#[derive(Clone, Copy)]
pub(super) struct Asked<'a> {
    pub(super) body: &'a Body,
    pub(super) order: Option<&'a crate::Order>,
    pub(super) edges: &'a [usize],
    pub(super) along: Along<'a>,
    pub(super) size: ChamferSize,
    pub(super) contract: Contract,
}

/// A copy of the body, how often the body had been opened to change when it was taken, and the cut
/// planned on it.
struct Planned {
    snapshot: Body,
    seen: u64,
    cut: SizedChamferCut,
    expect: Expect,
}

/// Where a chamfer's two ends may lie for it to be cut.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ends {
    /// Both on the part.
    OnThePart,
    /// Past it too, where a distance is wider than its face.
    OnOrPastIt,
}

/// The chamfer `asked` as `executives` build it on the body they are given, or cut at its size:
/// before them where they have no offsets for it, and after them where they refuse it or their
/// chamfer lies elsewhere. One that takes a whole face with it is cut only where theirs lies
/// elsewhere, and one that lies elsewhere and cannot be cut is refused.
///
/// # Errors
/// Those of `executives`; [`Error::NoRoom`] for a chamfer of theirs that lies elsewhere; a cancel,
/// a spent budget or a change of the body meanwhile as it comes.
pub(super) fn at_the_size_asked(
    asked: Asked<'_>,
    executives: impl Fn(&Body, Option<&crate::Order>) -> Result<()>,
) -> Result<()> {
    let Some(planned) = or_none(planned(asked))? else {
        return executives(asked.body, asked.order);
    };
    let seen = planned.seen;
    let clear = planned.cut.in_its_way == InItsWay::Nothing;
    let first = clear && !planned.cut.held;
    if first {
        if let Some(out) = cut_to_size(&planned, Ends::OnThePart, asked.contract)? {
            return install(asked.body, &out, seen);
        }
    }
    // on a copy, so that one result is installed, once, on the body the cut was planned on
    let (made, order, now) = copied(asked)?;
    if now != seen {
        return Err(Error::ChangedMeanwhile);
    }
    match executives(&made, order.as_ref()) {
        Ok(()) => {
            // the executives' chamfer stands wherever it cannot be read again
            let (noted, code) = (note(), code_now());
            let read = elsewhere(&planned, &made).map(|other| other.then_some(()));
            if or_none(read)?.is_none() {
                note_back(noted);
                code_back(code);
                return install(asked.body, &made, seen);
            }
            match cut_to_size(&planned, Ends::OnOrPastIt, asked.contract)? {
                Some(out) => install(asked.body, &out, seen),
                None => Err(Error::NoRoom),
            }
        }
        Err(
            e @ (Error::Cancelled
            | Error::OutOfFuel { .. }
            | Error::ChangedMeanwhile
            | Error::Argument),
        ) => Err(e),
        Err(refused) if first || !clear => Err(refused),
        Err(refused) => match cut_to_size(&planned, Ends::OnThePart, asked.contract)? {
            Some(out) => install(asked.body, &out, seen),
            None => Err(refused),
        },
    }
}

/// `tried`, any failure but a cancel, a spent budget or a changed body as `None`.
fn or_none<T>(tried: Result<Option<T>>) -> Result<Option<T>> {
    match tried {
        Err(e @ (Error::Cancelled | Error::OutOfFuel { .. } | Error::ChangedMeanwhile)) => Err(e),
        Err(_) => Ok(None),
        made => made,
    }
}

/// A copy of the body `asked` is of, its order there, and how often the body had been opened to
/// change when the copy was taken.
fn copied(asked: Asked<'_>) -> Result<(Body, Option<crate::Order>, u64)> {
    if let Some(o) = asked.order {
        let (copy, mapped, seen) = asked.body.copy_counted_with_order(o)?;
        Ok((copy, Some(mapped), seen))
    } else {
        let (copy, seen) = asked.body.copy_counted()?;
        Ok((copy, None, seen))
    }
}

/// The cut of the chamfer `asked`, planned on a copy of the body; `None` where it is not that
/// construction's ([`plan_sized_chamfer_cut`]).
fn planned(asked: Asked<'_>) -> Result<Option<Planned>> {
    let &[edge] = asked.edges else {
        return Ok(None);
    };
    // a cheap read first, so a chamfer between flat faces costs no copy
    let candidate = read_body("chamfer_at_size", asked.body, |_, b| {
        let list = asked
            .order
            .map_or_else(|| b.edge_list(), |o| o.edges.as_slice());
        match list.get(edge) {
            Some(&e) if b.edge_list().contains(&e) => beside_a_round_face(b, e),
            _ => Ok(false),
        }
    })?;
    if !candidate {
        return Ok(None);
    }
    let (snapshot, order, seen) = copied(asked)?;
    let laid_out = with_body("chamfer_at_size", &snapshot, |k, b| {
        let list = order
            .as_ref()
            .map_or_else(|| b.edge_list().to_vec(), |o| o.edges.clone());
        let Some(&e) = list.get(edge) else {
            return Ok(Ok(None));
        };
        let Some(faces) = first_faces(k, b, order.as_ref(), &[e], asked.along)? else {
            return Ok(Ok(None));
        };
        let &[first] = faces.as_slice() else {
            return Ok(Ok(None));
        };
        let Some(cut) = plan_sized_chamfer_cut(k, b, e, first, asked.size)? else {
            return Ok(Ok(None));
        };
        let expect = blend_expect(k, b, asked.contract)?;
        Ok(Ok::<_, Error>(Some((cut, expect))))
    })??;
    Ok(laid_out.map(|(cut, expect)| Planned {
        snapshot,
        seen,
        cut,
        expect,
    }))
}

/// Whether the chamfer on `made` is not the one asked: of the points of that one's face, all along
/// its edge, that were in the part, none is on the body. A chamfer none of whose points was in the
/// part tells nothing, and is taken as the one asked.
fn elsewhere(planned: &Planned, made: &Body) -> Result<bool> {
    let asked = planned.cut.on_chamfer().map(|p| [p.x, p.y, p.z]);
    let asked: Vec<[f64; 3]> = asked.collect();
    let was = planned.snapshot.classify_points(&asked)?;
    let mut own = Vec::new();
    for (p, was) in asked.into_iter().zip(was) {
        if was? == PointClass::Inside {
            own.push(p);
        }
    }
    if own.is_empty() {
        return Ok(false);
    }
    for now in made.classify_points(&own)? {
        if now? == PointClass::OnBoundary {
            return Ok(false);
        }
    }
    Ok(true)
}

/// [`cut_from`]'s result on the body `planned` was planned on; `None` where the cut is not made, or
/// something else is in its way, or an end lies where `ends` does not allow it.
///
/// # Errors
/// A cancel and a spent budget.
fn cut_to_size(planned: &Planned, ends: Ends, contract: Contract) -> Result<Option<Body>> {
    match (planned.cut.in_its_way, ends) {
        (InItsWay::Nothing, _) | (InItsWay::WholeFaces, Ends::OnOrPastIt) => {}
        (InItsWay::WholeFaces, Ends::OnThePart) | (InItsWay::Other, _) => return Ok(None),
    }
    let (noted, code) = (note(), code_now());
    let made = solidcore::attempts::run_opt("ops.chamfer_sides.cut_to_size", || {
        cut_from(
            planned.snapshot.copy()?,
            &planned.cut,
            ends,
            planned.expect,
            contract,
        )
    });
    let out = or_none(made)?;
    if out.is_none() {
        note_back(noted);
        code_back(code);
    }
    Ok(out)
}

/// `body` given `made`, where it is still as it was `seen`.
///
/// # Errors
/// [`Error::ChangedMeanwhile`], `body` untouched, where another call changed it since.
fn install(body: &Body, made: &Body, seen: u64) -> Result<()> {
    if body.take_from_unchanged(made, seen) {
        Ok(())
    } else {
        Err(Error::ChangedMeanwhile)
    }
}

/// `part` less the piece of it `cut`'s section holds beside the edge. `None` where that piece is
/// not the chamfer's alone: another face bounds it (a hole's, a pin's, a step's), or it has more
/// than one part; and where an end of the chamfer is not on the part (a wall too short for it).
///
/// Where an end is `allowed` to lie past the part, never in it, and one does, or the cut takes whole
/// faces, the piece is all that the section holds: another one could lie between the chamfer's line
/// and its end. With both ends on the edge's own two faces the section may hold more past them, as
/// where a chamfer beside a bite, its line carried on, meets the bar again under the bite: only the
/// piece at the edge is taken.
///
/// # Errors
/// The kernel's errors from the prism, the booleans and the pieces; the contract's refusals.
fn cut_from(
    part: Body,
    cut: &SizedChamferCut,
    allowed: Ends,
    expect: Expect,
    contract: Contract,
) -> Result<Option<Body>> {
    let solids = part.solid_count()?;
    let run = &cut.run;
    let mut whole = cut.in_its_way != InItsWay::Nothing;
    for p in run.backs {
        match part.classify_point([p.x, p.y, p.z])? {
            PointClass::OnBoundary => {}
            PointClass::Outside if allowed == Ends::OnOrPastIt => whole = true,
            PointClass::Outside | PointClass::Inside => return Ok(None),
        }
    }
    let prism = Prism::of(run).body(run)?;
    let Some(within) = boolean(part.copy()?, prism, BooleanOp::Intersect)? else {
        return Ok(None);
    };
    if whole && within.solid_count()? != 1 {
        return Ok(None);
    }
    let mut pieces = blend_pieces(&within, run)?;
    let (Some(piece), true) = (pieces.pop(), pieces.is_empty()) else {
        return Ok(None);
    };
    let alone = read_body("chamfer_at_size", &piece, |_, b| {
        let mut ends = 0;
        let mut own = false;
        for &f in b.face_list() {
            if run_out_mark(b, f).is_some() {
                own = true;
            } else if !cut.on_a_wall(b, f)? {
                ends += 1;
            }
        }
        Ok(Some(own && ends == ENDS))
    })?;
    if alone != Some(true) {
        return Ok(None);
    }
    let Some(out) = boolean(part, piece, BooleanOp::Subtract)? else {
        return Ok(None);
    };
    if out.solid_count()? != solids {
        return Ok(None);
    }
    with_body("chamfer_at_size", &out, |k, b| {
        if let Err(e) = done(k, b, expect, contract)? {
            return Ok(Err(e));
        }
        without_run_out_marks(b)?;
        Ok(Ok(()))
    })??;
    Ok(Some(out))
}

#[cfg(test)]
mod tests {
    use super::{at_the_size_asked, planned, Asked, InItsWay};
    use crate::blend::{chamfer_sides, side_size, Along, ChamferSecond};
    use crate::body::Contract;
    use crate::{Body, BooleanOp, Error};

    /// A shaft of radius 2.182 and length 5 with a flat whose plane is 0.973 from its axis, the
    /// larger part kept, and the flat's edge on the side of +x: at x = sqrt(2.182² - 0.973²).
    fn shaft() -> (Body, usize) {
        let part = crate::boolean::boolean(
            crate::make_cylinder([0.0, -0.973, 0.0], 2.182, 5.0).unwrap(),
            crate::make_box([-5.0, 0.0, -1.0], [10.0, 5.0, 7.0]).unwrap(),
            BooleanOp::Subtract,
        )
        .unwrap()
        .unwrap();
        let edge = crate::pick::edges(&part, &[[1.953_047_618_5, 0.0, 2.5]], 1e-6)
            .unwrap()
            .unwrap()[0];
        (part, edge)
    }

    /// Another call's change of the body while the executives run is kept, and the chamfer refused
    /// for it: the cut is of the body as it was before that change.
    #[test]
    fn a_change_while_a_sized_chamfer_is_built_is_not_undone() {
        let (part, edge) = shaft();
        let asked = Asked {
            body: &part,
            order: None,
            edges: &[edge],
            along: Along::Facing([0.0, 1.0, 0.0]),
            size: side_size(0.359, ChamferSecond::Distance(0.4)),
            contract: Contract::Closed,
        };
        let plan = planned(asked)
            .unwrap()
            .expect("a chamfer beside a round face");
        assert!(plan.cut.held, "the executives are asked first");
        let before = part.edits_now();
        // (executives that build nothing: their chamfer is read as elsewhere, and the cut made)
        let made = at_the_size_asked(asked, |_, _| {
            crate::session::with_body("the other edit", &part, |_, _| Ok(()))
        });
        assert_eq!(made, Err(Error::ChangedMeanwhile));
        assert_eq!(part.edits_now(), before + 1, "only the other edit was kept");
        assert_eq!(
            at_the_size_asked(asked, |_, _| Ok(())),
            Ok(()),
            "with no edit it is cut"
        );
    }

    /// The shaft of solidcraft#41301, radius 14.03 and length 24.97 with flats 5.71 over its axis and
    /// 2.92 under it, with a square pocket in the lower flat where asked, and the upper
    /// flat's edge on the side of +x. The round strip beside the edge is 8.678 wide.
    fn strip(hole: bool) -> (Body, usize) {
        let cut = |a: Body, b: Body| {
            crate::boolean::boolean(a, b, BooleanOp::Subtract)
                .unwrap()
                .unwrap()
        };
        let over = crate::make_box([-50.0, 5.71, -1.0], [100.0, 50.0, 27.0]).unwrap();
        let under = crate::make_box([-50.0, -52.92, -1.0], [100.0, 50.0, 27.0]).unwrap();
        let round = crate::make_cylinder([0.0; 3], 14.03, 24.97).unwrap();
        let mut part = cut(cut(round, over), under);
        if hole {
            let pocket = crate::make_box([11.4, -4.0, 11.5], [2.0, 1.5, 2.0]).unwrap();
            part = cut(part, pocket);
        }
        #[allow(clippy::disallowed_methods)] // (the expected value, worked out by hand)
        let x = f64::sqrt(14.03 * 14.03 - 5.71 * 5.71);
        let edge = crate::pick::edges(&part, &[[x, 5.71, 12.485]], 1e-6)
            .unwrap()
            .unwrap()[0];
        (part, edge)
    }

    /// solidcraft#41301: where the executives' chamfer lies elsewhere, one wider than the round
    /// strip beside its edge is cut at its size, over the strip's end into the next flat: 338.510931
    /// taken off, from the section's corners and the strip's bulge. With a pocket in that flat in its
    /// way it is refused, and so where they refuse it; the body is left alone.
    #[test]
    fn a_chamfer_wider_than_its_strip_is_cut_at_its_size_or_refused() {
        for hole in [false, true] {
            let (part, edge) = strip(hole);
            let asked = Asked {
                body: &part,
                order: None,
                edges: &[edge],
                along: Along::Facing([0.0, 1.0, 0.0]),
                size: side_size(1.779, ChamferSecond::Distance(9.516)),
                contract: Contract::Closed,
            };
            let way = planned(asked).unwrap().expect("a plan").cut.in_its_way;
            let volume = part.volume(1e-9).unwrap();
            let before = part.edits_now();
            let refused = at_the_size_asked(asked, |_, _| Err(Error::NotSolid));
            assert_eq!(refused, Err(Error::NotSolid), "their refusal stands");
            assert_eq!(part.edits_now(), before, "left alone");
            let made = at_the_size_asked(asked, |_, _| Ok(()));
            if hole {
                assert_eq!(way, InItsWay::Other);
                assert_eq!(made, Err(Error::NoRoom));
                assert_eq!(part.edits_now(), before, "left alone");
            } else {
                assert_eq!(way, InItsWay::WholeFaces);
                assert_eq!(made, Ok(()));
                let taken = volume - part.volume(1e-9).unwrap();
                assert!((taken - 338.510_931).abs() < 1e-5, "{taken}");
            }
        }
    }

    /// An angle outside 0 to 180 degrees is refused before anything is cut. 8.281822894658362
    /// radians meets the round face where 1.9986375874787754, which fits, does.
    #[test]
    fn a_chamfer_beside_a_round_face_refuses_an_angle_that_is_none() {
        let degree = std::f64::consts::PI / 180.0;
        for angle in [8.281_822_894_658_362, 190.0 * degree, -10.0 * degree] {
            let (part, edge) = shaft();
            let faces = part.own_order().faces.len();
            for first in 0..faces {
                let before = part.edits_now();
                let made =
                    chamfer_sides(&part, &[edge], &[first], 0.359, ChamferSecond::Angle(angle));
                assert_eq!(made, Err(Error::Argument), "{angle}, face {first}");
                assert_eq!(
                    part.edits_now(),
                    before,
                    "{angle}, face {first}: left alone"
                );
            }
        }
    }
}
