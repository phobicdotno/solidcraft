use super::*;
use solidcraft_derive::json;

/// #41439: the edge at the foot of a wall on a floor `length` long. A pocket in the floor starts
/// 1.9733 from the edge, so the floor beside the edge is narrower there than the blends of 2.5:
/// each is made with the floor carried on, and kept over the floor's outline, thickened by twice
/// the length of what the blend adds and more. From 374 mm on, that sheet could not be thickened
/// and the blend was refused.
///
/// By hand: the two boxes less the pocket, and the blend's section times the length, less what of
/// it stands over the pocket, which stays open.
#[test]
fn a_blend_wider_than_the_floor_beside_a_pocket_builds_on_a_long_part() {
    let (across, from, to, floor) = (2.9592_f64, 1.9733_f64, 1.9733 + 2.0009, 7.5558_f64);
    let size = 2.5_f64;
    // the round's height over the floor `y` from the edge is r - sqrt(r^2 - (r - y)^2); this is
    // what it leaves between there and where it meets the floor
    let left = |y: f64| {
        let u = size - y;
        size * u - (u * (size * size - u * u).sqrt() + size * size * (u / size).det_asin()) / 2.0
    };
    let chamfer = (size * size / 2.0, (size - from) * (size - from) / 2.0);
    let round = (left(0.0), left(from));
    assert!((round.0 - size * size * (1.0 - PI / 4.0)).abs() < 1e-12);
    for length in [300.0, 400.0, 1000.0, 3000.0] {
        for (command, given, (section, over)) in [("solid.chamfer", "distance", chamfer), ("solid.fillet", "radius", round)] {
            let mut s = Session::default();
            run(
                &mut s,
                "solid.box",
                json!({"corner": [0, -30, 0], "length": length, "width": 30, "height": 10, "operation": "new", "body_name": "S"}),
            );
            run(&mut s, "solid.box", json!({"corner": [0, -10, 10], "length": length, "width": 10, "height": 12, "operation": "join"}));
            run(
                &mut s,
                "solid.box",
                json!({"corner": [30.6449, -10.0 - to, floor], "length": across, "width": to - from, "height": 40, "operation": "cut"}),
            );
            let before = length * (300.0 + 120.0) - across * (to - from) * (10.0 - floor);
            let built = volume(&mut s);
            assert!(rel(built, before) < 1e-9, "{length} long: {built} against {before}");
            let mut asked = json!({"edges": [[3, -10, 10]]});
            asked[given] = json!(size);
            run(&mut s, command, asked);
            assert!(s.model.results.iter().all(|r| r.error.is_none()), "{command}, {length} long: {:?}", s.model.results);
            let want = before + section * length - over * across;
            let got = volume(&mut s);
            assert!(rel(got, want) < 1e-9, "{command}, {length} long: {got} against {want}");
        }
    }
}

/// The same fault in Thicken itself: a small patch made into a long bar, and a plate with a narrow slit in
/// it thickened by 2 mm, were refused as not a closed solid (#41439).
#[test]
fn a_thickened_patch_keeps_corners_that_lie_near_together() {
    let slit = json!([[0, 0], [30, 0], [30, 20], [15.05, 20], [15.05, 5], [15, 5], [15, 20], [0, 20], [0, 0]]);
    for (points, thickness, want) in [(json!([[0, 0], [2, 0], [2, 2], [0, 2], [0, 0]]), 900.0, 3600.0), (slit, 2.0, 2.0 * (600.0 - 0.05 * 15.0))] {
        let mut s = Session::default();
        run(&mut s, "sketch.create", json!({"plane": "XY", "name": "S"}));
        run(&mut s, "sketch.line", json!({"points": points}));
        run(&mut s, "sketch.finish", json!({}));
        run(&mut s, "surface.patch", json!({"sketch": "S", "body_name": "P"}));
        run(&mut s, "surface.thicken", json!({"bodies": ["P"], "thickness": thickness}));
        assert!(s.model.results.iter().all(|r| r.error.is_none()), "{thickness}: {:?}", s.model.results);
        let m = run(&mut s, "inspect.measure", json!({}));
        let got = m["total"]["volume_mm3"].as_f64().unwrap();
        assert!(rel(got, want) < 1e-9, "{thickness}: {got} against {want}");
    }
}
