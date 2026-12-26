//! What an undo puts back where another thing stands by now stands beside it, or stays as it is.

use super::*;
use replica::effects::{Actor, Cause, ChangeRec, Envelope, Rest};
use replica::encode::{Name, Value};
use replica::ids::Scope;
use replica::pose::{Frame, Quat, Support};
use replica::rules::json::parse;
use replica::select::F_SOLIDS;
use replica::world_model::{Audience, End};
use sim::ground::scene::{F_OUTLINE, F_PLACE_OF, F_TILE_SIZE, F_TILES, F_WATER_LEVEL};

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

/// What becomes of `effects`, those of `exact` going nowhere else, with what `stood` through what.
fn asked_of(w: &W, effects: Vec<Effect>, exact: &[Id], stood: &Stood) -> Settled {
    let world = World {
        copy: &w.live,
        ground: w.ground,
        entries: &w.entries,
        bodies: &[],
    };
    let exact: BTreeSet<Id> = exact.iter().copied().collect();
    let without = |held: &Held| {
        let stays = |e: &&Effect| {
            let (poses, shaped) = posed(std::slice::from_ref(e));
            poses.keys().any(|id| held.places.contains_key(id))
                || shaped.iter().any(|id| held.shapes.contains_key(id))
        };
        let goes = effects.iter().filter(|e| !stays(e)).cloned();
        Ok((goes.collect(), exact.clone()))
    };
    settle(&world, (effects.clone(), exact.clone()), stood, without).expect("it can be asked")
}

fn asked(w: &W, effects: Vec<Effect>) -> Settled {
    asked_of(w, effects, &[], &Stood::default())
}

/// Whether nothing of what was asked was in anything's way.
fn clear(s: &Settled) -> bool {
    s.asides.is_empty() && s.held == Held::default()
}

/// The things whose place stays, each with what stands there.
fn taken(s: &Settled) -> Vec<(Id, Option<Id>)> {
    s.held.places.iter().map(|(id, by)| (*id, *by)).collect()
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
fn off(effects: &[Effect], id: Id) -> f64 {
    let at = posed(effects).0[&id].position;
    metres(at, Vec3::new(HERE[0] * 1_000_000, 0, HERE[1] * 1_000_000))
}

/// One that goes with others on a line from there fits nowhere else: it stays, and what stands there is named.
#[test]
fn i10415_what_goes_with_others_from_there_is_not_put_beside_it() {
    let w = world(&[([0, 0], 300), ([8_000, 0], 300)]);
    let [there, back] = [w.boxes[0], w.boxes[1]];
    let effects = moves(&w, &[(back, [0, 0])]);
    let s = asked_of(&w, effects, &[back], &Stood::default());
    assert!(s.effects.is_empty() && s.asides.is_empty());
    assert_eq!(taken(&s), [(back, Some(there))]);
}

#[test]
fn i10415_it_stands_beside_what_stands_there_by_now() {
    let w = world(&[([0, 0], 300), ([8_000, 0], 300)]);
    let [there, back] = [w.boxes[0], w.boxes[1]];
    let s = asked(&w, moves(&w, &[(back, [0, 0])]));
    assert_eq!(s.asides.keys().collect::<Vec<_>>(), [&back]);
    assert_eq!(s.asides[&back].by, there);
    let far = off(&s.effects, back);
    println!("BESIDE two boxes of 0.6 m: {far} m apart");
    assert!((0.55..0.9).contains(&far), "{far} m");
    assert_eq!(metres(s.asides[&back].from, s.asides[&back].at), far);
    // There it stands through nothing any more.
    let again = asked(&w, s.effects.clone());
    assert!(clear(&again) && again.effects == s.effects);
    // Where nothing stands it goes where it was.
    let to = moves(&w, &[(back, [0, 4_000])]);
    let same = asked(&w, to.clone());
    assert!(clear(&same) && same.effects == to);
}

/// The first spot is in the way of a third thing: another is found, and two that come back each get their own.
#[test]
fn i10415_two_that_come_back_each_get_a_clear_spot() {
    let w = world(&[([0, 0], 300), ([8_000, 0], 300), ([8_000, 3_000], 300)]);
    let [a, b] = [w.boxes[1], w.boxes[2]];
    let s = asked(&w, moves(&w, &[(a, [0, 0]), (b, [100, 0])]));
    assert_eq!(s.asides.len(), 2);
    let (poses, _) = posed(&s.effects);
    let apart = metres(poses[&a].position, poses[&b].position);
    println!("BESIDE two at one: {apart} m apart, {:?}", s.asides);
    assert!(apart > 0.55, "{apart} m");
    assert!(clear(&asked(&w, s.effects)));
}

/// Two that stood through each other before the edit stand so again.
#[test]
fn i10415_two_that_come_back_together_stand_as_they_stood() {
    let w = world(&[([0, 0], 300), ([8_000, 0], 300)]);
    let to = moves(&w, &[(w.boxes[0], [0, 3_000]), (w.boxes[1], [200, 3_000])]);
    let same = asked(&w, to.clone());
    assert!(clear(&same) && same.effects == to);
}

/// With no clear spot so near it stays where it is, and the rest goes back. What would go to where it still stands gives
/// way to it.
#[test]
fn i10415_with_no_clear_spot_so_near_it_stays_and_the_rest_goes_back() {
    let w = world(&[
        ([0, 0], 3_500),
        ([12_000, 0], 300),
        ([16_000, 0], 300),
        ([20_000, 0], 300),
    ]);
    let [big, a, b, c] = [0, 1, 2, 3].map(|k| w.boxes[k]);
    let to = [(a, [0, 0]), (b, [12_000, 0]), (c, [20_000, 6_000])];
    let s = asked(&w, moves(&w, &to));
    println!("BESIDE none near: {:?}", s.held);
    assert_eq!(taken(&s), [(a, Some(big))]);
    assert_eq!(s.asides.keys().collect::<Vec<_>>(), [&b]);
    assert_eq!(s.asides[&b].by, a);
    let (poses, _) = posed(&s.effects);
    assert_eq!(poses.keys().collect::<Vec<_>>(), [&b, &c]);
    assert!(clear(&asked(&w, s.effects)));
}

/// The spot found for one is where another stands that stays after all: it is looked for again, from its place.
#[test]
fn i10415_a_spot_that_is_taken_after_all_is_looked_for_again() {
    let w = world(&[
        ([0, 0], 300),
        ([20_000, 0], 300),
        ([600, 0], 300),
        ([12_000, 0], 3_500),
    ]);
    let [there, a, b, big] = [0, 1, 2, 3].map(|k| w.boxes[k]);
    let s = asked(&w, moves(&w, &[(a, [0, 0]), (b, [12_000, 0])]));
    assert_eq!(taken(&s), [(b, Some(big))]);
    assert_eq!(s.asides[&a].by, there);
    let far = off(&s.effects, a);
    println!("BESIDE again: {far} m, {:?}", s.asides[&a]);
    assert!((0.55..0.9).contains(&far), "{far} m");
    assert!(clear(&asked(&w, s.effects)));
}

/// However many hang together, it ends: what is not settled by then stays too, and nothing stands through anything.
#[test]
fn i10415_a_long_row_and_many_at_once_are_bounded() {
    // Each goes to where the one before it stands, and nowhere else.
    for n in [5usize, 20] {
        let row: Vec<_> = (0..=n as i64).map(|k| ([k * 2_000, 0], 300)).collect();
        let w = world(&row);
        let to: Vec<_> = (1..=n).map(|k| (w.boxes[k], row[k - 1].0)).collect();
        let s = asked_of(&w, moves(&w, &to), &w.boxes, &Stood::default());
        assert!(s.effects.is_empty() && s.asides.is_empty());
        let by = |k: usize| (k <= ROUNDS).then(|| w.boxes[k - 1]);
        let all: Vec<_> = (1..=n).map(|k| (w.boxes[k], by(k))).collect();
        assert_eq!(taken(&s), all);
    }
    // Each where another stands, with room beside it.
    let n = MOST as i64 + 4;
    let two = |k: i64| [([k * 3_000, 0], 300), ([k * 3_000, 20_000], 300)];
    let w = world(&(0..n).flat_map(two).collect::<Vec<_>>());
    let to = (0..n).map(|k| (w.boxes[2 * k as usize + 1], [k * 3_000, 0]));
    let s = asked(&w, moves(&w, &to.collect::<Vec<_>>()));
    assert_eq!((s.asides.len(), s.held.places.len()), (MOST, 4));
    assert!(clear(&asked(&w, s.effects)));
}

/// One in a slot with room for one has no other place, and one that only gets another shape is not moved at all: both stay
/// as they are.
#[test]
fn i10415_what_has_to_be_exact_stays() {
    let w = world(&[([0, 0], 300), ([8_000, 0], 300), ([-2_000, 0], 300)]);
    // One that was in the slot and was taken away: as the second box is, under another id.
    let holder = w.boxes[2];
    let tree = w.live.tree();
    let like = tree.node(tree.handle(w.boxes[1]).unwrap()).unwrap();
    let to = made(&w, 1, (holder, Some(1)), [0, 0, 0], like.fields().clone());
    let s = asked(&w, vec![to]);
    assert_eq!(taken(&s), [(nth(1), Some(w.boxes[0]))]);
    assert!(s.effects.is_empty() && s.asides.is_empty());

    let s = asked(&w, vec![shaped(&w, w.boxes[0], 9_000)]);
    assert!(s.effects.is_empty() && s.asides.is_empty() && s.held.places.is_empty());
    assert_eq!(s.held.shapes.keys().collect::<Vec<_>>(), [&w.boxes[0]]);
}

/// What stands in a doorway between others goes back there or stays: beside it, it would stand in the wall.
#[test]
fn i10415_what_stands_in_a_doorway_is_not_put_beside_it() {
    let mut w = world(&[([0, 0], 300), ([8_000, 0], 300), ([12_000, 0], 300)]);
    let link = nth(50);
    let ends = [w.boxes[1], w.boxes[2]];
    let ty = Name::new("test:near").unwrap();
    let (owner, audience) = (End::First, Audience::Everyone);
    let change = Change::Link {
        link,
        ty,
        ends,
        owner,
        audience,
    };
    let way = vec![one(ends[0], change)];
    edits(&mut w, way);
    let solids = (F_SOLIDS, rows(&[&[0, 0, 450, 50, 0, 0, 2_000]]));
    let at = [HERE[0] * 1_000, 0, HERE[1] * 1_000];
    for (door, stays) in [(false, false), (true, true)] {
        let own = (F_OPEN_DOOR_LINK, link.to_value());
        let fields = [solids.clone()].into_iter().chain(door.then_some(own));
        let s = asked(
            &w,
            vec![made(&w, 1, (w.ground, None), at, fields.collect())],
        );
        assert_eq!(s.held.places.contains_key(&nth(1)), stays);
        assert_eq!(s.asides.contains_key(&nth(1)), !stays);
    }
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
    let same = asked_of(&w, back.clone(), &[], &stood);
    assert!(clear(&same) && same.effects == back);
    let aside = asked(&w, back.clone()).asides;
    let not_known = "not known to have stood so";
    assert_eq!(aside.keys().collect::<Vec<_>>(), [&goes], "{not_known}");
    let nearer = moves(&w, &[(stays, [100, 0])]);
    edits(&mut w, nearer);
    assert_eq!(asked_of(&w, back, &[], &stood).asides[&goes].by, stays);

    let mut w = world(&two);
    let id = w.boxes[1];
    let small = vec![shaped(&w, id, 50)];
    let stood = edits(&mut w, small);
    let wide = vec![shaped(&w, id, 300)];
    let same = asked_of(&w, wide.clone(), &[], &stood);
    assert!(clear(&same) && same.effects == wide);
    assert!(!clear(&asked(&w, wide)), "{not_known}");

    // One in the slot of a third, with room for one, through the first.
    let mut w = world(&[([0, 0], 300), ([8_000, 0], 300), ([-2_000, 0], 300)]);
    let solids = |half| BTreeMap::from([(F_SOLIDS, rows(&[&[0, 0, half, half, 0, 0, 1_000]]))]);
    let one_in = |w: &W| vec![made(w, 1, (w.boxes[2], Some(1)), [0, 0, 0], solids(300))];
    let there = one_in(&w);
    edits(&mut w, there);
    let gone = vec![one(nth(1), Change::Remove { node: nth(1) })];
    let stood = edits(&mut w, gone);
    let back = one_in(&w);
    let same = asked_of(&w, back.clone(), &[], &stood);
    assert!(clear(&same) && same.effects == back);
    assert!(!clear(&asked(&w, back)), "{not_known}");
}

/// A box of `half` its width along x and along z and of its height, mm.
fn solid([x, z, high]: [i64; 3]) -> BTreeMap<u64, Value> {
    BTreeMap::from([(F_SOLIDS, rows(&[&[0, 0, x, z, 0, 0, high]]))])
}

/// Where `(x, z)` mm from [`HERE`] is on the ground.
fn here([x, z]: [i64; 2]) -> [i64; 3] {
    [HERE[0] * 1_000 + x, 0, HERE[1] * 1_000 + z]
}

/// Where `s` puts the thing `id` that stood at `from`, mm from there along x, up and along z.
fn moved_by(s: &Settled, id: Id, from: [i64; 3]) -> [i64; 3] {
    let at = posed(&s.effects).0[&id].position;
    let at = [at.x, at.y, at.z].map(|v| v / 1_000);
    [0, 1, 2].map(|k| at[k] - from[k])
}

/// A wardrobe stood at the wall of a room, and a bed stands there by now. Just behind the wall there is a clear spot,
/// nearer than any in the room: it stays in its room.
#[test]
fn i10415_what_stood_at_the_wall_of_a_room_stays_in_the_room() {
    let mut w = world(&[([30_000, 0], 300)]);
    let ring: [&[i64]; 4] = [&[-4_000, 0], &[4_000, 0], &[4_000, 5_000], &[-4_000, 5_000]];
    let outline = BTreeMap::from([(F_OUTLINE, rows(&ring))]);
    let room = made(&w, 1, (w.ground, None), here([0, 0]), outline);
    let wall = here([0, -100]);
    let wall = made(&w, 2, (w.ground, None), wall, solid([4_000, 100, 2_500]));
    edits(&mut w, vec![room, wall]);
    let bed = solid([1_000, 750, 500]);
    let bed = vec![made(&w, 3, (nth(1), None), [0, 0, 750], bed)];
    edits(&mut w, bed);
    let from = [0, 0, 300];
    let wardrobe = made(&w, 4, (nth(1), None), from, solid([500, 300, 2_000]));
    let s = asked(&w, vec![wardrobe]);
    assert_eq!(s.asides[&nth(4)].by, nth(3));
    let [x, up, z] = moved_by(&s, nth(4), from);
    println!("BESIDE at a wall: ({x}, {up}, {z}) mm");
    assert!(z >= 0, "behind the wall");
    assert_eq!((up, (x * x + z * z).isqrt()), (0, 1_500));
}

/// The same with no room round it: it stays on its side of a fence, one with a gap under it too, and goes over what one
/// steps over.
#[test]
fn i10415_what_stood_at_a_fence_stays_on_its_side() {
    let fence = |y0, y1| BTreeMap::from([(F_SOLIDS, rows(&[&[0, 0, 4_000, 100, 0, y0, y1]]))]);
    let (tall, low) = ([500, 300, 2_000], [100, 100, 150]);
    let all = [
        ("a fence", fence(0, 1_200), tall, true),
        ("rails", fence(400, 1_200), low, true),
        ("a kerb", fence(0, 200), tall, false),
    ];
    for (what, fence, size, stays) in all {
        let mut w = world(&[([30_000, 0], 300)]);
        let bed = solid([1_000, 750, 500]);
        let there = vec![
            made(&w, 1, (w.ground, None), here([0, -100]), fence),
            made(&w, 2, (w.ground, None), here([0, 750]), bed),
        ];
        edits(&mut w, there);
        let from = here([0, size[1]]);
        let s = asked(&w, vec![made(&w, 3, (w.ground, None), from, solid(size))]);
        assert_eq!(s.asides[&nth(3)].by, nth(2), "{what}");
        let [x, up, z] = moved_by(&s, nth(3), from);
        println!("BESIDE {what}: ({x}, {up}, {z}) mm");
        assert_eq!((up, z >= 0), (0, stays), "{what}");
    }
}

/// On a slope it goes down with the ground, a step at most, and not over the edge.
#[test]
fn i10415_it_goes_down_a_slope_and_not_over_an_edge() {
    // How far the ground falls over the metre east of its place, mm, and where the thing goes then.
    for (falls, to) in [(500i32, [300, -150, 0]), (1_000, [0, 0, 300])] {
        let mut w = world(&[([30_000, 0], 300)]);
        let high = |x: i64| if x > HERE[0] { -falls } else { 0 };
        let tile = |tx: i64, tz: i64| {
            let row = (0..=16).flat_map(|i| high(tx * 16 + i).to_le_bytes());
            let row: Vec<u8> = row.collect();
            let [Value::Array(key)] = [rows(&[&[tx, tz]])] else {
                unreachable!()
            };
            let Value::Array(key) = &key[0] else {
                unreachable!()
            };
            let tile = [Value::Bytes(row.repeat(17)), Value::Bytes(vec![0; 256])];
            Value::Array(key.iter().cloned().chain(tile).collect())
        };
        let tiles = (-8..8).flat_map(|tz| (-8..8).map(move |tx| (tx, tz)));
        let tiles = Value::Array(tiles.map(|(x, z)| tile(x, z)).collect());
        let node = w.ground;
        let set = |field, to| {
            let by = None;
            let change = Change::Set {
                node,
                field,
                to,
                by,
            };
            one(node, change)
        };
        let ground = vec![set(F_TILE_SIZE, Value::Uint(16_000)), set(F_TILES, tiles)];
        edits(&mut w, ground);
        let from = here([0, 0]);
        let there = vec![made(&w, 1, (node, None), from, solid([150, 150, 300]))];
        edits(&mut w, there);
        let s = asked(
            &w,
            vec![made(&w, 2, (node, None), from, solid([100, 100, 300]))],
        );
        assert_eq!(moved_by(&s, nth(2), from), to, "{falls} mm");
    }
}

/// It does not go into a water that it did not stand in.
#[test]
fn i10415_it_does_not_go_into_the_water() {
    let mut w = world(&[([0, 0], 300), ([8_000, 0], 300)]);
    let back = moves(&w, &[(w.boxes[1], [0, 0])]);
    let from = here([0, 0]);
    let dry = moved_by(&asked(&w, back.clone()), w.boxes[1], from);
    let mut kinds = w.live.header().kinds.iter();
    let a_place = kinds.find(|k| k.as_str().starts_with("eden:place@"));
    let a_place = a_place.expect("a place's kind").clone();
    // On three sides of it, 5 cm off.
    let water = |n: u64, [x0, z0, x1, z1]: [i64; 4]| {
        let ring: [&[i64]; 4] = [&[x0, z0], &[x1, z0], &[x1, z1], &[x0, z1]];
        let of = Value::Text(Name::new("eden:water").unwrap());
        let level = (F_WATER_LEVEL, Value::Uint(0));
        let fields = BTreeMap::from([(F_OUTLINE, rows(&ring)), (F_PLACE_OF, of), level]);
        let mut e = made(&w, n, (w.ground, None), here([0, 0]), fields);
        let Body::Changes(cs) = &mut e.body else {
            unreachable!()
        };
        if let Change::Create { kind, .. } = &mut cs[0].change {
            *kind = a_place.clone();
        }
        // Its outline is in the ground's frame.
        put(std::slice::from_mut(&mut e), nth(n), Vec3::ZERO);
        e
    };
    let [x, _, z] = here([0, 0]);
    let all = vec![
        water(1, [x + 350, z - 5_000, x + 5_000, z + 5_000]),
        water(2, [x - 5_000, z - 5_000, x - 350, z + 5_000]),
        water(3, [x - 5_000, z - 5_000, x + 5_000, z - 350]),
    ];
    edits(&mut w, all);
    let s = asked(&w, back);
    let now = moved_by(&s, w.boxes[1], from);
    println!("BESIDE a water: {dry:?} without it, {now:?} mm");
    assert_eq!((dry, now), ([600, 0, 0], [0, 0, 600]));
}

/// What stood on another stays on it, though the nearest clear spot is in the air beside it. So it is where the undo
/// moves the other too.
#[test]
fn i10415_what_stood_on_a_top_stays_on_it() {
    let small = || solid([50, 50, 100]);
    let mut w = world(&[([0, 0], 300)]);
    // At the edge of the top, 1 m up, where another stands by now.
    let at = [HERE[0] * 1_000 + 240, 1_000, HERE[1] * 1_000];
    let first = vec![made(&w, 1, (w.ground, None), at, small())];
    edits(&mut w, first);
    let s = asked(&w, vec![made(&w, 2, (w.ground, None), at, small())]);
    assert_eq!(s.asides[&nth(2)].by, nth(1));
    let at = posed(&s.effects).0[&nth(2)].position;
    let [x, z] = [at.x - HERE[0] * 1_000_000, at.z - HERE[1] * 1_000_000];
    println!("BESIDE on a top: ({x}, {}, {z}) um", at.y);
    assert_eq!(at.y, 1_000_000);
    assert!(x.abs().max(z.abs()) <= 300_000, "({x}, {z}) is off the top");

    let mut w = world(&[([0, 0], 300)]);
    let on = w.boxes[0];
    let first = vec![made(&w, 1, (on, None), [0, 1_000, 0], small())];
    edits(&mut w, first);
    let mut to = moves(&w, &[(on, [0, 6_000])]);
    to.push(made(&w, 2, (on, None), [0, 1_000, 0], small()));
    let s = asked(&w, to);
    assert_eq!(s.asides.keys().collect::<Vec<_>>(), [&nth(2)]);
    assert_eq!(s.asides[&nth(2)].by, nth(1));
}

/// In a slot with room for more it goes to another place there: the next that the slot names, or a clear spot on what
/// the slot is on. With no room left it is not back.
#[test]
fn i10415_what_was_in_a_slot_with_room_goes_to_another_place_there() {
    let small = || solid([50, 50, 100]);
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
        let s = asked(&w, another(&w, 3));
        assert_eq!(s.asides[&nth(3)].by, nth(2));
        let at = posed(&s.effects).0[&nth(3)].position;
        println!("BESIDE in a slot: {at:?}");
        assert_eq!(at.y, 0);
        match places {
            Some([_, other]) => assert_eq!([at.x, at.z], [other, 0]),
            None => assert!(at.x.abs().max(at.z.abs()) <= 300_000, "{at:?} is off it"),
        }
        edits(&mut w, s.effects);
        let no = asked(&w, another(&w, 4));
        assert_eq!(taken(&no), [(nth(4), Some(nth(2)))], "no room for a third");
        assert!(no.effects.is_empty());
    }
}
