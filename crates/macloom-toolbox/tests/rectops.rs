//! `rectops`' records, recorded on the real ROM and System, held to
//! `quickdraw::rect` rule by rule.
//!
//! An interim test: the oracle's replay runs the probe's own binary on
//! MacLoom (`oracle/README.md`, "Replay"), which needs the 68000 core
//! (`ROADMAP.md`, phases 1 and 2). Until then this rebuilds each call from
//! the probe's source (`oracle/probes/rectops.c`) and asks the Rust rules
//! the same question, so the rules are held to the fixture from the start.

use macloom_toolbox::quickdraw::rect::{Point, Rect};

/// `make(top, left, bottom, right)`, as the probe writes its rectangles.
fn make(top: i16, left: i16, bottom: i16, right: i16) -> Rect {
    Rect {
        top,
        left,
        bottom,
        right,
    }
}

/// A record's result, as the probe writes it: `answer,top:left:bottom:right`.
fn result(answer: bool, r: Rect) -> String {
    format!(
        "{},{}:{}:{}:{}",
        i32::from(answer),
        r.top,
        r.left,
        r.bottom,
        r.right
    )
}

/// What MacLoom answers for each of the probe's calls, by function and args.
fn answer(function: &str, args: &str) -> Option<String> {
    let a = make(0, 0, 10, 10);
    let sect = |b: Rect| {
        let (r, any) = a.intersect(&b);
        result(any, r)
    };
    let inset = |mut r: Rect, dh, dv| {
        r.inset(dh, dv);
        result(false, r)
    };
    let ptin = |v, h| result(a.contains(Point { v, h }), a);
    let pt2 = |v1, h1, v2, h2| {
        result(
            false,
            Rect::from_points(Point { v: v1, h: h1 }, Point { v: v2, h: h2 }),
        )
    };
    Some(match (function, args) {
        ("sect", "overlap") => sect(make(5, 5, 15, 15)),
        ("sect", "touching") => sect(make(0, 10, 10, 20)),
        ("sect", "apart") => sect(make(20, 20, 30, 30)),
        ("sect", "empty") => sect(make(3, 3, 8, 3)),
        ("sect", "same") => sect(a),
        ("union", "apart") => result(false, a.union(&make(20, 20, 30, 30))),
        ("union", "empty") => result(false, a.union(&make(40, 40, 50, 30))),
        ("union", "both-empty") => result(false, make(40, 40, 50, 30).union(&make(5, 5, 5, 5))),
        ("empty", "ordinary") => result(a.is_empty(), a),
        ("empty", "flat") => result(make(0, 0, 0, 10).is_empty(), make(0, 0, 0, 10)),
        ("empty", "inverted") => result(make(10, 10, 0, 0).is_empty(), make(10, 10, 0, 0)),
        ("inset", "shrunk") => inset(a, 2, 3),
        ("inset", "grown") => inset(a, -2, -3),
        ("inset", "to-nothing") => inset(a, 5, 0),
        ("inset", "past-nothing") => inset(a, 6, 0),
        ("inset", "one-left") => inset(make(0, 0, 10, 11), 5, 0),
        ("offset", "moved") => {
            let mut r = a;
            r.offset(3, -4);
            result(false, r)
        }
        ("offset", "wrapped") => {
            let mut r = make(32760, 32760, 32766, 32766);
            r.offset(10, 10);
            result(false, r)
        }
        // EqualRect of a rectangle with itself, as the probe asks it.
        #[allow(clippy::eq_op)]
        ("equal", "same") => result(a == a, a),
        ("equal", "empties") => result(make(5, 5, 5, 5) == make(0, 0, 0, 0), make(5, 5, 5, 5)),
        ("ptin", "top-left") => ptin(0, 0),
        ("ptin", "bottom-right") => ptin(9, 9),
        ("ptin", "bottom-edge") => ptin(10, 5),
        ("ptin", "right-edge") => ptin(5, 10),
        ("ptin", "above") => ptin(-1, 5),
        ("ptin", "left-of") => ptin(5, -1),
        ("pt2rect", "ordered") => pt2(1, 2, 30, 40),
        ("pt2rect", "reversed") => pt2(30, 40, 1, 2),
        ("pt2rect", "crossed") => pt2(1, 40, 30, 2),
        ("pt2rect", "same") => pt2(5, 6, 5, 6),
        ("pt2rect", "line") => pt2(5, 6, 5, 60),
        ("pt2rect", "negative") => pt2(-10, 20, 10, -20),
        _ => return None,
    })
}

#[test]
fn every_record_agrees() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../oracle/fixtures/rectops.json"
    );
    let fixture: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let records = fixture["records"].as_array().unwrap();
    assert!(!records.is_empty());
    let mut disagreed = Vec::new();
    for r in records {
        let (function, args, recorded) = (
            r["function"].as_str().unwrap(),
            r["args"].as_str().unwrap(),
            r["result"].as_str().unwrap(),
        );
        let ours =
            answer(function, args).unwrap_or_else(|| panic!("no rule asked for {function} {args}"));
        if ours != recorded {
            disagreed.push(format!(
                "{function} {args}: recorded {recorded}, MacLoom {ours}"
            ));
        }
    }
    assert!(
        disagreed.is_empty(),
        "{} of {} records disagree:\n{}",
        disagreed.len(),
        records.len(),
        disagreed.join("\n")
    );
}
