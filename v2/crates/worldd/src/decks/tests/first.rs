//! A thing that a start gives boxes for the first time, since a release gave its kind some (#12015): it gets them, but for
//! one that would shut off ground that had a way out. That one stays as it was and is named.

use super::borders::{MIDDLE, OUTSIDE, RING, soul, stands_at};
use super::*;
use sim::edit::safety::Who;

/// A clipped hedge, 3 m long and 1 m thick, whose kind has a box by now.
const CLIPPED: &[u8] = br#"{"format":"souls-entry/1","kind":"way:clipped","owner":"thing","geometry":{"bounds_mm":[3000,1200,1000],"solids_mm":[[0,0,1500,500,0,0,1200]]}}"#;

/// How much the land rises in a metre round what [`W::level`] lays, mm.
const STEP: i32 = 400;

/// The middle of the gap in [`garden`]'s hedge.
const GAP: [i64; 2] = [-60_000, 56_000];

impl W {
    fn engine(&self) -> Engine {
        let (header, scope) = (self.live.header().clone(), Scope([98; 16]));
        Engine::new(header, self.rules.clone(), vec![], scope).with_loads(&self.entries)
    }

    /// The land in `[x0, z0, x1, z1]` (m) laid `up` mm high, with a slope round it that is walked ([`STEP`] a metre).
    fn level(&mut self, [x0, z0, x1, z1]: [i64; 4], up: i32) {
        let steps = up / STEP;
        for k in 1..=steps.abs() {
            let out = i64::from(steps.abs() - k);
            let land = [x0 - out, z0 - out, x1 + out, z1 + out];
            self.edit(vec![self.earth(land, k * STEP * up.signum())])
                .unwrap();
        }
    }

    /// One of `kind` on the open ground at `at`, mm, as it was put down before its kind had a box: an edit today would give
    /// it that.
    fn old_one(&mut self, kind: &str, at: [i64; 2]) -> Id {
        let node = self.ids.mint().unwrap();
        let land = sim::ground::scene::Terrain::of(self.live.tree(), self.ground).unwrap();
        let mut pose = on(self.ground, at);
        pose.position.y = land
            .and_then(|t| t.height_at(pose.position.x, pose.position.z))
            .unwrap_or(0);
        self.create(node, kind, pose, BTreeMap::new());
        node
    }

    fn create(&mut self, node: Id, kind: &str, pose: Pose, fields: BTreeMap<u64, Value>) {
        let change = Change::Create {
            node,
            kind: Name::new(kind).unwrap(),
            pose,
            audience: Audience::Everyone,
            fields,
        };
        let effect = Effect {
            envelope: Envelope {
                sequence: 0,
                at: 7,
                cause: Cause::World,
                actor: Actor::World,
                audience: Audience::Everyone,
                node: pose.frame.node,
            },
            body: Body::Changes(vec![ChangeRec {
                change,
                rest: Rest::new(),
            }]),
            events: None,
            rest: Rest::new(),
        };
        self.write(vec![effect]);
    }

    fn write(&mut self, mut effects: Vec<Effect>) -> usize {
        for (k, e) in effects.iter_mut().enumerate() {
            e.envelope.sequence = self.live.version() + k as u64;
        }
        let n = effects.len();
        if n > 0 {
            let part = Part::of_effects(self.live.header().hash().to_bytes(), effects).unwrap();
            self.live.apply(&part).unwrap();
        }
        n
    }

    /// The whole of what a start writes, written; how many entries. Its maps ask first, and its log is told what they
    /// found.
    fn begin(&mut self) -> usize {
        let (engine, once) = (self.engine(), Once::new());
        let ask = |now| {
            let at = (self.live.tree(), self.live.header(), now);
            let cuts = safety::cuts();
            let effects = at_start(&engine, at, None, &once).expect("it starts");
            (effects, safety::cuts() - cuts)
        };
        let (maps, (log, again)) = (ask(0), ask(9));
        assert_eq!((maps.0.len(), 0), (log.len(), again), "looked at once");
        self.looks = maps.1;
        self.write(log)
    }

    /// What the world gives at a take or a lift while it runs.
    fn running(&self) -> Vec<Effect> {
        let engine = self.engine();
        engine.resting_geometry(self.live.tree(), 9).unwrap()
    }

    fn mark(&self, id: Id) -> Option<Value> {
        let tree = self.live.tree();
        let n = tree.handle(id).and_then(|h| tree.node(h)).unwrap();
        n.fields().get(&F_LAID).cloned()
    }

    /// Which of `first` a start gives [`CLIPPED`]'s box, the mark of each it leaves, and what it says.
    fn looked(&self, first: &[Id], bodies: &[Who]) -> (Vec<Id>, BTreeMap<Id, u64>, Vec<String>) {
        let one = [0, 0, 1_500, 500, 0, 0, 1_200].map(int).to_vec();
        let boxes = Value::Array(vec![Value::Array(one)]);
        let first = first.iter().map(|id| (*id, boxes.clone())).collect();
        let (world, sizes) = ((self.live.tree(), self.live.header()), BTreeMap::new());
        let mut said = Vec::new();
        let given = given_boxes(world, &self.entries, (bodies, &sizes), first, &mut said);
        let ([_, given], left) = given.unwrap();
        (given.into_iter().map(|g| g.0).collect(), left, said)
    }
}

/// A garden with a hedge round it that has its boxes, and one gap of 2 m in that, on level land `up` mm high, with a slope round
/// it that is walked ([`STEP`] a metre).
fn garden(up: i32) -> (W, String, Id) {
    let mut w = W::new();
    w.level([-84, 46, -52, 68], up);
    let clipped = w.define_as(CLIPPED.to_vec());
    let ring = w.edit(vec![w.lay(&w.hedged, &RING)]).unwrap()[&1];
    w.set(ring, F_OPENINGS, line(&[[4_000, 2_000]])).unwrap();
    assert!(w.way([-110_000, 60_000], MIDDLE).is_ok(), "in by the gap");
    (w, clipped, ring)
}

/// A hedge that everybody walked through stands across the only way into a garden, and by a release its kind has a box. A
/// start gives every other one its box, leaves that one as it was, and says which it is. So it stays while the world
/// runs. Once there is another way in, the next start that gives another its first box gives it its own too; one that gives
/// none looks at nothing.
#[test]
fn a_start_gives_no_box_that_shuts_off_ground_and_says_which_it_left() {
    in_a_garden(0);
}

/// The same up on a hill and down in a hollow: the open ground's map lies at 0 there too, and the hedges do not.
#[test]
fn a_start_gives_no_box_that_shuts_off_ground_on_a_hill_or_in_a_hollow() {
    in_a_garden(4_800);
    in_a_garden(-4_800);
}

fn in_a_garden(up: i32) {
    let (mut w, clipped, ring) = garden(up);
    let across = w.old_one(&clipped, GAP);
    let [clear, beside] = [[-80_000, 60_000], [-60_000, 52_000]].map(|at| w.old_one(&clipped, at));
    let (given, left, said) = w.looked(&[across, clear, beside], &[]);
    assert_eq!(given, [clear, beside], "{up} mm up: {said:?}");
    assert_eq!(left, BTreeMap::from([(across, sim::borders::SHUTS)]));
    let [said] = &said[..] else {
        panic!("{said:?}")
    };
    let name = called(w.live.tree(), across);
    let names_it = said.starts_with(&name) && said.contains("would shut off the ground at (-");
    assert!(names_it, "{said}");
    // The same by all that a start does.
    assert_eq!(w.begin(), 3);
    assert_eq!((w.boxes(across), w.mark(across)), (None, Some(int(5))));
    for id in [clear, beside] {
        assert!(w.boxes(id).is_some() && w.mark(id).is_none());
    }
    assert!(w.way(OUTSIDE, MIDDLE).is_ok() && w.way(MIDDLE, OUTSIDE).is_ok());
    assert_eq!(
        (w.begin(), w.looks),
        (0, 0),
        "nothing new, and nothing looked at"
    );
    assert_eq!(w.running(), [], "a take somewhere else");
    // Another gap, on the other side.
    let gaps = line(&[[4_000, 2_000], [20_000, 2_000]]);
    w.set(ring, F_OPENINGS, gaps).unwrap();
    assert_eq!(w.running(), [], "not while the world runs");
    assert_eq!(
        (w.begin(), w.looks),
        (0, 0),
        "nor while nothing else gets a first box"
    );
    let other = w.old_one(&clipped, [-80_000, 56_000]);
    assert_eq!(
        w.begin(),
        3,
        "the other's box, its own, and its mark taken off"
    );
    assert!(w.boxes(other).is_some());
    assert_eq!(w.mark(across), Some(int(0)));
    assert_eq!(w.boxes(across).unwrap().len(), 1);
    assert!(w.way(OUTSIDE, MIDDLE).is_ok(), "round by the other gap");
    assert!(w.way([-60_000, 54_000], GAP).is_err(), "it is in the way");
}

/// Two in a row across the one gap, and one across each of two gaps: whichever get their boxes, the garden is reached.
#[test]
fn a_start_leaves_a_way_through_several() {
    let (mut w, clipped, _) = garden(0);
    let row = [[-60_000, 55_000], GAP].map(|at| w.old_one(&clipped, at));
    let (_, left, said) = w.looked(&row, &[]);
    assert!(!left.is_empty() && said.len() == left.len(), "{said:?}");
    w.begin();
    assert!(w.way(OUTSIDE, MIDDLE).is_ok());

    let (mut w, clipped, ring) = garden(0);
    let gaps = line(&[[4_000, 2_000], [20_000, 2_000]]);
    w.set(ring, F_OPENINGS, gaps).unwrap();
    let two = [GAP, [-60_000, 64_000]].map(|at| w.old_one(&clipped, at));
    w.begin();
    assert!(w.way(OUTSIDE, MIDDLE).is_ok());
    assert!(two.iter().any(|id| w.boxes(*id).is_none()));
}

/// A block at either end of a bridge with two bends that one walks under: the way off the bridge ends at one of them, not
/// at a bend over the ground under it, so one of them stays without its box.
#[test]
fn a_start_leaves_a_way_off_a_bridge() {
    let mut w = W::new();
    let block = br#"{"format":"souls-entry/1","kind":"way:block","owner":"thing","geometry":{"bounds_mm":[2000,2000,5000],"solids_mm":[[0,0,1000,2500,0,0,2000]]}}"#;
    let block = w.define_as(block.to_vec());
    w.level([-73, 47, -57, 73], -2_800);
    let over = [
        [-85_000, 50_000],
        [-71_000, 50_000],
        [-59_000, 70_000],
        [-45_000, 70_000],
    ];
    w.edit(vec![w.lay(&w.humped, &over)]).unwrap();
    let under = w.way([-65_000, 35_000], [-65_000, 85_000]);
    assert_eq!(under, Ok(Vec::new()), "one walks under it");
    let two = [over[0], over[3]].map(|at| w.old_one(&block, at));
    w.begin();
    let without = two.iter().filter(|id| w.boxes(**id).is_none());
    assert_eq!(without.count(), 1);
    assert!(two.iter().any(|id| w.mark(*id) == Some(int(5))));
}

/// Whoever stands where its box would be is in its way as in anything's: it stays open until a start that finds nobody
/// there.
#[test]
fn a_start_puts_no_first_box_into_somebody() {
    let mut w = W::new();
    let clipped = w.define_as(CLIPPED.to_vec());
    let [at, other] = [MIDDLE, [-80_000, 60_000]].map(|at| w.old_one(&clipped, at));
    let (given, left, said) = w.looked(&[at, other], &[stands_at(&w, MIDDLE)]);
    assert_eq!(given, [other]);
    assert_eq!(left, BTreeMap::from([(at, sim::borders::OPEN)]));
    let [said] = &said[..] else {
        panic!("{said:?}")
    };
    assert!(said.contains("somebody is in it"), "{said}");
    assert_eq!(w.looked(&[at, other], &[]).1, BTreeMap::new());
    // Whoever sits in one is no reason to leave that very one without.
    let mut sits = stands_at(&w, OUTSIDE);
    sits.pose.frame = Frame {
        node: at,
        slot: Some(0),
    };
    assert_eq!(w.looked(&[at, other], &[sits]).0, [at, other]);
}

/// A bed close to a wall that has its boxes for the first time gets them: it does not shut in itself.
#[test]
fn a_start_gives_a_bed_its_own_boxes() {
    let mut w = W::new();
    let bed = br#"{"format":"souls-entry/1","kind":"way:bed","owner":"thing","points":{"foot":{"role":"stand","at_mm":[0,0,1350]}},"slots":{"rest":{"admits":"body","posture":"lie","most":1,"at_mm":[0,500,0],"stand":"foot"}},"geometry":{"bounds_mm":[2000,500,900],"solids_mm":[[0,0,1000,450,0,0,500]]}}"#;
    let bed = w.define_as(bed.to_vec());
    // Behind it a corner where one body just stands, before it a hedge as close as that: whoever got up from it once it
    // has its box would do so into the corner.
    let [x, z] = [-90_000, 60_000];
    let at = |p: &[[i64; 2]]| -> Vec<_> { p.iter().map(|[a, b]| [x + a, z + b]).collect() };
    let corner = at(&[[-960, 450], [-960, 1_970], [960, 1_970], [960, 450]]);
    let before = at(&[[-1_000, -950], [1_000, -950]]);
    for hedge in [corner, before] {
        w.edit(vec![w.lay(&w.hedged, &hedge)]).unwrap();
    }
    let id = w.old_one(&bed, [x, z]);
    w.begin();
    assert!(w.boxes(id).is_some() && w.mark(id).is_none());
}

/// Before a house's door, close to its front: the house keeps its way out. One with room before the door gets its box.
#[test]
fn a_start_gives_no_first_box_close_before_a_houses_door() {
    let w = W::new();
    let town = w.town();
    let house = town.buildings.iter().find_map(|b| {
        let out = |l: &&sim::links::Link| {
            l.door.is_some() && l.blocked.is_none() && l.nodes.contains(&w.ground)
        };
        let l = b.links.iter().find(out)?;
        let [p, q] = [0, 1].map(|k| b.place.point(l.line[k]).unwrap());
        Some(match l.ends[1]?.floor == w.ground {
            true => (p, q),
            false => (q, p),
        })
    });
    let (within, before) = house.expect("a house with a door");
    let [dx, dz] = [before.x - within.x, before.z - within.z].map(|v| v / 1000);
    let long = (dx * dx + dz * dz).isqrt();
    let clear = Size::Standard.radius_mm() + sim::ground::MARGIN;
    // A block 3 m by 3 m, its middle `out` before the house's front.
    let block = br#"{"format":"souls-entry/1","kind":"way:block","owner":"thing","geometry":{"bounds_mm":[3000,2000,3000],"solids_mm":[[0,0,1500,1500,0,0,2000]]}}"#;
    for (out, stays) in [(1_700, true), (4_500, false)] {
        let mut w = W::new();
        let kind = w.define_as(block.to_vec());
        let along = |(p, d): (i64, i64)| p / 1000 + (out - clear) * d / long;
        let id = w.old_one(&kind, [(before.x, dx), (before.z, dz)].map(along));
        assert_eq!(w.begin(), 1);
        assert_eq!(w.boxes(id).is_none(), stays, "{out} mm before the front");
        assert_eq!(w.mark(id), stays.then(|| int(5)));
    }
}

/// One that was left without its box is taken up: in the hands it gets it and is marked no more, so it stands in the way
/// where it is set down. On the ground it is passed over.
#[test]
fn one_that_was_left_without_gets_its_box_once_it_is_taken() {
    let mut w = W::new();
    let clipped = w.define_as(CLIPPED.to_vec());
    let text = br#"{"format":"souls-entry/1","kind":"way:walker","owner":"family"}"#;
    let family = defined::read(text, &|_| false).unwrap();
    w.rules.kinds.insert(family.full.clone(), family.kind);
    let says = BTreeMap::from([
        (defined::NAME, Value::Text(Name::new(&family.full).unwrap())),
        (defined::ENTRY, Value::Bytes(family.bytes)),
    ]);
    let definition = w.ids.mint().unwrap();
    w.create(definition, &defined::kind().0, on(w.root, [0, 0]), says);
    w.create(soul(), &family.full, on(w.ground, OUTSIDE), BTreeMap::new());
    let marked = BTreeMap::from([(F_LAID, int(5))]);
    let [lies, held] = [on(w.ground, GAP), on(soul(), [0, 0])].map(|pose| {
        let node = w.ids.mint().unwrap();
        w.create(node, &clipped, pose, marked.clone());
        node
    });
    let gives = w.running();
    assert_eq!(w.write(gives), 1);
    assert_eq!((w.boxes(lies), w.mark(lies)), (None, Some(int(5))));
    assert_eq!(w.boxes(held).unwrap().len(), 1);
    assert_eq!(w.mark(held), Some(int(0)));
}

/// On `node`, at `at`, mm.
fn on(node: Id, at: [i64; 2]) -> Pose {
    Pose {
        frame: Frame { node, slot: None },
        position: Vec3::new(at[0] * 1000, 0, at[1] * 1000),
        orientation: Quat::IDENTITY,
        support: Support::Surface {
            surface: node,
            height: 0,
        },
    }
}
