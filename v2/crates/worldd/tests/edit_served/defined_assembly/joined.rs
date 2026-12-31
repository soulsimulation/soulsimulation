//! Joined parts whose boxes stand into each other (#11642): a rail let into its post, as a creator's own plan has it. The
//! plan's joints set the pairs aside in the check before the clock as they do on the clock, and nothing else.
use super::*;

const FRAME: &str = r#"{
  "format":"souls-entry/1","kind":"atelier:frame","owner":"thing",
  "slots":{
    "a":{"admits":"thing","kinds":["atelier:leg"],"most":1,"at_mm":[0,0,-1500]},
    "b":{"admits":"thing","kinds":["atelier:leg"],"most":1,"at_mm":[0,0,1500]},
    "l":{"admits":"thing","kinds":["atelier:beam"],"most":1,"at_mm":[-850,1750,0],
         "joins":[{"to":"a","own":"end_l","its":"seat_front_l"},{"to":"b","own":"end_r","its":"seat_back_l"}]},
    "r":{"admits":"thing","kinds":["atelier:beam"],"most":1,"at_mm":[850,1750,0],
         "joins":[{"to":"a","own":"end_l","its":"seat_front_r"},{"to":"b","own":"end_r","its":"seat_back_r"}]}
  },
  "children":{"build":{"kind":"mars:carry_activity","most":1}},
  "geometry":{"bounds_mm":[1900,1850,3100]},
  "motion":{"how":"fixed"},
  "loose":{"ever":true}
}"#;

/// The frame's own parts: the bent and the rail of a shade, the rail with a box, which its place in [`FRAME`] puts 50 mm into
/// the posts' tops.
fn own_parts() -> [String; 2] {
    let read = |file: &str| {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds/carpentry");
        std::fs::read_to_string(path.join(file))
            .unwrap()
            .replace("mars:timber_bent", "atelier:leg")
            .replace("mars:timber_rail", "atelier:beam")
    };
    let bare = r#""geometry": {"#;
    let beam = read("timber_rail.json");
    assert_eq!(beam.matches(bare).count(), 1);
    let boxed = format!(r#"{bare}"solids_mm": [[0, 0, 50, 1550, 0, 0, 100]], "#);
    [read("timber_bent.json"), beam.replace(bare, &boxed)]
}

/// The frame with its four parts, `dx`, `dz` mm from the yard's middle.
fn whole(live: &Live, dx: i64, dz: i64) -> Vec<Op> {
    let [leg, beam] = own_parts();
    vec![
        live.loose(1, FRAME, dx, dz),
        seat(2, &leg, Ref::New(1), 1),
        seat(3, &leg, Ref::New(1), 2),
        seat(4, &beam, Ref::New(1), 3),
        seat(5, &beam, Ref::New(1), 4),
    ]
}

fn seat(name: u64, record: &str, site: Ref, slot: u64) -> Op {
    Op::Place {
        name,
        kind: full(record),
        parent: site,
        at: in_place(slot),
        audience: Audience::Everyone,
        fields: BTreeMap::new(),
    }
}

fn in_place(slot: u64) -> Spot {
    Spot {
        slot: Some(slot),
        position: Vec3::ZERO,
        orientation: Quat::IDENTITY,
        support: Support::Slot,
    }
}

/// The links between two things.
fn joints(live: &Live, a: Id, b: Id) -> usize {
    let (copy, _) = served_copy(&live.w);
    let tree = copy.tree();
    let links = tree.links_at(a).iter();
    links
        .filter(|e| {
            tree.link(e.link)
                .is_some_and(|(_, ends, ..)| ends.contains(&a) && ends.contains(&b))
        })
        .count()
}

fn stand_in(live: &Live, site: Id, parts: [Id; 4]) {
    let (copy, _) = served_copy(&live.w);
    for (slot, part) in (1..).zip(parts) {
        assert_eq!(in_slot(copy.tree(), site, slot), Some(part), "slot {slot}");
    }
    let [a, b, l, r] = parts;
    for (x, y) in [(a, l), (b, l), (a, r), (b, r)] {
        assert_eq!(joints(live, x, y), 1, "joined");
    }
}

#[test]
fn i11642_joined_parts_that_stand_into_each_other_are_placed_and_moved() {
    let mut live = Live::start("live-joined");
    for record in own_parts() {
        live.define(&record);
    }
    live.define(FRAME);

    // All in one edit, whose joints the world itself makes.
    let got = live.edit(whole(&live, 0, 0));
    assert_eq!(got.kind, 1, "a frame with its rails let in: {got:?}");
    let site = got.names[&1];
    let parts = [2, 3, 4, 5].map(|n| got.names[&n]);
    stand_in(&live, site, parts);

    // The whole of it a metre on, as it stands.
    let to = |live: &Live, dx, dz| {
        let Op::Place { at, .. } = live.loose(9, FRAME, dx, dz) else {
            unreachable!()
        };
        at
    };
    let at = to(&live, 0, 1000);
    let got = live.edit(vec![Op::Move {
        node: Ref::Node(site),
        at,
    }]);
    assert_eq!(got.kind, 1, "the whole moved: {got:?}");
    stand_in(&live, site, parts);

    // A part of it alone, out of its place: refused for what is so, the frame it stays in takes no loose part.
    let at = to(&live, 0, 8000);
    let got = live.edit(vec![Op::Move {
        node: Ref::Node(parts[2]),
        at,
    }]);
    println!("#11642: a rail alone: {got:?}");
    assert_eq!(got.reason, "edit.child-not-admitted", "{got:?}");
    stand_in(&live, site, parts);

    // The joints excuse nothing else: a loose leg through a rail of it.
    let [leg, _] = own_parts();
    let got = live.edit(vec![live.loose(1, &leg, 0, 1000)]);
    println!("#11642: a leg through the rails: {got:?}");
    assert_eq!(got.reason, "edit.overlaps-thing", "{got:?}");
    // Nor can it be meant so (#11654): nothing goes through a build.
    assert!(!got.detail.contains("if meant so"), "{got:?}");
}
