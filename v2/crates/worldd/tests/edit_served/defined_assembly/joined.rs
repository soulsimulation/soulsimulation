//! Joined parts whose boxes stand into each other (#11642): a rail let into its post, as a creator's own plan has it. The
//! plan's joint sets the pair aside in the check before the clock as it does on the clock; without the joint, or with a part
//! of another pair, the same places are refused.
use super::*;

/// The plan with the rail 50 mm lower: it goes that far into the post's top.
fn let_in() -> String {
    let plan = PLAN.replace("-850,1900,0", "-850,1750,0");
    assert_ne!(plan, PLAN);
    plan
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

fn stand_in(live: &Live, site: Id, parts: [Id; 2]) {
    let (copy, _) = served_copy(&live.w);
    for (slot, part) in (1..).zip(parts) {
        assert_eq!(in_slot(copy.tree(), site, slot), Some(part), "slot {slot}");
    }
}

#[test]
fn i11642_joined_parts_that_stand_into_each_other_are_placed_and_moved() {
    let plan = let_in();
    let [post, span] = parts();
    let mut live = Live::start("live-joined");
    live.define(&plan);

    // Both in one edit, whose joint the world itself makes.
    let got = live.edit(vec![
        live.loose(1, &plan, 0, 0),
        seat(2, &post, Ref::New(1), 1),
        seat(3, &span, Ref::New(1), 2),
    ]);
    assert_eq!(got.kind, 1, "a post and the rail let into it: {got:?}");
    let (site, a, b) = (got.names[&1], got.names[&2], got.names[&3]);
    stand_in(&live, site, [a, b]);
    assert_eq!(joints(&live, a, b), 1, "joined");

    // One after the other.
    let got = live.edit(vec![
        live.loose(1, &plan, 6000, 0),
        seat(2, &post, Ref::New(1), 1),
    ]);
    assert_eq!(got.kind, 1, "a post alone: {got:?}");
    let (other, c) = (got.names[&1], got.names[&2]);
    let got = live.edit(vec![seat(1, &span, Ref::Node(other), 2)]);
    assert_eq!(got.kind, 1, "a rail let into the post there: {got:?}");
    let d = got.names[&1];
    stand_in(&live, other, [c, d]);
    assert_eq!(joints(&live, c, d), 1, "joined");

    // The whole of it a metre on, as it stands.
    let to = |live: &Live, dx, dz| {
        let Op::Place { at, .. } = live.loose(9, &plan, dx, dz) else {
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
    stand_in(&live, site, [a, b]);
    assert_eq!(joints(&live, a, b), 1, "and still joined");

    // One of the pair alone, out onto the ground: whichever the world says, it leaves no joint across the yard.
    let at = to(&live, 0, 6000);
    let got = live.edit(vec![Op::Move {
        node: Ref::Node(b),
        at,
    }]);
    println!("#11642: the rail alone: {got:?}");
    let (copy, _) = served_copy(&live.w);
    match got.kind {
        1 => {
            assert_eq!(in_slot(copy.tree(), site, 2), None);
            assert_eq!(joints(&live, a, b), 0, "taken out of its joint");
        }
        _ => {
            assert!(
                !got.reason.is_empty() && got.reason != "edit.overlaps-thing",
                "{got:?}"
            );
            stand_in(&live, site, [a, b]);
            assert_eq!(joints(&live, a, b), 1, "nothing was done");
        }
    }
}

#[test]
fn i11642_the_same_places_without_the_joint_are_refused() {
    let plan = let_in();
    let from = plan
        .find(
            r#",
         "joins""#,
        )
        .expect("the joins");
    let end = from + plan[from..].find("}]").expect("their end") + 2;
    let bare = format!("{}{}", &plan[..from], &plan[end..]);
    let [post, span] = parts();
    let mut live = Live::start("live-unjoined");
    live.define(&bare);
    let ops = |live: &Live| {
        vec![
            live.loose(1, &bare, 0, 0),
            seat(2, &post, Ref::New(1), 1),
            seat(3, &span, Ref::New(1), 2),
        ]
    };
    let got = live.edit(ops(&live));
    assert_eq!(got.reason, "edit.overlaps-thing", "{got:?}");
    // And a joined pair excuses nothing else that stands into one of them.
    live.define(&plan);
    let got = live.edit(vec![
        live.loose(1, &plan, 6000, 0),
        seat(2, &post, Ref::New(1), 1),
        seat(3, &span, Ref::New(1), 2),
        live.loose(4, &post, 6000, -1500),
    ]);
    assert_eq!(got.reason, "edit.overlaps-thing", "{got:?}");
}
