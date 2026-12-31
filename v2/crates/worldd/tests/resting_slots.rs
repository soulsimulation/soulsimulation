//! #7496: a thing seeded with no slot points whose entry holds things in slots at a point is given its entry's points at
//! start-up, with its resting geometry, so what it holds stands where the world holds it: a washing line's linen hangs
//! on the line, 1.5 m up, not at the line's feet. It gets every slot's row, as a creator's place gives them; a thing with
//! points keeps its own, and an entry of seats alone gets none.
use std::collections::BTreeMap;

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
use sim::ground::scene::{F_SLOTS, xform_to};
use worldd::engine::{Engine, thing_slot_rows};

/// A line between two posts: a slot for things 1.5 m up, and a seat (a body slot) at its foot.
fn line() -> Json {
    json::parse(r#"{"format":"souls-entry/1","kind":"test:line","owner":"thing","geometry":{"bounds_mm":[3600,1900,50]},"slots":{"bench":{"admits":"body","at_mm":[0,450,0]},"line":{"admits":"thing","kinds":["test:cloth"],"most":3,"at_mm":[0,1500,0]}},"motion":{"how":"fixed"}}"#).unwrap()
}

/// A shelf on a wall: two places for things, 1.2 m and 1.6 m up (not a line: the rule is any raised slot's).
fn shelf() -> Json {
    json::parse(r#"{"format":"souls-entry/1","kind":"test:shelf","owner":"thing","geometry":{"bounds_mm":[900,1800,300]},"slots":{"lower":{"admits":"thing","at_mm":[0,1200,0]},"upper":{"admits":"thing","at_mm":[0,1600,0],"yaw_mdeg":90000,"most":2}},"motion":{"how":"fixed"}}"#).unwrap()
}

fn cloth() -> Json {
    json::parse(r#"{"format":"souls-entry/1","kind":"test:cloth","owner":"thing","geometry":{"bounds_mm":[400,60,300]},"motion":{"how":"fixed"}}"#).unwrap()
}

fn apply(tree: &mut Tree, header: &Header, mut effects: Vec<Effect>) {
    for (i, e) in effects.iter_mut().enumerate() {
        e.envelope.sequence = tree.next() + i as u64;
    }
    tree.apply(
        header,
        &Part::of_effects(header.hash().to_bytes(), effects).unwrap(),
    )
    .unwrap();
}

fn changes(tree: &mut Tree, header: &Header, cs: Vec<Change>) {
    let effects = cs
        .into_iter()
        .map(|change| {
            let node = match &change {
                Change::Create { pose, .. } => pose.frame.node,
                Change::Set { node, .. } => *node,
                _ => panic!("fixture change"),
            };
            Effect {
                envelope: Envelope {
                    sequence: 0,
                    at: 0,
                    cause: Cause::World,
                    actor: Actor::World,
                    audience: Audience::Everyone,
                    node,
                },
                body: Body::Changes(vec![ChangeRec {
                    change,
                    rest: Rest::new(),
                }]),
                events: None,
                rest: Rest::new(),
            }
        })
        .collect();
    apply(tree, header, effects);
}

/// A world with `holder` (an entry of the catalogue, no slot points, or `points` when given) on the ground and a cloth
/// in its first thing slot `slot`, at the slot's own origin as a creator's place puts it.
fn world(holder: Json, slot: u64, points: Option<Value>) -> (Tree, Header, Engine, Id, Id) {
    world_with(holder, slot, points, &[])
}

/// [`world`], with more kinds defined in it (`more`, entries), as a creator's are.
fn world_with(
    holder: Json,
    slot: u64,
    points: Option<Value>,
    more: &[Json],
) -> (Tree, Header, Engine, Id, Id) {
    let mut im = import_eden::load(&testworld::generate(1, 0).unwrap().text).unwrap();
    let header = Header::read(&im.log.0).unwrap();
    let ground = im.nodes["ground"];
    let plain = holder.get("kind").and_then(Json::str).unwrap().to_owned();
    let root = im.nodes["world"];
    let read =
        [&holder, &cloth()].map(|e| defined::read(e.to_json().as_bytes(), &|_| false).unwrap());
    // Each kind stored as a definition in the world's history, as a creator's kind is: that admits it.
    let extra: Vec<_> = more
        .iter()
        .map(|e| defined::read(e.to_json().as_bytes(), &|_| false).unwrap())
        .collect();
    for (k, d) in read.iter().chain(&extra).enumerate() {
        im.rules.kinds.insert(d.full.clone(), d.kind.clone());
        changes(
            &mut im.tree,
            &header,
            vec![Change::Create {
                node: Id::new(Scope([96; 16]), k as u64 + 1).unwrap(),
                kind: Name::new(&defined::kind().0).unwrap(),
                pose: Pose {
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
                },
                audience: Audience::Everyone,
                fields: BTreeMap::from([
                    (defined::NAME, Value::Text(Name::new(&d.full).unwrap())),
                    (defined::ENTRY, Value::Bytes(d.bytes.clone())),
                ]),
            }],
        );
    }
    let [kind, cloth_kind] = read.map(|d| d.full);
    im.rules
        .kinds
        .get_mut(kind.as_str())
        .unwrap()
        .children
        .insert("test:cloth".into());
    let (thing, held) = (
        Id::new(Scope([97; 16]), 1).unwrap(),
        Id::new(Scope([97; 16]), 2).unwrap(),
    );
    let pose = |node, slot, height| Pose {
        frame: Frame { node, slot },
        position: Vec3::new(-36_000_000, 0, 30_000_000),
        orientation: Quat::IDENTITY,
        support: Support::Surface {
            surface: node,
            height,
        },
    };
    let at_origin = |node, slot| Pose {
        position: Vec3::ZERO,
        ..pose(node, slot, 0)
    };
    changes(
        &mut im.tree,
        &header,
        vec![Change::Create {
            node: thing,
            kind: Name::new(&kind).unwrap(),
            pose: pose(ground, None, 0),
            audience: Audience::Everyone,
            fields: points
                .map(|v| BTreeMap::from([(F_SLOTS, v)]))
                .unwrap_or_default(),
        }],
    );
    changes(
        &mut im.tree,
        &header,
        vec![Change::Create {
            node: held,
            kind: Name::new(&cloth_kind).unwrap(),
            pose: Pose {
                support: Support::Slot,
                ..at_origin(thing, Some(slot))
            },
            audience: Audience::Everyone,
            fields: BTreeMap::new(),
        }],
    );
    let entries = std::sync::Arc::new(Json::Obj(vec![
        (plain, holder),
        ("test:cloth".into(), cloth()),
    ]));
    let engine =
        Engine::new(header.clone(), im.rules.clone(), vec![], Scope([98; 16])).with_loads(&entries);
    (im.tree, header, engine, thing, held)
}

/// Where `held` stands in `thing`'s frame, µm.
fn standing(tree: &Tree, held: Id, thing: Id) -> Result<Vec3, String> {
    let x = xform_to(
        tree,
        tree.handle(held).unwrap(),
        tree.handle(thing).unwrap(),
    )?;
    Ok(x.pos)
}

#[test]
fn a_line_seeded_without_points_holds_its_linen_on_the_line_after_the_start() {
    let (tree, header, engine, line_id, linen) = world(line(), 2, None);
    assert!(
        standing(&tree, linen, line_id).is_err(),
        "before: the world has no point for the line's slot"
    );
    let effects = engine.resting_geometry(&tree, 0).unwrap();
    let set: Vec<_> = effects
        .iter()
        .flat_map(|e| match &e.body {
            Body::Changes(cs) => cs
                .iter()
                .filter_map(|c| match &c.change {
                    Change::Set {
                        node,
                        field: F_SLOTS,
                        to,
                        ..
                    } => Some((*node, to.clone())),
                    _ => None,
                })
                .collect::<Vec<_>>(),
            _ => Vec::new(),
        })
        .collect();
    // Every slot's row, as a creator's place writes them: the bench (a body slot, numbered 1) and the line (2).
    let row = |v: [u64; 6]| Value::Array(v.map(Value::Uint).to_vec());
    assert_eq!(
        set,
        vec![(
            line_id,
            Value::Array(vec![row([1, 0, 450, 0, 0, 1]), row([2, 0, 1500, 0, 0, 3])])
        )]
    );
    let mut after = tree.frozen();
    apply(&mut after, &header, effects);
    assert_eq!(
        standing(&after, linen, line_id).unwrap(),
        Vec3::new(0, 1_500_000, 0),
        "the linen hangs 1.5 m up"
    );
    // Recorded once: the next start finds the points and gives none.
    assert!(
        engine
            .resting_geometry(&after, 0)
            .unwrap()
            .iter()
            .all(|e| e.envelope.node != line_id)
    );
}

#[test]
fn a_shelf_gives_each_raised_place_its_point_and_turn() {
    assert_eq!(
        thing_slot_rows(&shelf()),
        Some(Value::Array(vec![
            Value::Array([1, 0, 1200, 0, 0, 1].map(Value::Uint).to_vec()),
            Value::Array([2, 0, 1600, 0, 90_000, 2].map(Value::Uint).to_vec()),
        ]))
    );
    let (tree, header, engine, shelf_id, book) = world(shelf(), 2, None);
    let mut after = tree.frozen();
    apply(
        &mut after,
        &header,
        engine.resting_geometry(&tree, 0).unwrap(),
    );
    assert_eq!(
        standing(&after, book, shelf_id).unwrap(),
        Vec3::new(0, 1_600_000, 0)
    );
}

#[test]
fn a_thing_with_points_of_its_own_keeps_them_and_a_seat_only_thing_gets_none() {
    let own = Value::Array(vec![Value::Array(
        [2, 0, 900, 0, 0, 1].map(Value::Uint).to_vec(),
    )]);
    let (tree, _, engine, line_id, _) = world(line(), 2, Some(own));
    assert!(
        engine
            .resting_geometry(&tree, 0)
            .unwrap()
            .iter()
            .all(|e| e.envelope.node != line_id)
    );
    let bench = json::parse(r#"{"format":"souls-entry/1","kind":"test:bench","owner":"thing","slots":{"seat":{"admits":"body","at_mm":[0,450,0]}}}"#).unwrap();
    assert_eq!(thing_slot_rows(&bench), None);
}

/// #7748: two cloths seeded at a line's one point, on a line whose slot names a place for each and hangs what it holds,
/// stand at its first two places at the start, apart and hung (the world's one choice, as a creator's place and a
/// Soul's put take it); once there, the next start moves nothing.
#[test]
fn seeded_things_at_one_point_stand_apart_at_the_slots_places() {
    let hung = json::parse(r#"{"format":"souls-entry/1","kind":"test:line","owner":"thing","geometry":{"bounds_mm":[3600,1900,50]},"slots":{"line":{"admits":"thing","kinds":["test:cloth"],"most":2,"at_mm":[0,1500,0],"hang":true,"places_mm":[[-600,1794,0],[600,1794,0]],"fits_mm":[400,400,300]}},"motion":{"how":"fixed"}}"#).unwrap();
    let (mut tree, header, engine, line_id, first) = world(hung, 1, None);
    let second = Id::new(Scope([97; 16]), 3).unwrap();
    let cloth_kind = tree
        .node(tree.handle(first).unwrap())
        .unwrap()
        .kind()
        .clone();
    changes(
        &mut tree,
        &header,
        vec![Change::Create {
            node: second,
            kind: cloth_kind,
            pose: Pose {
                frame: Frame {
                    node: line_id,
                    slot: Some(1),
                },
                position: Vec3::ZERO,
                orientation: Quat::IDENTITY,
                support: Support::Slot,
            },
            audience: Audience::Everyone,
            fields: BTreeMap::new(),
        }],
    );
    let mut after = tree.frozen();
    apply(
        &mut after,
        &header,
        engine.starting_geometry(&tree, 0).unwrap(),
    );
    let mut at = [first, second].map(|c| standing(&after, c, line_id).unwrap());
    at.sort_by_key(|p| p.x);
    assert_eq!(
        at,
        [
            Vec3::new(-600_000, 1_594_000, 0),
            Vec3::new(600_000, 1_594_000, 0)
        ],
        "apart, each hung by its long side, 200 mm below its place"
    );
    let turned = after
        .node(after.handle(first).unwrap())
        .unwrap()
        .place()
        .unwrap()
        .orientation;
    assert_ne!(turned, Quat::IDENTITY, "hung, turned about its width");
    assert!(
        engine
            .starting_geometry(&after, 0)
            .unwrap()
            .iter()
            .all(|e| e.envelope.node != first && e.envelope.node != second),
        "once apart, nothing moves"
    );
    // While the world runs (a take, a seating, a lift), the geometry alone: nothing is stood apart then.
    assert!(
        engine
            .resting_geometry(&tree, 0)
            .unwrap()
            .iter()
            .all(|e| e.envelope.node != first && e.envelope.node != second),
        "only at start"
    );
}

/// A slots field of `rows`, each `[n, x, y, z, yaw, most, ...]`, mm.
fn listed(rows: &[&[i64]]) -> Value {
    let n = |v: &i64| match u64::try_from(*v) {
        Ok(u) => Value::Uint(u),
        Err(_) => Value::Nint(v.unsigned_abs() - 1),
    };
    let row = |r: &&[i64]| Value::Array(r.iter().map(n).collect());
    Value::Array(rows.iter().map(row).collect())
}

/// The slots field of `node`.
fn slots_field(tree: &Tree, node: Id) -> Option<Value> {
    let n = tree.node(tree.handle(node)?)?;
    n.fields().get(&F_SLOTS).cloned()
}

/// A shelf of three places, 1.2 m, 1.6 m and 2 m up, and a hook with a rail of two places that hangs what it holds: two
/// kinds that hold in different ways, each with a last place that a release added. (Their places are in the order of their
/// names, as the world numbers those of a creator's kind.)
fn shelf_of_three() -> Json {
    json::parse(r#"{"format":"souls-entry/1","kind":"test:shelf","owner":"thing","geometry":{"bounds_mm":[900,1800,300]},"slots":{"lower":{"admits":"thing","at_mm":[0,1200,0]},"upper":{"admits":"thing","at_mm":[0,1600,0],"yaw_mdeg":90000,"most":2},"west":{"admits":"thing","at_mm":[-100,2000,0]}},"motion":{"how":"fixed"}}"#).unwrap()
}
fn hook_and_rail() -> Json {
    json::parse(r#"{"format":"souls-entry/1","kind":"test:rail","owner":"thing","geometry":{"bounds_mm":[3600,1900,50]},"slots":{"hook":{"admits":"thing","at_mm":[0,1000,0]},"rail":{"admits":"thing","kinds":["test:cloth"],"most":2,"at_mm":[0,1500,0],"hang":true,"places_mm":[[-600,1794,0],[600,1794,0]],"fits_mm":[400,400,300]}},"motion":{"how":"fixed"}}"#).unwrap()
}

/// A place a release adds to a kind is, from the next start on, a place of the things of it that stand already, and what
/// was put into it before the world had a point for it stands there and no more at the thing's own feet. The points a
/// thing has stay as they are; it is written once; and only at a start.
#[test]
fn a_place_a_release_adds_is_a_place_of_what_stands_already() {
    for (name, entry, slot, own, more, at) in [
        (
            "a shelf",
            shelf_of_three(),
            3,
            listed(&[&[1, 0, 1150, 30, 0, 1], &[2, 0, 1600, 0, 90_000, 2]]),
            listed(&[
                &[1, 0, 1150, 30, 0, 1],
                &[2, 0, 1600, 0, 90_000, 2],
                &[3, -100, 2000, 0, 0, 1],
            ]),
            Vec3::new(-100_000, 2_000_000, 0),
        ),
        (
            "a rail",
            hook_and_rail(),
            2,
            listed(&[&[1, 0, 1000, 0, 0, 1]]),
            listed(&[
                &[1, 0, 1000, 0, 0, 1],
                &[2, 0, 1500, 0, 0, 2, 200, 1, -600, 1794, 0, 600, 1794, 0],
            ]),
            Vec3::new(-600_000, 1_594_000, 0),
        ),
    ] {
        let (tree, header, engine, thing, held) = world(entry, slot, Some(own.clone()));
        assert!(
            standing(&tree, held, thing).is_err(),
            "{name}: before, no point for the place"
        );
        let running = engine.resting_geometry(&tree, 0).unwrap();
        assert!(
            running.iter().all(|e| e.envelope.node != thing),
            "{name}: not while the world runs"
        );
        let mut after = tree.frozen();
        apply(
            &mut after,
            &header,
            engine.starting_geometry(&tree, 0).unwrap(),
        );
        assert_eq!(slots_field(&after, thing), Some(more), "{name}");
        assert_eq!(standing(&after, held, thing).unwrap(), at, "{name}");
        let again = engine.starting_geometry(&after, 0).unwrap();
        assert!(
            again
                .iter()
                .all(|e| e.envelope.node != thing && e.envelope.node != held),
            "{name}: a second start writes nothing"
        );
    }
}

/// What [`worldd::engine::added_slot_rows`] gives a thing of `entry`'s kind with `fields`, in a world whose facts say
/// `laid` of the kind; whether it is one of the facts'; and what is in a place of it, a body or a thing.
fn added(
    entry: &Json,
    laid: Option<&import_eden::FactPoints>,
    fields: Vec<(u64, Value)>,
    seeded: bool,
    within: &dyn Fn(u64) -> Option<bool>,
) -> Option<Value> {
    let of = worldd::engine::KindPlaces {
        kind: entry.get("kind").and_then(Json::str).unwrap(),
        entry,
        pointed: &replica::tree::Sizes::of(entry).pointed,
        rows: &thing_slot_rows(entry).unwrap(),
        laid,
    };
    worldd::engine::added_slot_rows(&of, &fields.into_iter().collect(), seeded, within)
}

/// Which things get such a place: one that lists every place the world's facts gave its kind. A smaller one of its kind
/// gets none (where its entry has the place may be beside it), nor does one that lists none at all, nor one that goes
/// by another kind's entry. One of another size has it at its size, and a body's place is never among them.
#[test]
fn only_a_thing_with_all_the_places_of_its_kind_gets_an_added_one() {
    use import_eden::{F_ENTRY, F_SCALE};
    let shelf = shelf_of_three();
    let mut laid = import_eden::FactPoints {
        places: [1, 2].into(),
        ..Default::default()
    };
    let ask = |fields| added(&shelf, Some(&laid), fields, true, &|_| None);
    let two = listed(&[&[1, 0, 1200, 0, 0, 1], &[2, 0, 1600, 0, 0, 2]]);
    let whole = ask(vec![(F_SLOTS, two.clone())]).unwrap();
    assert_eq!(
        whole,
        listed(&[
            &[1, 0, 1200, 0, 0, 1],
            &[2, 0, 1600, 0, 0, 2],
            &[3, -100, 2000, 0, 0, 1]
        ])
    );
    assert_eq!(ask(vec![(F_SLOTS, whole)]), None, "it has them all");
    let one = listed(&[&[1, 0, 1200, 0, 0, 1]]);
    assert_eq!(ask(vec![(F_SLOTS, one.clone())]), None, "a smaller one");
    assert_eq!(ask(vec![(F_SLOTS, listed(&[]))]), None, "it lists none");
    let other = Value::Text(Name::new("test:cupboard").unwrap());
    assert_eq!(
        ask(vec![(F_SLOTS, two.clone()), (F_ENTRY, other)]),
        None,
        "by another's entry"
    );
    let half = ask(vec![
        (F_SLOTS, two.clone()),
        (F_SCALE, Value::Uint(500_000)),
    ])
    .unwrap();
    assert_eq!(
        half,
        listed(&[
            &[1, 0, 1200, 0, 0, 1],
            &[2, 0, 1600, 0, 0, 2],
            &[3, -50, 1000, 0, 0, 1]
        ]),
        "at its size"
    );
    // A bench on whose back something may lie by now: the seat beside it is no thing's place.
    let bench = json::parse(r#"{"format":"souls-entry/1","kind":"test:bench","owner":"thing","slots":{"hook":{"admits":"thing","at_mm":[0,900,0]},"seat":{"admits":"body","at_mm":[0,450,0]},"back":{"admits":"thing","at_mm":[0,950,0]}}}"#).unwrap();
    let hook = vec![(F_SLOTS, listed(&[&[1, 0, 900, 0, 0, 1]]))];
    let got = added(&bench, None, hook, true, &|_| None);
    let with_back = listed(&[&[1, 0, 900, 0, 0, 1], &[3, 0, 950, 0, 0, 1]]);
    assert_eq!(got, Some(with_back));
    // The facts gave its kind a place under that number before any entry did (a table's top). One the creator placed by
    // the entry as it was lists its entry's own points and is no smaller one; one with points of its own may be.
    laid.places.insert(3);
    let placed = |rows| added(&shelf, Some(&laid), vec![(F_SLOTS, rows)], false, &|_| None);
    let as_entered = listed(&[&[1, 0, 1200, 0, 0, 1], &[2, 0, 1600, 0, 90_000, 2]]);
    let whole = placed(as_entered.clone()).expect("placed by the entry");
    assert!(sim::ground::scene::slot_most(&whole, 3).is_some());
    let own = listed(&[&[1, 0, 700, 0, 0, 1], &[2, 0, 900, 0, 0, 2]]);
    assert_eq!(placed(own), None, "a shape of its own");
    let seeded = vec![(F_SLOTS, as_entered)];
    let seeded = added(&shelf, Some(&laid), seeded, true, &|_| None);
    assert_eq!(seeded, None, "one of the facts says it has fewer");
}

/// Where one stands before a shelf, as the world's facts list it after a shelf's places, mm and millidegrees.
const FRONT: [i64; 4] = [0, 0, 750, 180_000];

/// What the facts say of a shelf of two places and that point.
fn with_a_front() -> import_eden::FactPoints {
    import_eden::FactPoints {
        places: [1, 2].into(),
        others: [FRONT].into(),
        ..Default::default()
    }
}

/// A point of the facts that is no place for things gives its number up to the place a release adds, and is kept under
/// the next free one: on a whole shelf, which has the place then, as on a smaller one, which says it has none. It keeps
/// its number while somebody is in it, or a thing the facts put there: then nothing else goes there, and it is told why.
#[test]
fn a_point_that_is_no_place_gives_its_number_up_and_is_kept() {
    use sim::forms::amounts::no_point;
    let shelf = shelf_of_three();
    let (lower, upper) = ([1, 0, 1200, 0, 0, 1], [2, 0, 1600, 0, 90_000, 2]);
    let front = |n: i64, most: i64| [n, FRONT[0], FRONT[1], FRONT[2], FRONT[3], most];
    let ask = |laid: &import_eden::FactPoints, rows: &Value, within: Option<bool>| {
        let fields = vec![(F_SLOTS, rows.clone())];
        added(&shelf, Some(laid), fields, true, &|n| {
            within.filter(|_| n == 3)
        })
    };
    let laid = with_a_front();
    let three = listed(&[&lower, &upper, &front(3, 1)]);
    let whole = listed(&[&lower, &upper, &front(4, 1), &[3, -100, 2000, 0, 0, 1]]);
    assert_eq!(ask(&laid, &three, None), Some(whole.clone()));
    assert_eq!(ask(&laid, &whole, None), None, "once");
    let by_somebody = ask(&laid, &three, Some(false));
    assert_eq!(by_somebody.as_ref(), Some(&whole), "put there since");

    let small = ask(&laid, &listed(&[&lower, &front(2, 1)]), None).unwrap();
    assert_eq!(small, listed(&[&lower, &front(4, 1)]), "a smaller one");
    let sizes = replica::tree::Sizes::of(&shelf);
    for slot in [2, 3] {
        assert!(no_point(&sizes, Some(&small), slot).is_some());
    }

    let mut filled = laid.clone();
    filled.filled.insert(FRONT);
    let kept = listed(&[&lower, &upper, &front(3, 0)]);
    for (laid, body, what) in [(&laid, true, "a body"), (&filled, false, "of the facts")] {
        let rows = ask(laid, &three, Some(body)).expect(what);
        assert_eq!(rows, kept, "{what} in it: it keeps its number");
        let why = no_point(&sizes, Some(&rows), 3).expect("nothing else goes there");
        assert!(
            why.ends_with("next: name a place it has (1, 2), or put it somewhere else"),
            "{what}: {why}"
        );
        assert_eq!(ask(laid, &rows, Some(body)), None, "{what}: once");
        let after = ask(laid, &rows, None).expect("nothing in it any more");
        assert_eq!(sim::ground::scene::slot_most(&after, 3), Some(1), "{what}");
    }
}

/// What somebody put into the place while the point in front had its number stood before the shelf; from the next start
/// on it stands in the place it was put into.
#[test]
fn what_was_put_there_goes_to_its_place_with_the_next_start() {
    let rows = listed(&[
        &[1, 0, 1200, 0, 0, 1],
        &[2, 0, 1600, 0, 90_000, 2],
        &[3, FRONT[0], FRONT[1], FRONT[2], FRONT[3], 1],
    ]);
    let (tree, header, engine, thing, held) = world(shelf_of_three(), 3, Some(rows));
    let facts = import_eden::FactPlaces {
        kinds: [("test:shelf".to_owned(), with_a_front())].into(),
        things: [thing].into(),
        ..Default::default()
    };
    let engine = engine.with_laid(&std::sync::Arc::new(facts));
    let before = standing(&tree, held, thing).unwrap();
    assert_eq!(before, Vec3::new(0, 0, 750_000), "on the floor in front");
    let mut after = tree.frozen();
    let effects = engine.starting_geometry(&tree, 0).unwrap();
    apply(&mut after, &header, effects);
    let now = standing(&after, held, thing).unwrap();
    assert_eq!(now, Vec3::new(-100_000, 2_000_000, 0));
}

/// Eden's lockers as its facts have them: their one point is where one stands before the door, under the number of their
/// entry's one place, inside. From the next start on the place is inside, and the point before the door is kept.
#[test]
fn lockers_whose_facts_number_the_floor_before_the_door_first_hold_things_inside() {
    let root = format!("{}/../../..", env!("CARGO_MANIFEST_DIR"));
    let mut dirs = vec![std::path::PathBuf::from(format!("{root}/content/kinds"))];
    let mut entry = None;
    while let Some(dir) = dirs.pop() {
        for file in std::fs::read_dir(dir).unwrap() {
            let path = file.unwrap().path();
            if path.is_dir() {
                dirs.push(path);
            } else if path.file_name().is_some_and(|n| n == "lockers.json") {
                entry = Some(std::fs::read_to_string(path).unwrap());
            }
        }
    }
    let entry = json::parse(&entry.expect("the lockers' entry")).unwrap();
    let text = testworld::generate(1, 0).unwrap().text;
    let into = |text: &str, list: &str, more: &str| {
        let open = format!("\"{list}\":[");
        assert_eq!(text.matches(&open).count(), 1, "one list of {list}");
        text.replacen(&open, &format!("{open}{more},"), 1)
    };
    let hash = "d4".repeat(32);
    let text = into(
        &text,
        "kinds",
        &format!(
            r#"{{"ref":"core-lockers@1","hash":"{hash}","name":"core:lockers","form":"point"}}"#
        ),
    );
    let text = into(
        &text,
        "things",
        r#"{"id":"lockers","def":"core-lockers@1","ref":"core-lockers@1","parent":null,"pose":[-36000,0,30000,0],"scale_ppm":1000000,"name":"lockers","slots":[{"n":1,"id":"front","kind":"stand","at":[0,0,600],"yaw":180000,"capacity":1}]}"#,
    );
    let im = import_eden::load(&text).unwrap();
    let header = Header::read(&im.log.0).unwrap();
    let lockers = im.nodes["lockers"];
    let entries = std::sync::Arc::new(Json::Obj(vec![("eden:lockers".into(), entry)]));
    let engine = Engine::new(header.clone(), im.rules.clone(), vec![], Scope([98; 16]))
        .with_loads(&entries)
        .with_laid(&std::sync::Arc::new(im.laid));
    let mut after = im.tree.frozen();
    let effects = engine.starting_geometry(&im.tree, 0).unwrap();
    apply(&mut after, &header, effects);
    let now = slots_field(&after, lockers).unwrap();
    let point = |n| {
        let h = after.handle(lockers).unwrap();
        sim::ground::scene::slot_point(&after, h, n)
    };
    assert_eq!(point(1), Some(Vec3::new(-310_000, 300_000, 0)), "inside");
    assert_eq!(point(2), Some(Vec3::new(0, 0, 600_000)), "before the door");
    assert!(sim::ground::scene::slot_has_places(&now, 1), "{now:?}");
}

/// Whether a thing goes to a place it lists no point for is told by what its entry says of that place, never by a number
/// or a name: one the entry gives no point (a hand, a carry) holds what is in it without; one it gives a point is
/// refused, with the places the thing has. A thing with no slots field at all is not asked: most are given their points
/// with the next take.
#[test]
fn a_place_without_a_point_is_told_from_a_hand_by_its_entry() {
    use sim::forms::amounts::no_point;
    let of = |entry: &str| replica::tree::Sizes::of(&json::parse(entry).unwrap());
    let shelf = replica::tree::Sizes::of(&shelf_of_three());
    let hand = of(
        r#"{"kind":"test:porter","slots":{"over":{"admits":"thing"},"seat":{"admits":"body","at_mm":[0,450,0]}}}"#,
    );
    let one = listed(&[&[1, 0, 1200, 0, 0, 1]]);
    assert_eq!(no_point(&shelf, Some(&one), 1), None, "listed");
    let why = no_point(&shelf, Some(&one), 3).expect("no point for it");
    assert!(
        why.ends_with("next: name a place it has (1), or put it somewhere else"),
        "{why}"
    );
    for slot in [1, 2, 3] {
        assert_eq!(
            no_point(&hand, Some(&one), slot),
            None,
            "a hand, a seat, none"
        );
    }
    assert_eq!(no_point(&shelf, None, 3), None, "it lists none yet");
    let why = no_point(&shelf, Some(&listed(&[])), 3).expect("somebody said it has none");
    assert!(why.ends_with("next: put it somewhere else"), "{why}");
}

/// A world with some thousand things of one kind: its first start after such a release writes each one's points once, in
/// a part the log takes with room to spare, and the start after writes none.
#[allow(clippy::disallowed_methods)] // It says how long the machine took; nothing of the world reads it.
#[test]
fn thousands_of_one_kind_get_an_added_place_in_one_start() {
    const MANY: u64 = 4000;
    let own = listed(&[&[1, 0, 1200, 0, 0, 1], &[2, 0, 1600, 0, 90_000, 2]]);
    let (mut tree, header, engine, first, _) = world(shelf_of_three(), 1, Some(own.clone()));
    let node = tree.node(tree.handle(first).unwrap()).unwrap();
    let (kind, ground) = (node.kind().clone(), node.parent().unwrap());
    let made = (1..=MANY).map(|n| Change::Create {
        node: Id::new(Scope([95; 16]), n).unwrap(),
        kind: kind.clone(),
        pose: Pose {
            frame: Frame {
                node: ground,
                slot: None,
            },
            position: Vec3::new(n as i64 * 1_000_000, 0, 60_000_000),
            orientation: Quat::IDENTITY,
            support: Support::Surface {
                surface: ground,
                height: 0,
            },
        },
        audience: Audience::Everyone,
        fields: BTreeMap::from([(F_SLOTS, own.clone())]),
    });
    changes(&mut tree, &header, made.collect());
    let rows = |effects: &[Effect]| -> Vec<Effect> {
        let points = |e: &&Effect| match &e.body {
            Body::Changes(cs) => (cs.iter())
                .any(|c| matches!(&c.change, Change::Set { field, .. } if *field == F_SLOTS)),
            _ => false,
        };
        effects.iter().filter(points).cloned().collect()
    };
    let began = std::time::Instant::now();
    let effects = engine.starting_geometry(&tree, 0).unwrap();
    let took = began.elapsed();
    let of_places = rows(&effects);
    assert_eq!(of_places.len() as u64, MANY + 1);
    let all = Value::Array(of_places.iter().map(Effect::to_value).collect());
    let bytes = replica::encode::encode(&all).unwrap().len();
    println!("added: {MANY} things of one kind: {bytes} bytes of points, found in {took:?}");
    assert!(
        bytes * 20 < sim::commit::TICK_PARTS_MOST,
        "{bytes} bytes of a part"
    );
    let mut after = tree.frozen();
    apply(&mut after, &header, effects);
    let again = engine.starting_geometry(&after, 0).unwrap();
    assert!(rows(&again).is_empty(), "the next start writes none");
}

/// What the next start writes of Eden as its facts and its entries are, by kind, and which things keep fewer places than
/// their entry has. A count to read, not a judgement; that a start after writes none is.
/// `cargo test -p worldd --release --test resting_slots eden -- --ignored --nocapture` from `v2/`.
#[test]
#[ignore = "needs the generated Eden 2026 facts file (EDEN_FACTS; tests/eden.rs)"]
#[allow(clippy::disallowed_methods)] // It says how long the machine took; nothing of the world reads it.
fn eden_s_next_start_counts_the_places_its_things_get() {
    let root = format!("{}/../../..", env!("CARGO_MANIFEST_DIR"));
    let facts = std::env::var("EDEN_FACTS")
        .unwrap_or_else(|_| format!("{root}/.local/import-eden/eden-2026.facts.json"));
    let text = std::fs::read_to_string(facts).expect("the facts file");
    let mut texts: Vec<(String, String)> = Vec::new();
    let mut dirs = vec![std::path::PathBuf::from(format!("{root}/content/kinds"))];
    while let Some(dir) = dirs.pop() {
        for file in std::fs::read_dir(dir).unwrap() {
            let path = file.unwrap().path();
            if path.is_dir() {
                dirs.push(path);
            } else if path.extension().is_some_and(|x| x == "json")
                && let Ok(text) = std::fs::read_to_string(&path)
                && let Ok(e) = json::parse(&text)
                && e.get("format").and_then(Json::str) == Some("souls-entry/1")
                && let Some(kind) = e.get("kind").and_then(Json::str)
            {
                texts.push((kind.to_owned(), text));
            }
        }
    }
    let im = import_eden::load_with(&text, &texts).expect("Eden loads");
    let header = Header::read(&im.log.0).unwrap();
    let entries = texts
        .iter()
        .map(|(k, t)| (k.clone(), json::parse(t).unwrap()))
        .collect();
    let entries = std::sync::Arc::new(Json::Obj(entries));
    let engine = Engine::new(header.clone(), im.rules.clone(), vec![], Scope([98; 16]))
        .with_loads(&entries)
        .with_laid(&std::sync::Arc::new(im.laid.clone()));
    let began = std::time::Instant::now();
    let effects = engine.starting_geometry(&im.tree, 0).unwrap();
    println!(
        "added: Eden: {} things of the start, found in {:?}",
        effects.len(),
        began.elapsed()
    );
    let mut after = im.tree.frozen();
    apply(&mut after, &header, effects);
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let hob = [1, 0, 900, 50, 0, 2];
    let oven = [2, 0, 1330, 0, 0, 1];
    let mut stoves = std::collections::BTreeSet::new();
    let (mut stack, mut things) = (vec![after.root()], 0);
    while let Some(h) = stack.pop() {
        stack.extend(after.children(h).unwrap_or(&[]));
        let node = after.node(h).unwrap();
        let name = import_eden::entry_name(node.kind().as_str(), node.fields());
        let Some(entry) = entries.get(name) else {
            continue;
        };
        things += 1;
        let now = slots_field(&after, node.id());
        let was = slots_field(&im.tree, node.id());
        // #11271: the new oven follows the hob. A pot already on the hob keeps its place.
        if name == "eden:stove" {
            assert!(stoves.insert(node.id()));
            assert_eq!(was, Some(listed(&[&hob])));
            assert_eq!(now, Some(listed(&[&hob, &oven])));
        }
        if was.is_some() && was != now {
            *counts.entry(format!("{name}: more places")).or_default() += 1;
        }
        let sizes = replica::tree::Sizes::of(entry);
        let less = |n: &u64| sim::forms::amounts::no_point(&sizes, now.as_ref(), *n).is_some();
        if sizes.pointed.iter().any(less) {
            *counts
                .entry(format!("{name}: fewer than its entry has"))
                .or_default() += 1;
        }
    }
    println!("added: Eden: {things} things with an entry: {counts:?}");
    assert_eq!(stoves.len(), 22);
    assert_eq!(
        counts,
        BTreeMap::from([
            ("eden:lockers: more places".to_owned(), 5),
            ("eden:stove: more places".to_owned(), 22),
        ]),
        "only lockers and stoves gain places, and no entry lacks a point"
    );
    let again = engine.starting_geometry(&after, 0).unwrap();
    assert!(again.is_empty(), "the next start writes none");

    // The Commons pot starts on a table. On a separate copy put it, with food, on the
    // original hob before start. This exercises slot admission, not a Soul's approach.
    let (stove, pot) = (im.nodes["e_27ef4863"], im.nodes["e_42b433c8"]);
    let mut occupied = im.tree.frozen();
    let entry = |id| {
        let n = im.tree.node(im.tree.handle(id).unwrap()).unwrap();
        import_eden::entry_name(n.kind().as_str(), n.fields()).to_owned()
    };
    assert_eq!(entry(stove), "eden:stove");
    assert_eq!(entry(pot), "eden:pot");
    assert_eq!(slots_field(&occupied, stove), Some(listed(&[&hob])));
    let contents = |t: &Tree| sim::forms::amounts::in_slot_now(t, &[], stove, 1);
    assert_eq!(contents(&occupied), None);
    let takes = sim::forms::amounts::place_takes;
    assert!(takes(&occupied, &im.rules, pot, stove, 1).is_none());
    let mut log = sim::slots::hands::Log::new(header.clone(), im.rules.clone(), occupied.next());
    let to = Frame {
        node: stove,
        slot: Some(1),
    };
    let transfer = Id::new(Scope([95; 16]), 1).unwrap();
    let audience = occupied
        .node(occupied.handle(pot).unwrap())
        .unwrap()
        .audience();
    let put = sim::slots::hands::transfer(&header, pot, audience, to, transfer);
    let food = Body::Changes(vec![ChangeRec {
        change: Change::Set {
            node: pot,
            field: 28,
            to: Value::Uint(7),
            by: None,
        },
        rest: Rest::new(),
    }]);
    log.write(&mut occupied, 0, vec![(pot, audience, food)])
        .unwrap();
    log.write(&mut occupied, 0, put.to_vec()).unwrap();
    let check = |t: &Tree| {
        let n = t.node(t.handle(pot).unwrap()).unwrap();
        assert_eq!(contents(t), Some(pot));
        assert_eq!((n.parent(), n.slot()), (Some(stove), Some(1)));
        assert_eq!(n.fields().get(&28), Some(&Value::Uint(7)));
        assert_eq!(
            standing(t, pot, stove).unwrap(),
            Vec3::new(0, 900_000, 50_000)
        );
        let place = n.place().unwrap();
        assert_eq!(place.support, Support::Slot);
        place
    };
    let before = check(&occupied);
    let start = engine.starting_geometry(&occupied, 0).unwrap();
    apply(&mut occupied, &header, start);
    assert_eq!(slots_field(&occupied, stove), Some(listed(&[&hob, &oven])));
    assert_eq!(check(&occupied), before);
    assert!(engine.starting_geometry(&occupied, 0).unwrap().is_empty());
}

/// #7748 (review): a body seated in a body's place is never moved at start, even where the place's row is long (names
/// places and hangs what it holds, as a row written before the entry check refused that on a body's place): only a
/// plain thing of the world's rules, holding nothing, is stood apart; a body is left to the judged paths.
#[test]
fn a_body_seated_in_a_long_row_is_not_moved_at_start() {
    let seat = json::parse(r#"{"format":"souls-entry/1","kind":"test:seat","owner":"thing","geometry":{"bounds_mm":[1200,1000,600]},"slots":{"seat":{"admits":"body","at_mm":[0,450,0]},"top":{"admits":"thing","at_mm":[0,900,0]}},"motion":{"how":"fixed"}}"#).unwrap();
    let n = |v: i64| match u64::try_from(v) {
        Ok(u) => Value::Uint(u),
        Err(_) => Value::Nint(v.unsigned_abs() - 1),
    };
    // Slot 1, the seat, with a long row: a hang of 250 mm by its width, and a place 300 mm across from its point.
    let rows = Value::Array(vec![
        Value::Array([1, 0, 450, 0, 0, 1, 250, 1, 300, 450, 0].map(n).to_vec()),
        Value::Array([2, 0, 900, 0, 0, 1].map(n).to_vec()),
    ]);
    // A body's kind, defined in the world as a creator's kind is: its owner a family.
    let body =
        json::parse(r#"{"format":"souls-entry/1","kind":"test:sitter","owner":"family"}"#).unwrap();
    let body_kind = defined::read(body.to_json().as_bytes(), &|_| false)
        .unwrap()
        .full;
    let (mut tree, header, engine, seat_id, _) = world_with(seat, 2, Some(rows), &[body]);
    let sitter = Id::new(Scope([97; 16]), 4).unwrap();
    changes(
        &mut tree,
        &header,
        vec![Change::Create {
            node: sitter,
            kind: Name::new(&body_kind).unwrap(),
            pose: Pose {
                frame: Frame {
                    node: seat_id,
                    slot: Some(1),
                },
                position: Vec3::ZERO,
                orientation: Quat::IDENTITY,
                support: Support::Slot,
            },
            audience: Audience::Everyone,
            fields: BTreeMap::new(),
        }],
    );
    assert!(
        engine
            .starting_geometry(&tree, 0)
            .unwrap()
            .iter()
            .all(|e| e.envelope.node != sitter),
        "the seated body keeps its place"
    );
}

/// #7748 (review): the new place rules bind a new definition only. A record stored before them (a thing slot of
/// several at one point, as the line here) keeps its bytes and is still found by the loader and the form runner, while
/// the same record sent as a new definition is refused by name.
#[test]
fn a_kind_stored_before_the_place_rules_is_still_found_and_only_a_new_one_is_refused() {
    let (tree, ..) = world(line(), 2, None);
    let full = defined::read(line().to_json().as_bytes(), &|_| false)
        .unwrap()
        .full;
    assert!(
        defined::kinds_in(&tree).contains_key(&full),
        "the loader finds it"
    );
    assert!(
        defined::entry_named(&tree, &full).is_some(),
        "the form runner reads it"
    );
    assert_eq!(
        defined::read_new(line().to_json().as_bytes(), &|_| false)
            .err()
            .map(|e| e.0),
        Some("kind.slot-one-point")
    );
}
