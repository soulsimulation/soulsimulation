//! A gate is a doorway by itself (#11141): shut, it stops a body without hands, and any other walks through as through a
//! house's door, which the walkers' own map opens for it; it goes where the gate goes; and one that stood before its kind
//! had the word gets it at a start.

use super::borders::{MIDDLE, OUTSIDE, RING, soul, stands_at};
use super::*;
use crate::decks::gateways::{given, stand_in};
use sim::edit::safety::Who;
use sim::host::Runner;

/// The number of the gate's state that says whether it is open: its own, not a house door's.
const OPENS: u64 = 28;
/// In the ring's side toward z = 64 m, in its middle.
const IN_SIDE: [i64; 2] = [-60_000, 64_000];
/// So near before it that a body stands free of the gate's box and in the way of its doorway.
const IN_ITS_WAY: [i64; 2] = [-60_000, 64_430];

/// The things a creator defines: a gate with the word, or as it was before that.
fn gate(word: bool) -> Vec<u8> {
    let word = if word { r#","doorway":"open""# } else { "" };
    let text = format!(
        r#"{{"format":"souls-entry/1","kind":"way:gate","owner":"thing","state":{{"open":{{"n":{OPENS},"type":"bool","default":false,"audience":{{"rule":"everyone"}}}}}},"geometry":{{"bounds_mm":[1460,1320,160]{word}}}}}"#
    );
    let read = defined::read(text.as_bytes(), &|_| false);
    read.expect("a gate's record").bytes
}

impl W {
    /// A gate of `kind` at `at`, mm, as operation `name`.
    fn gate(&self, name: u64, kind: &str, at: [i64; 2]) -> Op {
        let mut op = self.place((name, self.ground), kind, BTreeMap::new());
        if let Op::Place { at: spot, .. } = &mut op {
            spot.position = Vec3::new(at[0] * 1000, 0, at[1] * 1000);
        }
        op
    }

    fn field(&self, node: Id, field: u64) -> Option<Value> {
        let tree = self.live.tree();
        let n = tree.handle(node).and_then(|h| tree.node(h));
        n.expect("there").fields().get(&field).cloned()
    }

    /// The doorway the thing stands in, when that is the thing's own.
    fn own_doorway(&self, node: Id) -> Option<Id> {
        let link = replica::effects::read_id(&self.field(node, F_OPEN_DOOR_LINK)?).unwrap();
        let rows = self.field(node, F_DOORWAYS)?;
        assert_eq!(row(&row(&rows)[0])[0], link.to_value());
        assert!(self.live.tree().link(link).is_some(), "a link of the world");
        Some(link)
    }

    /// The doorways a Soul crosses from `a` to `b`, mm; none where there is no way.
    fn through(&self, a: [i64; 2], b: [i64; 2]) -> Option<Vec<Id>> {
        self.walked(a, b, |_, _| ()).map(|(links, _)| links)
    }

    /// A Soul sent from `a` to `b`, mm, and walked there, `each` tick looked at: the doorways its way has, and the world
    /// as it left it. None where there is no way.
    fn walked(
        &self,
        a: [i64; 2],
        b: [i64; 2],
        mut each: impl FnMut(&mut Town, Vec3),
    ) -> Option<(Vec<Id>, Town)> {
        let mut t = self.town();
        let frame = replica::pose::Frame {
            node: self.ground,
            slot: None,
        };
        let at = |p: [i64; 2]| Vec3::new(p[0] * 1000, 0, p[1] * 1000);
        let who = Id::new(Scope([0x5e; 16]), 1).unwrap();
        let body = t.surfaces[&self.ground].place(who, frame, at(a), Quat::IDENTITY);
        let body = body.expect("it stands");
        let legs = t.plan(&body, self.ground, at(b)).ok()?;
        let links = legs.iter().filter_map(|l| l.link).collect();
        let tick = 50_000;
        let mut r = Runner::new(tick);
        let legs = legs.iter().map(|l| skills::route::Leg {
            to: l.to,
            link: l.link,
        });
        let walk = skills::route::Route::new(legs.collect(), 1_400_000, tick);
        let family = Family {
            name: Name::new("souls:humanoid").unwrap(),
            resources: vec![Resource {
                name: Name::new("souls:legs").unwrap(),
                class: Class::Locomotion,
                slot: None,
            }],
        };
        r.add(family, body, Box::new(walk)).unwrap();
        for _ in 0..1_200 {
            if !r.running(who) {
                break;
            }
            r.tick(&mut t).unwrap();
            each(&mut t, r.controller.body(who).unwrap().pose.position);
        }
        let p = r.controller.body(who).unwrap().pose.position;
        let off = (p.x / 1000 - b[0]).abs() + (p.z / 1000 - b[1]).abs();
        // A walk ends within a step or two of its goal.
        let end = r.ended.get(&who);
        let (x, z) = (p.x, p.z);
        assert!(off < 600, "it came to {x} {z}, not to {b:?}: {end:?}");
        Some((links, t))
    }
}

fn open_in(t: &Town, gate: Id) -> bool {
    let n = t.tree.handle(gate).and_then(|h| t.tree.node(h)).unwrap();
    assert_eq!(n.fields().get(&sim::links::F_OPEN), None, "no house door's");
    n.fields().get(&OPENS) == Some(&Value::Uint(1))
}

/// Set in a hedge's ring, whichever comes first, it is the one way in: the hedge has its opening there, whoever walks
/// through opens it, and it keeps out who may not open a door. One undo takes both back.
#[test]
fn a_gate_set_in_a_ring_is_the_way_in_and_is_opened_in_passing() {
    let mut w = W::new();
    let kind = w.define_as(gate(true));
    let empty = w.state();
    let mut made = Vec::new();
    for order in 0..3 {
        let (ring, gate) = match order {
            // The hedge, and then the gate; the gate, and then the hedge; both at once.
            0 => {
                let ring = w.edit(vec![w.lay(&w.hedged, &RING)]).unwrap()[&1];
                assert!(w.through(OUTSIDE, MIDDLE).is_none(), "shut");
                (ring, w.edit(vec![w.gate(1, &kind, IN_SIDE)]).unwrap()[&1])
            }
            1 => {
                let gate = w.edit(vec![w.gate(1, &kind, IN_SIDE)]).unwrap()[&1];
                (w.edit(vec![w.lay(&w.hedged, &RING)]).unwrap()[&1], gate)
            }
            _ => {
                let both = vec![w.lay(&w.hedged, &RING), w.gate(2, &kind, IN_SIDE)];
                let ids = w.edit(both).unwrap();
                (ids[&1], ids[&2])
            }
        };
        let link = w.own_doorway(gate).expect("its own doorway");
        assert_eq!(w.boxes(ring).unwrap().len(), 5, "a gap in one side");
        assert_eq!(w.field(ring, F_OPENINGS), Some(line(&[[20_000, 1_460]])));
        // In, and out again: through the gate, which opens before anybody is in it.
        let half = 400_000;
        for (from, to) in [(OUTSIDE, MIDDLE), (MIDDLE, OUTSIDE)] {
            let within = |t: &mut Town, p: Vec3| {
                let in_it = (p.z - 64_000_000).abs() < half && (p.x + 60_000_000).abs() < 730_000;
                assert!(!in_it || open_in(t, gate), "nobody walks through it shut");
            };
            let (links, t) = w.walked(from, to, within).expect("a way");
            assert_eq!(links, [link]);
            assert!(open_in(&t, gate));
            assert_eq!(t.doors.stream.len(), 1, "opened once");
        }
        // One without hands finds it shut, and open lets that one through too.
        let hands = |w: &W| {
            let mut t = w.town();
            let spot = |t: &Town, p: [i64; 2]| {
                let p = [p[0] * 1000, 0, p[1] * 1000];
                let at = Vec3::new(p[0], p[1], p[2]);
                t.map.spot_near(w.ground, at, 300).expect("a spot")
            };
            let (a, b) = (spot(&t, OUTSIDE), spot(&t, MIDDLE));
            let none = sim::walk::water::WALKER & !sim::routes::HANDS;
            let tree = w.live.tree();
            t.map.route(tree, a, b, none).is_ok()
        };
        assert!(!hands(&w), "shut stops it");
        w.set(gate, OPENS, int(1)).unwrap();
        assert!(hands(&w), "open lets it through");
        w.undo(false);
        made.push((w.field(ring, F_OPENINGS), w.boxes(ring)));
        while w.state() != empty {
            w.undo(false);
        }
    }
    assert!(made.windows(2).all(|m| m[0] == m[1]), "{made:?}");
}

/// Shut while somebody walks through, it shuts on nobody: whoever is in it comes out on the far side.
#[test]
fn a_gate_shut_on_somebody_lets_that_one_out() {
    let mut w = W::new();
    let kind = w.define_as(gate(true));
    let both = vec![w.lay(&w.hedged, &RING), w.gate(2, &kind, IN_SIDE)];
    let gate = w.edit(both).unwrap()[&2];
    let mut shut = 0;
    let shuts = |t: &mut Town, p: Vec3| {
        let in_it = (p.z - 64_000_000).abs() < 60_000 && (p.x + 60_000_000).abs() < 730_000;
        if !in_it || !open_in(t, gate) {
            return;
        }
        let change = Change::Set {
            node: gate,
            field: OPENS,
            to: int(0),
            by: None,
        };
        let world = (Cause::World, Actor::World);
        let entry = crate::carrier::entry(&t.tree, gate, vec![change], 9, world.0, world.1);
        let mut entry = entry.unwrap();
        entry.envelope.sequence = t.doors.next;
        let header = t.doors.header.clone();
        let part = Part::of_effects(header.hash().to_bytes(), vec![entry]).unwrap();
        t.tree.commit(&header, &part, &t.doors.rules).unwrap();
        t.doors.next += 1;
        shut += 1;
    };
    // `walked` asserts that it came there.
    let (_, t) = w.walked(OUTSIDE, MIDDLE, shuts).expect("a way");
    assert!(shut == 1 && !open_in(&t, gate), "shut {shut} times");
}

/// One that stands in no hedge is a doorway too; it goes where the gate goes, and away with it.
#[test]
fn a_gate_alone_is_a_doorway_and_moves_with_its_thing() {
    let mut w = W::new();
    let kind = w.define_as(gate(true));
    let empty = w.state();
    let gate = w.edit(vec![w.gate(1, &kind, IN_SIDE)]).unwrap()[&1];
    let link = w.own_doorway(gate).expect("its own doorway");
    let placed = w.state();
    let front = |[x, z]: [i64; 2]| ([x, z - 2_000], [x, z + 2_000]);
    let (a, b) = front(IN_SIDE);
    assert_eq!(w.through(a, b), Some(vec![link]));
    let there = [-50_000, 60_000];
    let at = Spot {
        slot: None,
        position: Vec3::new(there[0] * 1000, 0, there[1] * 1000),
        orientation: Quat::IDENTITY,
        support: Support::None,
    };
    let node = Ref::Node(gate);
    w.edit(vec![Op::Move { node, at }]).unwrap();
    assert_eq!(w.through(a, b), Some(vec![]), "nothing stands there now");
    let (c, d) = front(there);
    assert_eq!(w.through(c, d), Some(vec![link]));
    w.edit(vec![Op::Remove { node }]).unwrap();
    assert_eq!(w.through(c, d), Some(vec![]));
    assert!(w.live.tree().link(link).is_none(), "its link goes with it");
    w.undo(false);
    w.undo(false);
    assert!(w.state() == placed);
    w.undo(false);
    assert!(w.state() == empty);
    w.undo(true);
    assert!(w.state() == placed);
}

/// Moved into a hedge it has its opening there; beside one it leaves that whole; and an opening the creator made is not
/// made again.
#[test]
fn a_hedge_is_opened_only_where_a_gate_stands_in_it() {
    let mut w = W::new();
    let kind = w.define_as(gate(true));
    let ring = w.edit(vec![w.lay(&w.hedged, &RING)]).unwrap()[&1];
    let gate = w.edit(vec![w.gate(1, &kind, [-60_000, 65_500])]).unwrap()[&1];
    assert_eq!(w.field(ring, F_OPENINGS), None, "beside it");
    assert!(w.through(OUTSIDE, MIDDLE).is_none());
    let at = Spot {
        slot: None,
        position: Vec3::new(-60_000_000, 0, 64_000_000),
        orientation: Quat::IDENTITY,
        support: Support::None,
    };
    let node = Ref::Node(gate);
    w.edit(vec![Op::Move { node, at }]).unwrap();
    assert_eq!(w.field(ring, F_OPENINGS), Some(line(&[[20_000, 1_460]])));
    assert!(w.through(OUTSIDE, MIDDLE).is_some());
    w.undo(false);
    w.set(ring, F_OPENINGS, line(&[[19_800, 3_000]])).unwrap();
    w.edit(vec![Op::Move { node, at }]).unwrap();
    assert_eq!(w.field(ring, F_OPENINGS), Some(line(&[[19_800, 3_000]])));
}

/// What a start gives, written: the lines of the log are left out here. Its number of entries.
fn started(w: &mut W, bodies: &[Who]) -> usize {
    let (header, sizes) = (w.live.header().clone(), BTreeMap::new());
    let at = (w.live.tree(), &header, 9);
    let (mut effects, after) = stand_in(at, &w.entries, (bodies, &sizes));
    let tree = after.as_ref().unwrap_or(w.live.tree());
    effects.extend(
        stand_up(
            (tree, &header, 9),
            &w.entries,
            (bodies, &sizes),
            Vec::new(),
            &Once::new(),
        )
        .0,
    );
    let n = effects.len();
    if n > 0 {
        let part = part_of(w.live.tree(), &header, effects).unwrap();
        w.live.apply(&part).unwrap();
    }
    n
}

/// Those placed before their kind had the word get their doorway at a start, but not one that somebody stands in: that
/// one waits for a start that finds nobody there. The next start has nothing to write.
#[test]
fn a_start_gives_the_old_ones_their_doorway_but_not_over_somebody() {
    let mut w = W::new();
    // As a world that takes a release's kinds: the thing is of a kind that has the word now, and has no doorway yet.
    let kind = w.define_as(gate(true));
    let bare = |w: &mut W, at: [i64; 2]| {
        let op = w.gate(1, &kind, at);
        w.edit_with(vec![op], false).unwrap()[&1]
    };
    let (one, other) = (bare(&mut w, IN_SIDE), bare(&mut w, [-50_000, 60_000]));
    let plain = w.define_as(gate(false));
    let plain = w.edit(vec![w.gate(1, &plain, [-45_000, 60_000])]).unwrap()[&1];
    assert_eq!((w.own_doorway(one), w.own_doorway(other)), (None, None));
    let within = [stands_at(&w, IN_ITS_WAY)];
    let (tree, header) = (w.live.tree(), w.live.header());
    let mut said = Vec::new();
    let sizes = BTreeMap::new();
    let at = (tree, header, 0);
    let given = given(at, &w.entries, (&within, &sizes), &mut said).unwrap();
    assert_eq!((given.len(), said.len()), (1, 1), "{said:?}");
    let name = replica::world_model::show(soul());
    assert!(
        said[0].contains("somebody is in it") && !said[0].contains(&name),
        "{said:?}"
    );
    assert_eq!(started(&mut w, &within), 1);
    assert_eq!(w.own_doorway(one), None, "somebody is in it");
    assert!(w.own_doorway(other).is_some());
    assert_eq!(started(&mut w, &within), 0);
    assert_eq!(started(&mut w, &[]), 1);
    let link = w.own_doorway(one).expect("its own doorway");
    let (a, b) = ([-60_000, 62_000], [-60_000, 66_000]);
    assert_eq!(w.through(a, b), Some(vec![link]));
    assert_eq!(started(&mut w, &[]), 0);
    assert_eq!(w.own_doorway(plain), None, "a kind without the word");
}

/// An old hedge and an old gate in it: one start gives the gate its doorway, the hedge its opening round it and then its
/// boxes, also with a Soul inside, who has the gate for a way out. An opening said already is the one there is. While
/// somebody stands in the gate, both stay as they were.
#[test]
fn one_start_gives_a_ring_and_the_gate_in_it_with_somebody_inside() {
    for said in [false, true] {
        let mut w = W::new();
        let kind = w.define_as(gate(true));
        let mut lay = w.lay(&w.hedged, &RING);
        if let Op::Place { fields, .. } = &mut lay
            && said
        {
            fields.insert(F_OPENINGS, line(&[[20_000, 1_460]]));
        }
        let ring = w.edit_with(vec![lay], false).unwrap()[&1];
        let op = w.gate(1, &kind, IN_SIDE);
        let gate = w.edit_with(vec![op], false).unwrap()[&1];
        if !said {
            let in_it = [stands_at(&w, IN_ITS_WAY)];
            assert_eq!(started(&mut w, &in_it), 1, "the mark alone");
            assert_eq!((w.own_doorway(gate), w.boxes(ring)), (None, None));
            assert_eq!(w.field(ring, F_LAID), Some(int(3)));
        }
        let within = [stands_at(&w, MIDDLE)];
        assert_eq!(started(&mut w, &within), if said { 2 } else { 3 });
        let link = w.own_doorway(gate).expect("its own doorway");
        assert_eq!(w.field(ring, F_OPENINGS), Some(line(&[[20_000, 1_460]])));
        assert_eq!(w.boxes(ring).unwrap().len(), 5);
        assert_eq!(w.field(ring, F_LAID), Some(int(1)));
        assert_eq!(w.through(MIDDLE, OUTSIDE), Some(vec![link]));
        assert_eq!(started(&mut w, &within), 0);
    }
}
