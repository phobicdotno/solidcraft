//! TEMP: do the further tries of tangency-labs/solidcraft#40519 build the refused cuts of #41462 and
//! #41194? (not to be merged)
#![allow(clippy::all, missing_docs)]
use solidcore_ops::boolean::boolean;
use solidcore_ops::session::{done_again_another_way, settling_choices, settling_contacts};
use solidcore_ops::{Body, BooleanOp, CheckLevel};

type Made = Result<Option<Body>, solidcore_ops::Error>;

/// The two bodies the last boolean of an exported case is handed, as the application hands them over.
fn exported(text: &str) -> (Body, Body) {
    let case: serde_json::Value = serde_json::from_str(text).unwrap();
    let last = case["calls"].as_array().unwrap().iter().rev();
    let cut = last
        .filter(|c| c["op"].as_str().unwrap().starts_with("boolean"))
        .next()
        .unwrap();
    let read = |i: usize| {
        let name = cut["inputs"][i].as_str().unwrap();
        let record = serde_json::from_value(case["bodies"][name]["record"].clone()).unwrap();
        Body::from_record(&record, true).unwrap().0
    };
    (read(0), read(1))
}

fn said(made: &Made) -> String {
    match made {
        Ok(Some(b)) => {
            let report = b.check(CheckLevel::All).unwrap();
            let volume = b.volume(1e-10).unwrap();
            let counts = b.counts().unwrap();
            if report.is_valid() {
                format!("BUILT {volume:.9} faces/edges/vertices {counts:?}")
            } else {
                let first: Vec<&str> = report
                    .text
                    .lines()
                    .map(|l| l.get(..60).unwrap_or(l))
                    .collect();
                format!("INVALID {volume:.9} {counts:?} {}", first.join(" | "))
            }
        }
        Ok(None) => "NOTHING".into(),
        Err(e) => format!(
            "REFUSED {}",
            e.to_string().chars().take(230).collect::<String>()
        ),
    }
}

fn stands(made: &Made) -> bool {
    made.as_ref().is_ok_and(|b| {
        b.as_ref()
            .is_none_or(|b| b.check(CheckLevel::All).unwrap().is_valid())
    })
}

#[test]
fn late_choices() {
    let names = solidcore::kernel::UpstreamFixes::NAMES.iter().copied();
    solidcore_ops::session::set_thread_fixes(names).unwrap();
    let smb = || {
        (
            Body::from_smb(include_bytes!("late_choices/a.smb").to_vec(), false).unwrap(),
            Body::from_smb(include_bytes!("late_choices/b.smb").to_vec(), false).unwrap(),
        )
    };
    let cases: Vec<(&str, (Body, Body))> = vec![
        ("41462 the hole, dumped", smb()),
        (
            "41462 the hole, its records",
            exported(include_str!("late_choices/hole.json")),
        ),
        (
            "41194 first cone",
            exported(include_str!("late_choices/cone-one.json")),
        ),
        (
            "41194 second cone",
            exported(include_str!("late_choices/cone-two.json")),
        ),
        (
            "41194 own 55",
            exported(include_str!("late_choices/cone-s55.json")),
        ),
        (
            "41194 own 63",
            exported(include_str!("late_choices/cone-s63.json")),
        ),
        (
            "41194 own 76",
            exported(include_str!("late_choices/cone-s76.json")),
        ),
        (
            "41194 own 113",
            exported(include_str!("late_choices/cone-s113.json")),
        ),
        (
            "41194 own 130",
            exported(include_str!("late_choices/cone-s130.json")),
        ),
    ];
    for (name, (a, b)) in &cases {
        let cut = || boolean(a.copy().unwrap(), b.copy().unwrap(), BooleanOp::Subtract);
        println!("CASE {name}: as it is: {}", said(&cut()));
        let mut tries = 0;
        let made = settling_choices(
            || {
                settling_contacts(
                    || {
                        tries += 1;
                        let made = cut();
                        println!(
                            "CASE {name}:   try {tries} (another way {}): {}",
                            done_again_another_way(),
                            said(&made)
                        );
                        made
                    },
                    stands,
                )
            },
            stands,
        );
        println!("CASE {name}: SETTLED after {tries} tries: {}", said(&made));
    }
}
