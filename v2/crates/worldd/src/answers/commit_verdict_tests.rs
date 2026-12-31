use super::*;
use replica::encode::{Value, encode};
use replica::ids::{Hash, Purpose, Scope};
use replica::kinds::sizes::Size;
use replica::pose::{Frame, Pose, Quat, Support, Vec3};

/// A crew's part as the commit has it (#7584): a guard on the test world for a part that changes nothing, a guard of
/// each class of `prepared`, and two bodies standing on the open ground.
fn part_maps(prepared: &[Size]) -> (PartMaps, Vec<sim::edit::safety::Who>) {
    let w = testworld::generate(1, 0).expect("the test world");
    let imp = import_eden::load(&w.text).expect("the test world loads");
    let root = imp.nodes["world"];
    let v = Value::Map(BTreeMap::from([
        (
            1,
            Value::Bytes(Hash::of(Purpose::Fixture, b"souls/commit-verdict-test/1").to_bytes()),
        ),
        (2, Value::Bytes(replica::effects::schema_hash().to_bytes())),
        (3, Value::Bytes(root.scope().0.to_vec())),
        (4, root.to_value()),
        (5, Value::Uint(0)),
        (6, Value::Array(Vec::new())),
        (7, Value::Array(Vec::new())),
    ]));
    let header = replica::effects::Header::read(&encode(&v).unwrap()).unwrap();
    let bytes = encode(&Value::Map(BTreeMap::from([
        (1, Value::Bytes(header.hash().to_bytes())),
        (2, Value::Array(Vec::new())),
    ])))
    .unwrap();
    let part = replica::effects::Part::read(&bytes).expect("a part");
    let ground = imp.nodes["ground"];
    let guard =
        || sim::edit::safety::guard(&imp.tree, &header, Some(ground), &part).expect("a guard");
    let id = |n| Id::new(Scope([0x75; 16]), n).expect("an id");
    let who: Vec<sim::edit::safety::Who> = (1..=2)
        .map(|n| sim::edit::safety::Who {
            soul: id(n),
            body: id(100 + n),
            pose: Pose {
                frame: Frame {
                    node: ground,
                    slot: None,
                },
                position: Vec3::new(n as i64 * 3_000_000, 0, 0),
                orientation: Quat::IDENTITY,
                support: Support::Surface {
                    surface: ground,
                    height: 0,
                },
            },
            has: sim::routes::HANDS,
            crossing: None,
            rise: None,
            held_at: None,
        })
        .collect();
    let maps = PartMaps {
        ground_check: None,
        maps: None,
        guard: guard(),
        class_guards: prepared.iter().map(|s| (*s, guard())).collect(),
        souls: who.clone(),
        holders: BTreeSet::new(),
    };
    (maps, who)
}

#[test]
fn i9320_a_put_and_an_unmapped_landing_recheck_in_either_order() {
    use GroundCheck::{Put, UnmappedLanding};
    for (first, second, fresh) in [
        (Put(7), UnmappedLanding(7), UnmappedLanding(10)),
        (UnmappedLanding(7), Put(7), Put(10)),
    ] {
        let mut writes = GroundWrites::default();
        writes.current(first).unwrap();
        writes.current(second).unwrap();
        writes.written(first, 10);
        let stale = writes.current(second).unwrap_err();
        assert!(prepared_again(stale.name));
        assert!(!set_down_on_the_clock(&stale.into()));
        writes.current(fresh).unwrap();
    }
}

#[test]
fn part_check_hook_does_not_count_the_off_surface_fallback_as_prepared_maps() {
    let (part, _) = part_maps(&[Size::Small]);
    assert!(
        part.maps.is_none(),
        "the accepted fallback retains guards without maps"
    );
    assert!(!part_maps_prepared(&Ok(Some(part))));
    assert!(!part_maps_prepared(&Ok(None)));
}

/// #7584: at its commit a crew's part refuses a body whose class has no prepared guard (one it took after the
/// check) by name, `edit.class-unchecked`, as an edit's commit does, naming the body and claiming no unsafe body;
/// and that refusal is prepared again with the classes as they are, so a landing is never set down unchecked. A body
/// of a class with a guard, or of none named (standard), is judged as before.
#[test]
fn a_body_of_a_class_with_no_guard_is_refused_by_name_and_prepared_again() {
    let (maps, who) = part_maps(&[Size::Small]);
    let classes = |size: Size| BTreeMap::from([(who[1].body, size)]);
    let judged = |c: &BTreeMap<Id, Size>| maps.commit_verdict(&who, c);
    assert!(judged(&BTreeMap::new()).is_ok(), "all standard");
    assert!(
        judged(&classes(Size::Small)).is_ok(),
        "a small body: its guard"
    );
    let e = judged(&classes(Size::Large)).expect_err("a large body: no guard for its class");
    assert_eq!(e.name, "edit.class-unchecked", "{e}");
    assert!(
        e.detail.contains(&replica::world_model::show(who[1].body)),
        "names the body: {}",
        e.detail
    );
    assert!(e.unsafe_bodies.is_empty(), "no unsafe body is claimed");
    assert!(
        prepared_again(e.name),
        "prepared again, not set down unchecked"
    );
    assert!(prepared_again("edit.stale") && prepared_again("edit.body-stale"));
    assert!(
        !prepared_again("edit.would-bury"),
        "an unsafe verdict is not"
    );
}

/// #8744: a refusal for a world that changed while the act was prepared always says its next step, last, within
/// the answer's bytes: with no words of its own, with old words that named none, and with words too long to fit.
/// Words that already say a next step, and any other refusal's, are as they were.
#[test]
fn i8744_a_stale_refusal_always_ends_with_its_next_step() {
    assert_eq!(
        said("edit.body-stale", "").as_deref(),
        Some(format!("{STALE}{ASK_AGAIN}").as_str())
    );
    assert_eq!(
        said("edit.stale", "").as_deref(),
        Some(format!("{STALE}{LOOK_AGAIN}").as_str())
    );
    assert_eq!(
        said("edit.stale", "the prepared map changed").as_deref(),
        Some("the prepared map changed; next: look again (describe), then ask again")
    );
    // A change of body, with words of its own or none.
    assert_eq!(
        said("body-change-stale", "").as_deref(),
        Some(format!("{STALE}{ASK_AGAIN}").as_str())
    );
    assert_eq!(
        said("body-change-stale", "the body changed").as_deref(),
        Some("the body changed; next: ask again")
    );
    // Words that only mention a step part way are not taken for ending with it.
    assert_eq!(
        said("edit.body-stale", "next: ask again was said before").as_deref(),
        Some("next: ask again was said before; next: ask again")
    );
    for long in [
        "x".repeat(400),
        "é".repeat(200),
        format!("x{}", "汉".repeat(150)),
    ] {
        for (name, step) in [("edit.stale", LOOK_AGAIN), ("edit.body-stale", ASK_AGAIN)] {
            let cut = said(name, &long).unwrap();
            assert!(
                cut.ends_with(step) && cut.len() <= replica::intents::DETAIL_MOST,
                "{cut}"
            );
        }
    }
    let moved = sim::controller::BODY_MOVED;
    assert_eq!(said("edit.body-stale", moved).as_deref(), Some(moved));
    assert!(moved.len() <= replica::intents::DETAIL_MOST && moved.ends_with("next: ask again"));
    assert_eq!(said("edit.would-bury", "").as_deref(), None);
    assert_eq!(said("out-of-reach", "far").as_deref(), Some("far"));
}

/// #7584: a landing whose retries have run out (`Engine::retry` false, so its refusal stands) is set down on the
/// clock unjudged only for a reason no body check would change; still stale or of an unchecked class, or with bodies
/// in its way, its carriers keep holding.
#[test]
fn a_landing_past_its_retries_is_never_set_down_unjudged_for_a_stale_map_or_an_unchecked_class() {
    let (maps, who) = part_maps(&[]);
    let refused = |name: &'static str| {
        crate::setdown::PartRefusal::from(Refusal {
            name,
            detail: String::new(),
        })
    };
    let unchecked = maps
        .commit_verdict(&who, &BTreeMap::from([(who[0].body, Size::Giant)]))
        .expect_err("no guard for its class");
    assert!(
        !set_down_on_the_clock(&unchecked),
        "an unchecked class: held"
    );
    for name in [
        "edit.stale",
        "edit.body-stale",
        "carry.lowering-occupied",
        engine::driven::GROUND_IN_USE,
    ] {
        assert!(!set_down_on_the_clock(&refused(name)), "{name}: held");
    }
    let mut in_the_way = refused("edit.would-bury");
    in_the_way.unsafe_bodies = vec![replica::edit::Unsafe {
        name: "edit.would-bury",
        soul: who[0].soul,
        node: who[0].body,
        at: who[0].pose.position,
        thing: None,
        slot: None,
        place_unknown: false,
    }];
    assert!(
        !set_down_on_the_clock(&in_the_way),
        "a body in its way: it waits"
    );
    for name in ["part-unwritten", "carry.landing-state", "part.unsafe-check"] {
        assert!(
            set_down_on_the_clock(&refused(name)),
            "{name}: set down on the clock"
        );
    }
}
