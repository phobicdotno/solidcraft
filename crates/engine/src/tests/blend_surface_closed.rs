use super::*;
use solidcraft_derive::json;

/// Two extruded tubes 20 high, on `lower` at height 0 and `upper` at 40 (each a sketch command with its
/// parameters), and Blend Surface "BL" between the rims at 20 and 40, picked at the points `from` and `to`.
fn blended_tubes(lower: (&str, Value), upper: (&str, Value), from: &Value, to: &Value) -> Session {
    let mut s = Session::default();
    for (sketch, body, height, (command, outline)) in [("A", "SA", 0, lower), ("E", "SE", 40, upper)] {
        run(&mut s, "sketch.create", json!({"plane": {"origin": [0, 0, height], "x_dir": [1, 0, 0], "y_dir": [0, 1, 0]}, "name": sketch}));
        run(&mut s, command, outline);
        run(&mut s, "sketch.finish", json!({}));
        run(&mut s, "surface.extrude", json!({"sketch": sketch, "distance": 20, "body_name": body}));
    }
    let blend = json!({"from": {"body": "SA", "edges": from}, "to": {"body": "SE", "edges": to}, "continuity": ["g1", "g1"], "body_name": "BL"});
    run(&mut s, "surface.blend", blend);
    s
}

fn circle(radius: f64) -> (&'static str, Value) {
    ("sketch.circle.center", json!({"center": [0, 0], "radius": radius}))
}

/// The area and the volume of the one body named `name` (0 for a surface's volume).
fn measured(s: &mut Session, name: &str) -> [f64; 2] {
    let m = run(s, "inspect.measure", json!({}));
    let body = m["bodies"].as_array().unwrap().iter().find(|b| b["name"] == name).unwrap_or_else(|| panic!("no body {name}: {m}"));
    ["area_mm2", "volume_mm3"].map(|key| body[key].as_f64().unwrap_or(0.0))
}

/// The volume of `s` with BL thickened by `thickness`, both ways if `symmetric`; the step is taken back.
fn wall(s: &mut Session, thickness: f64, symmetric: bool) -> f64 {
    run(s, "surface.thicken", json!({"bodies": ["BL"], "thickness": thickness, "symmetric": symmetric, "body_name": "W"}));
    assert!(s.model.results.iter().all(|r| r.error.is_none()), "{thickness}: {:?}", s.model.results);
    let [_, volume] = measured(s, "W");
    run(s, "edit.undo", json!({}));
    volume
}

/// #41233: a Surface Blend that runs all the way round between two tubes thickens. The straight one, by hand:
/// `pi 20 (21^2 - 20^2)` = 2576.11 for 1 mm outwards. For any shape: walls `t` out and `t` in are
/// `2 A t + 2/3 t^3 K` together, `K` the blend's total curvature, which is 0 (Gauss-Bonnet: it is a tube
/// that leaves both rims at right angles to their planes, so the rims run straight in it), and
/// half each way is `A t`.
#[test]
fn a_surface_blend_all_the_way_round_two_tubes_thickens() {
    let rim = |x: f64, z: f64| json!([[-x, 0, z]]);
    let oval = ("sketch.ellipse", json!({"center": [0, 0], "major": [26, 0], "minor_radius": 18}));
    let square = |a: f64| ("sketch.line", json!({"points": [[-a, -a], [a, -a], [a, a], [-a, a]], "closed": true}));
    let sides = |a: f64, z: f64| json!([[-a, 0, z], [a, 0, z], [0, a, z], [0, -a, z]]);
    let mut straight = blended_tubes(circle(20.0), circle(20.0), &rim(20.0, 20.0), &rim(20.0, 40.0));
    for (thickness, want) in [(1.0, 41.0), (0.1, 4.01), (3.0, 129.0), (-1.0, -39.0)] {
        let (got, want) = (wall(&mut straight, thickness, false), (20.0 * PI * want).abs());
        assert!(rel(got, want) < 1e-5, "straight, {thickness}: {got} against {want}");
    }
    for (what, mut s) in [
        ("straight", straight),
        ("widening", blended_tubes(circle(15.0), circle(22.0), &rim(15.0, 20.0), &rim(22.0, 40.0))),
        ("oval", blended_tubes(circle(20.0), oval, &rim(20.0, 20.0), &rim(26.0, 40.0))),
    ] {
        let [area, _] = measured(&mut s, "BL");
        let (out, inside, both) = (wall(&mut s, 1.0, false), wall(&mut s, -1.0, false), wall(&mut s, 1.0, true));
        assert!(rel(out + inside, 2.0 * area) < 1e-5, "{what}: {out} and {inside} against an area of {area}");
        assert!(rel(both, area) < 1e-5, "{what}, half each way: {both} against {area}");
        assert!((out - inside).abs() > 0.02 * area, "{what}: {out} and {inside} are the same side");
    }
    // the square tubes' blend turns sharply at its corners: 1 mm fits on its outer side alone
    let mut s = blended_tubes(square(15.0), square(20.0), &sides(15.0, 20.0), &sides(20.0, 40.0));
    let [area, _] = measured(&mut s, "BL");
    let (out, both) = (wall(&mut s, 1.0, false), wall(&mut s, 1.0, true));
    assert!(rel(both, area) < 1e-5, "square, half each way: {both} against {area}");
    assert!(out > area && out < 1.05 * area, "square: {out} against {area}");
}

/// #41233: a second blend runs on from the open rim of the first, which counted as an open edge, since its
/// two ends were two vertices in one place ("a closed chain blends only to a closed chain").
#[test]
fn a_blend_runs_on_from_a_blend_all_the_way_round() {
    let mut s = blended_tubes(circle(15.0), circle(22.0), &json!([[-15, 0, 20]]), &json!([[-22, 0, 40]]));
    run(&mut s, "sketch.create", json!({"plane": {"origin": [0, 0, 60], "x_dir": [1, 0, 0], "y_dir": [0, 1, 0]}, "name": "H"}));
    run(&mut s, "sketch.circle.center", json!({"center": [0, 0], "radius": 22}));
    run(&mut s, "sketch.finish", json!({}));
    run(&mut s, "surface.extrude", json!({"sketch": "H", "distance": 5, "body_name": "SH"}));
    let on = json!({"from": {"body": "BL", "edges": [[-22, 0, 40]]}, "to": {"body": "SH", "edges": [[-22, 0, 60]]}, "continuity": ["g1", "g1"], "body_name": "B2"});
    run(&mut s, "surface.blend", on);
    // straight up at a radius of 22
    let [area, _] = measured(&mut s, "B2");
    assert!(rel(area, 2.0 * PI * 22.0 * 20.0) < 1e-5, "{area}");
}

/// `blend-surface-closed-0.73.0.sc`, saved by SolidCraft 0.73.0 (`solidcraft-cli run --save`), with the
/// blend's seam as two edges: the widening blend, a pipe of radius 1 along each of its rims (picked on the
/// blend: `pi 2 pi R`), and a wall half a millimetre each way on it (2467.858 mm3), which that version could
/// build. Opened and rebuilt with the seam as one edge, both rims are found again and all come to
/// the same sizes.
#[test]
fn a_closed_blend_saved_by_0_73_0_keeps_its_wall_and_its_picked_rims() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/tests/fixtures/blend-surface-closed-0.73.0.sc");
    let mut s = Session { open_stale: Some(Box::new(|_| panic!("nothing view-only is shown"))), ..Session::default() };
    run(&mut s, "doc.open", json!({"path": path}));
    let sizes = |s: &mut Session, when: &str| {
        for (name, want) in [("TOP", 2.0 * PI * PI * 22.0), ("LOW", 2.0 * PI * PI * 15.0), ("W", 2467.858)] {
            let [_, volume] = measured(s, name);
            assert!((volume - want).abs() < 1e-2, "{when}: {name} is {volume}, not {want}");
        }
    };
    sizes(&mut s, "as saved");
    let said = s.settle_recheck(true).join(" ");
    if said.contains("came out differently") {
        run(&mut s, "edit.undo", json!({}));
    }
    assert!(s.model.results.iter().all(|r| r.error.is_none()), "{said}: {:?}", s.model.results);
    sizes(&mut s, "rebuilt");
}
