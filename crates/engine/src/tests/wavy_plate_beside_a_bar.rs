//! #41200: a plate with a drawn spline side that dips a little through a bar's flat face. A dip less
//! than 0.005 mm deep was taken for the error of a fitted edge: a cut left it standing and an
//! intersection came out without it, with no message.

use super::*;
use cad_geom::det::DetMath;

/// The plate "P" and the bar "T" under it: the plate is `length` long, 2 wide and 1 thick, its side a
/// parabola `clear` above the bar's flat at both ends and `dip` through it in the middle, turned by
/// 0.7 radians. The dip's volume is `4 / 3 dip w`, `w` its half width, `length / 2 sqrt(dip /
/// (clear + dip))`; the plate's, `2 length` less the area under the parabola, `(clear - 2 dip) / 3`
/// for each mm.
fn plate_and_bar(s: &mut Session, length: f64, clear: f64, dip: f64) -> [f64; 2] {
    let (x_dir, y_dir) = ([0.7_f64.det_cos(), 0.7_f64.det_sin(), 0.0], [-0.7_f64.det_sin(), 0.7_f64.det_cos(), 0.0]);
    let inner = (2.0 * (-clear - 2.0 * dip) + clear) / 3.0;
    let side = json!([[0, clear], [length / 3.0, inner], [length * 2.0 / 3.0, inner], [length, clear]]);
    run(s, "sketch.create", json!({"plane": {"origin": [0, 0, 0], "x_dir": x_dir, "y_dir": y_dir}, "name": "A"}));
    run(s, "sketch.spline.control_point", json!({"points": side}));
    run(s, "sketch.line", json!({"points": [[length, clear], [length, 2], [0, 2], [0, clear]]}));
    run(s, "sketch.finish", json!({}));
    run(s, "solid.extrude", json!({"sketch": "A", "distance": 1, "operation": "new", "body_name": "P"}));
    run(s, "sketch.create", json!({"plane": {"origin": [0, 0, -1], "x_dir": x_dir, "y_dir": y_dir}, "name": "B"}));
    run(s, "sketch.line", json!({"points": [[-1, -2], [length + 1.0, -2], [length + 1.0, 0], [-1, 0]], "closed": true}));
    run(s, "sketch.finish", json!({}));
    run(s, "solid.extrude", json!({"sketch": "B", "distance": 3, "operation": "new", "body_name": "T"}));
    let hair = 2.0 / 3.0 * dip * length * (dip / (clear + dip)).sqrt();
    [2.0 * length - length * (clear - 2.0 * dip) / 3.0, hair]
}

fn volume_of_plate(s: &mut Session) -> f64 {
    let m = run(s, "inspect.measure", json!({}));
    let body = m["bodies"].as_array().unwrap().iter().find(|b| b["name"] == "P").unwrap_or_else(|| panic!("{m}"));
    body["volume_mm3"].as_f64().unwrap()
}

#[test]
fn a_shallow_dip_of_a_plate_s_side_through_a_bar_is_cut_and_intersected() {
    for (length, clear) in [(20.0, 0.1), (20.0, 1.0), (6.0, 0.02), (60.0, 0.5)] {
        for dip in [0.0005, 0.001, 0.004, 0.006, 0.02] {
            for operation in ["intersect", "cut", "join"] {
                let mut s = Session::default();
                let [plate, hair] = plate_and_bar(&mut s, length, clear, dip);
                run(&mut s, "solid.combine", json!({"target": "P", "tools": ["T"], "operation": operation}));
                let want = match operation {
                    "intersect" => hair,
                    "cut" => plate - hair,
                    _ => plate - hair + (length + 2.0) * 6.0,
                };
                let got = volume_of_plate(&mut s);
                assert!((got - want).abs() < 1e-6, "{operation}, {length} long, {clear} clear, {dip} deep: {got} for {want}");
            }
        }
    }
}

/// A plate as high as its last point and 2 more, 1 thick, its side one spline through `points`, that
/// weaves about the bar's flat and then bends away, and the bar under it.
fn weaving_plate_and_bar(s: &mut Session, points: &[[f64; 2]]) {
    let [length, end] = points[points.len() - 1];
    let top = end + 2.0;
    run(s, "sketch.create", json!({"plane": "XY", "name": "A"}));
    run(s, "sketch.spline.control_point", json!({"points": points}));
    run(s, "sketch.line", json!({"points": [[length, end], [length, top], [0, top], points[0]]}));
    run(s, "sketch.finish", json!({}));
    run(s, "solid.extrude", json!({"sketch": "A", "distance": 1, "operation": "new", "body_name": "P"}));
    run(s, "solid.box", json!({"corner": [-1, -2, -1], "length": length + 2.0, "width": 2, "height": 3, "operation": "new", "body_name": "T"}));
}

/// A side of one spline that weaves about the bar's flat, 0.0006 deep at most, and bends away. Each
/// crossing is cut as drawn; the plate's area over the flat, 76.324721, is integrated from the spline.
/// The join was refused.
#[test]
fn a_side_that_weaves_about_a_bar_s_flat_and_bends_away_is_cut_as_drawn() {
    let side = [
        [0.0, 0.0021],
        [2.0, -0.0019],
        [4.0, 0.0023],
        [6.0, -0.0017],
        [8.0, 0.002],
        [10.0, -0.0024],
        [12.0, 0.0018],
        [13.8, 0.3],
        [15.6, 1.2],
        [17.4, 2.7],
    ];
    for (operation, want) in [("cut", 76.324_721), ("join", 76.324_721 + 19.4 * 6.0)] {
        let mut s = Session::default();
        weaving_plate_and_bar(&mut s, &side);
        run(&mut s, "solid.combine", json!({"target": "P", "tools": ["T"], "operation": operation}));
        let got = volume_of_plate(&mut s);
        assert!((got - want).abs() < 2e-6, "{operation}: {got} for {want}");
    }
}

/// Another such side, whose crossings the kernel can't cut as drawn: it is cut as before, with the
/// weave, 0.00416 in all, put on the edge. So is its intersection with a bar on the flat's other side,
/// which most of the plate lies in.
#[test]
fn a_weaving_side_that_cannot_be_cut_as_drawn_is_cut_as_before() {
    let side = [
        [0.0, 0.00234],
        [1.71, -0.00205],
        [3.43, 0.00166],
        [5.14, -0.00135],
        [6.85, 0.00132],
        [8.57, -0.00123],
        [10.28, 0.00129],
        [11.99, -0.00236],
        [13.71, 0.00235],
        [15.42, -0.00207],
        [17.14, 0.00184],
        [18.85, -0.00211],
        [20.56, 0.00179],
        [22.1, 0.3121],
        [23.65, 1.24838],
        [25.19, 2.80885],
    ];
    let mut s = Session::default();
    weaving_plate_and_bar(&mut s, &side);
    run(&mut s, "solid.combine", json!({"target": "P", "tools": ["T"], "operation": "cut"}));
    let got = volume_of_plate(&mut s);
    assert!(got < 116.273_365 && got > 116.273_364 - 0.004_161, "{got}");

    let mut s = Session::default();
    weaving_plate_and_bar(&mut s, &side);
    run(&mut s, "solid.box", json!({"corner": [-1, 0, -1], "length": 27.19, "width": 8, "height": 3, "operation": "new", "body_name": "U"}));
    run(&mut s, "solid.combine", json!({"target": "P", "tools": ["U"], "operation": "intersect"}));
    let got = volume_of_plate(&mut s);
    assert!((got - 116.273_364).abs() < 0.004_161, "inside: {got}");
}

/// The issue's plate, cut by its bar: both its dips are cut off, `0.0123784` in all from the spline.
/// The first, 0.0002 deep, was left standing, and missing from the intersection without a message.
#[test]
fn the_issue_s_plate_is_cut_by_its_bar() {
    let mut s = Session::default();
    let (x_dir, y_dir) = ([0.8967290142922109, -0.4425800209301363, 0.0], [0.4425800209301363, 0.8967290142922109, 0.0]);
    let (length, top) = (27.973216788371445, 1.3761755095577342);
    let ends = [0.18234031650827476, -0.003990779928212396];
    let side = [[0.0, ends[0]], [9.324405596123816, -0.05566024088385968], [18.64881119224763, 0.015343120574619062], [length, ends[1]]];
    let plane = |z: f64| json!({"origin": [6.6664981437975115, -9.89076928666318, z], "x_dir": x_dir, "y_dir": y_dir});
    run(&mut s, "sketch.create", json!({"plane": plane(0.0), "name": "A"}));
    run(&mut s, "sketch.spline.control_point", json!({"points": side}));
    run(&mut s, "sketch.line", json!({"points": [[length, ends[1]], [length, top], [0, top], [0, ends[0]]]}));
    run(&mut s, "sketch.finish", json!({}));
    run(&mut s, "solid.extrude", json!({"sketch": "A", "distance": 2, "operation": "new", "body_name": "P"}));
    run(&mut s, "sketch.create", json!({"plane": plane(-1.0), "name": "B"}));
    let depth = -3.7506388460107876;
    let bar = json!([[-1, depth], [length + 1.0, depth], [length + 1.0, 0], [-1, 0]]);
    run(&mut s, "sketch.line", json!({"points": bar, "closed": true}));
    run(&mut s, "sketch.finish", json!({}));
    run(&mut s, "solid.extrude", json!({"sketch": "B", "distance": 4, "operation": "new", "body_name": "T"}));
    let whole = volume_of_plate(&mut s);
    // the two dips all but touch, and the merge may lose the small one: that is said, not returned
    match s.execute("solid.combine", &json!({"target": "P", "tools": ["T"], "operation": "intersect"})) {
        Ok(_) => {
            let common = volume_of_plate(&mut s);
            assert!((common - 0.012_378_436).abs() < 1e-6, "{common}");
            run(&mut s, "edit.undo", json!({}));
        }
        Err(e) => assert!(e.to_string().contains("an intersection was missed"), "{e}"),
    }
    run(&mut s, "solid.combine", json!({"target": "P", "tools": ["T"], "operation": "cut"}));
    let off = whole - volume_of_plate(&mut s);
    assert!((off - 0.012_378_436).abs() < 1e-6, "{off}");
}

/// A spline that stands in for an arc stays within 0.003 mm of a cylinder of that radius all along
/// and crosses it: such an edge is put on the cylinder, as before, and the two still combine. The last one
/// stays outside the cylinder and touches it at its ends alone, so the join leaves two bodies.
#[test]
fn a_spline_drawn_for_an_arc_still_combines_with_the_cylinder() {
    for k in [0.5518, 0.5519150244935106, 0.5525] {
        for operation in ["join", "cut"] {
            let mut s = Session::default();
            run(&mut s, "sketch.create", json!({"plane": "XY", "name": "A"}));
            run(&mut s, "sketch.spline.control_point", json!({"points": [[10, 0], [10, 10.0 * k], [10.0 * k, 10], [0, 10]]}));
            run(&mut s, "sketch.line", json!({"points": [[0, 10], [0, 15], [15, 15], [15, 0], [10, 0]]}));
            run(&mut s, "sketch.finish", json!({}));
            run(&mut s, "solid.extrude", json!({"sketch": "A", "distance": 3, "operation": "new", "body_name": "P"}));
            run(&mut s, "solid.cylinder", json!({"base": [0, 0, 0.5], "axis": "Z", "radius": 10, "height": 4, "operation": "new", "body_name": "T"}));
            run(&mut s, "solid.combine", json!({"target": "P", "tools": ["T"], "operation": operation}));
            let ring = 3.0 * (225.0 - 25.0 * std::f64::consts::PI);
            let want = if operation == "join" { ring + 400.0 * std::f64::consts::PI } else { ring };
            let m = run(&mut s, "inspect.measure", json!({}));
            let got: f64 = m["bodies"].as_array().unwrap().iter().map(|b| b["volume_mm3"].as_f64().unwrap()).sum();
            // (the spline's own area is off the arc's by up to 0.003 along 15.7)
            assert!((got - want).abs() < 0.15, "{operation} {k}: {got} for {want}");
        }
    }
}

/// `wavy-plate-dip-left-standing-0.73.0.sc`, saved by SolidCraft 0.73.0 (`solidcraft-cli run --save`):
/// the 20 mm plate, 0.1 clear, its dip of 0.004 left standing by the cut. It opens as saved and says
/// that it came out differently, and Undo shows the dip cut off.
#[test]
fn a_dip_0_73_0_left_standing_says_so_when_opened() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/tests/fixtures/wavy-plate-dip-left-standing-0.73.0.sc");
    let mut s = Session { open_stale: Some(Box::new(|_| panic!("nothing view-only is shown"))), ..Session::default() };
    run(&mut s, "doc.open", json!({"path": path}));
    let plate = 40.0 - 20.0 * (0.1 - 0.008) / 3.0;
    let hair = 2.0 / 3.0 * 0.004 * 20.0 * (0.004_f64 / 0.104).sqrt();
    let saved = volume_of_plate(&mut s);
    assert!((saved - plate).abs() < 1e-6, "{saved} for {plate}");
    let said = s.settle_recheck(true).join(" ");
    assert!(said.contains("came out differently"), "{said}");
    run(&mut s, "edit.undo", json!({}));
    let cut = volume_of_plate(&mut s);
    assert!((cut - (plate - hair)).abs() < 1e-6, "{cut} for {}", plate - hair);
}
