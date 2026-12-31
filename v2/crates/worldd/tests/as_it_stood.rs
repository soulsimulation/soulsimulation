//! A village of another world comes in as it stood (#11065): things of one file may stand through each other and a hill
//! may run over the land's edge, for the world's own creator only; everything else an edit is held to stays, and a thing
//! that is not of the file is in the way as before.

use std::collections::BTreeMap;

use replica::apply::Replica;
use replica::edit::{Checked, Edit, Op, Ref, Refused, Spot, Stood, Through, World, check};
use replica::effects::Actor;
use replica::encode::{Name, Value};
use replica::ids::{Id, Minter, Scope};
use replica::intents::NextStep;
use replica::pose::{Frame, Pose, Quat, Support, Vec3};
use replica::rules::json;
use replica::world_model::{Audience, plain};
use sim::edit::safety::{OVERLAPS, Who};

const M: i64 = 1_000_000;

fn id(scope: u8, n: u64) -> Id {
    Id::new(Scope([scope; 16]), n).expect("an id")
}

/// The template with nothing in it, 256 m of level land about its middle.
struct Village {
    live: Replica,
    world: World,
    ground: Id,
    minter: Minter,
}

impl Village {
    fn new() -> Village {
        let root = format!("{}/../../..", env!("CARGO_MANIFEST_DIR"));
        let read = |f: &str| std::fs::read_to_string(format!("{root}/{f}")).expect(f);
        let entries = [
            ("eden:beach_sign", "scenery/beach_sign"),
            ("eden:mountain", "places/mountain"),
            ("eden:footpath", "places/footpath"),
            ("eden:ground_paint", "land/ground_paint"),
        ]
        .map(|(kind, file)| {
            let entry = json::parse(&read(&format!("content/kinds/{file}.json")));
            (kind.to_owned(), entry.expect("its entry"))
        });
        let texts = entries.clone().map(|(kind, e)| (kind, e.to_json()));
        let facts = read("worlds/templates/empty/facts.json");
        let facts = worldd::courses::facts(&facts, &entries, |_| {}).expect("its facts");
        let im = import_eden::load_with(&facts, &texts).expect("it loads");
        let header = import_eden::header(im.nodes["world"], &im.rules).expect("a header");
        let next = im.tree.to_state().next;
        Village {
            ground: im.nodes["ground"],
            live: Replica::restored(header, im.tree, next),
            world: World {
                creator: id(0xc0, 1),
                kinds: im.rules.kinds,
            },
            minter: Minter::new(Scope([0x5a; 16])),
        }
    }

    /// A box `half` mm to each side of its middle and 2 m high, at `at` m.
    fn block(&self, name: u64, at: [i64; 2], half: i64) -> Op {
        let kind = (self.world.kinds.keys())
            .find(|k| plain(k) == "eden:beach_sign")
            .expect("its kind");
        let int = |n: i64| Value::Uint(n.unsigned_abs());
        let solid = [0, 0, half, half, 0, 0, 2_000].map(int).to_vec();
        Op::Place {
            name,
            kind: Name::new(kind).expect("a name"),
            parent: Ref::Node(self.ground),
            at: Spot {
                slot: None,
                position: Vec3::new(at[0] * M, 0, at[1] * M),
                orientation: Quat::IDENTITY,
                support: Support::Surface {
                    surface: self.ground,
                    height: 0,
                },
            },
            audience: Audience::Everyone,
            fields: BTreeMap::from([(12, Value::Array(vec![Value::Array(solid)]))]),
        }
    }

    fn checked(&self, ops: Vec<Op>) -> Checked {
        let edit = Edit {
            claim: None,
            intent: id(0xde, 1),
            actor: Actor::Creator(self.world.creator),
            planned: self.live.version(),
            ops,
        };
        check(edit, &self.live, &self.world).unwrap_or_else(|r| panic!("{}: {}", r.name, r.detail))
    }

    /// The edit of `ops` as the world's checker and its clock take it, `stood` here already of the same file (none: an
    /// edit without the mark), with `bodies` in the world.
    fn edit(
        &mut self,
        ops: Vec<Op>,
        stood: Option<&[Id]>,
        bodies: &[Who],
    ) -> Result<BTreeMap<u64, Id>, Refused> {
        let stood = stood.map(|s| Stood(s.iter().map(|id| (*id, 1)).collect()));
        let checked = self.checked(ops).with_stood(stood, self.world.creator)?;
        let plan = sim::edit::plan(checked, &self.live, Some(self.ground))?;
        sim::edit::commit(&mut self.live, &mut self.minter, &plan, bodies, 0).map(|c| c.names)
    }

    fn standing(&self, at: [i64; 2]) -> Who {
        Who {
            soul: id(0xb0, 1),
            body: id(0xb0, 2),
            pose: Pose {
                frame: Frame {
                    node: self.ground,
                    slot: None,
                },
                position: Vec3::new(at[0] * M, 0, at[1] * M),
                orientation: Quat::IDENTITY,
                support: Support::Surface {
                    surface: self.ground,
                    height: 0,
                },
            },
            has: sim::routes::ALL,
            crossing: None,
            rise: None,
            held_at: None,
        }
    }
}

fn name_of<T>(r: Result<T, Refused>) -> &'static str {
    r.map_or_else(|r| r.name, |_| "taken")
}

#[test]
fn things_of_one_file_stand_through_each_other_and_through_nothing_else() {
    let mut v = Village::new();
    let two = |v: &Village| vec![v.block(1, [0, 0], 500), v.block(2, [0, 0], 700)];
    let ops = two(&v);
    assert_eq!(name_of(v.edit(ops.clone(), None, &[])), OVERLAPS, "by hand");
    let first = v.edit(ops, Some(&[]), &[]).expect("both in one edit");
    let here: Vec<Id> = first.values().copied().collect();
    // The next edit of the same file, through what the first brought.
    let next = vec![v.block(1, [0, 0], 600)];
    assert_eq!(name_of(v.edit(next.clone(), None, &[])), OVERLAPS);
    assert_eq!(
        name_of(v.edit(next.clone(), Some(&here[..1]), &[])),
        OVERLAPS,
        "one is not named"
    );
    let third = v.edit(next, Some(&here), &[]).expect("both are named");
    // The creator's own house: whatever else the edit says, that is in the way, and nothing of the edit is placed.
    let own = v
        .edit(vec![v.block(1, [20, 0], 500)], None, &[])
        .expect("clear")[&1];
    let version = v.live.version();
    let onto = vec![v.block(1, [40, 0], 500), v.block(2, [20, 0], 500)];
    let here: Vec<Id> = here.into_iter().chain([third[&1]]).collect();
    let r = v.edit(onto, Some(&here), &[]).expect_err("onto the house");
    assert_eq!((r.name, r.op), (OVERLAPS, Some(1)));
    assert!(
        r.detail.contains(&replica::world_model::show(own)),
        "{}",
        r.detail
    );
    assert_eq!(v.live.version(), version, "nothing of it is placed");
    // A thing of the file that is moved later is moved as any other.
    let to = vec![Op::Move {
        node: Ref::Node(third[&1]),
        at: match v.block(1, [20, 0], 500) {
            Op::Place { at, .. } => at,
            _ => unreachable!("a place"),
        },
    }];
    assert_eq!(name_of(v.edit(to, Some(&here), &[])), OVERLAPS);
}

#[test]
fn a_hill_may_run_over_the_lands_edge_and_no_farther_than_a_little() {
    let mut v = Village::new();
    let at = |v: &Village, x, half| vec![v.block(1, [x, 0], half)];
    let ops = at(&v, 120, 45_000);
    assert_eq!(
        name_of(v.edit(ops.clone(), None, &[])),
        "edit.off-ground",
        "by hand"
    );
    v.edit(ops, Some(&[]), &[])
        .expect("its own point is on the land");
    for (x, half, what) in [
        (140, 500, "its own point is past the edge"),
        (100_000, 500, "far out"),
        (-100, 200_000, "100 m past the edge and more"),
    ] {
        let ops = at(&v, x, half);
        assert_eq!(
            name_of(v.edit(ops, Some(&[]), &[])),
            "edit.off-ground",
            "{what}"
        );
    }
}

#[test]
fn nobody_is_buried_as_it_stood() {
    let mut v = Village::new();
    let who = v.standing([0, 0]);
    let wall = vec![v.block(1, [0, 0], 500)];
    let by_hand = name_of(v.edit(wall.clone(), None, std::slice::from_ref(&who)));
    assert_ne!(by_hand, "taken");
    let marked = name_of(v.edit(wall.clone(), Some(&[]), std::slice::from_ref(&who)));
    assert_eq!(marked, by_hand);
    v.edit(wall, Some(&[]), &[v.standing([10, 0])])
        .expect("beside it");
}

#[test]
fn only_the_worlds_own_creator_says_as_it_stood() {
    let v = Village::new();
    let by = |change: &dyn Fn(&mut Edit)| {
        let mut c = v.checked(vec![v.block(1, [0, 0], 500)]);
        change(&mut c.edit);
        name_of(c.with_stood(Some(Stood::default()), v.world.creator))
    };
    assert_eq!(by(&|_| ()), "taken");
    let no = "edit.not-as-it-stood";
    let operator = replica::operator::of_principal(id(0xaa, 7)).expect("an operator");
    assert_eq!(by(&|e| e.claim = Name::new("c:house")), no, "under a claim");
    assert_eq!(
        by(&|e| e.actor = Actor::Creator(id(0xc1, 3))),
        no,
        "a helper"
    );
    assert_eq!(
        by(&|e| e.actor = Actor::Creator(operator)),
        no,
        "an operator"
    );
    assert_eq!(
        by(&|e| e.actor = Actor::Soul(v.world.creator)),
        no,
        "a Soul"
    );
    // An operator's edit is judged with the operator as the one who may edit: still not as it stood.
    let mut c = v.checked(vec![v.block(1, [0, 0], 500)]);
    c.edit.actor = Actor::Creator(operator);
    assert_eq!(
        name_of(c.clone().with_stood(Some(Stood::default()), operator)),
        no
    );
    assert_eq!(
        name_of(c.with_stood(None, operator)),
        "taken",
        "an edit without it is as before"
    );
}

/// #11654: only the world's own creator puts a thing through others on purpose, too; and it lets that thing stand through
/// what is there, of all that an edit is judged for.
#[test]
fn only_the_worlds_own_creator_puts_a_thing_through_others() {
    let mut v = Village::new();
    v.edit(vec![v.block(1, [0, 0], 500)], None, &[])
        .expect("the first");
    let through = |ops: &[u64]| Through {
        ops: ops.iter().copied().collect(),
        sent: 1,
    };
    let by = |v: &Village, change: &dyn Fn(&mut Edit), ops: &[u64]| {
        let mut c = v.checked(vec![v.block(1, [0, 0], 500)]);
        change(&mut c.edit);
        c.with_through(through(ops), v.world.creator)
    };
    assert!(by(&v, &|_| (), &[0]).is_ok());
    let claimed = |e: &mut Edit| e.claim = Name::new("c:house");
    let helper = |e: &mut Edit| e.actor = Actor::Creator(id(0xc1, 3));
    let soul = |e: &mut Edit| e.actor = Actor::Soul(v.world.creator);
    let others: [&dyn Fn(&mut Edit); 3] = [&claimed, &helper, &soul];
    for change in others {
        assert_eq!(name_of(by(&v, change, &[0])), "edit.not-through");
        // An edit without it is as before, and is not told that he may mean it.
        let c = by(&v, change, &[]).expect("without it");
        let plan = sim::edit::plan(c, &v.live, Some(v.ground)).expect("a plan");
        let next = plan.instead(&sim::structure::Structure::default());
        assert!(
            matches!(next, Some(NextStep::Put { meant: None, .. })),
            "{next:?}"
        );
    }
}

/// A mountain at the land's middle as a file has it: its walk boxes (field 12), if it says any, and its parameters
/// (field 19).
fn mountain(v: &Village, boxes: Option<Vec<Value>>, params: Option<&str>) -> Op {
    let mut op = v.block(1, [0, 0], 500);
    let Op::Place { kind, fields, .. } = &mut op else {
        unreachable!("a place")
    };
    let its = (v.world.kinds.keys()).find(|k| plain(k) == "eden:mountain");
    *kind = Name::new(its.expect("its kind")).expect("a name");
    fields.clear();
    fields.extend(boxes.map(|b| (12, Value::Array(b))));
    fields.extend(params.map(|p| (19, Value::Bytes(p.as_bytes().to_vec()))));
    op
}

/// What the world answers `ops` with `who` in it, as the kinds' own bounds judge it: `owner` is what the mountain's
/// entry says it is.
fn bounds(v: &Village, ops: Vec<Op>, owner: &str, who: &Who) -> &'static str {
    let root = format!("{}/../../..", env!("CARGO_MANIFEST_DIR"));
    let entry = std::fs::read_to_string(format!("{root}/content/kinds/places/mountain.json"));
    let entry = entry.expect("its entry");
    let said = entry.replacen("\"place\"", &format!("\"{owner}\""), 1);
    assert!(owner == "place" || said != entry, "its owner is read");
    let entries = json::parse(&format!("{{\"eden:mountain\": {said}}}")).expect("the entries");
    let plan = sim::edit::plan(v.checked(ops), &v.live, Some(v.ground)).expect("planned");
    let who = std::slice::from_ref(who);
    let names = Minter::at(Scope([0x5b; 16]), 1);
    name_of(worldd::buildsafe::bounds_clear(
        &v.live,
        &plan,
        &entries,
        who,
        &|_| true,
        names,
    ))
}

const BURIES: &str = "edit.would-bury";
const ALPINE: &str = r#"{"height":42,"radius":60,"peak":1.4,"edge":8}"#;

/// #11240: a mountain that comes without boxes is the land's shape: it is judged by the radius it states, not by its
/// kind's 400 m box, so it comes into a world where somebody stands well beside it. Who stands within it is refused.
#[test]
fn a_mountain_without_boxes_is_judged_by_the_radius_it_states() {
    let v = Village::new();
    let at = |x, z| {
        let ops = vec![mountain(&v, Some(vec![]), Some(ALPINE))];
        bounds(&v, ops, "place", &v.standing([x, z]))
    };
    for beside in [[61, 0], [100, 0], [0, -61], [-100, 100]] {
        assert_eq!(at(beside[0], beside[1]), "taken", "at {beside:?}");
    }
    for within in [[0, 0], [59, 0], [0, -59], [-40, 40]] {
        assert_eq!(at(within[0], within[1]), BURIES, "at {within:?}");
    }
}

/// #11240: whatever does not say both, that it has no boxes and a whole radius, is judged by its kind's bounds as
/// before; so is a thing that is no place, one drawn at another size, and one that gets boxes in the same edit.
#[test]
fn a_mountain_that_does_not_state_its_radius_is_judged_by_its_kind() {
    let v = Village::new();
    let far = v.standing([100, 0]);
    let block = || match v.block(1, [0, 0], 500) {
        Op::Place { mut fields, .. } => match fields.remove(&12) {
            Some(Value::Array(rows)) => rows,
            _ => unreachable!("its boxes"),
        },
        _ => unreachable!("a place"),
    };
    let judged = |op: Op| bounds(&v, vec![op], "place", &far);
    assert_eq!(judged(mountain(&v, None, Some(ALPINE))), BURIES, "no list");
    let boxed = mountain(&v, Some(block()), Some(ALPINE));
    assert_eq!(judged(boxed), BURIES, "a box of its own");
    for params in [
        None,
        Some(""),
        Some("[]"),
        Some("{}"),
        Some(r#"{"radius":0}"#),
        Some(r#"{"radius":-60}"#),
        Some(r#"{"radius":60.5}"#),
        Some(r#"{"radius":"60"}"#),
        Some(r#"{"radius":300}"#),
        Some(r#"{"radius":9223372036854775807}"#),
        Some(r#"{"radius":60"#),
    ] {
        let op = mountain(&v, Some(vec![]), params);
        assert_eq!(judged(op), BURIES, "{params:?}");
    }
    let bare = || mountain(&v, Some(vec![]), Some(ALPINE));
    assert_eq!(bounds(&v, vec![bare()], "thing", &far), BURIES, "a thing");
    let mut larger = bare();
    if let Op::Place { fields, .. } = &mut larger {
        fields.insert(import_eden::F_SCALE, Value::Uint(3_000_000));
    }
    assert_eq!(judged(larger), BURIES, "drawn three times as large");
    let later = Op::Set {
        node: Ref::New(1),
        field: 12,
        to: Value::Array(block()),
    };
    let ops = vec![bare(), later];
    assert_eq!(bounds(&v, ops, "place", &far), BURIES, "boxes in the edit");
}

/// #11240: a radius that is not true buries nobody. Without boxes nothing of the mountain is solid, so a Soul within its
/// real size stands as free as before; and a box it has anywhere is judged where it stands, whatever radius it states.
#[test]
fn a_radius_that_is_not_true_buries_nobody() {
    let mut v = Village::new();
    let who = v.standing([50, 0]);
    let tiny = r#"{"height":42,"radius":1,"peak":1.4,"edge":8}"#;
    let ops = vec![mountain(&v, Some(vec![]), Some(tiny))];
    assert_eq!(bounds(&v, ops.clone(), "place", &who), "taken");
    let placed = v.edit(ops, None, std::slice::from_ref(&who));
    let placed = placed.expect("nothing solid stands on anybody")[&1];
    let tree = v.live.tree();
    let node = tree.node(tree.handle(placed).expect("it stands")).unwrap();
    assert_eq!(node.fields().get(&12), Some(&Value::Array(vec![])));
    // The same with one box, 1 m wide, where the Soul stands.
    let on_them = [50_000, 0, 500, 500, 0, 0, 2_000].map(Value::Uint);
    let boxes = vec![Value::Array(on_them.to_vec())];
    let mut v = Village::new();
    let ops = vec![mountain(&v, Some(boxes), Some(tiny))];
    assert_eq!(bounds(&v, ops.clone(), "place", &who), BURIES);
    let r = v.edit(ops, None, std::slice::from_ref(&who));
    assert_ne!(name_of(r), "taken", "the ground itself refuses it");
}

/// #11240: a painted patch, a path or a lawn is walked on, so one laid where a Soul stands buries nobody: a garden comes in
/// where its creator's Soul waits on its paved middle. What is higher than a step still does, laid the same way.
#[test]
fn ground_cover_laid_where_a_soul_stands_buries_nobody() {
    let v = Village::new();
    let who = v.standing([10, 0]);
    let points = |ps: &[[u64; 2]]| {
        let one = |p: &[u64; 2]| Value::Array(p.map(Value::Uint).to_vec());
        Value::Array(ps.iter().map(one).collect())
    };
    let laid = |kind: &str, fields: Vec<(u64, Value)>| {
        let mut op = v.block(1, [0, 0], 500);
        let Op::Place {
            kind: k, fields: f, ..
        } = &mut op
        else {
            unreachable!("a place")
        };
        let its = (v.world.kinds.keys()).find(|k| plain(k) == kind);
        *k = Name::new(its.expect("its kind")).expect("a name");
        *f = fields.into_iter().collect();
        op
    };
    let area = points(&[[8_000, 0], [12_000, 0], [12_000, 3_000], [8_000, 3_000]]);
    let line = points(&[[0, 0], [20_000, 0]]);
    let path = || {
        let fields = vec![(16, line.clone()), (17, Value::Uint(2_000))];
        laid("eden:footpath", fields)
    };
    let patch = || laid("eden:ground_paint", vec![(11, area.clone())]);
    // What the kinds' own bounds say when they are `high` mm.
    let judged = |op: Op, high: i64| {
        let one = format!(r#"{{"owner":"place","geometry":{{"bounds_mm":[4000,{high},4000]}}}}"#);
        let entries = format!(r#"{{"eden:footpath":{one},"eden:ground_paint":{one}}}"#);
        let entries = json::parse(&entries).expect("the entries");
        let plan = sim::edit::plan(v.checked(vec![op]), &v.live, Some(v.ground)).expect("planned");
        let names = Minter::at(Scope([0x5b; 16]), 1);
        let who = std::slice::from_ref(&who);
        name_of(worldd::buildsafe::bounds_clear(
            &v.live,
            &plan,
            &entries,
            who,
            &|_| true,
            names,
        ))
    };
    for (what, high, said) in [
        ("as both kinds are", 100, "taken"),
        ("a step", sim::ground::STEP, "taken"),
        ("more than a step", sim::ground::STEP + 1, BURIES),
        ("a hedge", 1_200, BURIES),
    ] {
        assert_eq!(judged(path(), high), said, "a path, {what}");
        assert_eq!(judged(patch(), high), said, "a patch, {what}");
    }
    // The world itself takes them too, with the Soul standing there.
    let ops = vec![path(), {
        let mut second = patch();
        if let Op::Place { name, .. } = &mut second {
            *name = 2;
        }
        second
    }];
    let mut v = Village::new();
    let r = v.edit(ops, None, std::slice::from_ref(&who));
    assert_eq!(name_of(r), "taken");
}

/// #11410: a low thing set down at the feet of one who stands (a mat) buries nobody: the ground raises them onto it. One
/// who sits or lies there, and anything higher than a step, is refused as before.
#[test]
fn a_low_thing_set_where_a_soul_stands_buries_who_is_not_free_on_their_feet() {
    let v = Village::new();
    let who = v.standing([10, 0]);
    let step = sim::ground::STEP;
    for (high, free, said) in [
        (150, true, "taken"),
        (step, true, "taken"),
        (step + 1, true, BURIES),
        (150, false, BURIES),
    ] {
        let entries =
            format!(r#"{{"eden:beach_sign":{{"geometry":{{"bounds_mm":[820,{high},2000]}}}}}}"#);
        let entries = json::parse(&entries).expect("the entries");
        let ops = vec![v.block(1, [10, 0], 400)];
        let plan = sim::edit::plan(v.checked(ops), &v.live, Some(v.ground)).expect("planned");
        let r = worldd::buildsafe::bounds_clear(
            &v.live,
            &plan,
            &entries,
            std::slice::from_ref(&who),
            &|body| free && body == who.body,
            Minter::at(Scope([0x5b; 16]), 1),
        );
        assert_eq!(name_of(r), said, "{high} mm, free on their feet: {free}");
    }
}
