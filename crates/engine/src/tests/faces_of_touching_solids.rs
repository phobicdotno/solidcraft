//! #41255: two solids of one body that touch each have a face at a point in the wall between them. A
//! feature that changes a face took the one that came first in the file, whichever was meant, also
//! when it was given by name. #41481: a shell of such a body left one of them filled in, or a wall out.

use super::*;
use cad_values::Vec3;

/// A box from its low corner to its high one.
type Cuboid = [[f64; 3]; 2];

const LOW: Cuboid = [[0.0, 0.0, 0.0], [10.0, 10.0, 10.0]];
const TALL: Cuboid = [[10.0, 0.0, 0.0], [30.0, 10.0, 20.0]];

/// The box `by` farther along y.
fn along_y(cuboid: Cuboid, by: f64) -> Cuboid {
    cuboid.map(|[x, y, z]| [x, y + by, z])
}

/// A STEP file with `cuboids` as the solids of one body, in that order. Each box's faces are those
/// at its low and its high side across z, then y, then x.
fn step_of(cuboids: &[Cuboid]) -> String {
    struct Lines(Vec<String>);
    impl Lines {
        fn add(&mut self, line: String) -> usize {
            self.0.push(line);
            self.0.len() + 14
        }
    }
    let list = |ids: &[usize]| ids.iter().map(|id| format!("#{id}")).collect::<Vec<_>>().join(",");
    let triple = |v: [f64; 3]| format!("({:?},{:?},{:?})", v[0], v[1], v[2]);
    let unit = |k: usize, by: f64| std::array::from_fn(|i| if i == k { by } else { 0.0 });
    let mut out = Lines(Vec::new());
    let mut shells = Vec::new();
    for ends in cuboids {
        let corner = |i: usize| std::array::from_fn(|k| ends[(i >> k) & 1][k]);
        let vertices: Vec<usize> = (0..8)
            .map(|i| {
                let at = out.add(format!("CARTESIAN_POINT('',{})", triple(corner(i))));
                out.add(format!("VERTEX_POINT('',#{at})"))
            })
            .collect();
        let mut edges = std::collections::BTreeMap::new();
        for i in 0..8 {
            for k in (0..3).filter(|k| i & (1 << k) == 0) {
                let to = i | (1 << k);
                let direction = out.add(format!("DIRECTION('',{})", triple(unit(k, 1.0))));
                let vector = out.add(format!("VECTOR('',#{direction},1.)"));
                let from = out.add(format!("CARTESIAN_POINT('',{})", triple(corner(i))));
                let line = out.add(format!("LINE('',#{from},#{vector})"));
                edges.insert((i, to), out.add(format!("EDGE_CURVE('',#{},#{},#{line},.T.)", vertices[i], vertices[to])));
            }
        }
        let mut faces = Vec::new();
        for a in [2, 1, 0] {
            let (b, c) = ((a + 1) % 3, (a + 2) % 3);
            for high in [0, 1] {
                let base = high << a;
                let mut round = [base, base | (1 << b), base | (1 << b) | (1 << c), base | (1 << c)];
                if high == 0 {
                    round.reverse();
                }
                let uses: Vec<usize> = (0..4)
                    .map(|k| {
                        let (from, to) = (round[k], round[(k + 1) % 4]);
                        let edge = edges[&(from.min(to), from.max(to))];
                        out.add(format!("ORIENTED_EDGE('',*,*,#{edge},.{}.)", if from < to { "T" } else { "F" }))
                    })
                    .collect();
                let round_edges = out.add(format!("EDGE_LOOP('',({}))", list(&uses)));
                let bound = out.add(format!("FACE_OUTER_BOUND('',#{round_edges},.T.)"));
                let at = out.add(format!("CARTESIAN_POINT('',{})", triple(corner(round[0]))));
                let normal = out.add(format!("DIRECTION('',{})", triple(unit(a, if high == 1 { 1.0 } else { -1.0 }))));
                let x = out.add(format!("DIRECTION('',{})", triple(unit(b, 1.0))));
                let axes = out.add(format!("AXIS2_PLACEMENT_3D('',#{at},#{normal},#{x})"));
                let plane = out.add(format!("PLANE('',#{axes})"));
                faces.push(out.add(format!("ADVANCED_FACE('',(#{bound}),#{plane},.T.)")));
            }
        }
        shells.push(out.add(format!("CLOSED_SHELL('',({}))", list(&faces))));
    }
    let model = out.add(format!("SHELL_BASED_SURFACE_MODEL('',({}))", list(&shells)));
    let shape = out.add(format!("MANIFOLD_SURFACE_SHAPE_REPRESENTATION('',(#{model}),#14)"));
    let application = out.add("APPLICATION_CONTEXT('automotive design')".into());
    let context = out.add(format!("PRODUCT_CONTEXT('',#{application},'mechanical')"));
    let product = out.add(format!("PRODUCT('Import','Import','',(#{context}))"));
    let formation = out.add(format!("PRODUCT_DEFINITION_FORMATION('','',#{product})"));
    let part = out.add(format!("PRODUCT_DEFINITION_CONTEXT('part definition',#{application},'design')"));
    let definition = out.add(format!("PRODUCT_DEFINITION('design','',#{formation},#{part})"));
    let whole = out.add(format!("PRODUCT_DEFINITION_SHAPE('','',#{definition})"));
    out.add(format!("SHAPE_DEFINITION_REPRESENTATION(#{whole},#{shape})"));
    let data: String = out.0.iter().zip(15..).map(|(line, id)| format!("#{id}={line};\n")).collect();
    format!(
        "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\nFILE_NAME('p','',(''),(''),'','','');\n\
         FILE_SCHEMA(('AUTOMOTIVE_DESIGN {{ 1 0 10303 214 1 1 1 1 }}'));\nENDSEC;\nDATA;\n\
         #10=(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.));\n#11=(NAMED_UNIT(*)PLANE_ANGLE_UNIT()SI_UNIT($,.RADIAN.));\n\
         #12=(NAMED_UNIT(*)SI_UNIT($,.STERADIAN.)SOLID_ANGLE_UNIT());\n\
         #13=UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE(1.E-7),#10,'','');\n\
         #14=(GEOMETRIC_REPRESENTATION_CONTEXT(3)GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT((#13))GLOBAL_UNIT_ASSIGNED_CONTEXT((#10,#11,#12))REPRESENTATION_CONTEXT('',''));\n\
         {data}ENDSEC;\nEND-ISO-10303-21;\n"
    )
}

/// A design with `cuboids` inserted as one body, called `Import`.
fn inserted(cuboids: &[Cuboid]) -> Session {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("faces_of_touching_solids_{}_{n}.step", std::process::id()));
    std::fs::write(&path, step_of(cuboids)).unwrap();
    let mut s = Session::default();
    run(&mut s, "file.insert_step", json!({"path": path}));
    std::fs::remove_file(&path).unwrap();
    s
}

fn volume_of_all(s: &mut Session) -> f64 {
    run(s, "inspect.measure", json!({}))["total"]["volume_mm3"].as_f64().unwrap()
}

/// The name of the first face at x = 10 of `area`: the low box's has 100, the tall one's 200.
fn wall_face(s: &mut Session, area: f64) -> String {
    let faces = run(s, "model.faces", json!({"body": "Import"}));
    let at_the_wall = |f: &&Value| (f["centroid"][0].as_f64().unwrap() - 10.0).abs() < 1e-9 && f["plane_normal"][0].as_f64().unwrap().abs() > 0.5;
    let face = faces["faces"].as_array().unwrap().iter().filter(at_the_wall).find(|f| (f["area"].as_f64().unwrap() - area).abs() < 1e-6);
    face.unwrap_or_else(|| panic!("{faces}"))["name"].as_str().unwrap().to_string()
}

/// A command on the face `pick` that changes it: moved into its box by 1, by Offset Face or by
/// Transform Face (`inward` along x), or opened by a shell of 1.
fn changes(pick: &Value, inward: f64) -> [(&'static str, Value); 3] {
    [
        ("solid.offset_face", json!({"faces": [pick], "distance": -1})),
        ("solid.transform_face", json!({"face": pick, "translate": [inward, 0, 0]})),
        ("solid.shell", json!({"faces": [pick], "thickness": 1})),
    ]
}

/// The face given by name is the one that changes, whichever box comes first in the file. The boxes hold
/// 1000 and 4000. Moved in by 1, the low box's face takes 100, the tall one's 200. A shell of 1 leaves
/// 1000 - 9 × 8 × 8 = 424 of the low box where it is open there and 4000 - 18 × 8 × 18 = 1408 of the
/// closed tall one, 1832; the other way round 1000 - 8³ = 488 and 4000 - 19 × 8 × 18 = 1264, 1752.
#[test]
fn a_named_face_between_touching_solids_is_the_one_changed_in_either_order() {
    for order in [[LOW, TALL], [TALL, LOW]] {
        for (area, inward, wants) in [(100.0, -1.0, [4900.0, 4900.0, 1832.0]), (200.0, 1.0, [4800.0, 4800.0, 1752.0])] {
            for (k, want) in wants.into_iter().enumerate() {
                let mut s = inserted(&order);
                let name = wall_face(&mut s, area);
                let (command, params) = changes(&json!(name), inward)[k].clone();
                run(&mut s, command, params);
                let got = volume_of_all(&mut s);
                assert!((got - want).abs() < 1e-6, "{command} at {name}, {order:?}: {got} for {want}");
                assert_eq!(s.doc.features.last().unwrap().face_names, [name], "{command}, {order:?}");
            }
        }
    }
}

/// A point alone does not say which of the two is meant: it is refused with both names, and the body
/// stays as it was. Where only the tall box's face lies, a point is enough.
#[test]
fn a_point_between_touching_solids_is_refused_with_both_names() {
    for order in [[LOW, TALL], [TALL, LOW]] {
        for k in 0..3 {
            let mut s = inserted(&order);
            let names = [100.0, 200.0].map(|area| wall_face(&mut s, area));
            let (command, params) = changes(&json!([10, 5, 5]), 1.0)[k].clone();
            let why = s.execute(command, &params).unwrap_err().to_string();
            assert!(why.contains("lie on each other at [10, 5, 5]") && names.iter().all(|n| why.contains(n.as_str())), "{command}: {why}");
            assert!((volume_of_all(&mut s) - 5000.0).abs() < 1e-6, "{command}");
            let (command, params) = changes(&json!([10, 5, 15]), 1.0)[k].clone();
            run(&mut s, command, params);
            let (got, want) = (volume_of_all(&mut s), [4800.0, 4800.0, 1752.0][k]);
            assert!((got - want).abs() < 1e-6, "{command} where only one lies, {order:?}: {got} for {want}");
        }
    }
}

/// The same with a second body in the design, a box of 125 that stands apart, and none named: the face's
/// name says which body, and a point is still refused.
#[test]
fn a_named_face_between_touching_solids_is_changed_beside_another_body() {
    for (area, wants) in [(100.0, [4900.0, 1832.0]), (200.0, [4800.0, 1752.0])] {
        for (k, want) in [0, 2].into_iter().zip(wants) {
            let mut s = inserted(&[TALL, LOW]);
            run(&mut s, "solid.box", json!({"corner": [100, 0, 0], "length": 5, "width": 5, "height": 5, "operation": "new", "body_name": "Apart"}));
            let name = wall_face(&mut s, area);
            let (command, params) = changes(&json!([10, 5, 5]), 1.0)[k].clone();
            let why = s.execute(command, &params).unwrap_err().to_string();
            assert!(why.contains("lie on each other at [10, 5, 5]"), "{command}: {why}");
            let (command, params) = changes(&json!(name), 1.0)[k].clone();
            run(&mut s, command, params);
            let got = volume_of_all(&mut s);
            assert!((got - want - 125.0).abs() < 1e-6, "{command} at {name}: {got} for {want} and 125");
        }
    }
}

/// Draft, Delete Face and Replace Face refuse such a point too. Replace Face by name brings the low
/// box's face, and not the tall one's, to the plane x = 9.
#[test]
fn the_other_features_that_change_faces_refuse_a_point_between_touching_solids() {
    let at = json!([[10, 5, 5]]);
    let target = json!({"origin": [9, 0, 0], "normal": [1, 0, 0]});
    for (command, params) in [
        ("solid.draft", json!({"faces": at, "angle": "3 deg", "neutral": "XY", "pull": [0, 0, 1]})),
        ("face.delete", json!({"faces": at})),
        ("solid.replace_face", json!({"faces": at, "target": target})),
    ] {
        let mut s = inserted(&[TALL, LOW]);
        let why = s.execute(command, &params).unwrap_err().to_string();
        assert!(why.contains("lie on each other at [10, 5, 5]"), "{command}: {why}");
        assert!((volume_of_all(&mut s) - 5000.0).abs() < 1e-6, "{command}");
    }
    let mut s = inserted(&[TALL, LOW]);
    let name = wall_face(&mut s, 100.0);
    run(&mut s, "solid.replace_face", json!({"faces": [name], "target": target}));
    let got = volume_of_all(&mut s);
    assert!((got - 4900.0).abs() < 1e-6, "{got}");
}

/// Replace Face takes flat faces only, also where two faces lie on each other. `touching-tubes.step` has
/// tubes that sit in one another: the walls between two of them are cylinders on one another. The
/// command refuses such a wall by its name, and so does a feature that holds it when it is built.
#[test]
fn replace_face_refuses_a_named_round_wall_between_touching_solids() {
    let step = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/tests/fixtures/touching-tubes.step");
    let mut s = Session::default();
    run(&mut s, "file.insert_step", json!({"path": step}));
    let whole = volume_of_all(&mut s);
    let faces = run(&mut s, "model.faces", json!({"body": "Import"}))["faces"].as_array().unwrap().clone();
    let point = |f: &Value| Vec3::new(f["point"][0].as_f64().unwrap(), f["point"][1].as_f64().unwrap(), f["point"][2].as_f64().unwrap());
    let there = |p: Vec3| s.model.state().body("Import").unwrap().body.faces_on_each_other(&[p]).unwrap().remove(0);
    let walls: Vec<(String, Vec3)> = faces
        .iter()
        .filter(|f| f["surface_type"] == "cylinder" && there(point(f)).len() == 2)
        .map(|f| (f["name"].as_str().unwrap().to_string(), point(f)))
        .collect();
    assert!(walls.len() >= 2, "{faces:?}");
    // a flat face brought to its own plane: nothing moves
    let flat = faces.iter().find(|f| f["surface_type"] == "plane" && there(point(f)).is_empty()).unwrap();
    let own_plane = json!({"origin": flat["point"], "normal": flat["plane_normal"]});
    for (wall, _) in &walls {
        let ask = json!({"faces": [wall], "target": own_plane});
        let why = s.execute("solid.replace_face", &ask).unwrap_err().to_string();
        assert!(why.contains("not planar"), "{wall}: {why}");
    }
    run(&mut s, "solid.replace_face", json!({"faces": [flat["name"]], "target": own_plane}));
    for (wall, at) in walls {
        let f = s.doc_mut().features.last_mut().unwrap();
        let solidcraft_doc::FeatureKind::ReplaceFace { faces, .. } = &mut f.kind else { panic!("{:?}", f.kind) };
        *faces = vec![solidcraft_doc::FacePick(at)];
        f.face_names = vec![wall.clone()];
        let id = f.id;
        let built = run(&mut s, "timeline.compute_all", json!({}));
        assert_eq!(built["errors"], 1, "{wall}: {built}");
        let why = run(&mut s, "timeline.inspect", json!({"feature": id}))["error"].as_str().unwrap_or_default().to_string();
        assert!(why.contains("not planar"), "{wall}: {why}");
        let left = volume_of_all(&mut s);
        assert!((left - whole).abs() < 1e-6, "{wall}: {left} after {whole}");
    }
}

/// The face stays the one named when the feature is built again with another distance, and when an edit
/// sends its point again as it is.
#[test]
fn an_edited_move_between_touching_solids_keeps_its_face() {
    let mut s = inserted(&[TALL, LOW]);
    let name = wall_face(&mut s, 100.0);
    run(&mut s, "solid.offset_face", json!({"faces": [name], "distance": -1, "name": "Moved"}));
    run(&mut s, "timeline.edit", json!({"feature": "Moved", "set": {"distance": "-2 mm"}}));
    assert!((volume_of_all(&mut s) - 4800.0).abs() < 1e-6);
    let at = s.doc.features.last().unwrap().kind.face_points()[0];
    run(&mut s, "timeline.edit", json!({"feature": "Moved", "set": {"faces": [[at.x, at.y, at.z]], "distance": "-3 mm"}}));
    assert!((volume_of_all(&mut s) - 4700.0).abs() < 1e-6);
    assert_eq!(s.doc.features.last().unwrap().face_names, [name]);
}

/// Copies move the face the original moved. Two pairs of boxes 30 apart, the second in the other order,
/// 10000 in all: the copy of a move of the tall box's face moved the low one's.
#[test]
fn a_copied_move_between_touching_solids_moves_the_same_face() {
    let pairs = [TALL, LOW, along_y(LOW, 30.0), along_y(TALL, 30.0)];
    for (area, inward) in [(100.0, -1.0), (200.0, 1.0)] {
        for k in 0..2 {
            let mut s = inserted(&pairs);
            let name = wall_face(&mut s, area);
            let (command, mut params) = changes(&json!(name), inward)[k].clone();
            params["name"] = json!("Moved");
            run(&mut s, command, params);
            run(&mut s, "solid.pattern.rectangular", json!({"features": ["Moved"], "dir1": [0, 1, 0], "count1": 2, "spacing1": 30}));
            let (got, want) = (volume_of_all(&mut s), 10_000.0 - 2.0 * area);
            assert!((got - want).abs() < 1e-6, "{command}, {area}: {got} for {want}");
        }
    }
}

/// `offset-face-between-touching-solids-0.73.0.sc` and `-0.64.0.sc`, saved by those releases: the tall box
/// first, the face at (10, 5, 5) moved in by 1, which was the tall box's, 4800; in the first one then a
/// shell of 1 open at that face, 488 and 3800 - 18 × 8 × 18. Each keeps that face, with nothing to say about it,
/// also when all of it is built again.
#[test]
fn a_move_between_touching_solids_saved_by_older_releases_keeps_its_face() {
    for (release, want) in [("0.73.0", 1696.0), ("0.64.0", 4800.0)] {
        let file = format!("src/tests/fixtures/offset-face-between-touching-solids-{release}.sc");
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(file);
        let mut s = Session { open_stale: Some(Box::new(|_| panic!("nothing view-only is shown"))), ..Session::default() };
        run(&mut s, "doc.open", json!({"path": path}));
        let saved = volume_of_all(&mut s);
        assert!((saved - want).abs() < 1e-6, "{release}: {saved} for {want}");
        let said = s.settle_recheck(true).join(" ");
        assert!(!said.contains("came out differently"), "{release}: {said}");
        let built = run(&mut s, "timeline.compute_all", json!({}));
        assert_eq!(built["errors"], 0, "{release}: {built}");
        let again = volume_of_all(&mut s);
        assert!((again - want).abs() < 1e-6, "{release}: {again} for {want}");
    }
}

/// #41481: a shell of 1 hollows every one of the boxes that touch, whichever comes first in the file:
/// each closed box keeps its volume less that of the box 1 further in all round, and one open at its
/// top is hollow up to there. One of them came out filled in, by the order of the boxes.
#[test]
fn a_shell_hollows_every_solid_that_touches_another() {
    let small: Cuboid = [[30.0, 0.0, 0.0], [38.0, 10.0, 10.0]];
    let size = |[low, high]: Cuboid| [0, 1, 2].map(|k| high[k] - low[k]);
    let wall = |cuboid: Cuboid, open: bool| {
        let [x, y, z] = size(cuboid);
        x * y * z - (x - 2.0) * (y - 2.0) * (z - if open { 1.0 } else { 2.0 })
    };
    let orders: [&[Cuboid]; 8] = [
        &[LOW, TALL],
        &[TALL, LOW],
        &[LOW, TALL, small],
        &[LOW, small, TALL],
        &[TALL, LOW, small],
        &[TALL, small, LOW],
        &[small, LOW, TALL],
        &[small, TALL, LOW],
    ];
    for order in orders {
        for open in std::iter::once(None).chain(order.iter().copied().map(Some)) {
            let mut s = inserted(order);
            let top = |[low, high]: Cuboid| json!([(low[0] + high[0]) / 2.0, 4.0, high[2]]);
            let faces: Vec<Value> = open.into_iter().map(top).collect();
            run(&mut s, "solid.shell", json!({"faces": faces, "body": "Import", "thickness": 1}));
            let want: f64 = order.iter().map(|cuboid| wall(*cuboid, open == Some(*cuboid))).sum();
            let got = volume_of_all(&mut s);
            assert!((got - want).abs() < 1e-6, "{order:?} open at {open:?}: {got} for {want}");
        }
    }
}

/// #41481: the walls of a shell to the outside, or half in and half out, stand on every face of two
/// boxes that touch over a part of their sides, whichever comes first in the file. Moved out by `d`,
/// the boxes of 10 are 10 + 2d wide and share 2d x (7 + 2d) x (7 + 2d). One of the two walls that lie
/// on each other was taken for the other and stayed where it was.
#[test]
fn a_shell_to_the_outside_has_walls_on_every_face_of_touching_solids() {
    let beside: Cuboid = [[10.0, 3.0, 3.0], [20.0, 13.0, 13.0]];
    for order in [[LOW, beside], [beside, LOW]] {
        for thickness in [0.3_f64, 0.7, 1.3] {
            for (direction, out) in [("outside", thickness), ("both", thickness / 2.0)] {
                let mut s = inserted(&order);
                run(&mut s, "solid.shell", json!({"faces": [], "body": "Import", "thickness": thickness, "direction": direction}));
                let outer = 2.0 * (10.0 + 2.0 * out).powi(3) - 2.0 * out * (7.0 + 2.0 * out).powi(2);
                let want = outer - 2.0 * (10.0 - 2.0 * (thickness - out)).powi(3);
                let got = volume_of_all(&mut s);
                assert!((got - want).abs() < 1e-6, "{order:?}, {thickness} {direction}: {got} for {want}");
            }
        }
    }
}

/// #41481: the low box opened at the wall it shares with the other, the walls outside, and the pick at
/// the centre of a triangle of the other's wall, where that wall's own sample would be: the opened face
/// is still the low box's. By hand: outside, the low box is 11 x 12 x 12 and the other 12 x 12 x 12,
/// which share 1 x 9 x 9. Inside, both are taken out, and 3 further through the opening, where of the
/// 8 x 8 beside the other's outer walls 7 x 7 is its own hollow. The kernel may refuse to make it.
#[test]
fn an_opened_face_between_touching_solids_is_no_other_solids_wall() {
    let beside: Cuboid = [[10.0, 3.0, 3.0], [20.0, 13.0, 13.0]];
    let want = 11.0 * 144.0 + 1728.0 - 81.0 - 2000.0 - 3.0 * (64.0 - 49.0);
    for order in [[LOW, beside], [beside, LOW]] {
        let mut s = inserted(&order);
        let faces = run(&mut s, "model.faces", json!({"body": "Import"}));
        // (both walls hold 100: the low box's has its middle at y = 5)
        let of_low = |f: &&Value| {
            let at = |k: usize| f["centroid"][k].as_f64().unwrap();
            (at(0) - 10.0).abs() < 1e-9 && (at(1) - 5.0).abs() < 1e-9 && (at(2) - 5.0).abs() < 1e-9
        };
        let name = faces["faces"].as_array().unwrap().iter().find(of_low).unwrap()["name"].clone();
        let third = 1.0 / 3.0;
        let ends = [(3.0 + 3.0 + 13.0) * third, (3.0 + 13.0 + 13.0) * third];
        for (y, z) in ends.into_iter().flat_map(|y| ends.map(|z| (y, z))) {
            let mut s = inserted(&order);
            let pick = json!({"point": [10.0, y, z], "name": name});
            let made = s.execute("solid.shell", &json!({"faces": [pick], "body": "Import", "thickness": 1, "direction": "outside"}));
            let got = volume_of_all(&mut s);
            let want = if made.is_ok() { want } else { 2000.0 };
            assert!((got - want).abs() < 1e-6, "{order:?} at {y}, {z}: {got} for {want}, {made:?}");
        }
    }
}
