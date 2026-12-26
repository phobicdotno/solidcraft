//! TEMP: diagnosis of a hole that ends where it touches a bore (not to be merged).
#![allow(clippy::all, missing_docs)]
use solidcore_ops::boolean::boolean;
use solidcore_ops::sweep::{extrude, Curve, DraftCorner};
use solidcore_ops::{make_box, make_cylinder, Body, BooleanOp};

const SEAM: f64 = 0.6131;

/// As the application makes a cylinder: a circle from its seam, extruded.
fn round(center: [f64; 3], axis: [f64; 3], reference: [f64; 3], radius: f64, length: f64) -> Body {
    let circle = Curve::Arc {
        center,
        axis,
        reference,
        radius,
        start: SEAM,
        end: SEAM + std::f64::consts::TAU,
    };
    extrude(&[circle], axis, length, 0.0, DraftCorner::default(), true).unwrap()
}

/// As the application makes a box: a rectangle extruded up from its low corner.
fn block(low: [f64; 3], size: [f64; 3]) -> Body {
    let [x, y, z] = low;
    let [dx, dy, dz] = size;
    let at = [
        [x, y, z],
        [x + dx, y, z],
        [x + dx, y + dy, z],
        [x, y + dy, z],
    ];
    let lines: Vec<Curve> = (0..4)
        .map(|i| Curve::Line {
            start: at[i],
            end: at[(i + 1) % 4],
        })
        .collect();
    extrude(
        &lines,
        [0.0, 0.0, 1.0],
        dz,
        0.0,
        DraftCorner::default(),
        true,
    )
    .unwrap()
}

fn operands(step: f64) -> (Body, Body) {
    let made = std::env::var("BODY").unwrap_or_default();
    let lip = ([6.8, step, -30.0], [2.2, 3.0 - step, 60.0]);
    let cut = |a: Body, b: Body, op| boolean(a, b, op).unwrap().unwrap();
    let plate = ([-20.0, -20.0, -30.0], [40.0, 40.0, 60.0]);
    match made.as_str() {
        // what the application handed over, for the step 0.0125 alone
        "smb" => (
            Body::from_smb(include_bytes!("hole_touch/a.smb").to_vec(), false).unwrap(),
            Body::from_smb(include_bytes!("hole_touch/b.smb").to_vec(), false).unwrap(),
        ),
        // the same with the lip's two side faces ending at their own edges, not at x = 9
        "trim" => {
            let mut a = include_bytes!("hole_touch/a.smb").to_vec();
            let (low, high) = (7.9999902343690374_f64, 7.416198487095663_f64);
            for (value, places) in [
                (low - 6.8, &[1858, 24764, 24946, 24954][..]),
                (low, &[24882, 24906][..]),
                (9.0 - high, &[2034, 25408, 25582, 25590][..]),
                (high, &[25486, 25510][..]),
            ] {
                for &at in places {
                    a[at..at + 8].copy_from_slice(&value.to_le_bytes());
                }
            }
            (
                Body::from_smb(a, false).unwrap(),
                Body::from_smb(include_bytes!("hole_touch/b.smb").to_vec(), false).unwrap(),
            )
        }
        "extrude" => {
            let bore = round(
                [0.0, 0.0, -60.0],
                [0.0, 0.0, 1.0],
                [1.0, 0.0, 0.0],
                8.0,
                120.0,
            );
            let bored = cut(block(plate.0, plate.1), bore, BooleanOp::Subtract);
            (
                cut(bored, block(lip.0, lip.1), BooleanOp::Union),
                round(
                    [-21.0, 0.0, 0.0],
                    [1.0, 0.0, 0.0],
                    [0.0, 1.0, 0.0],
                    9.0,
                    29.0,
                ),
            )
        }
        _ => {
            let bore = make_cylinder([0.0, 0.0, -60.0], 8.0, 120.0).unwrap();
            let bored = cut(
                make_box(plate.0, plate.1).unwrap(),
                bore,
                BooleanOp::Subtract,
            );
            let hole = make_cylinder([0.0; 3], 9.0, 29.0).unwrap();
            hole.transform(&[
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [1.0, 0.0, 0.0, 0.0],
                [-21.0, 0.0, 0.0, 1.0],
            ])
            .unwrap();
            (
                cut(bored, make_box(lip.0, lip.1).unwrap(), BooleanOp::Union),
                hole,
            )
        }
    }
}

#[test]
fn one_hole() {
    // As the app runs, unless FIXES=0.
    if std::env::var("FIXES").map_or(true, |f| f != "0") {
        let names = solidcore::kernel::UpstreamFixes::NAMES.iter().copied();
        solidcore_ops::session::set_thread_fixes(names).unwrap();
    }
    let step: f64 = std::env::var("STEP").unwrap().parse().unwrap();
    let (a, b) = operands(step);
    let tols = format!(
        "tol {:e} {:e}",
        a.tolerance().unwrap(),
        b.tolerance().unwrap()
    );
    // what is said before this line is of the part's own making
    eprintln!("THE HOLE");
    match boolean(a, b, BooleanOp::Subtract) {
        Ok(Some(b)) => println!("STEP {step} {tols} BUILT {:.6}", b.volume(1e-10).unwrap()),
        Ok(None) => println!("STEP {step} {tols} NOTHING"),
        Err(e) => println!(
            "STEP {step} {tols} REFUSED {}",
            e.to_string().chars().take(170).collect::<String>()
        ),
    }
}
