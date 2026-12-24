//! What an undo puts back where another thing stands by now stands beside it, or the undo is refused with why.

use super::*;
use replica::effects::{Actor, Cause, ChangeRec, Envelope, Rest};
use replica::encode::Value;
use replica::ids::Scope;
use replica::pose::{Frame, Quat, Support};
use replica::rules::json::parse;
use replica::select::F_SOLIDS;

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
    let one = |&(node, [x, z]): &(Id, [i64; 2])| {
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
    };
    to.iter().map(one).collect()
}

fn asked(w: &W, effects: Vec<Effect>) -> Result<(Vec<Effect>, Asides), Refused> {
    beside(&w.live, (w.ground, &BTreeSet::new()), &w.entries, effects)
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
    let exact = BTreeSet::from([back]);
    let effects = moves(&w, &[(back, [0, 0])]);
    let no = beside(&w.live, (w.ground, &exact), &w.entries, effects).expect_err("exact");
    assert_eq!(no.name, OVERLAPS);
    assert!(no.detail.contains(&show(there)), "{}", no.detail);
    assert!(no.detail.contains("fits nowhere else"), "{}", no.detail);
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

/// One in a slot has no other place, and one that only gets another shape is not moved at all.
#[test]
fn i10415_what_has_to_be_exact_is_refused() {
    let w = world(&[([0, 0], 300), ([8_000, 0], 300), ([-2_000, 0], 300)]);
    // One that was in the slot and was taken away: as the second box is, under another id.
    let holder = w.boxes[2];
    let mut to = moves(&w, &[(w.boxes[1], [0, 0])]);
    let tree = w.live.tree();
    let like = tree.node(tree.handle(w.boxes[1]).unwrap()).unwrap();
    to[0].envelope.node = holder;
    if let Body::Changes(cs) = &mut to[0].body {
        cs[0].change = Change::Create {
            node: Id::new(Scope([0x0e; 16]), 1).unwrap(),
            kind: like.kind().clone(),
            pose: Pose {
                frame: Frame {
                    node: holder,
                    slot: Some(1),
                },
                position: Vec3::new(0, 0, 0),
                orientation: Quat::IDENTITY,
                support: Support::Slot,
            },
            audience: Audience::Everyone,
            fields: like.fields().clone(),
        };
    }
    let why = |effects: Vec<Effect>| {
        let r = asked(&w, effects).expect_err("in its way");
        println!("BESIDE exact: {} {}", r.name, r.detail);
        assert_eq!(r.name, OVERLAPS);
        r.detail
    };
    let said = why(to);
    assert!(said.contains("and it fits nowhere else"), "{said}");
    assert!(said.contains(&show(w.boxes[0])), "{said}");

    let mut wide = moves(&w, &[(w.boxes[0], [0, 0])]);
    let row = [0, 0, 9_000, 300, 0, 0, 1_000, 0, 0].map(Value::Uint);
    if let Body::Changes(cs) = &mut wide[0].body {
        cs[0].change = Change::Set {
            node: w.boxes[0],
            field: F_SOLIDS,
            to: Value::Array(vec![Value::Array(row.to_vec())]),
            by: None,
        };
    }
    let said = why(wide);
    assert!(said.ends_with("not its place; next: change it by hand"), "{said}");
}
