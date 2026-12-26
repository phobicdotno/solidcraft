//! TEMP: diagnosis of a hole that ends where it touches a bore (not to be merged).
#![allow(clippy::all, missing_docs)]
use solidcore_ops::boolean::boolean;
use solidcore_ops::{make_box, make_cylinder, Body, BooleanOp};

fn part(step: f64) -> Body {
    let cut = |a: Body, b: Body, op| boolean(a, b, op).unwrap().unwrap();
    let block = make_box([-20.0, -20.0, -30.0], [40.0, 40.0, 60.0]).unwrap();
    // BORE: the bore's seam that many degrees round from the touch at (8, 0). The app's stands off it.
    let bore: f64 = std::env::var("BORE").map_or(0.0, |t| t.parse::<f64>().unwrap());
    let (sin, cos) = bore.to_radians().sin_cos();
    let bored = make_cylinder([0.0, 0.0, -60.0], 8.0, 120.0).unwrap();
    bored
        .transform(&[
            [cos, sin, 0.0, 0.0],
            [-sin, cos, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ])
        .unwrap();
    let bored = cut(block, bored, BooleanOp::Subtract);
    let lip = make_box([6.8, step, -30.0], [2.2, 3.0 - step, 60.0]).unwrap();
    cut(bored, lip, BooleanOp::Union)
}

/// The cylinder along x from x = -21 to 8, its seam turned round its axis by TURN degrees.
fn tool() -> Body {
    let turn: f64 = std::env::var("TURN").map_or(0.0, |t| t.parse::<f64>().unwrap());
    let (s, c) = turn.to_radians().sin_cos();
    let b = make_cylinder([0.0; 3], 9.0, 29.0).unwrap();
    b.transform(&[
        [0.0, c, s, 0.0],
        [0.0, -s, c, 0.0],
        [1.0, 0.0, 0.0, 0.0],
        [-21.0, 0.0, 0.0, 1.0],
    ])
    .unwrap();
    b
}

#[test]
fn one_hole() {
    // As the app runs, unless FIXES=0.
    if std::env::var("FIXES").map_or(true, |f| f != "0") {
        let names = solidcore::kernel::UpstreamFixes::NAMES.iter().copied();
        solidcore_ops::session::set_thread_fixes(names).unwrap();
    }
    let step: f64 = std::env::var("STEP").unwrap().parse().unwrap();
    let made = boolean(part(step), tool(), BooleanOp::Subtract);
    match made {
        Ok(Some(b)) => println!("STEP {step} BUILT {:.6}", b.volume(1e-10).unwrap()),
        Ok(None) => println!("STEP {step} NOTHING"),
        Err(e) => println!(
            "STEP {step} REFUSED {}",
            e.to_string().chars().take(90).collect::<String>()
        ),
    }
}
