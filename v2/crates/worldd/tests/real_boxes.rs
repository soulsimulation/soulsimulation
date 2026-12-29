//! #11384: a thing that was put down before its kind's entry listed its solid boxes stands in one box of its size. At a
//! world's next start it gets the listed ones, and a ride its riders' places, unless that would put a box into somebody or
//! something or take away what they stand on. So does a low thing whose one box is as high as its highest part (#11397). What the world was laid out with keeps what its facts gave it.
use std::collections::BTreeMap;
use std::sync::Arc;

use replica::effects::{
    Actor, Body, Cause, Change, ChangeRec, Effect, Envelope, Header, Part, Rest,
};
use replica::encode::{Name, Value};
use replica::ids::{Id, Scope};
use replica::kinds::defined;
use replica::pose::{Frame, Pose, Quat, Support, Vec3};
use replica::rules::json::{self, Value as Json};
use replica::tree::Tree;
use replica::world_model::Audience;
use sim::ground::scene::{F_SLOTS, F_SOLIDS};
use worldd::engine::Engine;

/// Where the gate stands: open ground of the test world.
const AT: Vec3 = Vec3 {
    x: -36_000_000,
    y: 0,
    z: 30_000_000,
};

/// A gate, 4 m wide, 3 m high and 2 m deep, that carries a rider from one side to the other: two posts, `off` mm to the left
/// and right of its middle, one before and one behind it, a seat between them and a shelf.
fn gate(off: i64) -> Json {
    let text = format!(
        r#"{{"format":"souls-entry/1","kind":"test:gate","owner":"thing",
        "geometry":{{"bounds_mm":[4000,3000,2000],"solids_mm":[[-{off},500,100,400,0,0,3000],[{off},-500,100,400,0,0,3000]]}},
        "points":{{"on":{{"role":"stand","at_mm":[0,0,2500]}},"off":{{"role":"stand","at_mm":[0,0,-2500]}}}},
        "slots":{{"seat":{{"admits":"body","posture":"sit","at_mm":[-500,890,-200],"stand":"on"}},"shelf":{{"admits":"thing","at_mm":[0,1000,0]}}}},
        "ride":{{"seats":["seat"],"stops":["on","off"],"returns":false,"start":"ride","speed_mm_s":1000,"ground":"level"}},
        "motion":{{"how":"fixed"}}}}"#
    );
    json::parse(&text).unwrap()
}

/// A box of 200 mm.
fn crate_() -> Json {
    json::parse(r#"{"format":"souls-entry/1","kind":"test:crate","owner":"thing","geometry":{"bounds_mm":[200,200,200]},"motion":{"how":"fixed"}}"#).unwrap()
}

/// A mat with no box, where somebody lies.
fn mat() -> Json {
    json::parse(r#"{"format":"souls-entry/1","kind":"test:mat","owner":"thing","geometry":{"bounds_mm":[800,20,2000]},"points":{"by":{"role":"stand","at_mm":[600,0,0]}},"slots":{"place":{"admits":"body","posture":"lie","at_mm":[0,20,0],"stand":"by"}},"motion":{"how":"fixed"}}"#).unwrap()
}

fn rows(all: &[&[i64]]) -> Value {
    let n = |v: &i64| match u64::try_from(*v) {
        Ok(u) => Value::Uint(u),
        Err(_) => Value::Nint(v.unsigned_abs() - 1),
    };
    let row = |r: &&[i64]| Value::Array(r.iter().map(n).collect());
    Value::Array(all.iter().map(row).collect())
}

/// The box of the gate's size, and its slots as they were when it was put down: the seat higher up, the shelf lower.
fn of_its_size() -> Value {
    rows(&[&[0, 0, 2000, 1000, 0, 0, 3000]])
}
fn old_slots() -> Value {
    rows(&[&[1, -500, 1500, 0, 0, 1], &[2, 0, 900, 0, 0, 1]])
}

fn posts(off: i64) -> Value {
    rows(&[
        &[-off, 500, 100, 400, 0, 0, 3000],
        &[off, -500, 100, 400, 0, 0, 3000],
    ])
}

/// A shipped kind, `name` in the folder `of`, under a name of the test's: the sleeping mat, whose pillow is higher than
/// what one lies on, or the road, whose kerbs are higher than what one walks on.
fn shipped(of: &str, name: &str) -> Json {
    let kinds = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../content/kinds/");
    let text = std::fs::read_to_string(format!("{kinds}{of}/{name}.json")).unwrap();
    json::parse(&text.replace(&format!("eden:{name}"), &format!("test:{name}"))).unwrap()
}

/// Its box as it was, as high as its pillow, and as it is now.
fn at_the_pillow() -> Value {
    rows(&[&[0, 0, 410, 1000, 0, 0, 150]])
}
fn at_the_mattress() -> Value {
    rows(&[&[0, 0, 410, 1000, 0, 0, 70]])
}

struct World {
    tree: Tree,
    header: Header,
    rules: replica::tree::Rules,
    ground: Id,
    kinds: BTreeMap<&'static str, Name>,
    entries: Arc<Json>,
    seeded: Vec<Id>,
    last: u64,
}

impl World {
    fn new(gate: Json) -> World {
        let mut im = import_eden::load(&testworld::generate(1, 0).unwrap().text).unwrap();
        let header = Header::read(&im.log.0).unwrap();
        let mut kinds = BTreeMap::new();
        let entries = [
            ("test:gate", gate),
            ("test:crate", crate_()),
            ("test:mat", mat()),
            ("test:sleeping_mat", shipped("rest", "sleeping_mat")),
            ("test:road", shipped("scenery", "road")),
        ];
        let thing = r#""thing","geometry":{"bounds_mm":[100,100,100]},"motion":{"how":"fixed"}"#;
        for (name, owner) in [
            ("test:gate", thing),
            ("test:crate", thing),
            ("test:mat", thing),
            ("test:sleeping_mat", thing),
            ("test:road", thing),
            ("test:soul", r#""family""#),
        ] {
            let plain = format!(r#"{{"format":"souls-entry/1","kind":"{name}","owner":{owner}}}"#);
            let d = defined::read(plain.as_bytes(), &|_| false).unwrap();
            im.rules.kinds.insert(d.full.clone(), d.kind.clone());
            kinds.insert(name, Name::new(&d.full).unwrap());
        }
        let entries = entries.map(|(k, e)| (k.to_owned(), e));
        let mut w = World {
            ground: im.nodes["ground"],
            tree: im.tree,
            header,
            rules: im.rules,
            kinds,
            entries: Arc::new(Json::Obj(entries.to_vec())),
            seeded: Vec::new(),
            last: 0,
        };
        // Each is defined in the world as a release's start does it: by its name, the record empty, so its entry is the
        // catalogue's.
        let root = im.nodes["world"];
        let names: Vec<Name> = w.kinds.values().cloned().collect();
        let definition = Name::new(&defined::kind().0).unwrap();
        w.kinds.insert("souls:kind", definition);
        for name in names {
            let pose = Pose {
                frame: Frame {
                    node: root,
                    slot: None,
                },
                position: Vec3::ZERO,
                orientation: Quat::IDENTITY,
                support: Support::Surface {
                    surface: root,
                    height: 0,
                },
            };
            let fields = [
                (defined::NAME, Value::Text(name)),
                (defined::ENTRY, Value::Bytes(Vec::new())),
            ];
            w.put("souls:kind", pose, fields.into());
        }
        w
    }

    fn apply(&mut self, mut effects: Vec<Effect>) {
        for (i, e) in effects.iter_mut().enumerate() {
            e.envelope.sequence = self.tree.next() + i as u64;
        }
        let part = Part::of_effects(self.header.hash().to_bytes(), effects).unwrap();
        self.tree.apply(&self.header, &part).unwrap();
    }

    fn put(&mut self, kind: &str, pose: Pose, fields: BTreeMap<u64, Value>) -> Id {
        self.last += 1;
        let node = Id::new(Scope([97; 16]), self.last).unwrap();
        self.apply(vec![Effect {
            envelope: Envelope {
                sequence: 0,
                at: 0,
                cause: Cause::World,
                actor: Actor::World,
                audience: Audience::Everyone,
                node: pose.frame.node,
            },
            body: Body::Changes(vec![ChangeRec {
                change: Change::Create {
                    node,
                    kind: self.kinds[kind].clone(),
                    pose,
                    audience: Audience::Everyone,
                    fields,
                },
                rest: Rest::new(),
            }]),
            events: None,
            rest: Rest::new(),
        }]);
        node
    }

    /// `kind` on the ground, `[x, y, z]` mm from [`AT`], with `fields`.
    fn stand(&mut self, kind: &str, at: [i64; 3], fields: &[(u64, Value)]) -> Id {
        self.hover(kind, at, 0, fields)
    }

    /// [`World::stand`], `over` mm above what it stands on.
    fn hover(&mut self, kind: &str, at: [i64; 3], over: i64, fields: &[(u64, Value)]) -> Id {
        let [x, y, z] = at.map(|n| n * 1000);
        let pose = Pose {
            frame: Frame {
                node: self.ground,
                slot: None,
            },
            position: Vec3::new(AT.x + x, AT.y + y, AT.z + z),
            orientation: Quat::IDENTITY,
            support: Support::Surface {
                surface: self.ground,
                height: over * 1000,
            },
        };
        self.put(kind, pose, fields.iter().cloned().collect())
    }

    /// The gate as it was put down before its entry listed its posts.
    fn old_gate(&mut self, at: [i64; 3]) -> Id {
        self.stand(
            "test:gate",
            at,
            &[(F_SOLIDS, of_its_size()), (F_SLOTS, old_slots())],
        )
    }

    fn engine(&self) -> Engine {
        let laid = import_eden::FactPlaces {
            seeded: self.seeded.iter().copied().collect(),
            ..Default::default()
        };
        Engine::new(
            self.header.clone(),
            self.rules.clone(),
            vec![],
            Scope([98; 16]),
        )
        .with_loads(&self.entries)
        .with_laid(&Arc::new(laid))
    }

    fn start(&mut self) -> Vec<Effect> {
        let effects = self.engine().starting_geometry(&self.tree, 1).unwrap();
        self.apply(effects.clone());
        effects
    }

    fn field(&self, id: Id, field: u64) -> Option<Value> {
        let n = self.tree.node(self.tree.handle(id)?)?;
        n.fields().get(&field).cloned()
    }

    fn at(&self, id: Id) -> Vec3 {
        let n = self.tree.node(self.tree.handle(id).unwrap()).unwrap();
        n.place().unwrap().position
    }
}

/// Its posts and no more its box, its riders' seat where the entry has it, and the shelf where it was; it stands where it
/// stood. Once: a second start writes nothing for it. And only at a start.
#[test]
fn a_gate_put_down_before_its_posts_were_listed_gets_them_at_the_next_start() {
    let mut w = World::new(gate(1900));
    let gate = w.old_gate([0, 0, 0]);
    let running = w.engine().resting_geometry(&w.tree, 1).unwrap();
    assert!(running.iter().all(|e| e.envelope.node != gate), "running");
    let before = w.at(gate);
    w.start();
    assert_eq!(w.field(gate, F_SOLIDS), Some(posts(1900)));
    let slots = rows(&[&[1, -500, 890, -200, 0, 1], &[2, 0, 900, 0, 0, 1]]);
    assert_eq!(w.field(gate, F_SLOTS), Some(slots));
    assert_eq!(w.at(gate), before);
    let again = w.start();
    assert!(again.iter().all(|e| e.envelope.node != gate), "once");
}

/// What the world was laid out with keeps its box, and so does one whose box somebody gave it, or whose entry lists none.
#[test]
fn a_box_that_is_not_the_worlds_stand_in_is_kept() {
    let mut w = World::new(gate(1900));
    let laid = w.old_gate([0, 0, 0]);
    w.seeded.push(laid);
    let own = rows(&[&[0, 0, 2000, 1000, 0, 0, 2999]]);
    let given = w.stand("test:gate", [0, 0, 6000], &[(F_SOLIDS, own.clone())]);
    let its_size = rows(&[&[0, 0, 100, 100, 0, 0, 200]]);
    let plain = w.stand("test:crate", [0, 0, -6000], &[(F_SOLIDS, its_size.clone())]);
    w.start();
    assert_eq!(w.field(laid, F_SOLIDS), Some(of_its_size()));
    assert_eq!(w.field(laid, F_SLOTS), Some(old_slots()));
    assert_eq!(w.field(given, F_SOLIDS), Some(own));
    assert_eq!(w.field(plain, F_SOLIDS), Some(its_size));
}

/// A gate keeps its box, whole, while one of its posts would stand in a Soul, in a place where somebody lies or in a thing
/// its box was not in, while something stands on top of the box, and while somebody rides it. Nobody and nothing moves.
/// When that is gone, the next start gives it its posts.
#[test]
fn a_gate_keeps_its_box_while_a_real_one_would_be_in_somebodys_way() {
    // Its posts at 2.1 m from its middle, half outside its size.
    let crate_box = || vec![(F_SOLIDS, rows(&[&[0, 0, 100, 100, 0, 0, 200]]))];
    for (what, kind, at, over, fields) in [
        ("a Soul by a post", "test:soul", [2300, 0, -500], 0, vec![]),
        ("a Soul on top", "test:soul", [0, 3000, 0], 0, vec![]),
        (
            "one that floats there",
            "test:soul",
            [0, 3300, 0],
            300,
            vec![],
        ),
        ("a crate on top", "test:crate", [0, 3000, 0], 0, crate_box()),
        (
            "one at a post",
            "test:crate",
            [2280, 0, -500],
            0,
            crate_box(),
        ),
        ("a mat at a post", "test:mat", [2300, 0, -500], 0, vec![]),
    ] {
        let mut w = World::new(gate(2100));
        let gate = w.old_gate([0, 0, 0]);
        let other = w.hover(kind, at, over, &fields);
        let stood = (w.at(gate), w.at(other));
        w.start();
        assert_eq!(w.field(gate, F_SOLIDS), Some(of_its_size()), "{what}");
        assert_eq!(w.field(gate, F_SLOTS), Some(old_slots()), "{what}");
        assert_eq!((w.at(gate), w.at(other)), stood, "{what}");
        w.apply(vec![Effect {
            envelope: Envelope {
                sequence: 0,
                at: 0,
                cause: Cause::World,
                actor: Actor::World,
                audience: Audience::Everyone,
                node: other,
            },
            body: Body::Changes(vec![ChangeRec {
                change: Change::Remove { node: other },
                rest: Rest::new(),
            }]),
            events: None,
            rest: Rest::new(),
        }]);
        w.start();
        assert_eq!(w.field(gate, F_SOLIDS), Some(posts(2100)), "{what}, gone");
    }
}

#[test]
fn a_ride_with_a_rider_keeps_its_box_and_its_seats() {
    let mut w = World::new(gate(1900));
    let gate = w.old_gate([0, 0, 0]);
    let seated = Pose {
        frame: Frame {
            node: gate,
            slot: Some(1),
        },
        position: Vec3::ZERO,
        orientation: Quat::IDENTITY,
        support: Support::Slot,
    };
    w.put("test:soul", seated, BTreeMap::new());
    w.start();
    assert_eq!(w.field(gate, F_SOLIDS), Some(of_its_size()));
    assert_eq!(w.field(gate, F_SLOTS), Some(old_slots()));
}

/// What the old box was in or as near to already keeps nobody from getting on, as it is no worse off: a crate at the foot
/// of a post, a mat beside one, and a Soul who stayed before it, 500 mm away.
#[test]
fn what_the_old_box_was_as_near_to_does_not_hold_the_gate_back() {
    for (kind, at) in [
        ("test:crate", [1900, 0, -500]),
        ("test:mat", [1900, 0, -1100]),
        ("test:soul", [1900, 0, -1500]),
    ] {
        let mut w = World::new(gate(1900));
        let gate = w.old_gate([0, 0, 0]);
        let its_size = rows(&[&[0, 0, 100, 100, 0, 0, 200]]);
        let fields = [(F_SOLIDS, its_size)];
        let other = w.stand(kind, at, if kind == "test:crate" { &fields } else { &[] });
        let stood = w.at(other);
        w.start();
        assert_eq!(w.field(gate, F_SOLIDS), Some(posts(1900)), "{kind}");
        assert_eq!(w.at(other), stood, "{kind}");
    }
}

/// Two gates side by side, each with a post in the other's old box, are judged by what both become.
#[test]
fn two_side_by_side_get_their_posts_together() {
    let mut w = World::new(gate(2100));
    let pair = [w.old_gate([0, 0, 0]), w.old_gate([4100, 0, 0])];
    w.start();
    for gate in pair {
        assert_eq!(w.field(gate, F_SOLIDS), Some(posts(2100)));
    }
}

/// A sleeping mat with the box it had before, `z` mm off.
fn old_mat(w: &mut World, z: i64) -> Id {
    let old = (F_SOLIDS, at_the_pillow());
    w.stand("test:sleeping_mat", [0, 0, z], &[old])
}

/// A mat that stood before its box came down to where one lies is that low at the next start, once, where nobody and nothing
/// is on it. One somebody gave another box keeps it, and so does one the world was laid out with.
#[test]
fn a_mat_put_down_before_comes_down_to_its_mattress_at_the_next_start() {
    let mut w = World::new(gate(1900));
    let own = rows(&[&[0, 0, 410, 1000, 0, 0, 149]]);
    let theirs = (F_SOLIDS, own.clone());
    let given = w.stand("test:sleeping_mat", [0, 0, 6000], &[theirs]);
    let (mat, laid) = (old_mat(&mut w, 0), old_mat(&mut w, -6000));
    w.seeded.push(laid);
    let before = w.at(mat);
    w.start();
    assert_eq!(w.field(mat, F_SOLIDS), Some(at_the_mattress()));
    assert_eq!(w.at(mat), before);
    assert_eq!(w.field(given, F_SOLIDS), Some(own));
    assert_eq!(w.field(laid, F_SOLIDS), Some(at_the_pillow()));
    let again = w.start();
    assert!(again.iter().all(|e| e.envelope.node != mat), "once");
}

/// Who stands on the mat's old top, or a thing that stands there, holds it back, so nobody and nothing is left in the air.
/// Who stands beside it and who lies in the mat's own place hold nothing back: they are where they were.
#[test]
fn who_is_on_a_mats_old_top_holds_it_back_until_they_are_gone() {
    let crate_box = [(F_SOLIDS, rows(&[&[0, 0, 100, 100, 0, 0, 200]]))];
    for (what, kind, at, held) in [
        ("on the mat", "test:soul", [0, 150, 0], true),
        ("on its edge", "test:soul", [400, 150, 900], true),
        ("a crate on it", "test:crate", [100, 150, 200], true),
        ("beside it", "test:soul", [900, 0, 0], false),
    ] {
        let mut w = World::new(gate(1900));
        let mat = old_mat(&mut w, 0);
        let boxes = if kind == "test:crate" {
            &crate_box[..]
        } else {
            &[]
        };
        let other = w.stand(kind, at, boxes);
        let stood = w.at(other);
        for start in ["the first start", "the next"] {
            w.start();
            let low = w.field(mat, F_SOLIDS) == Some(at_the_mattress());
            assert_eq!(low, !held, "{what}, {start}");
            assert_eq!(w.at(other), stood, "{what}, {start}");
        }
    }
    let mut w = World::new(gate(1900));
    let mat = old_mat(&mut w, 0);
    let lies = Pose {
        frame: Frame {
            node: mat,
            slot: Some(1),
        },
        position: Vec3::ZERO,
        orientation: Quat::IDENTITY,
        support: Support::Slot,
    };
    let who = w.put("test:soul", lies, BTreeMap::new());
    w.start();
    assert_eq!(w.field(mat, F_SOLIDS), Some(at_the_mattress()));
    assert_eq!(w.at(who), Vec3::ZERO, "in their place on it");
}

/// A road comes down by 50 mm, no more than what still counts as standing on a top: who stands on the old one holds it back
/// all the same, or they would be left that far over it.
#[test]
fn a_road_comes_down_by_little_and_only_where_nobody_stands_on_it() {
    let high = |top: i64| rows(&[&[0, 0, 4000, 3000, 0, 0, top]]);
    for on_it in [false, true] {
        let mut w = World::new(gate(1900));
        let road = w.stand("test:road", [0, 0, 0], &[(F_SOLIDS, high(90))]);
        let at = if on_it { [1000, 90, 500] } else { [6000, 0, 0] };
        let who = w.stand("test:soul", at, &[]);
        let stood = w.at(who);
        w.start();
        let top = if on_it { 90 } else { 40 };
        assert_eq!(w.field(road, F_SOLIDS), Some(high(top)), "on it: {on_it}");
        assert_eq!(w.at(who), stood, "on it: {on_it}");
    }
}
