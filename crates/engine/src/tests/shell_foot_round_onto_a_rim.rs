use super::*;
use solidcraft_derive::json;

/// A disc of radius `disc`, from `low` to `40 - low`, its rims rounded by `rim`, with a pipe of radius `pipe`
/// out of its side whose foot is rounded by `foot`: the part of #41246, and what is hollow in it.
fn casing(low: f64, disc: f64, rim: f64, pipe: f64, foot: f64) -> Session {
    let (high, x) = (40.0 - low, 35.0);
    let mut s = Session::default();
    run(&mut s, "solid.cylinder", json!({"base": [0, 0, low], "axis": [0, 0, 1], "radius": disc, "height": high - low, "operation": "new"}));
    run(&mut s, "solid.fillet", json!({"edges": [[disc, 0, low], [disc, 0, high]], "radius": rim}));
    run(&mut s, "solid.cylinder", json!({"base": [x, 0, 20], "axis": [0, 1, 0], "radius": pipe, "height": 90, "operation": "join"}));
    run(&mut s, "solid.fillet", json!({"edges": [[x, (disc * disc - x * x).sqrt(), 20.0 + pipe]], "radius": foot}));
    s
}

/// #41246: the round at the pipe's foot is wider than the flat side beside the pipe, so it runs onto the
/// disc's rounded rims. Its shell was refused ("a face's surface cannot be extended past its edges as far
/// as the faces beside it need"). It is the part less the same part built with every size smaller by the
/// wall, but the round at the foot larger by it: a hollow made with no Shell. With a 2 mm round, which
/// stays on the flat side, it always was.
#[test]
fn a_part_whose_pipe_is_rounded_onto_its_rounded_rims_is_shelled() {
    for (foot, wall) in [(2.0, 4.0), (3.0, 4.0), (4.0, 2.0)] {
        let mut s = casing(0.0, 50.0, 6.0, 12.0, foot);
        let hollow = volume(&mut casing(wall, 50.0 - wall, 6.0 - wall, 12.0 - wall, foot + wall));
        let want = volume(&mut s) - hollow;
        run(&mut s, "solid.shell", json!({"faces": [[35, 90, 20]], "thickness": wall}));
        let got = volume(&mut s);
        assert!((got - want).abs() < 1e-3, "foot {foot}, wall {wall}: {got} against {want}");
    }
}
