use super::*;
use solidcraft_derive::json;

/// Half the block's side, its length, the bore's radius, and how far the lip reaches in and up.
const HALF: f64 = 20.0;
const LENGTH: f64 = 120.0;
const BORE: f64 = 8.0;
const LIP: f64 = 6.8;
const LIP_TOP: f64 = 3.0;

/// A block 40 x 40 x 120 with a bore of 8 along it, and a lip on the bore's +x side from `step` to 3
/// over its middle, in to 6.8 from the axis. So the bore's wall ends `step` past the line where the
/// plane x = 8 touches it.
fn block(step: f64) -> Session {
    let mut s = Session::default();
    let cuboid = |corner: [f64; 3], size: [f64; 3], operation: &str| json!({"corner": corner, "length": size[0], "width": size[1], "height": size[2], "operation": operation, "body_name": "B"});
    run(&mut s, "solid.box", cuboid([-HALF, -HALF, -LENGTH / 2.0], [2.0 * HALF, 2.0 * HALF, LENGTH], "new"));
    run(&mut s, "solid.cylinder", json!({"base": [0, 0, -LENGTH], "axis": [0, 0, 1], "radius": BORE, "height": 2.0 * LENGTH, "operation": "cut"}));
    run(&mut s, "solid.box", cuboid([LIP, step, -LENGTH / 2.0], [BORE + 1.0 - LIP, LIP_TOP - step, LENGTH], "join"));
    s
}

/// A blind hole of `radius` from the -x side at `height`, that ends at x = `end`.
fn hole(height: f64, radius: f64, end: f64) -> Value {
    json!({"base": [-HALF - 1.0, 0, height], "axis": [1, 0, 0], "radius": radius, "height": HALF + 1.0 + end, "operation": "cut"})
}

/// What two such holes take off together whose heights are `apart`, where they overlap; one hole for 0.
/// Over their width in y, their height in z there times the part's thickness along x up to `end`. The thickness jumps at the lip and bends at the bore's sides, so the sum
/// (Simpson's, over the angle round the hole) is taken between those places.
fn taken(step: f64, radius: f64, end: f64, apart: f64) -> f64 {
    let thick = |y: f64, lip: bool| {
        let bore = (BORE * BORE - y * y).max(0.0).sqrt();
        let left = HALF - bore;
        let from = if lip { LIP } else { bore };
        left + (end - from).max(0.0)
    };
    let mut places = vec![-radius];
    places.extend([-BORE, step, LIP_TOP, BORE].into_iter().filter(|y| y.abs() < radius));
    places.push(radius);
    let mut sum = 0.0;
    for piece in places.windows(2) {
        let (from, to) = ((piece[0] / radius).det_asin(), (piece[1] / radius).det_asin());
        let lip = piece[0] >= step && piece[1] <= LIP_TOP;
        let n = 20_000;
        let h = (to - from) / f64::from(n);
        for i in 0..=n {
            let t = from + h * f64::from(i);
            let weight = if i == 0 || i == n {
                1.0
            } else if i % 2 == 1 {
                4.0
            } else {
                2.0
            };
            let (y, across) = (radius * t.det_sin(), radius * t.det_cos());
            sum += weight * h / 3.0 * across * (2.0 * across + apart.min(2.0 * across)) * thick(y, lip);
        }
    }
    sum
}

/// #41309: two equal blind holes that end where they touch the bore's far wall, one near each end.
/// The first leaves an edge as long as the step, 0.0001 to 0.006, at its end. For that 0.76.0 refused
/// the second ("the result of two solids keeps faces that bound no material") in one order and built it
/// in the other.
#[test]
fn a_second_hole_is_cut_like_the_first_in_either_order() {
    for step in [0.0001, 0.0005, 0.003, 0.006] {
        for holes in [[35.0, -35.0], [-35.0, 35.0]] {
            let mut s = block(step);
            let before = volume(&mut s);
            for (done, height) in (1..).zip(holes) {
                let made = s.execute("solid.cylinder", &hole(height, 9.0, BORE));
                assert!(made.is_ok(), "step {step}, hole {done} at {height}: {made:?}");
                let (cut, want) = (before - volume(&mut s), f64::from(done) * taken(step, 9.0, BORE, 0.0));
                assert!((cut - want).abs() < 1e-3, "step {step}, {done} holes, the last at {height}: {cut} against {want}");
            }
        }
    }
}

/// The same with the second hole narrower, and with ends that pass the touch or stop short of it.
#[test]
fn holes_that_end_beside_the_touch_are_cut_in_either_order() {
    for (radius, end) in [(5.0, BORE), (9.0, BORE - 0.1), (9.0, BORE + 0.1), (9.0, BORE - 1e-5)] {
        for swapped in [false, true] {
            let mut s = block(0.003);
            let before = volume(&mut s);
            let mut holes = [hole(35.0, 9.0, BORE), hole(-35.0, radius, end)];
            if swapped {
                holes.reverse();
            }
            for one in holes {
                run(&mut s, "solid.cylinder", one);
            }
            let (cut, want) = (before - volume(&mut s), taken(0.003, 9.0, BORE, 0.0) + taken(0.003, radius, end, 0.0));
            assert!((cut - want).abs() < 1e-3, "{radius} to {end}, swapped {swapped}: {cut} against {want}");
        }
    }
}

/// The same with the second hole only 0.012 to 0.03 beside the first, so that the two overlap: 0.76.0 cut them
/// from the lower one up and refused them from the upper one down.
#[test]
fn a_hole_a_hair_beside_another_is_cut_in_either_order() {
    for apart in [0.012, 0.0175, 0.03] {
        for heights in [[0.0, apart], [apart, 0.0]] {
            let mut s = block(0.003);
            let before = volume(&mut s);
            for height in heights {
                run(&mut s, "solid.cylinder", hole(height, 9.0, BORE));
            }
            let (cut, want) = (before - volume(&mut s), taken(0.003, 9.0, BORE, apart));
            assert!((cut - want).abs() < 1e-3, "{heights:?}: {cut} against {want}");
        }
    }
}
