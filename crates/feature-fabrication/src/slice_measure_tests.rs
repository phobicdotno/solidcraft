//! How long the kernel's exact plane section and exact region boolean take on what Slice for
//! Laser / CNC gives them, and whether the answers have the area derived by hand. These print
//! wall times, so they are ignored: run with
//! `cargo test --profile ci -p solidcraft-feature-fabrication slice_measure -- --ignored --nocapture --test-threads=1`.

use cad_geom::ring::Ring;
use cad_geom::sketch::seg_polyline;
use cad_values::{Loop2, Plane, Region2, Seg2, Vec2, Vec3};
use solidcraft_kernel::{BoolOp, plane_section_regions, planar_regions_boolean, sphere, torus};
use std::f64::consts::PI;
use std::time::Instant;

/// How far apart a loop's ends may be and still close (mm).
const TOL: f64 = 1e-6;
/// The chord the curved segments of an answer are flattened to before their area is taken (mm).
const CHORD: f64 = 1e-4;

/// The area a loop encloses, its curved segments flattened to [`CHORD`].
fn loop_area(lp: &Loop2) -> f64 {
    let mut pts: Vec<Vec2> = Vec::new();
    for s in &lp.segs {
        let mut p = seg_polyline(s, CHORD);
        p.pop();
        pts.extend(p);
    }
    Ring::new(pts).signed_area().abs()
}

/// The area of regions: each outer loop less its holes.
fn area(regions: &[Region2]) -> f64 {
    regions.iter().map(|r| loop_area(&r.outer) - r.holes.iter().map(loop_area).sum::<f64>()).sum()
}

/// A regular polygon of `n` line segments on the circle of radius `r` about `(cx, cy)`, its first
/// corner at angle `phase`, counter-clockwise; `wobble` moves each corner in or out by up to that
/// share of the radius, as the corners of a tessellated surface's section are.
fn polygon(cx: f64, cy: f64, r: f64, n: usize, phase: f64, wobble: f64) -> Loop2 {
    let corner = |i: usize| {
        let t = phase + 2.0 * PI * (i % n) as f64 / n as f64;
        let rr = r * (1.0 + wobble * (17.0 * t).sin() * (0.37 * (i % n) as f64).cos());
        Vec2::new(cx + rr * t.cos(), cy + rr * t.sin())
    };
    Loop2 { segs: (0..n).map(|i| Seg2::Line { a: corner(i), b: corner(i + 1) }).collect() }
}

/// The area of the regular `n`-gon inscribed in the circle of radius `r`.
fn polygon_area(r: f64, n: usize) -> f64 {
    0.5 * n as f64 * r * r * (2.0 * PI / n as f64).sin()
}

fn solid(outer: Loop2) -> Vec<Region2> {
    vec![Region2 { outer, holes: Vec::new() }]
}

/// One measured case: its row for the table, and whether it failed.
struct Row {
    refused: bool,
    wrong: bool,
}

/// Runs one boolean, prints its row and says whether it refused or has the wrong area.
/// `expected` is the derived area and `slack` how far (relative) the answer may be from it.
fn boolean_case(name: &str, n: usize, a: &[Region2], b: &[Region2], op: BoolOp, expected: f64, slack: f64) -> Row {
    let start = Instant::now();
    let answer = planar_regions_boolean(a, b, op, TOL);
    let ms = start.elapsed().as_secs_f64() * 1e3;
    match answer {
        Ok(regions) => {
            let got = area(&regions);
            let error = (got - expected).abs() / expected.abs().max(1e-12);
            let wrong = !(error <= slack);
            let holes: usize = regions.iter().map(|r| r.holes.len()).sum();
            let segs: usize = regions.iter().flat_map(Region2::loops).map(|l| l.segs.len()).sum();
            println!(
                "| {name} | {n} | {op:?} | {ms:.1} | {} | {} regions, {holes} holes, {segs} segments | {got:.6} | {expected:.6} | {error:.2e} |",
                if wrong { "WRONG AREA" } else { "ok" },
                regions.len()
            );
            Row { refused: false, wrong }
        }
        Err(e) => {
            println!("| {name} | {n} | {op:?} | {ms:.1} | REFUSED | {e} | - | {expected:.6} | - |");
            Row { refused: true, wrong: false }
        }
    }
}

/// The boolean cases at `n` segments per loop.
fn booleans(n: usize) {
    println!("| case | segments per loop | op | ms | result | answer | area | expected | relative error |");
    println!("|---|---|---|---|---|---|---|---|---|");
    let r = 50.0;
    let mut rows = Vec::new();
    // How far an n-gon's area is from its circle's, relative: the slack for the circle formulas.
    let facet = (2.0 * PI / n as f64).powi(2);

    // 1. Two circles' polygons, centres 60 apart: two crossings. The lens of the two circles.
    let (a, b) = (solid(polygon(-30.0, 0.0, r, n, 0.0, 0.0)), solid(polygon(30.0, 0.0, r, n, 0.1, 0.0)));
    let d = 60.0_f64;
    let lens = 2.0 * r * r * (d / (2.0 * r)).acos() - 0.5 * d * (4.0 * r * r - d * d).sqrt();
    let disc = PI * r * r;
    rows.push(boolean_case("two discs", n, &a, &b, BoolOp::Union, 2.0 * disc - lens, facet));
    rows.push(boolean_case("two discs", n, &a, &b, BoolOp::Cut, disc - lens, facet));

    // 2. Nearly coincident, crossing at every edge: the same polygon turned half a step. The union
    //    is a 2n-pointed star: corners at r, the crossings at r cos(pi/n) / cos(pi/2n), 4n triangles.
    let half = PI / n as f64;
    let (a, b) = (solid(polygon(0.0, 0.0, r, n, 0.0, 0.0)), solid(polygon(0.0, 0.0, r, n, half, 0.0)));
    let inner = r * half.cos() / (half / 2.0).cos();
    let star = 4.0 * n as f64 * 0.5 * r * inner * (half / 2.0).sin();
    rows.push(boolean_case("half-step turn (2n crossings)", n, &a, &b, BoolOp::Union, star, 1e-9));
    rows.push(boolean_case("half-step turn (2n crossings)", n, &a, &b, BoolOp::Cut, star - polygon_area(r, n), 1e-6));

    // 3. Nearly coincident, not crossing cleanly: the same polygon moved 1e-7 mm (below the
    //    tolerance) and 1e-4 mm (above it). The union is the polygon, give or take the shift
    //    times the perimeter.
    for shift in [1e-7, 1e-4] {
        let (a, b) = (solid(polygon(0.0, 0.0, r, n, 0.0, 0.0)), solid(polygon(shift, 0.0, r, n, 0.0, 0.0)));
        let name = format!("same loop moved {shift:e} mm");
        rows.push(boolean_case(&name, n, &a, &b, BoolOp::Union, polygon_area(r, n), 2.0 * PI * r * shift / polygon_area(r, n) + 1e-9));
    }
    // 4. The very same loop twice: the union is the loop.
    let a = solid(polygon(0.0, 0.0, r, n, 0.0, 0.0));
    rows.push(boolean_case("identical loops", n, &a, &a, BoolOp::Union, polygon_area(r, n), 1e-9));

    // 5. A mesh-like outline (corners off the circle by up to 0.2 %) with many small holes
    //    (12-gons of radius 0.6 on a 4 mm grid inside radius 44: 373 holes), against a second
    //    mesh-like outline that crosses the first and cuts through rows of holes. Expected by
    //    inclusion and exclusion: union + intersection = A + B, and A - B = A - intersection.
    let mut holes = Vec::new();
    for i in -11_i32..=11 {
        for j in -11_i32..=11 {
            let (x, y) = (4.0 * f64::from(i), 4.0 * f64::from(j));
            if x * x + y * y < 44.0 * 44.0 {
                // Clockwise would be the usual hole; the kernel takes either.
                holes.push(polygon(x, y, 0.6, 12, 0.3, 0.0));
            }
        }
    }
    let count = holes.len();
    let outer_a = polygon(0.0, 0.0, r, n, 0.0, 0.002);
    let outer_b = polygon(33.3, 7.7, 30.0, n, 0.05, 0.002);
    let area_a = loop_area(&outer_a) - count as f64 * polygon_area(0.6, 12);
    let area_b = loop_area(&outer_b);
    let (a, b) = (vec![Region2 { outer: outer_a, holes }], solid(outer_b));
    let start = Instant::now();
    let both = planar_regions_boolean(&a, &b, BoolOp::Intersect, TOL);
    let ms = start.elapsed().as_secs_f64() * 1e3;
    match both {
        Ok(both) => {
            let common = area(&both);
            println!("| {count} holes, mesh-like | {n} | Intersect | {ms:.1} | ok (reference for the next two) | {} regions | {common:.6} | - | - |", both.len());
            rows.push(boolean_case(&format!("{count} holes, mesh-like"), n, &a, &b, BoolOp::Union, area_a + area_b - common, 1e-9));
            rows.push(boolean_case(&format!("{count} holes, mesh-like"), n, &a, &b, BoolOp::Cut, area_a - common, 1e-9));
        }
        Err(e) => {
            println!("| {count} holes, mesh-like | {n} | Intersect | {ms:.1} | REFUSED | {e} | - | - | - |");
            rows.push(Row { refused: true, wrong: false });
        }
    }

    // 6. What a slicing does over and over: one outline less 40 slots, one boolean each.
    let mut part = solid(polygon(0.0, 0.0, r, n, 0.0, 0.002));
    let start = Instant::now();
    let (mut refusals, mut cut) = (0, 0.0);
    for k in 0..40 {
        let x = -39.0 + 2.0 * f64::from(k);
        let slot = solid(polygon(x, 0.0, 0.7, 4, PI / 4.0, 0.0));
        match planar_regions_boolean(&part, &slot, BoolOp::Cut, TOL) {
            Ok(next) => {
                part = next;
                cut += polygon_area(0.7, 4);
            }
            Err(_) => refusals += 1,
        }
    }
    let ms = start.elapsed().as_secs_f64() * 1e3;
    let expected = polygon_area_of(&polygon(0.0, 0.0, r, n, 0.0, 0.002)) - cut;
    let error = (area(&part) - expected).abs() / expected;
    println!("| 40 slots cut one by one | {n} | Cut x40 | {ms:.1} | {refusals} refused | {:.2} ms each | {:.6} | {expected:.6} | {error:.2e} |", ms / 40.0, area(&part));
    rows.push(Row { refused: refusals > 0, wrong: !(error <= 1e-9) });

    let (refused, wrong) = (rows.iter().filter(|r| r.refused).count(), rows.iter().filter(|r| r.wrong).count());
    println!("n = {n}: {} cases, {refused} refused, {wrong} with the wrong area", rows.len());
}

fn polygon_area_of(lp: &Loop2) -> f64 {
    loop_area(lp)
}

#[test]
#[ignore = "prints timings"]
fn slice_measure_sections() {
    println!("| body | planes | ms in all | ms per plane | refused | wrong area | worst relative error | first refusal |");
    println!("|---|---|---|---|---|---|---|---|");
    // A sphere of radius 20, 60 planes across Z: discs of area pi (R^2 - z^2).
    let ball = sphere(Vec3::ZERO, 20.0).unwrap();
    let (mut refused, mut wrong, mut worst, mut first) = (0, 0, 0.0_f64, String::new());
    let start = Instant::now();
    let mut answers = Vec::new();
    for k in 0..60 {
        let z = -19.5 + 39.0 * f64::from(k) / 59.0;
        let plane = Plane { origin: Vec3::new(0.0, 0.0, z), x: Vec3::X, y: Vec3::Y };
        answers.push((z, plane_section_regions(&ball, &plane, TOL)));
    }
    let ms = start.elapsed().as_secs_f64() * 1e3;
    for (z, answer) in answers {
        match answer {
            Ok(regions) => {
                let expected = PI * (400.0 - z * z);
                let error = (area(&regions) - expected).abs() / expected;
                worst = worst.max(error);
                // The flattening's chord takes at most chord x perimeter off the disc.
                wrong += usize::from(!(error <= 1e-4));
            }
            Err(e) => {
                refused += 1;
                if first.is_empty() {
                    first = format!("z = {z:.3}: {e}");
                }
            }
        }
    }
    println!("| sphere R20, planes across Z | 60 | {ms:.1} | {:.2} | {refused} | {wrong} | {worst:.2e} | {first} |", ms / 60.0);

    // A torus (major 30, minor 8) about Z. Across Z: rings of area 4 pi M sqrt(m^2 - z^2).
    let ring = torus(Vec3::ZERO, 30.0, 8.0).unwrap();
    let (mut refused, mut wrong, mut worst, mut first) = (0, 0, 0.0_f64, String::new());
    let start = Instant::now();
    let mut answers = Vec::new();
    for k in 0..60 {
        let z = -7.8 + 15.6 * f64::from(k) / 59.0;
        let plane = Plane { origin: Vec3::new(0.0, 0.0, z), x: Vec3::X, y: Vec3::Y };
        answers.push((z, plane_section_regions(&ring, &plane, TOL)));
    }
    let ms = start.elapsed().as_secs_f64() * 1e3;
    for (z, answer) in answers {
        match answer {
            Ok(regions) => {
                let expected = 4.0 * PI * 30.0 * (64.0 - z * z).sqrt();
                let error = (area(&regions) - expected).abs() / expected;
                worst = worst.max(error);
                wrong += usize::from(!(error <= 1e-4));
            }
            Err(e) => {
                refused += 1;
                if first.is_empty() {
                    first = format!("z = {z:.3}: {e}");
                }
            }
        }
    }
    println!("| torus 30/8, planes across Z | 60 | {ms:.1} | {:.2} | {refused} | {wrong} | {worst:.2e} | {first} |", ms / 60.0);

    // The same torus across X: quartic outlines (one oval, a pinched oval, two ovals), with no
    // area in closed form for one plane. The sections at the middles of 76 slabs of 1 mm add up
    // to the volume 2 pi^2 M m^2 (midpoint rule; the ends of the body cost about a percent).
    let (mut refused, mut sum, mut first) = (0, 0.0, String::new());
    let start = Instant::now();
    for k in 0..76 {
        let x = -37.5 + f64::from(k);
        let plane = Plane { origin: Vec3::new(x, 0.0, 0.0), x: Vec3::Y, y: Vec3::Z };
        match plane_section_regions(&ring, &plane, TOL) {
            Ok(regions) => sum += area(&regions),
            Err(e) => {
                refused += 1;
                if first.is_empty() {
                    first = format!("x = {x:.3}: {e}");
                }
            }
        }
    }
    let ms = start.elapsed().as_secs_f64() * 1e3;
    let volume = 2.0 * PI * PI * 30.0 * 64.0;
    let error = (sum - volume).abs() / volume;
    println!("| torus 30/8, planes across X (areas summed against the volume) | 76 | {ms:.1} | {:.2} | {refused} | {} | {error:.2e} | {first} |", ms / 76.0, usize::from(!(error <= 0.02)));
}

#[test]
#[ignore = "prints timings"]
fn slice_measure_booleans_500() {
    booleans(500);
}

#[test]
#[ignore = "prints timings"]
fn slice_measure_booleans_2000() {
    booleans(2000);
}

#[test]
#[ignore = "prints timings"]
fn slice_measure_booleans_10000() {
    booleans(10_000);
}
