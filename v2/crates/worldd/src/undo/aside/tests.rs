//! What an undo puts back where another thing stands by now stands beside it, or the undo is refused with why.

use super::*;
use replica::effects::{Actor, Cause, ChangeRec, Envelope, Rest};
use replica::encode::Value;
use replica::ids::Scope;
use replica::pose::{Frame, Quat, Support};
use replica::rules::json::parse;
use replica::select::F_SOLIDS;
use replica::world_model::{Audience, show};

/// Open ground far from what the test world has, m.
const HERE: [i64; 2] = [45, -90];

struct W {
    live: Replica,
    ground: Id,
    boxes: Vec<Id>,
    entries: Arc<Json>,
}

/// A world with a box for each of `boxes`: its middle, mm from [`HERE`], and half its width, mm; 1 m high, with a slot on
/// the ground 2 m beside it.
fn world(boxes: &[([i64; 2], i64)]) -> W {
    let mut facts = parse(&testworld::generate(1, 0).unwrap().text).unwrap();
    let Json::Obj(top) = &mut facts else {
        panic!("facts")
    };
    let kind = r#"{"ref":"core-plinth@1","hash":"0000000000000000000000000000000000000000000000000000000000010415","name":"core:plinth","form":"point"}"#;
    let thing = |(k, ([x, z], half)): (usize, &([i64; 2], i64))| {
        let [x, z] = [HERE[0] * 1000 + x, HERE[1] * 1000 + z];
        parse(&format!(
            r#"{{"id":"box-{k}","def":"core-plinth@1","ref":"core-plinth@1","parent":null,"pose":[{x},0,{z},0],"scale_ppm":1000000,"name":"box","solids":[[0,0,{half},{half},0,0,1000,0,0]],"slots":[{{"n":1,"id":"by","kind":"surface","at":[2000,0,0],"yaw":0,"capacity":1}}]}}"#
        ))
        .expect("a row")
    };
    for (key, value) in top.iter_mut() {
        let Json::Arr(rows) = value else { continue };
        match key.as_str() {
            "kinds" => rows.push(parse(kind).expect("a row")),
            "things" => rows.extend(boxes.iter().enumerate().map(thing)),
            _ => {}
        }
    }
    let im = import_eden::load(&facts.to_json()).expect("the world loads");
    let header = import_eden::header(im.nodes["world"], &im.rules).unwrap();
    let next = im.tree.to_state().next;
    let ids = (0..boxes.len()).map(|k| im.nodes[&*format!("box-{k}")]);
    W {
        boxes: ids.collect(),
        ground: im.nodes["ground"],
        live: Replica::restored(header, im.tree.frozen(), next),
        entries: Arc::new(Json::Obj(Vec::new())),
    }
}

fn place(w: &W, id: Id) -> Pose {
    let tree = w.live.tree();
    let n = tree.node(tree.handle(id).unwrap()).unwrap();
    let at = n.place().unwrap();
    Pose {
        frame: Frame {
            node: n.parent().unwrap(),
            slot: n.slot(),
        },
        position: at.position,
        orientation: at.orientation,
        support: at.support,
    }
}

/// An undo that moves each of `to` to its place, mm from [`HERE`].
fn moves(w: &W, to: &[(Id, [i64; 2])]) -> Vec<Effect> {
    let to_one = |&(node, [x, z]): &(Id, [i64; 2])| {
        let was = place(w, node);
        let [x, z] = [HERE[0] * 1000 + x, HERE[1] * 1000 + z].map(|v| v * 1000);
        let change = Change::Reparent {
            node,
            from: was.frame,
            pose: Pose {
                position: Vec3::new(x, was.position.y, z),
                orientation: Quat::IDENTITY,
                ..was
            },
        };
        one(node, change)
    };
    to.iter().map(to_one).collect()
}

type Answer = Result<(Vec<Effect>, Asides), Refused>;

/// What is asked of `effects`, those of `exact` going nowhere else, with what `stood` through what and one who may not
/// be told of `hidden`.
fn asked_of(w: &W, effects: Vec<Effect>, exact: &[Id], stood: &Stood, hidden: &[Id]) -> Answer {
    let world = World {
        copy: &w.live,
        ground: w.ground,
        entries: &w.entries,
        hidden: &|_, id| hidden.contains(&id),
    };
    let exact = exact.iter().copied().collect();
    beside(&world, (&exact, stood), effects)
}

fn asked(w: &W, effects: Vec<Effect>) -> Answer {
    asked_of(w, effects, &[], &Stood::default(), &[])
}

/// Writes an edit's `effects`: what stood through what before it.
fn edits(w: &mut W, effects: Vec<Effect>) -> Stood {
    let part = part_on(&w.live, effects).expect("a part");
    let stood = safety::stood(w.live.tree(), w.ground, &part);
    w.live.apply(&part).expect("it applies");
    stood
}

fn one(node: Id, change: Change) -> Effect {
    let rest = Rest::new();
    Effect {
        envelope: Envelope {
            sequence: 0,
            at: 1,
            cause: Cause::Effect(1),
            actor: Actor::Creator(Id::new(Scope([0xc0; 16]), 1).unwrap()),
            audience: Audience::Everyone,
            node,
        },
        body: Body::Changes(vec![ChangeRec { change, rest }]),
        events: None,
        rest: Rest::new(),
    }
}

/// Rows of whole mm.
fn rows(of: &[&[i64]]) -> Value {
    let int = |v: &i64| match u64::try_from(*v) {
        Ok(v) => Value::Uint(v),
        Err(_) => Value::Nint(v.unsigned_abs() - 1),
    };
    let row = |r: &&[i64]| Value::Array(r.iter().map(int).collect());
    Value::Array(of.iter().map(row).collect())
}

/// Box `id` made `half` as wide along x, mm, 1 m high.
fn shaped(w: &W, id: Id, half: i64) -> Effect {
    let change = Change::Set {
        node: id,
        field: F_SOLIDS,
        to: rows(&[&[0, 0, half, 300, 0, 0, 1_000]]),
        by: None,
    };
    assert!(w.boxes.contains(&id));
    one(id, change)
}

/// The `n`th thing made here, in `on` or in a slot of it, at `at` there, mm.
fn made(
    w: &W,
    n: u64,
    (on, slot): (Id, Option<u64>),
    at: [i64; 3],
    fields: BTreeMap<u64, Value>,
) -> Effect {
    let tree = w.live.tree();
    let like = tree.node(tree.handle(w.boxes[0]).unwrap()).unwrap();
    let [x, y, z] = at.map(|v| v * 1_000);
    let change = Change::Create {
        node: nth(n),
        kind: like.kind().clone(),
        pose: Pose {
            frame: Frame { node: on, slot },
            position: Vec3::new(x, y, z),
            orientation: Quat::IDENTITY,
            support: match slot {
                Some(_) => Support::Slot,
                None => Support::Surface {
                    surface: on,
                    height: 0,
                },
            },
        },
        audience: Audience::Everyone,
        fields,
    };
    one(on, change)
}

fn nth(n: u64) -> Id {
    Id::new(Scope([0x0e; 16]), n).unwrap()
}

/// How far the effects put `id` from the middle, m.
fn off(effects: &mut [Effect], id: Id) -> f64 {
    let at = posed(effects)[&id].position;
    metres(at, Vec3::new(HERE[0] * 1_000_000, 0, HERE[1] * 1_000_000))
}

/// One that goes with others on a line from there fits nowhere else: refused, naming what stands there.
#[test]
fn i10415_what_goes_with_others_from_there_is_not_put_beside_it() {
    let w = world(&[([0, 0], 300), ([8_000, 0], 300)]);
    let [there, back] = [w.boxes[0], w.boxes[1]];
    let no = |hidden: &[Id]| {
        let effects = moves(&w, &[(back, [0, 0])]);
        let no = asked_of(&w, effects, &[back], &Stood::default(), hidden).expect_err("exact");
        assert_eq!(no.name, OVERLAPS);
        assert!(no.detail.contains("fits nowhere else"), "{}", no.detail);
        [there, back].map(|id| no.detail.contains(&show(id)))
    };
    assert_eq!(no(&[]), [true, true]);
    // What not everybody may be told of is not named.
    assert_eq!(no(&[there]), [false, true]);
    assert_eq!(no(&[there, back]), [false, false]);
}

#[test]
fn i10415_it_stands_beside_what_stands_there_by_now() {
    let w = world(&[([0, 0], 300), ([8_000, 0], 300)]);
    let [there, back] = [w.boxes[0], w.boxes[1]];
    let (mut effects, asides) = asked(&w, moves(&w, &[(back, [0, 0])])).expect("beside it");
    assert_eq!(asides.keys().collect::<Vec<_>>(), [&back]);
    assert_eq!(asides[&back].by, there);
    let far = off(&mut effects, back);
    println!("BESIDE two boxes of 0.6 m: {far} m apart");
    assert!((0.55..0.9).contains(&far), "{far} m");
    assert_eq!(metres(asides[&back].from, asides[&back].at), far);
    // There it stands through nothing any more.
    let (again, none) = asked(&w, effects.clone()).expect("clear");
    assert!(again == effects && none.is_empty());
    // Where nothing stands it goes where it was.
    let to = moves(&w, &[(back, [0, 4_000])]);
    let (same, none) = asked(&w, to.clone()).expect("clear");
    assert!(same == to && none.is_empty());
}

/// The first spot is in the way of a third thing: another is found, and two that come back each get their own.
#[test]
fn i10415_two_that_come_back_each_get_a_clear_spot() {
    let w = world(&[([0, 0], 300), ([8_000, 0], 300), ([8_000, 3_000], 300)]);
    let [a, b] = [w.boxes[1], w.boxes[2]];
    let to = moves(&w, &[(a, [0, 0]), (b, [100, 0])]);
    let (mut effects, asides) = asked(&w, to).expect("beside it");
    assert_eq!(asides.len(), 2);
    let poses = posed(&mut effects);
    let apart = metres(poses[&a].position, poses[&b].position);
    println!("BESIDE two at one: {apart} m apart, {asides:?}");
    assert!(apart > 0.55, "{apart} m");
    let (_, none) = asked(&w, effects).expect("clear");
    assert!(none.is_empty());
}

/// Two that stood through each other before the edit stand so again.
#[test]
fn i10415_two_that_come_back_together_stand_as_they_stood() {
    let w = world(&[([0, 0], 300), ([8_000, 0], 300)]);
    let to = moves(&w, &[(w.boxes[0], [0, 3_000]), (w.boxes[1], [200, 3_000])]);
    let (same, none) = asked(&w, to.clone()).expect("as they stood");
    assert!(same == to && none.is_empty());
}

#[test]
fn i10415_with_no_clear_spot_so_near_it_is_refused_by_name() {
    let w = world(&[([0, 0], 3_500), ([12_000, 0], 300)]);
    let r = asked(&w, moves(&w, &[(w.boxes[1], [0, 0])])).expect_err("no spot");
    println!("BESIDE refused: {} {}", r.name, r.detail);
    assert_eq!(r.name, OVERLAPS);
    assert!(r.detail.contains(&show(w.boxes[0])), "{}", r.detail);
    assert!(
        r.detail
            .ends_with("no clear spot within 3 m; next: bring it back by hand at another place"),
        "{}",
        r.detail
    );
}

/// One in a slot with room for one has no other place, and one that only gets another shape is not moved at all.
#[test]
fn i10415_what_has_to_be_exact_is_refused() {
    let w = world(&[([0, 0], 300), ([8_000, 0], 300), ([-2_000, 0], 300)]);
    // One that was in the slot and was taken away: as the second box is, under another id.
    let holder = w.boxes[2];
    let mut to = moves(&w, &[(w.boxes[1], [0, 0])]);
    let tree = w.live.tree();
    let like = tree.node(tree.handle(w.boxes[1]).unwrap()).unwrap();
    to[0] = made(&w, 1, (holder, Some(1)), [0, 0, 0], like.fields().clone());
    let why = |effects: Vec<Effect>| {
        let r = asked(&w, effects).expect_err("in its way");
        println!("BESIDE exact: {} {}", r.name, r.detail);
        assert_eq!(r.name, OVERLAPS);
        r.detail
    };
    let said = why(to);
    assert!(said.contains("and it fits nowhere else"), "{said}");
    assert!(said.contains(&show(w.boxes[0])), "{said}");

    let said = why(vec![shaped(&w, w.boxes[0], 9_000)]);
    assert!(
        said.ends_with("not its place; next: change it by hand"),
        "{said}"
    );
}

/// Two that stood through each other before an edit moved one away stand so again: neither came into the other's way.
/// So it is with one that got another shape, and with one of a slot. Where the other stands elsewhere by now, it did.
#[test]
fn i10415_what_stood_through_another_before_the_edit_goes_back_to_its_place() {
    let two = [([0, 0], 300), ([400, 0], 300)];
    let mut w = world(&two);
    let [stays, goes] = [w.boxes[0], w.boxes[1]];
    let away = moves(&w, &[(goes, [8_000, 0])]);
    let stood = edits(&mut w, away);
    let back = moves(&w, &[(goes, [400, 0])]);
    let (same, none) = asked_of(&w, back.clone(), &[], &stood, &[]).expect("as they stood");
    assert!(same == back && none.is_empty());
    let (_, aside) = asked(&w, back.clone()).expect("beside it");
    assert_eq!(
        aside.keys().collect::<Vec<_>>(),
        [&goes],
        "not known to have stood so"
    );
    let nearer = moves(&w, &[(stays, [100, 0])]);
    edits(&mut w, nearer);
    let (_, aside) = asked_of(&w, back, &[], &stood, &[]).expect("beside it");
    assert_eq!(aside[&goes].by, stays);

    let mut w = world(&two);
    let id = w.boxes[1];
    let small = vec![shaped(&w, id, 50)];
    let stood = edits(&mut w, small);
    let wide = vec![shaped(&w, id, 300)];
    let (same, none) = asked_of(&w, wide.clone(), &[], &stood, &[]).expect("as they stood");
    assert!(same == wide && none.is_empty());
    asked(&w, wide).expect_err("not known to have stood so");

    // One in the slot of a third, with room for one, through the first.
    let mut w = world(&[([0, 0], 300), ([8_000, 0], 300), ([-2_000, 0], 300)]);
    let solids = |half| BTreeMap::from([(F_SOLIDS, rows(&[&[0, 0, half, half, 0, 0, 1_000]]))]);
    let one_in = |w: &W| vec![made(w, 1, (w.boxes[2], Some(1)), [0, 0, 0], solids(300))];
    let there = one_in(&w);
    edits(&mut w, there);
    let gone = vec![one(nth(1), Change::Remove { node: nth(1) })];
    let stood = edits(&mut w, gone);
    let back = one_in(&w);
    let (same, none) = asked_of(&w, back.clone(), &[], &stood, &[]).expect("as they stood");
    assert!(same == back && none.is_empty());
    asked(&w, back).expect_err("not known to have stood so");
}

/// What stood on another stays on it, though the nearest clear spot is in the air beside it.
#[test]
fn i10415_what_stood_on_a_top_stays_on_it() {
    let mut w = world(&[([0, 0], 300)]);
    let small = || BTreeMap::from([(F_SOLIDS, rows(&[&[0, 0, 50, 50, 0, 0, 100]]))]);
    // At the edge of the top, 1 m up, where another stands by now.
    let at = [HERE[0] * 1_000 + 240, 1_000, HERE[1] * 1_000];
    let first = vec![made(&w, 1, (w.ground, None), at, small())];
    edits(&mut w, first);
    let to = vec![made(&w, 2, (w.ground, None), at, small())];
    let (mut effects, asides) = asked(&w, to).expect("beside it");
    assert_eq!(asides[&nth(2)].by, nth(1));
    let at = posed(&mut effects)[&nth(2)].position;
    let [x, z] = [at.x - HERE[0] * 1_000_000, at.z - HERE[1] * 1_000_000];
    println!("BESIDE on a top: ({x}, {}, {z}) um", at.y);
    assert_eq!(at.y, 1_000_000);
    assert!(x.abs().max(z.abs()) <= 300_000, "({x}, {z}) is off the top");
}

/// In a slot with room for more it goes to another place there: the next that the slot names, or a clear spot on what
/// the slot is on. With no room left it is refused.
#[test]
fn i10415_what_was_in_a_slot_with_room_goes_to_another_place_there() {
    let small = || BTreeMap::from([(F_SOLIDS, rows(&[&[0, 0, 50, 50, 0, 0, 100]]))]);
    // Its number, its point, its turn, how many it holds, and the places it names: none in the first.
    let slots: [&[i64]; 2] = [
        &[1, 0, 500, 0, 0, 2],
        &[1, 0, 500, 0, 0, 2, 0, 0, -150, 500, 0, 150, 500, 0],
    ];
    for (slot, places) in slots.into_iter().zip([None, Some([-150_000, 150_000])]) {
        let mut w = world(&[([0, 0], 300)]);
        let holder = BTreeMap::from([
            (F_SOLIDS, rows(&[&[0, 0, 300, 300, 0, 0, 500]])),
            (F_SLOTS, rows(&[slot])),
        ]);
        let at = [HERE[0] * 1_000 + 4_000, 0, HERE[1] * 1_000];
        let on = vec![made(&w, 1, (w.ground, None), at, holder)];
        edits(&mut w, on);
        let x = places.map_or(0, |p| p[0] / 1_000);
        let another = |w: &W, n| vec![made(w, n, (nth(1), Some(1)), [x, 0, 0], small())];
        let first = another(&w, 2);
        edits(&mut w, first);
        let to = another(&w, 3);
        let (mut effects, asides) = asked(&w, to).expect("there is room");
        assert_eq!(asides[&nth(3)].by, nth(2));
        let at = posed(&mut effects)[&nth(3)].position;
        println!("BESIDE in a slot: {at:?}");
        assert_eq!(at.y, 0);
        match places {
            Some([_, other]) => assert_eq!([at.x, at.z], [other, 0]),
            None => assert!(at.x.abs().max(at.z.abs()) <= 300_000, "{at:?} is off it"),
        }
        edits(&mut w, effects);
        let no = asked(&w, another(&w, 4)).expect_err("no room for a third");
        assert!(
            no.detail.contains("and it fits nowhere else"),
            "{}",
            no.detail
        );
    }
}
