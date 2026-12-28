//! #11342: an edit that leaves something nobody can get to any more goes through, and says so: what it shuts off, what it
//! changes nearest to it, and what to do next. A check of it says the same before anything is written. Until then neither
//! said a word, and the thing was found shut by whoever asked for it.
use super::k18d::place;
use super::undo_places::{Seats, pond};
use super::*;
use replica::world_model::show;

impl Seats {
    /// `ops` checked and then sent: both take them, in the same words, which are given with the new things' ids.
    fn says(&self, what: &str, ops: &[Op]) -> (String, BTreeMap<u64, Id>) {
        let send = |check: bool| {
            let mut link = connect_socket(&self.socket);
            let wait = Some(Duration::from_secs(60));
            link.set_read_timeout(wait).unwrap();
            let planned = served_copy(&self.w).0.version();
            let bytes =
                edit_batch_intent(&self.w, self.author.1, self.seq(), planned, ops.to_vec());
            let mut i = Intent::read(&bytes).unwrap();
            i.parameters = replica::edit::wire::with_check(i.parameters, check);
            let bytes = encode(&i.to_value()).unwrap();
            let length = u32::try_from(bytes.len()).unwrap().to_be_bytes();
            link.write_all(&length).unwrap();
            link.write_all(&bytes).unwrap();
            let got = socket_end(&mut link);
            assert_eq!(got.kind, 1, "{what}, check {check}: {got:?}");
            got
        };
        let checked = send(true);
        assert!(checked.names.is_empty(), "a check writes nothing");
        let sent = send(false);
        println!("#11342 {what}: {}", sent.detail);
        assert_eq!(checked.detail, sent.detail, "{what}: the check says it too");
        (sent.detail, sent.names)
    }

    fn removes(&self, what: &str, node: Id) {
        let node = Ref::Node(node);
        let (said, _) = self.says(what, &[Op::Remove { node }]);
        assert_eq!(said, "", "{what}");
    }
}

/// The world of `text` with one more thing, `id`, of the shipped kind `eden:<kind>`, on the open ground.
fn with_thing(text: &str, id: &str, kind: &str, [x, z]: [i64; 2], solids: &str) -> String {
    let mut f = json::parse(text).unwrap();
    let json::Value::Obj(top) = &mut f else {
        panic!("facts")
    };
    let hash = replica::encode::to_hex(&replica::ids::sha256(kind.as_bytes()));
    let kinds = format!(
        r#"{{"ref":"core-{kind}@1","hash":"{hash}","name":"eden:{kind}","form":"point","layer":"solid","door":false,
            "mesh":false,"slots":0}}"#
    );
    let thing = format!(
        r#"{{"id":"{id}","def":"core-{kind}@1","ref":"core-{kind}@1","parent":null,"pose":[{x},0,{z},0],
            "scale_ppm":1000000,"name":"{id}","entry":"eden:{kind}","solids":[{solids}]}}"#
    );
    for (key, more) in [("kinds", kinds), ("things", thing)] {
        let Some((_, json::Value::Arr(rows))) = top.iter_mut().find(|(k, _)| k == key) else {
            panic!("{key}")
        };
        rows.push(json::parse(&more).unwrap());
    }
    f.to_json()
}

/// The height of the building's upper floor, µm.
const UP: i64 = testworld::STOREY * 1_000;

fn on(node: Id) -> Support {
    Support::Surface {
        surface: node,
        height: 0,
    }
}

/// In the building's east room above, whose one door is to the corridor: a chalkboard, which its forms walk to, and a
/// chair far from the door, and the ladder to the roof. A wall set before that door, from inside, shuts off all of it.
#[test]
fn i11342_a_wall_before_a_door_says_what_is_behind_it() {
    let (text, chair) = seat_world();
    let text = with_thing(
        &text,
        "board",
        "chalkboard",
        [20_000, 25_000],
        "[0,0,310,300,0,0,863]",
    );
    let wall = "[0,0,900,100,0,0,2500]";
    let text = with_thing(&text, "wall", "white_screen", [-20_000, 25_000], wall);
    let s = Seats::of("i11342-door", &text, chair, clear_row(&text));
    let _served = s.serve();
    let up = s.im.nodes["building/floor-1"];
    let fields_of = |name: &str| {
        let h = s.im.tree.handle(s.im.nodes[name]).unwrap();
        let n = s.im.tree.node(h).unwrap();
        (n.kind().clone(), n.fields().clone())
    };
    let put = |name: u64, of: &str, [x, z]: [i64; 2]| {
        let (kind, fields) = fields_of(of);
        let at = Vec3::new(x * 1_000, UP, z * 1_000);
        place(name, kind, Ref::Node(up), at, on(up), fields)
    };
    let (said, things) = s.says(
        "a board and a chair in a room",
        &[
            put(1, "board", [6_500, 2_500]),
            put(2, chair, [6_500, 4_800]),
        ],
    );
    assert_eq!(said, "", "nothing is shut");
    let board = things[&1];
    // The door from the corridor stands at x 2.8 m, 0.55 m from the corridor's middle line.
    let (said, made) = s.says("a wall before the door", &[put(1, "wall", [2_800, 950])]);
    // The roof too: the one ladder up to it stands in that room.
    for part in [
        "it shuts off, open until now: a floor of the building ".to_owned(),
        ", the doorway of the room ".to_owned(),
        format!(", the chalkboard {} and 1 more", show(board)),
        "; nearest change: the new white screen at (2.80, 0.95) m; next: ".to_owned(),
    ] {
        assert!(said.contains(&part), "{part:?} in {said:?}");
    }
    // What is shut already is not said again, and what is opened is not shut.
    let node = Ref::Node(made[&1]);
    let at = Spot {
        slot: None,
        position: Vec3::new(2_800_000, UP, 1_000_000),
        orientation: Quat::IDENTITY,
        support: on(up),
    };
    let (said, _) = s.says("the wall a little farther in", &[Op::Move { node, at }]);
    assert_eq!(said, "", "it was shut before");
    s.removes("the wall taken away", made[&1]);
    let (said, made) = s.says("a wall beside the door", &[put(1, "wall", [4_900, 950])]);
    assert_eq!(said, "", "the way round it is open");
    s.removes("that wall taken away", made[&1]);
    // The board taken away is not shut off.
    s.removes("the board taken away", board);
}

/// Not only what stands in rooms: a boat lies 3 m off the shore, boarded from there. Others pulled up on the shore just
/// where one would board it leave no ground to.
#[test]
fn i11342_a_boat_on_the_landing_says_which_one_nobody_boards() {
    let s = Seats::of("i11342-boat", &pond(), "moored", (0, 0));
    let _served = s.serve();
    let (mut ada, a) = s.soul(0);
    let boat = s.edit(&[s.chair([11, 0])])[&1];
    s.boards("off the shore", (&mut ada, a), boat);
    s.goes(&mut ada, [0, 0]);
    // Three along the shore and one behind them, on all the ground one could board it from.
    let ashore = [[7_600, 0], [7_600, -4_300], [7_600, 4_300], [6_750, 0]];
    let pulled_up: Vec<Op> = (1u64..)
        .zip(ashore)
        .map(|(n, [x, z])| {
            let mut one = s.chair([0, 0]);
            let Op::Place { name, at, .. } = &mut one else {
                panic!("a place")
            };
            *name = n;
            (at.position.x, at.position.z) = (x * 1_000, z * 1_000);
            one
        })
        .collect();
    let (said, made) = s.says("boats pulled up before it", &pulled_up);
    for part in [
        format!("the canoe {}", show(boat)),
        "; nearest change: the new canoe at (7.60, 0.00) m".to_owned(),
        "; next: ".to_owned(),
    ] {
        assert!(said.contains(&part), "{part:?} in {said:?}");
    }
    let got = ada.act("eden:ride", boat, BTreeMap::new());
    let refused = (got.kind, got.reason.as_str());
    assert_eq!(refused, (2, sim::moves::NO_PLACE_TO_STAND), "{got:?}");
    let free = made.values().map(|&id| Op::Remove {
        node: Ref::Node(id),
    });
    let (said, _) = s.says("the shore is free again", &free.collect::<Vec<_>>());
    assert_eq!(said, "", "nothing is shut");
    s.boards("off the shore again", (&mut ada, a), boat);
}

/// #11484: what an edit puts where nobody can come to it is named at once: a chalkboard in a room whose door a wall shuts.
/// One put in the open is not, nor the wall, which nobody comes to, and once the way is free the same is not said again.
#[test]
fn i11484_what_is_put_where_nobody_comes_is_named() {
    let (text, chair) = seat_world();
    let text = with_thing(
        &text,
        "board",
        "chalkboard",
        [20_000, 25_000],
        "[0,0,310,300,0,0,863]",
    );
    let wall = "[0,0,900,100,0,0,2500]";
    let text = with_thing(&text, "wall", "white_screen", [-20_000, 25_000], wall);
    let s = Seats::of("i11484-room", &text, chair, clear_row(&text));
    let _served = s.serve();
    let up = s.im.nodes["building/floor-1"];
    let put = |name: u64, of: &str, [x, z]: [i64; 2]| {
        let h = s.im.tree.handle(s.im.nodes[of]).unwrap();
        let n = s.im.tree.node(h).unwrap();
        let at = Vec3::new(x * 1_000, UP, z * 1_000);
        let (kind, fields) = (n.kind().clone(), n.fields().clone());
        place(name, kind, Ref::Node(up), at, on(up), fields)
    };
    let (said, wall) = s.says("a wall before the door", &[put(1, "wall", [2_800, 950])]);
    assert_eq!(said.matches("nobody can come to").count(), 0, "{said}");
    let both = [
        put(1, "board", [6_500, 2_500]),
        put(2, chair, [6_500, 4_800]),
    ];
    let (said, made) = s.says("a board and a chair behind it", &both);
    assert!(said.starts_with("nobody can come to the "), "{said}");
    for part in [
        "the chalkboard at (6.50, 2.50) m",
        " and the ",
        " at (6.50, 4.80) m",
        "; next: put it where",
    ] {
        assert!(said.contains(part), "{part:?} in {said:?}");
    }
    s.removes("the wall taken away", wall[&1]);
    let node = Ref::Node(made[&1]);
    let at = Spot {
        slot: None,
        position: Vec3::new(6_400_000, UP, 2_500_000),
        orientation: Quat::IDENTITY,
        support: on(up),
    };
    let (said, _) = s.says("the board moved a little", &[Op::Move { node, at }]);
    assert_eq!(said, "", "one gets there now");
    // Moved from where one gets to it to where nobody does: said once, not as shut off besides.
    let (said, _) = s.says("the wall again", &[put(1, "wall", [2_800, 950])]);
    assert!(said.contains("the chalkboard"), "{said}");
    // Into the room beside it, whose door is open; and out of doors, where it still belongs to the upper floor.
    let over = Spot {
        position: Vec3::new(0, UP, 3_500_000),
        ..at
    };
    let (said, _) = s.says("the board in the next room", &[Op::Move { node, at: over }]);
    assert_eq!(said, "", "one gets there now");
    let away = Spot {
        position: Vec3::new(14_000_000, 0, 25_000_000),
        support: on(s.w.ground),
        ..at
    };
    let (said, _) = s.says("the board out of doors", &[Op::Move { node, at: away }]);
    assert!(
        said.starts_with("nobody can come to the chalkboard at (14.00, 25.00) m"),
        "{said}"
    );
    // It is so: a Soul stands before it and cannot write on it. On one that the ground holds at the very spot it can.
    let copy = served_copy(&s.w).0;
    let h = |id| copy.tree().handle(id).unwrap();
    let floor = sim::ground::scene::xform_to(copy.tree(), h(up), h(s.w.ground)).unwrap();
    let (mut ada, _) = s.soul(0);
    let front = Vec3::new(14_000_000, 0, 25_700_000);
    ada.walk_to(s.w.ground, floor.point(front).unwrap());
    let got = socket_end(&mut ada.s);
    assert_eq!(got.kind, 1, "it walks there: {got:?}");
    let words = || {
        let text = Value::Map(BTreeMap::from([(23, Value::Bytes(b"soup".to_vec()))]));
        let name = Value::Bytes(b"words".to_vec());
        BTreeMap::from([(1, Value::Array(vec![Value::Array(vec![name, text])]))])
    };
    let board = made[&1];
    let got = ada.act("eden:write", board, words());
    println!(
        "#11484 the floor's board out of doors: {} {}",
        got.reason, got.detail
    );
    assert_eq!(got.kind, 2, "nobody can come to it: {got:?}");
    let mut the_grounds = put(1, "board", [0, 0]);
    if let Op::Place { parent, at, .. } = &mut the_grounds {
        *parent = Ref::Node(s.w.ground);
        *at = Spot {
            position: floor.point(away.position).unwrap(),
            orientation: floor.rot,
            ..away
        };
    }
    let (said, _) = s.says("in the next room again", &[Op::Move { node, at: over }]);
    assert_eq!(said, "", "one gets there now");
    let (said, other) = s.says("one of the ground's own there", &[the_grounds]);
    assert_eq!(said, "", "one gets to it");
    let got = ada.act("eden:write", other[&1], words());
    assert_eq!(got.kind, 1, "and writes on it: {got:?}");
    let (said, _) = s.says("and back behind it", &[Op::Move { node, at }]);
    assert!(
        said.starts_with("nobody can come to the chalkboard at (6.40, 2.50) m"),
        "{said}"
    );
    assert!(!said.contains("shuts off"), "{said}");
    assert_eq!(said.matches("chalkboard").count(), 1, "{said}");
}
