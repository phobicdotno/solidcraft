use super::*;

/// The volume of each body, in order.
fn volumes(s: &mut Session) -> Vec<f64> {
    let measured = run(s, "inspect.measure", json!({}));
    measured["bodies"].as_array().unwrap().iter().map(|b| b["volume_mm3"].as_f64().unwrap()).collect()
}

#[track_caller]
fn near(got: &[f64], want: [f64; 2], what: &str) {
    assert!(got.len() == 2 && got.iter().zip(want).all(|(got, want)| (got - want).abs() < 1e-6), "{what}: {got:?} for {want:?}");
}

/// #41481: `shells-of-touching-boxes-0.73.0.sc`, saved by SolidCraft 0.73.0 (`solidcraft-cli run
/// --save`): two STEP files, each of one body of two boxes with a wall on one another, shelled by 1
/// with no face open. The first is 10 x 10 x 10 beside 20 x 10 x 20, its walls inside: 488 and 1408
/// by hand, but 0.73.0 filled the first box, 512 more. The second is 10 x 10 x 10 with another of
/// that size beside it, 3 to the side and 3 up, its walls outside: 12 x 12 x 12 twice, less the
/// 2 x 9 x 9 they share and the two boxes, is 1294, and 0.73.0 left 63 of it out. Opened, both are
/// shown as saved and said to come out differently; undo shows the rebuild.
#[test]
fn shells_of_touching_boxes_0_73_0_got_wrong_say_so_when_opened() {
    let (saved, by_hand) = ([2408.0, 1231.0], [1896.0, 1294.0]);
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/tests/fixtures/shells-of-touching-boxes-0.73.0.sc");
    let mut s = Session { open_stale: Some(Box::new(|_| panic!("nothing view-only is shown"))), ..Session::default() };
    run(&mut s, "doc.open", json!({"path": path}));
    near(&volumes(&mut s), saved, "as saved");
    let said = s.settle_recheck(true).join(" ");
    assert!(said.contains("came out differently"), "{said}");
    near(&volumes(&mut s), saved, "kept");
    run(&mut s, "edit.undo", json!({}));
    near(&volumes(&mut s), by_hand, "rebuilt");

    // the second one's walls half inside: 11 x 11 x 11 twice less the 1 x 8 x 8 they share, less
    // 9 x 9 x 9 twice
    let shell = s.model.doc.features.iter().find(|f| f.name == "Shell2").unwrap().id;
    run(&mut s, "timeline.edit", json!({"id": shell, "direction": "both"}));
    near(&volumes(&mut s), [1896.0, 1140.0], "to both sides");
    run(&mut s, "timeline.edit", json!({"id": shell, "direction": "inside"}));
    near(&volumes(&mut s), [1896.0, 976.0], "inside");
}
