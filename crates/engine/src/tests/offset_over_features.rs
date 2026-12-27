use super::*;
use solidcraft_derive::json;

/// The radius of the round at the foot of the wall.
const R: f64 = 2.0;
/// The radius of the pins and holes.
const PIN: f64 = 0.4;
/// How far their middles stand from the wall before it moves: clear of the round.
const OFF: f64 = 2.45;

/// The body `name` at `x`: a block 20 x 30 x 12 with a wall 9 tall and 10 thick along its back,
/// `feature` made on the block's top in front of it (its middle at `x + 10`, [`OFF`] from the
/// wall), and the wall's foot (y -10, z 12) rounded [`R`].
fn walled(s: &mut Session, x: f64, name: &str, feature: Feature) {
    run(s, "solid.box", json!({"corner": [x, -30, 0], "length": 20, "width": 30, "height": 12, "operation": "new", "body_name": name}));
    run(s, "solid.box", json!({"corner": [x, -10, 12], "length": 20, "width": 10, "height": 9, "operation": "join"}));
    let (from, height, operation) = match feature {
        Feature::Pin(h) => (10.0, h + 2.0, "join"),
        Feature::Hole(h) => (12.0 - h, h + 1.0, "cut"),
        Feature::Through => (-1.0, 14.0, "cut"),
    };
    run(
        s,
        "solid.cylinder",
        json!({"radius": PIN, "height": height, "base": [x + 10.0, -10.0 - OFF, from], "axis": [0, 0, 1], "operation": operation}),
    );
    run(s, "solid.fillet", json!({"edges": [[x + 1.0, -10, 12]], "radius": R}));
}

/// What stands on, or is cut in, the block's top.
#[derive(Clone, Copy, Debug)]
enum Feature {
    /// A pin this tall.
    Pin(f64),
    /// A blind hole this deep.
    Hole(f64),
    /// A hole right through the block.
    Through,
}

/// The part of the round over the circle of radius [`PIN`] whose middle is `off` from the wall,
/// up to `cap` above the block's top: the round is `R - sqrt(R^2 - (R - t)^2)` high at `t` from
/// the wall (0 past `R`), over the circle's chord there, summed over its half angle.
fn under_round(off: f64, cap: f64) -> f64 {
    let n = 20_000;
    let step = PI / f64::from(n);
    (0..n)
        .map(|i| {
            let a = (f64::from(i) + 0.5) * step;
            let t = off - PIN * a.det_cos();
            let height = if t < R { R - (R * R - (R - t) * (R - t)).sqrt() } else { 0.0 };
            2.0 * PIN * PIN * a.det_sin() * a.det_sin() * height.min(cap) * step
        })
        .sum()
}

/// The block and its wall moved out by `d`, its foot rounded, and nothing on it: the wall's
/// `20 (10 + d) 9` and the round's spandrel.
fn bare(d: f64) -> f64 {
    7200.0 + 180.0 * (10.0 + d) + (1.0 - PI / 4.0) * R * R * 20.0
}

/// [`bare`] with `feature`: a pin adds what of it stands clear of the round, a hole takes its own
/// depth and its way up through the round.
fn with(feature: Feature, d: f64) -> f64 {
    let circle = PI * PIN * PIN;
    let off = OFF - d;
    bare(d)
        + match feature {
            Feature::Pin(h) => circle * h - under_round(off, h),
            Feature::Hole(h) => -circle * h - under_round(off, f64::MAX),
            Feature::Through => -circle * 12.0 - under_round(off, f64::MAX),
        }
}

/// A wall moved out until its round rolls over a pin or a hole keeps it: a tall pin and a hole
/// go right through the round, and a pin 0.3 high stands clear of it only on its far side (at 1.4:
/// where the round is lower than 0.3, from 0.946 of the wall on). Up to 0.69.0 the pins and the
/// blind holes went without a word from 1.0 on, and the through hole was refused.
#[test]
fn a_round_that_follows_a_wall_over_a_pin_or_a_hole_keeps_it() {
    for feature in [Feature::Pin(6.0), Feature::Pin(0.3), Feature::Hole(4.0), Feature::Through] {
        for d in [0.6, 1.0, 1.4, 1.8] {
            let mut s = Session::default();
            walled(&mut s, 0.0, "B", feature);
            run(&mut s, "solid.offset_face", json!({"faces": [[1, -10, 18]], "distance": d}));
            let (got, want) = (volume(&mut s), with(feature, d));
            assert!((got - want).abs() < 1e-4, "{feature:?} at {d}: {got} against {want}");
        }
    }
}

/// A pin the round covers whole (0.3 high, all of it under the round once the wall has moved 2)
/// is inside the round: nothing of it is lost, and it does not stop the move.
#[test]
fn a_low_pin_the_round_covers_whole_is_inside_it() {
    let mut s = Session::default();
    walled(&mut s, 0.0, "B", Feature::Pin(0.3));
    run(&mut s, "solid.offset_face", json!({"faces": [[1, -10, 18]], "distance": 2.0}));
    let got = volume(&mut s);
    assert!((got - bare(2.0)).abs() < 1e-5, "{got}");
}

/// A pin that ends up touching the round's edge exactly (its far side 2 from the wall) isn't
/// built yet: refused, naming it, and the part stays as it was.
#[test]
fn a_move_that_would_lose_a_pin_is_refused_and_names_it() {
    let mut s = Session::default();
    walled(&mut s, 0.0, "B", Feature::Pin(6.0));
    let before = volume(&mut s);
    let d = OFF + PIN - R;
    let e = s.execute("solid.offset_face", &json!({"faces": [[1, -10, 18]], "distance": d})).unwrap_err().to_string();
    assert!(e.contains("would remove the boss at (10.000, -12.450, 12.000)"), "{e}");
    assert!((volume(&mut s) - before).abs() < 1e-9);
}

/// A post of radius 4 (or a hole of radius 4 in a block 20 x 20) 12 tall, with two notches 1.4 wide
/// and 7 deep cut through its rim at x > 0 and at y > 0.
fn notched_rim(s: &mut Session, hole: bool) {
    let x = if hole {
        run(s, "solid.box", json!({"corner": [-10, -10, 0], "length": 20, "width": 20, "height": 12, "operation": "new", "body_name": "P"}));
        run(s, "solid.cylinder", json!({"base": [0, 0, -1], "radius": 4, "height": 14, "axis": [0, 0, 1], "operation": "cut"}));
        2.0
    } else {
        run(s, "solid.cylinder", json!({"base": [0, 0, 0], "radius": 4, "height": 12, "axis": [0, 0, 1], "operation": "new", "body_name": "P"}));
        3.0
    };
    run(s, "solid.box", json!({"corner": [x, -0.7, 5], "length": 3, "width": 1.4, "height": 10, "operation": "cut"}));
    run(s, "solid.box", json!({"corner": [-0.7, x, 5], "length": 1.4, "width": 3, "height": 10, "operation": "cut"}));
}

/// The volume of [`notched_rim`] `tall` instead of 12, the short stretch of its rim, between the
/// notches, rounded `r`. A notch's section is the integral of sqrt(16 - y^2) - 3 (post) or
/// 5 - sqrt(16 - y^2) (hole) over |y| < 0.7. At `x` from the wall the round is
/// r - sqrt(r^2 - (r - x)^2) deep, over the arc of radius p = 4 - x (post) or 4 + x (hole)
/// between the notches' walls, a quarter turn less asin(0.7 / p) at each: summed over x = r (1 - cos a).
fn notched_volume(hole: bool, tall: f64, r: f64) -> f64 {
    let under = 0.7 * (16.0f64 - 0.49).sqrt() + 16.0 * (0.7f64 / 4.0).det_asin();
    let (section, notch, side) = if hole { (400.0 - 16.0 * PI, 7.0 - under, 1.0) } else { (16.0 * PI, under - 4.2, -1.0) };
    let n = 2000;
    let step = PI / 2.0 / f64::from(n);
    let round: f64 = (0..n)
        .map(|i| {
            let a = (f64::from(i) + 0.5) * step;
            let p = 4.0 + side * r * (1.0 - a.det_cos());
            r * (1.0 - a.det_sin()) * p * (PI / 2.0 - 2.0 * (0.7 / p).det_asin()) * r * a.det_sin() * step
        })
        .sum();
    section * tall - 2.0 * notch * (tall - 5.0) - round
}

/// Two notches cut the rim of a post, or of a hole, into two stretches. A round on one of them
/// stays on that one when the top moves (#38796): the other one came out round as well.
#[test]
fn a_round_on_one_stretch_of_a_notched_rim_stays_on_that_stretch() {
    let on_short = 8.0f64.sqrt();
    for hole in [false, true] {
        for d in [-0.5, 1.0] {
            let mut s = Session::default();
            notched_rim(&mut s, hole);
            run(&mut s, "solid.fillet", json!({"edges": [[on_short, on_short, 12]], "radius": 0.3}));
            let (got, want) = (volume(&mut s), notched_volume(hole, 12.0, 0.3));
            assert!((got - want).abs() < 1e-4, "hole {hole}, before: {got} against {want}");
            let top = if hole { [7, 7, 12] } else { [0, 0, 12] };
            run(&mut s, "solid.offset_face", json!({"faces": [top], "distance": d}));
            let (got, want) = (volume(&mut s), notched_volume(hole, 12.0 + d, 0.3));
            assert!((got - want).abs() < 1e-4, "hole {hole} by {d}: {got} against {want}");
        }
    }
}

/// The part of #38796: a post whose slanted top two notches cut into two stretches, the round 0.1
/// on one of them. The ball rolled along that stretch, its points between the ball and the two
/// faces summed between the notches' walls, takes 0.02958 off; along both stretches 0.05139.
#[test]
fn a_round_on_one_stretch_of_a_slanted_notched_rim_stays_on_that_stretch() {
    let mut taken = [0.0; 2];
    for rounded in [false, true] {
        let mut s = Session::default();
        run(&mut s, "solid.cylinder", json!({"base": [0, 0, 0], "radius": 4, "height": 24, "axis": [0, 0, 1], "operation": "new", "body_name": "P"}));
        let cut = |s: &mut Session, name: &str, plane: Value, points: Value, distance: f64| {
            run(s, "sketch.create", json!({"plane": plane, "name": name}));
            run(s, "sketch.line", json!({"sketch": name, "points": points, "closed": true}));
            run(s, "solid.extrude", json!({"sketch": name, "distance": distance, "operation": "cut", "targets": ["P"]}));
        };
        let slant =
            json!({"origin": [-13.47795134975158, 8.622344658718392, 0], "x_dir": [0.5388965411698995, 0.8423719593594737, 0], "y_dir": [0, 0, 1]});
        cut(&mut s, "S", slant, json!([[-16, 8.099598611263845], [16, 15.900401388736155], [16, 51.90040138873616], [-16, 51.90040138873616]]), 32.0);
        let first = json!({"origin": [0, 0, 4.4], "x_dir": [-0.5388965411698999, -0.8423719593594734, 0], "y_dir": [0.8423719593594734, -0.5388965411698999, 0]});
        let (x, y) = (3.367519716573381, 0.7149211604164833);
        cut(&mut s, "N0", first, json!([[x, -y], [6, -y], [6, y], [x, y]]), 80.0);
        let second =
            json!({"origin": [0, 0, 4.4], "x_dir": [0.2956142688380715, 0.955307387210699, 0], "y_dir": [-0.955307387210699, 0.2956142688380715, 0]});
        let (x, y) = (3.5659964444540546, 0.6828919210801481);
        cut(&mut s, "N1", second, json!([[x, -y], [6, -y], [6, y], [x, y]]), 80.0);
        for (moved, taken) in [false, true].into_iter().zip(&mut taken) {
            if moved {
                run(&mut s, "solid.offset_face", json!({"faces": [[0, 0, 12]], "distance": -0.2}));
            } else if rounded {
                run(
                    &mut s,
                    "solid.fillet",
                    json!({"body": "P", "edges": [[2.2011289030814147, -3.339914901912863, 11.603312137063877]], "radius": 0.1}),
                );
            }
            *taken += if rounded { -volume(&mut s) } else { volume(&mut s) };
        }
    }
    for (off, when) in taken.into_iter().zip(["before", "after"]) {
        assert!((off - 0.02958).abs() < 1e-4, "{when} the move the round takes {off}");
    }
}

/// The volume, faces and edges of the only body.
fn measured(s: &mut Session) -> (f64, Value, Value) {
    let m = run(s, "inspect.measure", json!({}));
    let body = &m["bodies"][0];
    (body["volume_mm3"].as_f64().unwrap(), body["faces"].clone(), body["edges"].clone())
}

/// Twice the integral of sqrt(rad^2 - x^2) over |x| < `half`: the part of a disc between two walls.
fn between_walls(rad: f64, half: f64) -> f64 {
    2.0 * (half * (rad * rad - half * half).sqrt() + rad * rad * (half / rad).det_asin())
}

/// A post of radius 4 cut off flat at x = 3.4 and x = -3.4 from z = 5 up, its rim's +y stretch and
/// both flat walls' top edges rounded 0.5, the -y stretch sharp. The walls' rounds had cut the sharp
/// stretch's ends off, on its circle: with the rounds off it is one edge again, and stays sharp.
/// A level where the rounds are `x` in from the walls is 3.4 - x to either side, a half disc of
/// radius 4 - x at +y and one of radius 4 at -y; summed over x = r (1 - sin a), r (1 - cos a) down.
#[test]
fn a_sharp_stretch_the_rounds_beside_it_cut_short_stays_sharp() {
    let r = 0.5;
    let want = |tall: f64| {
        let level = |x: f64| (between_walls(4.0 - x, 3.4 - x) + between_walls(4.0, 3.4 - x)) / 2.0;
        let n = 2000;
        let step = PI / 2.0 / f64::from(n);
        let rounded: f64 = (0..n)
            .map(|i| {
                let a = (f64::from(i) + 0.5) * step;
                level(r * (1.0 - a.det_sin())) * r * a.det_sin() * step
            })
            .sum();
        80.0 * PI + level(0.0) * (tall - 5.0 - r) + rounded
    };
    for d in [0.5, -0.3] {
        let mut s = Session::default();
        run(&mut s, "solid.cylinder", json!({"base": [0, 0, 0], "radius": 4, "height": 12, "axis": [0, 0, 1], "operation": "new", "body_name": "P"}));
        for x in [3.4, -7.4] {
            run(&mut s, "solid.box", json!({"corner": [x, -6, 5], "length": 4, "width": 12, "height": 20, "operation": "cut"}));
        }
        run(&mut s, "solid.fillet", json!({"edges": [[0, 4, 12], [3.4, 0, 12], [-3.4, 0, 12]], "radius": r}));
        let (got, ..) = measured(&mut s);
        assert!((got - want(12.0)).abs() < 1e-5, "before: {got} against {}", want(12.0));
        run(&mut s, "solid.offset_face", json!({"faces": [[0, 0, 12]], "distance": d}));
        let (got, faces, edges) = measured(&mut s);
        assert!((got - want(12.0 + d)).abs() < 1e-5, "by {d}: {got} against {}", want(12.0 + d));
        assert_eq!((faces, edges), (json!(10), json!(22)), "by {d}");
    }
}

/// The same on a steep top (z = 30 + 1.5 x), one of the walls askew: a rail of the round passes
/// nearest an end of the sharp stretch between its own ends, though it is right across the post.
/// The walls are upright, so the top moved by d adds its outline seen from above, a disc of radius 4
/// less what lies past the walls 2.5 and `c` from its middle, times d sqrt(1 + 1.5^2).
#[test]
fn a_sharp_stretch_across_a_steep_post_is_not_the_rounds_edge() {
    let mut s = Session::default();
    run(&mut s, "solid.cylinder", json!({"base": [0, 0, 0], "radius": 4, "height": 120, "axis": [0, 0, 1], "operation": "new", "body_name": "P"}));
    run(&mut s, "sketch.create", json!({"plane": {"origin": [0, 16, 0], "x_dir": [1, 0, 0], "y_dir": [0, 0, 1]}, "name": "S"}));
    run(&mut s, "sketch.line", json!({"sketch": "S", "points": [[-16, 6], [16, 54], [16, 300], [-16, 300]], "closed": true}));
    run(&mut s, "solid.extrude", json!({"sketch": "S", "distance": 32, "operation": "cut", "targets": ["P"]}));
    run(&mut s, "solid.box", json!({"corner": [-8.5, -6, 2], "length": 6, "width": 12, "height": 200, "operation": "cut"}));
    let (from, to) = ([-0.593713134547243f64, -6.810591761509077f64], [3.793713134547243f64, 5.687213384499737f64]);
    run(&mut s, "sketch.create", json!({"plane": {"origin": [0, 0, 2], "x_dir": [1, 0, 0], "y_dir": [0, 1, 0]}, "name": "N"}));
    let askew = json!([from, [10.728854917783142, -10.78544429969805], [15.116281186877629, 1.712360846310765], to]);
    run(&mut s, "sketch.line", json!({"sketch": "N", "points": askew, "closed": true}));
    run(&mut s, "solid.extrude", json!({"sketch": "N", "distance": 200, "operation": "cut", "targets": ["P"]}));
    let edges = json!([[0, 4, 30], [1.6, -0.56168918850467, 32.4], [-2.5, 0, 26.25]]);
    run(&mut s, "solid.fillet", json!({"body": "P", "edges": edges, "radius": 0.2}));
    let (before, faces, edges) = measured(&mut s);
    run(&mut s, "solid.offset_face", json!({"faces": [[0, 0, 30]], "distance": 0.5}));
    let (after, faces_after, edges_after) = measured(&mut s);
    let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
    let c = (from[0] * dy - from[1] * dx) / (dx * dx + dy * dy).sqrt();
    let outline = (between_walls(4.0, 2.5) + between_walls(4.0, c)) / 2.0;
    let want = outline * 0.5 * (1.0f64 + 1.5 * 1.5).sqrt();
    assert!((after - before - want).abs() < 1e-5, "{before} and {after}: {} against {want}", after - before);
    assert_eq!((faces_after, edges_after), (faces, edges));
}

/// A block joined over one end of a rounded front leaves the front's top edge round up to x = 20 and
/// sharp past it. The round can't be put back to end there (it came back along the whole edge), so
/// the move is refused, says what to do, and the part stays as it was.
#[test]
fn a_round_that_ends_part_way_along_a_sharp_edge_is_refused() {
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"corner": [0, 0, 0], "length": 30, "width": 20, "height": 10, "operation": "new", "body_name": "P"}));
    run(&mut s, "solid.fillet", json!({"edges": [[15, 0, 10], [0, 10, 10]], "radius": 1}));
    run(&mut s, "solid.box", json!({"corner": [20, 0, 0], "length": 10, "width": 5, "height": 10, "operation": "join"}));
    // 20 of each edge rounded, the corner where they meet counted once: (5/3 - pi/2) of it back
    let before = 6000.0 - 40.0 * (1.0 - PI / 4.0) + 5.0 / 3.0 - PI / 2.0;
    assert!((volume(&mut s) - before).abs() < 1e-6);
    let e = s.execute("solid.offset_face", &json!({"faces": [[15, 15, 10]], "distance": 2})).unwrap_err().to_string();
    assert!(e.contains("move the face before adding the blend"), "{e}");
    assert!((volume(&mut s) - before).abs() < 1e-6);
}

/// Draft takes the rounds off and puts them back as Offset Face does: the front of a block, a slot
/// cutting its top edge into two stretches, drafted by `lean` with the left stretch and the left side's
/// edge rounded 1, keeps its right stretch sharp. The same part with that stretch, 14 long, rounded
/// as well has less by the round between two faces at 90 degrees and the lean: cot(a / 2) - (pi - a) / 2
/// per length, a the angle between them.
#[test]
fn a_drafted_front_keeps_the_stretch_beside_a_slot_sharp() {
    for lean in [5.0f64, -5.0] {
        let part = |edges: Value| {
            let mut s = Session::default();
            run(&mut s, "solid.box", json!({"corner": [0, 0, 0], "length": 30, "width": 20, "height": 10, "operation": "new", "body_name": "P"}));
            run(&mut s, "solid.box", json!({"corner": [12, -1, 5], "length": 4, "width": 6, "height": 6, "operation": "cut"}));
            run(&mut s, "solid.fillet", json!({"edges": edges, "radius": 1}));
            run(&mut s, "solid.draft", json!({"faces": [[20, 0, 3]], "neutral": "XY", "angle": format!("{lean} deg")}));
            volume(&mut s)
        };
        let one = part(json!([[6, 0, 10], [0, 10, 10]]));
        let both = part(json!([[6, 0, 10], [0, 10, 10], [23, 0, 10]]));
        let a = (90.0 + lean).to_radians();
        let want = 14.0 * ((a / 2.0).det_cos() / (a / 2.0).det_sin() - (PI - a) / 2.0);
        assert!((one - both - want).abs() < 1e-5, "{lean}: {one} less {both} against {want}");
    }
}

/// The volume of the body called `name`.
fn volume_of(s: &mut Session, name: &str) -> f64 {
    let m = run(s, "inspect.measure", json!({}));
    let body = m["bodies"].as_array().unwrap().iter().find(|b| b["name"] == name).unwrap_or_else(|| panic!("{name}: {m}"));
    body["volume_mm3"].as_f64().unwrap()
}

/// #37515: a boss of radius 1.2915 on a disc of radius 1.9644, its top edge rounded by 0.31453 and its
/// foot by 0.65187, and the ledge round it raised by 0.88. The boss is then 0.4347 high, less than the
/// foot's round. The move may be refused; it must not lose the ledge: 25.977 mm³ was left, closed
/// and with no message.
///
/// The raised disc alone, 2.2837 high, is pi 1.9644² 2.2837 = 27.685.
#[test]
fn raising_a_ledge_past_its_foot_round_never_loses_the_ledge() {
    let mut s = Session::default();
    for (command, params) in [
        (
            "solid.cylinder",
            json!({"radius": 1.9644, "height": 1.4037, "base": [0, 0, -2.2837], "axis": [0, 0, 1], "operation": "new", "body_name": "B"}),
        ),
        (
            "solid.cylinder",
            json!({"radius": 1.2915, "height": 1.3147, "base": [0, 0, -0.88], "axis": [0, 0, 1], "operation": "new", "body_name": "P0"}),
        ),
        ("solid.combine", json!({"target": "B", "tools": ["P0"], "operation": "join"})),
        ("solid.fillet", json!({"edges": [[-1.228_289_490_795_191, 0.399_095_448_235_244_73, 0.4347]], "radius": 0.314_53})),
        ("solid.fillet", json!({"edges": [[-1.228_289_490_795_191, 0.399_095_448_235_244_73, -0.88]], "radius": 0.651_87})),
    ] {
        run(&mut s, command, params);
    }
    let before = volume(&mut s);
    let moved = s.execute("solid.offset_face", &json!({"faces": [[0, -1.874_177_276_877_761_1, -0.88]], "distance": 0.88}));
    let after = volume(&mut s);
    match moved {
        Ok(_) => assert!(after > 27.685, "{after}"),
        Err(e) => assert!(rel(after, before) < 1e-9, "refused ({e}), yet {before} became {after}"),
    }
}

/// `offset-lost-pin-and-hole-0.69.0.sc`, saved by SolidCraft 0.69.0 (`solidcraft-cli run --save`):
/// "Pinned" and "Drilled" of [`walled`] with a pin 6 tall and a hole 4 deep, each wall moved out
/// by 1, saved with no error as [`bare`], the pin gone and the hole filled. Opened, both are
/// shown as saved; the rebuild says both came out differently and keeps the saved ones. Undo
/// shows the rebuild, with the pin and the hole.
#[test]
fn offsets_0_69_0_lost_a_pin_and_a_hole_to_say_so_when_opened() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/tests/fixtures/offset-lost-pin-and-hole-0.69.0.sc");
    let mut s = Session { open_stale: Some(Box::new(|_| panic!("nothing view-only is shown"))), ..Session::default() };
    run(&mut s, "doc.open", json!({"path": path}));
    for name in ["Pinned", "Drilled"] {
        let got = volume_of(&mut s, name);
        assert!((got - bare(1.0)).abs() < 1e-5, "{name} as saved: {got}");
    }
    let said = s.settle_recheck(true).join(" ");
    assert!(said.contains("Pinned") && said.contains("Drilled") && said.contains("came out differently"), "{said}");
    for name in ["Pinned", "Drilled"] {
        let got = volume_of(&mut s, name);
        assert!((got - bare(1.0)).abs() < 1e-5, "{name} kept: {got}");
    }
    run(&mut s, "edit.undo", json!({}));
    for (name, feature) in [("Pinned", Feature::Pin(6.0)), ("Drilled", Feature::Hole(4.0))] {
        let got = volume_of(&mut s, name);
        assert!((got - with(feature, 1.0)).abs() < 1e-4, "{name} rebuilt: {got}");
    }
}

/// #37977: a tube in front of a wall, inside the width of the 6 mm fillet at the wall's foot, is
/// kept: its outside trims the fillet and its bore stays open. 0.70.0 refused it.
///
/// The floor and the wall are 45 x 40 x 5 + 5 x 40 x 20 = 13000, the fillet adds
/// (1 - pi/4) 36 x 40 = 309.027, the bore takes 0.64 pi x 5 = 10.053 of the floor, and the tube
/// 12 tall adds (2.25 - 0.64) pi x 12 = 60.696, less what of the fillet stands over its whole foot,
/// 6.208 ([`under_foot`]): 13353.461.
#[test]
fn a_fillet_at_a_walls_foot_keeps_a_tube_within_its_width() {
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"corner": [-5, -20, -5], "length": 45, "width": 40, "height": 5, "body_name": "A"}));
    run(&mut s, "solid.box", json!({"corner": [-5, -20, 0], "length": 5, "width": 40, "height": 20, "operation": "join", "targets": ["A"]}));
    run(&mut s, "solid.cylinder", json!({"base": [3, 0, 0], "axis": "Z", "radius": 1.5, "height": 12, "operation": "join", "targets": ["A"]}));
    run(&mut s, "solid.cylinder", json!({"base": [3, 0, -8], "axis": "Z", "radius": 0.8, "height": 21, "operation": "cut", "targets": ["A"]}));
    run(&mut s, "solid.fillet", json!({"edges": [[0, 15, 0]], "radius": 6}));
    let want = 13_000.0 + (1.0 - PI / 4.0) * 1_440.0 - 0.64 * PI * 5.0 + 1.61 * PI * 12.0 - under_foot(1.5);
    assert!((want - 13_353.461).abs() < 1e-3, "{want}");
    let got = volume(&mut s);
    assert!((got - want).abs() < 1e-4, "{got} against {want}");
}

/// #37977: a chamfer at a wall's foot keeps what stands beside a tube in its width. A chamfer of `c`
/// is `c - x` high at `x` from the wall, so over a foot that lies all within it the mean height is
/// the one at the foot's middle.
///
/// Chamfer 6 on the part of the test above, its tube 12 tall at 3: 13000 + 18 x 40, the tube's
/// 1.61 pi (12 - 3), less its bore's 0.64 pi (5 + 3): 13749.437. A pin of radius 1.5, 12 tall, at
/// 3 adds 2.25 pi (12 - 3): 13813.054. A blind hole of radius 1, 3 deep, at 3 takes pi (3 + 3):
/// 13730.587.
///
/// Chamfer 7.46 on a floor 55 x 40 x 5 and a wall 15 x 40 x 20: 23000 + 7.46^2 / 2 x 40 = 24113.032.
/// A tube of 1.58 and 1.011, 11.44 tall, at 3.17 (4.29 high there) adds
/// (1.58^2 - 1.011^2) pi (11.44 - 4.29) and takes 1.011^2 pi (5 + 4.29): 24116.317. A square boss of
/// 0.82, 6.16 tall, its middle at 6.11 (1.35 high there) adds 0.82^2 (6.16 - 1.35): 24119.551.
#[test]
fn a_chamfer_at_a_walls_foot_keeps_what_stands_beside_a_tube() {
    let round = |base: [f64; 3], radius: f64, height: f64| json!({"base": base, "axis": "Z", "radius": radius, "height": height});
    let square = json!({"corner": [5.7, 7.94, 0], "length": 0.82, "width": 0.82, "height": 6.16});
    let six = 13_720.0 + 1.61 * PI * 9.0 - 0.64 * PI * 8.0;
    let bored = 1.011 * 1.011;
    let wide = 23_000.0 + 7.46 * 7.46 * 20.0 + (1.58 * 1.58 - bored) * PI * 7.15 - bored * PI * 9.29;
    for (what, back, tube, beside, chamfer, want, known) in [
        (
            "pin",
            5.0,
            [3.0, 0.0, 1.5, 0.8, 12.0],
            ("solid.cylinder", round([3.0, 10.0, 0.0], 1.5, 12.0), "join"),
            6.0,
            six + 2.25 * PI * 9.0,
            13_813.054,
        ),
        (
            "blind hole",
            5.0,
            [3.0, 0.0, 1.5, 0.8, 12.0],
            ("solid.cylinder", round([3.0, 10.0, -3.0], 1.0, 5.0), "cut"),
            6.0,
            six - PI * 6.0,
            13_730.587,
        ),
        ("square boss", 15.0, [3.17, -6.87, 1.58, 1.011, 11.44], ("solid.box", square, "join"), 7.46, wide + 0.82 * 0.82 * 4.81, 24_119.551),
    ] {
        assert!((want - known).abs() < 1e-3, "{what}: {want}");
        let mut s = Session::default();
        run(&mut s, "solid.box", json!({"corner": [-back, -20, -5], "length": 40.0 + back, "width": 40, "height": 5, "body_name": "A"}));
        run(
            &mut s,
            "solid.box",
            json!({"corner": [-back, -20, 0], "length": back, "width": 40, "height": 20, "operation": "join", "targets": ["A"]}),
        );
        let [x, y, outside, bore, height] = tube;
        let (command, shape, operation) = beside;
        for (command, mut params, operation) in [
            ("solid.cylinder", round([x, y, 0.0], outside, height), "join"),
            (command, shape, operation),
            ("solid.cylinder", round([x, y, -8.0], bore, 34.0), "cut"),
        ] {
            params["operation"] = json!(operation);
            params["targets"] = json!(["A"]);
            run(&mut s, command, params);
        }
        run(&mut s, "solid.chamfer", json!({"edges": [[0, 19.5, 0]], "distance": chamfer}));
        let got = volume(&mut s);
        assert!((got - want).abs() < 1e-4, "{what}: {got} against {want}");
    }
}

/// What of a 6 mm fillet at a wall's foot stands over a circle of radius `r` whose middle is 3 from
/// the wall: `6 - sqrt(36 - (6 - x)^2)` high at `x` from it, over the circle's chord there, summed
/// over its half angle.
fn under_foot(r: f64) -> f64 {
    let n = 20_000;
    let step = PI / f64::from(n);
    (0..n)
        .map(|i| {
            let a = (f64::from(i) + 0.5) * step;
            let in_from_rail = 3.0 + r * a.det_cos();
            let height = 6.0 - (36.0 - in_from_rail * in_from_rail).sqrt();
            2.0 * r * r * a.det_sin() * a.det_sin() * height * step
        })
        .sum()
}

/// `fillet-over-a-low-tube-0.69.0.sc`, saved by SolidCraft 0.69.0 (`solidcraft-cli run --save`): the
/// part of the test above with its tube only 0.15 tall, lower than the fillet all over it (0.19 at
/// its far side). 0.69.0 left a pit in the fillet over the whole tube, down to the tube's top, with
/// no message: 13293.525, which is 13309.027 less the bore in the floor and the tube
/// (0.64 pi x 5.15 = 10.355 and what of the fillet stands over the foot's 2.25 pi circle past 0.15,
/// 5.147). The tube is inside the fillet, and only its bore goes on up through it:
/// 13309.027 - 10.053 - 1.658 = 13297.316. Opened, the part is shown as saved; the rebuild says that
/// it came out differently, and Undo shows it.
#[test]
fn a_fillet_0_69_0_left_open_over_a_low_tube_closes_when_opened() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/tests/fixtures/fillet-over-a-low-tube-0.69.0.sc");
    let mut s = Session { open_stale: Some(Box::new(|_| panic!("nothing view-only is shown"))), ..Session::default() };
    run(&mut s, "doc.open", json!({"path": path}));
    let filled = 13_000.0 + (1.0 - PI / 4.0) * 1_440.0;
    // a pit down to the tube's top, and its bore: never the part's volume
    let saved = filled - (under_foot(1.5) - 0.15 * 2.25 * PI) - 0.64 * PI * 5.15;
    assert!((volume(&mut s) - saved).abs() < 1e-4, "shown as saved: {} against {saved}", volume(&mut s));
    let said = s.settle_recheck(true).join(" ");
    assert!(said.contains("A came out differently"), "{said}");
    assert!((volume(&mut s) - saved).abs() < 1e-4, "kept as saved: {}", volume(&mut s));
    run(&mut s, "edit.undo", json!({}));
    assert!(s.model.results.iter().all(|r| r.error.is_none()), "{:?}", s.model.results);
    let want = filled - 0.64 * PI * 5.0 - under_foot(0.8);
    assert!((volume(&mut s) - want).abs() < 1e-4, "rebuilt: {} against {want}", volume(&mut s));
}

/// `fillet-over-a-bored-boss-0.70.0.sc`, saved by SolidCraft 0.70.0 (`solidcraft-cli run --save`):
/// two parts as above, the boss 0.15 tall with a hole of radius 0.8 that isn't drilled through: from
/// 0.05 up in the boss ("Blind"), and from 2 down in the floor ("Floor"). 0.70.0 filled the first
/// hole and left a pit in the fillet over the whole boss of the second, with no message. Now both
/// holes go on up through the fillet (#38840). Opened, both parts are shown as saved; the rebuild
/// says that they came out differently and keeps them, and Undo shows it.
#[test]
fn fillets_0_70_0_made_over_a_bored_boss_say_so_when_opened() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/tests/fixtures/fillet-over-a-bored-boss-0.70.0.sc");
    let mut s = Session { open_stale: Some(Box::new(|_| panic!("nothing view-only is shown"))), ..Session::default() };
    run(&mut s, "doc.open", json!({"path": path}));
    let filled = 13_000.0 + (1.0 - PI / 4.0) * 1_440.0;
    let bore = 0.64 * PI;
    let saved = [("Blind", filled), ("Floor", filled - (under_foot(1.5) - 0.15 * 2.25 * PI) - bore * 2.15)];
    for (name, want) in saved {
        let got = volume_of(&mut s, name);
        assert!((got - want).abs() < 1e-4, "{name} as saved: {got} against {want}");
    }
    let said = s.settle_recheck(true).join(" ");
    assert!(said.contains("Blind") && said.contains("Floor") && said.contains("came out differently"), "{said}");
    for (name, want) in saved {
        let got = volume_of(&mut s, name);
        assert!((got - want).abs() < 1e-4, "{name} kept: {got} against {want}");
    }
    run(&mut s, "edit.undo", json!({}));
    assert!(s.model.results.iter().all(|r| r.error.is_none()), "{:?}", s.model.results);
    for (name, want) in [("Blind", filled - (under_foot(0.8) - 0.05 * bore)), ("Floor", filled - 2.0 * bore - under_foot(0.8))] {
        let got = volume_of(&mut s, name);
        assert!((got - want).abs() < 1e-4, "{name} rebuilt: {got} against {want}");
    }
}

/// A round of 5 at a wall's foot covers a tube 0.4 high, 2 from the wall, whose hole of radius 0.25
/// ends 0.2 below the floor. A slot 14.5 to 17 from the edge crosses the round's far side, so the
/// round is made with the floor carried on across it. The hole stays open up to the round
/// (#39830): against the same part without the tube, which is the round alone, the hole takes its
/// `0.2 pi 0.25^2` below the floor and the round over its circle. The hole used to be filled above
/// the floor and left as a closed space under it.
#[test]
fn a_round_run_past_a_slot_keeps_a_shallow_hole_in_the_tube_it_covers_open() {
    const TUBE: f64 = 0.25;
    let mut volume = [0.0; 2];
    for (tube, volume) in [false, true].into_iter().zip(&mut volume) {
        let mut s = Session::default();
        run(&mut s, "solid.box", json!({"corner": [0, -30, 0], "length": 40, "width": 30, "height": 10, "body_name": "P"}));
        run(&mut s, "solid.box", json!({"corner": [0, -10, 10], "length": 40, "width": 10, "height": 12, "operation": "join"}));
        if tube {
            run(&mut s, "solid.cylinder", json!({"base": [10, -12, 9], "axis": "Z", "radius": 0.5, "height": 1.4, "operation": "join"}));
            run(&mut s, "solid.cylinder", json!({"base": [10, -12, 9.8], "axis": "Z", "radius": TUBE, "height": 30, "operation": "cut"}));
        }
        run(&mut s, "solid.box", json!({"corner": [24, -17, 6], "length": 3, "width": 2.5, "height": 40, "operation": "cut"}));
        run(&mut s, "solid.fillet", json!({"edges": [[3, -10, 10]], "radius": 5}));
        *volume = volume_of(&mut s, "P");
    }
    let n = 20_000;
    let step = PI / f64::from(n);
    // the round's height over the circle's chord 2 - 0.25 cos a from the wall, over the half angle
    let over: f64 = (0..n)
        .map(|i| {
            let a = (f64::from(i) + 0.5) * step;
            let t = 2.0 - TUBE * a.det_cos();
            2.0 * TUBE * TUBE * a.det_sin() * a.det_sin() * (5.0 - (25.0 - (5.0 - t) * (5.0 - t)).sqrt()) * step
        })
        .sum();
    let [bare, open] = volume;
    let want = bare - 0.2 * PI * TUBE * TUBE - over;
    assert!((open - want).abs() < 1e-5, "{open} against {want}");
}

/// A round of 2.943 where a wall leans back from a floor 1.394 wide, too narrow for it, over a boss
/// 0.0271 high with a hole down through it. On the first face the kernel carries on, the round
/// would fill the hole. It is refused by naming the hole, never made on another face instead: that
/// one ends elsewhere and came out 0.0732 larger than the same round with the boss and the hole made
/// after it, with no message (#38840).
#[test]
fn a_round_refused_for_a_hole_is_not_made_on_another_face_instead() {
    let mut s = Session::default();
    run(&mut s, "sketch.create", json!({"plane": {"origin": [0, 20, 0], "x_dir": [1, 0, 0], "y_dir": [0, 0, 1]}, "name": "S"}));
    let outline = json!([[-15, -5], [1.394, -5], [1.394, 0], [0, 0], [-2.0876, 2.8137], [-15, 2.8137]]);
    run(&mut s, "sketch.line", json!({"points": outline, "closed": true}));
    run(&mut s, "solid.extrude", json!({"sketch": "S", "distance": 40, "body_name": "A"}));
    run(
        &mut s,
        "solid.cylinder",
        json!({"base": [0.588, 0, -1], "axis": "Z", "radius": 0.506, "height": 1.0271, "operation": "join", "targets": ["A"]}),
    );
    run(
        &mut s,
        "solid.cylinder",
        json!({"base": [0.588, 0, -2.205], "axis": "Z", "radius": 0.29, "height": 62.205, "operation": "cut", "targets": ["A"]}),
    );
    let e = s.execute("solid.fillet", &json!({"edges": [[0, 17, 0]], "radius": 2.943})).unwrap_err().to_string();
    assert!(e.contains("would remove the hole inside its band at (0.588, 0.000, 0.000)"), "{e}");
}

/// A wall leaning over a floor, with a low boss at its foot: the sizes [`chamfered_boss`] takes.
#[derive(Clone, Copy)]
struct UnderAChamfer {
    /// The wall's height, how far it leans out over it, and the part's length.
    wall: [f64; 3],
    /// How far the boss's middle is from the wall's foot, its radius and its height.
    boss: [f64; 3],
    /// The hole's radius, and where it starts over the floor.
    hole: [f64; 2],
}

/// The part of `p`, its wall's foot chamfered by `size` before the boss and its hole are made, or
/// after: its volume, or what the chamfer is refused with. A `size` with a radius is a round's. `pin`: a
/// solid boss as high as the bored one beside it.
fn chamfered_boss(p: UnderAChamfer, size: &Value, first: bool, pin: bool) -> std::result::Result<f64, String> {
    let ([height, lean, length], [off, radius, tall], [bore, from]) = (p.wall, p.boss, p.hole);
    let mut s = Session::default();
    run(&mut s, "sketch.create", json!({"plane": "YZ", "name": "S"}));
    let outline = json!([[-20, 0], [0, 0], [0, 10.0 + height], [-10.0 - lean, 10.0 + height], [-10, 10], [-20, 10]]);
    run(&mut s, "sketch.line", json!({"points": outline, "closed": true}));
    run(&mut s, "solid.extrude", json!({"sketch": "S", "distance": length, "body_name": "B"}));
    let blend = if size.get("radius").is_some() { "solid.fillet" } else { "solid.chamfer" };
    let mut size = size.clone();
    size["edges"] = json!([[1, -10, 10]]);
    if first {
        run(&mut s, blend, size.clone());
    }
    let round = |x: f64, z: f64, radius: f64, height: f64, operation: &str| json!({"base": [x, -10.0 - off, z], "axis": "Z", "radius": radius, "height": height, "operation": operation});
    if pin {
        run(&mut s, "solid.cylinder", round(length / 4.0, 9.0, radius, 1.0 + tall, "join"));
    }
    run(&mut s, "solid.cylinder", round(length / 2.0, 9.0, radius, 1.0 + tall, "join"));
    run(&mut s, "solid.cylinder", round(length / 2.0, 10.0 + from, bore, 50.0, "cut"));
    if !first {
        s.execute(blend, &size).map_err(|e| e.to_string())?;
    }
    Ok(volume_of(&mut s, "B"))
}

/// #41303: a chamfer over a low boss with a blind hole covers the boss, and the hole goes on up
/// through it, as when the chamfer is made first and the boss and its hole after it. The hole was
/// filled, with no message, by one distance, by two, and by a distance and an angle, under a leaning
/// wall and an upright one. The issue's part, the larger one from its comment with the hole in two
/// places, and a hole that ends in the floor. A boss that stands partly out of the chamfer comes out
/// the same way; by one distance, 0.1612 too much before, the chamfer may be refused and names the hole.
///
/// The issue's chamfer of 3 along both sides is `(3 - x) c / (1 - s)` high at `x` from the foot, `s`
/// and `c` the sine and cosine of the lean (1 in 10): 2.652 over the hole's axis, so the hole takes
/// `0.04 pi (2.652 - 0.5)`.
#[test]
fn a_chamfer_over_a_low_boss_leaves_its_blind_hole_open() {
    let small = UnderAChamfer { wall: [10.0, 1.0, 20.0], boss: [0.6, 0.4, 1.0], hole: [0.2, 0.5] };
    let large = UnderAChamfer { wall: [16.0, 2.0, 60.0], boss: [1.3, 1.0, 1.2], hole: [0.5, 0.6] };
    let equal = json!({"distance": 3});
    let n = 1.01_f64.sqrt();
    let column = 0.04 * PI * (2.4 * (1.0 / n) / (1.0 - 0.1 / n) - 0.5);
    let filled = 6_189.050_692;
    let got = chamfered_boss(small, &equal, false, false).unwrap();
    assert!((got - (filled - column)).abs() < 1e-5, "{got} against {}", filled - column);

    for (what, part, d) in [
        ("the issue's", small, 3.0),
        ("an upright wall", UnderAChamfer { wall: [10.0, 0.0, 20.0], ..small }, 3.0),
        ("a hole that ends in the floor", UnderAChamfer { hole: [0.2, -2.0], ..small }, 3.0),
        ("the comment's", large, 4.0),
        ("the comment's further out", UnderAChamfer { boss: [1.6, 1.0, 1.2], ..large }, 4.0),
    ] {
        for size in [json!({"distance": d}), json!({"distance": d, "distance2": 0.8 * d}), json!({"distance": d, "angle": "40 deg"})] {
            let want = chamfered_boss(part, &size, true, false).unwrap();
            let got = chamfered_boss(part, &size, false, false).unwrap_or_else(|e| panic!("{what}, {size}: {e}"));
            assert!((got - want).abs() < 1e-5, "{what}, {size}: {got} against {want}");
        }
    }
    let partly_out = UnderAChamfer { boss: [1.2, 0.4, 1.9], ..small };
    for (size, may_refuse) in [(equal, true), (json!({"distance": 3, "distance2": 2.4}), false), (json!({"distance": 3, "angle": "40 deg"}), false)] {
        let want = chamfered_boss(partly_out, &size, true, false).unwrap();
        match chamfered_boss(partly_out, &size, false, false) {
            Ok(got) => assert!((got - want).abs() < 1e-5, "a boss partly out, {size}: {got} against {want}"),
            Err(e) => assert!(may_refuse && e.contains("the chamfer would remove the hole"), "a boss partly out, {size}: {e}"),
        }
    }
}

/// #41303: a blind hole in a boss under a wall that leans over it, drilled up through that wall, the hole's
/// rim on the wall inside the blend's band, or the boss running into the wall. The blend is built as when
/// it is made first, or refused, never another part with no message. Built on the wall carried on past its
/// foot, it was kept square to the wall, not along the hole: 1.9868, 2.1982 and -0.4661 off in the first
/// three, which 0.73.0 refused, 3.6791 and -0.2933 in the next two. In the last three the boss runs into
/// the wall and the blend closed its hole whole, 2.2752, 9.5383 and 3.2450 too much.
///
/// The first part by hand, material over the floor column by column: 13621.79207.
#[test]
fn a_blend_beside_a_hole_that_runs_up_through_a_leaning_wall_is_right_or_refused() {
    let part = |wall: [f64; 3], boss: [f64; 3], hole: [f64; 2]| UnderAChamfer { wall, boss, hole };
    let first = part([19.29, 6.385, 29.5], [1.418, 1.214, 0.617], [0.95, 0.0]);
    let by_hand = chamfered_boss(first, &json!({"distance": 4.915, "angle": "44.7 deg"}), true, false).unwrap();
    assert!((by_hand - 13_621.792_07).abs() < 2e-5, "{by_hand}");
    for (part, size, pin) in [
        (first, json!({"distance": 4.915, "angle": "44.7 deg"}), false),
        (part([10.72, 2.824, 20.8], [1.148, 0.808, 1.41], [0.581, 0.1078]), json!({"distance": 3.462, "angle": "52 deg"}), true),
        (part([10.41, 3.616, 27.3], [1.042, 0.461, 1.861], [0.117, 0.0]), json!({"distance": 4.546, "distance2": 7.001}), false),
        (part([8.23, 1.368, 32.7], [1.426, 1.292, 3.665], [0.556, 1.7674]), json!({"distance": 5.448, "distance2": 6.864}), false),
        (part([8.35, 2.213, 21.9], [0.708, 0.32, 0.827], [0.196, 0.6]), json!({"distance": 3.651}), false),
        (part([11.75, 1.741, 38.6], [1.182, 0.824, 3.713], [0.388, 0.0]), json!({"distance": 6.432, "angle": "42.5 deg"}), false),
        (part([17.75, 4.061, 39.4], [2.085, 1.737, 2.347], [0.608, -2.6]), json!({"distance": 6.559}), true),
        (part([25.38, 3.22, 46.3], [1.597, 1.479, 1.931], [0.4, -1.5555]), json!({"radius": 7.721}), true),
        // the hole breaks through the wall's top end
        (part([6.867, 2.273, 29.5], [1.418, 1.214, 0.617], [0.95, 0.0]), json!({"distance": 4.915, "angle": "44.7 deg"}), false),
        (part([5.011, 1.3198, 19.3], [1.074, 0.374, 0.516], [0.273, 0.0]), json!({"distance": 3.212}), false),
    ] {
        let want = chamfered_boss(part, &size, true, pin).unwrap();
        if let Ok(got) = chamfered_boss(part, &size, false, pin) {
            assert!((got - want).abs() < 2e-5, "{size}: {got} against {want}");
        }
    }
}

/// #41303: a hole at an angle to the floor that the blend does not cover changes nothing about it, on a
/// floor too narrow at one end for the blend, where it is built on the floor carried on. The hole leans
/// towards the wall with its mouth outside the band, so that its own line meets the blend above the floor;
/// or it is far off, and an upright boss stands in the band. By hand, a chamfer of 3 adds 180 less what
/// lies past the floor's slanted end, `u` from 3 to 0 for the first 5 mm of the length: 5/6.
#[test]
fn a_hole_at_an_angle_beside_a_blend_leaves_it_as_it_is() {
    let built = |blend: &str, size: &Value, features: &[Value], first: bool| {
        let mut s = Session::default();
        run(&mut s, "sketch.create", json!({"plane": "XY", "name": "S"}));
        run(&mut s, "sketch.line", json!({"points": [[0, 0], [40, 0], [40, 10], [0, 2]], "closed": true}));
        run(&mut s, "sketch.finish", json!({}));
        run(&mut s, "solid.extrude", json!({"sketch": "S", "distance": -10, "body_name": "B"}));
        run(&mut s, "solid.box", json!({"corner": [0, -10, -10], "length": 40, "width": 10, "height": 30, "operation": "join"}));
        if first {
            run(&mut s, blend, size.clone());
        }
        for f in features {
            run(&mut s, "solid.cylinder", f.clone());
        }
        let before = volume_of(&mut s, "B");
        if !first {
            run(&mut s, blend, size.clone());
        }
        (before, volume_of(&mut s, "B"))
    };
    let leaning = json!({"base": [30, 3.502_669_744_853, 0.447_750_607_697], "axis": [0, 0.841_470_984_808, -0.540_302_305_868], "radius": 0.5, "height": 8, "operation": "cut"});
    let boss = json!({"base": [27, 2.4, -1], "axis": "Z", "radius": 0.8, "height": 12, "operation": "join"});
    let far = json!({"base": [37.221_378_473_471, 7, 0.323_588_017_443], "axis": [-0.564_642_473_395, 0, -0.825_335_614_91], "radius": 0.5, "height": 6, "operation": "cut"});
    let edge = json!([[20, 0, 0]]);
    for (blend, size) in [("solid.chamfer", json!({"distance": 3, "edges": edge})), ("solid.fillet", json!({"radius": 3, "edges": edge}))] {
        for features in [&[leaning.clone()][..], &[boss.clone(), far.clone()][..]] {
            let (_, want) = built(blend, &size, features, true);
            let (before, got) = built(blend, &size, features, false);
            assert!((got - want).abs() < 1e-5, "{blend}, {features:?}: {got} against {want}");
            if blend == "solid.chamfer" && features.len() == 1 {
                assert!((got - before - (180.0 - 5.0 / 6.0)).abs() < 1e-5, "{}", got - before);
            }
        }
    }
}

/// #41303: a solid boss beside the bored one is covered too, with no empty space over it, or the
/// chamfer is refused and names the bored boss or its hole.
#[test]
fn a_chamfer_over_a_bored_boss_never_leaves_the_solid_one_beside_it_open() {
    let part = UnderAChamfer { wall: [10.0, 1.0, 20.0], boss: [1.2, 0.4, 1.0], hole: [0.2, 0.5] };
    let size = json!({"distance": 3});
    let want = chamfered_boss(part, &size, true, true).unwrap();
    match chamfered_boss(part, &size, false, true) {
        Ok(got) => assert!((got - want).abs() < 1e-5, "{got} against {want}"),
        Err(e) => assert!(e.contains("the chamfer would remove the"), "{e}"),
    }
}

/// `chamfer-over-a-bored-boss-0.73.0.sc`, saved by SolidCraft 0.73.0 (`solidcraft-cli run --save`):
/// the issue's part of the test above, its hole filled by the chamfer. It opens as saved, says that
/// it came out differently, and Undo shows the open hole.
#[test]
fn a_chamfer_0_73_0_filled_a_boss_s_hole_with_says_so_when_opened() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/tests/fixtures/chamfer-over-a-bored-boss-0.73.0.sc");
    let mut s = Session { open_stale: Some(Box::new(|_| panic!("nothing view-only is shown"))), ..Session::default() };
    run(&mut s, "doc.open", json!({"path": path}));
    let saved = volume_of(&mut s, "B");
    assert!((saved - 6_189.050_692).abs() < 1e-5, "{saved}");
    let said = s.settle_recheck(true).join(" ");
    assert!(said.contains("came out differently"), "{said}");
    let kept = volume_of(&mut s, "B");
    assert!((kept - saved).abs() < 1e-5, "{kept}");
    run(&mut s, "edit.undo", json!({}));
    assert!(s.model.results.iter().all(|r| r.error.is_none()), "{:?}", s.model.results);
    let open = volume_of(&mut s, "B");
    assert!((open - 6_188.780_268).abs() < 1e-5, "{open}");
}

/// #41303 beside #41690: a leaning boss with a hole through it and the part, on a low step whose top edge is
/// chamfered wider than its wall is high. The hole stays open and the boss goes on along its own lean, down
/// to the chamfer. In one more part the same chamfer also covers a bored boss at the foot of the wall behind
/// the step, whose hole goes on up through it. 0.75.0 stood the leaning boss on an upright post and filled
/// the other's hole, with no message: 0.0053 too little, and 0.0952 too much for the two.
///
/// By hand: the chamfer of 2 keeps the step's foot, 1 below its edge, so it takes 1 x 20 off 6400 and its face is
/// `(y - 8) / 2` under the step's top at `y`. The boss's axis goes through the top at y 8.4 and gains 0.28
/// in `y` over 0.96 down: it meets that face `0.4 / (2 x 0.96 - 0.28)` further along. An oblique cylinder
/// between two planes is its cross-section times its axis between them, so the boss adds `0.04 pi` times
/// that and the 3 it stands out, and its hole takes `0.01 pi` times those 3 and the 11 / 0.96 down to the
/// part's underside. At the wall's foot the chamfer adds 2 x 20 to the 8200, 1.1 high over the other hole's axis,
/// which starts 0.3 up: `0.04 pi 0.8` stays open.
#[test]
fn a_leaning_boss_with_a_hole_through_it_goes_on_along_its_lean_under_a_wide_chamfer() {
    let along = |t: f64| [10.0, 8.4 - 0.28 * t, 11.0 + 0.96 * t];
    let axis = [0.0, -0.28, 0.96];
    let boss = 0.04 * PI * (3.0 + 0.4 / (2.0 * 0.96 - 0.28)) - 0.01 * PI * (3.0 + 11.0 / 0.96);
    let parts = [("the step alone", false, 6_380.0 + boss), ("a wall behind it", true, 8_220.0 + boss - 0.04 * PI * 0.8)];
    for (what, wall, want) in parts {
        let mut s = Session::default();
        run(&mut s, "sketch.create", json!({"plane": "YZ", "name": "S"}));
        let mut outline = vec![[-10, 0], [20, 0], [20, 10], [10, 10], [10, 11]];
        outline.extend(if wall { vec![[0, 11], [0, 20], [-10, 20]] } else { vec![[-10, 11]] });
        run(&mut s, "sketch.line", json!({"points": outline, "closed": true}));
        run(&mut s, "solid.extrude", json!({"sketch": "S", "distance": 20, "body_name": "B"}));
        run(&mut s, "solid.cylinder", json!({"base": along(-1.0), "axis": axis, "radius": 0.2, "height": 4, "operation": "join"}));
        run(&mut s, "solid.cylinder", json!({"base": along(-14.0), "axis": axis, "radius": 0.1, "height": 21, "operation": "cut"}));
        let mut edges = vec![[1, 10, 11]];
        if wall {
            run(&mut s, "solid.cylinder", json!({"base": [5, 0.9, 10], "axis": "Z", "radius": 0.4, "height": 1.6, "operation": "join"}));
            run(&mut s, "solid.cylinder", json!({"base": [5, 0.9, 11.3], "axis": "Z", "radius": 0.2, "height": 5, "operation": "cut"}));
            edges.push([1, 0, 11]);
        }
        run(&mut s, "solid.chamfer", json!({"edges": edges, "distance": 2, "overflow": "keep_edges"}));
        let got = volume_of(&mut s, "B");
        assert!((got - want).abs() < 1e-5, "{what}: {got} against {want}");
    }
}

/// The same pins and holes beside the bend of a sheet 3 thick and 20 wide: its upright leg's inner
/// face moves in, and the bend's inner round [`R`] rolls over them. The leg gains `17 x 20 d`,
/// the round over the pin or in the hole as in [`with`], and the outer round of 5 stays.
#[test]
fn a_bend_that_follows_its_leg_over_a_pin_or_a_hole_keeps_it() {
    let circle = PI * PIN * PIN;
    let sheet = 20.0 * (15.0 * 3.0 + 25.0 * 3.0 + PI * (25.0 - R * R) / 4.0);
    for feature in [Feature::Pin(6.0), Feature::Pin(0.3), Feature::Hole(2.0), Feature::Through] {
        for d in [-0.6, 0.6, 1.0, 1.4, 1.8] {
            let mut s = Session::default();
            run(&mut s, "sketch.create", json!({"plane": "XZ", "name": "S"}));
            let at = |r: f64| 5.0 - r * 0.5_f64.sqrt();
            // The plane's second axis points down.
            run(&mut s, "sketch.line", json!({"points": [[0, -5], [0, -20], [3, -20], [3, -5]]}));
            run(&mut s, "sketch.arc.three_point", json!({"start": [3, -5], "through": [at(R), -at(R)], "end": [5, -3]}));
            run(&mut s, "sketch.line", json!({"points": [[5, -3], [30, -3], [30, 0], [5, 0]]}));
            run(&mut s, "sketch.arc.three_point", json!({"start": [5, 0], "through": [at(5.0), -at(5.0)], "end": [0, -5]}));
            run(&mut s, "sketch.finish", json!({}));
            run(&mut s, "solid.extrude", json!({"sketch": "S", "distance": 20, "body_name": "B"}));
            let (from, height, operation, adds) = match feature {
                Feature::Pin(h) => (2.0, h + 1.0, "join", circle * h - under_round(OFF - d, h)),
                Feature::Hole(h) => (3.0 - h, h + 1.0, "cut", -circle * h - under_round(OFF - d, f64::MAX)),
                Feature::Through => (-1.0, 5.0, "cut", -circle * 3.0 - under_round(OFF - d, f64::MAX)),
            };
            let cylinder = json!({"radius": PIN, "height": height, "base": [3.0 + OFF, 10, from], "axis": [0, 0, 1], "operation": operation});
            run(&mut s, "solid.cylinder", cylinder);
            run(&mut s, "solid.offset_face", json!({"faces": [[3, 5, 15]], "distance": d}));
            let (got, want) = (volume(&mut s), sheet + 340.0 * d + adds);
            assert!((got - want).abs() < 1e-4, "{feature:?} at {d}: {got} against {want}");
        }
    }
}

/// A boss whose sharp sides the moved edge crosses keeps its whole length and the round on its top
/// edge, though the edge passes the round too (#38858): a square boss 10 x 10 x 8 on the side of a
/// block 40 x 40 x 20, that edge rounded 2, the block's top moved in; and one on the top, the edge
/// facing the side rounded 1.5, that side moved in. A round adds 10 r^2 (1 - pi/4), the move takes
/// the block's 40 x 40 or 40 x 20 by its distance.
#[test]
fn a_square_boss_keeps_its_rounded_edge_past_the_moved_face() {
    for (corner, edge, r, face, d, area) in [
        ([40, 15, 8], [40, 20, 16], 2.0, [5, 5, 20], -3.0, 1600.0),
        ([40, 15, 8], [40, 20, 16], 2.0, [5, 5, 20], -7.0, 1600.0),
        ([27, 15, 20], [37, 20, 20], 1.5, [40, 5, 5], -4.0, 800.0),
    ] {
        let mut s = Session::default();
        run(&mut s, "solid.box", json!({"corner": [0, 0, 0], "length": 40, "width": 40, "height": 20, "operation": "new", "body_name": "P"}));
        run(&mut s, "solid.box", json!({"corner": corner, "length": 10, "width": 10, "height": 8, "operation": "join"}));
        run(&mut s, "solid.fillet", json!({"edges": [edge], "radius": r}));
        run(&mut s, "solid.offset_face", json!({"faces": [face], "distance": d}));
        let want = 32000.0 + 800.0 + 10.0 * r * r * (1.0 - PI / 4.0) + area * d;
        let got = volume(&mut s);
        assert!((got - want).abs() < 1e-5, "{face:?} by {d}: {got} against {want}");
    }
}

/// #38858: a ball of radius 38.22 cut flat at z = 3.602, a leg of radius 3.324 joined to its side,
/// the leg's foot rounded 4.585 or left sharp, the flat moved by `d`. While the round stays below the
/// flat's edge, or with no round, the move adds or takes the ball's slice between the two heights,
/// the integral of pi (38.22^2 - z^2): a sharp leg the flat's edge passes keeps its whole length
/// outside the ball. A round whose rail the edge would cross is tangent to the ball there: left whole
/// over a sliver of the ball, it thinned to nothing along the rail. The flat has to cut it, which isn't
/// built, so the move is refused, says what to do, and the part stays as it was.
#[test]
fn a_flat_moved_past_the_round_of_a_leg_beside_it_is_refused() {
    let (ball, flat) = (38.22, 3.602);
    let slice = |d: f64| {
        let under = |z: f64| PI * (ball * ball * z - z * z * z / 3.0);
        under(flat + d) - under(flat)
    };
    for (rounded, d, builds) in [
        (true, 1.0, true),
        (true, -2.0, true),
        (true, -3.6, false),
        (true, -5.0, false),
        (true, -6.138, false),
        (false, -6.138, true),
        (false, -8.0, true),
        (false, -13.0, true),
    ] {
        let mut s = Session::default();
        run(&mut s, "solid.sphere", json!({"center": [0, 0, 0], "radius": ball, "operation": "new", "body_name": "A"}));
        let corner = [-76.44, -76.44, flat];
        run(&mut s, "solid.box", json!({"corner": corner, "length": 152.88, "width": 152.88, "height": 152.88, "operation": "cut"}));
        let base = [0.0, 33.661178523596234, -6.480624863934073];
        run(&mut s, "solid.cylinder", json!({"base": base, "axis": "Y", "radius": 3.324, "height": 40.483, "operation": "join"}));
        if rounded {
            run(&mut s, "solid.fillet", json!({"edges": [[0, 38.08942267176536, -3.1566248639340735]], "radius": 4.585}));
        }
        let before = volume(&mut s);
        let moved = s.execute("solid.offset_face", &json!({"faces": [[0, -7.644, flat]], "distance": d}));
        let want = if builds {
            moved.unwrap_or_else(|e| panic!("rounded {rounded} by {d}: {e}"));
            before + slice(d)
        } else {
            let e = moved.unwrap_err().to_string();
            assert!(e.contains("a round beside the moved face would run on past its edge"), "by {d}: {e}");
            before
        };
        let got = volume(&mut s);
        assert!((got - want).abs() < 1e-4, "rounded {rounded} by {d}: {got} against {want}");
    }
}
