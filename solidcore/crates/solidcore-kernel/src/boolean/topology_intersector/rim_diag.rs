//! TEMP (not to be merged): where each piece of the hole's rim comes from (solidcraft#41462).
#![allow(clippy::all, missing_docs)]

use crate::curve::curve::p2::Curve;
use crate::intersect::point_class::{ClassGeometry, ClassObject};
use crate::kernel::Kernel;
use crate::math::Point3;
use crate::topology::proto_topology::{ProtoEdgeId, ProtoTopologyManager};
use crate::topology::Brep;

use super::coincident_strip::FacePairIntersection;
use super::p1::IntersectorBrep;

pub(crate) fn on() -> bool {
    std::env::var_os("SC_DIAG").is_some()
}

pub(crate) fn name<O: ClassObject>(g: &impl ClassGeometry<O>, o: Option<O>) -> String {
    let Some(o) = o else { return "-".into() };
    match g.topology_entity(o) {
        Some((_, e)) => format!("{e:?}").replace("Id(", "").replace("))", ")"),
        None => "other".into(),
    }
}

fn at(k: &Kernel, c: Option<&Curve>, t: f64) -> String {
    c.and_then(|c| c.evaluate_point(k, t).ok())
        .map_or("?".into(), point)
}

fn point(p: Point3) -> String {
    format!("({:.7},{:.7},{:.7})", p.x, p.y, p.z)
}

/// The curves of every face pair, as they stand after the step `step`.
pub(super) fn pairs<O: ClassObject>(
    k: &Kernel,
    g: &impl ClassGeometry<O>,
    intersections: &[FacePairIntersection<O>],
    step: &str,
) {
    if !on() {
        return;
    }
    for (f1, f2, co, fi, points) in intersections {
        let pair = format!("{} x {}", name(g, Some(*f1)), name(g, Some(*f2)));
        eprintln!(
            "PAIRS {step}: {pair} coincident {co} points {}",
            points.len()
        );
        for (n, (c1, c2)) in fi.cc1.iter().zip(&fi.cc2).enumerate() {
            for i in 0..c1.size() {
                let (Ok(a), Ok(b)) = (c1.at(i), c2.at(i)) else {
                    continue;
                };
                let c = c1.curve().and_then(|c| g.curve(c));
                eprintln!(
                    "PAIRS {step}: {pair} c{n}.{i} [{:.9},{:.9}] {} - {} | {:?}{} {:?}{} {:?}{} | {:?}{} {:?}{} {:?}{}",
                    a.interval.min(),
                    a.interval.max(),
                    at(k, c, a.interval.min()),
                    at(k, c, a.interval.max()),
                    a.start.point_class(), name(g, a.start.object()),
                    a.mid.point_class(), name(g, a.mid.object()),
                    a.end.point_class(), name(g, a.end.object()),
                    b.start.point_class(), name(g, b.start.object()),
                    b.mid.point_class(), name(g, b.mid.object()),
                    b.end.point_class(), name(g, b.end.object()),
                );
            }
        }
    }
}

/// The proto edge `pe`: its two ends and each definition's sources and piece.
pub(crate) fn proto<O: ClassObject>(
    k: &Kernel,
    g: &impl ClassGeometry<O>,
    mgr: &ProtoTopologyManager<O>,
    pe: ProtoEdgeId,
    step: &str,
) {
    let Some(p) = mgr.proto_edge(pe) else { return };
    let end = |v: Option<_>| {
        v.and_then(|v| mgr.proto_vertex(v).map(|x| (v, x)))
            .map_or("?".into(), |(v, x)| format!("{v:?}{}", point(x.position())))
    };
    eprintln!(
        "PROTO {step}: {pe:?} {} - {}",
        end(p.start_proto_vertex()),
        end(p.end_proto_vertex())
    );
    for &ed in p.edge_definitions() {
        let Some(d) = mgr.edge_def(ed) else { continue };
        let i = d.xsect_interval();
        let c = d.xsect_curve_3d().and_then(|c| g.curve(c));
        eprintln!(
            "PROTO {step}: {pe:?}   {ed:?} from {} and {} [{:.9},{:.9}] {} - {} tol {:e}",
            name(g, d.src_topo(1)),
            name(g, d.src_topo(2)),
            i.min(),
            i.max(),
            at(k, c, i.min()),
            at(k, c, i.max()),
            d.raw_tolerance()
        );
    }
}

/// Every proto edge as it stands after the step `step`.
pub(crate) fn protos<O: ClassObject>(
    k: &Kernel,
    g: &impl ClassGeometry<O>,
    mgr: &ProtoTopologyManager<O>,
    step: &str,
) {
    if on() {
        for &pe in mgr.proto_edges() {
            proto(k, g, mgr, pe, step);
        }
    }
}

/// The short edges near the two touches, x = 8 and y = 0 to 0.0125 at z = -9 and 9, in one B-rep.
fn short(b: &Brep) -> Vec<String> {
    let mut out = Vec::new();
    for &e in b.edge_list() {
        let end = |v: crate::error::Result<Option<crate::topology::VertexId>>| {
            v.ok()
                .flatten()
                .and_then(|v| crate::topology::vertex::point(b, v).ok().map(|p| (v, p)))
        };
        let ends = [
            end(crate::topology::edge::start_vertex(b, e)),
            end(crate::topology::edge::end_vertex(b, e)),
        ];
        let [Some((v, p)), Some((w, q))] = ends else {
            continue;
        };
        let near =
            |p: Point3| (p.x - 8.0).abs() < 0.1 && p.y.abs() < 0.1 && (p.z.abs() - 9.0).abs() < 0.1;
        if near(p) || near(q) {
            let faces = crate::topology::edge::faces(b, e, None).unwrap_or_default();
            out.push(format!(
                "{e:?} {v:?}{}-{w:?}{} {faces:?}",
                point(p),
                point(q)
            ));
        }
    }
    out
}

/// What the edges at the touches have become since `last`, after the step `step`.
pub(crate) fn rim<O: ClassObject>(
    g: &impl IntersectorBrep<O>,
    breps: [O; 2],
    last: &mut [Vec<String>; 2],
    step: &str,
) {
    if !on() {
        return;
    }
    for (side, was) in last.iter_mut().enumerate() {
        let Ok(b) = g.brep_arena(breps[side]) else {
            continue;
        };
        let now = short(b);
        for l in was.iter().filter(|l| !now.contains(l)) {
            eprintln!("RIM {step}: body {} - {l}", side + 1);
        }
        for l in now.iter().filter(|l| !was.contains(l)) {
            eprintln!("RIM {step}: body {} + {l}", side + 1);
        }
        *was = now;
    }
}
