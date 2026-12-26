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

/// The bar's flat as a splitting plane takes the dip off too; it was refused as passing the body by.
#[test]
fn a_shallow_dip_of_a_plate_s_side_is_split_off_by_a_plane() {
    let mut s = Session::default();
    let [plate, hair] = plate_and_bar(&mut s, 20.0, 0.1, 0.004);
    let normal = [-0.7_f64.det_sin(), 0.7_f64.det_cos(), 0.0];
    run(&mut s, "solid.split_body", json!({"body": "P", "plane": {"origin": [0, 0, 0], "normal": normal}}));
    let m = run(&mut s, "inspect.measure", json!({}));
    let mut volumes: Vec<f64> =
        m["bodies"].as_array().unwrap().iter().filter(|b| b["name"] != "T").map(|b| b["volume_mm3"].as_f64().unwrap()).collect();
    volumes.sort_by(f64::total_cmp);
    assert_eq!(volumes.len(), 2, "{m}");
    assert!((volumes[0] - hair).abs() < 1e-6 && (volumes[1] - (plate - hair)).abs() < 1e-6, "{volumes:?} for {hair} and {}", plate - hair);
}

/// A spline that stands in for an arc stays within 0.003 mm of a cylinder of that radius all along
/// and crosses it: such an edge is put on the cylinder, as before, and the two still combine.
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
            let got = volume_of_plate(&mut s);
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
