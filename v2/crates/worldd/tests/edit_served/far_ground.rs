//! #10490 on a served world: one whose ground holds a tile 80 km off starts, takes a creator's edit and starts again;
//! a tile that lies apart from the ground is refused by name, and the far one taken away comes back with an undo.
use super::edge_walk::passage_world_and;
use super::*;

/// The far tile, in tiles of 32 m: 80 km on both axes.
const FAR: i64 = 2_500;

#[test]
fn i10490_a_world_with_ground_far_off_starts_and_takes_no_more_of_it() {
    let d = scratch("farground");
    let w = seed(&d, &passage_world_and(&[(FAR, FAR)]), 1, (15, 8));
    let (c, creator) = creator(0xc0);
    static_creator(&w, c);
    let socket = d.join("s");
    let s = serve_with(&w, &socket, None);
    s.line("listening ", 120);
    let mut edits = connect_socket(&socket);
    let mut send = |bytes: Vec<u8>| {
        let long = u32::try_from(bytes.len()).unwrap();
        edits.write_all(&long.to_be_bytes()).unwrap();
        edits.write_all(&bytes).unwrap();
        let got = socket_answer(&mut edits);
        println!("[far ground] {} {} {}", got.kind, got.reason, got.detail);
        got
    };
    let op = wall(&w, -20 * M, -20 * M);
    let built = send(edit_intent(&w, creator, 1, 0, op));
    assert_eq!(built.kind, 1, "a wall: {built:?}");
    let tile = [
        int(9),
        int(0),
        Value::Bytes(vec![0; 16]),
        Value::Bytes(vec![0]),
    ];
    let apart = Op::Rows {
        node: Ref::Node(w.ground),
        field: sim::ground::scene::F_TILES,
        rows: vec![Value::Array(tile.to_vec())],
    };
    let refused = send(edit_intent(&w, creator, 2, built.version, apart));
    assert_eq!(refused.reason, "edit.ground-apart", "{refused:?}");
    // The far tile is taken away, and an undo brings it back, byte for byte.
    let tiles = || {
        let world = served_copy(&w).0;
        let node = world.tree().node(world.tree().handle(w.ground).unwrap());
        match node.unwrap().fields().get(&sim::ground::scene::F_TILES) {
            Some(Value::Array(rows)) => rows.clone(),
            _ => panic!("the ground's tiles"),
        }
    };
    let all = tiles();
    let far = |row: &Value| matches!(row, Value::Array(r) if r[0] == int(FAR));
    let near: Vec<Value> = all.iter().filter(|r| !far(r)).cloned().collect();
    assert_eq!(near.len() + 1, all.len());
    let without = Op::Set {
        node: Ref::Node(w.ground),
        field: sim::ground::scene::F_TILES,
        to: Value::Array(near.clone()),
    };
    let gone = send(edit_intent(&w, creator, 3, built.version, without));
    assert_eq!(gone.kind, 1, "the far tile taken away: {gone:?}");
    assert!(tiles() == near, "taken away");
    let back = send(asked_intent(&w, creator, 4, gone.version, &Asked::Undo));
    assert_eq!(back.kind, 1, "an undo: {back:?}");
    assert!(tiles() == all, "back");
    drop(s);
    let s = serve_with(&w, &socket, None);
    s.line("listening ", 120);
}
