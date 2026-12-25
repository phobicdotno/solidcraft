//! Diagnosis prints of the branch `trace-1`. Never merged.
//!
//! Every group prints to stderr only while its environment variable (`TRACE_<issue>`) is set;
//! every experiment runs only while its own variable (`TRY_<issue>_...`) is set. The helpers
//! evaluate with a kernel of their own, so the operation's budgets and caches stay as they are.

use crate::curve::curve::{Curve, CurveKind};
use crate::kernel::Kernel;
use crate::math::Point3;
use crate::nurbs::b_spline_surface::{BSplineSurface, SurfParamType};
use crate::surface::surface::p4::NoObject;
use crate::surface::surface::p5::DropPointOptions;
use crate::surface::surface::{Surface, SurfaceKind};
use crate::topology::{edge, Brep, EdgeId};

/// Whether the environment variable `name` is set.
#[must_use]
pub fn on(name: &str) -> bool {
    std::env::var_os(name).is_some()
}

/// The number the environment variable `name` holds, if it is set to one.
#[must_use]
pub fn number(name: &str) -> Option<f64> {
    std::env::var(name).ok()?.trim().parse().ok()
}

fn net_line(kind: &str, s: &BSplineSurface) -> String {
    let weights = match s.control_point_net() {
        Ok(net) => {
            let low = net.weights.iter().copied().fold(f64::INFINITY, f64::min);
            let high = net
                .weights
                .iter()
                .copied()
                .fold(f64::NEG_INFINITY, f64::max);
            format!(
                "net {}x{}, {} weights in [{low}, {high}]",
                net.u_count,
                net.v_count,
                net.weights.len()
            )
        }
        Err(e) => format!("net unread: {e}"),
    };
    format!(
        "{kind} degree {}x{} domain {:?} knots u {:?} v {:?} {weights}",
        s.degree(SurfParamType::U),
        s.degree(SurfParamType::V),
        s.natural_uv_domain(),
        s.knots(SurfParamType::U, None),
        s.knots(SurfParamType::V, None),
    )
}

/// The surface's kind, and for a net its degrees, domain, knots, multiplicities and weights.
#[must_use]
pub fn surface_line(s: &Surface) -> String {
    match s.kind() {
        SurfaceKind::BSpline(b) => net_line("b-spline", b),
        SurfaceKind::ProceduralBlend(b) => net_line("procedural blend", b.net()),
        SurfaceKind::Plane(_) => "plane".to_owned(),
        SurfaceKind::Cone(_) => "cone or cylinder".to_owned(),
        SurfaceKind::Sphere(_) => "sphere".to_owned(),
        SurfaceKind::Torus(_) => "torus".to_owned(),
        SurfaceKind::SurfOfRevolution(_) => "revolution".to_owned(),
        SurfaceKind::SurfOfExtrusion(_) => "extrusion".to_owned(),
        SurfaceKind::OffsetSurface(_) => "offset surface".to_owned(),
        _ => "another kind".to_owned(),
    }
}

/// The parameters of `p`'s foot on `s` over its natural domain, and the distance.
#[must_use]
pub fn foot_line(s: &Surface, p: Point3) -> String {
    let k = Kernel::default();
    let domain = match s.natural_uv_domain_with_nurb(&k) {
        Ok(domain) => domain,
        Err(e) => return format!("no domain: {e}"),
    };
    match s.drop_point::<NoObject>(&k, p, &domain, &DropPointOptions::default()) {
        Ok(d) => format!("foot {} uv {:?} gap {}", d.success, d.result_uv, d.gap),
        Err(e) => format!("no foot: {e}"),
    }
}

/// The curve's kind, interval, ends and middle.
#[must_use]
pub fn curve_line(c: &Curve) -> String {
    let kind = match c.kind() {
        CurveKind::BSpline(_) => "b-spline",
        CurveKind::Line(_) => "line",
        CurveKind::Ellipse(_) => "ellipse",
        _ => "another kind",
    };
    let k = Kernel::default();
    let ivl = c.natural_interval();
    let at = |t: f64| match c.evaluate_point(&k, t) {
        Ok(p) => format!("({}, {}, {})", p.x, p.y, p.z),
        Err(e) => format!("({e})"),
    };
    format!(
        "{kind} [{}, {}] {} {} {}",
        ivl.min(),
        ivl.max(),
        at(ivl.min()),
        at(ivl.evaluate(0.5)),
        at(ivl.max())
    )
}

/// One edge: its tolerance, number of uses, faces and curve.
#[must_use]
pub fn edge_line(b: &Brep, e: EdgeId) -> String {
    let Ok(rec) = b.edge(e) else {
        return format!("{e:?} is gone");
    };
    let faces = edge::faces(b, e, None);
    let curve = rec
        .curve
        .as_ref()
        .map_or_else(|| "no curve".to_owned(), curve_line);
    format!(
        "{e:?} uses {} tolerance {} faces {faces:?} edge interval {:?} {curve}",
        rec.edgeuses.len(),
        rec.tolerance,
        rec.interval,
    )
}

/// Prints the edges of `b` that two faces do not share (four edge uses), at most 60, and the
/// surfaces of the faces at them.
pub fn open_edges(tag: &str, b: &Brep) {
    let mut faces = Vec::new();
    let mut open = 0_usize;
    for &e in b.edge_list() {
        let uses = b.edge(e).map_or(0, |rec| rec.edgeuses.len());
        if uses == 4 {
            continue;
        }
        open += 1;
        if open > 60 {
            continue;
        }
        eprintln!("[{tag}] open edge {}", edge_line(b, e));
        for f in edge::faces(b, e, None).unwrap_or_default() {
            if !faces.contains(&f) {
                faces.push(f);
            }
        }
    }
    eprintln!(
        "[{tag}] {} faces, {} edges, {open} edges not shared by two faces",
        b.face_list().len(),
        b.edge_list().len()
    );
    for f in faces {
        let surface = b.face(f).ok().and_then(|face| face.surface.as_ref());
        eprintln!(
            "[{tag}] {f:?} {}",
            surface.map_or_else(|| "no surface".to_owned(), surface_line)
        );
    }
}

thread_local! {
    static TOUCH_LIMIT: std::cell::Cell<Option<f64>> = const { std::cell::Cell::new(None) };
}

/// Trial for #40477: the closest-face solves on this thread look for no distance over `limit`
/// until it is set back to `None`.
pub fn set_touch_limit(limit: Option<f64>) {
    TOUCH_LIMIT.with(|l| l.set(limit));
}

/// The limit [`set_touch_limit`] set.
#[must_use]
pub fn touch_limit() -> Option<f64> {
    TOUCH_LIMIT.with(std::cell::Cell::get)
}
