//! #9142: a `hand_over` point is where one apart from a load's crew takes it over on its way. The carry passes it over:
//! with it or without it a load has the same grips, the same places for its carriers and the same holds.
use replica::ids::{Id, Scope};
use replica::pose::Vec3;
use replica::rules::json::{self, Value};
use sim::activity::carry::{
    Load,
    grips::{Hold, assign, grips_of, hand_overs_of},
};

fn id(n: u64) -> Id {
    Id::new(Scope([7; 16]), n).unwrap()
}

/// `entry` without its `hand_over` points.
fn without(entry: &Value) -> Value {
    let Value::Obj(sections) = entry else {
        panic!("an entry")
    };
    let kept = |(k, v): &(String, Value)| match v {
        Value::Obj(points) if k == "points" => (
            k.clone(),
            Value::Obj(
                points
                    .iter()
                    .filter(|p| p.1.get("role").and_then(Value::str) != Some("hand_over"))
                    .cloned()
                    .collect(),
            ),
        ),
        _ => (k.clone(), v.clone()),
    };
    Value::Obj(sections.iter().map(kept).collect())
}

/// Who holds what of `entry`'s load, its two ends and a side at each grip between.
fn holds(entry: &Value) -> Vec<Hold> {
    let load = Load::of(entry).unwrap();
    let [back, front] = load.places();
    let sides: Vec<(Id, [i64; 2])> = (3..)
        .zip(load.side_places())
        .map(|(n, p)| (id(n), p))
        .collect();
    assert!(back < 0 && front > 0);
    let grips = grips_of(entry).unwrap();
    assign(&grips, &load, load.held().unwrap(), id(1), id(2), &sides).unwrap()
}

#[test]
fn i9142_a_carry_passes_over_where_one_apart_takes_the_load() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../content/kinds/construction");
    for (file, names) in [("two_by_four", 4), ("plywood_sheet", 4), ("deck_beam", 0)] {
        let text = std::fs::read_to_string(root.join(format!("{file}.json"))).unwrap();
        let entry = json::parse(&text).unwrap();
        let before = without(&entry);
        let over = hand_overs_of(&entry).unwrap();
        assert_eq!(over.len(), names, "{file}");
        assert!(hand_overs_of(&before).unwrap().is_empty());
        assert_eq!(Load::of(&entry).unwrap(), Load::of(&before).unwrap());
        assert_eq!(grips_of(&entry).unwrap(), grips_of(&before).unwrap());
        assert_eq!(holds(&entry), holds(&before), "{file}");
        assert!(over.iter().all(|g| g.at != Vec3::ZERO));
        // Each end has as many: whichever end goes in first, somebody apart can take it.
        let left = over.iter().filter(|g| g.at.x < 0).count();
        assert_eq!(2 * left, over.len(), "{file}");
    }
}
