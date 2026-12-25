//! Designs saved with a fillet that ends on an earlier concave round. 0.70.0 lengthened that round by
//! a separate spline face; it is one cylinder now, and the shape is the same. 0.72.0 could run a
//! fillet wider than that round on past it, down the whole wall.

use super::*;
use cad_geom::det::DetMath;

/// Opens a fixture as the app does.
fn opened(file: &str) -> Session {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/tests/fixtures").join(file);
    let mut s = Session { open_stale: Some(Box::new(|_| panic!("nothing view-only is shown"))), ..Session::default() };
    run(&mut s, "doc.open", json!({"path": path}));
    s
}

/// The volume of `Block`, summed over its height by the midpoint rule. It is 40 deep in y and 65 long
/// in x. Its front runs from (y 0, z 9) to (3, 29) and straight up to z 65; the `Cove`, radius 3,
/// rounds the corner between them: with `d = atan(0.15)` the angle they meet at, it touches the
/// upright `3 tan(d / 2)` above the corner, level with its own axis at y = 0. Above z = 29 only the
/// first 30 mm of the length are left, a hole of radius 2 goes through their 37 mm of depth, and
/// `Round`, radius 4, fills the corner behind them as far as the front.
fn block() -> f64 {
    let tan = 0.15_f64;
    // tan(d / 2) = (sqrt(1 + tan² d) - 1) / tan d, and cos d = 1 / sqrt(1 + tan² d)
    let slant = (1.0 + tan * tan).sqrt();
    let touch = 3.0 * (slant - 1.0) / tan;
    let front = |z: f64| {
        let up = z - 29.0 - touch;
        if up >= 0.0 {
            3.0
        } else if z <= 29.0 - touch / slant {
            tan * (z - 9.0)
        } else {
            (9.0 - up * up).sqrt()
        }
    };
    let steps = 200_000;
    let sum = |from: f64, to: f64| {
        let h = (to - from) / f64::from(steps);
        (0..steps).map(|i| 40.0 - front(from + (f64::from(i) + 0.5) * h)).sum::<f64>() * h
    };
    let da = PI / 2.0 / f64::from(steps);
    let round: f64 = (0..steps)
        .map(|i| {
            let (sin, cos) = ((f64::from(i) + 0.5) * da).det_sin_cos();
            (4.0 - 4.0 * cos) * (40.0 - front(33.0 - 4.0 * sin)) * 4.0 * cos * da
        })
        .sum();
    65.0 * sum(9.0, 29.0) + 30.0 * sum(29.0, 65.0) - 4.0 * PI * 37.0 + round
}

/// The block has the volume `want`, and so many faces, `splines` of them neither flat nor round.
#[track_caller]
fn holds(s: &mut Session, when: &str, want: f64, faces: u64, splines: u64) {
    let m = run(s, "inspect.measure", json!({"bodies": ["Block"]}));
    let b = &m["bodies"][0];
    let got = (b["volume_mm3"].as_f64().unwrap(), b["faces"].as_u64().unwrap(), b["face_types"]["other"].as_u64().unwrap_or(0));
    assert!(rel(got.0, want) < 1e-7 && (got.1, got.2) == (faces, splines), "{when}: {got:?} against {want}, {faces}, {splines}");
}

/// `fillet-ends-on-round-0.70.0.sc` opens as it was saved, with 13 faces, one a spline. The note says
/// the block came out differently, and Undo shows it with 12 faces, none a spline, and the same volume.
#[test]
fn a_fillet_that_ends_on_a_round_saved_by_0_70_0_opens_as_saved_and_rebuilds_with_one_cylinder() {
    let want = block();
    let mut s = opened("fillet-ends-on-round-0.70.0.sc");
    holds(&mut s, "shown as saved", want, 13, 1);
    let said = s.settle_recheck(true).join(" ");
    assert!(said.contains("Block came out differently"), "{said}");
    holds(&mut s, "kept as saved", want, 13, 1);
    run(&mut s, "edit.undo", json!({}));
    assert!(s.model.results.iter().all(|r| r.error.is_none()), "{:?}", s.model.results);
    holds(&mut s, "rebuilt", want, 12, 0);
}

/// The strip `name` has the area `want`.
#[track_caller]
fn strip(s: &mut Session, when: &str, name: &str, want: f64) {
    let m = run(s, "inspect.measure", json!({"bodies": [name]}));
    let got = m["bodies"][0]["area_mm2"].as_f64().unwrap();
    assert!(rel(got, want) < 1e-7, "{when}: {name} is {got}, not {want}");
}

/// `fillet-ends-on-round-strips-0.70.0.sc`: later steps on edges that are one edge now. The upright
/// front meets the round in one line, which the spline face split in two: 30 mm up to where the
/// corner is, and the piece above the fillet. `Fin` is a strip 1 wide on the first and `Stub` on the
/// second. Both open as they were saved and are said to come out differently; Undo shows both on the
/// whole line. (A fillet can't be picked there: the faces meet smoothly, and 0.70.0 refused it too.)
#[test]
fn strips_on_edges_the_spline_face_split_saved_by_0_70_0_open_as_saved() {
    // The line lies `touch` above z = 29, where the fillet of radius 4 is this wide.
    let touch = 3.0 * ((1.0_f64 + 0.15 * 0.15).sqrt() - 1.0) / 0.15;
    let over_fillet = 4.0 - (16.0 - (4.0 - touch) * (4.0 - touch)).sqrt();
    let mut s = opened("fillet-ends-on-round-strips-0.70.0.sc");
    strip(&mut s, "shown as saved", "Fin", 30.0);
    strip(&mut s, "shown as saved", "Stub", over_fillet);
    let said = s.settle_recheck(true).join(" ");
    for body in ["Block", "Fin", "Stub"] {
        assert!(said.contains(&format!("{body} came out differently")), "{body}: {said}");
    }
    strip(&mut s, "kept as saved", "Fin", 30.0);
    strip(&mut s, "kept as saved", "Stub", over_fillet);
    run(&mut s, "edit.undo", json!({}));
    assert!(s.model.results.iter().all(|r| r.error.is_none()), "{:?}", s.model.results);
    strip(&mut s, "rebuilt", "Fin", 30.0 + over_fillet);
    strip(&mut s, "rebuilt", "Stub", 30.0 + over_fillet);
}

/// `round-beside-a-smaller-foot-round-0.72.0.sc` (#36931): a wall 60 x 20 x 45 with a flange 15 wide, 5
/// thick and 15 out at its top, two holes of radius 2 through the flange, a round of 4 under it and
/// one of 6 on the short upright edges at its sides. 0.72.0 ran both rounds of 6 on to the wall's
/// bottom, with no message.
///
/// By hand the part is the wall's 54000 and the flange's 1125, less 40 pi of holes, plus the round
/// under the flange, 15 x 16 (1 - pi / 4), and for each side 5 x 36 (1 - pi / 4) along the flange and
/// 11.003838 below it: the integral over y from 0 to 4 of (6 - sqrt(36 - (6 - y)^2)) (4 - sqrt(16 -
/// (4 - y)^2)). The design opens as saved, the note says it came out differently, and Undo shows the
/// rounds ending at the flange. Made afresh it is the same.
#[test]
fn rounds_that_ran_down_the_wall_below_a_flange_in_0_72_0_end_at_it_when_rebuilt() {
    let corner = 1.0 - PI / 4.0;
    let want = 54000.0 + 1125.0 - 40.0 * PI + 240.0 * corner + 2.0 * (180.0 * corner + 11.003838);
    let saved = 56030.03032997051;
    let mut s = opened("round-beside-a-smaller-foot-round-0.72.0.sc");
    assert!((volume(&mut s) - saved).abs() < 1e-6, "shown as saved: {}", volume(&mut s));
    let said = s.settle_recheck(true).join(" ");
    assert!(said.contains("came out differently"), "{said}");
    assert!((volume(&mut s) - saved).abs() < 1e-6, "kept as saved: {}", volume(&mut s));
    run(&mut s, "edit.undo", json!({}));
    assert!(s.model.results.iter().all(|r| r.error.is_none()), "{:?}", s.model.results);
    assert!((volume(&mut s) - want).abs() < 1e-3, "rebuilt: {} against {want}", volume(&mut s));

    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"corner": [-30, -20, 0], "length": 60, "width": 20, "height": 45}));
    run(&mut s, "solid.box", json!({"corner": [-7.5, -5, 40], "length": 15, "width": 20, "height": 5, "operation": "join"}));
    for x in [3.5, -3.5] {
        run(&mut s, "solid.cylinder", json!({"radius": 2, "height": 30, "base": [x, 10, 30], "operation": "cut"}));
    }
    run(&mut s, "solid.fillet", json!({"edges": [[0, 0, 40]], "radius": 4}));
    run(&mut s, "solid.fillet", json!({"edges": [[7.5, 0, 42.5], [-7.5, 0, 42.5]], "radius": 6}));
    assert!((volume(&mut s) - want).abs() < 1e-3, "made afresh: {} against {want}", volume(&mut s));
}
