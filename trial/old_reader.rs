//! TRIAL ONLY (#10989): the released engine's reader of the public stream (the page's and the client's own copy) plays
//! what a world with the new field wrote.
use replica::encode::{Value, decode, to_hex};
use replica::stream::{Pointer, public::PublicPlayer};
#[test]
fn l18_the_released_reader_plays_a_stream_with_the_field() {
    for kept in ["asleep", "awake"] {
        let root = std::path::PathBuf::from(std::env::var("L18_OUT").unwrap()).join(kept);
        let told = std::fs::read_to_string(root.join("world.json")).unwrap();
        let at = told.split("\"stream\":\"views/").nth(1).unwrap().split('"').next().unwrap().to_owned();
        let stream = root.join(at);
        let bytes = std::fs::read(stream.join("pointer")).unwrap();
        let pointer = Pointer::read(&bytes).unwrap();
        let Value::Map(fields) = decode(&bytes).unwrap().value else { panic!("a map") };
        let Some(Value::Bytes(g)) = fields.get(&8) else { panic!("a baseline") };
        let parts = stream.join("g").join(to_hex(g));
        let headers = stream.ancestors().nth(3).unwrap().join("headers");
        let header = std::fs::read(headers.join(to_hex(&pointer.header))).unwrap();
        let mut p = PublicPlayer::start(&header, &std::fs::read(parts.join("baseline")).unwrap()).expect("starts");
        let count = pointer.newest.map_or(0, |n| n + 1);
        for n in 0..count {
            p.play(&std::fs::read(parts.join(n.to_string())).unwrap()).expect("plays");
        }
        p.verify().expect("its digest is right");
        let Value::Map(s) = p.state() else { panic!() };
        let Value::Array(nodes) = &s[&2] else { panic!() };
        let held: Vec<&Value> = nodes.iter().filter_map(|r| {
            let Value::Array(r) = r else { return None };
            let Value::Map(n) = &r[1] else { return None };
            let Some(Value::Map(f)) = n.get(&5) else { return None };
            f.get(&171)
        }).collect();
        println!("{kept}: {count} parts played, the unknown field kept as it is: {held:?}");
        assert_eq!(held.len(), 1);
    }
}
