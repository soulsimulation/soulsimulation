//! What the ground holds and stands on a deck is come to on the deck (#11484): in a world as it is, with nothing written
//! for it; and what a creator puts there from now on is the deck's own.

use super::*;
use crate::edit_places::{on_decks_of, on_floor};
use crate::on_decks::with_things_on_decks;
use replica::schedule::F_COURSE;
use skills::form_runner::REACH;

/// A thing with a place to sit, taken from 450 mm before it, and one that another thing goes on.
const SEATED: &[u8] = br#"{"format":"souls-entry/1","kind":"way:seated","owner":"thing","points":{"front":{"role":"stand","at_mm":[0,0,450]}},"slots":{"rest":{"admits":"body","posture":"sit","most":1,"at_mm":[0,450,0],"stand":"front"},"top":{"admits":"thing","kinds":["way:plain"],"most":1,"at_mm":[0,450,0]}},"geometry":{"bounds_mm":[400,450,400]}}"#;

/// Where one stands to sit on it, in its frame.
const FRONT: Vec3 = Vec3 {
    x: 0,
    y: 0,
    z: 450_000,
};

/// Straight over the stream, and far from everything over dry ground, mm.
const ACROSS: [[i64; 2]; 2] = [[-66_500, 60_000], [-53_500, 60_000]];
const FAR: [[i64; 2]; 2] = [[-115_000, 100_000], [-25_000, 100_000]];

impl W {
    /// A thing of `kind` as operation `name`, held by `on`, at `at` in its frame.
    fn put(&self, name: u64, kind: &str, on: Id, at: Vec3) -> Op {
        let mut op = self.place((name, on), kind, BTreeMap::new());
        if let Op::Place { at: spot, .. } = &mut op {
            spot.position = at;
        }
        op
    }

    /// The top of the deck of `thing` over the middle of `line`, in the ground's frame.
    fn over(&self, thing: Id, line: [[i64; 2]; 2]) -> Vec3 {
        let [x, z] = [0, 1].map(|k| (line[0][k] + line[1][k]) * 500);
        let planks = self.planks(thing);
        let ring =
            |r: &[[i64; 2]]| -> Vec<[i64; 2]> { r.iter().map(|p| p.map(|v| v * 1000)).collect() };
        let under = planks
            .iter()
            .find(|(_, r)| sim::ground::scene::within(&ring(r), [x, z], 0));
        Vec3::new(x, under.expect("a plank there").0 * 1000, z)
    }

    /// The floor that `thing` is come to on, and whether somebody finds a place there before it: as a walk reads it, which
    /// is as an edit reads it.
    fn come_to(&self, thing: Id) -> (Id, bool) {
        let tree = self.live.tree();
        let mut town = self.town();
        let view = town.view();
        let found = view.on_floor(thing, FRONT).expect("over a floor");
        assert_eq!(Some(found), on_floor(tree, Some(self.ground), thing, FRONT));
        let (floor, at, _) = found;
        (floor, view.stand_near(floor, at, REACH, None).is_some())
    }
}

#[test]
fn what_the_ground_holds_on_a_deck_is_come_to_on_the_deck() {
    let mut w = W::new();
    w.stream();
    let seated = w.define_as(SEATED.to_vec());
    let bridge = w.edit(vec![w.lay(&w.humped, &ACROSS)]).expect("laid")[&1];
    let floor = w.floors(bridge)[0];
    let top = w.over(bridge, ACROSS);
    // Each beside the other, by the deck's top there.
    let put = |x: i64, y: i64| {
        let top = w.over(bridge, [[-60_000 + x, 60_000]; 2]);
        w.put(1, &seated, w.ground, Vec3::new(top.x, top.y + y, top.z))
    };
    let (on_it, in_it, sunk) = (put(0, 0), put(2_500, 400_000), put(-2_500, -150_000));
    let on_it = w.edit(vec![on_it]).expect("put on it")[&1];
    assert_eq!(w.come_to(on_it), (floor, true), "on the deck");
    // As it was looked for before: on the bed of the stream.
    let mut town = w.town();
    let bed = Vec3::new(top.x, 0, top.z);
    let before = town.view().stand_near(w.ground, bed, REACH, None);
    assert_eq!(before, None, "nobody stands under it");
    // What a thing holds stands where the thing does.
    let mut upon = w.put(1, &w.plain, on_it, Vec3::ZERO);
    if let Op::Place { at, .. } = &mut upon {
        (at.slot, at.support) = (Some(2), Support::Slot);
    }
    let upon = w.edit(vec![upon]).expect("a thing on it")[&1];
    assert_eq!(w.come_to(upon).0, floor, "with what holds it");
    // One in the air over it is on nothing.
    let in_it = w.edit(vec![in_it]).expect("put over it")[&1];
    assert_eq!(w.come_to(in_it).0, w.ground);
    // One written a little too low is in its planks, and nobody is under them.
    let sunk = w.edit(vec![sunk]).expect("put into it")[&1];
    assert_eq!(w.come_to(sunk).0, floor);
    // The deck taken away: they are the ground's again, and an edit of the deck has them read again.
    let before = w.live.tree().frozen();
    w.edit(vec![Op::Remove {
        node: Ref::Node(bridge),
    }])
    .expect("taken away");
    assert_eq!(w.come_to(on_it).0, w.ground);
    let trees = [&before, w.live.tree()];
    let again = on_decks_of(trees, Some(w.ground), &BTreeSet::from([bridge]));
    assert_eq!(again, BTreeSet::from([on_it, upon, sunk]));
    w.undo(false);
    assert_eq!(w.come_to(on_it), (floor, true), "and back with it");
}

#[test]
fn a_thing_under_a_bridge_or_beside_it_stays_the_grounds() {
    let mut w = W::new();
    let seated = w.define_as(SEATED.to_vec());
    let high = w.define("high", Some(r#""deck":{"width_mm":3000,"rise_mm":3500}"#));
    let bridge = w.edit(vec![w.lay(&high, &FAR)]).expect("laid")[&1];
    let floor = w.floors(bridge)[0];
    let top = w.over(bridge, FAR);
    assert!(top.y > 2_500_000, "one walks under it: {}", top.y);
    let at = |y, z| w.put(1, &seated, w.ground, Vec3::new(top.x, y, top.z + z));
    let (over, under, beside) = (at(top.y, 0), at(0, 0), at(0, 4_000_000));
    let mut put = |op| w.edit(vec![op]).expect("put")[&1];
    let (over, under, beside) = (put(over), put(under), put(beside));
    assert_eq!(w.come_to(over), (floor, true));
    assert_eq!(w.come_to(under), (w.ground, true), "from below");
    assert_eq!(w.come_to(beside), (w.ground, true));
    // A deck that goes somewhere leaves behind what is not its own.
    let course = Value::Map(BTreeMap::new());
    w.edit_with(
        vec![Op::Set {
            node: Ref::Node(bridge),
            field: F_COURSE,
            to: course,
        }],
        false,
    )
    .expect("on a course");
    assert_eq!(w.come_to(over).0, w.ground);
}

#[test]
fn what_is_put_on_a_deck_from_now_on_is_the_decks() {
    let mut w = W::new();
    w.stream();
    let seated = w.define_as(SEATED.to_vec());
    let bridge = w.edit(vec![w.lay(&w.humped, &ACROSS)]).expect("laid")[&1];
    let (floor, top) = (w.floors(bridge)[0], w.over(bridge, ACROSS));
    let parents = |w: &W, ops: Vec<Op>| -> Vec<Ref> {
        let mut e = Edit {
            claim: None,
            intent: w.ground,
            actor: Actor::Creator(w.world.creator),
            planned: w.live.version(),
            ops,
        };
        with_things_on_decks(&mut e, &w.entries, w.live.tree(), w.ground);
        let parent = |op: &Op| match op {
            Op::Place { parent, at, .. } => {
                assert_eq!(at.orientation, Quat::IDENTITY);
                Some(*parent)
            }
            _ => None,
        };
        e.ops.iter().filter_map(parent).collect()
    };
    let bank = Vec3::new(-70_000_000, 0, 60_000_000);
    let on = |name, at| w.put(name, &seated, w.ground, at);
    let in_it = Op::Place {
        name: 3,
        kind: Name::new(&w.plain).unwrap(),
        parent: Ref::New(1),
        at: ORIGIN,
        audience: Audience::Everyone,
        fields: BTreeMap::new(),
    };
    let ops = vec![on(1, top), on(2, bank), in_it];
    let [deck, ground] = [floor, w.ground].map(Ref::Node);
    assert_eq!(parents(&w, ops), [deck, ground, Ref::New(1)]);
    // Not on one that the same edit changes, and not what is laid along a line itself.
    let width = Op::Set {
        node: Ref::Node(bridge),
        field: F_LINE_WIDTH,
        to: int(4_000),
    };
    assert_eq!(parents(&w, vec![on(1, top), width]), [ground]);
    assert_eq!(parents(&w, vec![w.lay(&w.humped, &ACROSS)]), [ground]);
}
