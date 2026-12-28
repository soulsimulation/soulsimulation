//! The safety rule's fixtures (G2, #2761) on N2's test world (`v2/tools/testworld`), no things scattered: each test
//! builds what it needs as boxes, and prints each refusal's text (`cargo test -p sim --lib safety -- --nocapture`).
//!
//! The building, in its own frame (mm): floor 1 at 3 m; the landing (r1a) west of x = -2 m; the 0.9 m door "narrow"
//! at (-2000, 0) into the corridor (x -1.9 to 4.1 m, z ±0.45 m); the corridor's door "to-b" at (1000, -550) into the
//! south room above (r1b), whose only door it is. The square: 60 m round the origin, its 16 m squares' lines at x and
//! z = 0 and ±16 m.

use super::{Guard, Known, Opening, Opens, Who, anybody_inside, check, check_on, guard, guard_on};
use crate::ground::exits;
use crate::ground::scene::{F_SLOTS, F_SOLIDS, F_TILES};
use crate::ground::{HUMAN_RADIUS, Scene, Turn, cut_floor};
use crate::links::locks::{Lock, Locks};
use crate::links::{Building, Doors, F_STAIRS, Kind};
use crate::routes::{CLIMB, HANDS};
use crate::walk::town::Town;
use replica::edit::{BURIES, CUTS_OFF, IN_USE, Unsafe, Use};
use replica::effects::{
    Actor, Body, Cause, Change, ChangeRec, Effect, Envelope, Header, Part, Rest, TransferRec,
    schema_hash,
};
use replica::encode::{Name, Value, encode};
use replica::ids::{Hash, Id, Purpose, Scope};
use replica::kinds::sizes::{Build, Size};
use replica::pose::{Frame, Pose, Quat, Support, Vec3};
use replica::tree::{Rules, Tree};
use replica::world_model::Audience;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

const MM: i64 = 1_000;
const M: i64 = 1_000_000;
const FLOOR_1: i64 = 3_000 * MM;

fn id(n: u64) -> Id {
    Id::new(Scope([7; 16]), n).unwrap()
}

fn int(v: i64) -> Value {
    if v >= 0 {
        Value::Uint(v as u64)
    } else {
        Value::Nint((-1 - v) as u64)
    }
}

/// A box's one solid, mm in its own frame: centre, half lengths, height span.
fn solid(cx: i64, cz: i64, hx: i64, hz: i64, y1: i64) -> [i64; 9] {
    [cx, cz, hx, hz, 0, 0, y1, 5, 0]
}

struct W {
    tree: Tree,
    header: Header,
    kind: Name,
    ground: Id,
    floor1: Id,
    floor0: Id,
    building: Id,
    next: u64,
    minted: u64,
    rules: Rules,
}

fn world() -> W {
    let w = testworld::generate(1, 0).expect("the test world");
    let imp = import_eden::load(&w.text).expect("the test world loads");
    let root = imp.nodes["world"];
    let kind = Name::new(&imp.kinds["testworld-box@1"]).expect("the box's kind");
    let v = Value::Map(BTreeMap::from([
        (
            1,
            Value::Bytes(Hash::of(Purpose::Fixture, b"souls/safety-test/1").to_bytes()),
        ),
        (2, Value::Bytes(schema_hash().to_bytes())),
        (3, Value::Bytes(root.scope().0.to_vec())),
        (4, root.to_value()),
        (5, Value::Uint(0)),
        (6, Value::Array(vec![Value::Text(kind.clone())])),
        (7, Value::Array(Vec::new())),
    ]));
    let header = Header::read(&encode(&v).unwrap()).unwrap();
    let next = imp.tree.to_state().next;
    W {
        header,
        kind,
        ground: imp.nodes["ground"],
        floor1: imp.nodes["building/floor-1"],
        floor0: imp.nodes["building/floor-0"],
        building: imp.nodes["building"],
        tree: imp.tree,
        next,
        minted: 5_000,
        rules: imp.rules,
    }
}

fn on(node: Id, at: Vec3, support: Support) -> Pose {
    Pose {
        frame: Frame { node, slot: None },
        position: at,
        orientation: Quat::IDENTITY,
        support,
    }
}

fn in_slot(node: Id, slot: u64) -> Pose {
    Pose {
        frame: Frame {
            node,
            slot: Some(slot),
        },
        position: Vec3::ZERO,
        orientation: Quat::IDENTITY,
        support: Support::Slot,
    }
}

fn surface(node: Id) -> Support {
    Support::Surface {
        surface: node,
        height: 0,
    }
}

/// A Soul `n` standing on `node` at `at` (µm), with hands and climbing.
fn standing(n: u64, node: Id, at: Vec3) -> Who {
    Who {
        soul: id(100 + n),
        body: id(200 + n),
        pose: on(node, at, surface(node)),
        has: HANDS | CLIMB,
        crossing: None,
        rise: None,
        held_at: None,
    }
}

impl W {
    /// The part of `changes`, one effect each, by `actor`, numbered from the zone's next sequence.
    fn part(&self, actor: Actor, changes: Vec<Change>) -> Part {
        let bodies = changes
            .into_iter()
            .map(|change| {
                // Each effect written by its own node (T6 rule 6): a create by its parent.
                let node = match &change {
                    Change::Create { pose, .. } => pose.frame.node,
                    Change::Remove { node }
                    | Change::Reparent { node, .. }
                    | Change::Set { node, .. }
                    | Change::Rows { node, .. } => *node,
                    _ => self.ground,
                };
                let rec = ChangeRec {
                    change,
                    rest: Rest::new(),
                };
                (node, Body::Changes(vec![rec]))
            })
            .collect();
        self.part_of(actor, bodies)
    }

    /// A set-down: `node` crosses from the slot that holds it to `pose`, as T1's leave and arrive in one zone.
    fn set_down(&self, actor: Actor, node: Id, pose: Pose) -> Part {
        let transfer = id(9_100);
        let leave = TransferRec::Leave {
            transfer,
            node,
            lineage: self.header.lineage,
            zone: self.header.zone,
            pose,
        };
        let arrive = TransferRec::Arrive {
            transfer,
            carried: Vec::new(),
        };
        self.part_of(
            actor,
            vec![
                (node, Body::Transfer(leave)),
                (pose.frame.node, Body::Transfer(arrive)),
            ],
        )
    }

    /// The part of `bodies`, each with the node that writes it, by `actor`, numbered from the zone's next sequence.
    fn part_of(&self, actor: Actor, bodies: Vec<(Id, Body)>) -> Part {
        let effects: Vec<Value> = bodies
            .into_iter()
            .enumerate()
            .map(|(k, (node, body))| {
                Effect {
                    envelope: Envelope {
                        sequence: self.next + k as u64,
                        at: 0,
                        cause: Cause::Intent(id(9_000)),
                        actor,
                        audience: Audience::Everyone,
                        node,
                    },
                    body,
                    events: None,
                    rest: Rest::new(),
                }
                .to_value()
            })
            .collect();
        let bytes = encode(&Value::Map(BTreeMap::from([
            (1, Value::Bytes(self.header.hash().to_bytes())),
            (2, Value::Array(effects)),
        ])))
        .unwrap();
        Part::read(&bytes).unwrap()
    }

    /// Commits `changes` to the world as it stands before the change under test.
    fn setup(&mut self, changes: Vec<Change>) {
        let p = self.part(Actor::World, changes);
        self.tree
            .apply(&self.header, &p)
            .expect("the setup applies");
        self.next += p.effects.len() as u64;
    }

    /// A new box with `solids` (mm, its frame), posed by `pose`.
    fn new_box(&mut self, pose: Pose, solids: &[[i64; 9]]) -> (Id, Change) {
        self.minted += 1;
        let node = id(self.minted);
        let rows = solids
            .iter()
            .map(|s| Value::Array(s.iter().map(|&v| int(v)).collect()))
            .collect();
        let fields = if solids.is_empty() {
            BTreeMap::new()
        } else {
            BTreeMap::from([(F_SOLIDS, Value::Array(rows))])
        };
        let change = Change::Create {
            node,
            kind: self.kind.clone(),
            pose,
            audience: Audience::Everyone,
            fields,
        };
        (node, change)
    }

    /// A body's node at `pose` with a slot 1 at its origin, for a thing it holds (the scene places a held thing from its
    /// slot's point since #3344).
    fn new_holder(&mut self, pose: Pose) -> (Id, Change) {
        let (node, mut change) = self.new_box(pose, &[]);
        if let Change::Create { fields, .. } = &mut change {
            let slot = Value::Array([1, 0, 0, 0].into_iter().map(int).collect());
            fields.insert(F_SLOTS, Value::Array(vec![slot]));
        }
        (node, change)
    }

    /// A move of `node` from where it is to `pose`.
    fn moved(&self, node: Id, pose: Pose) -> Change {
        let n = self.tree.node(self.tree.handle(node).unwrap()).unwrap();
        Change::Reparent {
            node,
            from: Frame {
                node: n.parent().unwrap(),
                slot: n.slot(),
            },
            pose,
        }
    }

    /// A crate 1.5 m tall at `at` (mm) on floor 1, `hx` by `hz` half lengths.
    fn crate_on_floor1(&mut self, at: [i64; 2], hx: i64, hz: i64) -> (Id, Change) {
        let pose = self.floor1_pose(at);
        self.new_box(pose, &[solid(0, 0, hx, hz, 1_500)])
    }

    fn floor1_pose(&self, at: [i64; 2]) -> Pose {
        on(
            self.floor1,
            Vec3::new(at[0] * MM, FLOOR_1, at[1] * MM),
            surface(self.floor1),
        )
    }

    fn check(&self, actor: Actor, changes: Vec<Change>, bodies: &[Who]) -> (Guard, Vec<Unsafe>) {
        self.check_part(&self.part(actor, changes), bodies)
    }

    /// The town of the world as it stands, for the guard that cuts only what a change can affect (G2b, #3488).
    fn town(&self) -> Town {
        let doors = Doors::new(self.header.clone(), self.rules.clone(), self.next);
        Town::new(self.tree.frozen(), self.ground, doors).expect("the town")
    }

    /// The rule on `p`, after checking that each standing Soul of the fixture stands on ground before it; the guard
    /// on the town (G2b) gives the same verdict as the whole world's.
    fn check_part(&self, p: &Part, bodies: &[Who]) -> (Guard, Vec<Unsafe>) {
        let (g, v) =
            check(&self.tree, &self.header, Some(self.ground), p, bodies).expect("checked");
        let t = self.town();
        let (_, on) =
            check_on(&self.tree, &self.header, p, bodies, &Known::of(&t)).expect("checked");
        assert_eq!(
            on, v,
            "G2b: the guard on the town judges as the whole world's"
        );
        for w in bodies {
            if w.pose.frame.slot.is_none()
                && w.crossing.is_none()
                && w.pose.support == surface(w.pose.frame.node)
            {
                assert!(
                    g.sides
                        .as_ref()
                        .unwrap()
                        .before
                        .map
                        .spot_near(w.pose.frame.node, w.pose.position, 20)
                        .is_some(),
                    "the fixture's Soul {:?} stands on ground",
                    w.soul
                );
            }
        }
        (g, v)
    }
}

fn print(what: &str, v: &[Unsafe]) {
    for u in v {
        println!("{what}: {}: {}", u.name, u.text());
    }
}

fn creator() -> Actor {
    Actor::Creator(id(9_001))
}

#[test]
fn a1_a_wall_onto_a_standing_soul_is_refused_by_name() {
    let mut w = world();
    let soul = standing(1, w.ground, Vec3::new(-5 * M, 0, -10 * M));
    // A wall 4 m by 0.5 m across where the Soul stands.
    let (_, wall) = w.new_box(
        on(w.ground, Vec3::new(-5 * M, 0, -10 * M), surface(w.ground)),
        &[solid(0, 0, 2_000, 250, 1_500)],
    );
    let (_, v) = w.check(creator(), vec![wall], std::slice::from_ref(&soul));
    print("A1 wall onto a Soul", &v);
    assert_eq!(v.len(), 1);
    assert_eq!(
        (v[0].name, v[0].soul, v[0].node),
        (BURIES, soul.soul, w.ground)
    );
    let t = v[0].text();
    assert!(t.contains("Soul 07:101") && t.contains("(-5.00, -10.00) m") && t.contains("fix:"));
    assert_eq!(v[0].refused().name, BURIES);
    // The same wall 4 m away buries nobody.
    let (_, wall) = w.new_box(
        on(w.ground, Vec3::new(-5 * M, 0, -14 * M), surface(w.ground)),
        &[solid(0, 0, 2_000, 250, 1_500)],
    );
    assert_eq!(w.check(creator(), vec![wall], &[soul]).1, vec![]);
}

#[test]
fn a2_what_a_body_uses_is_refused_by_name() {
    let mut w = world();
    let g = w.ground;
    // A box to sit in, a counter 0.9 m high to rest on, and a body's node holding a box in its slot 1.
    let (chair, c1) = w.new_box(
        on(g, Vec3::new(10 * M, 0, -10 * M), surface(g)),
        &[solid(0, 0, 250, 250, 450)],
    );
    let (counter, c2) = w.new_box(
        on(g, Vec3::new(14 * M, 0, -10 * M), surface(g)),
        &[solid(0, 0, 1_000, 300, 900)],
    );
    let (body, c3) = w.new_holder(on(g, Vec3::new(18 * M, 0, -10 * M), surface(g)));
    w.setup(vec![c1, c2, c3]);
    let (held, c4) = w.new_box(in_slot(body, 1), &[solid(0, 0, 100, 100, 200)]);
    let (spare, c5) = w.new_box(
        on(g, Vec3::new(20 * M, 0, -14 * M), surface(g)),
        &[solid(0, 0, 250, 250, 450)],
    );
    w.setup(vec![c4, c5]);
    let sitter = Who {
        pose: in_slot(chair, 1),
        ..standing(1, g, Vec3::ZERO)
    };
    let percher = Who {
        pose: on(g, Vec3::new(14 * M, 900 * MM, -10 * M), surface(counter)),
        ..standing(2, g, Vec3::ZERO)
    };
    let holder = Who {
        body,
        ..standing(3, g, Vec3::new(18 * M, 0, -9 * M))
    };
    let all = [sitter.clone(), percher.clone(), holder.clone()];
    let (_, v) = w.check(creator(), vec![Change::Remove { node: chair }], &all);
    print("A2 the box sat in removed", &v);
    assert_eq!(v.len(), 1);
    assert_eq!(
        (v[0].name, v[0].soul, v[0].thing),
        (IN_USE, sitter.soul, Some((chair, Use::In)))
    );
    let away = on(g, Vec3::new(14 * M, 0, -6 * M), surface(g));
    let (_, v) = w.check(creator(), vec![w.moved(counter, away)], &all);
    print("A2 the perch moved", &v);
    assert_eq!(v.len(), 1);
    assert_eq!(
        (v[0].name, v[0].soul, v[0].thing),
        (IN_USE, percher.soul, Some((counter, Use::On)))
    );
    let (_, v) = w.check(creator(), vec![Change::Remove { node: held }], &all);
    print("A2 the held thing removed", &v);
    assert_eq!(v.len(), 1);
    assert_eq!(
        (v[0].name, v[0].soul, v[0].thing),
        (IN_USE, holder.soul, Some((held, Use::Holds)))
    );
    // Its holder setting it down is its own to do; a box nobody uses is free to go.
    let down = on(g, Vec3::new(18 * M, 0, -8 * M), surface(g));
    let p = w.set_down(Actor::Soul(holder.soul), held, down);
    assert_eq!(w.check_part(&p, &all).1, vec![]);
    assert_eq!(
        w.check(creator(), vec![Change::Remove { node: spare }], &all)
            .1,
        vec![]
    );
    // A naming pass (#6905): each of a thing's words set on all three things in use is safe; their shape is not.
    let set = |node, field, to: &Value| Change::Set {
        node,
        field,
        to: to.clone(),
        by: None,
    };
    let words = Value::Bytes(b"the bench by the well".to_vec());
    for field in replica::fields::WORDS {
        let (_, v) = w.check(
            creator(),
            vec![
                set(chair, field, &words),
                set(counter, field, &words),
                set(held, field, &words),
            ],
            &all,
        );
        assert_eq!(v, vec![], "field {field}");
    }
    // A tint (#7607): how a thing looks, on all three, is safe too.
    let red = Value::Array(vec![Value::Array(vec![
        Value::Text(replica::encode::Name::new(replica::tint::WHOLE).unwrap()),
        Value::Uint(0xff0000),
    ])]);
    let (_, v) = w.check(
        creator(),
        vec![
            set(chair, replica::tint::F_TINT, &red),
            set(counter, replica::tint::F_TINT, &red),
            set(held, replica::tint::F_TINT, &red),
        ],
        &all,
    );
    assert_eq!(v, vec![], "a tint");
    let shape = Value::Array(vec![Value::Array(
        solid(0, 0, 200, 200, 400).iter().map(|&v| int(v)).collect(),
    )]);
    let (_, v) = w.check(
        creator(),
        vec![
            set(chair, F_SOLIDS, &shape),
            set(counter, F_SOLIDS, &shape),
            set(held, F_SOLIDS, &shape),
        ],
        &all,
    );
    print("A2 the shapes of what they use set", &v);
    let got: Vec<_> = v.iter().map(|u| (u.name, u.soul, u.thing)).collect();
    assert_eq!(
        got,
        vec![
            (IN_USE, sitter.soul, Some((chair, Use::In))),
            (IN_USE, percher.soul, Some((counter, Use::On))),
            (IN_USE, holder.soul, Some((held, Use::Holds))),
        ]
    );
    // An activity's node is no thing: its field 4 is its members, so a set of it there is judged as any other set.
    use replica::activity::{F_EXPIRES, F_MEMBERS, F_REVISION, F_STATE};
    let (ride, c6) = w.new_box(
        on(g, Vec3::new(10 * M, 0, -14 * M), surface(g)),
        &[solid(0, 0, 250, 250, 450)],
    );
    w.setup(vec![c6]);
    let marks = [
        (F_REVISION, Value::Uint(1)),
        (F_STATE, Value::Uint(2)),
        (F_EXPIRES, Value::Uint(0)),
        (F_MEMBERS, Value::Array(Vec::new())),
    ];
    w.setup(marks.iter().map(|(f, v)| set(ride, *f, v)).collect());
    let rider = Who {
        pose: in_slot(ride, 1),
        ..standing(4, g, Vec3::ZERO)
    };
    let (_, v) = w.check(
        creator(),
        vec![set(ride, F_MEMBERS, &words)],
        std::slice::from_ref(&rider),
    );
    print("A2 an activity's members set", &v);
    let got: Vec<_> = v.iter().map(|u| (u.name, u.soul, u.thing)).collect();
    assert_eq!(got, vec![(IN_USE, rider.soul, Some((ride, Use::In)))]);
}

#[test]
/// #8380: a rows write (`Change::Rows`) on what a body uses is judged as a set of that field is: a seat's shape
/// reshaped row by row under its sitter is refused in use, naming the Soul.
fn a_rows_edit_on_a_seat_in_use_is_refused_in_use() {
    let mut w = world();
    let g = w.ground;
    let (chair, c1) = w.new_box(
        on(g, Vec3::new(10 * M, 0, -10 * M), surface(g)),
        &[solid(0, 0, 250, 250, 450)],
    );
    w.setup(vec![c1]);
    let sitter = Who {
        pose: in_slot(chair, 1),
        ..standing(1, g, Vec3::ZERO)
    };
    let row = Value::Array(solid(0, 0, 200, 200, 400).iter().map(|&v| int(v)).collect());
    let (_, v) = w.check(
        creator(),
        vec![Change::Rows {
            node: chair,
            field: F_SOLIDS,
            rows: vec![row],
            len: None,
        }],
        std::slice::from_ref(&sitter),
    );
    print("the shape of a thing sat in, written as rows", &v);
    let got: Vec<_> = v.iter().map(|u| (u.name, u.soul, u.thing)).collect();
    assert_eq!(got, vec![(IN_USE, sitter.soul, Some((chair, Use::In)))]);
}

#[test]
/// #7375: a body standing in a place inside its thing (a Soul hidden in a wardrobe, a tent, a phone box: a standing
/// slot within the thing's own box) uses that thing; the thing removed, moved or reshaped is refused in use, naming
/// the Soul, and never buries it.
fn a_body_standing_inside_its_thing_is_refused_in_use() {
    let mut w = world();
    let g = w.ground;
    let (shell, c1) = w.new_box(
        on(g, Vec3::new(10 * M, 0, -10 * M), surface(g)),
        &[solid(0, 0, 575, 320, 1_975)],
    );
    w.setup(vec![c1]);
    let hidden = Who {
        pose: in_slot(shell, 2),
        ..standing(1, g, Vec3::ZERO)
    };
    let all = [hidden.clone()];
    let (_, v) = w.check(creator(), vec![Change::Remove { node: shell }], &all);
    print("the shell a body stands in removed", &v);
    assert_eq!(
        v.iter()
            .map(|u| (u.name, u.soul, u.thing))
            .collect::<Vec<_>>(),
        vec![(IN_USE, hidden.soul, Some((shell, Use::In)))]
    );
    let away = on(g, Vec3::new(14 * M, 0, -10 * M), surface(g));
    let (_, v) = w.check(creator(), vec![w.moved(shell, away)], &all);
    print("the shell a body stands in moved", &v);
    assert_eq!(
        v.iter()
            .map(|u| (u.name, u.soul, u.thing))
            .collect::<Vec<_>>(),
        vec![(IN_USE, hidden.soul, Some((shell, Use::In)))]
    );
}

#[test]
fn a3_the_last_way_out_of_an_upper_room_is_refused_by_name() {
    let mut w = world();
    let f = w.floor1;
    // A Soul in the south room above, whose door opens on the corridor; a crate fills the corridor's one way out, the
    // narrow door to the landing, two rooms away.
    let inside = standing(1, f, Vec3::new(5_000 * MM, FLOOR_1, -3_000 * MM));
    let landing = standing(2, f, Vec3::new(-5_000 * MM, FLOOR_1, 3_000 * MM));
    let (_, c) = w.crate_on_floor1([-2_000, 0], 300, 600);
    let (_, v) = w.check(
        creator(),
        vec![c.clone()],
        &[inside.clone(), landing.clone()],
    );
    print("A3 upper floor", &v);
    assert_eq!(v.len(), 1);
    assert_eq!(
        (v[0].name, v[0].soul, v[0].node),
        (CUTS_OFF, inside.soul, f)
    );
    // N10's check of the Soul's own piece (`ground::exits::check`) finds nothing: the room's piece still has its door.
    let mut after = w.tree.frozen();
    after.apply(&w.header, &w.part(creator(), vec![c])).unwrap();
    let patch = cut_floor(&Scene::of(&after, f).unwrap(), HUMAN_RADIUS, Turn::NONE).unwrap();
    assert_eq!(
        exits::check(&patch, false, &[], &[(inside.soul, inside.pose.position)]),
        vec![]
    );
    // With nobody past the crate, it is free to go there.
    let (_, c) = w.crate_on_floor1([-2_000, 0], 300, 600);
    assert_eq!(w.check(creator(), vec![c], &[landing]).1, vec![]);
}

#[test]
fn a3_a_long_thin_pen_closed_round_its_souls_is_refused_for_each() {
    let mut w = world();
    let g = w.ground;
    // A pen on the square 32 m long and 1.6 m wide inside, across the squares' lines at x = 0 and 16 m, shut at its
    // west end and open at its east; forty Souls along it.
    let (_, pen) = w.new_box(
        on(g, Vec3::new(0, 0, 10 * M), surface(g)),
        &[
            solid(6_000, -900, 16_000, 100, 1_500),
            solid(6_000, 900, 16_000, 100, 1_500),
            solid(-10_000, 0, 100, 1_000, 1_500),
        ],
    );
    w.setup(vec![pen]);
    let souls: Vec<Who> = (0..40)
        .map(|k| standing(k, g, Vec3::new(-8 * M + k as i64 * 700 * MM, 0, 10 * M)))
        .collect();
    let (_, gate) = w.new_box(
        on(g, Vec3::new(22 * M, 0, 10 * M), surface(g)),
        &[solid(0, 0, 100, 1_000, 1_500)],
    );
    let (_, v) = w.check(creator(), vec![gate], &souls);
    print("A3 pen", &v[..2]);
    assert_eq!(v.len(), 40);
    assert!(
        v.iter()
            .zip(&souls)
            .all(|(u, s)| u.name == CUTS_OFF && u.soul == s.soul)
    );
}

#[test]
fn a4_a_crate_set_down_in_the_only_doorway_and_an_undo_are_refused() {
    let mut w = world();
    let f = w.floor1;
    // The carrier's body node on the landing, holding a crate in its slot 1.
    let (body, c1) = w.new_holder(w.floor1_pose([-7_000, 5_000]));
    w.setup(vec![c1]);
    let (crate_, c2) = w.new_box(in_slot(body, 1), &[solid(0, 0, 700, 300, 1_500)]);
    w.setup(vec![c2]);
    let carrier = Who {
        body,
        ..standing(1, f, Vec3::new(2_500 * MM, FLOOR_1, 0))
    };
    let inside = standing(2, f, Vec3::new(5_000 * MM, FLOOR_1, -3_000 * MM));
    // E4's set-down, handed over as the change it would commit: the crate into the doorway to the south room above.
    let down = w.set_down(
        Actor::Soul(carrier.soul),
        crate_,
        w.floor1_pose([1_000, -550]),
    );
    let (_, v) = w.check_part(&down, &[carrier.clone(), inside.clone()]);
    print("A4 crate set down", &v);
    assert_eq!(v.len(), 1);
    assert_eq!((v[0].name, v[0].soul), (CUTS_OFF, inside.soul));
    // An undo: a box once moved out of the narrow doorway, to the landing's corner, moved back.
    let (b, c3) = w.crate_on_floor1([-7_000, -5_000], 300, 600);
    w.setup(vec![c3]);
    let undo = w.moved(b, w.floor1_pose([-2_000, 0]));
    let (_, v) = w.check(creator(), vec![undo], &[carrier.clone(), inside.clone()]);
    print("A4 undo", &v);
    assert_eq!(
        v.iter().map(|u| (u.name, u.soul)).collect::<Vec<_>>(),
        vec![(CUTS_OFF, carrier.soul), (CUTS_OFF, inside.soul)]
    );
}

#[test]
fn a5_the_verdict_is_taken_on_the_commit_tick() {
    let mut w = world();
    let f = w.floor1;
    let soul = standing(1, f, Vec3::new(-5_000 * MM, FLOOR_1, 3_000 * MM));
    let (_, c) = w.crate_on_floor1([-2_000, 0], 300, 600);
    let p = w.part(creator(), vec![c]);
    // Checked off the clock while the Soul is on the landing: safe.
    let g = guard(&w.tree, &w.header, Some(w.ground), &p).expect("checked");
    assert_eq!(g.judge(std::slice::from_ref(&soul)), vec![]);
    // It walks into the south room above before the tick the edit would commit; judged then, the edit is refused.
    let walked = Who {
        pose: on(f, Vec3::new(5_000 * MM, FLOOR_1, -3_000 * MM), surface(f)),
        ..soul.clone()
    };
    let v = g.judge(std::slice::from_ref(&walked));
    print("A5 judged at commit", &v);
    let t = w.town();
    let on = guard_on(&w.tree, &w.header, &p, &Known::of(&t)).expect("checked");
    assert_eq!(
        (on.judge(std::slice::from_ref(&soul)), on.judge(&[walked])),
        (vec![], v.clone())
    );
    assert_eq!(v.len(), 1);
    assert_eq!((v[0].name, v[0].soul), (CUTS_OFF, soul.soul));
}

// --- #3280: seated and lying bodies, and bodies partway across a link ----------------------------------------------

impl W {
    /// The link of `kind` whose line passes nearest `at` (mm, the building's frame).
    fn link_near(&self, kind: Kind, at: [i64; 2]) -> Id {
        let b = Building::read(&self.tree, self.building).expect("the building's links");
        let d2 = |p: &Vec3| {
            let (dx, dz) = (i128::from(p.x - at[0] * MM), i128::from(p.z - at[1] * MM));
            dx * dx + dz * dz
        };
        b.links
            .iter()
            .filter(|l| l.kind == kind)
            .min_by_key(|l| l.line.iter().map(d2).min().unwrap_or(i128::MAX))
            .map(|l| l.id)
            .expect("a link")
    }
}

#[test]
fn a2_a_seated_or_lying_soul_shut_in_a_room_is_refused() {
    let mut w = world();
    let f = w.floor1;
    // A box to sit in and a long one to lie in, in the south room above, a Soul in each.
    let (sat_in, c1) = w.crate_on_floor1([5_000, -3_000], 250, 250);
    let (lain_in, c2) = w.crate_on_floor1([3_000, -4_500], 1_000, 450);
    w.setup(vec![c1, c2]);
    let sitter = Who {
        pose: in_slot(sat_in, 1),
        ..standing(1, f, Vec3::ZERO)
    };
    let lier = Who {
        pose: in_slot(lain_in, 1),
        ..standing(2, f, Vec3::ZERO)
    };
    // A crate in the corridor's narrow door, the room's last way out two rooms off: both are named.
    let (_, c) = w.crate_on_floor1([-2_000, 0], 300, 600);
    let (_, v) = w.check(creator(), vec![c], &[sitter.clone(), lier.clone()]);
    print("A2 seated and lying, shut in", &v);
    assert_eq!(
        v.iter().map(|u| (u.name, u.soul)).collect::<Vec<_>>(),
        vec![(CUTS_OFF, sitter.soul), (CUTS_OFF, lier.soul)]
    );
    assert!(v[0].text().contains("(5.00, -3.00) m"), "{}", v[0].text());
    // The same crate on the landing, clear of the door, shuts nobody in.
    let (_, c) = w.crate_on_floor1([-6_000, 4_000], 300, 600);
    assert_eq!(w.check(creator(), vec![c], &[sitter, lier]).1, vec![]);
}

#[test]
fn a_solid_placed_through_an_occupied_seat_is_refused_in_use() {
    // Today's game refuses it (`body.in-use`, the seated Soul named) even with clear ground to stand up onto, which the
    // #3280 rule alone lets through.
    let mut w = world();
    let g = w.ground;
    let at = Vec3::new(-5 * M, 0, -10 * M);
    let (chair, c) = w.new_holder(on(g, at, surface(g)));
    let Change::Create {
        node,
        kind,
        pose,
        audience,
        mut fields,
    } = c
    else {
        unreachable!()
    };
    // A chair: a low box, its seat (slot 1) 450 mm up at its middle.
    let slot = Value::Array([1, 0, 450, 0].into_iter().map(int).collect());
    fields.insert(F_SLOTS, Value::Array(vec![slot]));
    let low = solid(0, 0, 250, 250, 450);
    fields.insert(
        F_SOLIDS,
        Value::Array(vec![Value::Array(low.iter().map(|&v| int(v)).collect())]),
    );
    w.setup(vec![Change::Create {
        node,
        kind,
        pose,
        audience,
        fields,
    }]);
    let sitter = Who {
        pose: in_slot(chair, 1),
        ..standing(1, g, Vec3::ZERO)
    };
    let crate_at = |w: &mut W, dx: i64| {
        let p = Vec3::new(at.x + dx * MM, 0, at.z);
        w.new_box(on(g, p, surface(g)), &[solid(0, 0, 300, 300, 1_500)])
            .1
    };
    // A crate through the chair: the open ground round it is still clear, but where she sits is filled.
    let c = crate_at(&mut w, 0);
    let (_, v) = w.check(creator(), vec![c], std::slice::from_ref(&sitter));
    print("a crate through the occupied chair", &v);
    assert_eq!(v.len(), 1, "{v:?}");
    assert_eq!(
        (v[0].name, v[0].soul, v[0].thing),
        (IN_USE, sitter.soul, Some((chair, Use::In)))
    );
    // The same crate a metre and a half off the chair leaves her seat as it was.
    let c = crate_at(&mut w, 1_500);
    assert_eq!(w.check(creator(), vec![c.clone()], &[sitter]).1, vec![]);
    // And through the chair with nobody in it, it is no Soul's business here.
    let c = crate_at(&mut w, 0);
    assert_eq!(w.check(creator(), vec![c], &[]).1, vec![]);
}

/// #8844: a body held in a place its thing lists no point for (a stage's: here slot 2 of a stage turned a quarter, its
/// place 3 m from its origin) is judged where its seat holds it, not passed over: a crate over it is refused in use (on
/// main it went through), one over the stage's origin and clear of it is not, and with no seat to say where it is, a
/// crate near the stage is refused rather than let through.
#[test]
fn i8844_a_box_over_a_body_in_a_place_its_thing_lists_no_point_for_is_refused() {
    let mut w = world();
    let g = w.ground;
    let at = Vec3::new(-5 * M, 0, -10 * M);
    let mut pose = on(g, at, surface(g));
    pose.orientation = Quat::from_yaw_mdeg(90_000).unwrap();
    let (stage, c) = w.new_holder(pose);
    w.setup(vec![c]);
    // Its place, as its entry gives it and the world's seats hold it: 3 m off the stage's origin, on the open ground.
    let place = Vec3::new(at.x + 3 * M, 0, at.z);
    let rise = rise_at(stage, place, g, (1_000, false), Build::STANDARD);
    let sitter = Who {
        pose: in_slot(stage, 2),
        rise: Some(Arc::clone(&rise)),
        ..standing(1, g, Vec3::ZERO)
    };
    let crate_at = |w: &mut W, p: Vec3| {
        w.new_box(on(g, p, surface(g)), &[solid(0, 0, 300, 300, 1_500)])
            .1
    };
    let c = crate_at(&mut w, place);
    let (_, v) = w.check(creator(), vec![c], std::slice::from_ref(&sitter));
    print("a crate over a stage's sitter", &v);
    assert_eq!(
        v.iter()
            .map(|u| (u.name, u.soul, u.thing))
            .collect::<Vec<_>>(),
        vec![(IN_USE, sitter.soul, Some((stage, Use::In)))]
    );
    // Named where she sits, never at the stage's origin: its floor, the point there and the place.
    assert_eq!(
        (v[0].node, v[0].at, v[0].slot, v[0].place_unknown),
        (g, place, Some(2), false)
    );
    let said = v[0].text();
    assert!(
        said.contains("place 2, at node") && said.contains("(-2.00, -10.00) m"),
        "{said}"
    );
    // Over the stage's origin, 3 m from her: no business of hers.
    let c = crate_at(&mut w, at);
    assert_eq!(
        w.check(creator(), vec![c], std::slice::from_ref(&sitter)).1,
        vec![]
    );
    // Where she is is not known (no seat holds her): near the stage, refused, never passed over; far off, let through.
    let unknown = Who {
        rise: None,
        held_at: None,
        ..sitter.clone()
    };
    let c = crate_at(&mut w, at);
    let (_, v) = w.check(creator(), vec![c], std::slice::from_ref(&unknown));
    assert_eq!(
        v.iter().map(|u| (u.name, u.thing)).collect::<Vec<_>>(),
        vec![(IN_USE, Some((stage, Use::In)))]
    );
    assert!(v[0].place_unknown, "{v:?}");
    assert!(
        v[0].text().contains("place 2, where it sits not known"),
        "{}",
        v[0].text()
    );
    let c = crate_at(&mut w, Vec3::new(at.x + 25 * M, 0, at.z));
    assert_eq!(w.check(creator(), vec![c], &[unknown]).1, vec![]);
}

/// #9097: a body held by no seat in a place its thing lists no point for (a stage's, 3 m from its origin) is judged
/// where its place's entry puts it ([`Who::held_at`], read by `body_on`), as a seated one is. A crate over it, more than
/// [`REACH`] from the stage's origin, is refused in use and named there (on main it buried her: the stage was too far
/// from the crate to be read). A crate over the stage's origin, 3 m from her, is let through (on main it was refused,
/// her place not known).
#[test]
fn i9097_a_body_held_by_no_seat_is_judged_where_its_place_puts_it() {
    let mut w = world();
    let g = w.ground;
    let at = Vec3::new(-5 * M, 0, -10 * M);
    let mut pose = on(g, at, surface(g));
    pose.orientation = Quat::from_yaw_mdeg(90_000).unwrap();
    let (stage, c) = w.new_holder(pose);
    w.setup(vec![c]);
    let place = Vec3::new(at.x + 3 * M, 0, at.z);
    let sitter = Who {
        pose: in_slot(stage, 2),
        rise: None,
        held_at: Some((g, place)),
        ..standing(1, g, Vec3::ZERO)
    };
    let crate_at = |w: &mut W, p: Vec3| {
        w.new_box(on(g, p, surface(g)), &[solid(0, 0, 300, 300, 1_500)])
            .1
    };
    let c = crate_at(&mut w, place);
    let (_, v) = w.check(creator(), vec![c], std::slice::from_ref(&sitter));
    print("a crate over a sitter held in no known place", &v);
    assert_eq!(
        v.iter()
            .map(|u| (
                u.name,
                u.soul,
                u.thing,
                u.node,
                u.at,
                u.slot,
                u.place_unknown
            ))
            .collect::<Vec<_>>(),
        vec![(
            IN_USE,
            sitter.soul,
            Some((stage, Use::In)),
            g,
            place,
            Some(2),
            false
        )],
        "buried where she sits, and named there"
    );
    let c = crate_at(&mut w, at);
    assert_eq!(
        w.check(creator(), vec![c], std::slice::from_ref(&sitter)).1,
        vec![],
        "over the stage's origin, 3 m from her"
    );
}

#[test]
fn a2_a_body_partway_through_a_doorway_or_on_a_stair_is_refused() {
    let mut w = world();
    let f = w.floor1;
    let to_b = w.link_near(Kind::Doorway, [1_000, -550]);
    let stair = w.link_near(Kind::Stairs, [-5_000, 0]);
    // Partway through the door to the south room above.
    let in_door = Who {
        crossing: Some(to_b),
        rise: None,
        held_at: None,
        ..standing(1, f, Vec3::new(1_000 * MM, FLOOR_1, -550 * MM))
    };
    // A crate set in that doorway buries it there.
    let (_, c) = w.crate_on_floor1([1_000, -550], 700, 300);
    let (_, v) = w.check(creator(), vec![c], std::slice::from_ref(&in_door));
    print("A2 a crate in the doorway it is crossing", &v);
    assert_eq!(v.len(), 1);
    assert_eq!((v[0].name, v[0].soul), (BURIES, in_door.soul));
    // A crate in the narrow door cuts off both the corridor and the room it is crossing between.
    let (_, c) = w.crate_on_floor1([-2_000, 0], 300, 600);
    let (_, v) = w.check(creator(), vec![c], std::slice::from_ref(&in_door));
    print("A2 the doorway's both sides cut off", &v);
    assert_eq!(v.len(), 1);
    assert_eq!((v[0].name, v[0].soul), (CUTS_OFF, in_door.soul));
    // Halfway up the stair: taking the stair away buries it there.
    let on_stair = Who {
        crossing: Some(stair),
        rise: None,
        held_at: None,
        ..standing(2, w.floor0, Vec3::new(-5_400 * MM, 1_500 * MM, 0))
    };
    let gone = Change::Set {
        node: w.floor0,
        field: F_STAIRS,
        to: Value::Array(Vec::new()),
        by: None,
    };
    let (_, v) = w.check(
        creator(),
        vec![gone.clone()],
        std::slice::from_ref(&on_stair),
    );
    print("A2 the stair it is on taken away", &v);
    assert_eq!(v.len(), 1);
    assert_eq!((v[0].name, v[0].soul), (BURIES, on_stair.soul));
    // Taken away, the stair was the upper floor's one way down: the Soul in the doorway above is cut off by it.
    let (_, v) = w.check(
        creator(),
        vec![gone.clone()],
        std::slice::from_ref(&in_door),
    );
    assert_eq!(v.len(), 1);
    assert_eq!((v[0].name, v[0].soul), (CUTS_OFF, in_door.soul));
    // A crate on the landing clear of both doors is safe for both; the stair taken away with nobody upstairs, too.
    let (_, c) = w.crate_on_floor1([-6_000, 4_000], 300, 600);
    assert_eq!(w.check(creator(), vec![c], &[in_door, on_stair]).1, vec![]);
    let outside = standing(3, w.ground, Vec3::new(-5 * M, 0, -10 * M));
    assert_eq!(w.check(creator(), vec![gone], &[outside]).1, vec![]);
}

#[test]
fn class_guard_and_atomic_install_preserve_each_actual_footprint() {
    use replica::kinds::sizes::Size;
    let mut w = world();
    let soul = standing(1, w.ground, Vec3::new(-5 * M, 0, -10 * M));
    // 500mm from the wall: Standard's340mm clearance fits; Large is over20mm inside its560mm margin.
    let (_, wall) = w.new_box(
        on(
            w.ground,
            Vec3::new(-5 * M, 0, -10 * M - 750 * MM),
            surface(w.ground),
        ),
        &[solid(0, 0, 2000, 250, 1500)],
    );
    let part = w.part(creator(), vec![wall]);
    let standard =
        super::guard_for(&w.tree, &w.header, Some(w.ground), &part, Size::Standard).unwrap();
    let large_guard =
        super::guard_for(&w.tree, &w.header, Some(w.ground), &part, Size::Large).unwrap();
    let present = |side: &super::Side| {
        side.map
            .spot_near(soul.pose.frame.node, soul.pose.position, super::AT_EDGE)
            .is_some()
    };
    let standard_sides = standard.sides.as_ref().unwrap();
    assert!(present(&standard_sides.before));
    assert!(present(&standard_sides.after));
    let large_sides = large_guard.sides.as_ref().unwrap();
    assert!(present(&large_sides.before));
    assert!(!present(&large_sides.after));
    assert!(standard.judge(std::slice::from_ref(&soul)).is_empty());
    let large = large_guard.judge(std::slice::from_ref(&soul));
    assert_eq!(large.first().map(|u| u.name), Some(BURIES));
    let mut town = w.town();
    town.prepare_classes([Size::Large]).unwrap();
    let before = town.tree.to_state();
    let versions = town.versions.clone();
    let rebuilt = Town::rebuild(
        town.tree.frozen(),
        &w.header,
        w.ground,
        &town.versions,
        &town.basis(),
        &part,
    )
    .unwrap();
    let (rejected, accepted) = rebuilt.into_pair();
    let mut rejected = Some(rejected);
    assert_eq!(
        town.install_then(&mut rejected, &part, || Err::<(), _>(
            replica::effects::Refusal {
                name: "paired-refusal",
                detail: String::new()
            }
        ))
        .unwrap_err()
        .name,
        "paired-refusal"
    );
    assert!(
        rejected.is_some(),
        "a refusal leaves the ground with its caller"
    );
    assert_eq!(town.tree.to_state(), before);
    assert_eq!(town.versions, versions);
    let place = |town: &Town, size| {
        town.surfaces_for(size).unwrap()[&w.ground].place(
            soul.body,
            soul.pose.frame,
            soul.pose.position,
            soul.pose.orientation,
        )
    };
    assert!(place(&town, Size::Large).is_ok());
    town.install(accepted, &part).unwrap();
    assert!(place(&town, Size::Standard).is_ok());
    assert!(
        place(&town, Size::Large).is_err(),
        "the class bank changes with the committed tree"
    );
}

/// A thing no walker meets (a loose beam: no solids) placed 24 km east of the open ground is off it, by its origin,
/// and one placed 10 m east is not. The walkers' changed nodes do not name it, so the edit names what it places
/// (`crate::edit::on_ground`): a creator's place in millimetres where metres were meant put a beam there unrefused.
#[test]
fn a_thing_with_no_solids_placed_far_off_the_open_ground_is_off_it() {
    let mut w = world();
    let (_, near) = w.new_box(
        on(w.ground, Vec3::new(20 * M, 0, 20 * M), surface(w.ground)),
        &[solid(0, 0, 500, 500, 1_000)],
    );
    w.setup(vec![near]);
    let off = |w: &mut W, x: i64| {
        let (beam, place) = w.new_box(on(w.ground, Vec3::new(x, 0, 20 * M), Support::None), &[]);
        let p = w.part(creator(), vec![place]);
        assert!(
            !crate::ground::changed(&w.tree, &p).contains(&beam),
            "no walker meets it"
        );
        let mut after = w.tree.frozen();
        after.apply(&w.header, &p).expect("the place applies");
        crate::ground::open::off_ground(&w.tree, &after, w.ground, &[beam]).expect("read")
    };
    let why = off(&mut w, 24_000 * M).expect("24 km east is off the ground");
    println!("{why}");
    assert_eq!(off(&mut w, 30 * M), None, "10 m east stays on it");
}

/// #3958: a box moved 100 km east of the open ground lies off it, by name, and the same box moved 10 m stays on it;
/// so the edit is refused before the walkers' maps cut squares all the way out to it.
#[test]
fn a_box_moved_far_off_the_open_ground_is_off_it() {
    let mut w = world();
    let (b, place) = w.new_box(
        on(w.ground, Vec3::new(20 * M, 0, 20 * M), surface(w.ground)),
        &[solid(0, 0, 500, 500, 1_000)],
    );
    w.setup(vec![place]);
    let off = |w: &W, x: i64| {
        let p = w.part(
            creator(),
            vec![w.moved(b, on(w.ground, Vec3::new(x, 0, 20 * M), Support::None))],
        );
        let mut after = w.tree.frozen();
        after.apply(&w.header, &p).expect("the move applies");
        let changed = crate::ground::changed(&w.tree, &p);
        crate::ground::open::off_ground(&w.tree, &after, w.ground, &changed).expect("read")
    };
    let why = off(&w, 100_000 * M).expect("100 km east is off the ground");
    println!("{why}");
    assert_eq!(off(&w, 30 * M), None, "10 m east stays on it");
}

/// #10471: the first things on a ground with no terrain and nothing on it may be as large as a kind may, and not farther
/// apart than [`crate::ground::open::FIRST_SPAN`]; that is said by name as for a ground with something on it.
#[test]
fn i10471_the_first_things_on_an_empty_ground_have_a_span_at_most() {
    let mut w = world();
    let (empty, place) = w.new_box(on(w.ground, Vec3::ZERO, surface(w.ground)), &[]);
    w.setup(vec![place]);
    let off = |w: &mut W, at: &[i64], half: i64| {
        let row = solid(0, 0, half, half, 100);
        let to = |x: i64| on(empty, Vec3::new(x, 0, 0), Support::None);
        let made = at.iter().map(|&x| w.new_box(to(x), &[row]));
        let (things, places): (Vec<Id>, Vec<Change>) = made.collect();
        let p = w.part(creator(), places);
        let mut after = w.tree.frozen();
        after.apply(&w.header, &p).expect("the places apply");
        crate::ground::open::off_ground(&w.tree, &after, empty, &things).expect("read")
    };
    assert_eq!(off(&mut w, &[0], 1_000_000), None, "2 km across");
    assert_eq!(off(&mut w, &[50_000 * M], 500), None, "wherever it is");
    assert_eq!(off(&mut w, &[0, 3_000 * M], 500), None, "3 km apart");
    for (at, half, span) in [
        (&[0][..], 2_000_001, "4001 m by 4001 m"),
        (&[0, 4_000 * M][..], 500, "4001 m by 1 m"),
    ] {
        let why = off(&mut w, at, half).expect("too far across");
        let said = format!("the first things on the open ground span {span}; ");
        assert!(why.starts_with(&said), "{why}");
        assert!(
            why.contains("at most 4000 m; next: place them nearer"),
            "{why}"
        );
    }
}

/// #10490: a path or a planted area is drawn on the ground it belongs to or up to 1 km past it, wherever its own place
/// is; one drawn farther off before may change there.
#[test]
fn i10490_a_line_is_drawn_near_the_ground_it_belongs_to() {
    use crate::ground::scene::{F_LINE, F_OUTLINE};
    let mut w = world();
    let g = w.ground;
    let ring = |x: i64| {
        let at = [[0, 0], [x, 0], [x, 9_000]];
        let points = at.map(|p| Value::Array(p.into_iter().map(int).collect()));
        Value::Array(points.to_vec())
    };
    let (path, place) = w.new_box(on(g, Vec3::ZERO, Support::None), &[]);
    w.setup(vec![place]);
    let set = |field, x| Change::Set {
        node: path,
        field,
        to: ring(x),
        by: None,
    };
    let off = |w: &W, change| {
        let p = w.part(creator(), vec![change]);
        let mut after = w.tree.frozen();
        after.apply(&w.header, &p).expect("the set applies");
        crate::ground::open::off_ground(&w.tree, &after, g, &[path]).expect("read")
    };
    for field in [F_LINE, F_OUTLINE] {
        for x in [900_000, -900_000] {
            assert_eq!(off(&w, set(field, x)), None, "900 m off");
        }
        for x in [16_000_000, -16_000_000] {
            let why = off(&w, set(field, x)).expect("too far off");
            let [from, to] = [x.min(0), x.max(0)];
            let drawn = format!("is drawn over x {from} to {to} mm, z 0 to 9000 mm");
            assert!(why.contains(&drawn), "{why}");
            assert!(why.contains("; it may be drawn from x "), "{why}");
            assert!(why.contains("; next: "), "{why}");
        }
        for x in [2_000_000_000, i64::MAX, i64::MIN] {
            let why = off(&w, set(field, x)).expect("no place in the world");
            assert!(why.contains("whole mm within the world"), "{why}");
        }
    }
    w.setup(vec![set(F_LINE, 16_000_000)]);
    assert_eq!(off(&w, set(F_LINE, 15_000_000)), None, "it was there");
    assert!(off(&w, set(F_LINE, 17_000_000)).is_some());
}

/// #10471: a world that holds boxes larger than an edit may write now is read and built, and they are met where they are.
#[test]
fn i10471_a_world_with_larger_boxes_from_before_is_built() {
    let mut w = world();
    let far = Vec3::new(1_800 * M, 0, 0);
    let boxes = [solid(0, 0, 1_500_000, 1_500_000, 1_000); 64];
    let (_, wide) = w.new_box(on(w.ground, far, surface(w.ground)), &boxes);
    w.setup(vec![wide]);
    let fixed = crate::activity::carry::Fixed::of(&w.tree, w.ground).expect("read");
    let at = |x: i64| {
        let r = 200_000;
        [[x - r, -r], [x + r, -r], [x + r, r], [x - r, r]]
    };
    assert!(fixed.hit(&at(1_800 * M)).is_some());
    assert!(fixed.hit(&at(3_400 * M)).is_none());
    assert_eq!(fixed.within([1_000 * M, -M, 1_001 * M, M]).len(), 64);
    let town = w.town();
    assert!(town.surfaces[&w.ground].holds([20 * M, 20 * M]));
    assert!(!town.surfaces[&w.ground].holds([1_800 * M, 0]));
}

/// #6708: the after side's exact lookup and the mover agree on the open ground, on and beside every square's line,
/// the world's outer lines included (a square left out is skipped, not the point lost).
#[test]
fn the_exact_lookup_holds_where_the_mover_holds() {
    let w = world();
    let t = w.town();
    let s = &t.surfaces[&w.ground];
    let side = crate::ground::SQUARE * MM;
    let exact = |x: i64, z: i64| {
        let mover = s.holds([x, z]);
        let found = t.map.spot_exact(w.ground, Vec3::new(x, 0, z)).is_some();
        assert_eq!(found, mover, "({x}, {z}) µm");
        mover
    };
    let (mut held, mut lines, mut outer) = (0, 0, 0);
    for i in -8..=8 {
        for j in -8..=8 {
            let (x, z) = (i * side, j * side + side / 3);
            for (dx, dz) in [(0, 0), (1, 0), (-1, 0), (0, -1), (-1, -1), (side / 2, 0)] {
                held += usize::from(exact(x + dx, z + dz));
            }
            // On a square's line across x: held, and an outer line where only one side is ground.
            if exact(x, z) {
                lines += 1;
                outer += usize::from(exact(x - 1, z) != exact(x + 1, z));
            }
            held += usize::from(exact(i * side, j * side));
        }
    }
    assert!(
        held > 0 && lines > 0,
        "the sample reaches the ground and its lines"
    );
    assert!(
        outer > 0,
        "the sample reaches the open ground's outer lines"
    );
}

/// #6708: a Soul only within `AT_EDGE` of the ground before an edit (1.5 mm inside a wall's cut) is judged within
/// `AT_EDGE` after it too: an edit far away buries nobody. One the edit's own cut takes is buried.
#[test]
fn a_soul_near_the_ground_but_off_it_is_judged_near_after_an_edit_far_away() {
    let mut w = world();
    // A wall whose cut ends on a whole millimetre line, x = -5 m + 250 mm + the body's radius and margin.
    let (_, wall) = w.new_box(
        on(w.ground, Vec3::new(-5 * M, 0, -10 * M), surface(w.ground)),
        &[solid(0, 0, 250, 2_000, 1_500)],
    );
    w.setup(vec![wall]);
    let edge = -5 * M + (250 + HUMAN_RADIUS + crate::ground::CUT_ROOM) * MM;
    let near = standing(1, w.ground, Vec3::new(edge - 1_500, 0, -10 * M));
    let t = w.town();
    assert!(t.map.spot_near(w.ground, near.pose.position, 20).is_some());
    assert!(t.map.spot_exact(w.ground, near.pose.position).is_none());
    let (_, far) = w.new_box(
        on(w.ground, Vec3::new(5 * M, 0, -14 * M), surface(w.ground)),
        &[solid(0, 0, 500, 500, 1_500)],
    );
    assert_eq!(w.check(creator(), vec![far], &[near]).1, vec![]);
    // A Soul exactly on the ground 1.5 mm outside the cut, and a crate set down on it: buried.
    let on_ground = standing(2, w.ground, Vec3::new(edge + 1_500, 0, -10 * M));
    let (_, close) = w.new_box(
        on(
            w.ground,
            Vec3::new(edge + 1_500, 0, -10 * M),
            surface(w.ground),
        ),
        &[solid(0, 0, 500, 500, 1_500)],
    );
    let (_, v) = w.check(creator(), vec![close], &[on_ground]);
    assert_eq!(v.iter().map(|u| u.name).collect::<Vec<_>>(), vec![BURIES]);
}

/// Where a body of `build` held in slot 1 of `thing`, at `point` on `floor`, rises from: its stand point `stand` mm in
/// front (+z); standing there when `stood`, else seated at the floor's height.
fn rise_at(
    thing: Id,
    point: Vec3,
    floor: Id,
    (stand, stood): (i64, bool),
    build: Build,
) -> Arc<crate::slots::Rise> {
    let own_at = crate::slots::PlaceAt {
        thing,
        point,
        place: replica::moves::Place {
            slot: 1,
            height: 0,
            stand: [0, stand * MM],
        },
        facing: Quat::IDENTITY,
        floor,
        more: Vec::new(),
        turns: Vec::new(),
        yaw: 0,
    };
    Arc::new(crate::slots::Rise {
        from: own_at.clone(),
        here: own_at.clone(),
        stood,
        holds: false,
        build,
        around: Arc::new(crate::slots::Around {
            own: Vec::new(),
            places: vec![own_at],
        }),
    })
}

/// Soul `n` held by the rise `r` in slot 1 of its thing.
fn held_by(n: u64, r: &Arc<crate::slots::Rise>) -> Who {
    Who {
        pose: in_slot(r.here.thing, 1),
        rise: Some(Arc::clone(r)),
        ..standing(n, r.here.floor, Vec3::ZERO)
    }
}

/// #8000's cost, measured, not checked (run by hand: `cargo test --release -p sim --lib i8000_the_judges_cost --
/// --ignored --nocapture`): the judge of one change (a box placed) with eight and with twenty Souls held in places,
/// standing on clear ground, with their stand points covered (each climbs out), and giants. Apart, as they run: the
/// change's check, off the clock thread, which finds each rise's end after the change (and before it, the first time on
/// a town's map); its commit tick, which reads them again from the same guard; and a commit tick on which every held
/// Soul took its place after the check, so nothing was found before: the most a tick can ask.
#[test]
#[ignore = "a measurement, run by hand"]
#[allow(clippy::disallowed_methods)] // it times the judge on the wall clock
fn i8000_the_judges_cost() {
    let covered = [solid(0, 1_200, 500, 300, 1_500)];
    let cases: [(&str, i64, Build, &[[i64; 9]]); 4] = [
        ("clear", 900, Build::STANDARD, &[]),
        ("stand points covered", 900, Build::STANDARD, &covered),
        ("giants", 1_500, GIANT, &[]),
        ("giants, stand points covered", 1_500, GIANT, &covered),
    ];
    for (what, stand, build, row) in cases {
        for n in [8i64, 20] {
            let mut w = world();
            let g = w.ground;
            let (mut setup, mut held) = (Vec::new(), Vec::new());
            for k in 0..n {
                let at = Vec3::new((-27 + 6 * (k % 10)) * M, 0, (-22 + 12 * (k / 10)) * M);
                let (thing, c) = w.new_holder(on(g, at, surface(g)));
                setup.push(c);
                if !row.is_empty() {
                    setup.push(w.new_box(on(g, at, surface(g)), row).1);
                }
                held.push(held_by(
                    10 + k as u64,
                    &rise_at(thing, at, g, (stand, true), build),
                ));
            }
            w.setup(setup);
            // The same Souls a hand's breadth along in their places: no rise of theirs is kept.
            let moved = |by: i64| -> Vec<Who> {
                let step = |r: &Arc<crate::slots::Rise>| {
                    let mut r = (**r).clone();
                    r.here.point.x += by;
                    Arc::new(r)
                };
                (held.iter())
                    .map(|h| Who {
                        rise: h.rise.as_ref().map(step),
                        ..h.clone()
                    })
                    .collect()
            };
            let p = Vec3::new(-6 * M, 0, 19 * M);
            let change = w
                .new_box(on(g, p, surface(g)), &[solid(0, 0, 450, 450, 1_500)])
                .1;
            let part = w.part(creator(), vec![change]);
            let t = w.town();
            let known = Known::of(&t);
            let timed = |guard: &Guard, bodies: &[Who]| {
                let t = std::time::Instant::now();
                let v = std::hint::black_box(guard.judge(bodies));
                let us = t.elapsed().as_micros();
                assert_eq!(v, vec![], "{what}");
                us
            };
            let (mut check, mut tick, mut new) = (Vec::new(), Vec::new(), Vec::new());
            // A giant's guard is its own class's, cut whole here (so each check finds both ends); the judge is the same.
            let giant = build.size != Size::Standard;
            for k in 0..if giant { 12 } else { 100 } {
                let guard = if giant {
                    super::guard_for(&w.tree, &w.header, Some(g), &part, build.size)
                } else {
                    guard_on(&w.tree, &w.header, &part, &known)
                }
                .expect("a guard");
                check.push(timed(&guard, &held));
                tick.push(timed(&guard, &held));
                for by in 1..=3 {
                    new.push(timed(&guard, &moved(k * 3 + by)));
                }
            }
            for (how, mut us) in [
                ("the check, off the clock", check),
                ("its commit tick", tick),
                ("a tick with every place taken since the check", new),
            ] {
                let first = us[0];
                us.sort_unstable();
                println!(
                    "#8000 cost, {n} held, {what}, {how}: first {first} us; p50 {} us, p95 {} us, most {} us",
                    us[us.len() / 2],
                    us[us.len() * 95 / 100],
                    us[us.len() - 1]
                );
            }
        }
    }
}

/// A giant's build, its height aside.
const GIANT: Build = Build {
    size: Size::Giant,
    ..Build::STANDARD
};

#[test]
fn i8000_the_judge_stands_a_rise_where_the_world_does() {
    // The judge asks a rise of the route map and the terrain, the world of its surfaces: the same ground, held at the same
    // height, the same water under it, at every point round a place, on the open ground among boxes and on a floor.
    use crate::slots::Footing;
    for build in [Build::STANDARD, GIANT] {
        let mut w = world();
        let g = w.ground;
        let boxes = w
            .new_box(
                on(g, Vec3::new(-5 * M, 0, -10 * M), surface(g)),
                &[
                    solid(700, 400, 500, 80, 1_500),
                    [-900, -200, 300, 300, 400, 0, 140, 5, 0],
                    [0, 1_300, 600, 60, 0, 1_900, 2_400, 5, 0],
                ],
            )
            .1;
        w.setup(vec![boxes]);
        let mut t = w.town();
        t.prepare_classes([build.size].into_iter()).expect("cut");
        let surfaces = t.surfaces_for(build.size).expect("its surfaces");
        let (map, tops) =
            crate::routes::Map::build_with_tops(&w.tree, g, build.size, &|_| 0).expect("a map");
        let side = super::Side::of(map, tops.map(Arc::new));
        let (mut stands, mut off) = (0, 0);
        for (node, c) in [
            (g, Vec3::new(-5 * M, 0, -10 * M)),
            (g, Vec3::new(16 * M, 0, 0)),
            (w.floor1, Vec3::new(0, 0, 0)),
        ] {
            let far = 3 * M;
            let around = [c.x - far, c.z - far, c.x + far, c.z + far];
            let on_side = super::OnSide {
                side: &side,
                ground: side.map.ground_in(node, around),
                node,
                tops: side.tops.as_deref().filter(|_| !side.map.is_floor(node)),
                build,
                has: HANDS | CLIMB,
            };
            let frame = Frame { node, slot: None };
            let step = 70_000;
            for i in -(far / step)..=far / step {
                for j in -(far / step)..=far / step {
                    let p = Vec3::new(c.x + i * step, 0, c.z + j * step);
                    let world = surfaces
                        .get(&node)
                        .and_then(|s| s.place_built(id(1), frame, p, Quat::IDENTITY, build).ok())
                        .map(|b| b.pose.position);
                    assert_eq!(on_side.stand(p), world, "{build:?} at {p:?} on {node:?}");
                    assert_eq!(on_side.holds(p), world.is_some());
                    assert_eq!(
                        on_side.wet(p),
                        crate::mover::Floors::wet(&t, node, p),
                        "{p:?}"
                    );
                    if world.is_some() {
                        stands += 1;
                    } else {
                        off += 1;
                    }
                }
            }
        }
        println!("{build:?}: stands at {stands} points, off the floor at {off}");
        assert!(stands > 100 && off > 100, "both asked");
    }
}

#[test]
fn i8000_a_rise_s_end_is_found_once_on_each_map() {
    // The town's map keeps where a rise ends on it for every change judged on it, and never past a change of the
    // ground; a change's guard keeps where it ends after the change, for its commit tick.
    let mut w = world();
    let g = w.ground;
    let at = Vec3::new(-5 * M, 0, -10 * M);
    let (stall, c) = w.new_holder(on(g, at, surface(g)));
    w.setup(vec![c]);
    let rise = rise_at(stall, at, g, (900, true), Build::STANDARD);
    let held = held_by(1, &rise);
    let mut t = w.town();
    let kept = |rises: &super::Rises| rises.end(&rise, held.has, || panic!("searched again"));
    let put = |w: &mut W, x: i64, row: [i64; 9]| {
        let p = Vec3::new(at.x + x * MM, 0, at.z);
        let c = w.new_box(on(g, p, surface(g)), &[row]).1;
        w.part(creator(), vec![c])
    };
    let load = solid(0, 900, 450, 450, 1_500);
    for x in [3_000, -3_000] {
        let p = put(&mut w, x, load);
        let guard = guard_on(&w.tree, &w.header, &p, &Known::of(&t)).expect("a guard");
        assert_eq!(guard.judge(std::slice::from_ref(&held)), vec![]);
        assert_eq!(guard.judge(std::slice::from_ref(&held)), vec![]);
        let stand = Vec3::new(at.x, 0, at.z + 900 * MM);
        assert_eq!(kept(&t.map.rises).map(|e| e.to), Some(stand), "the map's");
        let after = &guard.sides.as_ref().expect("both sides").rises;
        assert_eq!(kept(after).map(|e| e.to), Some(stand), "the guard's");
    }
    // Solid ground over the place and all round it stands (written by the world: the town installs it): the rise ends
    // nowhere now, so no change after it can shut it in. By the first map's answer the next would be refused.
    let over = put(&mut w, 0, solid(0, 0, 3_600, 3_600, 1_500));
    let basis = t.basis();
    let r = Town::rebuild(w.tree.frozen(), &w.header, g, &t.versions, &basis, &over)
        .expect("the ground with the block");
    t.install(r, &over).expect("the block stands");
    w.tree.apply(&w.header, &over).expect("the block stands");
    w.next += over.effects.len() as u64;
    let p = put(&mut w, 6_000, load);
    let (_, v) = check_on(
        &w.tree,
        &w.header,
        &p,
        std::slice::from_ref(&held),
        &Known::of(&t),
    )
    .expect("checked");
    assert_eq!(v, vec![], "it had no way out before this change");
    assert_eq!(kept(&t.map.rises), None, "found again on the changed map");
}

#[test]
fn i8000_a_held_place_is_judged_by_its_own_rise() {
    // A place to stand in on the open ground (a stall's stand, a dancer's place): slot 1 at the holder's origin, its
    // stand point 0.9 m in front (+z). Against the running world's rises: `worldd/tests/buildsafe_rise.rs`.
    let mut w = world();
    let g = w.ground;
    let at = Vec3::new(-5 * M, 0, -10 * M);
    let (stall, c) = w.new_holder(on(g, at, surface(g)));
    w.setup(vec![c]);
    let held = |stood: bool| held_by(1, &rise_at(stall, at, g, (900, stood), Build::STANDARD));
    let (stander, sitter) = (held(true), held(false));
    let from_tree = Who {
        rise: None,
        held_at: None,
        ..stander.clone()
    };
    let judged = |w: &mut W, who: &Who, rows: &[[i64; 9]]| {
        let c = w.new_box(on(g, at, surface(g)), rows).1;
        w.check(creator(), vec![c], std::slice::from_ref(who)).1
    };
    let names = |v: &[Unsafe]| v.iter().map(|u| u.name).collect::<Vec<_>>();
    // A wall across the step from the place to its stand point, the stand point itself clear: no way out but through it,
    // by the step or a climb. The old judge (ground within REACH of the thing) let it through.
    let across = [solid(0, 400, 1_000, 60, 1_500)];
    let v = judged(&mut w, &stander, &across);
    print("#8000 a wall across a held place's step", &v);
    assert_eq!(
        v.iter()
            .map(|u| (u.name, u.soul, u.thing))
            .collect::<Vec<_>>(),
        vec![(CUTS_OFF, stander.soul, Some((stall, Use::In)))]
    );
    assert!(
        v[0].text().contains("no way out of its place in") && v[0].text().contains(", slot 1,"),
        "{}",
        v[0].text()
    );
    assert_eq!(judged(&mut w, &from_tree, &across), vec![], "the old gap");
    // A body seated there is stood on its exit whatever lies between (#7647).
    assert_eq!(judged(&mut w, &sitter, &across), vec![]);
    // The same wall with its under side over a body's head (1.8 m) is walked under.
    for (under, cut) in [(1_700, true), (1_900, false), (2_100, false)] {
        let beam = [0, 400, 1_000, 60, 0, under, 2_500, 5, 0];
        let want = if cut { vec![CUTS_OFF] } else { vec![] };
        assert_eq!(names(&judged(&mut w, &stander, &[beam])), want, "{under}");
    }
    // A crate over its stand point, three metres aside, or a metre beside it: it steps off, or climbs out past it.
    for (x, h) in [(0, 450), (3_000, 450), (1_000, 300)] {
        assert_eq!(
            judged(&mut w, &stander, &[solid(x, 900, h, h, 1_500)]),
            vec![]
        );
    }
    // Walls round it three metres off: it rises as before, into ground that has lost its way out. Shut in, as a body
    // standing there is, and as one read off the tree.
    let ring = [
        solid(0, 3_000, 3_100, 100, 2_500),
        solid(0, -3_000, 3_100, 100, 2_500),
        solid(3_000, 0, 100, 3_100, 2_500),
        solid(-3_000, 0, 100, 3_100, 2_500),
    ];
    for who in [&stander, &sitter, &from_tree] {
        assert_eq!(names(&judged(&mut w, who, &ring)), vec![CUTS_OFF]);
    }
}

/// #8464: a change the open ground takes only in its tiles compares only what it names with itself before, and finds
/// the seats comparing every box the ground holds finds: a crate through an occupied chair with the tiles, the same
/// crate a metre and a half off, and the tiles alone.
#[test]
fn a_ground_changed_only_in_its_tiles_fills_the_seats_reading_every_box_fills() {
    let mut w = world();
    let g = w.ground;
    let at = Vec3::new(-5 * M, 0, -10 * M);
    let (chair, c) = w.new_holder(on(g, at, surface(g)));
    let Change::Create {
        node,
        kind,
        pose,
        audience,
        mut fields,
    } = c
    else {
        unreachable!()
    };
    let slot = Value::Array([1, 0, 450, 0].into_iter().map(int).collect());
    fields.insert(F_SLOTS, Value::Array(vec![slot]));
    let low = solid(0, 0, 250, 250, 450);
    fields.insert(
        F_SOLIDS,
        Value::Array(vec![Value::Array(low.iter().map(|&v| int(v)).collect())]),
    );
    w.setup(vec![Change::Create {
        node,
        kind,
        pose,
        audience,
        fields,
    }]);
    let tiles = || Change::Set {
        node: g,
        field: F_TILES,
        to: Value::Array(Vec::new()),
        by: None,
    };
    let crate_at = |w: &mut W, dx: i64| {
        let p = Vec3::new(at.x + dx * MM, 0, at.z);
        w.new_box(on(g, p, surface(g)), &[solid(0, 0, 300, 300, 1_500)])
            .1
    };
    let (through, off) = (crate_at(&mut w, 0), crate_at(&mut w, 1_500));
    // Where each thing stands before the change, as the guard finds it.
    let places = guard(
        &w.tree,
        &w.header,
        Some(g),
        &w.part(creator(), vec![through.clone()]),
    )
    .expect("guarded")
    .sides
    .expect("a ground")
    .places;
    for (what, changes, slots) in [
        ("through, with the tiles", vec![through, tiles()], 1),
        ("off, with the tiles", vec![off, tiles()], 0),
        ("the tiles alone", vec![tiles()], 0),
    ] {
        let p = w.part(creator(), changes);
        let mut after = w.tree.frozen();
        after.apply(&w.header, &p).expect("the change applies");
        let read = |skip| super::filled_read(&w.tree, &after, &p, g, &places, skip);
        assert!(
            super::overlap::untouched(&w.tree, &after, g, &p).is_some(),
            "{what}: read in part"
        );
        assert_eq!(read(true), read(false), "{what}: the same slots");
        assert_eq!(read(true).len(), slots, "{what}");
    }
    assert!(places.contains_key(&chair), "the chair is a place");
}

/// #8464, the edge the read in part admits: a box placed or moved exactly onto an identical box another thing already
/// has (same corners and heights). Compared with every box the ground held, that box was there before; compared with
/// what the change names, it is new. So the read in part may fill more seats than the whole read, never fewer (fast ⊇
/// slow): here a crate made, and a crate moved, onto a twin standing through an occupied chair fill its slot.
#[test]
fn a_box_onto_an_identical_box_fills_at_least_the_seats_reading_every_box_fills() {
    let mut w = world();
    let g = w.ground;
    let at = Vec3::new(-5 * M, 0, -10 * M);
    let (chair, c) = w.new_holder(on(g, at, surface(g)));
    let Change::Create {
        node,
        kind,
        pose,
        audience,
        mut fields,
    } = c
    else {
        unreachable!()
    };
    let slot = Value::Array([1, 0, 450, 0].into_iter().map(int).collect());
    fields.insert(F_SLOTS, Value::Array(vec![slot]));
    let crate_box = solid(0, 0, 300, 300, 1_500);
    let crate_at = |w: &mut W, dx: i64| {
        let p = Vec3::new(at.x + dx * MM, 0, at.z);
        w.new_box(on(g, p, surface(g)), &[crate_box])
    };
    let (_, twin) = crate_at(&mut w, 0);
    let (off, off_made) = crate_at(&mut w, 1_500);
    w.setup(vec![
        Change::Create {
            node,
            kind,
            pose,
            audience,
            fields,
        },
        twin,
        off_made,
    ]);
    let tiles = || Change::Set {
        node: g,
        field: F_TILES,
        to: Value::Array(Vec::new()),
        by: None,
    };
    let made = crate_at(&mut w, 0).1;
    let moved = w.moved(off, on(g, at, surface(g)));
    let places = guard(
        &w.tree,
        &w.header,
        Some(g),
        &w.part(creator(), vec![made.clone()]),
    )
    .expect("guarded")
    .sides
    .expect("a ground")
    .places;
    assert!(places.contains_key(&chair), "the chair is a place");
    for (what, change) in [("made", made), ("moved", moved)] {
        let p = w.part(creator(), vec![change, tiles()]);
        let mut after = w.tree.frozen();
        after.apply(&w.header, &p).expect("the change applies");
        assert!(
            super::overlap::untouched(&w.tree, &after, g, &p).is_some(),
            "{what}: read in part"
        );
        let read = |skip| super::filled_read(&w.tree, &after, &p, g, &places, skip);
        let (fast, slow) = (read(true), read(false));
        assert!(
            fast.is_superset(&slow),
            "{what}: fast {fast:?} holds slow {slow:?}"
        );
        assert!(
            fast.contains(&(chair, 1)),
            "{what}: the chair's slot is filled"
        );
    }
}

/// #11564: who is asked whether it walks to a place counts no door that is locked to it, nor a place that it could leave by
/// such a door and not come back to; who has the key does. Asked again with other locks, there is something new to find.
#[test]
fn i11564_who_walks_to_a_place_goes_through_no_door_locked_to_it() {
    let mut w = world();
    let f = w.floor1;
    // The narrow door to the landing blocked: the corridor and the south room above are all that is left to them.
    let (_, c) = w.crate_on_floor1([-2_000, 0], 300, 600);
    let p = w.part(creator(), vec![c]);
    let g = guard(&w.tree, &w.header, Some(w.ground), &p).expect("checked");
    let b = Building::read(&w.tree, w.building).expect("the building's links");
    let to_b = w.link_near(Kind::Doorway, [1_000, -550]);
    let door = b.links.iter().find(|l| l.id == to_b).and_then(|l| l.door);
    let door = door.expect("a door in its doorway");
    let at = |x: i64, z: i64| Vec3::new(x * MM, FLOOR_1, z * MM);
    let (room, corridor) = (at(5_000, -3_000), at(2_500, 0));
    let [inside, outside] = [(1, room), (2, corridor)].map(|(n, p)| standing(n, f, p));
    let locked = |keys: &[Id]| {
        let lock = Lock {
            keys: keys.iter().copied().collect::<BTreeSet<Id>>(),
            says: None,
        };
        Arc::new(Locks(BTreeMap::from([(door, lock)])))
    };
    let none = Arc::new(Locks::default());
    let (shut, theirs) = (locked(&[]), locked(&[inside.body, outside.body]));
    // Asked in the open ground's frame.
    let map = &g.sides.as_ref().unwrap().after.map;
    let gets = |who: &Who, to: Vec3, locks: &Arc<Locks>| {
        let q = map.spot_near(f, to, 20).expect("on the floor").piece;
        let to = map.world(q, [to.x / MM, to.y / MM, to.z / MM]);
        let to = Vec3::new(to[0] * MM, to[1] * MM, to[2] * MM);
        g.walks_to(who, to, 400, locks)
    };
    for who in [&inside, &outside] {
        for to in [room, corridor] {
            assert!(gets(who, to, &none), "no door is locked");
            assert!(gets(who, to, &theirs), "they have its key");
        }
    }
    // It lets out one way: from one side the other is reached, and that one's own place is sure to nobody from there.
    let across = [(&inside, corridor), (&outside, room)].map(|(w, to)| gets(w, to, &shut));
    let own = [(&inside, room), (&outside, corridor)].map(|(w, to)| gets(w, to, &shut));
    assert_ne!(across[0], across[1]);
    assert_eq!(own, [across[1], across[0]]);

    let g = guard(&w.tree, &w.header, Some(w.ground), &p).expect("checked");
    assert!(!g.has_ways(&inside, &shut), "nobody asked yet");
    g.finds_ways(&inside, &shut);
    assert!(g.has_ways(&inside, &shut) && g.has_ways(&outside, &shut));
    assert!(!g.has_ways(&inside, &none), "it was undone since");
    assert!(!g.has_ways(&inside, &theirs), "they have its key since");
}

/// #11730: what a world says of the things that stand shut in it: `things` as long as each stands, and one door that is
/// locked while its field [`LOCKED`] is set, to all but `key`.
struct Shut {
    things: Vec<Opening>,
    door: Id,
    key: Option<Id>,
}

const LOCKED: u64 = 28;

impl Opens for Shut {
    fn openings(&self, tree: &Tree, _: Id) -> Vec<Opening> {
        let there = |o: &&Opening| tree.handle(o.thing).is_some();
        self.things.iter().filter(there).cloned().collect()
    }

    fn locks(&self, tree: &Tree, doors: &BTreeSet<Id>) -> Arc<Locks> {
        let n = tree.handle(self.door).and_then(|h| tree.node(h));
        let locked = n.is_some_and(|n| n.fields().get(&LOCKED) == Some(&Value::Uint(1)));
        let lock = Lock {
            keys: self.key.into_iter().collect(),
            says: None,
        };
        let lock = (locked && doors.contains(&self.door)).then_some((self.door, lock));
        Arc::new(Locks(lock.into_iter().collect()))
    }
}

/// #11730: who is shut in keeps the way to what opens it, whatever would bar it: something put down at it, a wall in the
/// way, a door locked on the way. What bars none of it passes, and so does what leaves a second way to open it. Nobody is
/// kept who could get out before, or who could open nothing.
#[test]
fn i11730_who_is_shut_in_keeps_the_way_to_what_opens_it() {
    let mut w = world();
    let f = w.floor1;
    let b = Building::read(&w.tree, w.building).expect("the building's links");
    let to_b = w.link_near(Kind::Doorway, [1_000, -550]);
    let door = b.links.iter().find(|l| l.id == to_b).and_then(|l| l.door);
    let door = door.expect("a door in its doorway");
    // A lid over the narrow door to the landing: the corridor and the rooms off it are all that is left inside.
    let (lid, c) = w.crate_on_floor1([-2_000, 0], 300, 600);
    w.setup(vec![c]);
    let t = w.town();
    let at = |x: i64, z: i64| Vec3::new(x * MM, FLOOR_1, z * MM);
    // The open ground's frame, as a world says where things are.
    let there = |x: i64, z: i64| {
        let q = t.map.spot_near(f, at(x, z), 1_000).expect("on it").piece;
        let p = t.map.world(q, [x, FLOOR_1 / MM, z]);
        Vec3::new(p[0] * MM, p[1] * MM, p[2] * MM)
    };
    let lifts = |act: &str, to: Vec3| {
        // As wide as the corridor: the rest of the lid is in its walls.
        let ring = [[-2_300, -450], [-1_700, -450], [-1_700, 450], [-2_300, 450]];
        // The lid's corners lie on no ground: from the corridor's middle, which does.
        let o = there(2_500, 0);
        let x = there(3_500, 0).minus(o).unwrap();
        let ring = ring.map(|[px, pz]| {
            let (dx, dz) = (px - 2_500, pz);
            [
                o.x + (x.x * dx - x.z * dz) / 1_000,
                o.z + (x.z * dx + x.x * dz) / 1_000,
            ]
        });
        let mut o = Opening {
            thing: lid,
            act: act.into(),
            at: vec![to],
            near: 600,
            edges: Vec::new(),
        };
        o.along(&ring, (there(2_500, 0).y, there(2_500, 0).y + 1_500 * MM));
        o
    };
    let handle = lifts("lift", there(5_000, -3_000));
    let inside = standing(1, f, at(2_500, 0));
    let by_it = standing(2, f, at(0, -2_500));
    let outside = standing(3, f, at(-4_000, 0));
    let all = [inside.clone(), by_it.clone(), outside.clone()];
    let none = BTreeMap::new();
    let known = Known::of(&t);
    assert!(anybody_inside(&known, &all, &none));
    assert!(!anybody_inside(
        &known,
        std::slice::from_ref(&outside),
        &none
    ));

    let says = |shut: &Shut, w: &W, p: &Part| -> Vec<(Id, &'static str, Option<(Id, Use)>)> {
        let known = Known::of(&t).inside(shut, &all);
        let (g, v) = check_on(&w.tree, &w.header, p, &all, &known).expect("checked");
        print("#11730", &v);
        assert_eq!(g.judge(&all), v, "as it lands");
        v.iter().map(|u| (u.soul, u.name, u.thing)).collect()
    };
    let shut = |things: &[&Opening], key: Option<Id>| Shut {
        things: things.iter().map(|o| Opening::clone(o)).collect(),
        door,
        key,
    };
    let of = |w: &Who| (w.soul, CUTS_OFF, Some((lid, Use::Opens)));
    let one = shut(&[&handle], None);

    let (_, c) = w.crate_on_floor1([5_000, -3_000], 900, 900);
    let on_it = w.part(creator(), vec![c]);
    assert_eq!(says(&one, &w, &on_it), [of(&inside), of(&by_it)]);
    let (_, c) = w.crate_on_floor1([3_000, -3_000], 300, 300);
    let beside = w.part(creator(), vec![c]);
    assert!(says(&one, &w, &beside).is_empty());
    let (_, c) = w.crate_on_floor1([1_000, -750], 600, 100);
    let wall = w.part(creator(), vec![c]);
    // It bars who is by the handle as well: lifted, the lid lets out the corridor alone.
    assert_eq!(says(&one, &w, &wall), [of(&inside), of(&by_it)]);
    let lock = w.part(
        creator(),
        vec![Change::Set {
            node: door,
            field: LOCKED,
            to: Value::Uint(1),
            by: None,
        }],
    );
    let locked = says(&one, &w, &lock);
    assert!(locked.contains(&of(&inside)), "{locked:?}");
    let theirs = says(&shut(&[&handle], Some(inside.body)), &w, &lock);
    assert!(!theirs.contains(&of(&inside)), "it has the key: {theirs:?}");

    // Another handle in the corridor; nothing that opens it, and a lid taken away.
    let near = lifts("push", there(3_500, 0));
    let two = shut(&[&handle, &near], None);
    assert!(says(&two, &w, &on_it).is_empty());
    let far = says(&two, &w, &wall);
    assert!(!far.contains(&of(&inside)), "{far:?}");
    assert!(says(&shut(&[], None), &w, &on_it).is_empty());
    let gone = w.part(creator(), vec![Change::Remove { node: lid }]);
    assert!(says(&one, &w, &gone).is_empty());
}
