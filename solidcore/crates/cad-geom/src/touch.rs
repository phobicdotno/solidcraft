//! How far a straight line or a circle is from touching a run of curve pieces along its
//! direction: what a sketch solver brings to zero for a tangency whose contact it has to find.

use cad_values::{Seg2, Vec2};

use crate::Aabb2;
use crate::bezier::SpaceBezier;
use crate::det::DetMath;
use crate::prelude::*;

/// Steps a piece is walked in to find where its gap to the other curve turns.
const STEPS: usize = 24;
/// Below this sine a piece runs along the other curve at a sample.
const ALONG: f64 = 1e-12;
/// Below this squared speed a piece stands still (two control points in one place): its direction
/// is read a little further in.
const STILL: f64 = 1e-20;
/// How far further in, as a share of the way to the piece's middle.
const BESIDE: f64 = 1e-4;
/// Two ends within this are one point: the run closes.
const CLOSED: f64 = 1e-9;
/// The most steps the place of a turn is settled in, and the parameter step it is settled at.
const SETTLE_STEPS: usize = 60;
const SETTLED: f64 = 1e-14;
/// How far the directions may differ where the contact is an end of the run, as a distance over
/// `reach` and a share of the coordinates' size. It is wider than a solver's difference step
/// (1e-7 of a coordinate), so the freedom counted there is that of a contact beside the end.
const END_SLACK: f64 = 1e-6;

/// A piece of a curve on 0…1.
pub trait Course {
    /// The point at `t` and the derivative there, where it has them.
    fn at(&self, t: f64) -> Option<(Vec2, Vec2)>;
}

impl Course for Seg2 {
    fn at(&self, t: f64) -> Option<(Vec2, Vec2)> {
        Some((self.point_at(t), self.derivative(t)))
    }
}

/// A rational piece in the plane z = 0.
impl Course for SpaceBezier {
    fn at(&self, t: f64) -> Option<(Vec2, Vec2)> {
        let (p, v) = (self.point(t)?, self.derivative(t)?);
        Some((Vec2::new(p.x, p.y), Vec2::new(v.x, v.y)))
    }
}

/// The curve a run of pieces is to touch, whole: the infinite line, the full circle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Touched {
    /// The line through two points.
    Line {
        /// One point of it.
        a: Vec2,
        /// Another.
        b: Vec2,
    },
    /// A circle.
    Circle {
        /// Its centre.
        center: Vec2,
        /// Its radius.
        radius: f64,
    },
}

impl Touched {
    /// The signed gap from `p` to it.
    fn gap(&self, p: Vec2) -> f64 {
        match *self {
            Touched::Line { a, b } => (b - a).cross(p - a) / (b - a).len().max(1e-12),
            Touched::Circle { center, radius } => p.dist(center) - radius,
        }
    }

    /// How fast the gap changes at `p` moving by `v`, times a positive length, and the square of
    /// what it would be moving straight away.
    fn slope(&self, p: Vec2, v: Vec2) -> (f64, f64) {
        match *self {
            Touched::Line { a, b } => ((b - a).cross(v), (b - a).len2() * v.len2()),
            Touched::Circle { center, .. } => ((p - center).dot(v), (p - center).len2() * v.len2()),
        }
    }

    /// The largest coordinate that places it.
    fn size(&self) -> f64 {
        match *self {
            Touched::Line { a, b } => largest(a).max(largest(b)),
            Touched::Circle { center, .. } => largest(center),
        }
    }
}

fn largest(p: Vec2) -> f64 {
    p.x.abs().max(p.y.abs())
}

/// A place on the run and how the gap changes there.
#[derive(Clone, Copy)]
struct Sample {
    piece: usize,
    t: f64,
    p: Vec2,
    /// [`Touched::slope`].
    slope: f64,
    full: f64,
}

impl Sample {
    fn along(&self) -> bool {
        self.slope * self.slope <= ALONG * ALONG * self.full
    }

    /// The sine of the angle between the two curves' directions.
    fn sine(&self) -> f64 {
        if self.full > 0.0 {
            self.slope / self.full.sqrt()
        } else {
            0.0
        }
    }
}

fn sample(pieces: &[impl Course], other: &Touched, piece: usize, t: f64) -> Option<Sample> {
    let course = pieces.get(piece)?;
    let (p, mut v) = course.at(t)?;
    if v.len2() <= STILL {
        v = course.at(t + (0.5 - t) * BESIDE)?.1;
    }
    let (slope, full) = other.slope(p, v);
    Some(Sample {
        piece,
        t,
        p,
        slope,
        full,
    })
}

/// Where the gap turns between two samples of one piece at which it changes opposite ways (false
/// position, the kept end's value halved: Illinois).
fn settle(pieces: &[impl Course], other: &Touched, a: Sample, b: Sample) -> Option<Vec2> {
    let (mut lo, mut hi) = ((a.t, a.slope), (b.t, b.slope));
    let mut at = b;
    let mut raised = None;
    for _ in 0..SETTLE_STEPS {
        let cut = lo.0 - lo.1 * (hi.0 - lo.0) / (hi.1 - lo.1);
        let t = if cut > lo.0 && cut < hi.0 {
            cut
        } else {
            0.5 * (lo.0 + hi.0)
        };
        let step = (t - at.t).abs();
        at = sample(pieces, other, a.piece, t)?;
        if at.slope == 0.0 || step <= SETTLED {
            break;
        }
        let low = (at.slope > 0.0) == (a.slope > 0.0);
        if low {
            lo = (t, at.slope);
            if raised == Some(true) {
                hi.1 *= 0.5;
            }
        } else {
            hi = (t, at.slope);
            if raised == Some(false) {
                lo.1 *= 0.5;
            }
        }
        raised = Some(low);
    }
    Some(at.p)
}

/// How far `other` is from touching the run of `pieces` (each from the end of the one before)
/// along its direction, as two lengths that are both zero only where it does: the gap at the
/// contact, and the sine of the angle the curves make there times `reach`. None for a run without
/// pieces or points.
///
/// The contact is where the gap turns (its extremum nearest zero, found on the exact pieces): the
/// curves run along each other there, so the second length is zero. A gap of zero anywhere else
/// is a crossing. Where the contact slides off an end of an open run, or the gap turns nowhere,
/// the contact is that end, or the place where the directions differ least, and the second length
/// is what is left to turn: passing through an end at an angle is no touch.
///
/// `reach` weighs that angle: the line's length or the circle's radius, so that turning weighs as
/// moving does. It should not follow the solver's unknowns, or shrinking the line would meet it.
pub fn touch_rows<C: Course>(pieces: &[C], other: &Touched, reach: f64) -> Option<[f64; 2]> {
    let mut samples = Vec::with_capacity(pieces.len() * (STEPS + 1) + 1);
    let mut bounds = Aabb2::EMPTY;
    for piece in 0..pieces.len() {
        for i in 0..=STEPS {
            let s = sample(pieces, other, piece, i as f64 / STEPS as f64)?;
            bounds.add(s.p);
            samples.push(s);
        }
    }
    let (first, last) = (*samples.first()?, *samples.last()?);
    let closed = first.p.dist(last.p) < CLOSED;
    if closed {
        samples.push(first);
    }
    // An angle at a short line's far-off contact is a long way to move: among several contacts a
    // line's angle counts over the whole run, so that one it already runs along is kept.
    let choice = match other {
        Touched::Line { .. } => reach.max(bounds.diagonal()),
        Touched::Circle { .. } => reach,
    };
    let mut best: Option<([f64; 2], f64)> = None;
    let mut offer = |p: Vec2, sine: f64| {
        let gap = other.gap(p);
        let off = gap.det_hypot(choice * sine);
        if best.is_none_or(|(_, b)| off < b) {
            best = Some(([gap, reach * sine], off));
        }
    };
    let mut turns = false;
    let mut before: Option<Sample> = None;
    for &s in &samples {
        if s.along() {
            turns = true;
            offer(s.p, 0.0);
        } else if let Some(b) = before.filter(|b| !b.along() && b.slope * s.slope < 0.0) {
            turns = true;
            // Between two pieces it turns at their joint, a corner.
            let p = if b.piece == s.piece && b.t < s.t {
                settle(pieces, other, b, s)?
            } else {
                s.p
            };
            offer(p, 0.0);
        }
        before = Some(s);
    }
    let mut lead = |s: &Sample| {
        let size = largest(s.p).max(other.size()).max(1.0);
        let sine = s.sine();
        let slack = END_SLACK * size / reach;
        offer(s.p, if sine.abs() <= slack { 0.0 } else { sine });
    };
    if !closed {
        lead(&first);
        lead(&last);
    }
    if !turns
        && let Some(s) = samples
            .iter()
            .min_by(|a, b| a.sine().abs().total_cmp(&b.sine().abs()))
    {
        lead(s);
    }
    best.map(|(rows, _)| rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(x: f64, y: f64) -> Vec2 {
        Vec2::new(x, y)
    }

    /// The parabola y = x² / 40 over x from -20 to 20.
    fn bowl() -> [Seg2; 1] {
        [Seg2::Conic {
            a: v(-20.0, 10.0),
            apex: v(0.0, -10.0),
            b: v(20.0, 10.0),
            w: 1.0,
        }]
    }

    fn line(a: Vec2, b: Vec2) -> Touched {
        Touched::Line { a, b }
    }

    /// The tangent of the bowl at x = 7 is y = 0.35 x - 1.225 (2x / 40 = 0.35, 49 / 40 = 1.225).
    /// A line moved 0.5 off it, square to itself, has that gap and no angle.
    #[test]
    fn a_line_beside_its_tangent_is_off_by_the_gap() {
        let at = |x: f64| v(x, 0.35 * x - 1.225);
        let rows = touch_rows(&bowl(), &line(at(-3.0), at(9.0)), 12.0).unwrap();
        assert!(rows[0].abs() < 1e-12 && rows[1] == 0.0, "{rows:?}");
        let across = v(-0.35, 1.0) / 1.0_f64.det_hypot(0.35) * 0.5;
        let rows = touch_rows(&bowl(), &line(at(-3.0) + across, at(9.0) + across), 12.0).unwrap();
        assert!(
            (rows[0].abs() - 0.5).abs() < 1e-12 && rows[1] == 0.0,
            "{rows:?}"
        );
    }

    /// A circle of radius 1 about a point 1 off the bowl at x = 7, on the normal there, touches it
    /// however small it is beside the samples' spacing; its centre 0.8 off, it is 0.2 too deep.
    #[test]
    fn a_small_circle_is_measured_at_its_nearest_point() {
        let normal = v(-0.35, 1.0) / 1.0_f64.det_hypot(0.35);
        for (off, gap) in [(1.0, 0.0), (0.8, -0.2)] {
            let other = Touched::Circle {
                center: v(7.0, 1.225) + normal * off,
                radius: 1.0,
            };
            let rows = touch_rows(&bowl(), &other, 1.0).unwrap();
            assert!((rows[0] - gap).abs() < 1e-12 && rows[1] == 0.0, "{rows:?}");
        }
    }

    /// The bowl's directions run from slope -1 to 1. A line of slope 3 through its end (20, 10)
    /// has no gap there, but an angle: sine (3 - 1) / (sqrt 10 sqrt 2). Of slope 1 it is the
    /// tangent there and touches.
    #[test]
    fn passing_through_an_end_at_an_angle_is_no_touch() {
        let end = v(20.0, 10.0);
        let rows = touch_rows(&bowl(), &line(end, end + v(1.0, 3.0)), 5.0).unwrap();
        assert!(rows[0].abs() < 1e-12, "{rows:?}");
        assert!(
            (rows[1].abs() - 5.0 * 2.0 / 20.0_f64.sqrt()).abs() < 1e-12,
            "{rows:?}"
        );
        let rows = touch_rows(&bowl(), &line(end, end + v(1.0, 1.0)), 5.0).unwrap();
        assert!(rows[0].abs() < 1e-12 && rows[1] == 0.0, "{rows:?}");
    }

    /// The bowl as a rational piece with all weights 1 is the same curve.
    #[test]
    fn a_rational_piece_is_measured_the_same() {
        let ctrl = [v(-20.0, 10.0), v(0.0, -10.0), v(20.0, 10.0)]
            .map(|p| crate::bezier::HPoint::weighted(cad_values::Vec3::new(p.x, p.y, 0.0), 2.0));
        let piece = SpaceBezier::new(&ctrl).unwrap();
        let other = line(v(-10.0, -8.0), v(10.0, -2.0));
        let (a, b) = (
            touch_rows(&bowl(), &other, 20.0).unwrap(),
            touch_rows(&[piece], &other, 20.0).unwrap(),
        );
        assert!(
            (a[0] - b[0]).abs() < 1e-12 && a[1] == 0.0 && b[1] == 0.0,
            "{a:?} {b:?}"
        );
    }

    #[test]
    fn no_pieces_have_no_contact() {
        let none: [Seg2; 0] = [];
        assert_eq!(
            touch_rows(&none, &line(v(0.0, 0.0), v(1.0, 0.0)), 1.0),
            None
        );
    }
}
