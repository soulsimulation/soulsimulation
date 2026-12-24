//! Finding out: the walk to a desk that was answered done with its Soul 3.9 m away.
use super::named_things::{At, Room, room_of};
use super::*;

const DESK: &str = r#"{ "format": "souls-entry/1", "kind": "test:desk", "owner": "thing",
  "motion": { "how": "fixed" }, "loose": { "ever": true },
  "slots": { "page": { "admits": "thing", "kinds": ["test:book"], "most": 1, "at_mm": [0, 750, 0],
    "stand": "writer" } },
  "points": { "writer": { "role": "stand", "at_mm": [0, 0, 700], "yaw_mdeg": 180000 } },
  "geometry": { "bounds_mm": [1400, 750, 700], "solids_mm": [[0, 0, 700, 350, 0, 0, 750]] } }"#;
const BOOK: &str = r#"{ "format": "souls-entry/1", "kind": "test:book", "owner": "thing",
  "motion": { "how": "one_hand" }, "loose": { "ever": true }, "geometry": { "bounds_mm": [460, 60, 320] } }"#;

fn say(r: &Room, what: &str) {
    println!(
        "SCENE {what}: {:?}",
        stand_now(&r.w, r.w.souls[0], r.w.souls[1])
    );
}

fn ends(r: &Room) {
    for p in logged(&r.w) {
        for e in p.effects.iter() {
            for ev in e.events.iter().flatten() {
                if ev.name.as_str() == answers::MOVE_ENDED {
                    let how = match ev.fields.get(&2) {
                        Some(Value::Bytes(b)) => String::from_utf8_lossy(b).into_owned(),
                        other => format!("{other:?}"),
                    };
                    println!(
                        "SCENE end {how} away {:?} by {:?} at {}",
                        ev.fields.get(&7),
                        ev.fields.get(&11),
                        e.envelope.at
                    );
                }
            }
        }
    }
}

async fn scene(tag: &str, page: bool) {
    let kinds = [("desk", DESK), ("book", BOOK)];
    let mut things = vec![
        ("desk", "test:desk", At::Ground(-30, 27)),
        ("bare", "test:desk", At::Ground(-26, 27)),
    ];
    if page {
        things.push(("book", "test:book", At::In("desk", 0)));
    }
    things.extend([
        ("one", "eden:coffee_mug", At::Ground(-30, 31)),
        ("two", "eden:coffee_mug", At::Ground(-29, 31)),
        ("three", "eden:coffee_mug", At::Ground(-28, 31)),
    ]);
    let mut r = room_of(tag, &kinds, &things).await;
    say(&r, "start");
    for (cup, desk) in [("one", "bare"), ("two", "bare"), ("three", "desk")] {
        r.done(0, "eden:take", cup, &[]);
        say(&r, &format!("{tag}: took {cup}"));
        r.done(0, "eden:walk", desk, &[]);
        say(&r, &format!("{tag}: walked to {desk}"));
        let free = std::collections::BTreeMap::from([
            (1, Value::Text(Name::new("place:on").unwrap())),
            (2, r.made[desk].to_value()),
        ]);
        let got = r.set_down(0, cup, free);
        println!("SCENE {tag}: {cup} on {desk}: {got:?}");
    }
    ends(&r);
}

#[tokio::test(flavor = "multi_thread")]
async fn n4_scene_with_a_book() {
    scene("n4-book", true).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn n4_scene_bare() {
    scene("n4-bare", false).await;
}
